mod check;
mod tried;

use std::num::NonZeroUsize;

use nalgebra::{Point3, Vector3};
use serde::{Deserialize, Serialize};
use thermo_vision_device::{Device, DocumentError, NodeBody, Problem, read_json};
use thermo_vision_graph::Warning;
use thermo_vision_optics::OpticsWarning;

use tried::Trial;

use crate::placement::can_try_all;
use crate::propagation::quantile;
use crate::violations::{Violations, unknown};
use crate::{
    AssumedInput, CompensationError, CompensationModels, Conditions, CorrectionCheck,
    DeviceAnswers, DeviceQuestions, Event, KnownLoads, NonRepeatable, Scenario, StudyError,
};

/// Fewer devices do not tell what one in ten exceeds.
const FEWEST_DEVICES: u32 = 10;

/// More do not tell it better than the ranges of the manifest are known.
const MOST_DEVICES: u32 = 10_000;

/// Limit of [`CompensationPlan::runs`] and [`CompensationPlan::model_runs`].
const MOST_RUNS: u32 = 1000;

/// Limit of the number of states in all runs of one kind. A fit keeps all of them in memory, and the choice of the thermometers four times as many: about a gigabyte.
const MOST_STATES_TO_FIT: u32 = 10_000;

/// How a correction from thermometers shall be tried out on the computer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct CompensationPlan {
    /// Ids of the nodes where a thermometer can sit, at least one and each of them once. Not in a cavity: a thermometer in its air also feels the
    /// radiation of the walls, so it is a lump with a surface of its own.
    pub candidates: Vec<String>,
    /// The most thermometers to use. It can be zero if there are known loads. All sets of the candidates with up to so many thermometers are tried, and there may be
    /// at most 100000: with four thermometers, 39 candidates are possible.
    pub most: usize,
    /// Loads that the correction can use in addition, if the device knows them.
    pub known_loads: Option<KnownLoads>,
    /// Standard deviation of a reading in kelvin, above zero.
    pub noise: f64,
    /// What the device may meet in use. The runs are drawn from it for the nominal device, and all drawn devices meet the same loads. If the room always has the same temperature, there are no events that
    /// change it.
    /// A fit sees this number of states in each run. The new runs that judge it are looked at four times as densely.
    pub conditions: Conditions,
    /// How many runs of each kind of event the nominal model computes, to choose the thermometers and to fit the correction that needs no measurement. As many more judge a choice. From 1 to 1000, and times the number of
    /// states in a run at most 10000. They cost only time on a computer. With few of them, a choice depends on the draw: [`CompensationStudy::repeated_choice`] can show that it does.
    pub model_runs: u32,
    /// How many runs of each kind of event every device makes for its own correction, with the same limits. One more of each kind judges both corrections. On a real device, each of them takes the time of a run.
    pub runs: u32,
    /// How many devices are drawn, from 10 to 10000.
    pub devices: u32,
    /// Start of the random numbers.
    pub seed: u64,
}

impl CompensationPlan {
    /// Reads JSON in the form that a plan has in the result of a study. What the values mean is not checked.
    ///
    /// # Errors
    ///
    /// [`DocumentError::Syntax`].
    pub fn from_json(text: &str) -> Result<Self, DocumentError> {
        read_json(text)
    }

