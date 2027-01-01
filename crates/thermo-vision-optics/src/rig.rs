use nalgebra::{Isometry3, Vector6};
use thermo_vision_device::{AMBIENT, Device, WeightedNode};
use thermo_vision_graph::{Influence, ThermalResponse};

use crate::drift::parts;
use crate::{CameraChange, CameraDrift, CameraModel, OpticsError};

/// The drift of all cameras per unit change of each load. Multiply it with *changes* of the loads since the reference
/// state and add up, as with the [`ThermalResponse`] it comes from.
///
/// Drifts are listed by load and then by camera: `steady[load][camera]`.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct RigDrift {
    /// Ids of the loads: `ambient`, per kelvin, then the heat sources, per watt.
    pub load_ids: Vec<String>,
    /// Ids of the cameras.
    pub camera_ids: Vec<String>,
    /// Drift when all temperatures have settled.
    pub steady: Vec<Vec<CameraDrift>>,
    /// Drift at some times in seconds after a load has changed at once and then stays constant.
    pub after: Vec<(f64, Vec<Vec<CameraDrift>>)>,
}

/// All cameras of a device in the reference state, with the thermal response of the device.
#[derive(Debug, Clone)]
pub struct RigModel<'r> {
    response: &'r ThermalResponse,
    cameras: Vec<PlacedCamera>,
}

/// A camera and where to find its numbers in the lists of a response.
#[derive(Debug, Clone)]
struct PlacedCamera {
    model: CameraModel,
    datum_se3_projection: Isometry3<f64>,
    lens: Place,
    sensor: Place,
}

#[derive(Debug, Clone)]
struct Place {
    frame: usize,
    /// Nodes and their shares, which add up to 1.
    mean: Vec<(usize, f64)>,
}

impl<'r> RigModel<'r> {
    /// The cameras of a device, placed as in the reference state of its thermal response.
    ///
    /// The response must be that of the device. Nodes, frames and loads are found by their ids, in any order. A response of
    /// a device with the same ids and other numbers cannot always be told apart.
    ///
    /// # Errors
    ///
    /// [`OpticsError::MissingInResponse`] if the response lacks a node or frame of a camera, the ambient or a heat source of
    /// the device; [`OpticsError::DuplicateInResponse`], [`OpticsError::WrongSize`], [`OpticsError::NotFinite`] and
    /// [`OpticsError::InvalidTime`] if it is not consistent; and those of [`CameraModel::new`].
    pub fn new(device: &Device, response: &'r ThermalResponse) -> Result<Self, OpticsError> {
        check(response)?;
        let sources = device.manifest().thermal.sources.iter();
        for load in std::iter::once(AMBIENT).chain(sources.map(|source| source.id.as_str())) {
            position("load", &response.load_ids, load)?;
        }
        let place = |frame: &str, mean: &[WeightedNode]| -> Result<Place, OpticsError> {
            let total: f64 = mean.iter().map(|entry| entry.weight).sum();
            let share = |entry: &WeightedNode| {
                let node = position("node", &response.node_ids, &entry.node)?;
                Ok((node, entry.weight / total))
            };
            Ok(Place {
                frame: position("frame", &response.frame_ids, frame)?,
                mean: mean.iter().map(share).collect::<Result<_, _>>()?,
            })
        };
        let cameras = device.manifest().cameras.iter().map(|camera| {
            let lens = place(&camera.lens.frame, &camera.lens.mean)?;
            let sensor = place(&camera.sensor.frame, &camera.sensor.mean)?;
            let datum_se3_lens = &response.reference_poses[lens.frame];
            let datum_se3_sensor = &response.reference_poses[sensor.frame];
            let model = CameraModel::new(
                device,
                &camera.id,
                &datum_se3_lens.inv_mul(datum_se3_sensor),
            )?;
            Ok(PlacedCamera {
                datum_se3_projection: datum_se3_lens * model.lens_se3_projection(),
                model,
                lens,
                sensor,
            })
        });
        Ok(Self {
            response,
            cameras: cameras.collect::<Result<_, _>>()?,
        })
    }

