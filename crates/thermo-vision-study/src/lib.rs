//! What the thermal drift of cameras does to a measurement.
//!
//! The cameras of a device have drifted, but the user keeps the calibration of the reference state. A
//! [`StereoPair`] tells by how much a triangulated point is then wrong: it projects the point with the drifted cameras,
//! triangulates the two pixels with the calibrated ones and subtracts.
//!
//! This is a bias, not noise. It does not get smaller with more images.

#![warn(clippy::disallowed_methods)]

mod stereo;

pub use stereo::{MeasurementFrame, StereoBias, StereoPair, StudyError};