    /// Whether the plan can be carried out on this device. The limits keep the memory of a study within reason, but not its time: with all of
    /// them together, it takes days.
    ///
    /// # Errors
    ///
    /// [`DocumentError::Invalid`] with every broken rule.
    pub fn check(&self, device: &Device) -> Result<(), DocumentError> {
        let mut violations = Violations::new();
        violations.unless(!self.candidates.is_empty(), "candidates", || Problem::Empty);
        for (index, id) in self.candidates.iter().enumerate() {
            let path = format!("candidates[{index}]");
            let mut nodes = device.manifest().thermal.nodes.iter();
            let known = nodes.any(|node| node.id == *id);
            violations.unless(known, &path, || unknown("node", id));
            let mut nodes = device.manifest().thermal.nodes.iter();
            let is_cavity =
                nodes.any(|node| node.id == *id && matches!(node.body, NodeBody::Cavity { .. }));
            violations.unless(!is_cavity, &path, || Problem::IsCavity {
                node: id.clone(),
                rule: "a thermometer needs a solid body",
            });
            let first = self.candidates.iter().position(|other| other == id);
            let first = first.unwrap_or(index);
            violations.unless(first == index, &path, || Problem::DuplicateId {
                first: format!("candidates[{first}]"),
            });
        }
        let some = self.most > 0 || self.known_loads.is_some();
        violations.unless(some, "most", || Problem::NonPhysical {
            value: 0.0,
            rule: "a correction without known loads needs a thermometer",
        });
        let possible = can_try_all(self.candidates.len(), self.most);
        violations.unless(possible, "most", || Problem::NonPhysical {
            value: self.most as f64,
            rule: "with so many candidates there are more than 100000 sets to try",
        });
        if let Some(loads) = &self.known_loads {
            loads.check("known_loads", &mut violations);
        }
        violations.above_zero(self.noise, "noise");
        self.conditions.check("conditions.", &mut violations);
        for (path, runs) in [("model_runs", self.model_runs), ("runs", self.runs)] {
            let possible = (1..=MOST_RUNS).contains(&runs);
            violations.unless(possible, path, || Problem::NonPhysical {
                value: runs.into(),
                rule: "it must be from 1 to 1000",
            });
            let states = runs.saturating_mul(self.conditions.states);
            violations.unless(!possible || states <= MOST_STATES_TO_FIT, path, || {
                Problem::NonPhysical {
                    value: states.into(),
                    rule: "times `conditions.states`, it must be at most 10000",
                }
            });
        }
        let possible = (FEWEST_DEVICES..=MOST_DEVICES).contains(&self.devices);
        violations.unless(possible, "devices", || Problem::NonPhysical {
            value: self.devices.into(),
            rule: "it must be from 10 to 10000",
        });
        violations.finish()
    }
}

