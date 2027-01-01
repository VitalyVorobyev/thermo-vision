use std::collections::BTreeMap;

use nalgebra::Point3;
use serde::{Deserialize, Deserializer, Serialize};
use thermo_vision_device::{
    AMBIENT_RANGE, Device, DocumentError, Problem, Source, SourceKind, read_document,
};
use thermo_vision_graph::{LoadPoint, Loads};

use crate::StudyError;
use crate::question::Question;
use crate::violations::{LARGEST, Violations, unknown};

/// The newest version of a [`Scenario`] that this crate reads, and the one to write.
pub const SCENARIO_VERSION: u32 = 1;

/// The most points that a volume may have. Beyond it, a budget takes long and says nothing new.
const MOST_POINTS: u64 = 10_000;

/// The most load points, and the most times to look at.
const MOST_TIMES: usize = 1_000;

/// The most points of a warm-up over all times. They take 64 bytes each.
const MOST_RESULTS: u64 = 500_000;

/// A question about a device: how wrong is a stereo measurement in a volume, when the loads differ from those during the
/// calibration? All numbers are in SI units, temperatures in kelvin.
///
/// It refers to cameras, frames and heat sources of a device by their ids, so it is checked together with the device:
///
/// ```
/// use thermo_vision_device::Device;
/// use thermo_vision_study::Scenario;
///
/// let device = Device::from_json(include_str!("../../../examples/stereo-rig.json"))?;
/// let text = include_str!("../../../examples/stereo-rig-warm-room.json");
/// let mut scenario = Scenario::from_json(text)?;
/// scenario.check(&device)?;
///
/// scenario.cameras.second = "middle".to_owned();
/// let error = scenario.check(&device).unwrap_err();
/// assert_eq!(error.to_string(), "cameras.second: there is no camera `middle`");
/// # Ok::<(), thermo_vision_device::DocumentError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    /// Version of the document format.
    #[cfg_attr(feature = "schemars", schemars(range(min = 1, max = 1)))]
    pub version: u32,
    /// Name of the scenario, free text.
    pub name: String,
    /// The two cameras that measure together.
    pub cameras: CameraPair,
    /// The frame in which the measured points are at rest, and in which positions are given.
    pub frame: ScenarioFrame,
    /// Where points are measured, in the coordinates of the frame.
    pub volume: Volume,
    /// The new loads. The device has settled under them.
    pub loads: NewLoads,
    /// What came before the new loads, and when to look. Only a warm-up needs it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<History>,
    /// How much a measured position varies when the device returns to the same state. Without it, results say that it is
    /// not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub non_repeatable: Option<NonRepeatable>,
}

/// The cameras of a stereo pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct CameraPair {
    /// Id of the first camera.
    pub first: String,
    /// Id of the second camera. Epipolar errors are measured in its image.
    pub second: String,
}

/// The frame of a measurement. Drifts are motions against it, so the result depends on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ScenarioFrame {
    /// The first camera, wherever it is: origin at its entrance pupil, x to the right along the image rows, y down, z
    /// forward. The usual frame of a stereo calibration.
    // The braces make serde refuse unknown fields here too.
    FirstCamera {},
    /// A frame of the device, for example the flange that holds it.
    Device {
        /// Id of the frame in the manifest.
        frame: String,
    },
}

/// A box with a regular grid of points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Volume {
    /// The corner with the smallest coordinates `[x, y, z]`, in metres.
    pub min: [f64; 3],
    /// The corner with the largest coordinates, in metres.
    pub max: [f64; 3],
    /// Number of points along x, y and z. The first and the last lie on the faces of the box. One point is for an axis
    /// along which `min` and `max` are the same. At most 10000 points altogether.
    pub points: [u32; 3],
}

/// The state of the surroundings and the heat sources, in absolute values. What is not listed stays as in the reference
/// state of the device, in which it was calibrated.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct NewLoads {
    /// Temperature of air and walls in kelvin. Leave the field out if it does not change; `null` is an error, since programs
    /// also write it for a number that they could not compute.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "a_number"
    )]
    #[cfg_attr(feature = "schemars", schemars(with = "f64"))]
    pub ambient_temperature: Option<f64>,
    /// Heat sources with another power than in the reference state.
    #[serde(default)]
    pub sources: Vec<SourcePower>,
}

