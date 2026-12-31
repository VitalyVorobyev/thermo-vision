use std::collections::BTreeMap;

use nalgebra::{DMatrix, DVector};
use thermo_vision_device::{AMBIENT, Coupling, Device, Film, Material, NodeBody, Part, Quantity};
use thiserror::Error;

use crate::air::{self, Coefficient, LARGEST_RAYLEIGH};
use crate::{NodeCheck, SMALL_RATIO, Warning};

/// A Newton step below this size in kelvin ends the iteration. The step after it would be of the order of
/// its square.
const SMALL_STEP: f64 = 1e-9;

/// A step of this size in kelvin is accepted if rounding prevents a better balance, which happens when
/// very good and very bad conductors meet.
const ROUNDING_STEP: f64 = 1e-6;

const MOST_ITERATIONS: usize = 100;

/// Ambient temperatures for which the air data are used, in kelvin.
const AMBIENT_RANGE: std::ops::RangeInclusive<f64> = 100.0..=1000.0;

/// The physical loads of a device.
#[derive(Debug, Clone, PartialEq)]
pub struct Loads {
    /// Temperature of air and walls in kelvin.
    pub ambient_temperature: f64,
    /// Power of each heat source in watts, in the order of the manifest.
    pub source_powers: Vec<f64>,
}

impl Loads {
    /// The loads during the calibration.
    #[must_use]
    pub fn reference(device: &Device) -> Self {
        let thermal = &device.manifest().thermal;
        Self {
            ambient_temperature: thermal.ambient.reference_temperature.value,
            source_powers: thermal
                .sources
                .iter()
                .map(|source| source.reference_power.value)
                .collect(),
        }
    }
}

/// Why temperatures could not be computed.
#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum ThermalError {
    /// The number of powers differs from the number of heat sources.
    #[error("{found} powers for {expected} heat sources")]
    WrongNumberOfPowers {
        /// Number of powers given.
        found: usize,
        /// Number of heat sources.
        expected: usize,
    },
    /// A power is not finite.
    #[error("the power of source `{source_id}` is {value}, it must be finite")]
    InvalidPower {
        /// Id of the source.
        source_id: String,
        /// The power.
        value: f64,
    },
    /// The ambient temperature is not possible.
    #[error("an ambient temperature of {value} is not possible, it is in kelvin, from 100 to 1000")]
    InvalidAmbient {
        /// The temperature.
        value: f64,
    },
    /// No temperatures balance the heat. A cooler that takes more heat than can flow in has no steady
    /// state.
    #[error(
        "no steady state found; the heat of the worst node is out of balance by {imbalance:e} W"
    )]
    NoSteadyState {
        /// Largest imbalance of a node in watts.
        imbalance: f64,
    },
}

/// Temperatures that no longer change.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct SteadyState {
    /// Temperature of each node in kelvin.
    pub temperatures: Vec<f64>,
    /// Heat through each coupling in watts, from its first to its second end. For a surface this is the
    /// heat given to the surroundings.
    pub heat_flows: Vec<f64>,
    /// The numbers behind the warnings on single nodes, for every node of a part that has a surface.
    pub checks: Vec<NodeCheck>,
    /// Reasons to trust the result less.
    pub warnings: Vec<Warning>,
}

/// The thermal network of a device.
///
/// Heat flows are `G (T_a − T_b)` with a constant `G` for conduction and joints. A surface loses
/// `A (h + h_r) (T − T_ambient)`, where the radiation coefficient `h_r`, and `h` for natural convection,
/// depend on the temperature.
#[derive(Debug, Clone)]
pub struct ThermalNetwork<'d> {
    device: &'d Device,
    parts: BTreeMap<&'d str, (&'d Part, &'d Material)>,
    /// The ends of each coupling. `None` is the surroundings.
    ends: Vec<(Option<usize>, Option<usize>)>,
    /// The node of each source.
    source_nodes: Vec<usize>,
}

