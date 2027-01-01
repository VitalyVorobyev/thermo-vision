use nalgebra::{Point3, Vector3};
use serde::{Deserialize, Serialize};
use thermo_vision_device::{Device, DocumentError, NodeBody, Problem, read_json};
use thermo_vision_graph::{LinearModel, LoadPoint, Warning};
use thermo_vision_optics::{OpticsWarning, RigModel};

use crate::assumed::{Moment, assumed_inputs};
use crate::mean_square::MeanSquare;
use crate::propagation::quantile;
use crate::question::Question;
use crate::random::Generator;
use crate::trial::{error_after, error_before, error_from_noise, observe};
use crate::violations::{Violations, unknown};
use crate::{
    AssumedInput, CompensationError, Conditions, DriftEstimator, Event, KnownLoads, NonRepeatable,
    ObservedState, Placement, Run, Scenario, StudyError, Thermometers, random_device,
};

/// Fewer devices do not tell what one in ten exceeds.
const FEWEST_DEVICES: u32 = 10;

/// More do not tell it better than the ranges of the manifest are known.
const MOST_DEVICES: u32 = 10_000;

/// Limit of [`CompensationPlan::runs`].
const MOST_RUNS: u32 = 1000;

/// Limit of the number of states in all runs of one kind. A fit keeps all of them in memory.
const MOST_STATES_TO_FIT: u32 = 10_000;

/// How a correction from thermometers shall be tried out on the computer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct CompensationPlan {
    /// Ids of the nodes where a thermometer can sit, at least one and each of them once. Not in a cavity: a thermometer in its air also feels the
    /// radiation of the walls, so it is a lump with a surface of its own.
    pub candidates: Vec<String>,
    /// The most thermometers to use. It can be zero if there are known loads.
    pub most: usize,
    /// Loads that the correction can use in addition, if the device knows them.
    pub known_loads: Option<KnownLoads>,
    /// Standard deviation of a reading in kelvin, above zero.
    pub noise: f64,
    /// What the device may meet in use. The runs are drawn from it for the nominal device, and all drawn devices meet the same loads. If the room always has the same temperature, there are no events that
    /// change it.
    /// The fit sees this number of states in each run. The new runs that judge it are looked at four times as densely.
    pub conditions: Conditions,
    /// How many runs of each kind of event an estimator is fitted to, from 1 to 1000. Times the number of states in a run, it is at most 10000. One more of each judges it.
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
        if let Some(loads) = &self.known_loads {
            loads.check("known_loads", &mut violations);
        }
        violations.above_zero(self.noise, "noise");
        self.conditions.check("conditions.", &mut violations);
        let possible = (1..=MOST_RUNS).contains(&self.runs);
        violations.unless(possible, "runs", || Problem::NonPhysical {
            value: self.runs.into(),
            rule: "it must be from 1 to 1000",
        });
        let states = self.runs.saturating_mul(self.conditions.states);
        violations.unless(!possible || states <= MOST_STATES_TO_FIT, "runs", || {
            Problem::NonPhysical {
                value: states.into(),
                rule: "`runs` times `conditions.states` is at most 10000",
            }
        });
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
/// No real device is needed. The nominal device chooses the [places](Placement). Then other devices are drawn from the ranges of the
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
///     runs: 1,
///     devices: 10,
///     seed: 0,
/// };
/// let study = CompensationStudy::new(&device, &Scenario::from_json(text)?, &plan)?;
///
/// assert_eq!(study.thermometers.len(), 2);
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
    /// Ids of the nodes that were chosen, in the order of the choice.
    pub thermometers: Vec<String>,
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
    /// Reasons to trust the temperatures and motions less, for the nominal device in the scenario and in all runs.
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
    /// With an estimator from the nominal model. The position in the list is the number of thermometers. At 0, only the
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

/// What is the same for all devices.
struct Trial<'a> {
    nominal: &'a Device,
    question: Question<'a>,
    scenario: &'a Scenario,
    events: Vec<Event>,
    plan: &'a CompensationPlan,
}

/// An estimator and the positions of the readings that it uses. Without any, nothing is corrected.
struct Correction {
    readings: Vec<usize>,
    estimator: Option<DriftEstimator>,
}

