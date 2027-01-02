use nalgebra::Point3;
use serde::Serialize;
use thermo_vision_device::Device;
use thermo_vision_graph::{Prediction, PredictionOverTime, ThermalResponse, Warning};
use thermo_vision_optics::{OpticsWarning, RigModel};

use crate::assumed::{Moment, assumed_inputs};
use crate::question::{Question, drift};
use crate::{AssumedInput, BiasField, NonRepeatable, Scenario, StudyError};

/// The error of a stereo measurement while the device goes from one state to another, for example after it is switched on.
///
/// It comes from the full model with the nominal values of the manifest, and ends at [`Budget::full`](crate::Budget::full)
/// of the same scenario. How uncertain it is because of their ranges, tells a [`WarmUpUncertainty`](crate::WarmUpUncertainty).
///
/// ```
/// use thermo_vision_device::Device;
/// use thermo_vision_study::{Scenario, WarmUp};
///
/// let device = Device::from_json(include_str!("../../../examples/stereo-rig.json"))?;
/// let text = include_str!("../../../examples/stereo-rig-switched-on.json");
/// let warm_up = WarmUp::new(&device, &Scenario::from_json(text)?)?;
///
/// // How long to wait until the depth changes by less than 0.02 mm?
/// let mut steps = warm_up.steps.iter();
/// let ready = steps.find(|step| step.to_come.worst.z.abs() < 20e-6);
/// assert_eq!(ready.map(|step| step.time), Some(3600.0));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct WarmUp {
    /// The points of the volume that both calibrated cameras see, in the frame of the scenario in metres. All lists of
    /// biases have this order.
    #[cfg_attr(feature = "schemars", schemars(with = "Vec<[f64; 3]>"))]
    pub points: Vec<Point3<f64>>,
    /// Number of points of the volume that are left out, because they are not in both images.
    pub unseen_points: usize,
    /// The error at each time of the history.
    pub steps: Vec<WarmUpStep>,
    /// The error when all temperatures have settled.
    pub settled: BiasField,
    /// Position in the list of points of the one with the largest distance between measured and true position, over all times of the
    /// history and the settled state. A table or a curve of the error over time should stay at this point.
    pub worst_point: usize,
    /// The part that does not repeat, from the scenario. `None` means unknown, not zero. It is not in any other number.
    pub non_repeatable: Option<NonRepeatable>,
    /// The assumed values of the manifest on which this can depend. A few may have no effect here, none is missing.
    pub assumed: Vec<AssumedInput>,
    /// Ids of the joints that are assumed to carry nothing. All others are assumed neither to slip nor to open.
    pub released_joints: Vec<String>,
    /// Reasons to trust the temperatures and motions less, in any of the states.
    pub thermal_warnings: Vec<Warning>,
    /// Reasons to trust the drift of the two cameras less.
    pub optical_warnings: Vec<OpticsWarning>,
}

/// The error at one time of a warm-up.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct WarmUpStep {
    /// Time in seconds, on the clock of the history.
    pub time: f64,
    /// The error against the calibration.
    pub bias: BiasField,
    /// The settled error minus the one at this time: by how much a measured position still changes.
    pub to_come: BiasField,
}

impl WarmUp {
    /// Follows a device through the history of the scenario.
    ///
    /// # Errors
    ///
    /// [`StudyError::NoHistory`] if the scenario has none, and those of [`Budget::new`](crate::Budget::new) except
    /// [`StudyError::Load`]. All nodes need a heat capacity.
    pub fn new(device: &Device, scenario: &Scenario) -> Result<Self, StudyError> {
        Self::at(device, scenario, None)
    }

    /// The error over time for the volume of the scenario, or for one `point` in its frame, whether the cameras see it or not.
    pub(crate) fn at(
        device: &Device,
        scenario: &Scenario,
        point: Option<Point3<f64>>,
    ) -> Result<Self, StudyError> {
        let question = Question::new(device, scenario)?;
        let (loads, history) = (scenario.loads_of(device)?, scenario.history_of(device)?);
        let model = question.model(device)?;
        let settled = model.full(&loads)?;
        let course = model.full_over_time(&history, times(scenario))?;
        let response = model.response();
        Self::of_states(
            device, scenario, &question, response, &settled, &course, point,
        )
    }

