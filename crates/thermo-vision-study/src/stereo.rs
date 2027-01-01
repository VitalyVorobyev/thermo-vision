use std::ops::{Add, Mul, Sub};

use nalgebra::{Isometry3, Point3, Quaternion, Translation3, UnitQuaternion, Vector3, Vector6};
use serde::Serialize;
use thermo_vision_device::DocumentError;
use thermo_vision_graph::ResponseError;
use thermo_vision_optics::{CameraDrift, CameraModel, OpticsError, RigModel};
use vision_calibration_core::{
    CameraModel as Projection, CameraParams, DistortionParams, FxFyCxCy, ProjectionParams,
    ScheimpflugParams, SensorParams,
};
use vision_geometry::triangulation::triangulate_point_linear;

/// The largest angle in radians and the largest relative change that count as small.
const SMALL: f64 = 0.1;

/// The size of the drift from which the linear bias is computed: an angle in radians or a relative change. Larger ones
/// add errors of higher order, smaller ones rounding: at four times the baseline, 1e-4 and 1e-6 are both worse.
const STEP: f64 = 1e-5;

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
    #[error("point {point} at {at:?} m is not in front of camera `{camera}`")]
    NotInFront {
        /// Position of the point in the list.
        point: usize,
        /// Its coordinates in metres.
        at: [f64; 3],
        /// Id of the camera.
        camera: String,
    },
    /// The two rays to a point do not meet in front of the cameras: they have practically the same direction or place, or
    /// the drift has turned them apart.
    #[error("point {point} at {at:?} m cannot be triangulated: {message}")]
    NoIntersection {
        /// Position of the point in the list.
        point: usize,
        /// Its coordinates in metres.
        at: [f64; 3],
        /// What the triangulation says.
        message: String,
    },
    /// The scenario has the wrong form or does not fit the device.
    #[error(transparent)]
    Scenario(#[from] DocumentError),
    /// The thermal response of the device cannot be computed or used.
    #[error(transparent)]
    Response(#[from] ResponseError),
    /// A camera of the device cannot be modelled.
    #[error(transparent)]
    Optics(#[from] OpticsError),
    /// A thermal response belongs to another device or to another question.
    #[error("the thermal response does not fit: {what}")]
    OtherResponse {
        /// What is different.
        what: String,
    },
    /// Another model of the device has no thermal response.
    #[error("{what}")]
    OtherModel {
        /// What the model says.
        what: String,
    },
    /// Nothing can move, since the device has no mechanics.
    #[error("the device has no frames")]
    NoFrames,
    /// The change of a single load has no result.
    #[error("load `{load}`: {error}")]
    Load {
        /// `ambient` or the id of the heat source.
        load: String,
        /// What went wrong.
        error: Box<StudyError>,
    },
    /// A warm-up needs a scenario that says what came before.
    #[error("the scenario has no `history`, so there is no warm-up")]
    NoHistory,
    /// No point of the volume lies in the images of both cameras.
    #[error("none of the {points} points of the volume lies in the images of both cameras")]
    NothingInView {
        /// Number of points of the volume.
        points: usize,
    },
}

/// The error of one measured point.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct StereoBias {
    /// Measured minus true position in metres, in the axes of the measurement frame.
    #[cfg_attr(feature = "schemars", schemars(with = "[f64; 3]"))]
    pub position: Vector3<f64>,
    /// What the pair can notice by itself: distance in pixels of the image in the second camera from the line on which the
    /// calibration expects it, given the image in the first. For parallel cameras side by side, with the second one on
    /// the right, it is the row in the second image minus the row in the first; with the second one on the left, the opposite.
    pub epipolar_error: f64,
}

impl Add for StereoBias {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            position: self.position + other.position,
            epipolar_error: self.epipolar_error + other.epipolar_error,
        }
    }
}

impl Sub for StereoBias {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        self + other * -1.0
    }
}

impl Mul<f64> for StereoBias {
    type Output = Self;

    fn mul(self, factor: f64) -> Self {
        Self {
            position: self.position * factor,
            epipolar_error: self.epipolar_error * factor,
        }
    }
}

