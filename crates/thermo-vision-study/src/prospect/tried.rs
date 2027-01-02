//! How a [`CompensationStudy`] is carried out.

use std::num::NonZeroUsize;

use nalgebra::{Point3, Vector3};
use thermo_vision_device::Device;
use thermo_vision_graph::{LoadPoint, Warning};
use thermo_vision_optics::RigModel;

use super::{BeyondRuns, CompensationStudy, EventError, FEWEST_DEVICES, RemainingError, Spread};
use crate::assumed::{Moment, assumed_inputs};
use crate::mean_square::MeanSquare;
use crate::placement::only;
use crate::question::Question;
use crate::random::Generator;
use crate::several::for_each;
use crate::trial::{error_after, error_before, error_from_noise, states};
use crate::{
    CompensationError, CompensationPlan, Conditions, DeviceAnswers, DeviceQuestions,
    DriftEstimator, Event, ObservedState, Placement, Run, RunQuestion, Scenario, StereoPair,
    StudyError, Thermometers, random_device,
};

/// Makes the second draw of the runs of the nominal model independent of the first. The number is arbitrary.
const SECOND_DRAW: u64 = 0x0061_6761_696e;

/// What is the same for all devices.
pub(super) struct Trial<'a> {
    pub(super) nominal: &'a Device,
    pub(super) question: Question<'a>,
    scenario: &'a Scenario,
    events: Vec<Event>,
    pub(super) plan: &'a CompensationPlan,
}

/// The answers of a model for a device, and those of a rougher version of it if there is one.
pub(super) type Answers = (DeviceAnswers, Option<DeviceAnswers>);

/// A study, and what its check needs in addition.
pub(super) struct CarriedOut {
    pub(super) study: CompensationStudy,
    pub(super) nominal: Nominal,
    pub(super) rough: Option<Rough>,
}

/// What the study would say with the rougher answers of its model for all devices, for the same thermometers.
pub(super) struct Rough {
    /// The sets that it would choose instead, as in [`CompensationStudy::thermometers`].
    pub(super) thermometers: Vec<Vec<String>>,
    /// The errors in the order of [`CompensationStudy::cases`].
    pub(super) cases: Vec<RemainingError>,
    /// The largest difference of a reading of the chosen thermometers, over all devices.
    pub(super) readings: f64,
}

/// What the study knows of the nominal device.
pub(super) struct Nominal {
    pub(super) asked: Asked,
    pub(super) answers: DeviceAnswers,
    /// As in [`Observed`].
    pub(super) judge: Vec<Vec<ObservedState>>,
    /// The chosen set for each number of thermometers, as positions among the readings. The first one is empty.
    chosen: Vec<Vec<usize>>,
    /// One for each set.
    pub(super) corrections: Vec<Correction>,
    /// Those that follow from the rougher answers, if there are any.
    rough_corrections: Option<Vec<Correction>>,
    points: Vec<Point3<f64>>,
}

/// An estimator and the positions of the readings that it uses. Without any, nothing is corrected.
pub(super) struct Correction {
    readings: Vec<usize>,
    estimator: Option<DriftEstimator>,
}

/// What a model is asked about a device. The first runs are for the fit, then come those that judge it, event by event, and then the history of the scenario if it has one.
pub(super) struct Asked {
    pub(super) questions: DeviceQuestions,
    /// Number of runs for the fit.
    fit: usize,
    /// Number of runs of each event to judge it.
    judge: usize,
}

/// The states of one device.
struct Observed {
    fit: Vec<ObservedState>,
    /// For each case: the scenario, then each event with all its runs, one after the other.
    judge: Vec<Vec<ObservedState>>,
    warnings: Vec<Warning>,
}

/// The errors of one device, for each case. Those with a correction have a list for each number of thermometers.
struct Errors {
    before: Vec<Vector3<f64>>,
    nominal_model: Vec<Vec<Vector3<f64>>>,
    own_runs: Vec<Vec<Vector3<f64>>>,
}

