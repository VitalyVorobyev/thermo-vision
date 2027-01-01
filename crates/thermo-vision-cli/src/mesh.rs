//! The device on a mesh.

use std::fmt::Display;
use std::io::{self, IsTerminal, Write};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::Instant;

use clap::Args;
use serde::Serialize;
use thermo_fem::mesh::Mesh;
use thermo_vision_device::Device;
use thermo_vision_fem::{MeshContents, MeshMap, MeshReport, MeshedDevice, MeshedModel};
use thermo_vision_graph::{Prediction, ThermalResponse};
use thermo_vision_optics::OpticsError;
use thermo_vision_study::{Budget, Scenario, StudyError, WarmUp};

use crate::{Result, in_file, read};

/// Compute the device with finite elements on a mesh. It may then be held in several places.
#[derive(Args)]
pub(crate) struct MeshFiles {
    /// Mesh of Gmsh (.msh) with quadratic tetrahedra, in metres: computes the device with finite elements
    #[arg(long, value_name = "MSH", requires = "mesh_map")]
    mesh: Option<PathBuf>,
    /// Where the elements of the device are in the mesh (JSON)
    #[arg(long, value_name = "JSON", requires = "mesh")]
    mesh_map: Option<PathBuf>,
}

/// Memory in bytes that all devices computed at the same time may take together.
const MEMORY: usize = 4_000_000_000;

/// A mesh and its map. Both have been read, but not compared with a device.
pub(crate) struct OnMesh {
    mesh: Mesh,
    map: MeshMap,
    /// The two files, for errors.
    files: String,
}

/// A device that has been computed for a scenario.
pub(crate) struct Computed {
    pub(crate) response: ThermalResponse,
    pub(crate) full: Prediction,
    report: MeshReport,
    /// Estimate of the memory in bytes that it took.
    memory: usize,
}

/// How many devices can be computed at the same time if each takes so many bytes: one per processor, as long as the memory suffices.
fn devices_at_once(memory: usize) -> NonZeroUsize {
    let processors = thread::available_parallelism().unwrap_or(NonZeroUsize::MIN);
    let fitting = NonZeroUsize::new(MEMORY / memory.max(1));
    processors.min(fitting.unwrap_or(NonZeroUsize::MIN))
}

/// A result with what the mesh is like, if there was one.
#[derive(Serialize)]
pub(crate) struct WithMesh<T> {
    #[serde(flatten)]
    pub(crate) result: T,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mesh: Option<MeshReport>,
}

impl MeshFiles {
    pub(crate) fn read(&self) -> Result<Option<OnMesh>> {
        let (Some(mesh), Some(map)) = (&self.mesh, &self.mesh_map) else {
            return Ok(None);
        };
        Ok(Some(OnMesh {
            files: format!("{} on {}", map.display(), mesh.display()),
            map: in_file(map, MeshMap::from_json(&read(map)?))?,
            mesh: in_file(mesh, thermo_fem_io::read_msh(mesh))?,
        }))
    }
}

/// What is in a mesh, before there is a map for it.
pub(crate) fn contents(path: &Path) -> Result<MeshContents> {
    let mesh = in_file(path, thermo_fem_io::read_msh(path))?;
    in_file(path, MeshContents::new(&mesh))
}

impl OnMesh {
    /// The frame for motions if none was asked for: the base of the device, or the first frame that has a place in the mesh.
    pub(crate) fn datum<'a>(&'a self, device: &'a Device) -> Result<&'a str> {
        let placed = |id: &str| self.map.frames.iter().any(|entry| entry.frame == id);
        let mechanics = device.manifest().mechanics.as_ref();
        let base = mechanics.map(|mechanics| mechanics.base.as_str());
        let first = self.map.frames.first().map(|entry| entry.frame.as_str());
        base.filter(|base| placed(base))
            .or(first)
            .ok_or_else(|| format!("{}: no frame has a place in the mesh", self.files).into())
    }

    /// The response of a device. An error names the files.
    pub(crate) fn response(
        &self,
        device: &Device,
        datum: &str,
    ) -> Result<(ThermalResponse, MeshReport)> {
        let found = MeshedDevice::new(device, &self.map, &self.mesh).and_then(|meshed| {
            let model = MeshedModel::new(&meshed, datum)?;
            Ok((
                model.response().clone(),
                MeshReport::new(&meshed, &model, None),
            ))
        });
        found.map_err(|error| format!("{}: {error}", self.files).into())
    }

