use std::num::NonZeroUsize;

use nalgebra::Vector3;
use serde::Serialize;
use thermo_vision_device::Device;
use thermo_vision_graph::{
    LinearModel, LoadPoint, Loads, Prediction, PredictionOverTime, ThermalResponse,
};

use crate::StudyError;

/// What a [`CompensationStudy`](crate::CompensationStudy) needs to know about one device. Its model answers with [`DeviceAnswers`].
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceQuestions {
    /// The state after the device has settled under these loads.
    pub settled: Loads,
    /// The states during each of these runs.
    pub runs: Vec<RunQuestion>,
}

/// Loads over time, and when to look at the device. It has settled under the first loads.
#[derive(Debug, Clone, PartialEq)]
pub struct RunQuestion {
    /// The loads, as [`LinearModel::full_over_time`] takes them.
    pub history: Vec<LoadPoint>,
    /// The times of the states in seconds, in order. There may be only the first one, when nothing has changed yet.
    pub times: Vec<f64>,
}

/// What a model of a device says to [`DeviceQuestions`].
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceAnswers {
    /// The linear response in the reference state. Motions are measured against [`Scenario::datum`](crate::Scenario::datum).
    pub response: ThermalResponse,
    /// The state for [`DeviceQuestions::settled`].
    pub settled: Prediction,
    /// The states for each of [`DeviceQuestions::runs`], in the same order.
    pub runs: Vec<PredictionOverTime>,
}

impl DeviceAnswers {
    /// Those of the thermal network.
    ///
    /// # Errors
    ///
    /// Whatever prevents the temperatures or motions.
    pub fn of_network(
        model: &LinearModel<'_>,
        questions: &DeviceQuestions,
    ) -> Result<Self, StudyError> {
        let runs = questions.runs.iter();
        let runs = runs.map(|run| model.full_over_time(&run.history, &run.times));
        Ok(Self {
            runs: runs.collect::<Result<_, _>>()?,
            settled: model.full(&questions.settled)?,
            response: model.response().clone(),
        })
    }
}

/// Two models for a [`CompensationStudy`](crate::CompensationStudy): one that is too slow for it, such as finite elements, and a fast one in its
/// place. A study needs some tens of devices, each with a dozen runs or more.
#[derive(Debug, Clone)]
pub struct CompensationModels<F, S>
where
    F: Fn(&Device, &DeviceQuestions) -> Result<[DeviceAnswers; 2], StudyError> + Sync,
    S: Fn(&Device, &DeviceQuestions) -> Result<DeviceAnswers, StudyError> + Sync,
{
    /// The fast model. It computes the whole study. Its second answer comes from a rougher version of itself, and the difference between both is
    /// an estimate of the error of the first. Two equal answers say that the error is zero.
    pub fast: F,
    /// The slow model. It computes the nominal device and [`Self::checks`] random ones, to compare them with the fast one. Each of them has one
    /// run, or the settled state and one run. The nominal one also settles in the hottest and the coldest conditions, for its warnings.
    pub slow: S,
    /// Number of these random devices. They are not among those of the study.
    pub checks: u32,
    /// How many devices the fast model computes at the same time, each on a thread of its own. This does not change the result. If the
    /// system gives fewer threads, or none as in a browser, it takes longer.
    pub fast_at_once: NonZeroUsize,
    /// The same for the slow model.
    pub slow_at_once: NonZeroUsize,
}

/// How good the fast model of a [`CompensationStudy`](crate::CompensationStudy) is, for what matters there: the readings of the thermometers, and the
/// error that is left after a correction. No number of the study contains these errors.
///
/// Two comparisons tell it. One repeats the study with the rougher answers of the fast model. The other looks at a few devices with the slow model. There, both models see the same device in the same run, and the same correction is applied to both. What the correction leaves then differs by a
/// vector for each state and point, and the root of its mean square is the difference here. With this same correction, what is left
/// cannot differ by more. A correction that each model fits for itself can differ by more: the estimate from the rougher answers contains this, the comparison with the slow model does not.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct CorrectionCheck {
    /// Number of random devices for which both models were compared, in addition to the nominal one. They are not among those of the study.
    ///
    /// They are compared in the scenario. If it has no history, they are also compared in a run with the first of the events.
    pub checked: u32,
    /// Number of further random devices without a comparison, because the slow model has no result for them, or the fast one has none for many devices in turn.
    pub failed: u32,
    /// What went wrong in the first of them.
    pub first_failure: Option<String>,
    /// The largest difference of a reading between both models, for the thermometers of all chosen sets, in kelvin.
    pub reading_difference: f64,
    /// The largest difference of a reading between both answers of the fast model, for the thermometers of all chosen sets and all devices of the study, in kelvin.
    pub reading_estimate: f64,
    /// Without a correction.
    pub before: ModelError,
    /// For a correction from the nominal model. The position in the list is the number of thermometers, and the study has their set at the same position.
    pub nominal_model: Vec<ModelError>,
    /// For a correction from runs of the device itself, in the same order.
    pub own_runs: Vec<ModelError>,
    /// The sets that the rougher version of the fast model would choose, one for each number of thermometers as in the study. Where a set is another one, the
    /// choice for this number of thermometers is a close one.
    pub rough_thermometers: Vec<Vec<String>>,
    /// True if the study deserves no trust without a closer look. This is so if one of these holds:
    ///
    /// - [`ModelError::doubtful`] without a correction or for any number of thermometers.
    /// - [`Self::rough_thermometers`] has another set than the study for some number of thermometers.
    /// - Some device that was drawn for the check has no result.
    /// - No random device was checked.
    pub doubtful: bool,
}

/// The error of a fast model for one number of thermometers, along x, y and z in metres.
///
/// The estimate covers every number of the study. The difference from the slow model covers single devices in the scenario, and if this has no history, also in a run
/// with the first event. The other events are not compared with the slow model.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct ModelError {
    /// The largest difference between both models in what is left of the error of one device, for the nominal device and the checked ones.
    #[cfg_attr(feature = "schemars", schemars(with = "[f64; 3]"))]
    pub largest_difference: Vector3<f64>,
    /// The largest part that such a difference is of what is left: of the median of the study in the same case and along the same axis. Differences below 1e-8 m
    /// do not count.
    pub difference_part: f64,
    /// How far the numbers of the study move if the rougher version of the fast model computes the same devices, with the same thermometers: the largest move of a
    /// median and of what one device in ten exceeds, over the scenario, each event and all events together.
    #[cfg_attr(feature = "schemars", schemars(with = "[f64; 3]"))]
    pub estimate: Vector3<f64>,
    /// The largest part that a number moves by. Moves below 1e-8 m do not count.
    pub estimate_part: f64,
    /// True if [`Self::difference_part`] exceeds 0.1 or [`Self::estimate_part`] exceeds 0.05. With the same correction, what is left of the error of the checked device then
    /// changes by up to a tenth of the median of the study.
    pub doubtful: bool,
}
