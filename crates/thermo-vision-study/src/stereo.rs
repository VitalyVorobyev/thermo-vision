use nalgebra::{Isometry3, Point3, Quaternion, Translation3, UnitQuaternion, Vector3, Vector6};
use thermo_vision_optics::{CameraDrift, CameraModel, RigModel};
use vision_calibration_core::{
    CameraModel as Projection, CameraParams, DistortionParams, FxFyCxCy, ProjectionParams,
    ScheimpflugParams, SensorParams,
};
use vision_geometry::triangulation::triangulate_point_linear;

/// The largest angle in radians and the largest relative change that count as small.
const SMALL: f64 = 0.1;

/// The frame in which the points are at rest while the cameras drift, and in which the user states their
/// coordinates. The bias depends on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasurementFrame {
    /// The frame against which the thermal response measures motions. A part of the device that drifts itself, such as a
    /// flange, is a possible choice.
    Datum,
    /// The projection frame of the first camera of the pair, wherever that camera is.
    FirstCamera,
}

/// Why a bias cannot be computed.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum StudyError {
    /// The rig has no camera with this id.
    #[error("there is no camera `{camera}`")]
    UnknownCamera {
        /// The id.
        camera: String,
    },
    /// Both cameras of a pair are the same.
    #[error("a stereo pair needs two cameras, not `{camera}` twice")]
    SameCamera {
        /// The id.
        camera: String,
    },
    /// The list of drifts does not have one entry for each camera of the rig.
    #[error("there are {found} drifts for the {expected} cameras of the rig")]
    WrongNumberOfDrifts {
        /// Number of cameras of the rig.
        expected: usize,
        /// Number of drifts.
        found: usize,
    },
    /// A drift is far outside of what a linear model can describe, or not finite: a rotation or tilt above 0.1 rad, or a
    /// change of the focal length or the principal point above a tenth of the focal length.
    #[error("the drift of camera `{camera}` is not finite or not small")]
    DriftNotSmall {
        /// Id of the camera.
        camera: String,
    },
    /// A point is not in front of a camera, or one of its coordinates is not finite.
    #[error("point {point} is not in front of camera `{camera}`")]
    NotInFront {
        /// Position of the point in the list.
        point: usize,
        /// Id of the camera.
        camera: String,
    },
    /// The two rays to a point do not meet in front of the cameras: they have practically the same direction or place, or
    /// the drift has turned them apart.
    #[error("point {point} cannot be triangulated: {message}")]
    NoIntersection {
        /// Position of the point in the list.
        point: usize,
        /// What the triangulation says.
        message: String,
    },
}

/// The error of one measured point.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct StereoBias {
    /// Measured minus true position in metres, in the axes of the measurement frame.
    pub position: Vector3<f64>,
    /// What the pair can notice by itself: distance in pixels of the image in the second camera from the line on which the
    /// calibration expects it, given the image in the first. For parallel cameras side by side, with the second one on
    /// the right, it is the row in the second image minus the row in the first; with the second one on the left, the opposite.
    pub epipolar_error: f64,
}

/// Two cameras of a rig that measure points together.
#[derive(Debug, Clone)]
pub struct StereoPair<'m, 'r> {
    rig: &'m RigModel<'r>,
    /// Their places in the lists of the rig.
    cameras: [usize; 2],
    models: [&'m CameraModel; 2],
    frame: MeasurementFrame,
    /// Poses `frame_se3_projection` in the reference state.
    poses: [Isometry3<f64>; 2],
}

impl<'m, 'r> StereoPair<'m, 'r> {
    /// The cameras with the ids `first` and `second`.
    ///
    /// # Errors
    ///
    /// [`StudyError::UnknownCamera`] and [`StudyError::SameCamera`].
    pub fn new(
        rig: &'m RigModel<'r>,
        first: &str,
        second: &str,
        frame: MeasurementFrame,
    ) -> Result<Self, StudyError> {
        let find = |id: &str| {
            let unknown = || StudyError::UnknownCamera {
                camera: id.to_owned(),
            };
            let mut cameras = rig.cameras().enumerate();
            let (index, model) = cameras
                .find(|(_, model)| model.id() == id)
                .ok_or_else(unknown)?;
            let pose = rig.pose(index).ok_or_else(unknown)?;
            Ok((index, model, *pose))
        };
        let (a, model_a, datum_se3_a) = find(first)?;
        let (b, model_b, datum_se3_b) = find(second)?;
        if a == b {
            return Err(StudyError::SameCamera {
                camera: first.to_owned(),
            });
        }
        let poses = match frame {
            MeasurementFrame::Datum => [datum_se3_a, datum_se3_b],
            MeasurementFrame::FirstCamera => {
                [Isometry3::identity(), datum_se3_a.inv_mul(&datum_se3_b)]
            }
        };
        Ok(Self {
            rig,
            cameras: [a, b],
            models: [model_a, model_b],
            frame,
            poses,
        })
    }

