//! What the thermal drift of cameras does to a measurement.
//!
//! The cameras of a device have drifted, but the user keeps the calibration of the reference state. A
//! [`StereoPair`] tells by how much a triangulated point is then wrong: it projects the point with the drifted cameras,
//! triangulates the two pixels with the calibrated ones and subtracts.
//!
//! This is a bias, not noise. It does not get smaller with more images.
//!
//! A [`Scenario`] is a question about a device, written as JSON: which loads have changed since the calibration, which
//! cameras measure, and where. A [`Budget`] is the answer: the bias over a volume, per load and altogether.
//! A [`WarmUp`] is the bias over time until the device has settled. A [`BudgetUncertainty`] tells how sure a budget is, given
//! the ranges of the quantities in the manifest, and which of them cause the uncertainty, and a [`WarmUpUncertainty`] the same for
//! each time of a warm-up. [`propagate`] does the same for any
//! other numbers that follow from a device. A [`CompensationStudy`] tells how much of the bias a correction from a few thermometers
//! can be expected to remove, and where they should sit.

#![warn(clippy::disallowed_methods)]

mod asked;
mod assumed;
mod budget;
mod compensation;
mod device_state;
mod known_loads;
mod mean_square;
mod placement;
mod propagation;
mod prospect;
mod question;
mod random;
mod response_report;
mod scenario;
mod several;
mod stereo;
mod trial;
mod two_models;
mod uncertainty;
mod violations;
mod warm_up;
mod warm_up_uncertainty;

pub use asked::{
    CompensationModels, CorrectionCheck, DeviceAnswers, DeviceQuestions, ModelError, RunQuestion,
};
pub use assumed::AssumedInput;
pub use budget::{BiasField, Budget, LoadBias};
pub use compensation::{CompensationError, DriftEstimator, ObservedState, Thermometers};
pub use device_state::{CameraState, DeviceState, FrameState, NodeState};
pub use known_loads::KnownLoads;
pub use placement::{Placement, PlacementStep};
pub use propagation::{
    Failure, InputShare, PropagationError, Sampling, UncertainNumber, Uncertainty, propagate,
    random_device,
};
pub use prospect::{
    BeyondRuns, CompensationPlan, CompensationStudy, EventError, RemainingError, Spread,
};
pub use response_report::{
    CameraChange, FrameMotion, LoadResponse, NodeChange, NodeTemperature, ResponseReport,
    ResponseState,
};
pub use scenario::{
    CameraPair, History, LoadsAtTime, NewLoads, NonRepeatable, SCENARIO_VERSION, Scenario,
    ScenarioFrame, SourcePower, Volume,
};
pub use stereo::{LinearBias, MeasurementFrame, StereoBias, StereoPair, StudyError};
pub use trial::{Conditions, Event, Judgement, Run};
pub use two_models::{FastModelCheck, TwoModels};
pub use uncertainty::{BudgetReport, BudgetUncertainty, LoadUncertainty, UncertainBias};
pub use warm_up::{WarmUp, WarmUpStep};
pub use warm_up_uncertainty::{UncertainStep, WarmUpReport, WarmUpUncertainty};
