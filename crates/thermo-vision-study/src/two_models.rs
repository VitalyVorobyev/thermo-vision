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

/// How good the fast model of an interval is. All errors are magnitudes at the point of the report, each number by itself, in metres and pixels.
/// Over time, they are the largest ones of all times and the settled state. No interval contains them.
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
    /// What the fast model estimates as its own error, for the samples: 97.5 % of them have a smaller one. What is beyond cannot move an end of
    /// an interval far.
    pub estimate: StereoBias,
    /// Number of further random devices for which only one of the two models has a result.
    pub failed: u32,
    /// What went wrong in the first of them.
    pub first_failure: Option<String>,
    /// True if the intervals deserve no trust without a closer look. This is so if one of these holds:
    ///
    /// - One of the errors above exceeds 0.05 of the width of the interval of its number, over time of the widest one. An interval at a single
    ///   time can be much narrower, so compare it with the errors.
    /// - Only one of the two models has a result for some device.
    /// - No device was checked.
    pub doubtful: bool,
}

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
    /// Propagates the numbers that follow from an answer. The first ones of them, four for each of `states`, are compared.
    pub(crate) fn propagate(
        &self,
        device: &Device,
        sampling: Sampling,
        states: usize,
        numbers: impl Fn(&Device, &T) -> Result<Vec<f64>, StudyError> + Sync,
    ) -> Result<(Uncertainty, FastModelCheck), PropagationError<StudyError>> {
        let compared = 4 * states;
        // The numbers of the fast model, and then the four errors that it estimates.
        let by_fast = |device: &Device| {
            let [best, rough] = (self.fast)(device)?;
            let [mut best, rough] = [numbers(device, &best)?, numbers(device, &rough)?];
            best.extend(differences(&best, &rough, compared));
            Ok(best)
        };
        let by_slow = |device: &Device| numbers(device, &(self.slow)(device)?);

        let nominal = computed(|device| numbers(device, &self.nominal), device, None);
        let mut nominal = nominal.map_err(PropagationError::Nominal)?;
        let count = nominal.len();
        let fast = computed(by_fast, device, Some(count + 4)).map_err(PropagationError::Nominal)?;
        let nominal_difference = differences(&fast, &nominal, compared);
        nominal.extend(&fast[count..]);
        let mut uncertainty =
            propagate_at_once(device, Some(nominal), sampling, self.fast_at_once, by_fast)?;
        let estimate = uncertainty.numbers.split_off(count);
        let estimate = std::array::from_fn(|number| estimate[number].interval[1]);

        // Other devices than the samples. The number is arbitrary.
        let mut seeds = Generator::new(sampling.seed ^ 0x6375_7276_6573);
        // What is no device is missing in the samples too, and counted there.
        let devices = (0..self.checks).filter_map(|_| random_device(device, seeds.seed()).ok());
        let devices: Vec<Device> = devices.collect();
        let fast = for_each(&devices, self.fast_at_once, |device| {
            computed(by_fast, device, Some(count + 4))
        });
        let slow = for_each(&devices, self.slow_at_once, |device| {
            computed(by_slow, device, Some(count))
        });
        let (mut checked, mut failed, mut first_failure) = (0, 0, None);
        let mut largest_difference = [0.0; 4];
        for pair in fast.into_iter().zip(slow) {
            match pair {
                (Ok(fast), Ok(slow)) => {
                    let found = differences(&fast, &slow, compared);
                    largest_difference = largest(&[largest_difference, found].concat());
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

        let widths = uncertainty.numbers[..compared].iter();
        let widths: Vec<f64> = widths.map(|it| it.interval[1] - it.interval[0]).collect();
        let widths = largest(&widths);
        let errors = [nominal_difference, largest_difference, estimate];
        let clear = |errors: &[f64; 4]| {
            let mut pairs = errors.iter().zip(widths);
            pairs.any(|(error, width)| *error > CLEAR * width)
        };
        let check = FastModelCheck {
            nominal_difference: bias_of(nominal_difference),
            checked,
            largest_difference: bias_of(largest_difference),
            estimate: bias_of(estimate),
            failed,
            first_failure,
            doubtful: failed > 0 || checked == 0 || errors.iter().any(clear),
        };
        Ok((uncertainty, check))
    }
}

/// The largest differences of each of the four numbers of a bias over the first `compared` numbers.
fn differences(one: &[f64], other: &[f64], compared: usize) -> [f64; 4] {
    let pairs = one.iter().zip(other).take(compared);
    let differences: Vec<f64> = pairs.map(|(one, other)| one - other).collect();
    largest(&differences)
}