/// A bias that is linear in the drift, and what each kind of drift contributes to it. The five parts add up to the total.
///
/// The motions are those against the measurement frame. In the frame of the first camera, they are the motion of the
/// second camera relative to the first. A camera rotates about its centre of projection, the entrance pupil.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct LinearBias<T> {
    /// All parts together.
    pub total: T,
    /// From the rotations of the cameras.
    pub rotation: T,
    /// From the translations of the cameras, for example a longer baseline.
    pub translation: T,
    /// From the changes of the focal lengths in pixels.
    pub focal_length: T,
    /// From the shifts of the principal points.
    pub principal_point: T,
    /// From the tilts of the image planes.
    pub tilt: T,
}

impl<T> LinearBias<T> {
    pub(crate) fn map<U>(self, change: impl Fn(T) -> U) -> LinearBias<U> {
        LinearBias {
            total: change(self.total),
            rotation: change(self.rotation),
            translation: change(self.translation),
            focal_length: change(self.focal_length),
            principal_point: change(self.principal_point),
            tilt: change(self.tilt),
        }
    }
}

/// How the two cameras of a pair have drifted.
#[derive(Default)]
pub(crate) struct PairDrift {
    /// Their motions against the measurement frame.
    pub(crate) motions: [Vector6<f64>; 2],
    /// Everything else. The motions in here do not count.
    pub(crate) drifts: [CameraDrift; 2],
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
        let find = |id: &str| -> Result<_, StudyError> {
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
        self.measure(&self.of_the_pair(drifts)?, &PairDrift::default(), points)
    }

    /// The error that remains if the measurement is corrected: the cameras have drifted by `drifts`, and the calibration is
    /// updated by `estimated`, the drift that someone believes. If both are equal, nothing remains; without an estimate, it is
    /// [`Self::bias`].
    ///
    /// # Errors
    ///
    /// As [`Self::bias`], for both lists of drifts.
    pub fn remaining_bias(
        &self,
        drifts: &[CameraDrift],
        estimated: &[CameraDrift],
        points: &[Point3<f64>],
    ) -> Result<Vec<StereoBias>, StudyError> {
        self.measure(
            &self.of_the_pair(drifts)?,
            &self.of_the_pair(estimated)?,
            points,
        )
    }

    /// The bias to first order: the derivative of [`Self::bias`] at zero drift, applied to `drifts`. It has a list with one
    /// entry per point for the total and for each part. Contributions of different loads add up.
    ///
    /// The difference from [`Self::bias`] grows with the square of the drift. The derivative is a central difference of the full
    /// computation; its relative error is a few times `(1e-5 Z / B)²`, for a point at the distance `Z` and a baseline `B`,
    /// plus rounding: together about 1e-8 for `Z / B` = 4.
    ///
    /// # Errors
    ///
    /// As [`Self::bias`].
    pub fn linear_bias(
        &self,
        drifts: &[CameraDrift],
        points: &[Point3<f64>],
    ) -> Result<LinearBias<Vec<StereoBias>>, StudyError> {
        let PairDrift { motions, drifts } = self.of_the_pair(drifts)?;
        // Rows 0 to 2 are the rotation, 3 to 5 the translation.
        let of_motions_without = |rows: usize| {
            let part = motions.map(|mut motion| {
                motion.fixed_rows_mut::<3>(rows).fill(0.0);
                motion
            });
            let drift = PairDrift {
                motions: part,
                ..PairDrift::default()
            };
            self.derivative(&drift, points)
        };
        let of_intrinsics = |copy: fn(&mut CameraDrift, &CameraDrift)| {
            let part = drifts.map(|drift| {
                let mut part = CameraDrift::default();
                copy(&mut part, &drift);
                part
            });
            let drift = PairDrift {
                drifts: part,
                ..PairDrift::default()
            };
            self.derivative(&drift, points)
        };
        let rotation = of_motions_without(3)?;
        let translation = of_motions_without(0)?;
        let focal_length = of_intrinsics(|part, drift| part.focal_length = drift.focal_length)?;
        let principal_point =
            of_intrinsics(|part, drift| part.principal_point = drift.principal_point)?;
        let tilt = of_intrinsics(|part, drift| part.tilt = drift.tilt)?;
        let total = (0..points.len()).map(|point| {
            rotation[point]
                + translation[point]
                + focal_length[point]
                + principal_point[point]
                + tilt[point]
        });
        Ok(LinearBias {
            total: total.collect(),
            rotation,
            translation,
            focal_length,
            principal_point,
            tilt,
        })
    }

