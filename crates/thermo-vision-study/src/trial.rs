use nalgebra::{Point3, Vector3};
use serde::{Deserialize, Serialize};
use thermo_vision_device::{AMBIENT_RANGE, Device, Problem};
use thermo_vision_graph::{LinearModel, LoadPoint, Loads, Warning};

use crate::mean_square::MeanSquare;
use crate::random::Generator;
use crate::violations::Violations;
use crate::{
    CompensationError, DriftEstimator, ObservedState, StereoBias, StereoPair, StudyError,
    Thermometers,
};

/// Limit of [`Conditions::power`]. Beyond it, no device is as the manifest describes it.
const LARGEST_POWER: f64 = 1000.0;

/// Limit of [`Conditions::states`].
const MOST_STATES: u32 = 1000;

/// What a device may meet in use. All ranges are uniform.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Conditions {
    /// Lowest and highest temperature of the room in kelvin, from 100 to 1000.
    pub room: [f64; 2],
    /// Smallest and largest power of a heat source that is on, above zero, at most 1000 and relative to its power in the reference state of the device for which
    /// the runs are drawn.
    pub power: [f64; 2],
    /// How long a run is watched, in seconds.
    pub duration: f64,
    /// How many states of a run are looked at, from 2 to 1000. The first is the settled one before the event. The state `i`, counted from 0, is at a
    /// random time between the parts `((i - 1) / (states - 1))²` and `(i / (states - 1))²` of the duration, so that the fast beginning gets more of
    /// them. Every run has times of its own: otherwise a fit would only have to be right at the times at which it is judged.
    pub states: u32,
}

/// What happens at the beginning of a [`Run`]. Before it, the device has settled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    /// All heat sources go on together.
    WarmUp,
    /// The room gets another temperature at once.
    RoomStep,
    /// The room gets another temperature, evenly over the whole run.
    RoomRamp,
    /// A single heat source goes on or off, while the others stay on.
    Switched {
        /// Its id.
        source: String,
    },
}

impl Event {
    /// Every kind, and a switch for each heat source of the device that is on in its reference state. If none is, nothing can warm up.
    pub fn all(device: &Device) -> Vec<Self> {
        let sources = device.manifest().thermal.sources.iter();
        let switched: Vec<_> = sources
            .filter(|source| source.reference_power.value > 0.0)
            .map(|source| Self::Switched {
                source: source.id.clone(),
            })
            .collect();
        let warm_up = (!switched.is_empty()).then_some(Self::WarmUp);
        let of_the_room = [Self::RoomStep, Self::RoomRamp];
        let events = warm_up.into_iter().chain(of_the_room).chain(switched);
        events.collect()
    }
}

/// Loads over time that a device may meet, in absolute values. The same run can happen to two devices that differ only in their numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// What happens at its beginning.
    pub event: Event,
    /// The loads. The device has settled under the first ones.
    pub history: Vec<LoadPoint>,
    /// The times of the states in seconds after the event. The state at time 0 is still the one before it.
    pub times: Vec<f64>,
}

impl Run {
    /// Draws `count` runs of each event. The same seed gives the same runs, bit by bit, on every platform. Runs from two seeds are
    /// drawn independently, so one can serve for a fit and the other to judge it. Few runs can be alike or leave out a case by
    /// chance, for example that a source goes off.
    ///
    /// # Errors
    ///
    /// [`CompensationError::Invalid`], also if the room cannot change although an event wants it to;
    /// [`CompensationError::UnknownSource`]; and [`CompensationError::SourceIsOff`] for a switch of a source without power in the
    /// reference state.
    pub fn draw(
        device: &Device,
        events: &[Event],
        conditions: &Conditions,
        count: u32,
        seed: u64,
    ) -> Result<Vec<Self>, CompensationError> {
        let mut violations = Violations::new();
        conditions.check("", &mut violations);
        violations.finish()?;
        Self::draw_checked(device, events, conditions, count, seed)
    }