fn a_number<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<f64>, D::Error> {
    f64::deserialize(deserializer).map(Some)
}

/// The new power of a heat source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SourcePower {
    /// Id of the heat source in the manifest.
    pub source: String,
    /// The whole power in watts, not the change. Zero is a source that is off.
    pub power: f64,
}

/// How the device came to the new loads.
///
/// It has settled under the first loads of `before`. From one entry to the next, the loads change linearly; two entries at the
/// same time are a sudden change. At the time of the last entry, the `loads` of the scenario replace its loads at once and stay.
/// So a single entry is a device that is switched over.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct History {
    /// The loads until then, in the order of time. From 1 to 1000 entries.
    pub before: Vec<LoadsAtTime>,
    /// The times in seconds for which the error is wanted, in order and not before the first loads. From 1 to 1000,
    /// and at most 500000 multiplied by the number of points in the volume.
    pub times: Vec<f64>,
}

/// Loads at one time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LoadsAtTime {
    /// Time in seconds. Where the clock starts does not matter.
    pub time: f64,
    /// The loads. Here too, what is not listed is as in the reference state, not as in the entry before or in the new
    /// loads.
    pub loads: NewLoads,
}

/// What neither a model nor a compensation can remove: slipping joints, play, hysteresis. Best measured by several
/// thermal cycles that end in the same state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct NonRepeatable {
    /// Standard deviation of the measured position after a cycle, along the axes `[x, y, z]` of the frame, in metres.
    pub standard_deviation: [f64; 3],
    /// Where the numbers come from.
    pub source: Source,
}

impl Scenario {
    /// Reads a JSON document. Whether it fits a device is not checked here, but by [`Self::check`].
    ///
    /// # Errors
    ///
    /// [`DocumentError::Syntax`] and [`DocumentError::UnsupportedVersion`].
    pub fn from_json(text: &str) -> Result<Self, DocumentError> {
        read_document(text, SCENARIO_VERSION)
    }

    /// The JSON document, indented. Reading it gives the same scenario, bit for bit, if its numbers are finite.
    #[must_use]
    pub fn to_json(&self) -> String {
        let text = serde_json::to_string_pretty(self);
        let mut text = text.expect("a scenario has only string keys and writes to memory");
        text.push('\n');
        text
    }

    /// Checks the values, and that the device has what the scenario refers to.
    ///
    /// # Errors
    ///
    /// [`DocumentError::UnsupportedVersion`], or [`DocumentError::Invalid`] with every broken rule.
    pub fn check(&self, device: &Device) -> Result<(), DocumentError> {
        if self.version != SCENARIO_VERSION {
            return Err(DocumentError::UnsupportedVersion {
                found: self.version.into(),
                newest: SCENARIO_VERSION,
            });
        }
        let mut violations = Violations::new();
        self.references(device, &mut violations);
        self.volume.check(&mut violations);
        self.loads.check("loads", device, &mut violations);
        if let Some(history) = &self.history {
            history.check(device, &mut violations);
            let points = self.volume.points.iter();
            let points = points.fold(1_u64, |total, &points| total.saturating_mul(points.into()));
            let results = points.saturating_mul(history.times.len() as u64);
            violations.unless(results <= MOST_RESULTS, "history.times", || {
                Problem::NonPhysical {
                    value: results as f64,
                    rule: "points of the volume times number of times is at most 500000",
                }
            });
        }
        if let Some(non_repeatable) = &self.non_repeatable {
            non_repeatable.check(&mut violations);
        }
        violations.finish()
    }

    fn references(&self, device: &Device, violations: &mut Violations) {
        let manifest = device.manifest();
        let CameraPair { first, second } = &self.cameras;
        for (path, id) in [("cameras.first", first), ("cameras.second", second)] {
            let exists = manifest.cameras.iter().any(|camera| camera.id == *id);
            violations.unless(exists, path, || unknown("camera", id));
        }
        violations.unless(first != second, "cameras", || Problem::SameCamera {
            camera: first.clone(),
        });
        if let ScenarioFrame::Device { frame } = &self.frame {
            let mut frames = manifest.mechanics.iter().flat_map(|m| &m.frames);
            let exists = frames.any(|known| known.id == *frame);
            violations.unless(exists, "frame.frame", || unknown("frame", frame));
        }
    }
}

