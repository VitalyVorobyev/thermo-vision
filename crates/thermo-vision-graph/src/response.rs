use nalgebra::{DMatrix, DVector, Isometry3, Vector6};
use thermo_vision_device::{AMBIENT, Device};
use thiserror::Error;

use crate::{
    LoadPoint, Loads, MechanicalError, MechanicalTree, ThermalError, ThermalNetwork, Warning,
};

/// Why a response could not be computed or used.
#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum ResponseError {
    /// Temperatures could not be computed.
    #[error(transparent)]
    Thermal(#[from] ThermalError),
    /// Motions could not be computed.
    #[error(transparent)]
    Mechanical(#[from] MechanicalError),
    /// A time is not a finite number of seconds after the change of the load.
    #[error("the time {time} s is not possible, it is finite and not negative")]
    InvalidTime {
        /// The time in seconds.
        time: f64,
    },
    /// The linear approximation leaves the range of possible temperatures.
    #[error(
        "the linear response gives node `{node}` a temperature of {temperature} K; use the full model"
    )]
    Impossible {
        /// Id of the node.
        node: String,
        /// The temperature in kelvin.
        temperature: f64,
    },
    /// The linear approximation gives a motion that is not a number that can be computed with.
    #[error("the linear response gives frame `{frame}` a motion that is not finite")]
    InfiniteMotion {
        /// Id of the frame.
        frame: String,
    },
    /// The lists or matrices of a response do not fit together.
    #[error("the {what} do not fit the nodes, frames and loads of the thermal response")]
    WrongSize {
        /// Name of the numbers.
        what: &'static str,
    },
    /// The course over time cannot be computed precisely enough.
    #[error(
        "the heat capacities of the nodes, {smallest:e} to {largest:e} J/K, are too different for a \
         response over time"
    )]
    CapacitiesTooDifferent {
        /// The smallest one in J/K.
        smallest: f64,
        /// The largest one in J/K.
        largest: f64,
    },
}

/// Largest ratio of heat capacities. The error grows with it: with random networks, it stays below 1e-4 K per
/// kelvin up to a ratio of 1e16, and reaches 1e-2 at 1e20.
const CAPACITY_RATIO: f64 = 1e12;

/// Changes per unit change of each load. The first column belongs to the ambient temperature, per kelvin; the
/// others to the heat sources in the order of the manifest, per watt.
#[derive(Debug, Clone, PartialEq)]
pub struct Influence {
    /// Temperature change in kelvin, one row per node.
    pub temperatures: DMatrix<f64>,
    /// Small motion relative to the datum, `[rx, ry, rz, tx, ty, tz]` in radians and metres. Six rows per frame.
    pub motions: DMatrix<f64>,
}

/// Temperatures and motions for some loads, linear or by the full model.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Prediction {
    /// Temperature of each node in kelvin.
    pub temperatures: Vec<f64>,
    /// Small motion of each frame relative to the datum since the reference state,
    /// `[rx, ry, rz, tx, ty, tz]`.
    pub motions: Vec<Vector6<f64>>,
    /// Reasons to trust these numbers less.
    pub warnings: Vec<Warning>,
}

impl Prediction {
    /// The result of a model of its own, for the nodes and frames of its [`ThermalResponse`].
    #[must_use]
    pub fn new(temperatures: Vec<f64>, motions: Vec<Vector6<f64>>, warnings: Vec<Warning>) -> Self {
        Self {
            temperatures,
            motions,
            warnings,
        }
    }
}

/// Temperatures and motions over time by the full model.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PredictionOverTime {
    /// Temperature of each node in kelvin, one list per time.
    pub temperatures: Vec<Vec<f64>>,
    /// Small motion of each frame relative to the datum since the reference state, `[rx, ry, rz, tx, ty, tz]`. One list per
    /// time.
    pub motions: Vec<Vec<Vector6<f64>>>,
    /// Reasons to trust these numbers less.
    pub warnings: Vec<Warning>,
}

impl PredictionOverTime {
    /// Results of another model.
    #[must_use]
    pub fn new(
        temperatures: Vec<Vec<f64>>,
        motions: Vec<Vec<Vector6<f64>>>,
        warnings: Vec<Warning>,
    ) -> Self {
        Self {
            temperatures,
            motions,
            warnings,
        }
    }
}

