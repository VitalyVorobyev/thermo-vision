use std::ops::{Add, Mul};

use nalgebra::{Point3, Vector2, Vector3, Vector6};
use serde::Serialize;

use crate::CameraModel;

/// What has happened to a camera since the reference state.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CameraChange {
    /// Small motion of the sensor's frame, `[rx, ry, rz, tx, ty, tz]`, relative to some datum.
    pub sensor_motion: Vector6<f64>,
    /// Small motion of the lens's frame, relative to the same datum.
    pub lens_motion: Vector6<f64>,
    /// Change of the temperature of the sensor in kelvin.
    pub sensor_temperature: f64,
    /// Change of the temperature of the lens in kelvin.
    pub lens_temperature: f64,
}

/// How the calibration of a camera has become wrong. To first order, all of it is linear in the
/// [`CameraChange`]: the drifts of single causes add up.
///
/// The coefficients of the distortion do not change.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct CameraDrift {
    /// Change of `fx` and of `fy` in pixels.
    pub focal_length: f64,
    /// Change of `cx` and `cy` in pixels.
    #[cfg_attr(feature = "schemars", schemars(with = "[f64; 2]"))]
    pub principal_point: Vector2<f64>,
    /// Tilt of the image plane about x and y in radians, as the tilted-sensor model of a calibration has it
    /// (OpenCV's `τx`, `τy`). The sensor itself is tilted by this times the pupil magnification.
    #[cfg_attr(feature = "schemars", schemars(with = "[f64; 2]"))]
    pub tilt: Vector2<f64>,
    /// Small motion of the projection frame relative to the datum, `[rx, ry, rz, tx, ty, tz]`. Its origin is the
    /// entrance pupil. A rotation of the sensor about the optical axis counts as rotation of this frame.
    #[cfg_attr(feature = "schemars", schemars(with = "[f64; 6]"))]
    pub motion: Vector6<f64>,
    /// Change of the reciprocal of the distance from the entrance pupil to the sharp plane, in 1/m. The distance itself is
    /// far from linear when it is long; [`CameraModel::sharp_distance`] gives it.
    pub focus: f64,
    /// How far the sensor has moved away from the lens, compared with the sharp image of the plane that was sharp in
    /// the reference state, in metres. That plane keeps its distance from the entrance pupil.
    pub defocus: f64,
}

impl Add for CameraDrift {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            focal_length: self.focal_length + other.focal_length,
            principal_point: self.principal_point + other.principal_point,
            tilt: self.tilt + other.tilt,
            motion: self.motion + other.motion,
            focus: self.focus + other.focus,
            defocus: self.defocus + other.defocus,
        }
    }
}

/// The drift for a load of another size.
impl Mul<f64> for CameraDrift {
    type Output = Self;

    fn mul(self, factor: f64) -> Self {
        Self {
            focal_length: self.focal_length * factor,
            principal_point: self.principal_point * factor,
            tilt: self.tilt * factor,
            motion: self.motion * factor,
            focus: self.focus * factor,
            defocus: self.defocus * factor,
        }
    }
}

impl CameraModel {
    /// The drift after a small change. What is neglected grows with the square of the change. Nothing checks that the
    /// change is small.
    #[must_use]
    pub fn drift(&self, change: &CameraChange) -> CameraDrift {
        let f = self.optics.lens().focal_length_m;
        let pitch = self.optics.pixel_pitch_m();
        let pupils = self.optics.pupil_magnification();
        let magnification = self.optics.magnification();
        let excess = self.optics.image_distance_m() - f;

        let [lens_rotation, lens_translation] = parts(&change.lens_motion);
        let [sensor_rotation, sensor_translation] = parts(&change.sensor_motion);
        // Motion of the sensor against the lens, in the axes of the lens and at the sensor. The axes of both are
        // parallel in the reference state.
        let turn = sensor_rotation - lens_rotation;
        let shift =
            sensor_translation - lens_translation - lens_rotation.cross(&self.sensor_in_lens);

        // The sensor lies at negative z, so it moves away from the lens when z falls.
        let image_distance = f * self.rates.principal_point * change.lens_temperature - shift.z;
        let focal = f * self.rates.focal_length * change.lens_temperature;
        let inverse_pupils = -self.rates.pupil_magnification * change.lens_temperature / pupils;
        // c = v0 / m_p + f (1 − 1 / m_p)
        let principal_distance =
            image_distance / pupils + (1.0 - 1.0 / pupils) * focal + excess * inverse_pupils;
        let pixels = self.rates.pixel_pitch * change.sensor_temperature;
        // Distance from the front principal plane to the entrance pupil, e = f (1 − 1 / m_p).
        let pupil_in_lens = (1.0 - 1.0 / pupils) * focal - f * inverse_pupils;
        // The object distance is measured from the front principal plane, which moves against the pupil.
        let defocus = image_distance - (1.0 + magnification).powi(2) * focal
            + magnification.powi(2) * pupil_in_lens;

        let pupil = Vector3::new(0.0, 0.0, self.entrance_pupil);
        let pupil_shift = lens_translation
            + lens_rotation.cross(&pupil)
            + pupil * (self.rates.mount * change.lens_temperature);
        CameraDrift {
            focal_length: principal_distance / pitch - self.focal_length * pixels,
            // The image is upside down on the sensor, and a pixel index falls along its axes. So the index at the
            // optical axis rises when the sensor moves along them.
            principal_point: shift.xy() / pitch,
            tilt: turn.xy() / pupils,
            motion: Vector6::new(
                lens_rotation.x,
                lens_rotation.y,
                sensor_rotation.z,
                pupil_shift.x,
                pupil_shift.y,
                pupil_shift.z,
            ),
            // dD = −defocus / m², and m D is the principal distance.
            focus: defocus / (self.focal_length * pitch).powi(2),
            defocus,
        }
    }

    /// Distance from the entrance pupil to the plane that is sharp after the drift, in metres. `None` if nothing in
    /// front of the camera is sharp, because the sensor is too close to the lens even for an infinite distance.
    #[must_use]
    pub fn sharp_distance(&self, drift: &CameraDrift) -> Option<f64> {
        let reciprocal =
            self.optics.magnification() / (self.focal_length * self.optics.pixel_pitch_m());
        let moved = reciprocal + drift.focus;
        (moved > 0.0).then_some(1.0 / moved)
    }

    /// Shift in pixels, before distortion, of the image of a point that is at rest relative to the datum. `point` is
    /// its place in the projection frame in the reference state, in front of the camera.
    #[must_use]
    pub fn pixel_shift(&self, drift: &CameraDrift, point: &Point3<f64>) -> Vector2<f64> {
        let [rotation, translation] = parts(&drift.motion);
        let moved = -(translation + rotation.cross(&point.coords));
        let direction = point.coords.xy() / point.z;
        let turned = (moved.xy() - direction * moved.z) / point.z;
        // Points on one side of a tilted image plane are farther away.
        let depth = drift.tilt.y * direction.x - drift.tilt.x * direction.y;
        drift.principal_point
            + direction * (drift.focal_length - self.focal_length * depth)
            + turned * self.focal_length
    }
}

/// Rotation and translation of a small motion.
pub(crate) fn parts(motion: &Vector6<f64>) -> [Vector3<f64>; 2] {
    [
        motion.fixed_rows::<3>(0).into(),
        motion.fixed_rows::<3>(3).into(),
    ]
}
