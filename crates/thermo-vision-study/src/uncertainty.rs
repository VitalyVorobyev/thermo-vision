use std::num::NonZeroUsize;

use nalgebra::{Point3, Vector3};
use serde::Serialize;
use thermo_vision_device::Device;
use thermo_vision_graph::{Prediction, ThermalResponse};

use crate::curves::{Curves, Solution};
use crate::propagation::CLEAR;
use crate::random::Generator;
use crate::several::for_each;
use crate::{
    Budget, NonRepeatable, PropagationError, Sampling, Scenario, StereoBias, StudyError,
    UncertainNumber, propagate, random_device,
};

/// How sure a [`Budget`] is, and which inputs one would have to know better.
///
/// The numbers belong to one point: the one where the full model has its largest error, for the device as the manifest
/// describes it. Its coordinates in the frame of the scenario are the same for all samples.
///
/// A sample is another device, which was calibrated in its own reference state. A load that the scenario lists has the same new
/// value for all samples, so the change since the calibration differs. A load that is not listed keeps the value of the sample.
///
/// The intervals of two loads do not add up to that of the total, because the same inputs act on both.
///
/// ```
/// use thermo_vision_device::Device;
/// use thermo_vision_study::{BudgetUncertainty, Sampling, Scenario};
///
/// let device = Device::from_json(include_str!("../../../examples/stereo-rig.json"))?;
/// let text = include_str!("../../../examples/stereo-rig-warm-room.json");
/// let sampling = Sampling { samples: 150, seed: 1 };
/// let uncertainty = BudgetUncertainty::new(&device, &Scenario::from_json(text)?, sampling)?;
///
/// let depth = &uncertainty.full.position[2];
/// assert!(depth.interval[0] < depth.nominal && depth.nominal < depth.interval[1]);
/// // What to measure first: how much the focal length changes when the left lens gets warmer.
/// assert_eq!(depth.inputs[0].place, "cameras[left].lens.focal_length_slope");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct BudgetUncertainty {
    /// The point, in the frame of the scenario in metres.
    #[cfg_attr(feature = "schemars", schemars(with = "[f64; 3]"))]
    pub point: Point3<f64>,
    /// The error there by the full model.
    pub full: UncertainBias,
    /// What each load contributes there in the linear approximation, in the order of [`Budget::loads`].
    pub loads: Vec<LoadUncertainty>,
    /// The part that does not repeat, from the scenario. `None` means unknown, not zero. It is not in any interval.
    pub non_repeatable: Option<NonRepeatable>,
    /// What the Monte Carlo method was asked for.
    pub sampling: Sampling,
    /// Number of samples that are missing in the results, because they are no valid device or have no result.
    pub failed: u32,
    /// What went wrong in the first of them.
    pub first_failure: Option<String>,
    /// How the samples follow from a model that is too slow to compute each of them, see [`Self::of_model`]. `None` if each sample was
    /// computed by itself.
    pub interpolation: Option<Interpolation>,
}

/// How good an interpolation between the results of a slow model is.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct Interpolation {
    /// Number of devices that the model has computed for it: the nominal one, and two for each uncertain input that matters to the model.
    pub computed: u32,
    /// Number of random devices for which the interpolation was compared with the model.
    pub checked: u32,
    /// Number of further random devices for which the curves give a result but the model has none. The samples contain such devices.
    pub failed: u32,
    /// What went wrong in the first of them.
    pub first_failure: Option<String>,
    /// The largest difference among the checked ones in the error by the full model, for each number by itself: magnitudes, in metres and pixels.
    /// It is not in any interval. Zero if nothing was checked.
    pub largest_error: StereoBias,
    /// True if the interval deserves no trust without a closer look: one of these differences exceeds 0.05 of the width of its interval,
    /// the model failed for a device, or no device was checked.
    pub doubtful: bool,
}

/// The error of a measured point with its uncertainty.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct UncertainBias {
    /// Measured minus true position along x, y and z, in metres.
    pub position: [UncertainNumber; 3],
    /// The [epipolar error](StereoBias::epipolar_error) in pixels.
    pub epipolar_error: UncertainNumber,
}

