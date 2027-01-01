use nalgebra::{Isometry3, Point3, Vector6};
use thermo_vision_device::{AMBIENT, Camera, Device};
use thermo_vision_graph::{LinearModel, Loads, ThermalResponse};
use thermo_vision_optics::{CameraDrift, OpticsWarning, RigModel};

use crate::{MeasurementFrame, Scenario, ScenarioFrame, StereoPair, StudyError};

/// A scenario that has been checked, with the elements of the device that it names.
pub(crate) struct Question<'a> {
    scenario: &'a Scenario,
    cameras: [&'a Camera; 2],
    frame: MeasurementFrame,
    datum: &'a str,
}

impl<'a> Question<'a> {
    pub(crate) fn new(device: &'a Device, scenario: &'a Scenario) -> Result<Self, StudyError> {
        scenario.check(device)?;
        let camera = |id: &str| {
            let mut cameras = device.manifest().cameras.iter();
            let camera = cameras.find(|camera| camera.id == id);
            camera.ok_or_else(|| StudyError::UnknownCamera {
                camera: id.to_owned(),
            })
        };
        let cameras = [
            camera(&scenario.cameras.first)?,
            camera(&scenario.cameras.second)?,
        ];
        let (frame, datum) = match &scenario.frame {
            // The result does not depend on the datum.
            ScenarioFrame::FirstCamera {} => {
                (MeasurementFrame::FirstCamera, &cameras[0].lens.frame)
            }
            ScenarioFrame::Device { frame } => (MeasurementFrame::Datum, frame),
        };
        Ok(Self {
            scenario,
            cameras,
            frame,
            datum,
        })
    }

    /// A response of another model must belong to this question.
    pub(crate) fn check_response(
        &self,
        device: &Device,
        response: &ThermalResponse,
    ) -> Result<(), StudyError> {
        let other = |what: String| Err(StudyError::OtherResponse { what });
        if response.datum != self.datum {
            let (found, needed) = (&response.datum, self.datum);
            return other(format!(
                "its motions are measured against `{found}`, not against `{needed}`"
            ));
        }
        let sources = device.manifest().thermal.sources.iter();
        let sources = sources.map(|source| source.id.as_str());
        if !std::iter::once(AMBIENT)
            .chain(sources)
            .eq(response.load_ids.iter().map(String::as_str))
        {
            return other("its loads are not those of the device in their order".to_owned());
        }
        if response.reference_loads != Loads::reference(device) {
            return other("its reference loads are not those of the device".to_owned());
        }
        Ok(())
    }

    /// The frame against which motions are measured.
    pub(crate) fn datum(&self) -> &'a str {
        self.datum
    }

    pub(crate) fn model(&self, device: &'a Device) -> Result<LinearModel<'a>, StudyError> {
        Ok(LinearModel::new(device, self.datum, &[])?)
    }

    pub(crate) fn pair<'m, 'r>(
        &self,
        rig: &'m RigModel<'r>,
    ) -> Result<StereoPair<'m, 'r>, StudyError> {
        let [first, second] = self.cameras.map(|camera| camera.id.as_str());
        StereoPair::new(rig, first, second, self.frame)
    }

    /// The points of the volume that both calibrated cameras see, and the number of the others.
    pub(crate) fn points(
        &self,
        pair: &StereoPair<'_, '_>,
    ) -> Result<(Vec<Point3<f64>>, usize), StudyError> {
        let grid = self.scenario.volume.grid();
        let image_sizes = self.cameras.map(|camera| camera.sensor.image_size);
        let points = pair.in_view(&grid, image_sizes)?;
        if points.is_empty() {
            let points = grid.len();
            return Err(StudyError::NothingInView { points });
        }
        let unseen = grid.len() - points.len();
        Ok((points, unseen))
    }

    /// Pose of the frame of the points in the datum, in the reference state.
    pub(crate) fn points_pose(&self, rig: &RigModel<'_>) -> Isometry3<f64> {
        match &self.frame {
            MeasurementFrame::Datum => Isometry3::identity(),
            MeasurementFrame::FirstCamera => {
                let mut cameras = rig.cameras();
                let index = cameras.position(|camera| camera.id() == self.cameras[0].id);
                let pose = index.and_then(|index| rig.pose(index));
                *pose.expect("the rig has the cameras of the scenario")
            }
        }
    }

    /// Reasons to trust the drift of the two cameras less.
    pub(crate) fn optical_warnings(&self, rig: &RigModel<'_>) -> Vec<OpticsWarning> {
        rig.cameras()
            .filter(|camera| self.cameras.iter().any(|known| known.id == camera.id()))
            .flat_map(|camera| camera.warnings())
            .cloned()
            .collect()
    }
}

/// The drift of all cameras for absolute temperatures, and motions since the reference state.
pub(crate) fn drift(
    rig: &RigModel<'_>,
    temperatures: &[f64],
    motions: &[Vector6<f64>],
) -> Result<Vec<CameraDrift>, StudyError> {
    let reference = &rig.response().reference_temperatures;
    let changes = temperatures.iter().zip(reference);
    let changes: Vec<f64> = changes.map(|(now, then)| now - then).collect();
    Ok(rig.drift(&changes, motions)?)
}
