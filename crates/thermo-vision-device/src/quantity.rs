use serde::{Deserialize, Serialize};

use crate::normal::{self, WITHIN_RANGE};

/// A physical value with its uncertainty and its origin.
///
/// `value` is the median. The true value lies between the two numbers of `range` with 95 %
/// probability: 2.5 % lies below the lower one and 2.5 % above the upper one. The two sides may differ in
/// width; each has its own spread. A range of zero width marks a value taken as exact.
///
/// The whole range must be physically possible. Where the distribution reaches further, for example to a
/// negative conductivity or an emissivity above 1, it is cut off at the limit, and the rest of that side is scaled up.
/// This moves at most 2.5 % of the probability on each side, and the median stays.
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

/// One side of a distribution, seen from the median.
struct Side {
    /// 1 above the median, −1 below it.
    sign: f64,
    /// Distance of the median from the end of the range, for a lognormal quantity in the logarithm.
    width: f64,
}

impl Quantity {
    fn side(&self, above: bool) -> Side {
        let [low, high] = self.range;
        let (sign, end) = if above { (1.0, high) } else { (-1.0, low) };
        Side {
            sign,
            width: self.distance(end).abs(),
        }
    }

    /// Signed distance of a number from the median, for a lognormal quantity in the logarithm.
    #[must_use]
    pub fn distance(&self, number: f64) -> f64 {
        match self.distribution {
            // Zero and what is below it are infinitely far away.
            Distribution::Lognormal => libm::log(number.max(0.0) / self.value),
            Distribution::Normal | Distribution::Uniform => number - self.value,
        }
    }

    /// The number at a signed distance from the median.
    fn at(&self, distance: f64) -> f64 {
        match self.distribution {
            Distribution::Lognormal => self.value * libm::exp(distance),
            Distribution::Normal | Distribution::Uniform => self.value + distance,
        }
    }

    /// The number below which the true value lies with the given probability. 0.5 gives [`Self::value`]. `None` if
    /// `probability` is not between 0 and 1.
    ///
    /// `limits` are the lowest and the highest number that is physically possible, as in
    /// [`PlacedQuantity::limits`](crate::PlacedQuantity::limits). Where the distribution reaches further, that side is cut off
    /// at the limit and scaled up, so that it holds half of the probability again and the median stays. If nothing is cut
    /// off, 0.025 and 0.975 give the ends of [`Self::range`]; otherwise they give numbers slightly inside.
    ///
    /// The quantity has to be valid, with its range inside the limits.
    #[must_use]
    pub fn quantile(&self, probability: f64, limits: [f64; 2]) -> Option<f64> {
        if !(0.0..=1.0).contains(&probability) {
            return None;
        }
        let above = probability > 0.5;
        // Probability beyond the wanted number, seen from the median.
        let beyond = if above {
            1.0 - probability
        } else {
            probability
        };
        let Side { sign, width } = self.side(above);
        if width == 0.0 {
            return Some(self.value);
        }
        let room = self.distance(limits[usize::from(above)]).abs();
        let distance = match self.distribution {
            Distribution::Uniform => (1.0 - 2.0 * beyond) * (width / 0.95).min(room),
            Distribution::Normal | Distribution::Lognormal => {
                let deviation = width / WITHIN_RANGE;
                let cut_off = normal::above(room / deviation);
                -normal::quantile(cut_off + beyond * (1.0 - 2.0 * cut_off)) * deviation
            }
        };
        let [lowest, highest] = limits;
        // Only against rounding, and for the probabilities 0 and 1.
        Some(self.at(sign * distance).clamp(lowest, highest))
    }

    /// The number that lies `deviations` standard deviations above the median, or below it if negative; for a lognormal
    /// quantity in the logarithm. It serves to compute derivatives at the median. Each side has its own standard deviation,
    /// that of a symmetric distribution with this side and its mirror image, not cut off at limits: the distance to the end of
    /// the range divided by 1.96, for a uniform distribution by 1.65.
    #[must_use]
    pub fn shifted(&self, deviations: f64) -> f64 {
        let Side { width, .. } = self.side(deviations > 0.0);
        let in_width = match self.distribution {
            // Of a rectangle with the half-width a, it is a / √3.
            Distribution::Uniform => 0.95 * 3.0_f64.sqrt(),
            Distribution::Normal | Distribution::Lognormal => WITHIN_RANGE,
        };
        self.at(deviations * width / in_width)
    }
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
