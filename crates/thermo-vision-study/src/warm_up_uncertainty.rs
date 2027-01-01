use std::num::NonZeroUsize;

use nalgebra::Point3;
use serde::Serialize;
use thermo_vision_device::Device;

use crate::propagation::propagate_at_once;
use crate::uncertainty::four_numbers;
use crate::{
    Failure, NonRepeatable, PropagationError, Sampling, Scenario, StudyError, UncertainBias, WarmUp,
};

/// How sure a [`WarmUp`] is at each time, and which inputs one would have to know better.
///
/// The numbers belong to one point, [`WarmUp::worst_point`] of the device as the manifest describes it. Its coordinates in the frame of
/// the scenario are the same for all samples and all times.
///
/// A sample is another device, as for a [`BudgetUncertainty`](crate::BudgetUncertainty), and goes through the whole history with the full
/// model. All quantities with a range are inputs, also densities, specific heats and heat capacities.
///
/// Each interval is about one time. The errors at two times belong to the same devices, so they are not independent. The part of the devices whose error stays
/// inside of all intervals the whole time is less than 95 %. For the largest error on the way, use [`Self::largest`].
///
/// ```
/// use std::num::NonZeroUsize;
///
/// use thermo_vision_device::Device;
/// use thermo_vision_study::{Sampling, Scenario, WarmUpUncertainty};
///
/// let device = Device::from_json(include_str!("../../../examples/stereo-rig.json"))?;
/// let text = include_str!("../../../examples/stereo-rig-switched-on.json");
/// let sampling = Sampling { samples: 150, seed: 1 };
/// let scenario = Scenario::from_json(text)?;
/// let uncertainty = WarmUpUncertainty::new(&device, &scenario, sampling, NonZeroUsize::MIN)?;
///
/// // After twenty minutes, the error in depth is known to about a factor of two.
/// let depth = &uncertainty.steps[4].bias.position[2];
/// assert!(depth.interval[0] > 0.6 * depth.nominal && depth.interval[1] < 1.6 * depth.nominal);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct WarmUpUncertainty {
    /// The point, in the frame of the scenario in metres.
    #[cfg_attr(feature = "schemars", schemars(with = "[f64; 3]"))]
    pub point: Point3<f64>,
    /// The error there at each time of the history.
    pub steps: Vec<UncertainStep>,
    /// The error there when all temperatures have settled.
    pub settled: UncertainBias,
    /// The largest error there among the times of the history and the settled state, for each number by itself: magnitudes without a
    /// sign. Each device has its largest error at its own time, so this is not the widest of the other intervals. A peak between two times is missed.
    pub largest: UncertainBias,
    /// The part that does not repeat, from the scenario. `None` means unknown, not zero. It is not in any interval.
    pub non_repeatable: Option<NonRepeatable>,
    /// What the Monte Carlo method was asked for.
    pub sampling: Sampling,
    /// Number of samples that are missing in the results, because they are no valid device or have no result.
    pub failed: u32,
    /// What went wrong in the first of them.
    pub first_failure: Option<String>,
}

/// The error at one time of a warm-up, with its uncertainty.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct UncertainStep {
    /// Time in seconds, on the clock of the history.
    pub time: f64,
    /// The error against the calibration.
    pub bias: UncertainBias,
}

/// A warm-up together with its uncertainty.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct WarmUpReport {
    /// For the nominal device.
    pub warm_up: WarmUp,
    /// `None` if it was not asked for, or if there is none because the device was computed on a mesh.
    pub uncertainty: Option<WarmUpUncertainty>,
}

impl WarmUpReport {
    /// Puts both together. They should belong to the same device and scenario.
    #[must_use]
    pub fn new(warm_up: WarmUp, uncertainty: Option<WarmUpUncertainty>) -> Self {
        Self {
            warm_up,
            uncertainty,
        }
    }
}

impl WarmUpUncertainty {
    /// Applies [`propagate`](crate::propagate) to the warm-up of a scenario.
    ///
    /// Each sample follows the whole history, which takes milliseconds. So `at_once` of them are computed at the same time, each on a thread
    /// of its own. Their number does not change the result. If the system gives fewer threads, or none as in a browser, it takes longer.
    ///
    /// # Errors
    ///
    /// [`PropagationError`]. If the device itself has no warm-up, it contains the error of [`WarmUp::new`].
    pub fn new(
        device: &Device,
        scenario: &Scenario,
        sampling: Sampling,
        at_once: NonZeroUsize,
    ) -> Result<Self, PropagationError<StudyError>> {
        let nominal = WarmUp::new(device, scenario)
            .map_err(|error| PropagationError::Nominal(Failure::Computation(error)))?;
        let point = nominal.points[nominal.worst_point];

        let numbers = |device: &Device| -> Result<_, StudyError> {
            let warm_up = WarmUp::at(device, scenario, Some(point))?;
            let steps = warm_up.steps.iter().map(|step| &step.bias);
            let fields = steps.chain([&warm_up.settled]);
            let mut numbers: Vec<f64> = fields
                .flat_map(|field| &field.bias)
                .flat_map(four_numbers)
                .collect();
            numbers.extend(largest(&numbers));
            Ok(numbers)
        };
        let uncertainty = propagate_at_once(device, sampling, at_once, numbers)?;

        let mut numbers = uncertainty.numbers.into_iter();
        let mut bias = || UncertainBias::of_four(&mut numbers);
        let steps = nominal.steps.iter().map(|step| UncertainStep {
            time: step.time,
            bias: bias(),
        });
        Ok(Self {
            point,
            steps: steps.collect(),
            settled: bias(),
            largest: bias(),
            non_repeatable: scenario.non_repeatable.clone(),
            sampling: uncertainty.sampling,
            failed: uncertainty.failed,
            first_failure: uncertainty.first_failure,
        })
    }
}

/// The largest magnitude of each of the four numbers of a bias over all states.
fn largest(numbers: &[f64]) -> [f64; 4] {
    let mut largest = [0.0_f64; 4];
    for state in numbers.as_chunks::<4>().0 {
        for (largest, number) in largest.iter_mut().zip(state) {
            *largest = largest.max(number.abs());
        }
    }
    largest
}
