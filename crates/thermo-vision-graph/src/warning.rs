use std::collections::BTreeMap;
use std::fmt;

use serde::Serialize;

use thermo_vision_device::{Coupling, Film, Material, Quantity};

use crate::air::{self, AIR_RANGE, LARGEST_RAYLEIGH};

/// Up to this Biot number, and this ratio of surface to axial conductance, one temperature describes a
/// region with an error of about 3 %.
pub const SMALL_RATIO: f64 = 0.1;

/// How well one temperature describes the region of a node. Both numbers compare the heat that leaves
/// through the surfaces with the conduction inside. They do not see gradients from heat that crosses the
/// part between two joints.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct NodeCheck {
    /// Position of the node in the manifest.
    pub node: usize,
    /// Across the part: Biot number `h × thickness / k` of its worst surface.
    pub across: f64,
    /// Along the part: `(m l)²`, the conductance of the surfaces over the conductance along the region of
    /// the node, with `l` its length in the manifest.
    ///
    /// If it is small, the heat flow in a part divided along its length is too low by a fraction between an
    /// eighth and a sixth of this number. In a part with a single node it is too high by about a third of
    /// this number.
    pub along: f64,
}

/// A reason to trust a result less. The numbers are still those of the model.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Warning {
    /// The temperature varies across the part: [`NodeCheck::across`] is too large.
    ThickNode {
        /// Id of the node.
        node: String,
        /// The Biot number.
        biot: f64,
    },
    /// The temperature varies along the part: [`NodeCheck::along`] is too large.
    LongNode {
        /// Id of the node.
        node: String,
        /// The ratio of conductances.
        ratio: f64,
    },
    /// The two checks need a conductivity that the material does not have.
    NotChecked {
        /// Id of the node.
        node: String,
        /// Id of the material.
        material: String,
    },
    /// A value is used at a temperature for which it is not meant.
    OutsideValidity {
        /// Id of the coupling that uses the value.
        coupling: String,
        /// Name of the value.
        quantity: &'static str,
        /// Temperature of the node in kelvin.
        temperature: f64,
        /// The temperatures for which the value is meant.
        valid: [f64; 2],
    },
    /// A node has a temperature for which a value that depends on it is not meant: its heat capacity, or the
    /// expansion coefficient or elastic modulus of a link that follows it.
    NodeOutsideValidity {
        /// Id of the node.
        node: String,
        /// Its temperature in kelvin.
        temperature: f64,
        /// The temperatures for which all of these values are meant. If they have none in common, the first
        /// number is the larger one.
        valid: [f64; 2],
    },
    /// The air at a wall is colder or warmer than the data on air are meant for.
    UnusualAir {
        /// Id of the coupling.
        coupling: String,
        /// Mean of the temperatures of the surface and of the room or cavity, in kelvin. The data are used from 200 to 400 K.
        temperature: f64,
    },
    /// The air along a wall is turbulent, where the correlation for natural convection does not hold.
    TurbulentAir {
        /// Id of the coupling.
        coupling: String,
        /// The Rayleigh number. The correlation holds up to 10⁹.
        rayleigh: f64,
    },
    /// No node stands for a part, so the heat that it stores is not in a warm-up.
    PartWithoutNode {
        /// Id of the part.
        part: String,
        /// Its heat capacity in J/K, if the material has the values for it.
        capacity: Option<f64>,
    },
    /// Something of the description is not in the mesh, so the heat that it stores is not in a warm-up, which is then too fast.
    HeatNotInMesh {
        /// `part`, or `node` for a lump such as a circuit board.
        element: &'static str,
        /// Its id.
        id: String,
        /// Its heat capacity in J/K, if it is known.
        capacity: Option<f64>,
    },
    /// A part has a place, somewhere on a mesh, with a temperature for which a value of its material is not meant.
    PartOutsideValidity {
        /// Id of the part.
        part: String,
        /// Name of the value.
        quantity: &'static str,
        /// The temperature in kelvin that is furthest outside.
        temperature: f64,
        /// The temperatures for which the value is meant.
        valid: [f64; 2],
    },
    /// The description says how a joint holds two parts, which this result does not take into account. Each part moves as if no joint
    /// forced it.
    HoldNotUsed {
        /// Id of the coupling.
        coupling: String,
    },
}

