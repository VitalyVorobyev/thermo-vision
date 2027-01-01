use nalgebra::Point3;
use serde::Serialize;
use thermo_vision_device::Device;

use crate::{
    Budget, NonRepeatable, PropagationError, Sampling, Scenario, StereoBias, StudyError,
    UncertainNumber, propagate,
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
        let budget = Budget::new(device, scenario)
            .map_err(|error| PropagationError::Nominal(crate::Failure::Computation(error)))?;
        let point = budget.points[budget.full.worst_point];
        let loads: Vec<String> = budget.loads.into_iter().map(|load| load.load).collect();

        let numbers = |device: &Device| -> Result<_, StudyError> {
            let budget = Budget::at(device, scenario, Some(point))?;
            let mut numbers = Vec::with_capacity(4 * (1 + loads.len()));
            let mut add = |bias: &StereoBias| {
                numbers.extend(bias.position.iter());
                numbers.push(bias.epipolar_error);
            };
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
        let mut next = || {
            let number = numbers.next();
            number.expect("the full model and each load have four numbers")
        };
        let mut bias = || UncertainBias {
            position: [next(), next(), next()],
            epipolar_error: next(),
        };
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
        })
    }
}