    /// The thermal response from which it was made.
    pub fn response(&self) -> &'r ThermalResponse {
        self.response
    }

    /// The cameras, in the order of the manifest.
    pub fn cameras(&self) -> impl ExactSizeIterator<Item = &CameraModel> {
        self.cameras.iter().map(|camera| &camera.model)
    }

    /// The drift of each camera for given changes of all temperatures in kelvin and motions of all frames relative to the
    /// same datum. They may come from the full model. Their order is that of `node_ids` and `frame_ids` in the response,
    /// which need not be the order in the manifest. Numbers in another order are not noticed.
    ///
    /// # Errors
    ///
    /// [`OpticsError::WrongSize`] and [`OpticsError::NotFinite`].
    pub fn drift(
        &self,
        temperature_changes: &[f64],
        motions: &[Vector6<f64>],
    ) -> Result<Vec<CameraDrift>, OpticsError> {
        for (what, found, expected) in [
            (
                "temperature changes",
                temperature_changes.len(),
                self.response.node_ids.len(),
            ),
            ("motions", motions.len(), self.response.frame_ids.len()),
        ] {
            if found != expected {
                return Err(OpticsError::WrongSize { what });
            }
        }
        let numbers = motions.iter().flatten().chain(temperature_changes);
        if !numbers.copied().all(f64::is_finite) {
            let what = "temperature changes or motions";
            return Err(OpticsError::NotFinite { what });
        }
        Ok(self.change(temperature_changes, motions))
    }

    /// As [`Self::drift`], for numbers that have been checked.
    fn change(&self, temperature_changes: &[f64], motions: &[Vector6<f64>]) -> Vec<CameraDrift> {
        let mean = |place: &Place| {
            let shares = place.mean.iter();
            shares
                .map(|&(node, share)| share * temperature_changes[node])
                .sum()
        };
        let drift = |camera: &PlacedCamera| {
            camera.model.drift(&CameraChange {
                sensor_motion: motions[camera.sensor.frame],
                lens_motion: motions[camera.lens.frame],
                sensor_temperature: mean(&camera.sensor),
                lens_temperature: mean(&camera.lens),
            })
        };
        self.cameras.iter().map(drift).collect()
    }

    /// The drift of each camera per unit change of each load.
    #[must_use]
    pub fn drift_per_load(&self) -> RigDrift {
        let response = self.response;
        let per_load = |influence: &Influence| -> Vec<Vec<CameraDrift>> {
            let of_load = |load: usize| {
                let temperatures: Vec<f64> = influence
                    .temperatures
                    .column(load)
                    .iter()
                    .copied()
                    .collect();
                let column = influence.motions.column(load);
                let motions: Vec<Vector6<f64>> = (0..response.frame_ids.len())
                    .map(|frame| column.fixed_rows::<6>(6 * frame).into_owned())
                    .collect();
                self.change(&temperatures, &motions)
            };
            (0..response.load_ids.len()).map(of_load).collect()
        };
        let after = response.after.iter();
        RigDrift {
            load_ids: response.load_ids.clone(),
            camera_ids: self
                .cameras()
                .map(|camera| camera.id().to_owned())
                .collect(),
            steady: per_load(&response.steady),
            after: after
                .map(|(time, influence)| (*time, per_load(influence)))
                .collect(),
        }
    }

    /// Pose `datum_se3_projection` of the projection frame of a camera in the reference state. The camera is given by its
    /// position in [`Self::cameras`]; `None` if there is no such camera.
    #[must_use]
    pub fn pose(&self, camera: usize) -> Option<&Isometry3<f64>> {
        let camera = self.cameras.get(camera)?;
        Some(&camera.datum_se3_projection)
    }

    /// Pose of the projection frame of camera `b` in that of camera `a` in the reference state: what a stereo
    /// calibration finds. Cameras are given by their position in [`Self::cameras`]; `None` if there is no such camera.
    #[must_use]
    pub fn relative_pose(&self, a: usize, b: usize) -> Option<Isometry3<f64>> {
        let [a, b] = [self.cameras.get(a)?, self.cameras.get(b)?];
        Some(a.datum_se3_projection.inv_mul(&b.datum_se3_projection))
    }

    /// Small motion `[rx, ry, rz, tx, ty, tz]` of the projection frame of camera `b` as seen from camera `a`, in the axes of
    /// camera b: [`Self::relative_pose`] `X` becomes `X · exp(motion)`. It does not depend on the datum. `drifts` has the
    /// drift of each camera, in the order of [`Self::cameras`]; `None` if it has another length or there is no such camera.
    #[must_use]
    pub fn relative_motion(
        &self,
        drifts: &[CameraDrift],
        a: usize,
        b: usize,
    ) -> Option<Vector6<f64>> {
        if drifts.len() != self.cameras.len() {
            return None;
        }
        let b_se3_a = self.relative_pose(b, a)?;
        let [rotation, translation] = parts(&drifts.get(a)?.motion);
        let rotation = b_se3_a.rotation * rotation;
        let translation =
            b_se3_a.rotation * translation + b_se3_a.translation.vector.cross(&rotation);
        let mut motion = drifts.get(b)?.motion;
        for axis in 0..3 {
            motion[axis] -= rotation[axis];
            motion[3 + axis] -= translation[axis];
        }
        Some(motion)
    }
}