impl Warning {
    /// What is doubtful about a coupling at the given `temperatures` of its ends in kelvin, without the one of the surroundings: a value
    /// for which they are not meant, and natural convection outside of the range of its correlation. A conduction has no value of its
    /// own, so there is no warning for it. For a surface in a cavity, `temperatures` has the one of the wall, and `ambient` is that of the
    /// cavity.
    #[must_use]
    pub fn of_coupling(coupling: &Coupling, temperatures: &[f64], ambient: f64) -> Vec<Self> {
        let id = coupling.id();
        let values = match coupling {
            Coupling::Conduction { .. } => vec![],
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
        };
        let values = values.into_iter();
        let mut warnings: Vec<Self> = values
            .filter_map(|value| Self::outside(id, value, temperatures))
            .collect();
        if let Coupling::Surface {
            film: Film::Natural { height, .. },
            ..
        } = coupling
            && let Some(&surface) = temperatures.first()
        {
            let temperature = 0.5 * (surface + ambient);
            if !AIR_RANGE.contains(&temperature) {
                warnings.push(Self::UnusualAir {
                    coupling: id.to_owned(),
                    temperature,
                });
            }
            let rayleigh = air::rayleigh(*height, surface, ambient);
            if rayleigh > LARGEST_RAYLEIGH {
                warnings.push(Self::TurbulentAir {
                    coupling: id.to_owned(),
                    rayleigh,
                });
            }
        }
        warnings
    }

    /// The values of a material that finite elements use, where they are not meant for the coldest or the warmest place of a part, in kelvin.
    /// Density and specific heat are among them only for a change `over_time`.
    #[must_use]
    pub fn of_part(
        part: &str,
        material: &Material,
        extremes: [f64; 2],
        over_time: bool,
    ) -> Vec<Self> {
        let capacity = [
            ("density", &material.density),
            ("specific heat", &material.specific_heat),
        ];
        let capacity = capacity.into_iter().filter(|_| over_time);
        let values = [
            ("conductivity", &material.conductivity),
            ("expansion", &material.expansion),
            ("elastic modulus", &material.elastic_modulus),
            ("Poisson's ratio", &material.poisson_ratio),
        ];
        let doubtful = values
            .into_iter()
            .chain(capacity)
            .filter_map(|(quantity, value)| {
                let (temperature, valid) = furthest_outside(value.as_ref()?, &extremes)?;
                Some(Self::PartOutsideValidity {
                    part: part.to_owned(),
                    quantity,
                    temperature,
                    valid,
                })
            });
        doubtful.collect()
    }