    /// The response and the state under the loads of a scenario, against the frame that it needs.
    pub(crate) fn state(
        &self,
        device: &Device,
        scenario: &Scenario,
    ) -> std::result::Result<Computed, StudyError> {
        let (datum, loads) = (scenario.datum(device)?, scenario.loads_of(device)?);
        let found = MeshedDevice::new(device, &self.map, &self.mesh).and_then(|meshed| {
            let model = MeshedModel::new(&meshed, datum)?;
            let state = model.full(&loads)?;
            let report = MeshReport::new(&meshed, &model, Some(&state));
            Ok(Computed {
                response: model.response().clone(),
                full: state.prediction,
                report,
                memory: model.memory(),
            })
        });
        found.map_err(|error| self.other_model(&error))
    }

    /// The budget of a scenario, without an interval, and how many more devices can be computed at the same time.
    pub(crate) fn budget(
        &self,
        device: &Device,
        scenario: &Scenario,
    ) -> std::result::Result<(Budget, MeshReport, NonZeroUsize), StudyError> {
        let found = self.state(device, scenario)?;
        let budget = Budget::of_response(device, scenario, &found.response, &found.full);
        let budget = budget.map_err(|error| self.left_out(error))?;
        Ok((budget, found.report, devices_at_once(found.memory)))
    }

    /// Whether the device can follow the history of a scenario. Without any time to look at, only the start is computed.
    pub(crate) fn check_history(
        &self,
        device: &Device,
        scenario: &Scenario,
    ) -> std::result::Result<(), StudyError> {
        let (datum, history) = (scenario.datum(device)?, scenario.history_of(device)?);
        let found = MeshedDevice::new(device, &self.map, &self.mesh)
            .and_then(|meshed| MeshedModel::new(&meshed, datum)?.full_over_time(&history, &[]));
        found.map(|_| ()).map_err(|error| self.other_model(&error))
    }

    /// The error over the history of a scenario.
    pub(crate) fn warm_up(
        &self,
        device: &Device,
        scenario: &Scenario,
    ) -> std::result::Result<(WarmUp, MeshReport), StudyError> {
        let (datum, history) = (scenario.datum(device)?, scenario.history_of(device)?);
        let loads = scenario.loads_of(device)?;
        let times = scenario.history.as_ref().map(|history| &*history.times);
        let found = MeshedDevice::new(device, &self.map, &self.mesh).and_then(|meshed| {
            let model = MeshedModel::new(&meshed, datum)?;
            let settled = model.full(&loads)?;
            let course = model.full_over_time(&history, times.unwrap_or_default())?;
            let report = MeshReport::new(&meshed, &model, Some(&settled));
            Ok((model.response().clone(), settled.prediction, course, report))
        });
        let (response, settled, course, report) =
            found.map_err(|error| self.other_model(&error))?;
        let warm_up = WarmUp::of_course(device, scenario, &response, settled, course);
        Ok((warm_up.map_err(|error| self.left_out(error))?, report))
    }

    fn other_model(&self, error: &impl Display) -> StudyError {
        StudyError::OtherModel {
            what: format!("{}: {error}", self.files),
        }
    }

    /// An error that names the files if the map has left out what the optics need.
    fn left_out(&self, error: StudyError) -> StudyError {
        match error {
            StudyError::Optics(OpticsError::MissingInResponse { .. }) => self.other_model(&error),
            other => other,
        }
    }
}

/// Shows a person that the program is still at work. Says nothing if the messages go to a file or another program.
pub(crate) struct Progress {
    start: Instant,
    shown: bool,
    computed: AtomicU32,
}

impl Progress {
    pub(crate) fn new() -> Self {
        Self {
            start: Instant::now(),
            shown: io::stderr().is_terminal(),
            computed: AtomicU32::new(0),
        }
    }

    /// One more device has been computed, on any thread.
    pub(crate) fn device(&self) {
        if self.shown {
            // Held until the line is written, so that the numbers appear in order.
            let mut out = io::stderr().lock();
            let count = self.computed.fetch_add(1, Ordering::Relaxed) + 1;
            let seconds = self.start.elapsed().as_secs();
            // Nothing is lost if this fails.
            let _ = write!(
                out,
                "\r{count} devices computed with finite elements, {seconds} s "
            );
        }
    }

    pub(crate) fn end(&self) {
        if self.shown {
            let _ = writeln!(io::stderr());
        }
    }
}
