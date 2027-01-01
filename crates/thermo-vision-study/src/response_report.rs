use nalgebra::Vector6;
use serde::Serialize;
use thermo_vision_device::{AMBIENT, Device};
use thermo_vision_graph::{Influence, LinearModel, ThermalResponse, Warning};
use thermo_vision_optics::{CameraDrift, OpticsWarning, RigModel};

use crate::assumed::{Moment, assumed_inputs};
use crate::{AssumedInput, StudyError};

/// The response of a device per load with the name of every number, to be read by people and other programs. A [`RigModel`] has the same for
/// calculations. Numbers are in SI units, with the focal length and the principal point in pixels.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct ResponseReport {
    /// The frame against which the motions are measured.
    pub datum: String,
    /// Of every node, in the reference state.
    pub reference_temperatures: Vec<NodeTemperature>,
    /// Settled, and then at each time that was asked for.
    pub states: Vec<ResponseState>,
    /// The assumed values of the manifest on which this can depend. A few may have no effect here, none is missing.
    pub assumed: Vec<AssumedInput>,
    /// Ids of the joints that carry no load by assumption.
    pub released_joints: Vec<String>,
    /// Where the thermal model is weak.
    pub thermal_warnings: Vec<Warning>,
    /// Where the model of a camera is weak.
    pub optical_warnings: Vec<OpticsWarning>,
}

/// The temperature of a node.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct NodeTemperature {
    /// Id of the node.
    pub node: String,
    /// In kelvin.
    pub temperature: f64,
}

/// How much warmer a node gets per unit of a load.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct NodeChange {
    /// Id of the node.
    pub node: String,
    /// In kelvin per unit of the load.
    pub change: f64,
}

/// The response at one time after a sudden change, or settled.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct ResponseState {
    /// Seconds after the change. `None` is the settled state.
    pub time: Option<f64>,
    /// The ambient, then each heat source.
    pub loads: Vec<LoadResponse>,
}

/// What one unit of a load does.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct LoadResponse {
    /// `ambient` or the id of a heat source.
    pub load: String,
    /// The unit of the load, by which all changes are divided: `K` for the ambient, `W` for a heat source.
    pub per: &'static str,
    /// Of every node.
    pub temperature_changes: Vec<NodeChange>,
    /// Of every frame.
    pub frames: Vec<FrameMotion>,
    /// Of every camera.
    pub cameras: Vec<CameraChange>,
}

/// The motion of a frame.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct FrameMotion {
    /// Id of the frame.
    pub frame: String,
    /// `[rx, ry, rz, tx, ty, tz]` against the datum.
    #[cfg_attr(feature = "schemars", schemars(with = "[f64; 6]"))]
    pub motion: Vector6<f64>,
}

/// The drift of a camera.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct CameraChange {
    /// Id of the camera.
    pub camera: String,
    /// Relative change of `fx` and `fy`.
    pub relative_focal_length: f64,
    /// The whole drift.
    pub drift: CameraDrift,
}

impl ResponseReport {
    /// Against the frame `datum`, or the base of the device if there is none, settled and at these `times` in seconds after a sudden change.
    ///
    /// # Errors
    ///
    /// [`StudyError::NoFrames`], [`StudyError::Response`] and [`StudyError::Optics`].
    pub fn new(device: &Device, datum: Option<&str>, times: &[f64]) -> Result<Self, StudyError> {
        let mechanics = device.manifest().mechanics.as_ref();
        let base = mechanics.map(|mechanics| mechanics.base.as_str());
        let datum = datum.or(base).ok_or(StudyError::NoFrames)?;
        Self::of_response(device, LinearModel::new(device, datum, times)?.response())
    }

    /// The same for a response that comes from another model of the device, such as finite elements.
    ///
    /// # Errors
    ///
    /// [`StudyError::Optics`], also if the response lacks a node or a frame that a camera needs.
    pub fn of_response(device: &Device, response: &ThermalResponse) -> Result<Self, StudyError> {
        let rig = RigModel::new(device, response)?;
        let drift = rig.drift_per_load();
        let settled = (None, &response.steady, &drift.steady);
        let after = response.after.iter().zip(&drift.after);
        let after = after.map(|((time, influence), (_, drifts))| (Some(*time), influence, drifts));
        let states = std::iter::once(settled).chain(after);
        let nodes = response.node_ids.iter();
        let moment = if response.after.is_empty() {
            Moment::Settled
        } else {
            Moment::OverTime
        };
        Ok(Self {
            datum: response.datum.clone(),
            reference_temperatures: nodes
                .zip(&response.reference_temperatures)
                .map(|(node, &temperature)| NodeTemperature {
                    node: node.clone(),
                    temperature,
                })
                .collect(),
            states: states
                .map(|(time, influence, drifts)| ResponseState {
                    time,
                    loads: loads(response, &rig, influence, drifts),
                })
                .collect(),
            assumed: assumed_inputs(device, moment),
            released_joints: response.released_joints.clone(),
            thermal_warnings: response.warnings.clone(),
            optical_warnings: rig
                .cameras()
                .flat_map(|camera| camera.warnings())
                .cloned()
                .collect(),
        })
    }
}

fn loads(
    response: &ThermalResponse,
    rig: &RigModel<'_>,
    influence: &Influence,
    drifts: &[Vec<CameraDrift>],
) -> Vec<LoadResponse> {
    let per_load = response.load_ids.iter().zip(drifts).enumerate();
    per_load
        .map(|(column, (load, drifts))| {
            let motions = influence.motions.column(column);
            let frames = response.frame_ids.iter().enumerate();
            let nodes = response.node_ids.iter();
            LoadResponse {
                load: load.clone(),
                per: if load == AMBIENT { "K" } else { "W" },
                temperature_changes: nodes
                    .zip(&influence.temperatures.column(column))
                    .map(|(node, &change)| NodeChange {
                        node: node.clone(),
                        change,
                    })
                    .collect(),
                frames: frames
                    .map(|(frame, id)| FrameMotion {
                        frame: id.clone(),
                        motion: motions.fixed_rows::<6>(6 * frame).into_owned(),
                    })
                    .collect(),
                cameras: rig
                    .cameras()
                    .zip(drifts)
                    .map(|(camera, drift)| CameraChange {
                        camera: camera.id().to_owned(),
                        relative_focal_length: drift.focal_length / camera.focal_length(),
                        drift: *drift,
                    })
                    .collect(),
            }
        })
        .collect()
}
