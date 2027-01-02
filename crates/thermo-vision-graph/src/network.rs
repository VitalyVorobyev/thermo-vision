use std::collections::BTreeMap;

use nalgebra::{DMatrix, DVector};
use thermo_vision_device::{
    AMBIENT, AMBIENT_RANGE, Coupling, Device, Material, NodeBody, Part, Quantity,
};
use thiserror::Error;

use crate::air::{self, Coefficient};
use crate::cavity::{CavitySurface, cavity_exchange};
use crate::factor::Factor;
use crate::{NodeCheck, SMALL_RATIO, Warning};

/// A Newton step below this size in kelvin ends the iteration. The step after it would be of the order of
/// its square.
const SMALL_STEP: f64 = 1e-9;

/// A step of this size in kelvin is accepted if rounding prevents a better balance, which happens when
/// very good and very bad conductors meet.
pub(crate) const ROUNDING_STEP: f64 = 1e-6;

const MOST_ITERATIONS: usize = 100;

/// A node whose way to the surroundings is worse than its other paths by more than this factor is
/// refused. Up to there, rounding leaves about nine of sixteen digits.
const WORST_RATIO: f64 = 1e-7;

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

    /// Checks that these are possible loads of a device.
    ///
    /// # Errors
    ///
    /// [`ThermalError::WrongNumberOfPowers`], [`ThermalError::InvalidPower`] and [`ThermalError::InvalidAmbient`].
    pub fn check_for(&self, device: &Device) -> Result<(), ThermalError> {
        let sources = device.manifest().thermal.sources.iter();
        self.check(sources.map(|source| source.id.as_str()))
    }

    /// Are these possible loads for the given sources?
    pub(crate) fn check<'a>(
        &self,
        sources: impl ExactSizeIterator<Item = &'a str>,
    ) -> Result<(), ThermalError> {
        if self.source_powers.len() != sources.len() {
            return Err(ThermalError::WrongNumberOfPowers {
                found: self.source_powers.len(),
                expected: sources.len(),
            });
        }
        for (id, &value) in sources.zip(&self.source_powers) {
            if !value.is_finite() {
                return Err(ThermalError::InvalidPower {
                    source_id: id.to_owned(),
                    value,
                });
            }
        }
        let value = self.ambient_temperature;
        if AMBIENT_RANGE.contains(&value) {
            Ok(())
        } else {
            Err(ThermalError::InvalidAmbient { value })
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
    /// The way from a node to the surroundings is so much worse than its other paths that rounding would
    /// decide its temperature.
    #[error(
        "node `{node}` is connected to its neighbours more than ten million times better than to the \
         surroundings, too much to compute its temperature; merge it with a neighbour, or check \
         the films if it is a cavity"
    )]
    TooDifferentConductances {
        /// Id of one of the nodes.
        node: String,
    },
    /// The iteration did not arrive at a balance of heat. Usually there is none, because a cooler takes
    /// more heat than can flow in.
    #[error(
        "no steady state found, the worst node is out of balance by {imbalance:.1e} W; does a cooler \
         take more heat than can flow in?"
    )]
    NoSteadyState {
        /// Largest imbalance of a node in watts.
        imbalance: f64,
    },
    /// A node without heat capacity has no warm-up.
    #[error("node `{node}` has no heat capacity: {missing}")]
    NoCapacity {
        /// Id of the node.
        node: String,
        /// What the manifest needs.
        missing: String,
    },
    /// The number of initial temperatures differs from the number of nodes.
    #[error("{found} initial temperatures for {expected} nodes")]
    WrongNumberOfTemperatures {
        /// Number of temperatures given.
        found: usize,
        /// Number of nodes.
        expected: usize,
    },
    /// An initial temperature is not possible.
    #[error(
        "an initial temperature of {value} in node `{node}` is not possible, it is in kelvin, from 100 \
         to 1000"
    )]
    InvalidInitial {
        /// Id of the node.
        node: String,
        /// The temperature.
        value: f64,
    },
    /// The history of the loads is empty.
    #[error("the history of the loads needs at least one point")]
    NoLoads,
    /// A time is not finite or out of order, or an output lies before the first point of the history.
    #[error(
        "the time {time} s is not possible; times are finite and in order, and outputs do not lie before \
         the first load"
    )]
    InvalidTime {
        /// The time in seconds.
        time: f64,
    },
    /// The temperatures cannot be followed further, even in the shortest steps. Either a cooler takes more heat
    /// than can flow in and a node approaches absolute zero, or a power is far too large.
    #[error(
        "the temperatures cannot be computed beyond {time} s, because they approach absolute zero or \
         change by too much; check the powers, above all those of coolers"
    )]
    NoTransient {
        /// The time in seconds.
        time: f64,
    },
}