/// What a model says about one device.
pub(super) struct OfDevice {
    errors: Errors,
    /// The same from the rougher answers, with the largest difference of a reading, if there are any.
    rough: Option<(Errors, f64)>,
    /// How far another model is from the one that computed the errors, if there is one.
    pub(super) apart: Option<Apart>,
}

/// The states of another model for some of the cases, each with its position.
pub(super) type Cases = Vec<(usize, Vec<ObservedState>)>;

/// How far two models of one device are apart.
pub(super) struct Apart {
    /// The largest difference of a reading of the chosen thermometers.
    pub(super) readings: f64,
    /// Without any correction.
    pub(super) before: Differences,
    pub(super) nominal_model: Vec<Differences>,
    pub(super) own_runs: Vec<Differences>,
}

/// The difference of what is left after a correction in the cases that were compared, each with its position.
pub(super) type Differences = Vec<(usize, Vector3<f64>)>;

/// Why there are no errors of a device, in words, since this does not stop the study.
pub(super) enum Failure {
    /// The model that computes the errors, or the optics that follow from it.
    Itself(String),
    /// The rougher answers, or the other model.
    Other(String),
}

impl<'a> Trial<'a> {
    pub(super) fn new(
        device: &'a Device,
        scenario: &'a Scenario,
        plan: &'a CompensationPlan,
    ) -> Result<Self, CompensationError> {
        let question = Question::new(device, scenario)?;
        plan.check(device)?;
        let mut events = Event::all(device);
        if plan.conditions.room[0] == plan.conditions.room[1] {
            events.retain(|event| !matches!(event, Event::RoomStep | Event::RoomRamp));
        }
        Ok(Self {
            nominal: device,
            question,
            scenario,
            events,
            plan,
        })
    }

