use nalgebra::Point3;
use serde::Serialize;
use thermo_vision_device::Device;
use thermo_vision_graph::{Prediction, ThermalResponse};

use crate::two_models::four_numbers;
use crate::{
    Budget, Failure, FastModelCheck, NonRepeatable, PropagationError, Sampling, Scenario,
    StudyError, TwoModels, UncertainNumber, Uncertainty, propagate,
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
    /// How good the fast model is that computed the samples, see [`Self::of_models`]. `None` if they come from the same model as the budget.
    pub fast_model: Option<FastModelCheck>,
}

/// The error of a measured point with its uncertainty.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct UncertainBias {
    /// Measured minus true position along x, y and z, in metres.
    pub position: [UncertainNumber; 3],
    /// The [epipolar error](crate::StereoBias::epipolar_error) in pixels.
    pub epipolar_error: UncertainNumber,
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
        let at = |device: &Device, point| Budget::at(device, scenario, point);
        let nominal = at(device, None).map_err(no_nominal)?;
        let point = Some(worst_point(&nominal));
        let numbers = |device: &Device| Ok(numbers(&at(device, point)?, &nominal));
        let uncertainty = propagate(device, sampling, numbers)?;
        Ok(Self::of_numbers(scenario, &nominal, uncertainty, None))
    }

    /// As [`Self::new`], for a model of the device that is too slow for hundreds of samples, such as finite elements, with a fast one in its
    /// place.
    ///
    /// Both give the response and the settled state under [`Scenario::loads_of`] that [`Budget::of_response`] needs. The fast model computes
    /// the samples and the shares of the inputs. The nominal numbers and [`Self::point`] follow from [`TwoModels::nominal`], so they are those of the
    /// budget by the slow model. [`Self::fast_model`] tells how far the two models are apart. Eight checks are a good start.
    ///
    /// # Errors
    ///
    /// [`PropagationError`]. A device that only one of the models can compute is no error, unless it is the nominal one.
    pub fn of_models<F, S>(
        device: &Device,
        scenario: &Scenario,
        sampling: Sampling,
        models: &TwoModels<(ThermalResponse, Prediction), F, S>,
    ) -> Result<Self, PropagationError<StudyError>>
    where
        F: Fn(&Device) -> Result<[(ThermalResponse, Prediction); 2], StudyError> + Sync,
        S: Fn(&Device) -> Result<(ThermalResponse, Prediction), StudyError> + Sync,
    {
        let at = |device: &Device, (response, full): &(_, _), point| {
            Budget::of_response_at(device, scenario, response, full, point)
        };
        let nominal = at(device, &models.nominal, None).map_err(no_nominal)?;
        let point = Some(worst_point(&nominal));
        // The bias of the full model, then those of the loads.
        let kinds = [1, nominal.loads.len()];
        let (uncertainty, check) =
            models.propagate(device, sampling, &kinds, |device, answer| {
                Ok(numbers(&at(device, answer, point)?, &nominal))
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
        nominal: &Budget,
        uncertainty: Uncertainty,
        fast_model: Option<FastModelCheck>,
    ) -> Self {
        let mut numbers = uncertainty.numbers.into_iter();
        let mut bias = || UncertainBias::of_four(&mut numbers);
        let full = bias();
        let loads = nominal.loads.iter().map(|load| LoadUncertainty {
            load: load.load.clone(),
            bias: bias(),
        });
        Self {
            point: worst_point(nominal),
            full,
            loads: loads.collect(),
            non_repeatable: scenario.non_repeatable.clone(),
            sampling: uncertainty.sampling,
            failed: uncertainty.failed,
            first_failure: uncertainty.first_failure,
            fast_model,
        }
    }
}

pub(crate) fn no_nominal(error: StudyError) -> PropagationError<StudyError> {
    PropagationError::Nominal(Failure::Computation(error))
}

fn worst_point(budget: &Budget) -> Point3<f64> {
    budget.points[budget.full.worst_point]
}

/// The numbers of a budget for one point: the bias of the full model and that of each load, in the order of the nominal budget.
fn numbers(budget: &Budget, nominal: &Budget) -> Vec<f64> {
    // The order of the loads in a budget depends on their size, which differs between samples.
    let loads = nominal.loads.iter().flat_map(|wanted| {
        let load = budget.loads.iter().filter(|load| load.load == wanted.load);
        load.flat_map(|load| &load.bias.total.bias)
    });
    let all = budget.full.bias.iter().chain(loads);
    all.flat_map(four_numbers).collect()
}
