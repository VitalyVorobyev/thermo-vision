use std::fmt;
use std::num::NonZeroUsize;

use serde::{Deserialize, Serialize};
use thermo_vision_device::{Device, DocumentError, Manifest, Problem, Quantity, read_json};

use crate::random::Generator;
use crate::several::for_each;
use crate::violations::Violations;

/// 95 % of a normal distribution lies within this number of standard deviations.
const WITHIN_INTERVAL: f64 = 1.959_963_984_540_054;

/// Probability on each side outside of an interval.
const OUTSIDE: f64 = 0.025;

/// Shift of an input in standard deviations for the derivative. The error of the difference falls with the square of the step, or
/// with the step itself if the two sides of the range differ. Relative to the effect, it is then up to half the step times the
/// standard deviation of the logarithm: 6e-4 for a range of a factor of 10 on one side. A smaller step would magnify rounding.
const STEP: f64 = 1e-3;

/// With fewer samples, even the smallest one does not bound the lower end of the interval with a confidence of 97.5 %: the
/// probability that all of them lie above it is `0.975^n`.
const FEWEST_SAMPLES: u32 = 146;

/// The ends of an interval are then known to about a thousandth of its width, far better than any input.
const MOST_SAMPLES: u32 = 1_000_000;

/// Difference of an interval end between the two methods, as a part of the width of the interval, from which it counts as
/// clear.
pub(crate) const CLEAR: f64 = 0.05;

/// Number of samples that are drawn before they are computed. It bounds the memory, and no result depends on it.
const DRAWN_TOGETHER: u32 = 1024;

/// New values for some quantities, given by their positions in the manifest.
type Changes = Vec<(usize, f64)>;

/// How many random devices to compute, and which ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Sampling {
    /// Number of samples, from 146 to 1000000.
    pub samples: u32,
    /// Start of the random numbers. The same seed gives the same result, bit by bit, on every platform.
    pub seed: u64,
}

impl Default for Sampling {
    /// 1000 samples. The ends of the interval of a normal distribution then have a standard error of 4 % of the distance
    /// from the median, which is less than the ranges of most inputs are worth. The error falls with the root of the number.
    fn default() -> Self {
        Self {
            samples: 1000,
            seed: 1,
        }
    }
}

impl Sampling {
    /// Reads JSON, such as `{"samples": 1000, "seed": 1}`. What the values mean is not checked.
    ///
    /// # Errors
    ///
    /// [`DocumentError::Syntax`].
    pub fn from_json(text: &str) -> Result<Self, DocumentError> {
        read_json(text)
    }

    /// Whether the number of samples is possible.
    ///
    /// # Errors
    ///
    /// [`DocumentError::Invalid`].
    pub fn check(&self) -> Result<(), DocumentError> {
        let mut violations = Violations::new();
        let possible = (FEWEST_SAMPLES..=MOST_SAMPLES).contains(&self.samples);
        violations.unless(possible, "samples", || Problem::NonPhysical {
            value: self.samples.into(),
            rule: "an interval needs from 146 to 1000000 samples",
        });
        violations.finish()
    }
}

/// How uncertain some numbers are, because the quantities of a device are.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Uncertainty {
    /// One entry for each number, in the order in which they were computed.
    pub numbers: Vec<UncertainNumber>,
    /// What the Monte Carlo method was asked for.
    pub sampling: Sampling,
    /// Number of samples that are missing in the results, because they are no valid device or have no result.
    pub failed: u32,
    /// What went wrong in the first of them.
    pub first_failure: Option<String>,
}

/// A number with its uncertainty, by two methods. All intervals hold the true value with 95 % probability, as far as the ranges of
/// the inputs and the model are right.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct UncertainNumber {
    /// The number for the device as it is, with all quantities at their medians.
    pub nominal: f64,
    /// Interval by linear propagation. It lies symmetrically around the nominal number.
    pub linear: [f64; 2],
    /// Median of the samples.
    pub median: f64,
    /// Interval by the Monte Carlo method: 2.5 % of the samples lie below it and 2.5 % above.
    pub interval: [f64; 2],
    /// The statistical error of the two ends of [`Self::interval`]: with 95 % confidence, infinitely many samples would give a lower
    /// end inside the first pair and an upper end inside the second.
    pub interval_ends: [[f64; 2]; 2],
    /// The largest distance of an end of [`Self::linear`] from the same end in [`Self::interval_ends`], divided by the width of the
    /// wider interval. Zero if the statistical error explains the difference.
    pub difference: f64,
    /// True if [`Self::difference`] exceeds 0.05. Either the numbers are not linear within the ranges of the inputs, or an
    /// important input is uniform or has two different sides. Use [`Self::interval`] then, and take the shares as a guide.
    ///
    /// False does not mean that the methods agree: with few samples, the statistical error can hide a difference. The spans in
    /// [`Self::interval_ends`] tell how large it can be.
    ///
    /// A twentieth of the width is a fifth of the standard deviation. For comparison, the test in section 8 of JCGM 101:2008
    /// allows, for one significant digit, between a twentieth and a half of it, depending on the digit.
    pub methods_differ: bool,
    /// What each uncertain input contributes by linear propagation, the largest share first.
    pub inputs: Vec<InputShare>,
}