    /// The derivative of [`Self::measure`] at zero drift, times the given drift.
    pub(crate) fn derivative(
        &self,
        PairDrift { motions, drifts }: &PairDrift,
        points: &[Point3<f64>],
    ) -> Result<Vec<StereoBias>, StudyError> {
        let baseline = self.poses[0]
            .inv_mul(&self.poses[1])
            .translation
            .vector
            .norm();
        let mut size = 0.0_f64;
        for camera in 0..2 {
            let (motion, drift) = (&motions[camera], &drifts[camera]);
            let pixels = [
                drift.focal_length,
                drift.principal_point.x,
                drift.principal_point.y,
            ];
            let angles = motion.iter().take(3).chain(drift.tilt.iter()).copied();
            let changes = pixels.map(|change| change / self.models[camera].focal_length());
            let shifts = motion.iter().skip(3).map(|shift| shift / baseline);
            for value in angles.chain(changes).chain(shifts) {
                size = size.max(value.abs());
            }
        }
        let measure = |factor: f64| {
            let drift = PairDrift {
                motions: motions.map(|motion| motion * factor),
                drifts: drifts.map(|drift| drift * factor),
            };
            self.measure(&drift, &PairDrift::default(), points)
        };
        if size == 0.0 {
            return measure(0.0);
        }
        let factor = STEP / size;
        let ways = measure(factor)?.into_iter().zip(measure(-factor)?);
        Ok(ways
            .map(|(forth, back)| (forth - back) * (size / (2.0 * STEP)))
            .collect())
    }

    /// Those of the points that lie in the images of both calibrated cameras. `image_sizes` has the width and height of each
    /// camera's image in pixels.
    pub(crate) fn in_view(
        &self,
        points: &[Point3<f64>],
        image_sizes: [[u32; 2]; 2],
    ) -> Result<Vec<Point3<f64>>, StudyError> {
        let none = CameraDrift::default();
        let calibrated = [self.projection(0, &none)?, self.projection(1, &none)?];
        let camera_se3_frame = self.poses.map(|pose| pose.inverse());
        let seen = |camera: usize, point: &Point3<f64>| {
            let pixel = calibrated[camera].project_point(&(camera_se3_frame[camera] * point));
            // The centre of the first pixel is 0, so the image begins half a pixel before.
            pixel.is_some_and(|pixel| {
                let mut axes = pixel.coords.iter().zip(image_sizes[camera]);
                axes.all(|(&at, size)| (-0.5..=f64::from(size) - 0.5).contains(&at))
            })
        };
        let both = |point: &&Point3<f64>| seen(0, point) && seen(1, point);
        Ok(points.iter().filter(both).copied().collect())
    }

