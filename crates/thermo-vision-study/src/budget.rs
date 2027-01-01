use nalgebra::{Point3, Vector3};
use serde::Serialize;
use thermo_vision_device::{AMBIENT, Device};
use thermo_vision_graph::{Loads, Prediction, ResponseError, ThermalResponse, Warning};
use thermo_vision_optics::{OpticsWarning, RigModel};

use crate::assumed::{Moment, assumed_inputs};
use crate::question::{Question, drift};
use crate::{
    AssumedInput, DeviceState, LinearBias, NonRepeatable, Scenario, StereoBias, StudyError,
};

/// A value has to exceed another one by this factor to count as larger. In a symmetric device, mirrored points have the
/// same error, and rounding must not choose between them.
const CLEARLY: f64 = 1.0 + 1e-6;

/// The error of a stereo measurement in a [`Scenario`], and what each load contributes to it.
///
/// It is the settled, repeatable error for the nominal values of the manifest. How uncertain it is because these are, tells
/// a [`BudgetUncertainty`](crate::BudgetUncertainty).
///
/// ```
/// use thermo_vision_device::Device;
/// use thermo_vision_study::{Budget, Scenario};
///
/// let device = Device::from_json(include_str!("../../../examples/stereo-rig.json"))?;
/// let text = include_str!("../../../examples/stereo-rig-warm-room.json");
/// let budget = Budget::new(&device, &Scenario::from_json(text)?)?;
///
/// let largest = &budget.loads[0];
/// assert_eq!(largest.load, "ambient");
/// // The room is 10 K warmer, and distances come out too short.
/// assert!((largest.change - 10.0).abs() < 1e-9);
/// assert!(largest.bias.total.worst.z < 0.0);
/// // The scenario does not say how well the device returns to the same state.
/// assert!(budget.non_repeatable.is_none());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct Budget {
    /// The points of the volume that both calibrated cameras see, in the frame of the scenario in metres. All lists of
    /// biases have this order.
    #[cfg_attr(feature = "schemars", schemars(with = "Vec<[f64; 3]>"))]
    pub points: Vec<Point3<f64>>,
    /// Number of points of the volume that are left out, because they are not in both images.
    pub unseen_points: usize,
    /// What each load contributes, in the linear approximation. The one with the largest error at its worst point comes
    /// first; equal ones keep the order of the device.
    pub loads: Vec<LoadBias>,
    /// The linear approximation for all loads together: the sum of [`Self::loads`].
    pub linear_total: LinearBias<BiasField>,
    /// The full model, in which convection, radiation and the measurement are not linear.
    pub full: BiasField,
    /// The linear total minus the full model.
    pub linearisation_error: BiasField,
    /// The device under the new loads: its temperatures, how its frames have moved, and the drift of its cameras.
    pub state: DeviceState,
    /// The part that does not repeat, from the scenario. `None` means unknown, not zero. It is not in any total.
    pub non_repeatable: Option<NonRepeatable>,
    /// The assumed values of the manifest on which this can depend. A few may have no effect here, none is missing.
    pub assumed: Vec<AssumedInput>,
    /// Ids of the joints that are assumed to carry nothing. All others are assumed neither to slip nor to open.
    pub released_joints: Vec<String>,
    /// Reasons to trust the temperatures and motions less, in the reference state or in the new one.
    pub thermal_warnings: Vec<Warning>,
    /// Reasons to trust the drift of the two cameras less.
    pub optical_warnings: Vec<OpticsWarning>,
}

/// What one load contributes to the error.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct LoadBias {
    /// Id of the load: `ambient` or a heat source.
    pub load: String,
    /// Change since the reference state: in kelvin for `ambient`, in watts for a heat source.
    pub change: f64,
    /// The error from this change.
    pub bias: LinearBias<BiasField>,
}

/// The error at all points of a budget.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct BiasField {
    /// The error at each point.
    pub bias: Vec<StereoBias>,
    /// Position in the list of the point with the largest distance between measured and true position; the first of
    /// several that are equal but for rounding.
    pub worst_point: usize,
    /// Measured minus true position there, in metres.
    #[cfg_attr(feature = "schemars", schemars(with = "[f64; 3]"))]
    pub worst: Vector3<f64>,
    /// Root mean square over the points, per axis, in metres.
    #[cfg_attr(feature = "schemars", schemars(with = "[f64; 3]"))]
    pub rms: Vector3<f64>,
    /// The epipolar error with the largest magnitude, with its sign, in pixels. It may belong to another point.
    pub largest_epipolar_error: f64,
}