/// What the uncertainty of one input does to a number.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct InputShare {
    /// Place of the input in the manifest, for example `thermal.couplings[mount_left].coefficient`.
    pub place: String,
    /// Change of the number if the input grows by one standard deviation, with its sign.
    pub effect: f64,
    /// Part of the variance of the number, from 0 to 1. The shares of all inputs add up to 1, or are all zero if no input has
    /// an effect.
    pub share: f64,
}

/// Why a device has no numbers.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum Failure<E> {
    /// The changed quantities are not a valid device.
    #[error("{0}")]
    Device(DocumentError),
    /// The computation failed.
    #[error("{0}")]
    Computation(E),
    /// One of the numbers is infinite or not a number.
    #[error("number {number} is {value}")]
    NotFinite {
        /// Its position in the list.
        number: usize,
        /// What it is.
        value: f64,
    },
    /// The device has more or fewer numbers than the one without changes.
    #[error("there are {found} numbers instead of {expected}")]
    WrongCount {
        /// How many there are without changes.
        expected: usize,
        /// How many there are here.
        found: usize,
    },
}

/// Why an uncertainty cannot be computed. `E` is the error of the computation.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum PropagationError<E> {
    /// The device itself, without any change, has no result.
    #[error("{0}")]
    Nominal(Failure<E>),
    /// There is no result next to the median of an input, so that there is no derivative.
    #[error("with a small change of {place}: {failure}")]
    Derivative {
        /// Place of the input in the manifest.
        place: String,
        /// What went wrong.
        failure: Failure<E>,
    },
    /// The model has no result for a device with an input at the end of its range.
    #[error("with {place} at {value}, an end of its range: {failure}")]
    EndOfRange {
        /// Place of the input in the manifest.
        place: String,
        /// The end of the range.
        value: f64,
        /// What went wrong.
        failure: Failure<E>,
    },
    /// The number of samples is not possible.
    #[error("{0}")]
    Sampling(DocumentError),
    /// Enough samples were asked for, but too few have a result.
    #[error("{usable} of {samples} samples have a result, but an interval needs at least {fewest}")]
    TooFewUsable {
        /// Number of samples with a result.
        usable: u32,
        /// Number of all samples.
        samples: u32,
        /// The smallest number that is enough.
        fewest: u32,
    },
    /// More than 2.5 % of the samples have no result. They could be all that lies beyond one end of the interval.
    #[error("{failed} of {samples} samples have no result, the first because: {first}")]
    TooManyFailed {
        /// Number of samples without a result.
        failed: u32,
        /// Number of all samples.
        samples: u32,
        /// What went wrong in the first of them.
        first: Failure<E>,
    },
}

/// A quantity that is not known exactly.
#[derive(Debug, Clone)]
pub(crate) struct Input {
    /// Position among the quantities of the manifest.
    pub(crate) index: usize,
    pub(crate) place: String,
    pub(crate) quantity: Quantity,
    limits: [f64; 2],
}

/// Another device of the same design: each quantity whose range has a width is drawn from its [distribution](Quantity::quantile) and
/// then taken as exact. The same seed gives the same device on every platform. It is independent of [runs](crate::Run::draw) with this seed.
///
/// # Errors
///
/// The drawn numbers can contradict each other: [`DocumentError`].
pub fn random_device(device: &Device, seed: u64) -> Result<Device, DocumentError> {
    let manifest = device.manifest();
    // Not the stream of other draws with the same seed. The number is arbitrary.
    let mut generator = Generator::new(seed ^ 0x7265_616c_2064_6576);
    let changes = draw(&uncertain_inputs(manifest), &mut generator);
    with_values(manifest, &changes)
}

/// Values for all inputs, with the positions of these.
fn draw(inputs: &[Input], generator: &mut Generator) -> Changes {
    let one = |input: &Input| {
        let probability = generator.probability();
        let value = input.quantity.quantile(probability, input.limits);
        let value = value.expect("the generator gives numbers between 0 and 1");
        (input.index, value)
    };
    inputs.iter().map(one).collect()
}

