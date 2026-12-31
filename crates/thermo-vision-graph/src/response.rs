use nalgebra::{DMatrix, DVector, Vector6};
use thermo_vision_device::{AMBIENT, Device};
use thiserror::Error;

use crate::transient::outside;
use crate::{Loads, MechanicalError, MechanicalTree, ThermalError, ThermalNetwork, Warning};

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
    /// The response belongs to another device.
    #[error("the response was computed for another device")]
    OtherDevice,
}

/// Changes per unit change of each load. The first column belongs to the ambient temperature, per kelvin; the
/// others to the heat sources in the order of the manifest, per watt.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Influence {
    /// Temperature change in kelvin, one row per node.
    pub temperatures: DMatrix<f64>,
    /// Small motion relative to the datum, `[rx, ry, rz, tx, ty, tz]` in radians and metres. Six rows per frame.
    pub motions: DMatrix<f64>,
}

/// Temperatures and motions for some loads.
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

/// The linear response of a device to its loads: the ambient temperature and the power of each heat source.
///
/// It is the derivative in the reference state, in which the device was calibrated. So it may be multiplied
/// only with *changes* of the loads since then, never with the loads themselves. Its columns are the
/// contributions of the single loads.
///
/// It assumes that closed joints neither slip nor open, and that released joints carry nothing. Convection and
/// radiation are not linear; [`Self::linearisation_error`] tells what this costs for given loads.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ThermalResponse {
    /// The loads in the reference state.
    pub reference: Loads,
    /// Ids of the loads, one per column: `ambient`, then the heat sources.
    pub loads: Vec<String>,
    /// Ids of the nodes.
    pub nodes: Vec<String>,
    /// Temperature of each node in the reference state, in kelvin.
    pub temperatures: Vec<f64>,
    /// Temperatures in kelvin for which all values that belong to a node are meant, one range per node.
    /// Without any limit from zero to infinity.
    pub valid: Vec<[f64; 2]>,
    /// Ids of the frames.
    pub frames: Vec<String>,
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
    /// The response of a device, with motions relative to the frame `datum`.
    ///
    /// `times` are seconds after a sudden change of a load. Without any, only the settled response is computed,
    /// and heat capacities are not needed.
    ///
    /// # Errors
    ///
    /// Everything that prevents the reference state or the mechanical tree, and
    /// [`ResponseError::InvalidTime`].
    pub fn new(device: &Device, datum: &str, times: &[f64]) -> Result<Self, ResponseError> {
        if let Some(&time) = times.iter().find(|time| !time.is_finite() || **time < 0.0) {
            return Err(ResponseError::InvalidTime { time });
        }
        let manifest = device.manifest();
        let network = ThermalNetwork::new(device);
        let tree = MechanicalTree::new(device)?;
        let motions = motion_of_temperatures(&tree, datum, manifest.thermal.nodes.len())?;
        let influence = |temperatures: DMatrix<f64>| Influence {
            motions: &motions * &temperatures,
            temperatures,
        };

        let reference = Loads::reference(device);
        let state = network.steady(&reference)?;
        let mut warnings = state.warnings;
        let mut valid = vec![[0.0, f64::INFINITY]; state.temperatures.len()];
        network.limit(&mut valid);
        tree.limit(&mut valid);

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
        if !times.is_empty() {
            let modes = Modes::new(&network.capacities()?, &factor.inverse(), &settled);
            for &time in times {
                after.push((time, influence(modes.after(time, &settled))));
            }
            network.limit_by_capacity(&mut valid);
            warnings.extend(network.parts_without_nodes());
        }

        let mechanics = manifest.mechanics.iter();
        let frames = mechanics.clone().flat_map(|mechanics| &mechanics.frames);
        let joints = mechanics.flat_map(|mechanics| &mechanics.joints);
        let sources = manifest.thermal.sources.iter();
        Ok(Self {
            reference,
            loads: std::iter::once(AMBIENT.to_owned())
                .chain(sources.map(|source| source.id.clone()))
                .collect(),
            nodes: ids(device),
            temperatures: state.temperatures,
            valid,
            frames: frames.map(|frame| frame.id.clone()).collect(),
            datum: datum.to_owned(),
            released_joints: joints
                .filter(|joint| joint.released)
                .map(|joint| joint.id.clone())
                .collect(),
            steady: influence(settled),
            after,
            warnings,
        })
    }

    /// The settled temperatures and motions for some loads, in the linear approximation.
    ///
    /// # Errors
    ///
    /// Loads that do not fit the device or are not possible.
    pub fn predict(&self, loads: &Loads) -> Result<Prediction, ResponseError> {
        loads.check(self.loads[1..].iter().map(String::as_str))?;
        let changes = DVector::from_iterator(
            self.loads.len(),
            std::iter::once(loads.ambient_temperature - self.reference.ambient_temperature).chain(
                loads
                    .source_powers
                    .iter()
                    .zip(&self.reference.source_powers)
                    .map(|(now, then)| now - then),
            ),
        );
        let temperatures: Vec<f64> = self
            .temperatures
            .iter()
            .zip(&(&self.steady.temperatures * &changes))
            .map(|(reference, change)| reference + change)
            .collect();
        let motions = &self.steady.motions * &changes;
        let nodes = self.nodes.iter().map(String::as_str);
        let states = nodes.zip(self.valid.iter().copied());
        Ok(Prediction {
            motions: (0..self.frames.len())
                .map(|frame| motions.fixed_rows::<6>(6 * frame).into_owned())
                .collect(),
            warnings: outside(states.zip(temperatures.iter().copied())),
            temperatures,
        })
    }

    /// What the linear approximation gets wrong for some loads: [`Self::predict`] minus the solution of the
    /// full model, for temperatures and motions. The warnings are those of the full solution.
    ///
    /// `device` is the one for which the response was computed.
    ///
    /// # Errors
    ///
    /// Loads for which the full model has no solution, and [`ResponseError::OtherDevice`].
    pub fn linearisation_error(
        &self,
        device: &Device,
        loads: &Loads,
    ) -> Result<Prediction, ResponseError> {
        let network = ThermalNetwork::new(device);
        let is_same = ids(device) == self.nodes
            && Loads::reference(device) == self.reference
            && network.steady(&self.reference)?.temperatures == self.temperatures;
        if !is_same {
            return Err(ResponseError::OtherDevice);
        }
        let linear = self.predict(loads)?;
        let full = network.steady(loads)?;
        let changes: Vec<f64> = difference(&full.temperatures, &self.temperatures);
        let motions = MechanicalTree::new(device)?.motions(&changes, &self.datum)?;
        if motions.len() != self.frames.len() {
            return Err(ResponseError::OtherDevice);
        }
        Ok(Prediction {
            temperatures: difference(&linear.temperatures, &full.temperatures),
            motions: linear
                .motions
                .iter()
                .zip(&motions)
                .map(|(linear, full)| linear - full)
                .collect(),
            warnings: full.warnings,
        })
    }
}

fn ids(device: &Device) -> Vec<String> {
    let nodes = &device.manifest().thermal.nodes;
    nodes.iter().map(|node| node.id.clone()).collect()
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
            amplitudes: eigen.eigenvectors.transpose() * scale(settled, &root),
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
        settled - &self.shapes * missing
    }
}