/// What the linear approximation gets wrong: its result minus that of the full model.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct LinearisationError {
    /// Error of the temperature of each node in kelvin.
    pub temperatures: Vec<f64>,
    /// Error of the small motion of each frame, `[rx, ry, rz, tx, ty, tz]`.
    pub motions: Vec<Vector6<f64>>,
    /// Reasons to trust the full model less.
    pub warnings: Vec<Warning>,
}

/// The linear response of a device to its loads: the ambient temperature and the power of each heat source.
///
/// It is the derivative in the reference state, in which the device was calibrated. So it may be multiplied
/// only with *changes* of the loads since then, never with the loads themselves. Its columns are the
/// contributions of the single loads.
///
/// It assumes that closed joints neither slip nor open, and that released joints carry nothing. Convection and
/// radiation are not linear; [`LinearModel::linearisation_error`] tells what this costs for given loads.
///
/// These are plain numbers, whatever model they come from. [`LinearModel`] computes them for a device.
#[derive(Debug, Clone, PartialEq)]
pub struct ThermalResponse {
    /// The loads in the reference state.
    pub reference_loads: Loads,
    /// Temperature of each node in the reference state, in kelvin.
    pub reference_temperatures: Vec<f64>,
    /// Ids of the loads, one per column: `ambient`, then the heat sources.
    pub load_ids: Vec<String>,
    /// Ids of the nodes.
    pub node_ids: Vec<String>,
    /// Ids of the frames.
    pub frame_ids: Vec<String>,
    /// Pose `datum_se3_frame` of each frame in the reference state.
    pub reference_poses: Vec<Isometry3<f64>>,
    /// Id of the frame against which motions are measured.
    pub datum: String,
    /// Ids of the joints that are assumed to carry nothing.
    pub released_joints: Vec<String>,
    /// Response when all temperatures have settled.
    pub steady: Influence,
    /// Response at some times in seconds after a load has changed at once and then stays constant.
    pub after: Vec<(f64, Influence)>,
    /// Reasons to trust the response less, found in the reference state.
    pub warnings: Vec<Warning>,
}

impl ThermalResponse {
    /// The settled temperatures and motions for some loads, in the linear approximation. Whether the device can be described in this way
    /// at these temperatures is not checked: there are no warnings. [`LinearModel::predict`] has them.
    ///
    /// # Errors
    ///
    /// Loads that do not fit the device or are not possible, [`ResponseError::Impossible`],
    /// [`ResponseError::InfiniteMotion`], and [`ResponseError::WrongSize`] if the lists and matrices do not fit together.
    pub fn predict(&self, loads: &Loads) -> Result<Prediction, ResponseError> {
        let (nodes, frames, columns) = (
            self.node_ids.len(),
            self.frame_ids.len(),
            self.load_ids.len(),
        );
        let powers = self.reference_loads.source_powers.len();
        for (what, fits) in [
            ("reference powers", powers + 1 == columns),
            (
                "reference temperatures",
                self.reference_temperatures.len() == nodes,
            ),
            (
                "temperatures",
                self.steady.temperatures.shape() == (nodes, columns),
            ),
            (
                "motions",
                self.steady.motions.shape() == (6 * frames, columns),
            ),
        ] {
            if !fits {
                return Err(ResponseError::WrongSize { what });
            }
        }
        loads.check(self.load_ids[1..].iter().map(String::as_str))?;
        let ambient = loads.ambient_temperature;
        let powers = loads.source_powers.iter();
        let changes = DVector::from_iterator(
            self.load_ids.len(),
            std::iter::once(ambient - self.reference_loads.ambient_temperature).chain(
                powers
                    .zip(&self.reference_loads.source_powers)
                    .map(|(now, then)| now - then),
            ),
        );
        let temperatures: Vec<f64> = self
            .reference_temperatures
            .iter()
            .zip(&(&self.steady.temperatures * &changes))
            .map(|(reference, change)| reference + change)
            .collect();
        for (node, &temperature) in self.node_ids.iter().zip(&temperatures) {
            if temperature <= 0.0 || !temperature.is_finite() {
                return Err(ResponseError::Impossible {
                    node: node.clone(),
                    temperature,
                });
            }
        }
        let motions = &self.steady.motions * &changes;
        for (frame, motion) in self.frame_ids.iter().zip(motions.as_slice().chunks(6)) {
            if !motion.iter().all(|value| value.is_finite()) {
                return Err(ResponseError::InfiniteMotion {
                    frame: frame.clone(),
                });
            }
        }
        Ok(Prediction {
            motions: (0..self.frame_ids.len())
                .map(|frame| motions.fixed_rows::<6>(6 * frame).into_owned())
                .collect(),
            temperatures,
            warnings: Vec::new(),
        })
    }
}