impl<'d> ThermalNetwork<'d> {
    /// The network of a device.
    #[must_use]
    pub fn new(device: &'d Device) -> Self {
        let manifest = device.manifest();
        let thermal = &manifest.thermal;
        let nodes: BTreeMap<&str, usize> = thermal
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (node.id.as_str(), i))
            .collect();
        let materials: BTreeMap<&str, &Material> = manifest
            .materials
            .iter()
            .map(|material| (material.id.as_str(), material))
            .collect();
        let end = |id: &str| (id != AMBIENT).then(|| nodes[id]);
        Self {
            device,
            parts: manifest
                .parts
                .iter()
                .map(|part| (part.id.as_str(), (part, materials[part.material.as_str()])))
                .collect(),
            ends: thermal
                .couplings
                .iter()
                .map(|coupling| {
                    let (a, b) = coupling.ends();
                    (end(a), end(b))
                })
                .collect(),
            source_nodes: thermal
                .sources
                .iter()
                .map(|source| nodes[source.node.as_str()])
                .collect(),
        }
    }

    /// The temperatures that the device reaches when the loads stay constant.
    ///
    /// # Errors
    ///
    /// Loads that do not fit the device or are not possible, and [`ThermalError::NoSteadyState`].
    pub fn steady(&self, loads: &Loads) -> Result<SteadyState, ThermalError> {
        self.check(loads)?;
        let ambient = loads.ambient_temperature;
        let mut heat = DVector::zeros(self.node_count());
        for (&node, power) in self.source_nodes.iter().zip(&loads.source_powers) {
            heat[node] += power;
        }

        // The unknowns are the differences from the ambient temperature: subtracting two temperatures
        // near 300 K would cost three digits.
        let mut rise = DVector::zeros(self.node_count());
        let mut residual = &heat - self.outflow(&rise, ambient);
        for _ in 0..MOST_ITERATIONS {
            let no_steady_state = ThermalError::NoSteadyState {
                imbalance: residual.amax(),
            };
            let Some(factor) = self.slope(&rise, ambient).cholesky() else {
                return Err(no_steady_state);
            };
            let step = factor.solve(&residual);
            let size = step.amax();
            if size <= SMALL_STEP {
                rise += step;
                return Ok(self.state(&rise, ambient));
            }
            // Half the step until the balance improves.
            let improved = std::iter::successors(Some(1.0), |scale| Some(0.5 * scale))
                .take(40)
                .find_map(|scale| {
                    let rise = &rise + scale * &step;
                    if rise.iter().any(|rise| ambient + rise <= 0.0) {
                        return None;
                    }
                    let next = &heat - self.outflow(&rise, ambient);
                    (next.norm_squared() < residual.norm_squared()).then_some((rise, next))
                });
            match improved {
                Some(better) => (rise, residual) = better,
                None if size <= ROUNDING_STEP => return Ok(self.state(&rise, ambient)),
                None => return Err(no_steady_state),
            }
        }
        Err(ThermalError::NoSteadyState {
            imbalance: residual.amax(),
        })
    }

    fn check(&self, loads: &Loads) -> Result<(), ThermalError> {
        let sources = &self.device.manifest().thermal.sources;
        if loads.source_powers.len() != sources.len() {
            return Err(ThermalError::WrongNumberOfPowers {
                found: loads.source_powers.len(),
                expected: sources.len(),
            });
        }
        for (source, &value) in sources.iter().zip(&loads.source_powers) {
            if !value.is_finite() {
                return Err(ThermalError::InvalidPower {
                    source_id: source.id.clone(),
                    value,
                });
            }
        }
        let value = loads.ambient_temperature;
        if AMBIENT_RANGE.contains(&value) {
            Ok(())
        } else {
            Err(ThermalError::InvalidAmbient { value })
        }
    }

    fn couplings(&self) -> &'d [Coupling] {
        &self.device.manifest().thermal.couplings
    }

    fn node_count(&self) -> usize {
        self.device.manifest().thermal.nodes.len()
    }

    /// Conductance of a coupling in W/K at the given temperature of its node, which matters only for a
    /// surface.
    fn conductance(&self, coupling: &Coupling, node: f64, ambient: f64) -> Coefficient {
        let constant = |conductance: f64| Coefficient {
            secant: conductance,
            tangent: conductance,
        };
        match coupling {
            Coupling::Conduction {
                part, length, area, ..
            } => constant(conductivity(self.parts[part.as_str()].1).value * area / length),
            Coupling::Contact {
                coefficient, area, ..
            } => constant(coefficient.value * area),
            Coupling::Conductance { conductance, .. } => constant(conductance.value),
            Coupling::Surface {
                area,
                film,
                emissivity,
                ..
            } => {
                let radiation = air::radiation(emissivity.value, node, ambient);
                let (factor, film) = match film {
                    Film::Given { coefficient } => (1.0, constant(coefficient.value)),
                    Film::Natural { height, factor } => (
                        factor.value,
                        air::natural_convection(*height, node, ambient),
                    ),
                };
                Coefficient {
                    secant: area * (factor * film.secant + radiation.secant),
                    tangent: area * (factor * film.tangent + radiation.tangent),
                }
            }
        }
    }

    /// Conductance of every coupling with its ends.
    fn paths(
        &self,
        rise: &DVector<f64>,
        ambient: f64,
    ) -> impl Iterator<Item = (Option<usize>, Option<usize>, Coefficient)> {
        self.couplings()
            .iter()
            .zip(&self.ends)
            .map(move |(coupling, &(a, b))| {
                let node = ambient + a.map_or(0.0, |a| rise[a]);
                (a, b, self.conductance(coupling, node, ambient))
            })
    }

    /// Heat through each coupling, from its first to its second end.
    fn flows(&self, rise: &DVector<f64>, ambient: f64) -> impl Iterator<Item = f64> {
        let at = |end: Option<usize>| end.map_or(0.0, |node| rise[node]);
        self.paths(rise, ambient)
            .map(move |(a, b, conductance)| conductance.secant * (at(a) - at(b)))
    }

    /// Heat that leaves each node through its couplings.
    fn outflow(&self, rise: &DVector<f64>, ambient: f64) -> DVector<f64> {
        let mut outflow = DVector::zeros(self.node_count());
        for (&(a, b), flow) in self.ends.iter().zip(self.flows(rise, ambient)) {
            if let Some(a) = a {
                outflow[a] += flow;
            }
            if let Some(b) = b {
                outflow[b] -= flow;
            }
        }
        outflow
    }

    /// Derivative of [`Self::outflow`]: symmetric and, as every node has a path to the surroundings,
    /// positive definite.
    fn slope(&self, rise: &DVector<f64>, ambient: f64) -> DMatrix<f64> {
        let mut slope = DMatrix::zeros(self.node_count(), self.node_count());
        for (a, b, conductance) in self.paths(rise, ambient) {
            for node in [a, b].into_iter().flatten() {
                slope[(node, node)] += conductance.tangent;
            }
            if let (Some(a), Some(b)) = (a, b) {
                slope[(a, b)] -= conductance.tangent;
                slope[(b, a)] -= conductance.tangent;
            }
        }
        slope
    }

    fn state(&self, rise: &DVector<f64>, ambient: f64) -> SteadyState {
        let mut warnings = Vec::new();
        let checks = self.node_checks(rise, ambient, &mut warnings);
        self.check_validity(rise, ambient, &mut warnings);
        SteadyState {
            temperatures: rise.iter().map(|rise| ambient + rise).collect(),
            heat_flows: self.flows(rise, ambient).collect(),
            checks,
            warnings,
        }
    }

    /// Is one temperature per node enough?
    fn node_checks(
        &self,
        rise: &DVector<f64>,
        ambient: f64,
        warnings: &mut Vec<Warning>,
    ) -> Vec<NodeCheck> {
        let nodes = &self.device.manifest().thermal.nodes;
        let part_of = |node: Option<usize>| match &nodes[node?].body {
            NodeBody::Part { part, .. } => Some(part.as_str()),
            NodeBody::Lump { .. } => None,
        };
        let paths: Vec<_> = self.paths(rise, ambient).collect();
        let mut checks = Vec::new();
        for (node, entry) in nodes.iter().enumerate() {
            let Some(id) = part_of(Some(node)) else {
                continue;
            };
            let mut surfaces = 0.0;
            let mut largest_coefficient = 0.0_f64;
            for (coupling, (a, _, conductance)) in self.couplings().iter().zip(&paths) {
                if let Coupling::Surface { area, .. } = coupling
                    && *a == Some(node)
                {
                    surfaces += conductance.secant;
                    largest_coefficient = largest_coefficient.max(conductance.secant / area);
                }
            }
            if surfaces == 0.0 {
                continue;
            }
            let (part, material) = self.parts[id];
            let Some(conductivity) = &material.conductivity else {
                warnings.push(Warning::NotChecked {
                    node: entry.id.clone(),
                    material: material.id.clone(),
                });
                continue;
            };
            // The weakest conduction to another node of the same part.
            let inside = self
                .couplings()
                .iter()
                .zip(&paths)
                .filter(|(coupling, (a, b, _))| {
                    matches!(coupling, Coupling::Conduction { .. })
                        && (*a == Some(node) || *b == Some(node))
                        && part_of(*a) == Some(id)
                        && part_of(*b) == Some(id)
                })
                .map(|(_, (_, _, conductance))| conductance.secant)
                .reduce(f64::min)
                .unwrap_or_else(|| {
                    let length = part.shape.length();
                    conductivity.value * part.shape.volume() / (length * length)
                });
            let check = NodeCheck {
                node,
                across: largest_coefficient * part.shape.thickness() / conductivity.value,
                along: surfaces / inside,
            };
            if check.across > SMALL_RATIO {
                warnings.push(Warning::ThickNode {
                    node: entry.id.clone(),
                    biot: check.across,
                });
            }
            if check.along > SMALL_RATIO {
                warnings.push(Warning::LongNode {
                    node: entry.id.clone(),
                    ratio: check.along,
                });
            }
            checks.push(check);
        }
        checks
    }

    /// Is every value used at temperatures for which it is meant?
    fn check_validity(&self, rise: &DVector<f64>, ambient: f64, warnings: &mut Vec<Warning>) {
        for (coupling, &(a, b)) in self.couplings().iter().zip(&self.ends) {
            let ends = || {
                [a, b]
                    .into_iter()
                    .flatten()
                    .map(|node| ambient + rise[node])
            };
            for (quantity, value) in self.values(coupling) {
                let Some(valid) = value.valid else { continue };
                let outside = |t: f64| (valid[0] - t).max(t - valid[1]);
                // The end that is furthest outside.
                let worst = ends().max_by(|s, t| outside(*s).total_cmp(&outside(*t)));
                if let Some(temperature) = worst
                    && outside(temperature) > 0.0
                {
                    warnings.push(Warning::OutsideValidity {
                        coupling: coupling.id().to_owned(),
                        quantity,
                        temperature,
                        valid,
                    });
                }
            }
            if let Coupling::Surface {
                film: Film::Natural { height, .. },
                ..
            } = coupling
            {
                let rayleigh = ends()
                    .map(|node| air::rayleigh(*height, node, ambient))
                    .fold(0.0, f64::max);
                if rayleigh > LARGEST_RAYLEIGH {
                    warnings.push(Warning::TurbulentAir {
                        coupling: coupling.id().to_owned(),
                        rayleigh,
                    });
                }
            }
        }
    }

    /// The physical values that a coupling uses, with their names.
    fn values<'a>(&'a self, coupling: &'a Coupling) -> Vec<(&'static str, &'a Quantity)> {
        match coupling {
            Coupling::Conduction { part, .. } => {
                vec![("conductivity", conductivity(self.parts[part.as_str()].1))]
            }
            Coupling::Contact { coefficient, .. } => vec![("coefficient", coefficient)],
            Coupling::Conductance { conductance, .. } => vec![("conductance", conductance)],
            Coupling::Surface {
                film, emissivity, ..
            } => {
                let film = match film {
                    Film::Given { coefficient } => ("film coefficient", coefficient),
                    Film::Natural { factor, .. } => ("film factor", factor),
                };
                vec![film, ("emissivity", emissivity)]
            }
        }
    }
}

fn conductivity(material: &Material) -> &Quantity {
    material
        .conductivity
        .as_ref()
        .expect("a valid device has the conductivity of every part that conducts")
}