    /// The study with one model, for `at_once` random devices at the same time.
    pub(super) fn carry_out(
        &self,
        at_once: NonZeroUsize,
        model: &(impl Fn(&Device, &DeviceQuestions) -> Result<Answers, StudyError> + Sync),
    ) -> Result<CarriedOut, CompensationError> {
        let (device, plan) = (self.nominal, self.plan);
        let mut generator = Generator::new(plan.seed);

        let runs = [plan.model_runs; 2];
        let asked = self.ask(device, runs, &mut generator)?;
        let (answers, rough) = model(device, &asked.questions)?;
        let observed = self.observe(device, &asked, &answers)?;
        let response = &answers.response;
        let rig = RigModel::new(device, response).map_err(StudyError::from)?;
        let pair = self.question.pair(&rig)?;
        let (points, unseen_points) = self.question.points(&pair)?;
        let chosen = self.choose(&pair, &observed, &points)?;
        let thermometers = self.names(&chosen);
        let repeated_choice = {
            let mut generator = Generator::new(plan.seed ^ SECOND_DRAW);
            let asked = self.ask(device, runs, &mut generator)?;
            let (answers, _) = model(device, &asked.questions)?;
            let observed = self.observe(device, &asked, &answers)?;
            self.names(&self.choose(&pair, &observed, &points)?)
        };
        let optical_warnings = self.question.optical_warnings(&rig);
        let (mut rough_thermometers, mut rough_corrections) = (None, None);
        if let Some(rough) = rough {
            let observed = self.observe(device, &asked, &rough)?;
            let rig = RigModel::new(device, &rough.response).map_err(StudyError::from)?;
            let choice = self.choose(&self.question.pair(&rig)?, &observed, &points)?;
            rough_thermometers = Some(self.names(&choice));
            rough_corrections = Some(self.fits(&observed.fit, &chosen)?);
        }
        let nominal = Nominal {
            corrections: self.fits(&observed.fit, &chosen)?,
            rough_corrections,
            judge: observed.judge,
            asked,
            answers,
            chosen,
            points,
        };

        // One number for each device, so that a failure does not change the devices after it.
        let seeds: Vec<u64> = (0..plan.devices).map(|_| generator.seed()).collect();
        let found = for_each(&seeds, at_once, |&seed| {
            self.device(seed, &nominal, model, |_, _| Ok(None))
        });
        let (mut errors, mut rough_errors, mut readings) = (Vec::new(), Vec::new(), 0.0_f64);
        let (mut failed, mut first_failure) = (0, None);
        for found in found {
            match found {
                Ok(found) => {
                    errors.push(found.errors);
                    if let Some((errors, difference)) = found.rough {
                        rough_errors.push(errors);
                        readings = readings.max(difference);
                    }
                }
                Err(Failure::Itself(reason) | Failure::Other(reason)) => {
                    failed += 1;
                    first_failure.get_or_insert(reason);
                }
            }
        }
        let usable = plan.devices - failed;
        if usable < FEWEST_DEVICES || failed > plan.devices / 10 {
            return Err(CompensationError::TooFewDevices {
                usable,
                // One failed device in ten is accepted, so that the result still stands for the ranges of the manifest.
                fewest: FEWEST_DEVICES.max(plan.devices - plan.devices / 10),
                first: first_failure,
            });
        }

        let mut cases = self.cases(&errors);
        let (scenario, all_events) = (cases.remove(0), cases.pop());
        let all_events = all_events.expect("a study has one more case for all events");
        let events = self
            .events
            .iter()
            .zip(cases)
            .map(|(event, error)| EventError {
                event: event.clone(),
                error,
            });
        let rough = rough_thermometers.map(|thermometers| Rough {
            thermometers,
            cases: self.cases(&rough_errors),
            readings,
        });
        let response = &nominal.answers.response;
        let warnings = response.warnings.iter().cloned();
        let study = CompensationStudy {
            plan: plan.clone(),
            points: nominal.points.clone(),
            unseen_points,
            thermometers,
            repeated_choice,
            scenario,
            beyond_runs: self.beyond_runs(),
            events: events.collect(),
            all_events,
            non_repeatable: self.scenario.non_repeatable.clone(),
            devices: usable,
            failed,
            first_failure,
            fast_model: None,
            assumed: assumed_inputs(device, Moment::OverTime),
            released_joints: response.released_joints.clone(),
            thermal_warnings: Warning::worst(warnings.chain(observed.warnings)),
            optical_warnings,
        };
        Ok(CarriedOut {
            study,
            nominal,
            rough,
        })
    }

    /// The best set for each number of thermometers, beginning with none: positions among the readings.
    fn choose(
        &self,
        pair: &StereoPair<'_, '_>,
        observed: &Observed,
        points: &[Point3<f64>],
    ) -> Result<Vec<Vec<usize>>, CompensationError> {
        let placement = Placement::in_addition(
            self.given(),
            pair,
            &observed.fit,
            &observed.judge[1..].concat(),
            points,
            self.plan.noise,
            self.plan.most,
        )?;
        let sets = placement.sets.into_iter().map(|set| set.thermometers);
        Ok(std::iter::once(Vec::new()).chain(sets).collect())
    }

    /// The nodes of these readings, which follow those of the known loads.
    fn names(&self, chosen: &[Vec<usize>]) -> Vec<Vec<String>> {
        let name = |&position: &usize| self.plan.candidates[position - self.given()].clone();
        let sets = chosen.iter();
        sets.map(|set| set.iter().map(name).collect()).collect()
    }

    /// The errors of some devices in the scenario, for each event, and for all events together.
    fn cases(&self, errors: &[Errors]) -> Vec<RemainingError> {
        let spread = |of: &dyn Fn(&Errors) -> Vector3<f64>| {
            Spread::of(&errors.iter().map(of).collect::<Vec<_>>())
        };
        let sets = errors.first().map_or(0, |device| device.own_runs.len());
        // `over` makes one number of those for all cases.
        let remaining = |over: &dyn Fn(&[Vector3<f64>]) -> Vector3<f64>| RemainingError {
            before: spread(&|device| over(&device.before)),
            nominal_model: (0..sets)
                .map(|set| spread(&|device| over(&device.nominal_model[set])))
                .collect(),
            own_runs: (0..sets)
                .map(|set| spread(&|device| over(&device.own_runs[set])))
                .collect(),
        };
        let single = (0..=self.events.len()).map(|case| remaining(&|cases| cases[case]));
        let all_events = remaining(&|cases| {
            let squares: Vector3<f64> = cases[1..].iter().map(|c| c.component_mul(c)).sum();
            (squares / (cases.len() - 1) as f64).map(f64::sqrt)
        });
        single.chain([all_events]).collect()
    }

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