/// A device in the linear approximation.
#[derive(Debug, Clone)]
pub struct LinearModel<'a> {
    network: ThermalNetwork<'a>,
    tree: MechanicalTree<'a>,
    response: ThermalResponse,
}

impl<'a> LinearModel<'a> {
    /// Computes the response of a device, with motions relative to the frame `datum`.
    ///
    /// `times` are seconds after a sudden change of a load. Without any, only the settled response is computed,
    /// and heat capacities are not needed.
    ///
    /// # Errors
    ///
    /// Everything that prevents the reference state or the mechanical tree, [`ResponseError::InvalidTime`] and
    /// [`ResponseError::CapacitiesTooDifferent`].
    pub fn new(device: &'a Device, datum: &str, times: &[f64]) -> Result<Self, ResponseError> {
        if let Some(&time) = times.iter().find(|time| !time.is_finite() || **time < 0.0) {
            return Err(ResponseError::InvalidTime { time });
        }
        let manifest = device.manifest();
        let network = ThermalNetwork::new(device);
        let tree = MechanicalTree::new(device)?;
        let motions = motion_of_temperatures(&tree, datum, manifest.thermal.nodes.len())?;
        let influence = |temperatures: DMatrix<f64>| Influence {
            motions: product(&motions, &temperatures),
            temperatures,
        };

        let reference = Loads::reference(device);
        let state = network.steady(&reference)?;
        let with_capacity = !times.is_empty();
        let mut warnings = state.warnings;
        warnings.extend(limits(&network, &tree, with_capacity, &state.temperatures));

        let ambient = reference.ambient_temperature;
        let rise = DVector::from_vec(state.temperatures.clone()).add_scalar(-ambient);
        let slope = network.slope(&rise, ambient);
        // Heat into the nodes per unit of each load.
        let mut heat = DMatrix::zeros(rise.len(), 1 + network.source_nodes().len());
        heat.set_column(0, &network.ambient_slope(&rise, ambient));
        for (source, &node) in network.source_nodes().iter().enumerate() {
            heat[(node, 1 + source)] = 1.0;
        }
        let factor = network.factor(slope)?;
        let settled = factor.solve(&heat);

        let mut after = Vec::with_capacity(times.len());
        if with_capacity {
            let capacities = network.capacities()?;
            let (smallest, largest) = (capacities.min(), capacities.max());
            if largest > CAPACITY_RATIO * smallest {
                return Err(ResponseError::CapacitiesTooDifferent { smallest, largest });
            }
            let modes = Modes::new(&capacities, &factor.inverse(), &settled);
            for &time in times {
                after.push((time, influence(modes.after(time, &settled))));
            }
            warnings.extend(network.parts_without_nodes());
        }

        let mechanics = manifest.mechanics.iter();
        let frames = mechanics.clone().flat_map(|mechanics| &mechanics.frames);
        let joints = mechanics.flat_map(|mechanics| &mechanics.joints);
        let thermal = &manifest.thermal;
        let response = ThermalResponse {
            reference_loads: reference,
            reference_temperatures: state.temperatures,
            load_ids: std::iter::once(AMBIENT.to_owned())
                .chain(thermal.sources.iter().map(|source| source.id.clone()))
                .collect(),
            node_ids: thermal.nodes.iter().map(|node| node.id.clone()).collect(),
            frame_ids: frames.map(|frame| frame.id.clone()).collect(),
            reference_poses: tree.poses(datum)?,
            datum: datum.to_owned(),
            released_joints: joints
                .filter(|joint| joint.released)
                .map(|joint| joint.id.clone())
                .collect(),
            steady: influence(settled),
            after,
            warnings,
        };
        Ok(Self {
            network,
            tree,
            response,
        })
    }