impl BiasField {
    /// `bias` is not empty.
    pub(crate) fn new(bias: Vec<StereoBias>) -> Self {
        let (mut worst_point, mut worst) = (0, Vector3::zeros());
        let mut squares = Vector3::zeros();
        let mut largest_epipolar_error = 0.0_f64;
        for (point, bias) in bias.iter().enumerate() {
            if bias.position.norm() > CLEARLY * worst.norm() {
                (worst_point, worst) = (point, bias.position);
            }
            squares += bias.position.component_mul(&bias.position);
            if bias.epipolar_error.abs() > CLEARLY * largest_epipolar_error.abs() {
                largest_epipolar_error = bias.epipolar_error;
            }
        }
        Self {
            worst_point,
            worst,
            rms: (squares / bias.len() as f64).map(f64::sqrt),
            largest_epipolar_error,
            bias,
        }
    }
}

impl Budget {
    /// Computes the error for a device that has settled under the loads of the scenario and is measured with the
    /// calibration of its reference state.
    ///
    /// # Errors
    ///
    /// [`StudyError::Scenario`] if the scenario does not fit the device, [`StudyError::NothingInView`], and whatever prevents
    /// the temperatures, the motions, the drift or the measurement. [`StudyError::Load`] if it is one load alone that does. The
    /// number of a point in an error is that among the points that both cameras see.
    pub fn new(device: &Device, scenario: &Scenario) -> Result<Self, StudyError> {
        Self::at(device, scenario, None)
    }

    /// As [`Self::new`], for a response that comes from another model of the device, such as finite elements. Motions must be measured
    /// against [`Scenario::datum`], and `full` is the result of that model for [`Scenario::loads_of`].
    ///
    /// `full` is a list of plain numbers. Only their count is checked: if they belong to other loads, another datum, another device or
    /// another order of nodes and frames than `response`, the budget is wrong without an error.
    ///
    /// # Errors
    ///
    /// Those of [`Self::new`], and [`StudyError::OtherResponse`]. An [`StudyError::Optics`] if the response lacks a node or a frame
    /// that a camera needs, or if `full` has another number of them.
    pub fn of_response(
        device: &Device,
        scenario: &Scenario,
        response: &ThermalResponse,
        full: &Prediction,
    ) -> Result<Self, StudyError> {
        Self::of_response_at(device, scenario, response, full, None)
    }

    /// As [`Self::of_response`], for the volume of the scenario or for one `point`.
    pub(crate) fn of_response_at(
        device: &Device,
        scenario: &Scenario,
        response: &ThermalResponse,
        full: &Prediction,
        point: Option<Point3<f64>>,
    ) -> Result<Self, StudyError> {
        let question = Question::new(device, scenario)?;
        let other = |what: String| Err(StudyError::OtherResponse { what });
        if response.datum != question.datum() {
            let (found, needed) = (&response.datum, question.datum());
            return other(format!(
                "its motions are measured against `{found}`, not against `{needed}`"
            ));
        }
        let sources = device.manifest().thermal.sources.iter();
        let sources = sources.map(|source| source.id.as_str());
        if !std::iter::once(AMBIENT)
            .chain(sources)
            .eq(response.load_ids.iter().map(String::as_str))
        {
            return other("its loads are not those of the device in their order".to_owned());
        }
        if response.reference_loads != Loads::reference(device) {
            return other("its reference loads are not those of the device".to_owned());
        }
        let states = States {
            linear: |loads: &Loads| response.predict(loads),
            full: |_: &Loads| Ok(full.clone()),
        };
        Self::from_states(device, &question, scenario, response, states, point)
    }

