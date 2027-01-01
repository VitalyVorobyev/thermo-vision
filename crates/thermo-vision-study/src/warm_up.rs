use nalgebra::Point3;
use serde::Serialize;
use thermo_vision_device::Device;
use thermo_vision_graph::Warning;
use thermo_vision_optics::{OpticsWarning, RigModel};

use crate::assumed::{Moment, assumed_inputs};
use crate::question::{Question, drift};
use crate::{AssumedInput, BiasField, NonRepeatable, Scenario, StudyError};

/// The error of a stereo measurement while the device goes from one state to another, for example after it is switched on.
///
/// It comes from the full model with the nominal values of the manifest, and ends at [`Budget::full`](crate::Budget::full)
/// of the same scenario.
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
        let question = Question::new(device, scenario)?;
        let history = scenario.history.as_ref().ok_or(StudyError::NoHistory)?;
        let model = question.model(device)?;
        let response = model.response();
        let rig = RigModel::new(device, response)?;
        let pair = question.pair(&rig)?;
        let (points, unseen_points) = question.points(&pair)?;

        let loads = scenario.loads.of(device);
        let settled = model.full(&loads)?;
        let drifts = drift(&rig, &settled.temperatures, &settled.motions)?;
        let settled_bias = BiasField::new(pair.bias(&drifts, &points)?);

        let course = model.full_over_time(&history.of(device, loads), &history.times)?;
        let mut steps = Vec::with_capacity(history.times.len());
        let states = course.temperatures.iter().zip(&course.motions);
        for (&time, (temperatures, motions)) in history.times.iter().zip(states) {
            let bias = pair.bias(&drift(&rig, temperatures, motions)?, &points)?;
            let both = settled_bias.bias.iter().zip(&bias);
            steps.push(WarmUpStep {
                time,
                to_come: BiasField::new(both.map(|(end, now)| *end - *now).collect()),
                bias: BiasField::new(bias),
            });
        }

        let warnings = response.warnings.iter().cloned();
        let warnings = warnings.chain(settled.warnings).chain(course.warnings);
        Ok(Self {
            points,
            unseen_points,
            steps,
            settled: settled_bias,
            non_repeatable: scenario.non_repeatable.clone(),
            assumed: assumed_inputs(device, Moment::OverTime),
            released_joints: response.released_joints.clone(),
            thermal_warnings: Warning::worst(warnings),
            optical_warnings: question.optical_warnings(&rig),
        })
    }
}
