//! The standard normal distribution.

#![expect(clippy::excessive_precision, reason = "all digits of the publication")]

/// 95 % of the distribution lies between minus this number and this number.
pub(crate) const WITHIN_RANGE: f64 = 1.959_963_984_540_054;

/// Probability of a number above `x`.
pub(crate) fn above(x: f64) -> f64 {
    0.5 * libm::erfc(x * std::f64::consts::FRAC_1_SQRT_2)
}

/// The number below which a normal number lies with probability `p`, between 0 and 1. Infinite for 0 and 1.
///
/// Rational approximations PPND16 of M. J. Wichura, "Algorithm AS 241: The Percentage Points of the Normal
/// Distribution", Applied Statistics 37(3), 477–484, 1988, with a relative error of about 1e-16.
pub(crate) fn quantile(p: f64) -> f64 {
    let q = p - 0.5;
    if q.abs() <= 0.425 {
        let r = 0.180_625 - q * q;
        return q * ratio(r, &CENTRE);
    }
    let beyond = if q < 0.0 { p } else { 1.0 - p };
    if beyond <= 0.0 {
        return f64::INFINITY.copysign(q);
    }
    let r = (-libm::log(beyond)).sqrt();
    let size = if r <= 5.0 {
        ratio(r - 1.6, &TAIL)
    } else {
        ratio(r - 5.0, &FAR_TAIL)
    };
    size.copysign(q)
}

/// Coefficients of a numerator and a denominator, that of the highest power first.
type Fraction = [[f64; 8]; 2];

fn ratio(x: f64, fraction: &Fraction) -> f64 {
    let [numerator, denominator] =
        fraction.map(|polynomial| polynomial.into_iter().fold(0.0, |sum, c| sum * x + c));
    numerator / denominator
}

#[rustfmt::skip]
const CENTRE: Fraction = [
    [
        2.509_080_928_730_122_672_7e3, 3.343_057_558_358_812_810_5e4, 6.726_577_092_700_870_085_3e4,
        4.592_195_393_154_987_145_7e4, 1.373_169_376_550_946_112_5e4, 1.971_590_950_306_551_442_7e3,
        1.331_416_678_917_843_774_5e2, 3.387_132_872_796_366_608_0,
    ],
    [
        5.226_495_278_852_854_561_0e3, 2.872_908_573_572_194_267_4e4, 3.930_789_580_009_271_061_0e4,
        2.121_379_430_158_659_586_7e4, 5.394_196_021_424_751_107_7e3, 6.871_870_074_920_579_083_0e2,
        4.231_333_070_160_091_125_2e1, 1.0,
    ],
];

#[rustfmt::skip]
const TAIL: Fraction = [
    [
        7.745_450_142_783_414_076_40e-4, 2.272_384_498_926_918_458_33e-2, 2.417_807_251_774_506_117_70e-1,
        1.270_458_252_452_368_382_58, 3.647_848_324_763_204_605_04, 5.769_497_221_460_691_405_50,
        4.630_337_846_156_545_295_90, 1.423_437_110_749_683_577_34,
    ],
    [
        1.050_750_071_644_416_843_24e-9, 5.475_938_084_995_344_946_00e-4, 1.519_866_656_361_645_719_66e-2,
        1.481_039_764_274_800_745_90e-1, 6.897_673_349_851_000_045_50e-1, 1.676_384_830_183_803_849_40,
        2.053_191_626_637_758_821_87, 1.0,
    ],
];

#[rustfmt::skip]
const FAR_TAIL: Fraction = [
    [
        2.010_334_399_292_288_132_65e-7, 2.711_555_568_743_487_578_15e-5, 1.242_660_947_388_078_438_60e-3,
        2.653_218_952_657_612_309_30e-2, 2.965_605_718_285_048_912_30e-1, 1.784_826_539_917_291_335_80,
        5.463_784_911_164_114_369_90, 6.657_904_643_501_103_777_20,
    ],
    [
        2.044_263_103_389_939_785_64e-15, 1.421_511_758_316_445_888_70e-7, 1.846_318_317_510_054_681_80e-5,
        7.868_691_311_456_132_591_00e-4, 1.487_536_129_085_061_485_25e-2, 1.369_298_809_227_358_053_10e-1,
        5.998_322_065_558_879_376_90e-1, 1.0,
    ],
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Evidence A: values computed with 40 digits, on both sides of each border between two approximations.
    #[test]
    fn percentage_points() {
        for (p, expected) in [
            (0.4, -0.253_347_103_135_799_74),
            (0.075, -1.439_531_470_938_456),
            (0.0749, -1.440_238_267_527_963_7),
            (0.025, -WITHIN_RANGE),
            (0.01, -2.326_347_874_040_841),
            (0.001, -3.090_232_306_167_813_5),
            (1e-6, -4.753_424_308_822_899),
            (1e-10, -6.361_340_902_404_056),
            (1.4e-11, -6.656_723_091_518_184),
            (1e-12, -7.034_483_825_301_132),
            (1e-20, -9.262_340_089_798_408),
            (1e-100, -21.273_453_560_965_324),
            (1e-300, -37.047_096_299_361_2),
        ] {
            let found = quantile(p);
            // The stated accuracy of 1e-16 and the rounding of about ten operations.
            assert!(
                (found / expected - 1.0).abs() < 1e-15,
                "{p}: {found:e} {expected:e}"
            );
            // `erfc` magnifies the rounding of its argument by about its square.
            let back = above(-found) / p;
            assert!((back - 1.0).abs() < 1e-15 * (10.0 + found * found), "{p}");
        }
        assert_eq!(quantile(0.5), 0.0);
        assert_eq!(quantile(0.75), -quantile(0.25));
        assert_eq!(quantile(0.0), f64::NEG_INFINITY);
        assert_eq!(quantile(1.0), f64::INFINITY);
    }
}