/// Temperatures that no longer change.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct SteadyState {
    /// Temperature of each node in kelvin.
    pub temperatures: Vec<f64>,
    /// Heat through each coupling in watts, from its first to its second end. For a surface this is the
    /// heat given to the surroundings, or to the air and to the other walls of its cavity.
    pub heat_flows: Vec<f64>,
    /// The numbers behind the warnings on single nodes, for every node of a part that has a surface.
    pub checks: Vec<NodeCheck>,
    /// Reasons to trust the result less.
    pub warnings: Vec<Warning>,
}

/// Temperatures that change with time.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Transient {
    /// Temperature of each node in kelvin, one list per time.
    pub temperatures: Vec<Vec<f64>>,
    /// Reasons to trust the result less, up to the last output. Of several warnings on the same subject,
    /// this is the one with the largest number.
    pub warnings: Vec<Warning>,
}

/// The thermal network of a device.
///
/// Heat flows are `G (T_a − T_b)` with a constant `G` for conduction and joints. A surface loses
/// `A (h + h_r) (T − T_ambient)`, where the radiation coefficient `h_r`, and `h` for natural convection,
/// depend on both temperatures.
///
/// The node of a cavity is its air, whose temperature takes the place of `T_ambient` for the films. Radiation passes the air: the walls of
/// a cavity exchange it among each other, as [`cavity_exchange`](crate::cavity_exchange) describes. Natural convection uses
/// the same formula as in the open. That holds while air can circulate between the walls. In a gap narrower than about `2 k / h`, which is 10 mm
/// for `h` = 5 W/(m² K), it conducts, and more than two films in a row: this needs a given film or a conductance.
#[derive(Debug, Clone)]
pub struct ThermalNetwork<'d> {
    device: &'d Device,
    parts: BTreeMap<&'d str, (&'d Part, &'d Material)>,
    /// The ends of each coupling. `None` is the surroundings.
    ends: Vec<(Option<usize>, Option<usize>)>,
    /// The node of each source.
    source_nodes: Vec<usize>,
    /// Radiation between the walls of the cavities.
    exchanges: Vec<Exchange>,
}