    /// The bias when the cameras have `drifted` and the calibration is that for the drift `assumed`.
    fn measure(
        &self,
        drifted: &PairDrift,
        assumed: &PairDrift,
        points: &[Point3<f64>],
    ) -> Result<Vec<StereoBias>, StudyError> {
        let poses = |drift: &PairDrift| {
            [0, 1].map(|camera| (self.poses[camera] * moved(&drift.motions[camera])).inverse())
        };
        let (drifted_se3_frame, camera_se3_frame) = (poses(drifted), poses(assumed));
        let calibrated = [
            self.projection(0, &assumed.drifts[0])?,
            self.projection(1, &assumed.drifts[1])?,
        ];
        let drifted = [
            self.projection(0, &drifted.drifts[0])?,
            self.projection(1, &drifted.drifts[1])?,
        ];
        let second_se3_first = camera_se3_frame[1] * camera_se3_frame[0].inverse();

        let bias = |(index, point): (usize, &Point3<f64>)| {
            let ray =
                |projections: &[Projection; 2], poses: &[Isometry3<f64>; 2], camera: usize| {
                    projections[camera]
                        .project_point(&(poses[camera] * point))
                        .filter(|pixel| pixel.coords.iter().all(|value| value.is_finite()))
                        .map(|pixel| calibrated[camera].backproject_pixel(&pixel).direction)
                        .ok_or_else(|| StudyError::NotInFront {
                            point: index,
                            at: point.coords.into(),
                            camera: self.models[camera].id().to_owned(),
                        })
                };
            let failed = |message: String| StudyError::NoIntersection {
                point: index,
                at: point.coords.into(),
                message,
            };
            let triangulate = |rays: &[Vector3<f64>; 2]| {
                triangulate_point_linear(&camera_se3_frame, rays)
                    .map_err(|error| failed(error.to_string()))
            };
            // The point itself but for rounding, which cancels in the difference: without a drift, the error is exactly zero.
            // Without a baseline, this fails, while a drift would still give two rays that differ, and a point without a meaning.
            let calibrated_rays = [
                ray(&calibrated, &camera_se3_frame, 0)?,
                ray(&calibrated, &camera_se3_frame, 1)?,
            ];
            let true_position = triangulate(&calibrated_rays)?;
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
            let distance = |rays: &[Vector3<f64>; 2]| {
                let normal = second_se3_first
                    .translation
                    .vector
                    .cross(&(second_se3_first.rotation * rays[0]));
                rays[1].dot(&normal) / (rays[1].z * normal.xy().norm())
            };
            let distance = distance(&rays) - distance(&calibrated_rays);
            // The rays are those of the updated calibration, and so are the pixels.
            let focal_length = self.models[1].focal_length() + assumed.drifts[1].focal_length;
            Ok(StereoBias {
                position: measured - true_position,
                epipolar_error: distance * focal_length,
            })
        };
        points.iter().enumerate().map(bias).collect()
    }

    /// The motion of each camera against the measurement frame, and its drift. The drifts are small.
    pub(crate) fn of_the_pair(&self, drifts: &[CameraDrift]) -> Result<PairDrift, StudyError> {
        let [a, b] = self.cameras;
        let wrong_number = || StudyError::WrongNumberOfDrifts {
            expected: self.rig.cameras().len(),
            found: drifts.len(),
        };
        let relative = self
            .rig
            .relative_motion(drifts, a, b)
            .ok_or_else(wrong_number)?;
        let drifts = [drifts[a], drifts[b]];
        self.check_small(0, &drifts[0])?;
        self.check_small(1, &drifts[1])?;
        let motions = match self.frame {
            MeasurementFrame::Datum => drifts.map(|drift| drift.motion),
            MeasurementFrame::FirstCamera => [Vector6::zeros(), relative],
        };
        Ok(PairDrift { motions, drifts })
    }

    fn not_small(&self, camera: usize) -> StudyError {
        StudyError::DriftNotSmall {
            camera: self.models[camera].id().to_owned(),
        }
    }

    fn check_small(&self, camera: usize, drift: &CameraDrift) -> Result<(), StudyError> {
        let angles = drift.motion.iter().take(3).chain(drift.tilt.iter());
        let pixels = std::iter::once(&drift.focal_length).chain(drift.principal_point.iter());
        let focal_length = self.models[camera].focal_length();
        // Written so that NaN fails.
        let small = angles.copied().all(|angle| angle.abs() <= SMALL)
            && pixels
                .copied()
                .all(|change| change.abs() <= SMALL * focal_length)
            && drift.motion.iter().all(|value| value.is_finite());
        if small {
            Ok(())
        } else {
            Err(self.not_small(camera))
        }
    }

    /// The projection of a camera of the pair after a drift of its intrinsics.
    fn projection(&self, camera: usize, drift: &CameraDrift) -> Result<Projection, StudyError> {
        let homography = self.models[camera].optics().pixel_homography();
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
        .map_err(|_| self.not_small(camera))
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