/// The device in which some quantities, given by their positions, have another value, taken as exact.
pub(crate) fn with_values(
    manifest: &Manifest,
    changes: &[(usize, f64)],
) -> Result<Device, DocumentError> {
    let mut manifest = manifest.clone();
    let mut quantities = manifest.quantities_mut();
    for &(index, value) in changes {
        let quantity = &mut *quantities[index];
        (quantity.value, quantity.range) = (value, [value; 2]);
    }
    Device::new(manifest)
}

/// Computes how uncertain numbers are that follow from a device, given the ranges of its quantities.
///
/// `numbers` computes them from a device: always the same ones in the same order. Every quantity of the manifest whose range has a
/// width is an uncertain input, independent of all others.
///
/// Two methods run side by side:
///
/// - **Linear.** Each input is moved up and down by a thousandth of its standard deviation. The effects on a number are combined by the
///   root of the sum of their squares. If the two sides of a range differ, the effect is the mean of both sides. For a
///   single normal input the width of the interval is then still right, but not its position. That a distribution is cut off
///   at a limit does not count here.
/// - **Monte Carlo.** All inputs are drawn from their [distributions](Quantity::quantile). Each sample is a device of its own, checked like any
///   other. Samples without a result are left out and counted.
///
/// ```
/// use std::convert::Infallible;
/// use thermo_vision_device::Device;
/// use thermo_vision_study::{Sampling, propagate};
///
/// let device = Device::from_json(include_str!("../../../examples/stereo-rig.json"))?;
/// // The power of all heat sources together.
/// let power = |device: &Device| -> Result<_, Infallible> {
///     let sources = device.manifest().thermal.sources.iter();
///     Ok(vec![sources.map(|source| source.reference_power.value).sum()])
/// };
/// let uncertainty = propagate(&device, Sampling::default(), power)?;
/// let power = &uncertainty.numbers[0];
/// assert!((power.nominal - 10.0).abs() < 1e-12);
/// assert!(power.interval[0] < 9.0 && 11.0 < power.interval[1]);
/// assert!(!power.methods_differ);
/// assert_eq!(power.inputs[0].place, "thermal.sources[board].reference_power");
/// assert!((power.inputs[0].share - 2.0 / 3.0).abs() < 1e-6);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// [`PropagationError`]
pub fn propagate<E: fmt::Display>(
    device: &Device,
    sampling: Sampling,
    numbers: impl Fn(&Device) -> Result<Vec<f64>, E>,
) -> Result<Uncertainty, PropagationError<E>> {
    let one_by_one = |list: &[Changes], expected| {
        let compute = |changes| changed(device, &numbers, expected, changes);
        list.iter().map(compute).collect()
    };
    propagate_by(device, sampling, &numbers, one_by_one)
}

/// As [`propagate`], for numbers that take long: up to `at_once` devices are computed at the same time. This does not change the result.
pub(crate) fn propagate_at_once<E: fmt::Display + Send>(
    device: &Device,
    sampling: Sampling,
    at_once: NonZeroUsize,
    numbers: impl Fn(&Device) -> Result<Vec<f64>, E> + Sync,
) -> Result<Uncertainty, PropagationError<E>> {
    let together = |list: &[Changes], expected| {
        let compute = |changes: &Changes| changed(device, &numbers, expected, changes);
        for_each(list, at_once, compute, |_| false)
    };
    propagate_by(device, sampling, &numbers, together)
}

/// The numbers for a device with other values, as many as `expected`.
fn changed<E>(
    device: &Device,
    numbers: impl Fn(&Device) -> Result<Vec<f64>, E>,
    expected: usize,
    changes: &Changes,
) -> Result<Vec<f64>, Failure<E>> {
    let device = with_values(device.manifest(), changes).map_err(Failure::Device)?;
    computed(numbers, &device, Some(expected))
}