/// The numbers of a bias in the order that [`UncertainBias::of_four`] expects.
pub(crate) fn four_numbers(bias: &StereoBias) -> [f64; 4] {
    let [x, y, z] = bias.position.into();
    [x, y, z, bias.epipolar_error]
}

impl UncertainBias {
    /// From the next ones of the numbers that were computed from [`four_numbers`].
    pub(crate) fn of_four(numbers: &mut impl Iterator<Item = UncertainNumber>) -> Self {
        let mut next = || {
            let number = numbers.next();
            number.expect("each bias has given four numbers")
        };
        Self {
            position: [next(), next(), next()],
            epipolar_error: next(),
        }
    }
}

/// What one load contributes to the error, with its uncertainty.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct LoadUncertainty {
    /// Id of the load: `ambient` or a heat source.
    pub load: String,
    /// The error from the change of this load.
    pub bias: UncertainBias,
}

/// A budget together with its uncertainty.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct BudgetReport {
    /// For the nominal device.
    pub budget: Budget,
    /// `None` if it was not asked for.
    pub uncertainty: Option<BudgetUncertainty>,
}

impl BudgetReport {
    /// Puts both together. They should belong to the same device and scenario.
    #[must_use]
    pub fn new(budget: Budget, uncertainty: Option<BudgetUncertainty>) -> Self {
        Self {
            budget,
            uncertainty,
        }
    }
}

impl BudgetUncertainty {
    /// Applies [`propagate`] to the budget of a scenario.
    ///
    /// # Errors
    ///
    /// [`PropagationError`]. If the device itself has no budget, it contains the error of [`Budget::new`].
    pub fn new(
        device: &Device,
        scenario: &Scenario,
        sampling: Sampling,
    ) -> Result<Self, PropagationError<StudyError>> {
        Self::of_budgets(device, scenario, sampling, |device, point| {
            Budget::at(device, scenario, point)
        })
    }