    /// The response to each load.
    pub fn response(&self) -> &ThermalResponse {
        &self.response
    }

    /// The settled temperatures and motions for some loads, in the linear approximation.
    ///
    /// # Errors
    ///
    /// Loads that do not fit the device or are not possible, [`ResponseError::Impossible`] and
    /// [`ResponseError::InfiniteMotion`].
    pub fn predict(&self, loads: &Loads) -> Result<Prediction, ResponseError> {
        let mut prediction = self.response.predict(loads)?;
        let ambient = loads.ambient_temperature;
        let temperatures = &prediction.temperatures;
        let rise = DVector::from_vec(temperatures.clone()).add_scalar(-ambient);
        let (_, mut warnings) = self.network.validity(&rise, ambient);
        warnings.extend(limits(&self.network, &self.tree, false, temperatures));
        prediction.warnings = warnings;
        Ok(prediction)
    }

    /// The settled temperatures and motions for some loads by the full model, in which convection and radiation are not
    /// linear.
    ///
    /// # Errors
    ///
    /// Loads that do not fit the device or are not possible, or for which the model has no solution.
    pub fn full(&self, loads: &Loads) -> Result<Prediction, ResponseError> {
        let response = &self.response;
        let state = self.network.steady(loads)?;
        let changes = difference(&state.temperatures, &response.reference_temperatures);
        let mut warnings = state.warnings;
        warnings.extend(limits(
            &self.network,
            &self.tree,
            false,
            &state.temperatures,
        ));
        Ok(Prediction {
            motions: self.tree.motions(&changes, &response.datum)?,
            temperatures: state.temperatures,
            warnings,
        })
    }

    /// The temperatures and motions at `times` by the full model, for loads that change with time. The device has settled
    /// under the first loads of `history`; this need not be the reference state. The rules for `history` and `times` are those of
    /// [`ThermalNetwork::transient`].
    ///
    /// # Errors
    ///
    /// Those of [`Self::full`] for the first loads, and those of [`ThermalNetwork::transient`].
    pub fn full_over_time(
        &self,
        history: &[LoadPoint],
        times: &[f64],
    ) -> Result<PredictionOverTime, ResponseError> {
        let response = &self.response;
        let first = history.first().ok_or(ThermalError::NoLoads)?;
        let initial = self.network.steady(&first.loads)?;
        let course = self
            .network
            .transient(&initial.temperatures, history, times)?;
        let mut warnings = initial.warnings;
        warnings.extend(course.warnings);
        let mut motions = Vec::with_capacity(times.len());
        for temperatures in std::iter::once(&initial.temperatures).chain(&course.temperatures) {
            warnings.extend(limits(&self.network, &self.tree, true, temperatures));
        }
        for temperatures in &course.temperatures {
            let changes = difference(temperatures, &response.reference_temperatures);
            motions.push(self.tree.motions(&changes, &response.datum)?);
        }
        Ok(PredictionOverTime {
            temperatures: course.temperatures,
            motions,
            warnings: Warning::worst(warnings),
        })
    }

    /// The error of [`Self::predict`] for some loads: its result minus that of [`Self::full`].
    ///
    /// # Errors
    ///
    /// Those of [`Self::predict`] and [`Self::full`].
    pub fn linearisation_error(&self, loads: &Loads) -> Result<LinearisationError, ResponseError> {
        let linear = self.predict(loads)?;
        let full = self.full(loads)?;
        Ok(LinearisationError {
            temperatures: difference(&linear.temperatures, &full.temperatures),
            motions: linear
                .motions
                .iter()
                .zip(&full.motions)
                .map(|(linear, full)| linear - full)
                .collect(),
            warnings: full.warnings,
        })
    }
}