    /// Draws the runs of a device. Of each event, the first number is for the fit and the second to judge it. Both are independent.
    fn ask(
        &self,
        device: &Device,
        [fit, judge]: [u32; 2],
        generator: &mut Generator,
    ) -> Result<Asked, CompensationError> {
        // The runs belong to the nominal device: every device meets loads of the same size.
        let mut draw = |events: &[Event], count, conditions: &Conditions| {
            let seed = generator.seed();
            let runs = Run::draw_checked(self.nominal, events, conditions, count, seed)?;
            let runs = runs.into_iter().map(|run| RunQuestion {
                history: run.history,
                times: run.times,
            });
            Ok::<Vec<_>, CompensationError>(runs.collect())
        };
        let conditions = &self.plan.conditions;
        let mut runs = draw(&self.events, fit, conditions)?;
        let fit = runs.len();
        // The error is large for a short time after an event. In a single run, a few states would meet or miss it by chance.
        let sections = 4 * (conditions.states - 1);
        let densely = Conditions {
            states: sections + 1,
            ..conditions.clone()
        };
        for event in &self.events {
            runs.extend(draw(std::slice::from_ref(event), judge, &densely)?);
        }
        if let Some(history) = &self.scenario.history {
            runs.push(RunQuestion {
                history: self.history(device),
                times: history.times.clone(),
            });
        }
        let settled = self.scenario.loads.of(device);
        let questions = DeviceQuestions { settled, runs };
        Ok(Asked {
            questions,
            fit,
            judge: judge as usize,
        })
    }

    /// The states of a device in all runs and in the scenario, from the answers to [`Self::ask`].
    fn observe(
        &self,
        device: &Device,
        asked: &Asked,
        answers: &DeviceAnswers,
    ) -> Result<Observed, CompensationError> {
        let (mut runs, settled, warnings) = self.seen(device, &asked.questions, answers)?;
        let of_scenario = match &self.scenario.history {
            Some(_) => runs.pop().unwrap_or_default(),
            None => settled,
        };
        let judge = runs.split_off(asked.fit);
        let judge = judge.chunks(asked.judge).map(<[_]>::concat);
        let judge = std::iter::once(of_scenario).chain(judge).collect();
        Ok(Observed {
            fit: runs.concat(),
            judge,
            warnings,
        })
    }

    /// The states in each run and the settled one, with the readings of all inputs of a correction, and the warnings about them.
    #[allow(clippy::type_complexity)]
    fn seen(
        &self,
        device: &Device,
        questions: &DeviceQuestions,
        answers: &DeviceAnswers,
    ) -> Result<(Vec<Vec<ObservedState>>, Vec<ObservedState>, Vec<Warning>), CompensationError>
    {
        let response = &answers.response;
        self.question.check_response(device, response)?;
        let other = |what: String| StudyError::OtherResponse { what };
        let (found, needed) = (answers.runs.len(), questions.runs.len());
        if found != needed {
            return Err(other(format!("it has {found} runs instead of {needed}")).into());
        }
        let candidates = &self.plan.candidates;
        if let Some(node) = candidates.iter().find(|id| !response.node_ids.contains(id)) {
            let node = node.clone();
            return Err(CompensationError::NoTemperature { node });
        }
        let candidates: Vec<&str> = candidates.iter().map(String::as_str).collect();
        let rig = RigModel::new(device, response).map_err(StudyError::from)?;
        let thermometers = Thermometers::new(&rig, &candidates)?;

        let mut warnings = Vec::new();
        let mut runs = Vec::with_capacity(needed);
        for (run, course) in questions.runs.iter().zip(&answers.runs) {
            let needed = run.times.len();
            for found in [course.temperatures.len(), course.motions.len()] {
                if found != needed {
                    let what = format!("a run has {found} states instead of {needed}");
                    return Err(other(what).into());
                }
            }
            let mut states = states(&thermometers, course)?;
            self.with_loads(device, &run.history, &run.times, &mut states);
            runs.push(states);
            warnings.extend(course.warnings.iter().cloned());
        }
        let settled = &answers.settled;
        let mut state = [thermometers.observe(&settled.temperatures, &settled.motions)?];
        let constant = [LoadPoint {
            time: 0.0,
            loads: questions.settled.clone(),
        }];
        self.with_loads(device, &constant, &[0.0], &mut state);
        warnings.extend(settled.warnings.iter().cloned());
        Ok((runs, state.to_vec(), warnings))
    }