/// `compute` gives the numbers for each item of a list of changes, in its order. Its second argument is how many numbers there have to be.
fn propagate_by<E: fmt::Display>(
    device: &Device,
    sampling: Sampling,
    numbers: impl Fn(&Device) -> Result<Vec<f64>, E>,
    compute: impl Fn(&[Changes], usize) -> Vec<Result<Vec<f64>, Failure<E>>>,
) -> Result<Uncertainty, PropagationError<E>> {
    sampling.check().map_err(PropagationError::Sampling)?;
    let Sampling { samples, seed } = sampling;
    let fewest = FEWEST_SAMPLES;
    let nominal = computed(numbers, device, None).map_err(PropagationError::Nominal)?;
    let count = nominal.len();
    let inputs = uncertain_inputs(device.manifest());

    let both_sides = inputs.iter().flat_map(|input| {
        [STEP, -STEP].map(|deviations| vec![(input.index, input.quantity.shifted(deviations))])
    });
    let mut shifted = compute(&both_sides.collect::<Vec<_>>(), count).into_iter();
    let mut effects = Vec::with_capacity(inputs.len());
    for input in &inputs {
        let mut side = || {
            let found = shifted.next();
            let found = found.expect("each input has been moved to two sides");
            found.map_err(|failure| {
                let place = input.place.clone();
                PropagationError::Derivative { place, failure }
            })
        };
        let pairs = side()?.into_iter().zip(side()?);
        let effect = pairs.map(|(more, less)| (more - less) / (2.0 * STEP));
        effects.push(effect.collect::<Vec<f64>>());
    }

    let mut generator = Generator::new(seed);
    let mut columns = vec![Vec::new(); count];
    let (mut failed, mut first) = (0, None);
    let mut left = samples;
    while left > 0 {
        let together = left.min(DRAWN_TOGETHER);
        left -= together;
        // Drawn before anything can fail, so that a failure does not change the samples after it.
        let drawn = (0..together).map(|_| draw(&inputs, &mut generator));
        for result in compute(&drawn.collect::<Vec<_>>(), count) {
            match result {
                Ok(numbers) => {
                    for (column, number) in columns.iter_mut().zip(numbers) {
                        column.push(number);
                    }
                }
                Err(failure) => {
                    failed += 1;
                    first.get_or_insert(failure);
                }
            }
        }
    }
    let first_failure = first.as_ref().map(ToString::to_string);
    if f64::from(failed) > OUTSIDE * f64::from(samples)
        && let Some(first) = first
    {
        return Err(PropagationError::TooManyFailed {
            failed,
            samples,
            first,
        });
    }
    let usable = samples - failed;
    if usable < fewest {
        return Err(PropagationError::TooFewUsable {
            usable,
            samples,
            fewest,
        });
    }

    let ranks = ranks_around(OUTSIDE, usable);
    let results = nominal.into_iter().zip(columns).enumerate();
    let numbers = results.map(|(index, (nominal, column))| {
        let effects = effects.iter().map(|numbers| numbers[index]);
        UncertainNumber::new(nominal, inputs.iter().zip(effects), column, ranks)
    });
    Ok(Uncertainty {
        numbers: numbers.collect(),
        sampling,
        failed,
        first_failure,
    })
}

/// The numbers for a device, all of them finite and as many as expected.
fn computed<E>(
    numbers: impl Fn(&Device) -> Result<Vec<f64>, E>,
    device: &Device,
    expected: Option<usize>,
) -> Result<Vec<f64>, Failure<E>> {
    let numbers = numbers(device).map_err(Failure::Computation)?;
    let found = numbers.len();
    if let Some(expected) = expected
        && found != expected
    {
        return Err(Failure::WrongCount { expected, found });
    }
    if let Some(number) = numbers.iter().position(|value| !value.is_finite()) {
        let value = numbers[number];
        return Err(Failure::NotFinite { number, value });
    }
    Ok(numbers)
}

pub(crate) fn uncertain_inputs(manifest: &Manifest) -> Vec<Input> {
    let quantities = manifest.quantities().into_iter().enumerate();
    quantities
        .filter(|(_, placed)| placed.quantity.range[0] < placed.quantity.range[1])
        .map(|(index, placed)| Input {
            index,
            place: placed.place,
            quantity: placed.quantity.clone(),
            limits: placed.limits,
        })
        .collect()
}

