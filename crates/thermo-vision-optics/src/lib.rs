//! What a calibrated camera becomes when its sensor and its lens move against each other and change their
//! temperature.
//!
//! A [`CameraModel`] is a camera of a [`Device`](thermo_vision_device::Device) in the reference state, in which it was
//! calibrated. From a small [`CameraChange`] it computes the [`CameraDrift`]: the change of the intrinsics, of
//! the pose and of the focus, to first order.
//!
//! A [`RigModel`] does the same for all cameras of a device and for each load, from a
//! [`ThermalResponse`](thermo_vision_graph::ThermalResponse). It does not matter which model gave the response.
//!
//! Scale and focus are separate results. A lens that heats up may blur the image and leave its scale as it is. How
//! much of a change of its focal length reaches the scale depends on its pupils.
//!
//! Units are SI, image coordinates are in pixels. A small motion is `[rx, ry, rz, tx, ty, tz]` in radians and
//! metres, in the axes of the moving frame.

#![warn(clippy::disallowed_methods)]

mod camera;
mod drift;
mod rig;

pub use camera::{CameraModel, OpticsError, OpticsWarning};
pub use drift::{CameraChange, CameraDrift};
pub use rig::{RigDrift, RigModel};
