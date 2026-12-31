use nalgebra::{DMatrix, Vector6};
use serde::Serialize;
use thermo_vision_graph::ThermalResponse;
use thermo_vision_optics::{CameraDrift, RigModel};

use crate::{StudyError, question::drift};

/// Without noise, a thermometer needs readings of its own: this part of them must not follow from the others.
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
    /// There are no thermometers.
    #[error("there are no thermometers")]
    NoThermometers,
    /// There are no states to learn from.
    #[error("there are no observed states")]
    NoStates,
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
    /// A reading or a drift is infinite or not a number.
    #[error("a reading or a drift is not finite")]
    NotFinite,
    /// The noise of the thermometers is negative or not finite.
    #[error("the noise of the thermometers is {noise} K, but it must be zero or positive")]
    InvalidNoise {
        /// Its standard deviation in kelvin.
        noise: f64,
    },
    /// The states do not say what this thermometer adds to those before it. With noise, there is an answer.
    #[error(
        "in the observed states, the readings of thermometer {thermometer} follow from those of the ones before it, or never change; \
         leave it out, add states, or state its noise"
    )]
    Undetermined {
        /// Its position in the list.
        thermometer: usize,
    },
    /// The drift of a state cannot be computed.
    #[error(transparent)]
    Study(#[from] StudyError),
}

/// Thermometers on a device. Each shows the temperature of one node.
#[derive(Debug, Clone)]
pub struct Thermometers<'r> {
    response: &'r ThermalResponse,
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

impl<'r> Thermometers<'r> {
    /// Thermometers at the nodes with these ids. Two at the same node are possible.
    ///
    /// # Errors
    ///
    /// [`CompensationError::UnknownNode`] and [`CompensationError::NoThermometers`].
    pub fn new(response: &'r ThermalResponse, nodes: &[&str]) -> Result<Self, CompensationError> {
        if nodes.is_empty() {
            return Err(CompensationError::NoThermometers);
        }
        let position = |id: &&str| {
            let found = response.node_ids.iter().position(|node| node == id);
            found.ok_or_else(|| CompensationError::UnknownNode {
                node: (*id).to_owned(),
            })
        };
        let nodes = nodes.iter().map(position).collect::<Result<_, _>>()?;
        Ok(Self { response, nodes })
    }

    /// What they show without noise, and the drift of the cameras of `rig`, for the absolute temperatures of all nodes and the motions
    /// of all frames since the reference state. [`Prediction`](thermo_vision_graph::Prediction) has both. `rig` must belong to
    /// the same response.
    ///
    /// # Errors
    ///
    /// [`CompensationError::Study`] if the lists do not fit the device.
    pub fn observe(
        &self,
        rig: &RigModel<'_>,
        temperatures: &[f64],
        motions: &[Vector6<f64>],
    ) -> Result<ObservedState, CompensationError> {
        // Checks the lengths of both lists.
        let drifts = drift(rig, self.response, temperatures, motions)?;
        let reference = &self.response.reference_temperatures;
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
/// let thermometers = Thermometers::new(model.response(), &["camera_left", "camera_right"])?;
///
/// // What the model says about a warmer room and about less power.
/// let mut states = Vec::new();
/// for (ambient, power) in [(5.0, 1.0), (0.0, 0.5)] {
///     let mut loads = Loads::reference(&device);
///     loads.ambient_temperature += ambient;
///     loads.source_powers.iter_mut().for_each(|value| *value *= power);
///     let state = model.full(&loads)?;
///     states.push(thermometers.observe(&rig, &state.temperatures, &state.motions)?);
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
    /// thermometer and each reading. For states that a model has computed, it is the noise of the thermometers. For measured
    /// states, their readings already have it, and `noise` can be zero.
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
        for (thermometer, size) in sizes.into_iter().enumerate() {
            // The diagonal is the part of a column that does not follow from those before it.
            if r[(thermometer, thermometer)].abs() <= OWN_PART * size {
                return Err(CompensationError::Undetermined { thermometer });
            }
        }
        let weights = r
            .solve_upper_triangular(&q.rows(0, count).transpose())
            .expect("the diagonal has no zero");

        let of_camera = |thermometer: usize, camera: usize| {
            let states = states.iter().enumerate();
            states.fold(CameraDrift::default(), |sum, (index, state)| {
                sum + state.drifts[camera] * weights[(thermometer, index)]
            })
        };
        let per_kelvin = (0..thermometers)
            .map(|thermometer| {
                (0..cameras)
                    .map(|camera| of_camera(thermometer, camera))
                    .collect()
            })
            .collect();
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
