use std::num::NonZeroUsize;

use nalgebra::Point3;
use serde::Serialize;
use thermo_vision_device::Device;
use thermo_vision_graph::{Prediction, PredictionOverTime, ThermalResponse};

use crate::propagation::propagate_at_once;
use crate::two_models::{four_numbers, largest};
use crate::uncertainty::no_nominal;
use crate::{
    FastModelCheck, NonRepeatable, PropagationError, Sampling, Scenario, StudyError, TwoModels,
    UncertainBias, Uncertainty, WarmUp,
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
    /// How good the fast model is that computed the samples, see [`Self::of_models`]. `None` if they come from the same model as the warm-up.
    pub fast_model: Option<FastModelCheck>,
}

/// What [`WarmUp::of_course`] needs of a model: the response, the settled state and the states over time.
type Course = (ThermalResponse, Prediction, PredictionOverTime);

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
    /// `None` if it was not asked for.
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
        let at = |device: &Device, point| WarmUp::at(device, scenario, point);
        let nominal = at(device, None).map_err(no_nominal)?;
        let point = Some(nominal.points[nominal.worst_point]);
        let numbers = |device: &Device| Ok(numbers(&at(device, point)?));
        let uncertainty = propagate_at_once(device, None, sampling, at_once, numbers)?;
        Ok(Self::of_numbers(scenario, &nominal, uncertainty, None))
    }

    /// As [`Self::new`], for a model of the device that is too slow for hundreds of samples, such as finite elements, with a fast one in its
    /// place.
    ///
    /// Both give the response, the settled state and the states over time that [`WarmUp::of_course`] needs. The fast model computes the samples and the
    /// shares of the inputs. The nominal numbers and [`Self::point`] follow from [`TwoModels::nominal`], so they are those of the warm-up by the slow
    /// model. [`Self::fast_model`] tells how far the two models are apart.
    ///
    /// # Errors
    ///
    /// [`PropagationError`]. A device that only one of the models can compute is no error, unless it is the nominal one.
    pub fn of_models<F, S>(
        device: &Device,
        scenario: &Scenario,
        sampling: Sampling,
        models: &TwoModels<Course, F, S>,
    ) -> Result<Self, PropagationError<StudyError>>
    where
        F: Fn(&Device) -> Result<[Course; 2], StudyError> + Sync,
        S: Fn(&Device) -> Result<Course, StudyError> + Sync,
    {
        let at = |device: &Device, (response, settled, course): &Course, point| {
            WarmUp::of_course_at(device, scenario, response, settled, course, point)
        };
        let nominal = at(device, &models.nominal, None).map_err(no_nominal)?;
        let point = Some(nominal.points[nominal.worst_point]);
        // At each time, in the settled state, and the largest one.
        let kinds = [nominal.steps.len(), 1, 1];
        let (uncertainty, check) =
            models.propagate(device, sampling, &kinds, |device, answer| {
                Ok(numbers(&at(device, answer, point)?))
            })?;
        Ok(Self::of_numbers(
            scenario,
            &nominal,
            uncertainty,
            Some(check),
        ))
    }

    /// From what was propagated of [`numbers`].
    fn of_numbers(
        scenario: &Scenario,
        nominal: &WarmUp,
        uncertainty: Uncertainty,
        fast_model: Option<FastModelCheck>,
    ) -> Self {
        let mut numbers = uncertainty.numbers.into_iter();
        let mut bias = || UncertainBias::of_four(&mut numbers);
        let steps = nominal.steps.iter().map(|step| UncertainStep {
            time: step.time,
            bias: bias(),
        });
        Self {
            point: nominal.points[nominal.worst_point],
            steps: steps.collect(),
            settled: bias(),
            largest: bias(),
            non_repeatable: scenario.non_repeatable.clone(),
            sampling: uncertainty.sampling,
            failed: uncertainty.failed,
            first_failure: uncertainty.first_failure,
            fast_model,
        }
    }
}

/// The numbers of a warm-up for one point: the bias at each time and in the settled state, and the largest magnitudes of them.
fn numbers(warm_up: &WarmUp) -> Vec<f64> {
    let steps = warm_up.steps.iter().map(|step| &step.bias);
    let fields = steps.chain([&warm_up.settled]);
    let numbers = fields.flat_map(|field| &field.bias).flat_map(four_numbers);
    let mut numbers: Vec<f64> = numbers.collect();
    numbers.extend(largest(&numbers));
    numbers
}