    /// As [`Self::new`], for another model of the device, such as finite elements. Motions must be measured against [`Scenario::datum`].
    /// `settled` is the result of that model for [`Scenario::loads_of`], and `course` that for [`Scenario::history_of`] at the
    /// [times](crate::History::times) of the history.
    ///
    /// Both are lists of plain numbers. Only their count is checked, as in [`Budget::of_response`](crate::Budget::of_response).
    ///
    /// # Errors
    ///
    /// Those of [`Self::new`], and [`StudyError::OtherResponse`]. An [`StudyError::Optics`] if the response lacks a node or a frame that a
    /// camera needs, or if the results have another number of them.
    pub fn of_course(
        device: &Device,
        scenario: &Scenario,
        response: &ThermalResponse,
        settled: Prediction,
        course: PredictionOverTime,
    ) -> Result<Self, StudyError> {
        Self::of_course_at(device, scenario, response, &settled, &course, None)
    }

    /// As [`Self::of_course`], for the volume of the scenario or for one `point`.
    pub(crate) fn of_course_at(
        device: &Device,
        scenario: &Scenario,
        response: &ThermalResponse,
        settled: &Prediction,
        course: &PredictionOverTime,
        point: Option<Point3<f64>>,
    ) -> Result<Self, StudyError> {
        let question = Question::new(device, scenario)?;
        if scenario.history.is_none() {
            return Err(StudyError::NoHistory);
        }
        question.check_response(device, response)?;
        let needed = times(scenario).len();
        for (what, found) in [
            ("temperatures", course.temperatures.len()),
            ("motions", course.motions.len()),
        ] {
            if found != needed {
                return Err(StudyError::OtherResponse {
                    what: format!("it has {what} at {found} times instead of {needed}"),
                });
            }
        }
        Self::of_states(
            device, scenario, &question, response, settled, course, point,
        )
    }

    fn of_states(
        device: &Device,
        scenario: &Scenario,
        question: &Question<'_>,
        response: &ThermalResponse,
        settled: &Prediction,
        course: &PredictionOverTime,
        point: Option<Point3<f64>>,
    ) -> Result<Self, StudyError> {
        let rig = RigModel::new(device, response)?;
        let pair = question.pair(&rig)?;
        let (points, unseen_points) = match point {
            None => question.points(&pair)?,
            Some(point) => (vec![point], 0),
        };

        let drifts = drift(&rig, &settled.temperatures, &settled.motions)?;
        let settled_bias = BiasField::new(pair.bias(&drifts, &points)?);

        let times = times(scenario);
        let mut steps = Vec::with_capacity(times.len());
        let states = course.temperatures.iter().zip(&course.motions);
        for (&time, (temperatures, motions)) in times.iter().zip(states) {
            let bias = pair.bias(&drift(&rig, temperatures, motions)?, &points)?;
            let both = settled_bias.bias.iter().zip(&bias);
            steps.push(WarmUpStep {
                time,
                to_come: BiasField::new(both.map(|(end, now)| *end - *now).collect()),
                bias: BiasField::new(bias),
            });
        }

        // The settled error can be zero everywhere, so the worst moment chooses the point.
        let mut worst = &settled_bias;
        for step in &steps {
            if step.bias.worst.norm() > worst.worst.norm() {
                worst = &step.bias;
            }
        }
        let worst_point = worst.worst_point;

        let warnings = response.warnings.iter().cloned();
        let warnings = warnings.chain(settled.warnings.iter().cloned());
        let warnings = warnings.chain(course.warnings.iter().cloned());
        Ok(Self {
            points,
            unseen_points,
            steps,
            settled: settled_bias,
            worst_point,
            non_repeatable: scenario.non_repeatable.clone(),
            assumed: assumed_inputs(device, Moment::OverTime),
            released_joints: response.released_joints.clone(),
            thermal_warnings: Warning::worst(warnings),
            optical_warnings: question.optical_warnings(&rig),
        })
    }
}

fn times(scenario: &Scenario) -> &[f64] {
    scenario
        .history
        .as_ref()
        .map_or(&[], |history| &history.times)
}