    /// As [`Self::new`], for another model of the device that is too slow for hundreds of samples, such as finite elements.
    ///
    /// `model` gives the response and the settled state under [`Scenario::loads_of`] that [`Budget::of_response`] needs. It computes the
    /// nominal device and two more for each uncertain input, with this input at the two ends of its range. For a sample, each temperature
    /// and each motion is interpolated: over each input by a parabola through the three results, over the logarithm of a lognormal one,
    /// and with the changes from all inputs added. The cameras are computed for each sample as usual.
    ///
    /// What this leaves out is that the effect of one input depends on the others, and curves that are no parabola. So the model
    /// also computes `checks` random devices, and [`Interpolation`] tells how far off the interpolation was. Eight are a good start.
    ///
    /// `at_once` devices are computed at the same time, each on a thread of its own. Their number does not change the result. If
    /// the system gives fewer threads, or none as in a browser, it takes longer.
    ///
    /// Inputs that cannot matter to a settled device are not given to the model: heat capacities, densities, the cameras, and
    /// materials that neither a part nor a layer of a link is made of.
    ///
    /// # Errors
    ///
    /// [`PropagationError`], with the error of the model as it is.
    pub fn of_model(
        device: &Device,
        scenario: &Scenario,
        sampling: Sampling,
        checks: u32,
        at_once: NonZeroUsize,
        model: impl Fn(&Device) -> Result<(ThermalResponse, Prediction), StudyError> + Sync,
    ) -> Result<Self, PropagationError<StudyError>> {
        // Before the model computes for minutes.
        sampling.check().map_err(PropagationError::Sampling)?;
        let budget = |device: &Device, (response, full): &Solution, point| {
            Budget::of_response_at(device, scenario, response, full, point)
        };
        let curves = Curves::new(device, at_once, &model)?;
        let mut uncertainty = Self::of_budgets(device, scenario, sampling, |device, point| {
            budget(device, &curves.at(device), point)
        })?;

        let point = Some(uncertainty.point);
        let mut largest_error = StereoBias {
            position: Vector3::zeros(),
            epipolar_error: 0.0,
        };
        let (mut checked, mut failed, mut first_failure) = (0, 0, None);
        // Other devices than the samples. The number is arbitrary.
        let mut seeds = Generator::new(sampling.seed ^ 0x6375_7276_6573);
        let devices = (0..checks).filter_map(|_| {
            // What is no device or has no cameras is missing in the samples too, and counted there.
            let device = random_device(device, seeds.seed()).ok()?;
            let interpolated = budget(&device, &curves.at(&device), point).ok()?;
            Some((device, interpolated))
        });
        let devices: Vec<(Device, Budget)> = devices.collect();
        let compute = |(device, _): &(Device, Budget)| {
            let computed = curves.computed_for(device, &model)?;
            budget(device, &computed, point)
        };
        let computed = for_each(&devices, at_once, compute, |_| false);
        for ((_, interpolated), computed) in devices.iter().zip(computed) {
            match computed {
                Ok(computed) => {
                    let (found, expected) = (interpolated.full.bias[0], computed.full.bias[0]);
                    let position = (found.position - expected.position).abs();
                    largest_error.position = largest_error.position.sup(&position);
                    let pixels = (found.epipolar_error - expected.epipolar_error).abs();
                    largest_error.epipolar_error = largest_error.epipolar_error.max(pixels);
                    checked += 1;
                }
                // The curves hide that the model has no result.
                Err(error) => {
                    failed += 1;
                    first_failure.get_or_insert(error.to_string());
                }
            }
        }
        let UncertainBias {
            position,
            epipolar_error,
        } = &uncertainty.full;
        let errors = largest_error.position.iter();
        let errors = errors.chain([&largest_error.epipolar_error]);
        let clear = errors
            .zip(position.iter().chain([epipolar_error]))
            .any(|(error, number)| error / CLEAR > number.interval[1] - number.interval[0]);
        uncertainty.interpolation = Some(Interpolation {
            computed: curves.computed(),
            checked,
            failed,
            first_failure,
            largest_error,
            doubtful: failed > 0 || checked == 0 || clear,
        });
        Ok(uncertainty)
    }

    /// `budget` computes it for a device, and for one point instead of the volume if there is one.
    fn of_budgets(
        device: &Device,
        scenario: &Scenario,
        sampling: Sampling,
        budget: impl Fn(&Device, Option<Point3<f64>>) -> Result<Budget, StudyError>,
    ) -> Result<Self, PropagationError<StudyError>> {
        let at = budget;
        let budget = at(device, None)
            .map_err(|error| PropagationError::Nominal(crate::Failure::Computation(error)))?;
        let point = budget.points[budget.full.worst_point];
        let loads: Vec<String> = budget.loads.into_iter().map(|load| load.load).collect();

        let numbers = |device: &Device| -> Result<_, StudyError> {
            let budget = at(device, Some(point))?;
            let mut numbers = Vec::with_capacity(4 * (1 + loads.len()));
            let mut add = |bias: &StereoBias| numbers.extend(four_numbers(bias));
            budget.full.bias.iter().for_each(&mut add);
            for id in &loads {
                // The order of the loads in a budget depends on their size, which differs between samples.
                let load = budget.loads.iter().filter(|load| load.load == *id);
                load.flat_map(|load| &load.bias.total.bias)
                    .for_each(&mut add);
            }
            Ok(numbers)
        };
        let uncertainty = propagate(device, sampling, numbers)?;

        let mut numbers = uncertainty.numbers.into_iter();
        let mut bias = || UncertainBias::of_four(&mut numbers);
        Ok(Self {
            point,
            full: bias(),
            loads: loads
                .into_iter()
                .map(|load| LoadUncertainty { load, bias: bias() })
                .collect(),
            non_repeatable: scenario.non_repeatable.clone(),
            sampling: uncertainty.sampling,
            failed: uncertainty.failed,
            first_failure: uncertainty.first_failure,
            interpolation: None,
        })
    }
}
