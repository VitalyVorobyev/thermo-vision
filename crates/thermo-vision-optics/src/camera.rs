use std::fmt;

use etendue_optics::{CameraOptics, Lens};
use nalgebra::{Isometry3, Translation3, Vector3};
use serde::Serialize;
use thermo_vision_device::{Camera, Device, Manifest, Material};
use thiserror::Error;

/// The sensor may be this far along the axis, as a fraction of the image distance, from where the optics put it. If one
/// material spans the distance, its growth is then wrong by the same fraction, which is less than the uncertainty of
/// most expansion coefficients.
const PLACE_TOLERANCE: f64 = 0.05;

/// The same across the axis. A rotation about the axis moves the principal point by this offset times the angle, so
/// the limit is tighter: 1 mrad gives 0.06 µm for an image distance of 12.5 mm.
const OFFSET_TOLERANCE: f64 = 0.005;

/// The axes of sensor and lens may differ by this angle in radians. This leaves room for rounded numbers.
const TILT_TOLERANCE: f64 = 1e-5;

/// Why a camera could not be modelled.
#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum OpticsError {
    /// The device has no camera with this id.
    #[error("there is no camera `{camera}`")]
    UnknownCamera {
        /// The id.
        camera: String,
    },
    /// The numbers of the lens are too extreme to compute with, for example a sharp plane whose image is
    /// practically at infinity.
    #[error("camera `{camera}`: {error}")]
    Lens {
        /// Id of the camera.
        camera: String,
        /// What is wrong.
        error: etendue_optics::Error,
    },
    /// The mechanics put the sensor somewhere else than the optics.
    #[error(
        "camera `{camera}`: the optics put the sensor at [0, 0, {expected:.6}] m in the lens's frame, the \
         mechanics at [{:.6}, {:.6}, {:.6}] m; the origin of the lens's frame is the rear principal \
         point, and that of the sensor's frame lies on the optical axis",
        .found[0], .found[1], .found[2]
    )]
    SensorOutOfPlace {
        /// Id of the camera.
        camera: String,
        /// Coordinate on the optical axis in metres that follows from focal length and focus distance.
        expected: f64,
        /// Origin of the sensor's frame in the lens's frame in metres.
        found: [f64; 3],
    },
    /// The thermal response belongs to another device.
    #[error("the thermal response has no {kind} `{id}`")]
    MissingInResponse {
        /// What was looked for: `node`, `frame` or `load`.
        kind: &'static str,
        /// The id.
        id: String,
    },
    /// Two entries of a thermal response have the same id.
    #[error("the thermal response has more than one {kind} `{id}`")]
    DuplicateInResponse {
        /// What occurs twice: `node`, `frame` or `load`.
        kind: &'static str,
        /// The id.
        id: String,
    },
    /// A thermal response has an entry for a time that is not possible.
    #[error("the thermal response has the time {time} s, a time is finite and not negative")]
    InvalidTime {
        /// The time in seconds.
        time: f64,
    },
    /// The lists or matrices of a thermal response do not fit together.
    #[error("the {what} do not fit the nodes, frames and loads of the thermal response")]
    WrongSize {
        /// Name of the numbers.
        what: &'static str,
    },
    /// A number of a thermal response, a temperature or a motion is infinite or not a number.
    #[error("the {what} contain a value that is not finite")]
    NotFinite {
        /// Name of the numbers.
        what: &'static str,
    },
    /// The axes of the sensor and the lens are not parallel in the reference state.
    #[error(
        "camera `{camera}`: the axes of sensor and lens differ by {angle:.2e} rad; cameras with a tilted or rotated \
         sensor are not supported"
    )]
    TiltedSensor {
        /// Id of the camera.
        camera: String,
        /// The angle in radians.
        angle: f64,
    },
}

/// A reason to trust the drift of a camera less.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum OpticsWarning {
    /// A heat source belongs to a node that gives the lens its temperature. The glass next to it is then warmer on
    /// one side or at its edge. Such a gradient can change the focal length much more than a uniform change of
    /// temperature, and is not in the model.
    HeatedLens {
        /// Id of the camera.
        camera: String,
        /// Id of the heat source.
        source: String,
    },
}

impl fmt::Display for OpticsWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HeatedLens { camera, source } => write!(
                f,
                "camera `{camera}`: the source `{source}` heats the lens on one side or at its edge, which is not in the \
                 model"
            ),
        }
    }
}

/// A camera in the reference state, in which it was calibrated.
#[derive(Debug, Clone)]
pub struct CameraModel {
    id: String,
    pub(crate) optics: CameraOptics,
    /// Principal distance over pixel pitch.
    pub(crate) focal_length: f64,
    /// Origin of the sensor's frame in the lens's frame.
    pub(crate) sensor_in_lens: Vector3<f64>,
    /// Coordinate of the entrance pupil on the axis of the lens's frame.
    pub(crate) entrance_pupil: f64,
    pub(crate) rates: Rates,
    warnings: Vec<OpticsWarning>,
}

