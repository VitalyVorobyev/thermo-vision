//! The device on a mesh.

use std::fmt::Display;
use std::io::{self, IsTerminal, Write};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use clap::Args;
use rayon::prelude::*;
use serde::Serialize;
use thermo_fem::mesh::Mesh;
use thermo_vision_device::Device;
use thermo_vision_fem::{
    Estimate, FemError, MeshContents, MeshMap, MeshReport, MeshedDevice, MeshedModel, SmallModel,
    SmallOptions,
};
use thermo_vision_graph::{Prediction, PredictionOverTime, ThermalResponse};
use thermo_vision_optics::OpticsError;
use thermo_vision_study::{
    Budget, BudgetUncertainty, CompensationError, CompensationModels, CompensationPlan,
    CompensationStudy, DeviceAnswers, DeviceQuestions, PropagationError, Sampling, Scenario,
    StudyError, TwoModels, WarmUp, WarmUpUncertainty,
};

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

/// What a model gives for a settled device: the response and the state under the loads of a scenario.
type Settled = (ThermalResponse, Prediction);

/// The same with the states over the history of the scenario.
type Course = (ThermalResponse, Prediction, PredictionOverTime);

/// What the program needs of the device as it is described: the answer of the whole mesh, and a small model for random devices.
pub(crate) struct Nominal<T> {
    pub(crate) answer: T,
    pub(crate) report: MeshReport,
    /// Only if it was asked for.
    pub(crate) small: Option<SmallModel>,
    /// Estimate of the memory in bytes that the device took.
    memory: usize,
}

/// Random devices that are computed on the whole mesh, to compare the small model with it.
pub(crate) const CHECKS: u32 = 8;

/// The same for a warm-up, where each of them can take minutes.
pub(crate) const CHECKS_OVER_TIME: u32 = 4;

/// The same for a correction, where the nominal device is compared over time as well.
pub(crate) const CHECKS_OF_CORRECTION: u32 = 2;

pub(crate) fn processors() -> NonZeroUsize {
    thread::available_parallelism().unwrap_or(NonZeroUsize::MIN)
}

