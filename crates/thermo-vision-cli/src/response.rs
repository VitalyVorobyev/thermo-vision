use nalgebra::Vector6;
use serde::Serialize;
use thermo_vision_device::{AMBIENT, Device};
use thermo_vision_graph::{Influence, LinearModel, ThermalResponse, Warning};
use thermo_vision_optics::{CameraDrift, OpticsWarning, RigModel};

use crate::Result;

/// The response of a device per load, by name. Numbers are in SI units, with the focal length and the principal point in
/// pixels.
#[derive(Serialize)]
pub(crate) struct Response {
    pub(crate) datum: String,
    pub(crate) reference_temperatures: Vec<Temperature>,
    pub(crate) states: Vec<State>,
    pub(crate) released_joints: Vec<String>,
    pub(crate) thermal_warnings: Vec<Warning>,
    pub(crate) optical_warnings: Vec<OpticsWarning>,
}

#[derive(Serialize)]
pub(crate) struct Temperature {
    pub(crate) node: String,
    pub(crate) temperature: f64,
}

#[derive(Serialize)]
pub(crate) struct TemperatureChange {
    pub(crate) node: String,
    pub(crate) change: f64,
}

/// The response at one time after a sudden change, or settled.
#[derive(Serialize)]
pub(crate) struct State {
    /// Seconds. `None` is the settled state.
    pub(crate) time: Option<f64>,
    pub(crate) loads: Vec<Load>,
}

#[derive(Serialize)]
pub(crate) struct Load {
    pub(crate) load: String,
    /// The unit of the load, by which all changes are divided: `K` for the ambient, `W` for a heat source.
    pub(crate) per: &'static str,
    pub(crate) temperature_changes: Vec<TemperatureChange>,
    pub(crate) frames: Vec<Frame>,
    pub(crate) cameras: Vec<Camera>,
}

#[derive(Serialize)]
pub(crate) struct Frame {
    pub(crate) frame: String,
    /// `[rx, ry, rz, tx, ty, tz]` against the datum.
    pub(crate) motion: Vector6<f64>,
}

#[derive(Serialize)]
pub(crate) struct Camera {
    pub(crate) camera: String,
    /// Relative change of `fx` and `fy`.
    pub(crate) relative_focal_length: f64,
    pub(crate) drift: CameraDrift,
}

impl Response {
    pub(crate) fn new(device: &Device, datum: Option<&str>, times: &[f64]) -> Result<Self> {
        let mechanics = device.manifest().mechanics.as_ref();
        let base = mechanics.map(|mechanics| mechanics.base.as_str());
        let datum = datum.or(base).ok_or("the device has no frames")?;
        let model = LinearModel::new(device, datum, times)?;
        let response = model.response();
        let rig = RigModel::new(device, response)?;
        let drift = rig.drift_per_load();
        let settled = (None, &response.steady, &drift.steady);
        let after = response.after.iter().zip(&drift.after);
        let after = after.map(|((time, influence), (_, drifts))| (Some(*time), influence, drifts));
        let states = std::iter::once(settled).chain(after);
        let nodes = response.node_ids.iter();
        Ok(Self {
            datum: response.datum.clone(),
            reference_temperatures: nodes
                .zip(&response.reference_temperatures)
                .map(|(node, &temperature)| Temperature {
                    node: node.clone(),
                    temperature,
                })
                .collect(),
            states: states
                .map(|(time, influence, drifts)| State {
                    time,
                    loads: loads(response, &rig, influence, drifts),
                })
                .collect(),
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
) -> Vec<Load> {
    let per_load = response.load_ids.iter().zip(drifts).enumerate();
    per_load
        .map(|(column, (load, drifts))| {
            let motions = influence.motions.column(column);
            let frames = response.frame_ids.iter().enumerate();
            let nodes = response.node_ids.iter();
            Load {
                load: load.clone(),
                per: if load == AMBIENT { "K" } else { "W" },
                temperature_changes: nodes
                    .zip(&influence.temperatures.column(column))
                    .map(|(node, &change)| TemperatureChange {
                        node: node.clone(),
                        change,
                    })
                    .collect(),
                frames: frames
                    .map(|(frame, id)| Frame {
                        frame: id.clone(),
                        motion: motions.fixed_rows::<6>(6 * frame).into_owned(),
                    })
                    .collect(),
                cameras: rig
                    .cameras()
                    .zip(drifts)
                    .map(|(camera, drift)| Camera {
                        camera: camera.id().to_owned(),
                        relative_focal_length: drift.focal_length / camera.focal_length(),
                        drift: *drift,
                    })
                    .collect(),
            }
        })
        .collect()
}
