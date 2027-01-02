use nalgebra::{DMatrix, Vector6};
use serde::Serialize;
use thermo_vision_device::DocumentError;
use thermo_vision_optics::{CameraDrift, RigModel};

use crate::{StudyError, question::drift};

/// This part of the readings of a thermometer must not follow from those of the others. Rounding makes the coefficients wrong by
/// about 1e-16 divided by it: by 1e-7 at the limit.
const OWN_PART: f64 = 1e-9;

/// Why a drift cannot be estimated from temperatures.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum CompensationError {
    /// The device has no node with this id.
    #[error("there is no node `{node}`")]
    UnknownNode {
        /// The id.
        node: String,
    },
    /// A state has no reading at this position.
    #[error("there is no thermometer {thermometer}")]
    UnknownThermometer {
        /// The position.
        thermometer: usize,
    },
    /// The model of the device has no temperature for this node, for example because it has no place in a mesh.
    #[error("the model has no temperature for the node `{node}`, so no thermometer can sit there")]
    NoTemperature {
        /// The id.
        node: String,
    },
    /// There are no thermometers.
    #[error("there are no thermometers")]
    NoThermometers,
    /// There are no states.
    #[error("there are no observed states")]
    NoStates,
    /// There are no points at which to judge a correction.
    #[error("there are no points")]
    NoPoints,
    /// The device has no heat source with this id.
    #[error("there is no heat source `{source_id}`")]
    UnknownSource {
        /// The id.
        source_id: String,
    },
    /// A heat source without power in the reference state cannot be switched on: how much power it would have is not known.
    #[error("the heat source `{source_id}` has no power in the reference state")]
    SourceIsOff {
        /// The id.
        source_id: String,
    },
    /// A plan or the conditions for runs break rules.
    #[error(transparent)]
    Invalid(#[from] DocumentError),
    /// The states do not belong to the same thermometers.
    #[error("there are {found} readings instead of {expected}")]
    WrongNumberOfReadings {
        /// Number of readings of the first state.
        expected: usize,
        /// Number of readings here.
        found: usize,
    },
    /// The states do not belong to the same cameras.
    #[error("there are {found} drifts instead of {expected}")]
    WrongNumberOfDrifts {
        /// Number of cameras in the first state.
        expected: usize,
        /// Number of drifts here.
        found: usize,
    },
    /// A reading, a drift or the result is infinite or not a number.
    #[error("a reading, a drift or what follows from them is not finite")]
    NotFinite,
    /// The noise of the thermometers is negative or not finite.
    #[error("the noise of the thermometers is {noise} K, but it must be zero or positive")]
    InvalidNoise {
        /// Its standard deviation in kelvin.
        noise: f64,
    },
    /// Places cannot be chosen without noise: two thermometers that show the same could not be compared.
    #[error("the noise of the thermometers must be above zero to choose their places")]
    NoNoise,
    /// All sets of thermometers are tried, and here they are more than 100000.
    #[error(
        "with {candidates} places for up to {most} thermometers, there are more than 100000 sets to try; leave out places or thermometers"
    )]
    TooManySets {
        /// Number of places.
        candidates: usize,
        /// The most thermometers in a set.
        most: usize,
    },
    /// The states do not say what this thermometer adds to the others. There is an answer if a noise is stated that is not
    /// negligible against the readings.
    #[error(
        "in the observed states, the readings of thermometer {thermometer} follow from those of the others, or never change; \
         leave one out, add states, or state a noise that is not negligible against the readings"
    )]
    Undetermined {
        /// Its position in the list.
        thermometer: usize,
    },
    /// Too many of the drawn devices have no result.
    #[error(
        "{usable} devices are too few, at least {fewest} are needed{}",
        .first.as_ref().map(|reason| format!("; the first one without a result: {reason}")).unwrap_or_default()
    )]
    TooFewDevices {
        /// Number of devices with a result.
        usable: u32,
        /// The smallest number that is enough.
        fewest: u32,
        /// Why the first of the others has none.
        first: Option<String>,
    },
    /// The drift of a state cannot be computed.
    #[error(transparent)]
    Study(#[from] StudyError),
}

/// Thermometers on a device. Each shows the temperature of one node.
#[derive(Debug, Clone)]
pub struct Thermometers<'m, 'r> {
    rig: &'m RigModel<'r>,
    nodes: Vec<usize>,
}

/// A state of a device, as someone sees it who measures temperatures and the calibration of the cameras: with a target in front of
/// the cameras, or with a model of the device.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ObservedState {
    /// Change of each reading in kelvin since the reference state. A constant offset of a thermometer cancels in it.
    pub readings: Vec<f64>,
    /// The drift of each camera since the reference state.
    pub drifts: Vec<CameraDrift>,
}

