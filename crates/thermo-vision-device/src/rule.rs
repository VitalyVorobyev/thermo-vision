//! What single numbers may be.

use crate::AMBIENT_RANGE;

/// Limits of a number. Validation refuses what lies outside, and a distribution is cut off there.
#[derive(Clone, Copy)]
pub(crate) struct Rule {
    /// The lowest and the highest possible number.
    pub(crate) limits: [f64; 2],
    /// The same for a reader.
    pub(crate) text: &'static str,
}

/// Ten times more than soft rubber. A larger number is most likely in ppm/K.
const LARGEST_EXPANSION: f64 = 1e-2;

/// Limits of the magnitude of any number. They exclude nothing real, and products of a few numbers
/// between them neither overflow nor vanish.
const SMALLEST: f64 = 1e-30;
const LARGEST: f64 = 1e30;

const fn rule(low: f64, high: f64, text: &'static str) -> Rule {
    Rule {
        limits: [low, high],
        text,
    }
}

impl Rule {
    /// False for NaN.
    pub(crate) fn allows(self, value: f64) -> bool {
        let [low, high] = self.limits;
        (low..=high).contains(&value)
    }
}

pub(crate) const POSITIVE: Rule =
    rule(SMALLEST, LARGEST, "it must be positive, from 1e-30 to 1e30");
pub(crate) const FRACTION: Rule = rule(0.0, 1.0, "it must lie between 0 and 1");
pub(crate) const FINITE: Rule = rule(
    -LARGEST,
    LARGEST,
    "it must be finite, at most 1e30 in magnitude",
);
pub(crate) const TEMPERATURE: Rule = rule(
    *AMBIENT_RANGE.start(),
    *AMBIENT_RANGE.end(),
    "an ambient temperature is in kelvin, from 100 to 1000",
);
pub(crate) const EXPANSION: Rule = rule(
    -LARGEST_EXPANSION,
    LARGEST_EXPANSION,
    "an expansion coefficient is in 1/K and at most 0.01",
);
pub(crate) const SLOPE: Rule = rule(
    -LARGEST_EXPANSION,
    LARGEST_EXPANSION,
    "a relative change per kelvin is in 1/K and at most 0.01",
);
pub(crate) const FOCAL_LENGTH: Rule =
    rule(1e-4, 2.0, "a focal length is in metres, from 1e-4 to 2");
pub(crate) const PUPIL_MAGNIFICATION: Rule = rule(
    0.01,
    1e4,
    "a pupil magnification lies between 0.01 and 10000",
);
pub(crate) const PUPIL_PLACE: Rule = rule(
    -2.0,
    2.0,
    "the place of the entrance pupil is in metres, at most 2 from the origin",
);
pub(crate) const F_NUMBER: Rule = rule(0.1, 1e3, "an f-number lies between 0.1 and 1000");
pub(crate) const PIXEL_PITCH: Rule =
    rule(1e-7, 1e-3, "a pixel pitch is in metres, from 1e-7 to 1e-3");
pub(crate) const MODULUS: Rule = rule(
    1e3,
    1e13,
    "an elastic modulus is in pascal, from 1e3 to 1e13",
);
/// From a centimetre of soft foam to metal under high pressure. Glue in N/mm³ is below.
pub(crate) const JOINT_STIFFNESS: Rule = rule(
    1e6,
    1e16,
    "the stiffness of a joint is in N/m³, from 1e6 to 1e16",
);
/// At 0.5 a material keeps its volume, and its stiffness against a change of volume has no number. Foams and
/// lattices with negative ratios are not built into camera devices.
pub(crate) const POISSON_RATIO: Rule =
    rule(0.0, 0.4999, "a Poisson's ratio lies between 0 and 0.4999");