/// Two walls of a cavity that radiate to each other.
#[derive(Debug, Clone)]
struct Exchange {
    /// Positions of the two surfaces among the couplings.
    surfaces: [usize; 2],
    /// Their nodes.
    nodes: [usize; 2],
    /// The heat is `σ area (T_i⁴ − T_j⁴)`.
    area: f64,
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
        let ends: Vec<_> = thermal
            .couplings
            .iter()
            .map(|coupling| {
                let (a, b) = coupling.ends();
                (end(a), end(b))
            })
            .collect();
        Self {
            device,
            parts: manifest
                .parts
                .iter()
                .map(|part| (part.id.as_str(), (part, materials[part.material.as_str()])))
                .collect(),
            exchanges: exchanges(&thermal.couplings, &ends),
            ends,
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
    /// Loads that do not fit the device or are not possible,
    /// [`ThermalError::TooDifferentConductances`] and [`ThermalError::NoSteadyState`].
    pub fn steady(&self, loads: &Loads) -> Result<SteadyState, ThermalError> {
        self.check(loads)?;
        let ambient = loads.ambient_temperature;
        let heat = self.heat(loads);

        // The unknowns are the differences from the ambient temperature: subtracting two temperatures
        // near 300 K would cost three digits.
        let mut rise = DVector::zeros(self.node_count());
        let mut residual = &heat - self.outflow(&rise, ambient);
        for _ in 0..MOST_ITERATIONS {
            let no_steady_state = ThermalError::NoSteadyState {
                imbalance: residual.amax(),
            };
            let slope = self.slope(&rise, ambient);
            if slope.iter().any(|entry| !entry.is_finite()) {
                return Err(no_steady_state);
            }
            let factor = self.factor(slope)?;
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

    /// Heat that the sources release in each node.
    pub(crate) fn heat(&self, loads: &Loads) -> DVector<f64> {
        let mut heat = DVector::zeros(self.node_count());
        for (&node, power) in self.source_nodes.iter().zip(&loads.source_powers) {
            heat[node] += power;
        }
        heat
    }

    pub(crate) fn device(&self) -> &'d Device {
        self.device
    }

    pub(crate) fn part(&self, id: &str) -> (&'d Part, &'d Material) {
        self.parts[id]
    }

    /// Sum of the weights of the nodes of a part.
    pub(crate) fn total_weight(&self, part: &str) -> f64 {
        let nodes = &self.device.manifest().thermal.nodes;
        nodes
            .iter()
            .filter_map(|node| match &node.body {
                NodeBody::Part {
                    part: id, weight, ..
                } if id == part => Some(weight),
                _ => None,
            })
            .sum()
    }

    pub(crate) fn check(&self, loads: &Loads) -> Result<(), ThermalError> {
        loads.check_for(self.device)
    }

    fn couplings(&self) -> &'d [Coupling] {
        &self.device.manifest().thermal.couplings
    }

    fn node_count(&self) -> usize {
        self.device.manifest().thermal.nodes.len()
    }

    /// Conductance of a coupling in W/K at the temperatures of its ends, which matter only for a surface. `emissivity` is for its radiation to
    /// the second end.
    fn conductance(&self, coupling: &Coupling, emissivity: f64, [a, b]: [f64; 2]) -> Coefficient {
        let constant = Coefficient::constant;
        match coupling {
            Coupling::Conduction {
                part, length, area, ..
            } => constant(conductivity(self.parts[part.as_str()].1).value * area / length),
            Coupling::Contact {
                coefficient, area, ..
            } => constant(coefficient.value * area),
            Coupling::Conductance { conductance, .. } => constant(conductance.value),
            Coupling::Surface { area, film, .. } => {
                let radiation = air::radiation(emissivity, a, b);
                let film = Coefficient::of_film(film, a, b);
                Coefficient {
                    secant: area * (film.secant + radiation.secant),
                    tangent: area * (film.tangent + radiation.tangent),
                    ambient_tangent: area * (film.ambient_tangent + radiation.ambient_tangent),
                }
            }
        }
    }

    /// Conductance of every coupling with its ends. Of a surface in a cavity, only the film: the air is no end for radiation.
    fn paths(
        &self,
        rise: &DVector<f64>,
        ambient: f64,
    ) -> impl Iterator<Item = (Option<usize>, Option<usize>, Coefficient)> {
        let at = move |end: Option<usize>| ambient + end.map_or(0.0, |node| rise[node]);
        self.couplings()
            .iter()
            .zip(&self.ends)
            .map(move |(coupling, &(a, b))| {
                let emissivity = match coupling {
                    Coupling::Surface { emissivity, .. } if b.is_none() => emissivity.value,
                    _ => 0.0,
                };
                let conductance = self.conductance(coupling, emissivity, [at(a), at(b)]);
                (a, b, conductance)
            })
    }

    /// Conductance in W/K of the radiation between each two walls of a cavity.
    fn radiation(
        &self,
        rise: &DVector<f64>,
        ambient: f64,
    ) -> impl Iterator<Item = (&Exchange, Coefficient)> {
        self.exchanges.iter().map(move |exchange| {
            let [a, b] = exchange.nodes.map(|node| ambient + rise[node]);
            (exchange, air::radiation(exchange.area, a, b))
        })
    }

    /// Heat through each coupling, from its first to its second end, with the radiation that a surface in a cavity gives to the others.
    fn flows(&self, rise: &DVector<f64>, ambient: f64) -> Vec<f64> {
        let at = |end: Option<usize>| end.map_or(0.0, |node| rise[node]);
        let mut flows: Vec<f64> = self
            .paths(rise, ambient)
            .map(|(a, b, conductance)| conductance.secant * (at(a) - at(b)))
            .collect();
        for (exchange, conductance) in self.radiation(rise, ambient) {
            let [a, b] = exchange.nodes;
            let flow = conductance.secant * (rise[a] - rise[b]);
            flows[exchange.surfaces[0]] += flow;
            flows[exchange.surfaces[1]] -= flow;
        }
        flows
    }

    /// Every way for heat between two nodes, or from a node to the surroundings.
    fn all_paths(
        &self,
        rise: &DVector<f64>,
        ambient: f64,
    ) -> impl Iterator<Item = (Option<usize>, Option<usize>, Coefficient)> {
        let radiation = self.radiation(rise, ambient);
        let radiation = radiation.map(|(exchange, conductance)| {
            let [a, b] = exchange.nodes;
            (Some(a), Some(b), conductance)
        });
        self.paths(rise, ambient).chain(radiation)
    }

    /// Heat that leaves each node.
    pub(crate) fn outflow(&self, rise: &DVector<f64>, ambient: f64) -> DVector<f64> {
        let at = |end: Option<usize>| end.map_or(0.0, |node| rise[node]);
        let mut outflow = DVector::zeros(self.node_count());
        for (a, b, conductance) in self.all_paths(rise, ambient) {
            let flow = conductance.secant * (at(a) - at(b));
            if let Some(a) = a {
                outflow[a] += flow;
            }
            if let Some(b) = b {
                outflow[b] -= flow;
            }
        }
        outflow
    }

    /// Derivative of [`Self::outflow`], one column per node that changes. What leaves a node arrives elsewhere, so the diagonal of a
    /// column is the sum of its other numbers, which are negative, and of the way to the surroundings. The matrix is symmetric only
    /// without cavities: a film and radiation change differently with the temperatures of their two ends.
    pub(crate) fn slope(&self, rise: &DVector<f64>, ambient: f64) -> DMatrix<f64> {
        let mut slope = DMatrix::zeros(self.node_count(), self.node_count());
        for (a, b, conductance) in self.all_paths(rise, ambient) {
            for (from, to, tangent) in [
                (a, b, conductance.tangent),
                (b, a, conductance.ambient_tangent),
            ] {
                let Some(from) = from else {
                    continue;
                };
                slope[(from, from)] += tangent;
                if let Some(to) = to {
                    slope[(to, from)] -= tangent;
                }
            }
        }
        slope
    }

    /// Heat into each node per kelvin of the ambient temperature, while the nodes keep theirs.
    pub(crate) fn ambient_slope(&self, rise: &DVector<f64>, ambient: f64) -> DVector<f64> {
        let mut slope = DVector::zeros(self.node_count());
        for (a, b, conductance) in self.paths(rise, ambient) {
            if let (Some(node), None) | (None, Some(node)) = (a, b) {
                slope[node] += conductance.ambient_tangent;
            }
        }
        slope
    }

    pub(crate) fn source_nodes(&self) -> &[usize] {
        &self.source_nodes
    }

    /// Factors of [`Self::slope`], refused if rounding decides one of the pivots.
    ///
    /// A pivot is a difference from the diagonal: what is left of the conductances of a node when all earlier nodes are free to
    /// follow it.
    pub(crate) fn factor(&self, slope: DMatrix<f64>) -> Result<Factor, ThermalError> {
        Factor::new(slope, WORST_RATIO).map_err(|lost| ThermalError::TooDifferentConductances {
            node: self.device.manifest().thermal.nodes[lost].id.clone(),
        })
    }

    fn state(&self, rise: &DVector<f64>, ambient: f64) -> SteadyState {
        let (checks, warnings) = self.validity(rise, ambient);
        SteadyState {
            temperatures: rise.iter().map(|rise| ambient + rise).collect(),
            heat_flows: self.flows(rise, ambient),
            checks,
            warnings,
        }
    }

    /// The checks of the nodes, and the reasons to trust these temperatures less.
    pub(crate) fn validity(
        &self,
        rise: &DVector<f64>,
        ambient: f64,
    ) -> (Vec<NodeCheck>, Vec<Warning>) {
        let mut warnings = Vec::new();
        let checks = self.node_checks(rise, ambient, &mut warnings);
        self.check_validity(rise, ambient, &mut warnings);
        warnings.extend(self.unused_holds());
        (checks, warnings)
    }

    /// Is one temperature per node enough?
    fn node_checks(
        &self,
        rise: &DVector<f64>,
        ambient: f64,
        warnings: &mut Vec<Warning>,
    ) -> Vec<NodeCheck> {
        let nodes = &self.device.manifest().thermal.nodes;
        let at = |end: Option<usize>| ambient + end.map_or(0.0, |node| rise[node]);
        let mut checks = Vec::new();
        for (node, entry) in nodes.iter().enumerate() {
            let NodeBody::Part {
                part: id,
                weight,
                length,
            } = &entry.body
            else {
                continue;
            };
            let mut surfaces = 0.0;
            let mut largest_coefficient = 0.0_f64;
            for (coupling, &(a, b)) in self.couplings().iter().zip(&self.ends) {
                if let Coupling::Surface {
                    area, emissivity, ..
                } = coupling
                    && a == Some(node)
                {
                    // What a warmer place of the wall radiates more, which is all that counts inside of the wall, follows its own
                    // emissivity also in a cavity. Its air stands for the temperature of the other walls.
                    let conductance = self.conductance(coupling, emissivity.value, [at(a), at(b)]);
                    surfaces += conductance.secant;
                    largest_coefficient = largest_coefficient.max(conductance.secant / area);
                }
            }
            if surfaces == 0.0 {
                continue;
            }
            let (part, material) = self.parts[id.as_str()];
            let Some(conductivity) = &material.conductivity else {
                warnings.push(Warning::NotChecked {
                    node: entry.id.clone(),
                    material: material.id.clone(),
                });
                continue;
            };
            let volume = part.shape.volume() * weight / self.total_weight(id);
            let check = NodeCheck {
                node,
                across: largest_coefficient * part.shape.thickness() / conductivity.value,
                along: surfaces * length * length / (conductivity.value * volume),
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

    /// What the description says about joints matters for motions, but not to this model. Without mechanics there are no motions.
    fn unused_holds(&self) -> impl Iterator<Item = Warning> {
        let moves = self.device().manifest().mechanics.is_some();
        let holding = self
            .couplings()
            .iter()
            .filter(move |coupling| moves && coupling.holds().is_some());
        holding.map(|coupling| Warning::HoldNotUsed {
            coupling: coupling.id().to_owned(),
        })
    }

    /// Is every value used at temperatures for which it is meant?
    fn check_validity(&self, rise: &DVector<f64>, ambient: f64, warnings: &mut Vec<Warning>) {
        for (coupling, &(a, b)) in self.couplings().iter().zip(&self.ends) {
            let at = |node: usize| ambient + rise[node];
            // For a surface, the cavity takes the place of the surroundings.
            if let (Coupling::Surface { .. }, Some(wall), Some(cavity)) = (coupling, a, b) {
                warnings.extend(Warning::of_coupling(coupling, &[at(wall)], at(cavity)));
                continue;
            }
            let ends: Vec<f64> = [a, b].into_iter().flatten().map(at).collect();
            if let Coupling::Conduction { part, .. } = coupling {
                let conductivity = conductivity(self.parts[part.as_str()].1);
                let value = ("conductivity", conductivity);
                warnings.extend(Warning::outside(coupling.id(), value, &ends));
            }
            warnings.extend(Warning::of_coupling(coupling, &ends, ambient));
        }
    }
}

/// Radiation between the walls of every cavity.
fn exchanges(couplings: &[Coupling], ends: &[(Option<usize>, Option<usize>)]) -> Vec<Exchange> {
    // The surfaces of each cavity, with their positions and nodes.
    type Places<'a> = (Vec<(usize, usize)>, Vec<CavitySurface<'a>>);
    let mut cavities: BTreeMap<usize, Places<'_>> = BTreeMap::new();
    for (position, (coupling, &ends)) in couplings.iter().zip(ends).enumerate() {
        if let Coupling::Surface {
            area,
            emissivity,
            wall,
            ..
        } = coupling
            && let (Some(node), Some(cavity)) = ends
        {
            let (places, surfaces) = cavities.entry(cavity).or_default();
            places.push((position, node));
            surfaces.push(CavitySurface {
                area: *area,
                emissivity: emissivity.value,
                wall: wall.as_deref(),
            });
        }
    }
    let mut exchanges = Vec::new();
    for (places, surfaces) in cavities.values() {
        for (pair, area) in cavity_exchange(surfaces) {
            let [(one, a), (other, b)] = pair.map(|surface| places[surface]);
            // Two surfaces of one node have the same temperature.
            if a != b {
                exchanges.push(Exchange {
                    surfaces: [one, other],
                    nodes: [a, b],
                    area,
                });
            }
        }
    }
    exchanges
}

fn conductivity(material: &Material) -> &Quantity {
    material
        .conductivity
        .as_ref()
        .expect("a valid device has the conductivity of every part that conducts")
}

/// Limits a range of temperatures to those for which a value is meant.
pub(crate) fn narrow(range: &mut [f64; 2], value: &Quantity) {
    if let Some([low, high]) = value.valid {
        *range = [range[0].max(low), range[1].min(high)];
    }
}
