use nalgebra::{Isometry3, Vector6};
use serde::Serialize;
use thermo_vision_device::{Device, Pose};
use thermo_vision_graph::Prediction;
use thermo_vision_optics::{CameraDrift, RigModel};

/// A device that has settled under new loads, compared with its reference state: what stands between the loads and the error.
/// It is that of the full model.
///
/// Poses are those of the reference state and map into the datum, the frame against which motions are measured. A pose `X` has become
/// `X · exp(motion)`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct DeviceState {
    /// Id of the frame that does not move, since all motions are measured against it.
    pub datum: String,
    /// Pose of the frame in which the points are given.
    pub points_pose: Pose,
    /// The nodes of the thermal network.
    pub nodes: Vec<NodeState>,
    /// The frames of the device.
    pub frames: Vec<FrameState>,
    /// The cameras of the device, also those that do not measure.
    pub cameras: Vec<CameraState>,
}

/// The temperature of a node.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct NodeState {
    /// Its id.
    pub node: String,
    /// In the reference state, in kelvin.
    pub reference_temperature: f64,
    /// Under the new loads, in kelvin.
    pub temperature: f64,
}

/// The place of a frame.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct FrameState {
    /// Its id.
    pub frame: String,
    /// Where it was in the reference state.
    pub pose: Pose,
    /// How it has moved: `[rx, ry, rz, tx, ty, tz]` in radians and metres.
    #[cfg_attr(feature = "schemars", schemars(with = "[f64; 6]"))]
    pub motion: Vector6<f64>,
}

/// The place of a camera and its drift.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct CameraState {
    /// Its id.
    pub camera: String,
    /// Where its projection frame was in the reference state: the origin is the entrance pupil, z points to the scene.
    pub pose: Pose,
    /// Directions to the corners of the image in the reference state, in the projection frame at `z = 1`: first row and first column, first row and
    /// last column, last row and last column, last row and first column.
    pub corners: [[f64; 3]; 4],
    /// How its calibration has become wrong, with the motion of its projection frame.
    pub drift: CameraDrift,
}

impl DeviceState {
    /// `drifts` belong to `state`. `points_pose` is the pose of the frame of the points in the datum.
    pub(crate) fn new(
        device: &Device,
        rig: &RigModel<'_>,
        state: &Prediction,
        drifts: &[CameraDrift],
        points_pose: &Isometry3<f64>,
    ) -> Self {
        let response = rig.response();
        let nodes = response.node_ids.iter().zip(&state.temperatures);
        let frames = response.frame_ids.iter().zip(&state.motions);
        let cameras = rig.cameras().zip(&device.manifest().cameras);
        Self {
            datum: response.datum.clone(),
            points_pose: pose(points_pose),
            nodes: nodes
                .zip(&response.reference_temperatures)
                .map(|((node, &temperature), &reference_temperature)| NodeState {
                    node: node.clone(),
                    reference_temperature,
                    temperature,
                })
                .collect(),
            frames: frames
                .zip(&response.reference_poses)
                .map(|((frame, motion), reference)| FrameState {
                    frame: frame.clone(),
                    pose: pose(reference),
                    motion: *motion,
                })
                .collect(),
            cameras: cameras
                .zip(drifts)
                .enumerate()
                .map(|(index, ((model, camera), drift))| {
                    let homography = model.optics().pixel_homography();
                    let focal_length = model.focal_length();
                    let center = [homography[(0, 2)], homography[(1, 2)]];
                    // The centre of the first pixel is 0, so the image begins half a pixel before.
                    let corner = |far: [bool; 2]| {
                        let at = |axis: usize| {
                            let size = f64::from(camera.sensor.image_size[axis]);
                            let edge = if far[axis] { size } else { 0.0 } - 0.5;
                            (edge - center[axis]) / focal_length
                        };
                        [at(0), at(1), 1.0]
                    };
                    CameraState {
                        camera: camera.id.clone(),
                        pose: pose(rig.pose(index).expect("the rig has this camera")),
                        corners: [[false, false], [true, false], [true, true], [false, true]]
                            .map(corner),
                        drift: *drift,
                    }
                })
                .collect(),
        }
    }
}

fn pose(pose: &Isometry3<f64>) -> Pose {
    Pose {
        rotation: pose.rotation.coords.into(),
        translation: pose.translation.vector.into(),
    }
}