/// Warnings for nodes at whose temperature a value of a link, or their heat capacity, is not meant to be used.
fn limits(
    network: &ThermalNetwork<'_>,
    tree: &MechanicalTree<'_>,
    with_capacity: bool,
    temperatures: &[f64],
) -> Vec<Warning> {
    let mut valid = vec![[0.0, f64::INFINITY]; temperatures.len()];
    tree.limit(&mut valid);
    if with_capacity {
        network.limit_by_capacity(&mut valid);
    }
    network.outside(&valid, temperatures.iter().copied())
}

fn difference(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(a, b)| a - b).collect()
}

/// Motions of all frames relative to the datum, six rows per frame, per kelvin of each node.
fn motion_of_temperatures(
    tree: &MechanicalTree<'_>,
    datum: &str,
    nodes: usize,
) -> Result<DMatrix<f64>, MechanicalError> {
    let influences: Vec<_> = tree.influences(tree.datum(datum)?).collect();
    let mut motions = DMatrix::zeros(6 * influences.len(), nodes);
    for (frame, influence) in influences.iter().enumerate() {
        motions.rows_mut(6 * frame, 6).copy_from(influence);
    }
    Ok(motions)
}

/// The matrix product, column by column.
///
/// From six rows and columns on, the operator of `nalgebra` uses instructions that round differently from one processor to another.
fn product(a: &DMatrix<f64>, b: &DMatrix<f64>) -> DMatrix<f64> {
    let mut product = DMatrix::zeros(a.nrows(), b.ncols());
    for (mut column, of_b) in product.column_iter_mut().zip(b.column_iter()) {
        column.gemv(1.0, a, &of_b, 0.0);
    }
    product
}

/// The modes in which a linear network approaches its settled state.
///
/// With heat capacities `C` and conductances `K`, the eigenvalues of `C^½ K⁻¹ C^½` are the time constants. This
/// form keeps the precision of the slow modes. The fast ones lose it, but they have decayed long before it matters.
/// The eigenvalues of `C^-½ K C^-½`, the rates, would lose the slow ones.
struct Modes {
    time_constants: DVector<f64>,
    /// Shape of each mode, one column per mode, in kelvin.
    shapes: DMatrix<f64>,
    /// How much of each mode is missing at the start, one column per load.
    amplitudes: DMatrix<f64>,
}

impl Modes {
    fn new(capacities: &DVector<f64>, resistances: &DMatrix<f64>, settled: &DMatrix<f64>) -> Self {
        let root = capacities.map(f64::sqrt);
        let n = root.len();
        let scaled = DMatrix::from_fn(n, n, |i, j| root[i] * resistances[(i, j)] * root[j]);
        let eigen = scaled.symmetric_eigen();
        let scale = |matrix: &DMatrix<f64>, by: &DVector<f64>| {
            let mut scaled = matrix.clone();
            for mut column in scaled.column_iter_mut() {
                column.component_mul_assign(by);
            }
            scaled
        };
        Self {
            time_constants: eigen.eigenvalues,
            amplitudes: product(&eigen.eigenvectors.transpose(), &scale(settled, &root)),
            shapes: scale(&eigen.eigenvectors, &root.map(f64::recip)),
        }
    }

    /// Temperature changes some time after a unit change of each load.
    fn after(&self, time: f64, settled: &DMatrix<f64>) -> DMatrix<f64> {
        if time == 0.0 {
            return settled * 0.0;
        }
        let mut missing = self.amplitudes.clone();
        for (mut row, &time_constant) in missing.row_iter_mut().zip(&self.time_constants) {
            // Rounding can make the smallest ones negative.
            row *= if time_constant > 0.0 {
                libm::exp(-time / time_constant)
            } else {
                0.0
            };
        }
        settled - product(&self.shapes, &missing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bits of a plain sum, whatever the processor can do.
    #[test]
    fn the_bits_of_a_product() {
        let a = DMatrix::from_fn(9, 8, |i, j| 1.0 / (1 + 3 * i + 7 * j) as f64);
        let b = DMatrix::from_fn(8, 7, |i, j| 1.0 / (2 + 5 * i + j) as f64 - 0.1);
        let plain = DMatrix::from_fn(9, 7, |i, j| {
            (0..8).fold(0.0, |sum, k| sum + a[(i, k)] * b[(k, j)])
        });
        assert_eq!(product(&a, &b), plain);
    }
}