impl ObservedState {
    /// The same state with only some of the thermometers, given by their positions in [`Self::readings`].
    ///
    /// # Errors
    ///
    /// [`CompensationError::UnknownThermometer`]
    pub fn only(&self, thermometers: &[usize]) -> Result<Self, CompensationError> {
        let reading = |&thermometer: &usize| {
            let reading = self.readings.get(thermometer).copied();
            reading.ok_or(CompensationError::UnknownThermometer { thermometer })
        };
        Ok(Self {
            readings: thermometers.iter().map(reading).collect::<Result<_, _>>()?,
            drifts: self.drifts.clone(),
        })
    }

    /// Adds `part` times another state with as many readings and cameras.
    pub(crate) fn plus(&self, other: &Self, part: f64) -> Self {
        let readings = self.readings.iter().zip(&other.readings);
        let drifts = self.drifts.iter().zip(&other.drifts);
        Self {
            readings: readings.map(|(one, other)| one + other * part).collect(),
            drifts: drifts.map(|(one, other)| *one + *other * part).collect(),
        }
    }
}

impl<'m, 'r> Thermometers<'m, 'r> {
    /// Thermometers at the nodes with these ids, on the device of `rig`. Two at the same node are possible.
    ///
    /// # Errors
    ///
    /// [`CompensationError::UnknownNode`] and [`CompensationError::NoThermometers`].
    pub fn new(rig: &'m RigModel<'r>, nodes: &[&str]) -> Result<Self, CompensationError> {
        if nodes.is_empty() {
            return Err(CompensationError::NoThermometers);
        }
        let position = |id: &&str| {
            let found = rig.response().node_ids.iter().position(|node| node == id);
            found.ok_or_else(|| CompensationError::UnknownNode {
                node: (*id).to_owned(),
            })
        };
        let nodes = nodes.iter().map(position).collect::<Result<_, _>>()?;
        Ok(Self { rig, nodes })
    }

    /// What they show without noise, and the drift of the cameras, for the absolute temperatures of all nodes and the motions
    /// of all frames since the reference state. [`Prediction`](thermo_vision_graph::Prediction) has both.
    ///
    /// # Errors
    ///
    /// [`CompensationError::Study`] if the lists do not fit the device.
    pub fn observe(
        &self,
        temperatures: &[f64],
        motions: &[Vector6<f64>],
    ) -> Result<ObservedState, CompensationError> {
        // Checks the lengths of both lists.
        let drifts = drift(self.rig, temperatures, motions)?;
        let reference = &self.rig.response().reference_temperatures;
        let change = |&node: &usize| temperatures[node] - reference[node];
        Ok(ObservedState {
            readings: self.nodes.iter().map(change).collect(),
            drifts,
        })
    }
}

/// Estimates the drift of the cameras from thermometers: a fixed drift per kelvin of each reading, and the sum of all.
///
/// It has no memory. During a warm-up, the same readings can belong to different drifts, and it cannot tell them apart.
///
/// ```
/// use thermo_vision_device::Device;
/// use thermo_vision_graph::{LinearModel, Loads};
/// use thermo_vision_optics::RigModel;
/// use thermo_vision_study::{DriftEstimator, Thermometers};
///
/// let device = Device::from_json(include_str!("../../../examples/stereo-rig.json"))?;
/// let model = LinearModel::new(&device, "rig", &[])?;
/// let rig = RigModel::new(&device, model.response())?;
/// let thermometers = Thermometers::new(&rig, &["camera_left", "camera_right"])?;
///
/// // What the model says about a warmer room and about less power.
/// let mut states = Vec::new();
/// for (ambient, power) in [(5.0, 1.0), (0.0, 0.5)] {
///     let mut loads = Loads::reference(&device);
///     loads.ambient_temperature += ambient;
///     loads.source_powers.iter_mut().for_each(|value| *value *= power);
///     let state = model.full(&loads)?;
///     states.push(thermometers.observe(&state.temperatures, &state.motions)?);
/// }
/// let estimator = DriftEstimator::fit(&states, 0.05)?;
///
/// // Both cameras are warmer by 2 K: by how many pixels has the focal length of each changed?
/// let drifts = estimator.drift(&[2.0, 2.0])?;
/// assert!(drifts.iter().all(|drift| drift.focal_length.abs() > 0.01));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DriftEstimator {
    /// For each thermometer, the drift of each camera per kelvin.
    per_kelvin: Vec<Vec<CameraDrift>>,
}