/// The states of one device.
struct Observed {
    fit: Vec<ObservedState>,
    /// The scenario, then each event.
    judge: Vec<Vec<ObservedState>>,
    warnings: Vec<Warning>,
}

/// The errors of one device, for each case: the scenario and each event.
struct OfDevice {
    before: Vec<Vector3<f64>>,
    nominal_model: Vec<Vec<Vector3<f64>>>,
    own_runs: Vec<Vec<Vector3<f64>>>,
}

impl CompensationStudy {
    /// Tries a correction out.
    ///
    /// # Errors
    ///
    /// Those of [`Budget::new`](crate::Budget::new) as [`CompensationError::Study`], and those of [`Thermometers::new`], [`Run::draw`] and
    /// [`Placement::greedy`]; those of [`CompensationPlan::check`] as [`CompensationError::Invalid`]; and [`CompensationError::TooFewDevices`]. All nodes need a heat capacity.
    pub fn new(
        device: &Device,
        scenario: &Scenario,
        plan: &CompensationPlan,
    ) -> Result<Self, CompensationError> {
        let question = Question::new(device, scenario)?;
        plan.check(device)?;
        let too_few = |usable: u32, first: Option<String>| CompensationError::TooFewDevices {
            usable,
            // One failed device in ten is accepted, so that the result still stands for the ranges of the manifest.
            fewest: FEWEST_DEVICES.max(plan.devices - plan.devices / 10),
            first,
        };

        let mut events = Event::all(device);
        if plan.conditions.room[0] == plan.conditions.room[1] {
            events.retain(|event| !matches!(event, Event::RoomStep | Event::RoomRamp));
        }
        let trial = Trial {
            nominal: device,
            question,
            scenario,
            events,
            plan,
        };
        let mut generator = Generator::new(plan.seed);

        let model = trial.question.model(device)?;
        let response = model.response();
        let rig = RigModel::new(device, response).map_err(StudyError::from)?;
        let pair = trial.question.pair(&rig)?;
        let (points, unseen_points) = trial.question.points(&pair)?;
        let nominal = trial.observe(device, &model, &rig, &mut generator)?;
        let judge = nominal.judge[1..].concat();
        let placement = Placement::in_addition(
            trial.given(),
            &pair,
            &nominal.fit,
            &judge,
            &points,
            plan.noise,
            plan.most,
        )?;
        // The position of a node follows those of the known loads.
        let chosen: Vec<usize> = placement
            .steps
            .iter()
            .map(|step| step.thermometer)
            .collect();
        let from_model = trial.fits(&nominal.fit, &chosen)?;

        let mut errors = Vec::new();
        let (mut failed, mut first_failure) = (0, None);
        for _ in 0..plan.devices {
            // One number for each device, so that a failure does not change the devices after it.
            let seed = generator.seed();
            match trial.device(seed, &chosen, &from_model, &points) {
                Ok(found) => errors.push(found),
                Err(reason) => {
                    failed += 1;
                    first_failure.get_or_insert(reason);
                }
            }
        }
        let usable = plan.devices - failed;
        if usable < FEWEST_DEVICES || failed > plan.devices / 10 {
            return Err(too_few(usable, first_failure));
        }

        let spread = |of: &dyn Fn(&OfDevice) -> Vector3<f64>| {
            Spread::of(&errors.iter().map(of).collect::<Vec<_>>())
        };
        // `over` makes one number of those for all cases.
        let remaining = |over: &dyn Fn(&[Vector3<f64>]) -> Vector3<f64>| RemainingError {
            before: spread(&|device| over(&device.before)),
            nominal_model: (0..=chosen.len())
                .map(|set| spread(&|device| over(&device.nominal_model[set])))
                .collect(),
            own_runs: (0..=chosen.len())
                .map(|set| spread(&|device| over(&device.own_runs[set])))
                .collect(),
        };
        let events = trial.events.iter().enumerate();
        let events = events.map(|(index, event)| EventError {
            event: event.clone(),
            error: remaining(&|cases| cases[1 + index]),
        });
        let warnings = response.warnings.iter().cloned();
        Ok(Self {
            plan: plan.clone(),
            points,
            unseen_points,
            thermometers: chosen
                .iter()
                .map(|&position| plan.candidates[position - trial.given()].clone())
                .collect(),
            scenario: remaining(&|cases| cases[0]),
            beyond_runs: trial.beyond_runs(),
            events: events.collect(),
            all_events: remaining(&|cases| {
                let squares: Vector3<f64> = cases[1..].iter().map(|c| c.component_mul(c)).sum();
                (squares / (cases.len() - 1) as f64).map(f64::sqrt)
            }),
            non_repeatable: scenario.non_repeatable.clone(),
            devices: usable,
            failed,
            first_failure,
            assumed: assumed_inputs(device, Moment::OverTime),
            released_joints: response.released_joints.clone(),
            thermal_warnings: Warning::worst(warnings.chain(nominal.warnings)),
            optical_warnings: trial.question.optical_warnings(&rig),
        })
    }
}