    /// For conditions that are possible, except that the number of states has no upper limit.
    pub(crate) fn draw_checked(
        device: &Device,
        events: &[Event],
        conditions: &Conditions,
        count: u32,
        seed: u64,
    ) -> Result<Vec<Self>, CompensationError> {
        let mut generator = Generator::new(seed);
        // A stream of its own for the times, so that the loads do not depend on the number of states.
        let mut moments = Generator::new(!seed);
        let mut runs = Vec::new();
        for event in events {
            let switched = match event {
                Event::Switched { source } => {
                    let mut sources = device.manifest().thermal.sources.iter();
                    let found = sources.position(|known| known.id == *source);
                    let source_id = source.clone();
                    let Some(found) = found else {
                        return Err(CompensationError::UnknownSource { source_id });
                    };
                    let power = &device.manifest().thermal.sources[found].reference_power;
                    if power.value == 0.0 {
                        return Err(CompensationError::SourceIsOff { source_id });
                    }
                    Some(found)
                }
                Event::RoomStep | Event::RoomRamp if conditions.room[0] == conditions.room[1] => {
                    let mut violations = Violations::new();
                    violations.unless(false, "room", || Problem::BadRange {
                        rule: "the event needs two different temperatures",
                    });
                    violations.finish()?;
                    None
                }
                _ => None,
            };
            for _ in 0..count {
                runs.push(Self::one(
                    device,
                    event,
                    switched,
                    conditions,
                    &mut generator,
                    &mut moments,
                ));
            }
        }
        Ok(runs)
    }

    fn one(
        device: &Device,
        event: &Event,
        switched: Option<usize>,
        conditions: &Conditions,
        generator: &mut Generator,
        moments: &mut Generator,
    ) -> Self {
        let mut within = |[low, high]: [f64; 2]| low + (high - low) * generator.probability();
        let mut after = Loads::reference(device);
        after.ambient_temperature = within(conditions.room);
        for power in &mut after.source_powers {
            *power *= within(conditions.power);
        }
        let mut before = after.clone();
        match event {
            Event::WarmUp => before.source_powers.fill(0.0),
            Event::RoomStep | Event::RoomRamp => {
                before.ambient_temperature = within(conditions.room);
            }
            Event::Switched { .. } => {}
        }
        if let Some(source) = switched {
            let goes_on = within([0.0, 1.0]) < 0.5;
            let off = if goes_on { &mut before } else { &mut after };
            off.source_powers[source] = 0.0;
        }
        let point = |time: f64, loads: Loads| LoadPoint { time, loads };
        let end = if *event == Event::RoomRamp {
            conditions.duration
        } else {
            0.0
        };
        let last = conditions.states - 1;
        let times = (0..=last).map(|i| {
            let earlier = if i == 0 { 0.0 } else { moments.probability() };
            let part = (f64::from(i) - earlier) / f64::from(last);
            conditions.duration * part * part
        });
        Self {
            event: event.clone(),
            history: vec![point(0.0, before), point(end, after)],
            times: times.collect(),
        }
    }

    /// The states of a device during the run, by the full model.
    ///
    /// # Errors
    ///
    /// Whatever prevents the temperatures or the drifts, as [`CompensationError::Study`].
    pub fn observe(
        &self,
        model: &LinearModel<'_>,
        thermometers: &Thermometers<'_, '_>,
    ) -> Result<Vec<ObservedState>, CompensationError> {
        let (states, _) = observe(model, thermometers, &self.history, &self.times)?;
        Ok(states)
    }
}

/// The states of a device over time by the full model, and the warnings about them.
pub(crate) fn observe(
    model: &LinearModel<'_>,
    thermometers: &Thermometers<'_, '_>,
    history: &[LoadPoint],
    times: &[f64],
) -> Result<(Vec<ObservedState>, Vec<Warning>), CompensationError> {
    let course = model.full_over_time(history, times);
    let course = course.map_err(StudyError::from)?;
    let states = course.temperatures.iter().zip(&course.motions);
    let states = states.map(|(temperatures, motions)| thermometers.observe(temperatures, motions));
    Ok((states.collect::<Result<_, _>>()?, course.warnings))
}

impl Conditions {
    /// `path` is the place of the conditions with a dot behind it, or empty.
    pub(crate) fn check(&self, path: &str, violations: &mut Violations) {
        let [low, high] = &self.room;
        let possible = AMBIENT_RANGE.contains(low) && AMBIENT_RANGE.contains(high) && low <= high;
        violations.unless(possible, &format!("{path}room"), || Problem::BadRange {
            rule: "two temperatures from 100 to 1000 K are needed, the lower first",
        });
        let [low, high] = self.power;
        let possible = 0.0 < low && low <= high && high <= LARGEST_POWER;
        violations.unless(possible, &format!("{path}power"), || Problem::BadRange {
            rule: "two factors above zero and at most 1000 are needed, the smaller first",
        });
        violations.above_zero(self.duration, &format!("{path}duration"));
        let possible = (2..=MOST_STATES).contains(&self.states);
        violations.unless(possible, &format!("{path}states"), || {
            Problem::NonPhysical {
                value: self.states.into(),
                rule: "a run has from 2 to 1000 states",
            }
        });
    }
}