impl DriftEstimator {
    /// The estimator that is right on average for the observed states, in the sense of least squares.
    ///
    /// `noise` is the standard deviation in kelvin that the readings have in use and do *not* have in `states`, independent for each
    /// thermometer and each reading. For states that a model has computed, it is the noise of the thermometers. The readings of
    /// *measured* states already have it. If they are many times more than the thermometers, `noise` can be zero. If they are
    /// few, a fit without `noise` follows the noise in them: state it then too.
    ///
    /// Among estimators of this kind, the result has the smallest mean square error over the states with this noise. So the noise
    /// takes the place of a regularisation: thermometers that show nearly the same share the work, instead of
    /// getting large coefficients with opposite signs.
    ///
    /// # Errors
    ///
    /// [`CompensationError`]
    pub fn fit(states: &[ObservedState], noise: f64) -> Result<Self, CompensationError> {
        if !(noise.is_finite() && noise >= 0.0) {
            return Err(CompensationError::InvalidNoise { noise });
        }
        let first = states.first().ok_or(CompensationError::NoStates)?;
        let (thermometers, cameras) = (first.readings.len(), first.drifts.len());
        if thermometers == 0 {
            return Err(CompensationError::NoThermometers);
        }
        for state in states {
            check_readings(&state.readings, thermometers)?;
            let found = state.drifts.len();
            if found != cameras {
                let expected = cameras;
                return Err(CompensationError::WrongNumberOfDrifts { expected, found });
            }
            if !state.drifts.iter().all(is_finite) {
                return Err(CompensationError::NotFinite);
            }
        }

        // Least squares for `readings · x = drift`. Each thermometer has one more row, whose square is the mean square that its noise adds
        // over all states.
        let count = states.len();
        let from_noise = noise * (count as f64).sqrt();
        let rows = DMatrix::from_fn(count + thermometers, thermometers, |row, column| {
            if row < count {
                states[row].readings[column]
            } else if row - count == column {
                from_noise
            } else {
                0.0
            }
        });
        let sizes: Vec<f64> = rows.column_iter().map(|column| column.norm()).collect();
        let (q, r) = rows.qr().unpack();
        let undetermined = |thermometer| CompensationError::Undetermined { thermometer };
        if let Some(thermometer) = r.diagonal().iter().position(|value| *value == 0.0) {
            return Err(undetermined(thermometer));
        }
        let inverse = r
            .solve_upper_triangular(&DMatrix::identity(thermometers, thermometers))
            .expect("the diagonal has no zero");
        for (thermometer, size) in sizes.into_iter().enumerate() {
            // The reciprocal is the size of what is left of a column after the best fit by all others. The diagonal of `r` only
            // compares it with those before it.
            let own = 1.0 / inverse.row(thermometer).norm();
            if own.is_nan() || own <= OWN_PART * size {
                return Err(undetermined(thermometer));
            }
        }
        // State by state: the product of two large matrices rounds differently from one processor to another.
        let mut weights = DMatrix::zeros(thermometers, count);
        for (mut of_state, row) in weights.column_iter_mut().zip(q.row_iter()) {
            of_state.gemv(1.0, &inverse, &row.transpose(), 0.0);
        }

        let of_camera = |thermometer: usize, camera: usize| {
            let states = states.iter().enumerate();
            states.fold(CameraDrift::default(), |sum, (index, state)| {
                sum + state.drifts[camera] * weights[(thermometer, index)]
            })
        };
        let of_thermometer = |thermometer: usize| -> Vec<_> {
            let cameras = 0..cameras;
            cameras
                .map(|camera| of_camera(thermometer, camera))
                .collect()
        };
        let per_kelvin: Vec<_> = (0..thermometers).map(of_thermometer).collect();
        if !per_kelvin.iter().flatten().all(is_finite) {
            return Err(CompensationError::NotFinite);
        }
        Ok(Self { per_kelvin })
    }

    /// For each thermometer, the drift of each camera that the estimator adds per kelvin of its reading.
    ///
    /// It also tells what noise does: a reading that is wrong by some kelvin makes the estimate wrong by so many times this drift.
    /// [`StereoPair::linear_bias`](crate::StereoPair::linear_bias) turns it into the error of a point.
    pub fn per_kelvin(&self) -> &[Vec<CameraDrift>] {
        &self.per_kelvin
    }

    /// The estimated drift of each camera for the changes of the readings in kelvin since the reference state.
    ///
    /// # Errors
    ///
    /// [`CompensationError::WrongNumberOfReadings`] and [`CompensationError::NotFinite`].
    pub fn drift(&self, readings: &[f64]) -> Result<Vec<CameraDrift>, CompensationError> {
        check_readings(readings, self.per_kelvin.len())?;
        let mut drifts = vec![CameraDrift::default(); self.per_kelvin[0].len()];
        for (per_kelvin, &reading) in self.per_kelvin.iter().zip(readings) {
            for (sum, drift) in drifts.iter_mut().zip(per_kelvin) {
                *sum = *sum + *drift * reading;
            }
        }
        Ok(drifts)
    }
}

fn check_readings(readings: &[f64], expected: usize) -> Result<(), CompensationError> {
    let found = readings.len();
    if found != expected {
        return Err(CompensationError::WrongNumberOfReadings { expected, found });
    }
    if !readings.iter().all(|reading| reading.is_finite()) {
        return Err(CompensationError::NotFinite);
    }
    Ok(())
}

fn is_finite(drift: &CameraDrift) -> bool {
    // Any part that is not finite makes the difference from itself NaN.
    *drift + *drift * -1.0 == CameraDrift::default()
}