    /// The number of readings that are no thermometers on the device. They are the first ones of each state.
    fn given(&self) -> usize {
        let loads = self.plan.known_loads.as_ref();
        loads.map_or(0, |loads| loads.count(self.nominal))
    }

    /// One correction for each of the chosen sets.
    fn fits(
        &self,
        states: &[ObservedState],
        chosen: &[Vec<usize>],
    ) -> Result<Vec<Correction>, CompensationError> {
        let of_set = |set: &Vec<usize>| {
            let readings: Vec<usize> = (0..self.given()).chain(set.iter().copied()).collect();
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
        chosen.iter().map(of_set).collect()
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

    /// Draws a device and corrects it. `other` gives the states of another model to compare with, if there is one.
    pub(super) fn device(
        &self,
        seed: u64,
        nominal: &Nominal,
        model: impl Fn(&Device, &DeviceQuestions) -> Result<Answers, StudyError>,
        other: impl Fn(&Device, &Asked) -> Result<Option<Cases>, CompensationError>,
    ) -> Result<OfDevice, Failure> {
        let itself = |error: CompensationError| Failure::Itself(error.to_string());
        let by_other = |error: CompensationError| Failure::Other(error.to_string());
        let device = random_device(self.nominal, seed)
            .map_err(|error| Failure::Itself(error.to_string()))?;
        let asked = self
            .ask(&device, [self.plan.runs, 1], &mut Generator::new(seed))
            .map_err(itself)?;
        let (answers, rough) =
            model(&device, &asked.questions).map_err(|error| itself(error.into()))?;
        let observed = self.observe(&device, &asked, &answers).map_err(itself)?;
        let own = self.fits(&observed.fit, &nominal.chosen).map_err(itself)?;
        let errors = self
            .errors(
                &device,
                &answers,
                &observed,
                &nominal.corrections,
                &own,
                nominal,
            )
            .map_err(itself)?;

        let of_rough = |answers: &DeviceAnswers, corrections: &[Correction]| {
            let found = self.observe(&device, &asked, answers)?;
            let own = self.fits(&found.fit, &nominal.chosen)?;
            let errors = self.errors(&device, answers, &found, corrections, &own, nominal)?;
            let states = observed.judge.iter().flatten();
            let pairs = states.zip(found.judge.iter().flatten());
            let pairs = pairs.map(|(one, other)| minus(one, other));
            Ok((errors, nominal.largest_reading(pairs)))
        };
        let rough = match (&rough, &nominal.rough_corrections) {
            (Some(rough), Some(corrections)) => {
                Some(of_rough(rough, corrections).map_err(by_other)?)
            }
            _ => None,
        };
        let apart = other(&device, &asked).and_then(|cases| {
            let apart =
                |cases| self.apart(&device, &answers, &observed.judge, &cases, &own, nominal);
            cases.map(apart).transpose()
        });
        Ok(OfDevice {
            errors,
            rough,
            apart: apart.map_err(by_other)?,
        })
    }

    /// The errors of a device whose states are observed, with the correction from the nominal model and its `own`.
    fn errors(
        &self,
        device: &Device,
        answers: &DeviceAnswers,
        observed: &Observed,
        nominal_model: &[Correction],
        own: &[Correction],
        nominal: &Nominal,
    ) -> Result<Errors, CompensationError> {
        let rig = RigModel::new(device, &answers.response).map_err(StudyError::from)?;
        let pair = self.question.pair(&rig)?;
        let mean_square = MeanSquare::new(&pair, &nominal.points)?;
        // Without a correction, the error has no approximation.
        let before = observed.judge.iter();
        let before = before.map(|states| error_before(&pair, states, &nominal.points));
        let before = before.collect::<Result<Vec<_>, _>>()?;
        let judge = |corrections: &[Correction]| {
            let of_set = |correction: &Correction| {
                let Some(estimator) = &correction.estimator else {
                    return Ok(before.clone());
                };
                let noise = error_from_noise(&mean_square, estimator, self.plan.noise)?;
                let of_case = |states: &Vec<ObservedState>| {
                    let states = only(states, &correction.readings)?;
                    let after = error_after(&mean_square, estimator, &states)?;
                    Ok(after.zip_map(&noise, |a, b| (a * a + b * b).sqrt()))
                };
                observed.judge.iter().map(of_case).collect()
            };
            let sets = corrections.iter().map(of_set);
            sets.collect::<Result<_, CompensationError>>()
        };
        Ok(Errors {
            nominal_model: judge(nominal_model)?,
            own_runs: judge(own)?,
            before,
        })
    }

    /// The states of a slow model in the scenario. Without a history, a run with the first event follows, since a settled state says nothing about the way there.
    /// `also` has further questions, for the warnings alone.
    pub(super) fn by_slow(
        &self,
        device: &Device,
        asked: &Asked,
        slow: impl Fn(&Device, &DeviceQuestions) -> Result<DeviceAnswers, StudyError>,
        also: Vec<RunQuestion>,
    ) -> Result<(Cases, Vec<Warning>), CompensationError> {
        let has_history = self.scenario.history.is_some();
        let run = match has_history {
            true => asked.questions.runs.last(),
            false => asked.questions.runs.get(asked.fit),
        };
        let questions = DeviceQuestions {
            settled: asked.questions.settled.clone(),
            runs: run.into_iter().cloned().chain(also).collect(),
        };
        let answers = slow(device, &questions)?;
        let (runs, settled, warnings) = self.seen(device, &questions, &answers)?;
        let of_response = answers.response.warnings.iter().cloned();
        let warnings = Warning::worst(of_response.chain(warnings));
        let followed = runs.into_iter().take(run.into_iter().count());
        let cases = if has_history {
            followed.map(|states| (0, states)).collect()
        } else {
            let first = followed.map(|states| (1, states));
            std::iter::once((0, settled)).chain(first).collect()
        };
        Ok((cases, warnings))
    }

    /// As [`Self::device`], for the nominal one, whose errors are not in the study.
    pub(super) fn nominal_apart(
        &self,
        nominal: &Nominal,
        cases: &Cases,
    ) -> Result<Apart, CompensationError> {
        let (answers, own) = (&nominal.answers, &nominal.corrections);
        self.apart(self.nominal, answers, &nominal.judge, cases, own, nominal)
    }

    /// Compares two models of one device with each other. Both get the same corrections: that from the nominal model and its `own`.
    fn apart(
        &self,
        device: &Device,
        answers: &DeviceAnswers,
        judge: &[Vec<ObservedState>],
        cases: &Cases,
        own: &[Correction],
        nominal: &Nominal,
    ) -> Result<Apart, CompensationError> {
        let rig = RigModel::new(device, &answers.response).map_err(StudyError::from)?;
        let pair = self.question.pair(&rig)?;
        let mean_square = MeanSquare::new(&pair, &nominal.points)?;
        let pairs = cases.iter().map(|(case, others)| {
            let pairs = judge[*case].iter().zip(others);
            (*case, pairs.map(|(one, other)| minus(one, other)).collect())
        });
        let pairs: Cases = pairs.collect();
        let of_set = |correction: Option<&Correction>| {
            let of_case = |(case, states): &(usize, Vec<ObservedState>)| {
                let correction = correction.and_then(|it| Some((it, it.estimator.as_ref()?)));
                let left = match correction {
                    Some((correction, estimator)) => {
                        let states = only(states, &correction.readings)?;
                        error_after(&mean_square, estimator, &states)?
                    }
                    None => {
                        let of_state = states.iter().map(|it| mean_square.of(&it.drifts, None));
                        let sum = of_state.sum::<Result<Vector3<f64>, _>>()?;
                        (sum / states.len() as f64).map(f64::sqrt)
                    }
                };
                Ok::<_, CompensationError>((*case, left))
            };
            pairs
                .iter()
                .map(of_case)
                .collect::<Result<Differences, _>>()
        };
        let of = |corrections: &[Correction]| {
            let sets = corrections.iter().map(|it| of_set(Some(it)));
            sets.collect::<Result<Vec<_>, _>>()
        };
        Ok(Apart {
            readings: nominal.largest_reading(pairs.iter().flat_map(|(_, states)| states)),
            before: of_set(None)?,
            nominal_model: of(&nominal.corrections)?,
            own_runs: of(own)?,
        })
    }
}

impl Nominal {
    /// The largest magnitude of a reading of a thermometer that is in one of the chosen sets.
    fn largest_reading(
        &self,
        states: impl Iterator<Item = impl std::borrow::Borrow<ObservedState>>,
    ) -> f64 {
        let of_state = |state: &ObservedState| {
            let chosen = self.chosen.iter().flatten();
            let readings = chosen.map(|&thermometer| state.readings[thermometer].abs());
            readings.fold(0.0, f64::max)
        };
        states
            .map(|state| of_state(state.borrow()))
            .fold(0.0, f64::max)
    }
}

/// The difference of two states. An estimator is linear, so what it leaves of the difference is the difference of what it leaves.
fn minus(one: &ObservedState, other: &ObservedState) -> ObservedState {
    one.plus(other, -1.0)
}

#[cfg(test)]
mod tests {
    use thermo_vision_device::NodeBody;

    use super::*;
    use crate::{Judgement, KnownLoads};

    /// The sets of each example are the best ones, next to all others one by one, with all states and by the parts that anybody can use.
    #[test]
    fn the_best_of_all_sets() {
        macro_rules! example {
            ($device:literal, $scenario:literal) => {
                (
                    include_str!(concat!("../../../../examples/", $device)),
                    include_str!(concat!("../../../../examples/", $scenario)),
                )
            };
        }
        let loads = KnownLoads {
            ambient_noise: 0.2,
            power_noise: 0.1,
            memory: vec![300.0, 1200.0, 4800.0],
        };
        let rig = example!("stereo-rig.json", "stereo-rig-warm-room.json");
        let mut compared = 0;
        for ((device, scenario), power, known_loads) in [
            (rig, 1.3, None),
            (rig, 1.3, Some(loads)),
            (
                example!("closed-frame.json", "closed-frame-full-power.json"),
                6.0,
                None,
            ),
            (
                example!("closed-housing.json", "closed-housing-full-power.json"),
                3.0,
                None,
            ),
            (
                example!("camera-box.json", "camera-box-full-power.json"),
                3.0,
                None,
            ),
        ] {
            let device = Device::from_json(device).unwrap();
            let mut scenario = Scenario::from_json(scenario).unwrap();
            scenario.volume.points = [2, 2, 2];
            let nodes = device.manifest().thermal.nodes.iter();
            let solid = nodes.filter(|node| !matches!(node.body, NodeBody::Cavity { .. }));
            let plan = CompensationPlan {
                candidates: solid.map(|node| node.id.clone()).collect(),
                most: 4,
                known_loads,
                noise: 0.05,
                conditions: Conditions {
                    room: [288.15, 308.15],
                    power: [0.5, power],
                    duration: 14_400.0,
                    states: 4,
                },
                model_runs: 2,
                runs: 1,
                devices: 10,
                seed: 0,
            };
            let trial = Trial::new(&device, &scenario, &plan).unwrap();
            let asked = trial.ask(&device, [2; 2], &mut Generator::new(7)).unwrap();
            let model = trial.question.model(&device).unwrap();
            let answers = DeviceAnswers::of_network(&model, &asked.questions).unwrap();
            let observed = trial.observe(&device, &asked, &answers).unwrap();
            let rig = RigModel::new(&device, &answers.response).unwrap();
            let pair = trial.question.pair(&rig).unwrap();
            let (points, _) = trial.question.points(&pair).unwrap();
            let chosen = trial.choose(&pair, &observed, &points).unwrap();
            assert_eq!((chosen.len(), chosen[0].len()), (5, 0));

            let given = trial.given();
            assert_eq!(given > 0, plan.known_loads.is_some());
            let judge = observed.judge[1..].concat();
            let error = |bits: usize| {
                let places = (0..plan.candidates.len()).filter(|place| bits >> place & 1 == 1);
                let readings: Vec<usize> = (0..given).chain(places.map(|it| given + it)).collect();
                let [fit, judge] = [&observed.fit, &judge].map(|states| {
                    let states = states.iter().map(|state| state.only(&readings));
                    states.collect::<Result<Vec<_>, _>>().unwrap()
                });
                let estimator = DriftEstimator::fit(&fit, plan.noise).unwrap();
                let judgement = Judgement::new(&pair, &estimator, &judge, &points, plan.noise);
                judgement.unwrap().remaining().norm()
            };
            for (count, set) in (0_u32..).zip(&chosen).skip(1) {
                assert!(set.len() == count as usize && set.is_sorted());
                let bits: usize = set.iter().map(|it| 1 << (it - given)).sum();
                let found = error(bits);
                let others = 0..1_usize << plan.candidates.len();
                let others = others.filter(|it| it.count_ones() == count && *it != bits);
                let second = others.map(error).fold(f64::INFINITY, f64::min);
                // Rounding may choose between two that are equal, but no more.
                assert!(found <= second * (1.0 + 1e-9), "{found} {second} {set:?}");
                compared += 1;
            }
        }
        assert_eq!(compared, 20);
    }

    /// The second draw of a study is the first draw of another one, so each of both has the places of the other. Nothing else comes from it: not its warnings either.
    #[test]
    fn a_second_draw() {
        let device = Device::from_json(include_str!("../../../../examples/stereo-rig.json"));
        let scenario = include_str!("../../../../examples/stereo-rig-switched-on.json");
        let mut scenario = Scenario::from_json(scenario).unwrap();
        scenario.volume.points = [2, 2, 2];
        let study = |seed| {
            let plan = CompensationPlan {
                candidates: ["bar_left_back", "bar_right_back", "camera_left", "board"]
                    .map(str::to_owned)
                    .to_vec(),
                most: 3,
                known_loads: None,
                noise: 0.05,
                conditions: Conditions {
                    room: [288.15, 308.15],
                    power: [0.7, 1.3],
                    duration: 14_400.0,
                    states: 3,
                },
                model_runs: 1,
                runs: 1,
                devices: 10,
                seed,
            };
            CompensationStudy::new(device.as_ref().unwrap(), &scenario, &plan).unwrap()
        };
        let (mut choices, mut warnings) = (0, 0);
        for seed in 0..6 {
            let [one, other] = [seed, seed ^ SECOND_DRAW].map(study);
            assert_eq!(one.repeated_choice, other.thermometers);
            assert_eq!(other.repeated_choice, one.thermometers);
            choices += u32::from(one.thermometers != other.thermometers);
            warnings += u32::from(one.thermal_warnings != other.thermal_warnings);
        }
        println!("{choices} {warnings}");
        // Otherwise this test shows nothing.
        assert!(choices > 0 && warnings > 0);
    }
}
