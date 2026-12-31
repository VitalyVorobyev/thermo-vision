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

#![warn(clippy::disallowed_methods)]

mod budget;
mod scenario;
mod stereo;

pub use budget::{BiasField, Budget, LoadBias};
pub use scenario::{
    CameraPair, NewLoads, NonRepeatable, SCENARIO_VERSION, Scenario, ScenarioFrame, SourcePower,
    Volume,
};
pub use stereo::{LinearBias, MeasurementFrame, StereoBias, StereoPair, StudyError};