/// What a correction from thermometers can be expected to achieve for a stereo measurement.
///
/// No real device is needed. The nominal device chooses the best [places](crate::Placement) for each number of thermometers. Then other devices are drawn from the ranges of the
/// manifest and play the real ones. An estimator is fitted, once to runs of the nominal device and once to runs of the drawn one,
/// and judged by new runs. The drawn devices obey the same equations as the model, so a real one will do worse.
///
/// What is left with a correction is computed to first order in the drift, as in [`Judgement::new`](crate::Judgement::new).
///
/// ```
/// use thermo_vision_device::Device;
/// use thermo_vision_study::{CompensationPlan, CompensationStudy, Conditions, Scenario};
///
/// let device = Device::from_json(include_str!("../../../examples/stereo-rig.json"))?;
/// let text = include_str!("../../../examples/stereo-rig-warm-room.json");
/// let plan = CompensationPlan {
///     candidates: ["camera_left", "camera_right", "board"].map(str::to_owned).to_vec(),
///     most: 2,
///     known_loads: None,
///     noise: 0.05,
///     conditions: Conditions {
///         room: [288.15, 308.15],
///         power: [0.7, 1.3],
///         duration: 14_400.0,
///         states: 4,
///     },
///     model_runs: 10,
///     runs: 1,
///     devices: 10,
///     seed: 0,
/// };
/// let study = CompensationStudy::new(&device, &Scenario::from_json(text)?, &plan)?;
///
/// // The best two need not contain the best one.
/// let sizes: Vec<_> = study.thermometers.iter().map(Vec::len).collect();
/// assert_eq!(sizes, [0, 1, 2]);
/// let depth = |spread: &thermo_vision_study::Spread| spread.median.z;
/// assert!(depth(&study.all_events.own_runs[2]) < 0.5 * depth(&study.all_events.before));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct CompensationStudy {
    /// What was asked for.
    pub plan: CompensationPlan,
    /// The points of the volume that both calibrated cameras see, in the frame of the scenario in metres.
    #[cfg_attr(feature = "schemars", schemars(with = "Vec<[f64; 3]>"))]
    pub points: Vec<Point3<f64>>,
    /// Number of points of the volume that are left out, because they are not in both images.
    pub unseen_points: usize,
    /// The best set of nodes for each number of thermometers, as the nominal model sees it. The position in the list is this number, so the first set is empty. The
    /// error for a number of thermometers in [`RemainingError`] belongs to the set at the same position. A set need not contain the smaller ones. Its nodes are in the order
    /// of [`CompensationPlan::candidates`], which says nothing about their use.
    pub thermometers: Vec<Vec<String>>,
    /// The sets that the nominal model chooses from a second, independent draw of its runs, in the same form. Where a set is another one, the choice for this number of
    /// thermometers depends on the draw. The same set twice does not prove that it never does. Nothing else in the study comes from them.
    pub repeated_choice: Vec<Vec<String>>,
    /// The error in the scenario itself: over its history if it has one, otherwise in its settled state.
    pub scenario: RemainingError,
    /// Loads of the scenario that no run reaches. No fit has seen them, so the error in the scenario comes from an extrapolation: it can
    /// be much larger than that in the runs, and grow with the number of thermometers.
    pub beyond_runs: Vec<BeyondRuns>,
    /// The error in new runs, for each kind of event.
    pub events: Vec<EventError>,
    /// The error over the runs of all events, each of them with the same weight.
    pub all_events: RemainingError,
    /// The part that does not repeat, from the scenario. `None` means unknown, not zero. It is not in any other number, and no
    /// correction removes it.
    pub non_repeatable: Option<NonRepeatable>,
    /// Number of drawn devices with a result.
    pub devices: u32,
    /// Number of drawn devices without one. They can be those with the largest errors.
    pub failed: u32,
    /// What went wrong with the first of them.
    pub first_failure: Option<String>,
    /// The assumed values of the manifest on which this can depend. A few may have no effect here, none is missing.
    pub assumed: Vec<AssumedInput>,
    /// Ids of the joints that are assumed to carry nothing. All others are assumed neither to slip nor to open.
    pub released_joints: Vec<String>,
    /// How good the fast model is that computed the devices, see [`Self::of_models`]. `None` if all comes from the thermal network.
    pub fast_model: Option<CorrectionCheck>,
    /// Reasons to trust the temperatures and motions less, for the nominal device in the scenario and in the runs of its correction. With a [fast
    /// model](Self::of_models), the slow one tells them, for the scenario and the two settled states that [`Self::of_models`] describes.
    pub thermal_warnings: Vec<Warning>,
    /// Reasons to trust the drift of the two cameras less, for the nominal device.
    pub optical_warnings: Vec<OpticsWarning>,
}

/// A load of the scenario that is outside of the range of all runs, for the nominal device.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct BeyondRuns {
    /// Id of the load: `ambient` or a heat source.
    pub load: String,
    /// Its value in the scenario that is farthest outside, in kelvin or watts.
    pub value: f64,
    /// Smallest and largest value in the runs.
    pub range: [f64; 2],
}

/// The error in a run that begins with this event.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct EventError {
    /// The event.
    pub event: Event,
    /// The error over the states of a run.
    pub error: RemainingError,
}

/// The error of a measured position before and after a correction, over the drawn devices.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct RemainingError {
    /// Without a correction.
    pub before: Spread,
    /// With an estimator from the nominal model. The position in the list is the number of thermometers, which sit where [`CompensationStudy::thermometers`] has them at this position. At 0, only the
    /// [known loads](CompensationPlan::known_loads) are used, or nothing is corrected.
    pub nominal_model: Vec<Spread>,
    /// With an estimator from runs of the device itself, in the same order.
    pub own_runs: Vec<Spread>,
}