impl Volume {
    fn check(&self, violations: &mut Violations) {
        for axis in 0..3 {
            let (min, max) = (self.min[axis], self.max[axis]);
            let before = violations.0.len();
            for (name, value) in [("min", min), ("max", max)] {
                let path = format!("volume.{name}[{axis}]");
                violations.unless(value.abs() <= LARGEST, &path, || Problem::NonPhysical {
                    value,
                    rule: "it must be finite, at most 1e30 in magnitude",
                });
            }
            let path = format!("volume.max[{axis}]");
            let finite = violations.0.len() == before;
            violations.unless(!finite || min <= max, &path, || Problem::BadRange {
                rule: "it must not be smaller than `min`",
            });

            let points = self.points[axis];
            let problem = if points == 0 {
                "each axis needs at least one point"
            } else if points == 1 && min < max {
                "one point is only for an axis along which `min` and `max` are the same"
            } else if points > 1 && min == max {
                "where `min` and `max` are the same, there is only one point"
            } else {
                continue;
            };
            let path = format!("volume.points[{axis}]");
            violations.unless(false, &path, || Problem::NonPhysical {
                value: points.into(),
                rule: problem,
            });
        }
        let total = self.points.iter().fold(1_u64, |total, &points| {
            total.saturating_mul(u64::from(points))
        });
        violations.unless(total <= MOST_POINTS, "volume.points", || {
            Problem::NonPhysical {
                value: total as f64,
                rule: "a volume has at most 10000 points altogether",
            }
        });
    }

    /// The points of the grid; z changes fastest, x slowest.
    pub(crate) fn grid(&self) -> Vec<Point3<f64>> {
        let along = |axis: usize| {
            let (min, max, count) = (self.min[axis], self.max[axis], self.points[axis]);
            let last = f64::from(count.max(2) - 1);
            // Written so that both ends are exact.
            (0..count).map(move |index| {
                let share = f64::from(index) / last;
                min * (1.0 - share) + max * share
            })
        };
        along(0)
            .flat_map(|x| along(1).flat_map(move |y| along(2).map(move |z| Point3::new(x, y, z))))
            .collect()
    }
}

impl NewLoads {
    fn check(&self, path: &str, device: &Device, violations: &mut Violations) {
        if let Some(value) = self.ambient_temperature {
            let possible = AMBIENT_RANGE.contains(&value);
            let place = format!("{path}.ambient_temperature");
            violations.unless(possible, &place, || Problem::NonPhysical {
                value,
                rule: "an ambient temperature is in kelvin, from 100 to 1000",
            });
        }
        let mut places = BTreeMap::new();
        for (index, SourcePower { source, power }) in self.sources.iter().enumerate() {
            let place = format!("{path}.sources[{index}]");
            let known = device.manifest().thermal.sources.iter();
            let exists = known.into_iter().any(|known| known.id == *source);
            violations.unless(exists, &format!("{place}.source"), || {
                unknown("source", source)
            });
            let first = places.entry(source).or_insert_with(|| place.clone());
            violations.unless(*first == place, &format!("{place}.source"), || {
                Problem::DuplicateId {
                    first: first.clone(),
                }
            });
            let possible = power.abs() <= LARGEST;
            violations.unless(possible, &format!("{place}.power"), || {
                Problem::NonPhysical {
                    value: *power,
                    rule: "it must be finite, at most 1e30 in magnitude",
                }
            });
        }
    }

    /// The loads of the device, with the new values where there are some.
    pub(crate) fn of(&self, device: &Device) -> Loads {
        let mut loads = Loads::reference(device);
        if let Some(temperature) = self.ambient_temperature {
            loads.ambient_temperature = temperature;
        }
        let sources = &device.manifest().thermal.sources;
        for (known, power) in sources.iter().zip(&mut loads.source_powers) {
            let mut new = self.sources.iter();
            if let Some(new) = new.find(|new| new.source == known.id) {
                *power = new.power;
            }
        }
        loads
    }
}