/// Relative changes per kelvin.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Rates {
    pub(crate) focal_length: f64,
    /// Motion of the rear principal point in the lens, over the focal length.
    pub(crate) principal_point: f64,
    pub(crate) pupil_magnification: f64,
    /// Of the part that carries the lens.
    pub(crate) mount: f64,
    pub(crate) pixel_pitch: f64,
}

impl CameraModel {
    /// The camera `camera` of a device, whose sensor has the pose `lens_se3_sensor` in the lens's frame in the
    /// reference state.
    ///
    /// The image distance follows from the focal length and the focus distance. The pose must agree with it to 5 %
    /// along the axis and to 0.5 % across it.
    ///
    /// # Errors
    ///
    /// Every [`OpticsError`].
    pub fn new(
        device: &Device,
        camera: &str,
        lens_se3_sensor: &Isometry3<f64>,
    ) -> Result<Self, OpticsError> {
        let manifest = device.manifest();
        let found = manifest.cameras.iter().find(|c| c.id == camera);
        let Some(Camera { id, sensor, lens }) = found else {
            let camera = camera.to_owned();
            return Err(OpticsError::UnknownCamera { camera });
        };
        let camera = || id.clone();
        let f = lens.focal_length.value;
        let entrance_pupil = lens.entrance_pupil.value;

        let thin =
            Lens::new(f, lens.f_number).with_pupil_magnification(lens.pupil_magnification.value);
        let thick = thin.with_principal_gap_m(entrance_pupil - thin.entrance_pupil_m);
        let object_distance = lens.focus_distance.value + thin.entrance_pupil_m;
        let image_distance = f * object_distance / (object_distance - f);
        let optics = CameraOptics::from_image_distance(
            thick,
            sensor.pixel_pitch,
            image_distance,
            [0.0, 0.0],
            sensor.principal_point,
        )
        .map_err(|error| OpticsError::Lens {
            camera: camera(),
            error,
        })?;

        let angle = lens_se3_sensor.rotation.angle();
        // Written so that NaN fails, here and below.
        let is_parallel = angle <= TILT_TOLERANCE;
        if !is_parallel {
            return Err(OpticsError::TiltedSensor {
                camera: camera(),
                angle,
            });
        }
        let sensor_in_lens = lens_se3_sensor.translation.vector;
        let error = sensor_in_lens - Vector3::new(0.0, 0.0, -image_distance);
        let in_place = error.z.abs() <= PLACE_TOLERANCE * image_distance
            && error.xy().norm() <= OFFSET_TOLERANCE * image_distance;
        if !in_place {
            return Err(OpticsError::SensorOutOfPlace {
                camera: camera(),
                expected: -image_distance,
                found: sensor_in_lens.into(),
            });
        }

        let heated = |source: &&thermo_vision_device::HeatSource| {
            lens.mean.iter().any(|entry| entry.node == source.node)
        };
        let warnings = manifest
            .thermal
            .sources
            .iter()
            .filter(heated)
            .map(|source| OpticsWarning::HeatedLens {
                camera: camera(),
                source: source.id.clone(),
            })
            .collect();
        Ok(Self {
            id: camera(),
            focal_length: optics.pixel_homography()[(0, 0)],
            optics,
            sensor_in_lens,
            entrance_pupil,
            rates: Rates {
                focal_length: lens.focal_length_slope.value,
                principal_point: lens.principal_point_slope.value,
                pupil_magnification: lens.pupil_magnification_slope.value,
                mount: expansion(carrier(manifest, &lens.frame)),
                pixel_pitch: expansion(material(manifest, &sensor.material)),
            },
            warnings,
        })
    }

    /// The id of the camera.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The optics in the reference state.
    #[must_use]
    pub fn optics(&self) -> &CameraOptics {
        &self.optics
    }

    /// The focal length of the calibration in pixels, the same for both axes: `fx` and `fy`.
    #[must_use]
    pub fn focal_length(&self) -> f64 {
        self.focal_length
    }

    /// Pose of the projection frame in the lens's frame in the reference state. The projection frame is the frame in which
    /// the camera is a pinhole: origin at the entrance pupil, axes as in the image.
    #[must_use]
    pub fn lens_se3_projection(&self) -> Isometry3<f64> {
        Translation3::new(0.0, 0.0, self.entrance_pupil).into()
    }

    /// Reasons to trust the drift less.
    #[must_use]
    pub fn warnings(&self) -> &[OpticsWarning] {
        &self.warnings
    }
}

/// The material of the part that carries a frame.
fn carrier<'m>(manifest: &'m Manifest, frame: &str) -> &'m Material {
    let frames = manifest.mechanics.iter().flat_map(|m| &m.frames);
    let frame = frames
        .into_iter()
        .find(|f| f.id == frame)
        .expect("a device refers only to frames that exist");
    let part = manifest.parts.iter().find(|part| part.id == frame.part);
    let part = part.expect("a device refers only to parts that exist");
    material(manifest, &part.material)
}

fn material<'m>(manifest: &'m Manifest, id: &str) -> &'m Material {
    let material = manifest.materials.iter().find(|m| m.id == id);
    material.expect("a device refers only to materials that exist")
}

fn expansion(material: &Material) -> f64 {
    let expansion = material.expansion.as_ref();
    expansion
        .expect("a device has the expansion where it is needed")
        .value
}