    /// The budget for the volume of the scenario, or for one `point` in its frame, whether the cameras see it or not.
    pub(crate) fn at(
        device: &Device,
        scenario: &Scenario,
        point: Option<Point3<f64>>,
    ) -> Result<Self, StudyError> {
        let question = Question::new(device, scenario)?;
        let model = question.model(device)?;
        let states = States {
            linear: |loads: &Loads| model.predict(loads),
            full: |loads: &Loads| model.full(loads),
        };
        Self::from_states(device, &question, scenario, model.response(), states, point)
    }

    /// Asks for a state only when everything before it has a result, so that an error names the first cause.
    fn from_states<L, F>(
        device: &Device,
        question: &Question<'_>,
        scenario: &Scenario,
        response: &ThermalResponse,
        states: States<L, F>,
        point: Option<Point3<f64>>,
    ) -> Result<Self, StudyError>
    where
        L: FnOnce(&Loads) -> Result<Prediction, ResponseError>,
        F: FnOnce(&Loads) -> Result<Prediction, ResponseError>,
    {
        let rig = RigModel::new(device, response)?;
        let pair = question.pair(&rig)?;
        let (points, unseen_points) = match point {
            None => question.points(&pair)?,
            Some(point) => (vec![point], 0),
        };

        let loads = scenario.loads.of(device);
        let drift = |state: &Prediction| drift(&rig, &state.temperatures, &state.motions);
        let linear = |drifts: &[_]| -> Result<_, StudyError> {
            Ok(pair.linear_bias(drifts, &points)?.map(BiasField::new))
        };

        let per_unit = rig.drift_per_load();
        let changes = changes(&response.reference_loads, &loads);
        let mut per_load = Vec::with_capacity(changes.len());
        for ((load, drifts), change) in per_unit.load_ids.iter().zip(&per_unit.steady).zip(changes)
        {
            let drifts: Vec<_> = drifts.iter().map(|drift| *drift * change).collect();
            per_load.push(LoadBias {
                load: load.clone(),
                change,
                bias: linear(&drifts).map_err(|error| StudyError::Load {
                    load: load.clone(),
                    error: Box::new(error),
                })?,
            });
        }

        let linear_total = linear(&drift(&(states.linear)(&loads)?)?)?;
        let state = (states.full)(&loads)?;
        let drifts = drift(&state)?;
        let full = pair.bias(&drifts, &points)?;
        let differences = linear_total.total.bias.iter().zip(&full);
        let linearisation_error = differences.map(|(linear, full)| *linear - *full).collect();

        let device_state =
            DeviceState::new(device, &rig, &state, &drifts, &question.points_pose(&rig));
        let warnings = response.warnings.iter().cloned().chain(state.warnings);
        Ok(Self {
            unseen_points,
            loads: ranked(per_load),
            linear_total,
            full: BiasField::new(full),
            linearisation_error: BiasField::new(linearisation_error),
            state: device_state,
            non_repeatable: scenario.non_repeatable.clone(),
            assumed: assumed_inputs(device, Moment::Settled),
            released_joints: response.released_joints.clone(),
            thermal_warnings: Warning::worst(warnings),
            optical_warnings: question.optical_warnings(&rig),
            points,
        })
    }
}

/// Ways to the settled states of a device for some loads, by its linear response and by the full model.
struct States<L, F> {
    linear: L,
    full: F,
}

/// The loads by the size of their error, the largest first. Those that are equal but for rounding keep their order. A sort
/// cannot do this: of three values, each may be equal to the next, and the first still larger than the last.
fn ranked(mut loads: Vec<LoadBias>) -> Vec<LoadBias> {
    let size = |load: &LoadBias| load.bias.total.worst.norm();
    let mut ranked = Vec::with_capacity(loads.len());
    while !loads.is_empty() {
        let largest = loads.iter().map(size).fold(0.0, f64::max);
        let next = loads
            .iter()
            .position(|load| largest <= CLEARLY * size(load));
        ranked.push(loads.remove(next.unwrap_or(0)));
    }
    ranked
}

/// The change of each load, in the order of a response: the ambient temperature, then the sources.
fn changes(reference: &Loads, new: &Loads) -> Vec<f64> {
    let ambient = new.ambient_temperature - reference.ambient_temperature;
    let powers = new.source_powers.iter().zip(&reference.source_powers);
    std::iter::once(ambient)
        .chain(powers.map(|(new, reference)| new - reference))
        .collect()
}