impl UncertainNumber {
    /// `effects` has the effect of each input, `ranks` those around the lower end of the interval.
    fn new<'a>(
        nominal: f64,
        effects: impl Iterator<Item = (&'a Input, f64)>,
        mut samples: Vec<f64>,
        [first, last]: [usize; 2],
    ) -> Self {
        let mut inputs: Vec<_> = effects
            .map(|(input, effect)| InputShare {
                place: input.place.clone(),
                effect,
                share: 0.0,
            })
            .collect();
        // Scaled by the largest effect, whose square alone could vanish.
        let largest = inputs.iter().map(|i| i.effect.abs()).fold(0.0, f64::max);
        let mut deviation = 0.0;
        if largest > 0.0 {
            let square = |input: &InputShare| (input.effect / largest).powi(2);
            let sum: f64 = inputs.iter().map(square).sum();
            for input in &mut inputs {
                input.share = square(input) / sum;
            }
            deviation = largest * sum.sqrt();
        }
        // Equal ones keep the order of the manifest.
        inputs.sort_by(|a, b| b.share.total_cmp(&a.share));

        samples.sort_by(f64::total_cmp);
        let count = samples.len();
        let interval = [OUTSIDE, 1.0 - OUTSIDE].map(|p| quantile(&samples, p));
        let interval_ends = [
            [samples[first - 1], samples[last - 1]],
            [samples[count - last], samples[count - first]],
        ];
        let reach = WITHIN_INTERVAL * deviation;
        let linear = [nominal - reach, nominal + reach];
        let width = (linear[1] - linear[0]).max(interval[1] - interval[0]);
        let distances = linear.iter().zip(interval_ends);
        let distance = distances
            .map(|(end, [low, high])| (low - end).max(end - high))
            .fold(0.0, f64::max);
        let difference = if distance > 0.0 {
            distance / width
        } else {
            0.0
        };
        Self {
            nominal,
            linear,
            median: quantile(&samples, 0.5),
            interval,
            interval_ends,
            difference,
            methods_differ: difference > CLEAR,
            inputs,
        }
    }
}

/// The number below which a part `p` of the distribution lies, estimated from sorted samples. Of `n` samples, the one with
/// the rank `k` has on average a part `k / (n + 1)` below it; between two ranks, the estimate is linear.
pub(crate) fn quantile(sorted: &[f64], p: f64) -> f64 {
    let rank = p * (sorted.len() + 1) as f64;
    let below = (rank as usize).clamp(1, sorted.len() - 1);
    let (low, high) = (sorted[below - 1], sorted[below]);
    low + (high - low) * (rank - below as f64)
}

/// The ranks, counted from 1, of the two among `count` sorted samples that enclose the number below which a part `p` of the
/// distribution lies, with a confidence of 95 %. This holds for every distribution: how many samples lie below that number
/// is binomial. `p` is small and `count` at least [`FEWEST_SAMPLES`].
fn ranks_around(p: f64, count: u32) -> [usize; 2] {
    let n = f64::from(count);
    // The probability of k samples below, relative to that of the most likely k. The rest is too small to matter.
    const NOTHING: f64 = 1e-20;
    let middle = ((n + 1.0) * p).floor();
    let odds = p / (1.0 - p);
    let mut less = Vec::new();
    let (mut k, mut weight) = (middle, 1.0);
    while k > 0.0 && weight > NOTHING {
        weight *= k / ((n - k + 1.0) * odds);
        k -= 1.0;
        less.push(weight);
    }
    let start = k;
    let mut weights: Vec<f64> = less.into_iter().rev().collect();
    (k, weight) = (middle, 1.0);
    while weight > NOTHING {
        weights.push(weight);
        weight *= (n - k) * odds / (k + 1.0);
        k += 1.0;
    }
    let total: f64 = weights.iter().sum();
    // The smallest numbers of samples that are not exceeded with a probability of more than 2.5 % and of 97.5 %.
    let quantile = |part: f64| {
        let mut sum = 0.0;
        let position = weights.iter().position(|weight| {
            sum += weight;
            sum > part * total
        });
        start as usize + position.unwrap_or(weights.len())
    };
    [quantile(OUTSIDE), quantile(1.0 - OUTSIDE) + 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Evidence A: found with exact fractions.
    #[test]
    fn ranks_of_the_binomial_distribution() {
        for (count, ranks) in [
            (146, [1, 9]),
            (200, [1, 11]),
            (1000, [16, 36]),
            (3000, [59, 93]),
        ] {
            assert_eq!(ranks_around(OUTSIDE, count), ranks, "{count}");
        }
        // There is no sample with the rank 0.
        assert_eq!(ranks_around(OUTSIDE, FEWEST_SAMPLES - 1)[0], 0);
        // Too many for powers of the probabilities, which would vanish: 2.5 % ± 1.96 √(0.025 · 0.975 / n).
        let [first, last] = ranks_around(OUTSIDE, 4_000_000);
        assert!(
            first.abs_diff(99_388) < 3 && last.abs_diff(100_612) < 3,
            "{first} {last}"
        );
    }

    #[test]
    fn quantiles_of_samples() {
        // The ranks are 1 to 199, so that the part p lies below 200 p.
        let samples: Vec<f64> = (1..200).map(f64::from).collect();
        for (p, expected) in [(0.025, 5.0), (0.5, 100.0), (0.975, 195.0), (0.0262, 5.24)] {
            assert!((quantile(&samples, p) - expected).abs() < 1e-12);
        }
    }
}