/// How an error differs between devices. For each device it is the root of the mean square over states and points, along x, y and z in metres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct Spread {
    /// Half of the devices are better.
    #[cfg_attr(feature = "schemars", schemars(with = "[f64; 3]"))]
    pub median: Vector3<f64>,
    /// One device in ten is worse. Each axis is taken for itself.
    #[cfg_attr(feature = "schemars", schemars(with = "[f64; 3]"))]
    pub one_in_ten: Vector3<f64>,
}

impl Spread {
    /// The error together with a part that does not repeat. Both are independent, so the squares add up: the result is never below
    /// that part.
    #[must_use]
    pub fn with_non_repeatable(&self, part: &NonRepeatable) -> Self {
        let floor = Vector3::from(part.standard_deviation);
        let both = |error: &Vector3<f64>| error.zip_map(&floor, |a, b| (a * a + b * b).sqrt());
        Self {
            median: both(&self.median),
            one_in_ten: both(&self.one_in_ten),
        }
    }

    fn of(errors: &[Vector3<f64>]) -> Self {
        let at = |part: f64| {
            Vector3::from_fn(|axis, _| {
                let mut values: Vec<f64> = errors.iter().map(|error| error[axis]).collect();
                values.sort_by(f64::total_cmp);
                quantile(&values, part)
            })
        };
        Self {
            median: at(0.5),
            one_in_ten: at(0.9),
        }
    }
}

impl CompensationStudy {
    /// Tries a correction out.
    ///
    /// # Errors
    ///
    /// Those of [`Budget::new`](crate::Budget::new) as [`CompensationError::Study`], and those of [`Thermometers::new`](crate::Thermometers::new),
    /// [`Run::draw`](crate::Run::draw) and [`Placement::best`](crate::Placement::best); those of [`CompensationPlan::check`] as
    /// [`CompensationError::Invalid`]; and [`CompensationError::TooFewDevices`]. All nodes need a heat capacity.
    pub fn new(
        device: &Device,
        scenario: &Scenario,
        plan: &CompensationPlan,
    ) -> Result<Self, CompensationError> {
        let trial = Trial::new(device, scenario, plan)?;
        let network = |device: &Device, questions: &DeviceQuestions| {
            let model = trial.question.model(device)?;
            Ok((DeviceAnswers::of_network(&model, questions)?, None))
        };
        Ok(trial.carry_out(NonZeroUsize::MIN, &network)?.study)
    }

    /// As [`Self::new`], for a model of the device that is too slow for a study, such as finite elements, with a fast one in its place.
    ///
    /// The fast model plays all devices: the nominal one, whose runs choose the thermometers and give the correction from the model, and the random
    /// ones. So the whole study has one model of the physics, and only the numbers of the devices differ. The slow model checks it: in the scenario,
    /// for the nominal device and a few random ones that the study does not know. The rougher answers of the fast model play all devices once more, to
    /// see how far the numbers move. [`Self::fast_model`] tells both.
    ///
    /// The fast model need not know where its films and materials are valid. So [`Self::thermal_warnings`] come from the slow one, for the
    /// nominal device in the scenario and in two settled states: the warmest room with the largest powers, and the coldest room with all sources off.
    ///
    /// # Errors
    ///
    /// Those of [`Self::new`], [`CompensationError::NoTemperature`], and [`StudyError::OtherResponse`] for answers that do not fit the questions.
    /// If the slow model cannot compute a random device, this is no error.
    pub fn of_models<F, S>(
        device: &Device,
        scenario: &Scenario,
        plan: &CompensationPlan,
        models: &CompensationModels<F, S>,
    ) -> Result<Self, CompensationError>
    where
        F: Fn(&Device, &DeviceQuestions) -> Result<[DeviceAnswers; 2], StudyError> + Sync,
        S: Fn(&Device, &DeviceQuestions) -> Result<DeviceAnswers, StudyError> + Sync,
    {
        let trial = Trial::new(device, scenario, plan)?;
        let fast = |device: &Device, questions: &DeviceQuestions| {
            let [best, rough] = (models.fast)(device, questions)?;
            Ok((best, Some(rough)))
        };
        let found = trial.carry_out(models.fast_at_once, &fast)?;
        trial.check(found, fast, models)
    }
}
