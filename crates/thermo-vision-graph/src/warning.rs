use std::fmt;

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
    /// the node, whose length `l` is estimated from the distances between the nodes of the part.
    ///
    /// If it is small, the heat flow in a part divided along its length is too low by a fraction between an
    /// eighth and a sixth of this number. In a part with a single node it is too high by a third.
    pub along: f64,
}

/// A reason to trust a result less. The numbers are still those of the model.
#[derive(Debug, Clone, PartialEq)]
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
    /// The air at a wall is colder or warmer than the data on air are meant for.
    UnusualAir {
        /// Id of the coupling.
        coupling: String,
        /// Mean of surface and ambient temperature in kelvin. The data are used from 200 to 400 K.
        temperature: f64,
    },
    /// The air along a wall is turbulent, where the correlation for natural convection does not hold.
    TurbulentAir {
        /// Id of the coupling.
        coupling: String,
        /// The Rayleigh number. The correlation holds up to 10⁹.
        rayleigh: f64,
    },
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
                 it into more nodes"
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
        }
    }
}