/// The parts of a response fit together, are numbers, and no id occurs twice.
fn check(response: &ThermalResponse) -> Result<(), OpticsError> {
    let (nodes, frames) = (response.node_ids.len(), response.frame_ids.len());
    let loads = response.load_ids.len();
    for (kind, ids) in [
        ("node", &response.node_ids),
        ("frame", &response.frame_ids),
        ("load", &response.load_ids),
    ] {
        for (index, id) in ids.iter().enumerate() {
            if ids[..index].contains(id) {
                let id = id.clone();
                return Err(OpticsError::DuplicateInResponse { kind, id });
            }
        }
    }
    for &(time, _) in &response.after {
        if !(time.is_finite() && time >= 0.0) {
            return Err(OpticsError::InvalidTime { time });
        }
    }
    for (what, found, expected) in [
        (
            "reference temperatures",
            response.reference_temperatures.len(),
            nodes,
        ),
        (
            "reference powers",
            response.reference_loads.source_powers.len() + 1,
            loads,
        ),
    ] {
        if found != expected {
            return Err(OpticsError::WrongSize { what });
        }
    }
    if response.reference_poses.len() != frames {
        let what = "reference poses";
        return Err(OpticsError::WrongSize { what });
    }
    let finite = |pose: &Isometry3<f64>| {
        let numbers = pose
            .translation
            .vector
            .iter()
            .chain(pose.rotation.coords.iter());
        numbers.copied().all(f64::is_finite)
    };
    if !response.reference_poses.iter().all(finite) {
        let what = "reference poses";
        return Err(OpticsError::NotFinite { what });
    }
    let after = response.after.iter().map(|(_, influence)| influence);
    for influence in std::iter::once(&response.steady).chain(after) {
        for (what, matrix, rows) in [
            ("temperatures", &influence.temperatures, nodes),
            ("motions", &influence.motions, 6 * frames),
        ] {
            if matrix.shape() != (rows, loads) {
                return Err(OpticsError::WrongSize { what });
            }
            if !matrix.iter().copied().all(f64::is_finite) {
                return Err(OpticsError::NotFinite { what });
            }
        }
    }
    Ok(())
}

fn position(kind: &'static str, ids: &[String], id: &str) -> Result<usize, OpticsError> {
    ids.iter()
        .position(|known| known == id)
        .ok_or_else(|| OpticsError::MissingInResponse {
            kind,
            id: id.to_owned(),
        })
}
