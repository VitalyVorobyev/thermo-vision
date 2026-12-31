use serde::{Deserialize, Serialize};

/// A physical value with its uncertainty and its origin.
///
/// `value` is the median. The true value lies between the two numbers of `range` with 95 %
/// probability: 2.5 % lies below the lower one and 2.5 % above the upper one. The two sides may differ in
/// width; each has its own spread. A range of zero width marks a value taken as exact.
///
/// The whole range must be physically possible. Where the distribution reaches further, for example to a
/// negative conductivity or an emissivity above 1, it is cut off at the limit, and the rest is scaled up.
/// This moves at most 2.5 % of the probability on each side.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Quantity {
    /// The median, in the SI unit that the field with this quantity states.
    pub value: f64,
    /// Lower and upper end of the 95 % range, in the same unit.
    pub range: [f64; 2],
    /// Shape of the distribution.
    pub distribution: Distribution,
    /// Where the value comes from.
    pub source: Source,
    /// Lowest and highest temperature, in kelvin, for which the value is meant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid: Option<[f64; 2]>,
}

/// Shape of the distribution on each side of the median.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Distribution {
    /// Normal. Usual for material data.
    Normal,
    /// Normal in the logarithm. Usual for joints and film coefficients, which are known to a factor.
    Lognormal,
    /// Constant density. The range covers 95 % of it, not all of it.
    Uniform,
}

/// Origin of a value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// What supports the value.
    pub kind: SourceKind,
    /// Publication, part number, date or reason. May be empty only for an assumed value.
    pub reference: String,
}

/// What supports a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    /// A measurement on this device or this part.
    Measured,
    /// The data sheet of a supplier.
    Datasheet,
    /// A publication or a handbook.
    Literature,
    /// A guess. Results that depend on it say so.
    Assumed,
}