/// How good a correction is: the error of the measured position over some states and points, without it and with it. All numbers are
/// the root of the mean square along x, y and z, in metres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Judgement {
    /// Without a correction.
    pub before: Vector3<f64>,
    /// With the correction and exact readings.
    pub after: Vector3<f64>,
    /// What the noise of the thermometers adds. It is independent of the rest, so the squares add up.
    pub from_noise: Vector3<f64>,
}

impl Judgement {
    /// The error with the correction and noisy readings.
    ///
    /// What does not repeat, for example slipping joints, comes on top: no correction from temperatures removes it.
    pub fn remaining(&self) -> Vector3<f64> {
        self.after.zip_map(&self.from_noise, |after, noise| {
            (after * after + noise * noise).sqrt()
        })
    }

    /// Judges an estimator by `states`, which should not be those of its fit. `noise` is the standard deviation of the
    /// readings in kelvin. `points` are in the frame of the pair.
    ///
    /// The error without a correction is computed in full, the one with a correction to first order in the drift. This is good if the
    /// drift, and the drift that the estimator gives, turn or shift the rays to a point by much less than the angle between them. For
    /// 0.1 mrad and 0.3 rad, the difference to the full calculation is typically 0.1 %, and a larger part of an error whose causes cancel. For points
    /// so far away that the rays are nearly parallel, the two errors cannot be compared.
    /// An estimate that would turn the rays apart is not refused: the error is then large, but not right.
    ///
    /// # Errors
    ///
    /// [`CompensationError::NoStates`], [`CompensationError::NoPoints`], [`CompensationError::InvalidNoise`], and what
    /// [`DriftEstimator::drift`] and [`StereoPair::bias`] refuse.
    pub fn new(
        pair: &StereoPair<'_, '_>,
        estimator: &DriftEstimator,
        states: &[ObservedState],
        points: &[Point3<f64>],
        noise: f64,
    ) -> Result<Self, CompensationError> {
        if states.is_empty() {
            return Err(CompensationError::NoStates);
        }
        if points.is_empty() {
            return Err(CompensationError::NoPoints);
        }
        if !(noise.is_finite() && noise >= 0.0) {
            return Err(CompensationError::InvalidNoise { noise });
        }
        let before = error_before(pair, states, points)?;
        Self::after(
            before,
            &MeanSquare::new(pair, points)?,
            estimator,
            states,
            noise,
        )
    }

    /// As [`Self::new`], with an error without a correction that is known already.
    pub(crate) fn after(
        before: Vector3<f64>,
        mean_square: &MeanSquare<'_>,
        estimator: &DriftEstimator,
        states: &[ObservedState],
        noise: f64,
    ) -> Result<Self, CompensationError> {
        Ok(Self {
            before,
            after: error_after(mean_square, estimator, states)?,
            from_noise: error_from_noise(mean_square, estimator, noise)?,
        })
    }
}

/// Root of the mean square along each axis over all states and points, without a correction.
pub(crate) fn error_before(
    pair: &StereoPair<'_, '_>,
    states: &[ObservedState],
    points: &[Point3<f64>],
) -> Result<Vector3<f64>, CompensationError> {
    let mut sum = Vector3::zeros();
    for state in states {
        sum += squares(&pair.bias(&state.drifts, points)?);
    }
    let count = points.len() as f64 * states.len() as f64;
    Ok((sum / count).map(f64::sqrt))
}

/// The same with the correction by an estimator and exact readings.
pub(crate) fn error_after(
    mean_square: &MeanSquare<'_>,
    estimator: &DriftEstimator,
    states: &[ObservedState],
) -> Result<Vector3<f64>, CompensationError> {
    let mut sum = Vector3::zeros();
    for state in states {
        let estimated = estimator.drift(&state.readings)?;
        sum += mean_square.of(&state.drifts, Some(&estimated))?;
    }
    Ok((sum / states.len() as f64).map(f64::sqrt))
}

/// Root of the mean square over the points of what the noise of the thermometers adds. It is the same for all states.
pub(crate) fn error_from_noise(
    mean_square: &MeanSquare<'_>,
    estimator: &DriftEstimator,
    noise: f64,
) -> Result<Vector3<f64>, CompensationError> {
    let mut sum = Vector3::zeros();
    for per_kelvin in estimator.per_kelvin() {
        // A drift per kelvin need not be small, but its product with the noise is.
        let drifts: Vec<_> = per_kelvin.iter().map(|drift| *drift * noise).collect();
        sum += mean_square.of(&drifts, None)?;
    }
    Ok(sum.map(f64::sqrt))
}

fn squares(bias: &[StereoBias]) -> Vector3<f64> {
    let squares = bias
        .iter()
        .map(|bias| bias.position.component_mul(&bias.position));
    squares.sum()
}