impl Trial<'_> {
    /// The loads of the scenario over time for this device: what the scenario does not list stays as in the reference state of the device.
    fn history(&self, device: &Device) -> Vec<LoadPoint> {
        let loads = self.scenario.loads.of(device);
        match &self.scenario.history {
            Some(history) => history.of(device, loads),
            None => vec![LoadPoint { time: 0.0, loads }],
        }
    }

    fn beyond_runs(&self) -> Vec<BeyondRuns> {
        let conditions = &self.plan.conditions;
        let history = self.history(self.nominal);
        let sources = self.nominal.manifest().thermal.sources.iter().enumerate();
        let ambient: Vec<f64> = history
            .iter()
            .map(|p| p.loads.ambient_temperature)
            .collect();
        let mut loads = vec![("ambient".to_owned(), ambient, conditions.room)];
        for (index, source) in sources {
            let powers = history.iter().map(|point| point.loads.source_powers[index]);
            // Each source is off in some runs.
            let range = [0.0, conditions.power[1] * source.reference_power.value];
            loads.push((source.id.clone(), powers.collect(), range));
        }
        let mut beyond = Vec::new();
        for (load, values, range) in loads {
            let outside = |value: f64| (range[0] - value).max(value - range[1]);
            let farthest = values
                .into_iter()
                .max_by(|a, b| outside(*a).total_cmp(&outside(*b)));
            if let Some(value) = farthest.filter(|value| outside(*value) > 0.0) {
                beyond.push(BeyondRuns { load, value, range });
            }
        }
        beyond
    }

    /// The states of a device in the scenario and in its runs. Those for the fit and those to judge it are independent.
    fn observe(
        &self,
        device: &Device,
        model: &LinearModel<'_>,
        rig: &RigModel<'_>,
        generator: &mut Generator,
    ) -> Result<Observed, CompensationError> {
        let candidates: Vec<&str> = self.plan.candidates.iter().map(String::as_str).collect();
        let thermometers = Thermometers::new(rig, &candidates)?;
        let mut warnings = Vec::new();
        let mut over_time = |history: &[LoadPoint], times: &[f64]| {
            let (mut states, new) = observe(model, &thermometers, history, times)?;
            self.with_loads(device, history, times, &mut states);
            warnings.extend(new);
            Ok::<_, CompensationError>(states)
        };
        // The runs belong to the nominal device: every device meets loads of the same size.
        let mut in_runs = |events: &[Event], count, conditions: &Conditions| {
            let seed = generator.seed();
            let runs = Run::draw_checked(self.nominal, events, conditions, count, seed)?;
            let states = runs.iter().map(|run| over_time(&run.history, &run.times));
            Ok::<_, CompensationError>(states.collect::<Result<Vec<_>, _>>()?.concat())
        };
        let conditions = &self.plan.conditions;
        let fit = in_runs(&self.events, self.plan.runs, conditions)?;
        // The error is large for a short time after an event. In a single run, a few states would meet or miss it by chance.
        let sections = 4 * (conditions.states - 1);
        let densely = Conditions {
            states: sections + 1,
            ..conditions.clone()
        };
        let mut judge = vec![Vec::new()];
        for event in &self.events {
            judge.push(in_runs(std::slice::from_ref(event), 1, &densely)?);
        }
        let settled = model.full(&self.scenario.loads.of(device));
        let settled = settled.map_err(StudyError::from)?;
        judge[0] = match &self.scenario.history {
            Some(history) => over_time(&self.history(device), &history.times)?,
            None => {
                let state = thermometers.observe(&settled.temperatures, &settled.motions)?;
                let (mut states, history) = ([state], self.history(device));
                self.with_loads(device, &history, &[history[0].time], &mut states);
                states.to_vec()
            }
        };
        warnings.extend(settled.warnings);
        Ok(Observed {
            fit,
            judge,
            warnings,
        })
    }

    /// The number of readings that are no thermometers on the device. They are the first ones of each state.
    fn given(&self) -> usize {
        let loads = self.plan.known_loads.as_ref();
        loads.map_or(0, |loads| loads.count(self.nominal))
    }

    /// The corrections with none, the first, the first two, … of the chosen thermometers.
    fn fits(
        &self,
        states: &[ObservedState],
        chosen: &[usize],
    ) -> Result<Vec<Correction>, CompensationError> {
        let of_first = |count: usize| {
            let readings: Vec<usize> = (0..self.given())
                .chain(chosen[..count].iter().copied())
                .collect();
            let estimator = match readings.len() {
                0 => None,
                _ => Some(DriftEstimator::fit(
                    &only(states, &readings)?,
                    self.plan.noise,
                )?),
            };
            Ok(Correction {
                readings,
                estimator,
            })
        };
        (0..=chosen.len()).map(of_first).collect()
    }

    /// Puts what the known loads show in front of the readings of the states at these times.
    fn with_loads(
        &self,
        device: &Device,
        history: &[LoadPoint],
        times: &[f64],
        states: &mut [ObservedState],
    ) {
        if let Some(loads) = &self.plan.known_loads {
            let known = loads.readings(device, history, times, self.plan.noise);
            for (state, mut readings) in states.iter_mut().zip(known) {
                readings.append(&mut state.readings);
                state.readings = readings;
            }
        }
    }

    /// Draws a device and corrects it. The error is a text, since it does not stop the study.
    fn device(
        &self,
        seed: u64,
        chosen: &[usize],
        from_model: &[Correction],
        points: &[Point3<f64>],
    ) -> Result<OfDevice, String> {
        let device = random_device(self.nominal, seed).map_err(|error| error.to_string())?;
        let errors = || -> Result<OfDevice, CompensationError> {
            let model = self.question.model(&device)?;
            let rig = RigModel::new(&device, model.response()).map_err(StudyError::from)?;
            let pair = self.question.pair(&rig)?;
            let observed = self.observe(&device, &model, &rig, &mut Generator::new(seed))?;
            let own = self.fits(&observed.fit, chosen)?;
            let mean_square = MeanSquare::new(&pair, points)?;
            // Without a correction, the error has no approximation.
            let before = observed.judge.iter();
            let before = before.map(|states| error_before(&pair, states, points));
            let before = before.collect::<Result<Vec<_>, _>>()?;
            let judge = |corrections: &[Correction]| {
                let of_set = |Correction {
                                  readings,
                                  estimator,
                              }: &Correction| {
                    let Some(estimator) = estimator else {
                        return Ok(before.clone());
                    };
                    let noise = error_from_noise(&mean_square, estimator, self.plan.noise)?;
                    let of_case = |states: &Vec<ObservedState>| {
                        let after = error_after(&mean_square, estimator, &only(states, readings)?)?;
                        Ok(after.zip_map(&noise, |a, b| (a * a + b * b).sqrt()))
                    };
                    observed.judge.iter().map(of_case).collect()
                };
                let sets = corrections.iter().map(of_set);
                sets.collect::<Result<_, CompensationError>>()
            };
            let (nominal_model, own_runs) = (judge(from_model)?, judge(&own)?);
            Ok(OfDevice {
                before,
                nominal_model,
                own_runs,
            })
        };
        errors().map_err(|error| error.to_string())
    }
}

fn only(
    states: &[ObservedState],
    thermometers: &[usize],
) -> Result<Vec<ObservedState>, CompensationError> {
    states
        .iter()
        .map(|state| state.only(thermometers))
        .collect()
}