/// How many devices can be computed at the same time if each takes so many bytes: one per processor, as long as the memory suffices.
fn devices_at_once(memory: usize) -> NonZeroUsize {
    let processors = processors();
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
    pub(crate) fn settled(
        &self,
        device: &Device,
        scenario: &Scenario,
        with_small: bool,
    ) -> std::result::Result<Nominal<Settled>, StudyError> {
        self.solve(device, scenario, with_small, |_, answer| Ok(answer))
    }

    /// The same with the states over the history of the scenario.
    pub(crate) fn course(
        &self,
        device: &Device,
        scenario: &Scenario,
        with_small: bool,
    ) -> std::result::Result<Nominal<Course>, StudyError> {
        let history = scenario.history_of(device)?;
        let follow = |model: &MeshedModel<'_>, (response, settled): Settled| {
            let course = model.full_over_time(&history, times(scenario))?;
            Ok((response, settled, course))
        };
        self.solve(device, scenario, with_small, follow)
    }

    fn solve<T>(
        &self,
        device: &Device,
        scenario: &Scenario,
        with_small: bool,
        finish: impl FnOnce(&MeshedModel<'_>, Settled) -> std::result::Result<T, FemError>,
    ) -> std::result::Result<Nominal<T>, StudyError> {
        let (datum, loads) = (scenario.datum(device)?, scenario.loads_of(device)?);
        let found = MeshedDevice::new(device, &self.map, &self.mesh).and_then(|meshed| {
            let model = MeshedModel::new(&meshed, datum)?;
            let state = model.full(&loads)?;
            let report = MeshReport::new(&meshed, &model, Some(&state));
            let answer = finish(&model, (model.response().clone(), state.prediction))?;
            let small = with_small.then(|| SmallModel::new(&model, SmallOptions::default()));
            Ok(Nominal {
                answer,
                report,
                small: small.transpose()?,
                memory: model.memory(),
            })
        });
        found.map_err(|error| self.other_model(&error))
    }

    /// The budget of a scenario, without an interval.
    pub(crate) fn budget(
        &self,
        device: &Device,
        scenario: &Scenario,
        (response, full): &Settled,
    ) -> std::result::Result<Budget, StudyError> {
        let budget = Budget::of_response(device, scenario, response, full);
        budget.map_err(|error| self.left_out(error))
    }

    /// The error over the history of a scenario, without intervals.
    pub(crate) fn warm_up(
        &self,
        device: &Device,
        scenario: &Scenario,
        (response, settled, course): &Course,
    ) -> std::result::Result<WarmUp, StudyError> {
        let (settled, course) = (settled.clone(), course.clone());
        let warm_up = WarmUp::of_course(device, scenario, response, settled, course);
        warm_up.map_err(|error| self.left_out(error))
    }

    /// The interval of a budget: random devices by the small model, and some of them on the whole mesh.
    pub(crate) fn budget_interval(
        &self,
        device: &Device,
        scenario: &Scenario,
        sampling: Sampling,
        nominal: &Nominal<Settled>,
        small: &SmallModel,
        progress: &Progress,
    ) -> std::result::Result<BudgetUncertainty, PropagationError<StudyError>> {
        let fast = |device: &Device| {
            let found = small.settled(device, &scenario.loads_of(device)?);
            self.both(found, progress)
        };
        let slow = |device: &Device| {
            let found = self.settled(device, scenario, false)?;
            progress.on_mesh();
            Ok(found.answer)
        };
        let models = nominal.two_models(fast, slow, CHECKS);
        BudgetUncertainty::of_models(device, scenario, sampling, &models)
    }

    /// The same for a warm-up.
    pub(crate) fn warm_up_interval(
        &self,
        device: &Device,
        scenario: &Scenario,
        sampling: Sampling,
        nominal: &Nominal<Course>,
        small: &SmallModel,
        progress: &Progress,
    ) -> std::result::Result<WarmUpUncertainty, PropagationError<StudyError>> {
        let fast = |device: &Device| {
            let (loads, history) = (scenario.loads_of(device)?, scenario.history_of(device)?);
            let found = small.over_time(device, &loads, &history, times(scenario));
            self.both(found, progress)
        };
        let slow = |device: &Device| {
            let found = self.course(device, scenario, false)?;
            progress.on_mesh();
            Ok(found.answer)
        };
        let models = nominal.two_models(fast, slow, CHECKS_OVER_TIME);
        WarmUpUncertainty::of_models(device, scenario, sampling, &models)
    }

    /// Whether a node of the device has no place in the mesh.
    pub(crate) fn leaves_out(&self, node: &str) -> bool {
        self.map.left_out.nodes.iter().any(|id| id == node)
    }

    /// The study of a correction: all devices by the small model, and a few of them on the whole mesh.
    pub(crate) fn compensation(
        &self,
        device: &Device,
        scenario: &Scenario,
        plan: &CompensationPlan,
        nominal: &Nominal<Settled>,
        small: &SmallModel,
        progress: &Progress,
    ) -> std::result::Result<CompensationStudy, CompensationError> {
        let fast = |device: &Device, questions: &DeviceQuestions| {
            let found = small.device(device).and_then(|device| {
                let settled = device.settled(&questions.settled)?;
                // The nominal device is alone and has many runs.
                let runs = questions.runs.par_iter();
                let runs = runs.map(|run| device.over_time(&run.history, &run.times));
                // All of them first: of several errors, the first run tells its own, whatever the threads do.
                let runs: Vec<_> = runs.collect();
                let runs = runs.into_iter().collect::<std::result::Result<_, _>>()?;
                Ok(answers(&device.response(), settled, runs))
            });
            self.both(found, progress)
        };
        let slow = |device: &Device, questions: &DeviceQuestions| {
            let datum = scenario.datum(device)?;
            let found = MeshedDevice::new(device, &self.map, &self.mesh).and_then(|meshed| {
                let model = MeshedModel::new(&meshed, datum)?;
                let runs = questions.runs.iter();
                let runs = runs.map(|run| model.full_over_time(&run.history, &run.times));
                Ok(DeviceAnswers {
                    runs: runs.collect::<std::result::Result<_, _>>()?,
                    settled: model.full(&questions.settled)?.prediction,
                    response: model.response().clone(),
                })
            });
            progress.on_mesh();
            found.map_err(|error| self.other_model(&error))
        };
        let models = CompensationModels {
            fast,
            slow,
            checks: CHECKS_OF_CORRECTION,
            fast_at_once: processors(),
            slow_at_once: devices_at_once(nominal.memory),
        };
        let study = CompensationStudy::of_models(device, scenario, plan, &models);
        study.map_err(|error| match error {
            CompensationError::Study(error) => CompensationError::Study(self.left_out(error)),
            other => other,
        })
    }

    /// Both answers of the small model.
    fn both<T>(
        &self,
        found: std::result::Result<Estimate<T>, FemError>,
        progress: &Progress,
    ) -> std::result::Result<[T; 2], StudyError> {
        let Estimate { best, rough } =
            found.map_err(|error| self.other_model(&format!("small model: {error}")))?;
        progress.by_small_model();
        Ok([best, rough])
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

impl<T: Clone + Sync> Nominal<T> {
    fn two_models<F, S>(&self, fast: F, slow: S, checks: u32) -> TwoModels<T, F, S>
    where
        F: Fn(&Device) -> std::result::Result<[T; 2], StudyError> + Sync,
        S: Fn(&Device) -> std::result::Result<T, StudyError> + Sync,
    {
        TwoModels {
            nominal: self.answer.clone(),
            fast,
            slow,
            checks,
            fast_at_once: processors(),
            slow_at_once: devices_at_once(self.memory),
        }
    }
}

fn times(scenario: &Scenario) -> &[f64] {
    let history = scenario.history.as_ref();
    history.map_or(&[], |history| &history.times)
}

/// Shows a person once a second that the program is still at work. Says nothing if the messages go to a file or another program.
pub(crate) struct Progress {
    on_mesh: Arc<AtomicU32>,
    by_small_model: Arc<AtomicU32>,
    /// Ends the thread when it is dropped, and the thread itself.
    shown: Option<(Sender<()>, JoinHandle<()>)>,
}

impl Progress {
    /// `expected` is the number of devices that the whole mesh has to compute.
    pub(crate) fn new(expected: u32) -> Self {
        let on_mesh = Arc::new(AtomicU32::new(0));
        let by_small_model = Arc::new(AtomicU32::new(0));
        let shown = io::stderr().is_terminal().then(|| {
            let counts = [&on_mesh, &by_small_model].map(Arc::clone);
            let (end, ended) = mpsc::channel();
            let start = Instant::now();
            let show = move || {
                loop {
                    let last = ended.recv_timeout(Duration::from_secs(1));
                    let [on_mesh, by_small_model] =
                        [&counts[0], &counts[1]].map(|count| count.load(Ordering::Relaxed));
                    let seconds = start.elapsed().as_secs();
                    let small = match by_small_model {
                        0 => String::new(),
                        count => format!(", {count} with the small model"),
                    };
                    // Nothing is lost if this fails.
                    let _ = write!(
                        io::stderr(),
                        "\rOn the whole mesh, {on_mesh} of {expected} computed{small}, {seconds} s "
                    );
                    if last != Err(RecvTimeoutError::Timeout) {
                        let _ = writeln!(io::stderr());
                        break;
                    }
                }
            };
            (end, thread::spawn(show))
        });
        Self {
            on_mesh,
            by_small_model,
            shown,
        }
    }

    /// One more device has been computed on the whole mesh, on any thread.
    pub(crate) fn on_mesh(&self) {
        self.on_mesh.fetch_add(1, Ordering::Relaxed);
    }

    fn by_small_model(&self) {
        self.by_small_model.fetch_add(1, Ordering::Relaxed);
    }
}

/// What a small model says to all questions about a device, in its better and in its rougher version.
fn answers(
    response: &Estimate<&ThermalResponse>,
    settled: Estimate<Prediction>,
    runs: Vec<Estimate<PredictionOverTime>>,
) -> Estimate<DeviceAnswers> {
    let (best, rough) = runs.into_iter().map(|run| (run.best, run.rough)).unzip();
    let of = |response: &ThermalResponse, settled, runs| DeviceAnswers {
        response: response.clone(),
        settled,
        runs,
    };
    Estimate {
        best: of(response.best, settled.best, best),
        rough: of(response.rough, settled.rough, rough),
    }
}

/// So the line is complete before a result or an error is printed.
impl Drop for Progress {
    fn drop(&mut self) {
        if let Some((end, thread)) = self.shown.take() {
            drop(end);
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use thermo_vision_graph::{LinearModel, LoadPoint, Loads};
    use thermo_vision_study::RunQuestion;

    use super::*;

    /// Each answer has the parts of one version, and of each run in its place.
    #[test]
    fn both_answers_of_a_small_model() {
        let device = Device::from_json(include_str!("../../../examples/stereo-rig.json")).unwrap();
        let of = |datum: &str, room: f64| {
            let mut loads = Loads::reference(&device);
            loads.ambient_temperature = room;
            let run = |time: f64| RunQuestion {
                history: vec![LoadPoint {
                    time: 0.0,
                    loads: loads.clone(),
                }],
                times: vec![time],
            };
            let questions = DeviceQuestions {
                runs: vec![run(0.0), run(60.0)],
                settled: loads.clone(),
            };
            let model = LinearModel::new(&device, datum, &[]).unwrap();
            DeviceAnswers::of_network(&model, &questions).unwrap()
        };
        let (mut best, mut rough) = (of("rig", 300.0), of("lens_left", 310.0));
        // Two runs that nobody confuses.
        for (run, moved) in best.runs.iter_mut().chain(&mut rough.runs).zip(1..) {
            run.motions[0][0][0] = f64::from(moved);
        }
        let response = Estimate {
            best: &best.response,
            rough: &rough.response,
        };
        let settled = Estimate {
            best: best.settled.clone(),
            rough: rough.settled.clone(),
        };
        let runs = best.runs.iter().zip(&rough.runs);
        let runs = runs.map(|(best, rough)| Estimate {
            best: best.clone(),
            rough: rough.clone(),
        });
        let found = answers(&response, settled, runs.collect());
        assert_eq!(found, Estimate { best, rough });
    }
}