    /// The error of the measured position of each point, in the order of `points`, when the cameras have drifted and the
    /// calibration is still that of the reference state.
    ///
    /// `points` have the coordinates of the measurement frame in metres and are at rest in it. `drifts` has the drift of
    /// each camera of the rig, in the order of [`RigModel::cameras`].
    ///
    /// The images have no distortion. Whether a point lies within the images is not checked.
    ///
    /// # Errors
    ///
    /// [`StudyError::WrongNumberOfDrifts`], [`StudyError::DriftNotSmall`], [`StudyError::NotInFront`] and
    /// [`StudyError::NoIntersection`].
    pub fn bias(
        &self,
        drifts: &[CameraDrift],
        points: &[Point3<f64>],
    ) -> Result<Vec<StereoBias>, StudyError> {
        let motions = self.motions(drifts)?;
        let camera_se3_frame = self.poses.map(|pose| pose.inverse());
        let none = CameraDrift::default();
        let calibrated = [self.projection(0, &none)?, self.projection(1, &none)?];
        let drifted = [
            self.projection(0, &drifts[self.cameras[0]])?,
            self.projection(1, &drifts[self.cameras[1]])?,
        ];
        let drifted_se3_frame =
            [0, 1].map(|camera| (self.poses[camera] * moved(&motions[camera])).inverse());
        let second_se3_first = camera_se3_frame[1] * self.poses[0];

        let bias = |(index, point): (usize, &Point3<f64>)| {
            let ray =
                |projections: &[Projection; 2], poses: &[Isometry3<f64>; 2], camera: usize| {
                    projections[camera]
                        .project_point(&(poses[camera] * point))
                        .filter(|pixel| pixel.coords.iter().all(|value| value.is_finite()))
                        .map(|pixel| calibrated[camera].backproject_pixel(&pixel).direction)
                        .ok_or_else(|| StudyError::NotInFront {
                            point: index,
                            camera: self.models[camera].id().to_owned(),
                        })
                };
            let failed = |message: String| StudyError::NoIntersection {
                point: index,
                message,
            };
            let triangulate = |rays: &[Vector3<f64>; 2]| {
                triangulate_point_linear(&camera_se3_frame, rays)
                    .map_err(|error| failed(error.to_string()))
            };
            // Without a baseline, a drift would still give two rays that differ, and a point without a meaning.
            triangulate(&[
                ray(&calibrated, &camera_se3_frame, 0)?,
                ray(&calibrated, &camera_se3_frame, 1)?,
            ])?;
            let rays = [
                ray(&drifted, &drifted_se3_frame, 0)?,
                ray(&drifted, &drifted_se3_frame, 1)?,
            ];
            let measured = triangulate(&rays)?;
            let in_front = |pose: &Isometry3<f64>| (pose * measured).z > 0.0;
            if !camera_se3_frame.iter().all(in_front) {
                let message = "the rays do not meet in front of the cameras";
                return Err(failed(message.to_owned()));
            }
            // The line in the second image is where the plane through both cameras and the point cuts it.
            let normal = second_se3_first
                .translation
                .vector
                .cross(&(second_se3_first.rotation * rays[0]));
            let distance = rays[1].dot(&normal) / (rays[1].z * normal.xy().norm());
            Ok(StereoBias {
                position: measured - point,
                epipolar_error: distance * self.models[1].focal_length(),
            })
        };
        points.iter().enumerate().map(bias).collect()
    }

    /// The motion of each camera against the measurement frame.
    fn motions(&self, drifts: &[CameraDrift]) -> Result<[Vector6<f64>; 2], StudyError> {
        let [a, b] = self.cameras;
        let wrong_number = || StudyError::WrongNumberOfDrifts {
            expected: self.rig.cameras().len(),
            found: drifts.len(),
        };
        let relative = self
            .rig
            .relative_motion(drifts, a, b)
            .ok_or_else(wrong_number)?;
        Ok(match self.frame {
            MeasurementFrame::Datum => [drifts[a].motion, drifts[b].motion],
            MeasurementFrame::FirstCamera => [Vector6::zeros(), relative],
        })
    }

    /// The projection of a camera of the pair after a drift of its intrinsics.
    fn projection(&self, camera: usize, drift: &CameraDrift) -> Result<Projection, StudyError> {
        let model = self.models[camera];
        let not_small = || StudyError::DriftNotSmall {
            camera: model.id().to_owned(),
        };
        let angles = drift.motion.iter().take(3).chain(drift.tilt.iter());
        let pixels = std::iter::once(&drift.focal_length).chain(drift.principal_point.iter());
        // Written so that NaN fails.
        let small = angles.copied().all(|angle| angle.abs() <= SMALL)
            && pixels
                .copied()
                .all(|change| change.abs() <= SMALL * model.focal_length())
            && drift.motion.iter().all(|value| value.is_finite());
        if !small {
            return Err(not_small());
        }
        let homography = model.optics().pixel_homography();
        CameraParams::new(
            ProjectionParams::Pinhole,
            DistortionParams::None,
            SensorParams::Scheimpflug {
                params: ScheimpflugParams {
                    tilt_x: drift.tilt.x,
                    tilt_y: drift.tilt.y,
                },
            },
            FxFyCxCy {
                fx: homography[(0, 0)] + drift.focal_length,
                fy: homography[(1, 1)] + drift.focal_length,
                cx: homography[(0, 2)] + drift.principal_point.x,
                cy: homography[(1, 2)] + drift.principal_point.y,
            },
        )
        .build()
        .map_err(|_| not_small())
    }
}

/// The pose after a small motion from the identity. The error of the angle is a twelfth of its cube.
fn moved(motion: &Vector6<f64>) -> Isometry3<f64> {
    let half = Quaternion::new(1.0, motion[0] / 2.0, motion[1] / 2.0, motion[2] / 2.0);
    Isometry3::from_parts(
        Translation3::new(motion[3], motion[4], motion[5]),
        UnitQuaternion::new_normalize(half),
    )
}