    /// A warning if a value is not meant for one of the temperatures, with the one that is furthest outside.
    pub(crate) fn outside(
        coupling: &str,
        (quantity, value): (&'static str, &Quantity),
        temperatures: &[f64],
    ) -> Option<Self> {
        let (temperature, valid) = furthest_outside(value, temperatures)?;
        Some(Self::OutsideValidity {
            coupling: coupling.to_owned(),
            quantity,
            temperature,
            valid,
        })
    }

    /// Joins the warnings of several states of one device: of those on the same subject, the one with the largest number
    /// stays. The result is ordered by kind and element.
    #[must_use]
    pub fn worst(warnings: impl IntoIterator<Item = Self>) -> Vec<Self> {
        let mut worst = Worst::default();
        worst.extend(warnings);
        worst.into_list()
    }

    /// Kind, element and quantity of the warning, and the number that tells how bad it is.
    pub(crate) fn subject(&self) -> ((usize, String, &'static str), f64) {
        let outside = |t: f64, low: f64, high: f64| (low - t).max(t - high);
        let (kind, id, quantity, size) = match self {
            Self::ThickNode { node, biot } => (0, node, "", *biot),
            Self::LongNode { node, ratio } => (1, node, "", *ratio),
            Self::NotChecked { node, .. } => (2, node, "", 0.0),
            Self::OutsideValidity {
                coupling,
                quantity,
                temperature,
                valid: [low, high],
            } => (3, coupling, *quantity, outside(*temperature, *low, *high)),
            Self::UnusualAir {
                coupling,
                temperature,
            } => {
                let size = outside(*temperature, *AIR_RANGE.start(), *AIR_RANGE.end());
                (4, coupling, "", size)
            }
            Self::TurbulentAir { coupling, rayleigh } => (5, coupling, "", *rayleigh),
            Self::PartWithoutNode { part, .. } => (6, part, "", 0.0),
            Self::NodeOutsideValidity {
                node,
                temperature,
                valid: [low, high],
            } => (7, node, "", outside(*temperature, *low, *high)),
            Self::PartOutsideValidity {
                part,
                quantity,
                temperature,
                valid: [low, high],
            } => (8, part, *quantity, outside(*temperature, *low, *high)),
            Self::HeatNotInMesh { element, id, .. } => (9, id, *element, 0.0),
            Self::HoldNotUsed { coupling } => (10, coupling, "", 0.0),
        };
        ((kind, id.clone(), quantity), size)
    }
}

fn in_brackets(f: &mut fmt::Formatter<'_>, capacity: Option<f64>) -> fmt::Result {
    match capacity {
        Some(capacity) => write!(f, " ({capacity:.1} J/K)"),
        None => Ok(()),
    }
}

/// Of some temperatures the one that is furthest outside of those for which a value is meant, and these. `None` if all are inside.
fn furthest_outside(value: &Quantity, temperatures: &[f64]) -> Option<(f64, [f64; 2])> {
    let valid = value.valid?;
    let outside = |t: f64| (valid[0] - t).max(t - valid[1]);
    let temperatures = temperatures.iter().copied();
    let worst = temperatures.max_by(|s, t| outside(*s).total_cmp(&outside(*t)))?;
    (outside(worst) > 0.0).then_some((worst, valid))
}

/// Of all warnings with the same subject the worst.
#[derive(Default)]
pub(crate) struct Worst(BTreeMap<(usize, String, &'static str), (f64, Warning)>);

impl Worst {
    pub(crate) fn add(&mut self, warning: Warning) {
        let (key, size) = warning.subject();
        match self.0.get_mut(&key) {
            Some(entry) if entry.0 >= size => {}
            Some(entry) => *entry = (size, warning),
            None => {
                self.0.insert(key, (size, warning));
            }
        }
    }

    pub(crate) fn extend(&mut self, warnings: impl IntoIterator<Item = Warning>) {
        for warning in warnings {
            self.add(warning);
        }
    }

    pub(crate) fn into_list(self) -> Vec<Warning> {
        self.0.into_values().map(|(_, warning)| warning).collect()
    }
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ThickNode { node, biot } => write!(
                f,
                "node `{node}`: the temperature varies across the part (Biot number {biot:.2}); \
                 divide it across its thickness"
            ),
            Self::LongNode { node, ratio } => write!(
                f,
                "node `{node}`: the temperature varies along the part ((m l)² = {ratio:.2}); divide \
                 it into more nodes, whose surfaces in a cavity need a common `wall`"
            ),
            Self::NotChecked { node, material } => write!(
                f,
                "node `{node}`: whether one temperature is enough was not checked, because material \
                 `{material}` has no conductivity"
            ),
            Self::OutsideValidity {
                coupling,
                quantity,
                temperature,
                valid: [low, high],
            } => write!(
                f,
                "coupling `{coupling}`: its {quantity} is meant for {low} to {high} K and used at \
                 {temperature:.1} K"
            ),
            Self::UnusualAir {
                coupling,
                temperature,
            } => write!(
                f,
                "coupling `{coupling}`: the data on air are meant for 200 to 400 K, here it has \
                 {temperature:.0} K"
            ),
            Self::TurbulentAir { coupling, rayleigh } => write!(
                f,
                "coupling `{coupling}`: the correlation for natural convection holds up to a \
                 Rayleigh number of 1e9, here it is {rayleigh:.1e}"
            ),
            Self::NodeOutsideValidity {
                node,
                temperature,
                valid: [low, high],
            } => write!(
                f,
                "node `{node}`: not every heat capacity, expansion coefficient or elastic modulus that depends \
                 on it is meant for its temperature of {temperature:.1} K; the limits are {low} and {high} K"
            ),
            Self::PartOutsideValidity {
                part,
                quantity,
                temperature,
                valid: [low, high],
            } => write!(
                f,
                "part `{part}`: the {quantity} of its material is meant for {low} to {high} K, and a place of it has \
                 {temperature:.1} K"
            ),
            Self::PartWithoutNode { part, capacity } => {
                write!(
                    f,
                    "part `{part}` has no node, so the heat that it stores is missing"
                )?;
                in_brackets(f, *capacity)
            }
            Self::HeatNotInMesh {
                element,
                id,
                capacity,
            } => {
                write!(
                    f,
                    "{element} `{id}` is not in the mesh, so the heat that it stores is missing"
                )?;
                in_brackets(f, *capacity)
            }
            Self::HoldNotUsed { coupling } => write!(
                f,
                "coupling `{coupling}`: how this joint holds its parts is not taken into account; here no joint \
                 forces a part"
            ),
        }
    }
}
