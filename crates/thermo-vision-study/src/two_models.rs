use std::num::NonZeroUsize;

use nalgebra::Vector3;
use serde::Serialize;
use thermo_vision_device::Device;

use crate::propagation::{CLEAR, computed, propagate_at_once};
use crate::random::Generator;
use crate::several::for_each;
use crate::{PropagationError, Sampling, StereoBias, StudyError, Uncertainty, random_device};

/// Two models of a device that answer the same question: one that is too slow for hundreds of random devices, such as finite elements, and a
/// fast one in its place.
///
/// An answer `T` is what the slow model is for: the response and the settled state for a [`BudgetUncertainty`](crate::BudgetUncertainty), and
/// for a [`WarmUpUncertainty`](crate::WarmUpUncertainty) also the states over time.
#[derive(Debug, Clone)]
pub struct TwoModels<T, F, S>
where
    F: Fn(&Device) -> Result<[T; 2], StudyError> + Sync,
    S: Fn(&Device) -> Result<T, StudyError> + Sync,
{
    /// The answer of the slow model for the device as it is.
    pub nominal: T,
    /// The fast model. It computes every sample. Its second answer comes from a rougher version of itself, and the difference between both is
    /// an estimate of the error of the first. Two equal answers say that the error is zero.
    pub fast: F,
    /// The slow model. It computes [`Self::checks`] random devices, to compare them with the fast one.
    pub slow: S,
    /// Number of these devices. They are not among the samples.
    pub checks: u32,
    /// How many devices the fast model computes at the same time, each on a thread of its own. This does not change the result. If the
    /// system gives fewer threads, or none as in a browser, it takes longer.
    pub fast_at_once: NonZeroUsize,
    /// The same for the slow model.
    pub slow_at_once: NonZeroUsize,
}

/// How good the fast model of a report is. All errors are magnitudes at the point of the report, each number by itself, in metres and pixels, and the largest
/// ones of all intervals in the report: for a budget, that of the full model and those of the loads; over time, those of all times, of the settled state and of the
/// largest error. No interval contains them.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct FastModelCheck {
    /// Difference between both models for the nominal device. The nominal numbers are those of the slow model and the samples those of the fast
    /// one, so the intervals are shifted by this against the nominal numbers.
    pub nominal_difference: StereoBias,
    /// Number of random devices for which both models were compared. They are not among the samples.
    pub checked: u32,
    /// The largest difference between both models for one of these devices. Zero if nothing was checked.
    pub largest_difference: StereoBias,
    /// How far the ends of the intervals move if the rougher version of the fast model computes the same samples. This is an estimate of the error of these
    /// ends. It also sees errors that only few devices have, which the checked ones would miss.
    pub estimate: StereoBias,
    /// Number of further random devices for which only one of the two models has a result.
    pub failed: u32,
    /// What went wrong in the first of them, as the model said it.
    pub first_failure: Option<String>,
    /// True if the intervals deserve no trust without a closer look. This is so if one of these holds:
    ///
    /// - One of the errors above exceeds 0.05 of the width of the interval of its number, and 10 nm or 1e-5 pixels. Among the times of a warm-up and among the
    ///   loads of a budget, the widest interval is the measure. The others can be much narrower, so compare them with the errors.
    /// - Only one of the two models has a result for some device.
    /// - No device was checked.
    pub doubtful: bool,
}

/// Errors in metres and pixels that matter to no measurement, however narrow an interval is. One without uncertain inputs has no width at all.
const NEGLIGIBLE: [f64; 4] = [1e-8, 1e-8, 1e-8, 1e-5];

/// The numbers of a bias, in the order that [`UncertainBias::of_four`](crate::UncertainBias::of_four) expects.
pub(crate) fn four_numbers(bias: &StereoBias) -> [f64; 4] {
    let [x, y, z] = bias.position.into();
    [x, y, z, bias.epipolar_error]
}

fn bias_of([x, y, z, epipolar_error]: [f64; 4]) -> StereoBias {
    StereoBias {
        position: Vector3::new(x, y, z),
        epipolar_error,
    }
}

/// The largest magnitude of each of the four numbers of a bias over all states.
pub(crate) fn largest(numbers: &[f64]) -> [f64; 4] {
    let mut largest = [0.0_f64; 4];
    for state in numbers.as_chunks::<4>().0 {
        for (largest, number) in largest.iter_mut().zip(state) {
            *largest = largest.max(number.abs());
        }
    }
    largest
}

