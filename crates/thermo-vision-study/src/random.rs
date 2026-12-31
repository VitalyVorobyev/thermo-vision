//! Random numbers that depend on nothing but the seed. The generator is written out here, because a new version of a
//! library may change its stream, and with it every result.

/// xoshiro256++ 1.0 by D. Blackman and S. Vigna, "Scrambled Linear Pseudorandom Number Generators", ACM Transactions on
/// Mathematical Software 47(4), 2021. Its authors recommend to fill the state with SplitMix64.
pub(crate) struct Generator {
    state: [u64; 4],
}

impl Generator {
    pub(crate) fn new(mut seed: u64) -> Self {
        Self {
            state: std::array::from_fn(|_| split_mix(&mut seed)),
        }
    }

    fn next(&mut self) -> u64 {
        let [a, b, c, d] = &mut self.state;
        let result = a.wrapping_add(*d).rotate_left(23).wrapping_add(*a);
        let shifted = *b << 17;
        *c ^= *a;
        *d ^= *b;
        *b ^= *c;
        *a ^= *d;
        *c ^= shifted;
        *d = d.rotate_left(45);
        result
    }

    /// The seed for another generator.
    pub(crate) fn seed(&mut self) -> u64 {
        self.next()
    }

    /// A number between 0 and 1, never one of the two: the middle of one of 2⁵² equal intervals.
    pub(crate) fn probability(&mut self) -> f64 {
        const INTERVALS: f64 = (1_u64 << 52) as f64;
        ((self.next() >> 12) as f64 + 0.5) / INTERVALS
    }
}

/// SplitMix64 as published by S. Vigna.
fn split_mix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Output of the C programs of the authors.
    #[test]
    fn the_published_streams() {
        let mut generator = Generator {
            state: [1, 2, 3, 4],
        };
        for expected in [
            41_943_041,
            58_720_359,
            3_588_806_011_781_223,
            3_591_011_842_654_386,
            9_228_616_714_210_784_205,
            9_973_669_472_204_895_162,
            14_011_001_112_246_962_877,
            12_406_186_145_184_390_807,
            15_849_039_046_786_891_736,
            10_450_023_813_501_588_000,
        ] {
            assert_eq!(generator.next(), expected);
        }
        let mut seed = 1_234_567;
        for expected in [
            6_457_827_717_110_365_317,
            3_203_168_211_198_807_973,
            9_817_491_932_198_370_423,
            4_593_380_528_125_082_431,
            16_408_922_859_458_223_821,
        ] {
            assert_eq!(split_mix(&mut seed), expected);
        }
        let generator = Generator::new(1_234_567);
        assert_eq!(generator.state[0], 6_457_827_717_110_365_317);
        assert_eq!(generator.state[3], 4_593_380_528_125_082_431);
    }

    #[test]
    fn probabilities_are_uniform() {
        let mut generator = Generator::new(7);
        let count = 100_000;
        let numbers: Vec<f64> = (0..count).map(|_| generator.probability()).collect();
        assert!(numbers.iter().all(|&p| 0.0 < p && p < 1.0));
        let mean = numbers.iter().sum::<f64>() / f64::from(count);
        let square = numbers.iter().map(|p| p * p).sum::<f64>() / f64::from(count);
        // Four standard deviations of the two means, 0.289 and 0.298 for one number.
        let error = 4.0 / f64::from(count).sqrt();
        assert!((mean - 0.5).abs() < 0.289 * error, "{mean}");
        assert!((square - 1.0 / 3.0).abs() < 0.298 * error, "{square}");
        // The largest number of the generator still gives less than 1.
        assert!(((u64::MAX >> 12) as f64 + 0.5) / ((1_u64 << 52) as f64) < 1.0);
    }
}