impl Scenario {
    /// Id of the frame against which the motions of a device have to be measured for this scenario.
    ///
    /// # Errors
    ///
    /// [`StudyError::Scenario`] if the scenario does not fit the device.
    pub fn datum<'a>(&'a self, device: &'a Device) -> Result<&'a str, StudyError> {
        Ok(Question::new(device, self)?.datum())
    }

    /// The loads of a device in this scenario: those of the calibration, with the new values where there are some.
    ///
    /// # Errors
    ///
    /// [`StudyError::Scenario`] if the scenario does not fit the device.
    pub fn loads_of(&self, device: &Device) -> Result<Loads, StudyError> {
        self.check(device)?;
        Ok(self.loads.of(device))
    }

    /// The loads of a device over time in this scenario, which end with [`Self::loads_of`]. The times of the results are in [`History::times`].
    ///
    /// # Errors
    ///
    /// [`StudyError::Scenario`] if the scenario does not fit the device, and [`StudyError::NoHistory`].
    pub fn history_of(&self, device: &Device) -> Result<Vec<LoadPoint>, StudyError> {
        let loads = self.loads_of(device)?;
        let history = self.history.as_ref().ok_or(StudyError::NoHistory)?;
        Ok(history.of(device, loads))
    }
}

impl History {
    fn check(&self, device: &Device, violations: &mut Violations) {
        for (name, count) in [("before", self.before.len()), ("times", self.times.len())] {
            let path = format!("history.{name}");
            violations.unless((1..=MOST_TIMES).contains(&count), &path, || {
                Problem::NonPhysical {
                    value: count as f64,
                    rule: "it must have from 1 to 1000 entries",
                }
            });
        }
        let before = self.before.iter().enumerate();
        let before =
            before.map(|(index, entry)| (format!("history.before[{index}].time"), entry.time));
        in_order(-LARGEST, before, violations);
        // An impossible first time says nothing about the others.
        let first = self.before.first().map(|entry| entry.time);
        let first = first.filter(|time| time.abs() <= LARGEST);
        let times = self.times.iter().enumerate();
        let times = times.map(|(index, &time)| (format!("history.times[{index}]"), time));
        in_order(first.unwrap_or(-LARGEST), times, violations);
        for (index, entry) in self.before.iter().enumerate() {
            let path = format!("history.before[{index}].loads");
            entry.loads.check(&path, device, violations);
        }
    }

    /// The loads over time, with the new ones at the end.
    pub(crate) fn of(&self, device: &Device, new: Loads) -> Vec<LoadPoint> {
        let before = self.before.iter().map(|entry| LoadPoint {
            time: entry.time,
            loads: entry.loads.of(device),
        });
        let end = self.before.last().map(|entry| LoadPoint {
            time: entry.time,
            loads: new,
        });
        before.chain(end).collect()
    }
}

/// Times must be finite and not smaller than the one before.
fn in_order(first: f64, times: impl Iterator<Item = (String, f64)>, violations: &mut Violations) {
    let mut earlier = first;
    for (path, time) in times {
        let possible = time >= earlier && time <= LARGEST;
        violations.unless(possible, &path, || Problem::NonPhysical {
            value: time,
            rule: "times are finite, in seconds and in order, and none is before the first loads",
        });
        if possible {
            earlier = time;
        }
    }
}

impl NonRepeatable {
    fn check(&self, violations: &mut Violations) {
        for (axis, value) in self.standard_deviation.into_iter().enumerate() {
            let path = format!("non_repeatable.standard_deviation[{axis}]");
            let possible = value > 0.0 && value <= LARGEST;
            violations.unless(possible, &path, || Problem::NonPhysical {
                value,
                rule: "it must be positive; leave `non_repeatable` out if it is not known",
            });
        }
        let Source { kind, reference } = &self.source;
        let has_reference = *kind == SourceKind::Assumed || !reference.trim().is_empty();
        violations.unless(has_reference, "non_repeatable.source", || {
            Problem::MissingSource
        });
    }
}