impl<T, F, S> TwoModels<T, F, S>
where
    T: Sync,
    F: Fn(&Device) -> Result<[T; 2], StudyError> + Sync,
    S: Fn(&Device) -> Result<T, StudyError> + Sync,
{
    /// Propagates the numbers that follow from an answer. They are biases with four numbers each. `kinds` tells how many of them belong together, one kind after
    /// the other: the widest interval of a kind is the measure for its errors.
    pub(crate) fn propagate(
        &self,
        device: &Device,
        sampling: Sampling,
        kinds: &[usize],
        numbers: impl Fn(&Device, &T) -> Result<Vec<f64>, StudyError> + Sync,
    ) -> Result<(Uncertainty, FastModelCheck), PropagationError<StudyError>> {
        // All numbers of the better answer, and then those of the rougher one.
        let by_fast = |device: &Device| {
            let [best, rough] = (self.fast)(device)?;
            let mut both = numbers(device, &best)?;
            both.extend(numbers(device, &rough)?);
            Ok(both)
        };
        let by_slow = |device: &Device| numbers(device, &(self.slow)(device)?);

        let nominal = computed(|device| numbers(device, &self.nominal), device, None);
        let mut nominal = nominal.map_err(PropagationError::Nominal)?;
        let count = nominal.len();
        let fast = computed(by_fast, device, Some(2 * count)).map_err(PropagationError::Nominal)?;
        let nominal_difference = differences(&fast, &nominal);
        nominal.extend(&fast[count..]);
        let mut uncertainty =
            propagate_at_once(device, Some(nominal), sampling, self.fast_at_once, by_fast)?;
        let rough = uncertainty.numbers.split_off(count);
        let pairs = uncertainty.numbers.iter().zip(&rough);
        let estimate: Vec<f64> = pairs
            .map(|(best, rough)| {
                let [low, high] =
                    [0, 1].map(|end| (best.interval[end] - rough.interval[end]).abs());
                low.max(high)
            })
            .collect();

        // Other devices than the samples. The number is arbitrary.
        let mut seeds = Generator::new(sampling.seed ^ 0x6375_7276_6573);
        // What is no device is missing in the samples too, and counted there.
        let devices = (0..self.checks).filter_map(|_| random_device(device, seeds.seed()).ok());
        let devices: Vec<Device> = devices.collect();
        let fast = for_each(&devices, self.fast_at_once, |device| {
            computed(by_fast, device, Some(2 * count))
        });
        let slow = for_each(&devices, self.slow_at_once, |device| {
            computed(by_slow, device, Some(count))
        });
        let (mut checked, mut failed, mut first_failure) = (0, 0, None);
        let mut largest_difference = vec![0.0_f64; count];
        for pair in fast.into_iter().zip(slow) {
            match pair {
                (Ok(fast), Ok(slow)) => {
                    let found = differences(&fast, &slow);
                    for (largest, found) in largest_difference.iter_mut().zip(found) {
                        *largest = largest.max(found);
                    }
                    checked += 1;
                }
                // Such a device is missing in the samples too.
                (Err(_), Err(_)) => {}
                (Err(failure), Ok(_)) | (Ok(_), Err(failure)) => {
                    failed += 1;
                    first_failure.get_or_insert(failure.to_string());
                }
            }
        }

        let widths = uncertainty.numbers.iter();
        let widths: Vec<f64> = widths.map(|it| it.interval[1] - it.interval[0]).collect();
        let errors = [nominal_difference, largest_difference, estimate];
        let clear = errors.iter().any(|errors| is_clear(errors, &widths, kinds));
        let [nominal_difference, largest_difference, estimate] =
            errors.map(|errors| bias_of(largest(&errors)));
        let check = FastModelCheck {
            nominal_difference,
            checked,
            largest_difference,
            estimate,
            failed,
            first_failure,
            doubtful: failed > 0 || checked == 0 || clear,
        };
        Ok((uncertainty, check))
    }
}

/// Distances of the numbers of one list from those of a shorter one.
fn differences(one: &[f64], other: &[f64]) -> Vec<f64> {
    let pairs = one.iter().zip(other);
    pairs.map(|(one, other)| (one - other).abs()).collect()
}

/// Whether an error is clear next to the widest interval of its number, for one of the kinds.
fn is_clear(errors: &[f64], widths: &[f64], kinds: &[usize]) -> bool {
    let mut from = 0;
    kinds.iter().any(|biases| {
        let kind = from..from + 4 * biases;
        from = kind.end;
        let [errors, widths] = [errors, widths].map(|all| largest(&all[kind.clone()]));
        let limits = NEGLIGIBLE.iter().zip(widths);
        let mut pairs = errors.iter().zip(limits);
        pairs.any(|(error, (least, width))| *error > least.max(CLEAR * width))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each of the four numbers counts, in each kind, next to the widest interval of this number and this kind alone.
    #[test]
    fn what_is_clear() {
        let kinds = [1, 2];
        let mut widths = vec![1.0; 12];
        // The last bias of the second kind has the widest intervals, and those of the first kind are wider still.
        widths[..4].fill(100.0);
        widths[8..].fill(10.0);
        for (number, limit) in (0..12).map(|number| (number, if number < 4 { 5.0 } else { 0.5 })) {
            for (part, clear) in [(0.99, false), (1.01, true)] {
                let mut errors = vec![0.0; 12];
                errors[number] = part * limit;
                assert_eq!(is_clear(&errors, &widths, &kinds), clear, "{number} {part}");
            }
        }
        for (part, clear) in [(0.99, false), (1.01, true)] {
            let errors = NEGLIGIBLE.map(|error| part * error);
            assert_eq!(is_clear(&errors, &[0.0; 4], &[1]), clear, "{part}");
        }
    }
}
