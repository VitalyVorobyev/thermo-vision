//! `thermo-vision`: what heat does to the measurements of a camera device.
//!
//! It reads files, calls the library and prints the result, as a table or with `--json` as JSON in SI units, with image
//! quantities in pixels.

use std::error::Error;
use std::fmt::Display;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};
use serde::Serialize;
use thermo_vision_device::{Device, NodeBody};
use thermo_vision_fem::MeshReport;
use thermo_vision_study::{
    Budget, BudgetReport, BudgetUncertainty, CompensationPlan, CompensationStudy, Conditions,
    KnownLoads, PropagationError, ResponseReport, Sampling, Scenario, StudyError, WarmUp,
    WarmUpReport, WarmUpUncertainty,
};

use crate::mesh::{MeshFiles, OnMesh, Progress, WithMesh};

mod mesh;
mod table;
mod text;

/// Predicts how temperature changes the measurements of a camera device.
#[derive(Parser)]
#[command(name = "thermo-vision", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check the description of a device, and a scenario for it
    Check {
        /// Description of the device (JSON)
        device: PathBuf,
        /// Scenario (JSON)
        scenario: Option<PathBuf>,
        #[command(flatten)]
        mesh: MeshFiles,
    },
    /// The solids of a mesh, where they touch, and their faces: what one needs to write a mesh map
    Mesh {
        /// Mesh of Gmsh (.msh) with quadratic tetrahedra, in metres
        mesh: PathBuf,
        /// Instead of the list, the faces of this region; can be repeated
        #[arg(long, value_name = "REGION", conflicts_with = "json")]
        faces: Vec<String>,
        /// Print JSON in SI units, with the faces of all regions
        #[arg(long)]
        json: bool,
    },
    /// What one kelvin of ambient temperature and one watt of each heat source do to the cameras
    Response {
        /// Description of the device (JSON)
        device: PathBuf,
        /// Frame against which motions are measured [default: the base of the device]
        #[arg(long)]
        datum: Option<String>,
        /// Also at these times in seconds after the change, separated by commas
        #[arg(
            long,
            value_delimiter = ',',
            allow_negative_numbers = true,
            conflicts_with = "mesh"
        )]
        times: Vec<f64>,
        #[command(flatten)]
        mesh: MeshFiles,
        /// Print JSON in SI units, image quantities in pixels, with all nodes and frames
        #[arg(long)]
        json: bool,
    },
    /// The error of a stereo measurement in a scenario, split into its causes
    Budget {
        #[command(flatten)]
        question: Question,
        /// Number of random devices for the interval that follows from the ranges of the inputs, at least 146; 0 leaves it out
        #[arg(long, default_value_t = Sampling::default().samples, value_parser = clap::value_parser!(u32).range(..=1_000_000))]
        samples: u32,
        #[command(flatten)]
        mesh: MeshFiles,
    },
    /// The error over time, for a scenario with a history
    WarmUp {
        #[command(flatten)]
        question: Question,
        /// Number of random devices for the intervals that follow from the ranges of the inputs, at least 146; 0 leaves them out
        #[arg(long, default_value_t = Sampling::default().samples, value_parser = clap::value_parser!(u32).range(..=1_000_000))]
        samples: u32,
        #[command(flatten)]
        mesh: MeshFiles,
    },
    /// How much of the error a correction from a few thermometers could remove, and where they should sit
    Compensate {
        #[command(flatten)]
        question: Question,
        #[command(flatten)]
        trial: Trial,
        #[command(flatten)]
        mesh: MeshFiles,
    },
}

#[derive(Args)]
struct Question {
    /// Description of the device (JSON)
    device: PathBuf,
    /// Scenario (JSON)
    scenario: PathBuf,
    /// Axis of the frame along which the table shows the error; z is the depth for `first_camera`
    #[arg(long, value_enum, default_value_t = Axis::Z)]
    axis: Axis,
    /// Print JSON in SI units, image quantities in pixels, with all points and axes
    #[arg(long)]
    json: bool,
}

/// What the device may meet in use, and what the correction may cost.
#[derive(Args)]
struct Trial {
    /// Lowest and highest temperature of the room in use, in °C
    #[arg(long, value_name = "LOW,HIGH", value_parser = range, allow_hyphen_values = true)]
    room_celsius: [f64; 2],
    /// Smallest and largest power of a heat source in use, in percent of the reference power that the description gives
    #[arg(long, value_name = "LOW,HIGH", value_parser = range)]
    power_percent: [f64; 2],
    /// How long the device is watched after each event, in hours
    #[arg(long, value_parser = above_zero)]
    hours: f64,
    /// Standard deviation of the reading of a thermometer, in kelvin
    #[arg(long, value_parser = above_zero)]
    noise_kelvin: f64,
    /// Nodes where a thermometer can sit, separated by commas [default: all nodes but cavities and, on a mesh, those without a place in it]
    #[arg(long, value_delimiter = ',')]
    nodes: Vec<String>,
    /// The device knows the temperature of the room and the power of each heat source while in use: standard deviation of the first, in
    /// kelvin
    #[arg(long, value_parser = above_zero, requires = "power_noise_watts")]
    room_noise_kelvin: Option<f64>,
    /// The same: standard deviation of the powers, in watts
    #[arg(long, value_parser = above_zero, requires = "room_noise_kelvin")]
    power_noise_watts: Option<f64>,
    /// Time constants in minutes of the slow copies of these loads that the correction uses
    #[arg(long, value_delimiter = ',', value_parser = above_zero, default_value = "5,20,80", requires = "room_noise_kelvin")]
    memory_minutes: Vec<f64>,
    /// The most thermometers to use on the device; 0 is possible if the loads are known
    #[arg(long, default_value_t = 4)]
    most: u32,
    /// Number of runs of the model for each kind of event, which choose the thermometers and give the correction from the nominal model
    #[arg(long, default_value_t = 20, value_parser = clap::value_parser!(u32).range(1..=1000))]
    model_runs: u32,
    /// Number of calibration runs of each device itself, for each kind of event
    #[arg(long, default_value_t = 2, value_parser = clap::value_parser!(u32).range(1..=1000))]
    runs: u32,
    /// Number of random devices that play the real one
    #[arg(long, default_value_t = 40, value_parser = clap::value_parser!(u32).range(10..=10_000))]
    devices: u32,
}

/// States that are looked at in each run.
const STATES: u32 = 8;

fn range(text: &str) -> std::result::Result<[f64; 2], String> {
    let numbers: Vec<f64> = text
        .split(',')
        .filter_map(|n| n.trim().parse().ok())
        .collect();
    match numbers[..] {
        [low, high] if text.split(',').count() == 2 => Ok([low, high]),
        _ => Err("two numbers with a comma between them are expected".to_owned()),
    }
}

fn above_zero(text: &str) -> std::result::Result<f64, String> {
    match text.parse() {
        Ok(value) if value > 0.0 && f64::is_finite(value) => Ok(value),
        _ => Err("a number above zero is expected".to_owned()),
    }
}

impl Trial {
    /// The plan, and the nodes where no thermometer can sit because they have no place in the mesh.
    fn plan(
        &self,
        device: &Device,
        mesh: Option<&OnMesh>,
    ) -> Result<(CompensationPlan, Vec<String>)> {
        let owned = |ids: Vec<&str>| ids.into_iter().map(str::to_owned).collect::<Vec<_>>();
        let nodes = device.manifest().thermal.nodes.iter();
        let solid = nodes.filter(|node| !matches!(node.body, NodeBody::Cavity { .. }));
        let solid = solid.map(|node| node.id.as_str());
        let (without, with_place): (Vec<&str>, Vec<&str>) =
            solid.partition(|id| mesh.is_some_and(|mesh| mesh.leaves_out(id)));
        let mut candidates = self.nodes.clone();
        if let Some(node) = candidates.iter().find(|id| without.contains(&id.as_str())) {
            return Err(format!(
                "--nodes: `{node}` has no place in the mesh, so no thermometer can sit there"
            )
            .into());
        }
        if candidates.is_empty() {
            candidates = owned(with_place);
        }
        for (index, node) in candidates.iter().enumerate() {
            if candidates[..index].contains(node) {
                return Err(format!("--nodes: `{node}` is there twice").into());
            }
        }
        let noise = self.room_noise_kelvin.zip(self.power_noise_watts);
        let known_loads = noise.map(|(ambient_noise, power_noise)| KnownLoads {
            ambient_noise,
            power_noise,
            memory: self.memory_minutes.iter().map(|m| m * 60.0).collect(),
        });
        let plan = CompensationPlan {
            candidates,
            known_loads,
            most: self.most as usize,
            noise: self.noise_kelvin,
            conditions: Conditions {
                room: self.room_celsius.map(|value| value + 273.15),
                power: self.power_percent.map(|value| value / 100.0),
                duration: self.hours * 3600.0,
                states: STATES,
            },
            model_runs: self.model_runs,
            runs: self.runs,
            devices: self.devices,
            seed: 0,
        };
        Ok((plan, owned(without)))
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum Axis {
    X,
    Y,
    Z,
}

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> ExitCode {
    let done = run(&Cli::parse().command).and_then(|text| {
        // `println!` would panic when the reader of a pipe has gone.
        match io::stdout().write_all(text.as_bytes()) {
            Err(error) if error.kind() != io::ErrorKind::BrokenPipe => Err(error.into()),
            _ => Ok(()),
        }
    });
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // As above. Nobody is left to read this.
            let _ = writeln!(io::stderr(), "error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: &Command) -> Result<String> {
    match command {
        Command::Check {
            device,
            scenario,
            mesh,
        } => {
            let known = read_device(device)?;
            let mut text = format!("{}: valid\n", device.display());
            let mut question = None;
            if let Some(path) = scenario {
                question = Some((path, read_scenario(path, &known)?));
                text += &format!("{}: valid\n", path.display());
            }
            if let Some(mesh) = mesh.read()? {
                let report = match question {
                    None => mesh.response(&known, mesh.datum(&known)?)?.1,
                    // Whether everything that the scenario needs has a place in the mesh.
                    Some((path, scenario)) => {
                        if scenario.history.is_some() {
                            in_file(path, mesh.check_history(&known, &scenario))?;
                        }
                        let found = in_file(path, mesh.settled(&known, &scenario, false))?;
                        in_file(path, mesh.budget(&known, &scenario, &found.answer))?;
                        found.report
                    }
                };
                text += &text::mesh(&report);
            }
            Ok(text)
        }
        Command::Mesh { mesh, faces, json } => {
            let contents = mesh::contents(mesh)?;
            if *json {
                return to_json(&contents);
            }
            if faces.is_empty() {
                return Ok(text::contents(&contents));
            }
            let faces = faces.iter().map(|name| {
                let region = contents.regions.iter().find(|region| region.name == *name);
                let region = region.ok_or_else(|| {
                    let names: Vec<_> = contents.regions.iter().map(|one| &*one.name).collect();
                    let (file, names) = (mesh.display(), names.join("`, `"));
                    format!("{file}: no region is called `{name}`; there are `{names}`")
                })?;
                Ok(text::faces(region))
            });
            Ok(faces.collect::<Result<Vec<_>>>()?.join("\n"))
        }
        Command::Response {
            device,
            datum,
            times,
            mesh,
            json,
        } => {
            let known = read_device(device)?;
            let (response, mesh) = if let Some(mesh) = mesh.read()? {
                let datum = datum.as_deref().map_or_else(|| mesh.datum(&known), Ok)?;
                let (response, report) = mesh.response(&known, datum)?;
                (ResponseReport::of_response(&known, &response), Some(report))
            } else {
                (ResponseReport::new(&known, datum.as_deref(), times), None)
            };
            let result = response.map_err(|error| format!("{}: {error}", device.display()))?;
            if *json {
                to_json(&WithMesh { result, mesh })
            } else {
                let mesh = mesh.as_ref().map(text::mesh).unwrap_or_default();
                Ok(text::response(&result) + &mesh)
            }
        }
        Command::Budget {
            question,
            samples,
            mesh,
        } => {
            let (device, scenario) = question.read()?;
            let sampling = question.sampling(*samples)?;
            let (result, mesh) = match mesh.read()? {
                Some(mesh) => question.budget_on(&mesh, &device, &scenario, sampling)?,
                None => (question.budget(&device, &scenario, sampling)?, None),
            };
            if question.json {
                to_json(&WithMesh { result, mesh })
            } else {
                let mesh = mesh.as_ref().map(text::mesh).unwrap_or_default();
                Ok(text::budget(&scenario.name, &result, question.axis) + &mesh)
            }
        }
        Command::WarmUp {
            question,
            samples,
            mesh,
        } => {
            let (device, scenario) = question.read()?;
            let sampling = question.sampling(*samples)?;
            let (result, mesh) = match mesh.read()? {
                Some(mesh) => question.warm_up_on(&mesh, &device, &scenario, sampling)?,
                None => (question.warm_up(&device, &scenario, sampling)?, None),
            };
            if question.json {
                to_json(&WithMesh { result, mesh })
            } else {
                let text = text::warm_up(&scenario.name, &result, question.axis);
                Ok(text + &mesh.as_ref().map(text::mesh).unwrap_or_default())
            }
        }
        Command::Compensate {
            question,
            trial,
            mesh,
        } => {
            let (device, scenario) = question.read()?;
            let mesh = mesh.read()?;
            let (plan, without_place) = trial.plan(&device, mesh.as_ref())?;
            let (result, mesh) = match mesh {
                Some(mesh) => question.compensate_on(&mesh, &device, &scenario, &plan)?,
                None => {
                    let study = CompensationStudy::new(&device, &scenario, &plan);
                    (question.named(study)?, None)
                }
            };
            if question.json {
                to_json(&WithMesh { result, mesh })
            } else {
                let study =
                    text::compensate(&scenario.name, &result, &without_place, question.axis);
                Ok(study + &mesh.as_ref().map(text::mesh).unwrap_or_default())
            }
        }
    }
}

impl Question {
    fn read(&self) -> Result<(Device, Scenario)> {
        let device = read_device(&self.device)?;
        let scenario = read_scenario(&self.scenario, &device)?;
        Ok((device, scenario))
    }

    fn budget(
        &self,
        device: &Device,
        scenario: &Scenario,
        sampling: Option<Sampling>,
    ) -> Result<BudgetReport> {
        let budget = self.named(Budget::new(device, scenario))?;
        let uncertainty = sampling.map(|it| BudgetUncertainty::new(device, scenario, it));
        Ok(BudgetReport::new(budget, self.uncertainty(uncertainty)?))
    }

    fn warm_up(
        &self,
        device: &Device,
        scenario: &Scenario,
        sampling: Option<Sampling>,
    ) -> Result<WarmUpReport> {
        let warm_up = self.named(WarmUp::new(device, scenario))?;
        let uncertainty =
            sampling.map(|it| WarmUpUncertainty::new(device, scenario, it, mesh::processors()));
        Ok(WarmUpReport::new(warm_up, self.uncertainty(uncertainty)?))
    }

    /// The budget of the device on a mesh.
    fn budget_on(
        &self,
        mesh: &OnMesh,
        device: &Device,
        scenario: &Scenario,
        sampling: Option<Sampling>,
    ) -> Result<(BudgetReport, Option<MeshReport>)> {
        let progress = Progress::new(1 + sampling.map_or(0, |_| mesh::CHECKS));
        let found = self.named(mesh.settled(device, scenario, sampling.is_some()))?;
        progress.on_mesh();
        let budget = self.named(mesh.budget(device, scenario, &found.answer))?;
        let uncertainty = sampling.zip(found.small.as_ref()).map(|(sampling, small)| {
            mesh.budget_interval(device, scenario, sampling, &found, small, &progress)
        });
        let report = BudgetReport::new(budget, self.uncertainty(uncertainty)?);
        Ok((report, Some(found.report)))
    }

    /// The warm-up of the device on a mesh.
    fn warm_up_on(
        &self,
        mesh: &OnMesh,
        device: &Device,
        scenario: &Scenario,
        sampling: Option<Sampling>,
    ) -> Result<(WarmUpReport, Option<MeshReport>)> {
        let progress = Progress::new(1 + sampling.map_or(0, |_| mesh::CHECKS_OVER_TIME));
        let found = self.named(mesh.course(device, scenario, sampling.is_some()))?;
        progress.on_mesh();
        let warm_up = self.named(mesh.warm_up(device, scenario, &found.answer))?;
        let uncertainty = sampling.zip(found.small.as_ref()).map(|(sampling, small)| {
            mesh.warm_up_interval(device, scenario, sampling, &found, small, &progress)
        });
        let report = WarmUpReport::new(warm_up, self.uncertainty(uncertainty)?);
        Ok((report, Some(found.report)))
    }

    /// The study of a correction for the device on a mesh.
    fn compensate_on(
        &self,
        mesh: &OnMesh,
        device: &Device,
        scenario: &Scenario,
        plan: &CompensationPlan,
    ) -> Result<(CompensationStudy, Option<MeshReport>)> {
        // An impossible plan is refused here, before a mesh is computed.
        self.named(plan.check(device))?;
        // The nominal device comes twice: settled, to make the small model, and over time.
        let progress = Progress::new(2 + mesh::CHECKS_OF_CORRECTION);
        let found = self.named(mesh.settled(device, scenario, true))?;
        progress.on_mesh();
        let study = found.small.as_ref().map(|small| {
            let study = mesh.compensation(device, scenario, plan, &found, small, &progress);
            self.named(study)
        });
        let study = study.ok_or("there is no small model of the mesh")??;
        Ok((study, Some(found.report)))
    }

    /// How many random devices to compute, or `None` for 0. An impossible number is refused here, before a mesh is computed for minutes.
    fn sampling(&self, samples: u32) -> Result<Option<Sampling>> {
        let sampling = Sampling {
            samples,
            ..Sampling::default()
        };
        if samples == 0 {
            return Ok(None);
        }
        let checked = sampling.check().map_err(PropagationError::Sampling);
        self.uncertainty(Some(checked.map(|()| sampling)))
    }

    /// The uncertainty, if it was asked for.
    fn uncertainty<U>(
        &self,
        found: Option<std::result::Result<U, PropagationError<StudyError>>>,
    ) -> Result<Option<U>> {
        let found = found.transpose().map_err(|error| {
            format!("no uncertainty: {error}; `--samples 0` gives the result without it")
        });
        self.named(found)
    }

    /// The reason can be in either file.
    fn named<T>(&self, result: std::result::Result<T, impl Display>) -> Result<T> {
        let [device, scenario] = [&self.device, &self.scenario].map(|path| path.display());
        result.map_err(|error| format!("{scenario} for {device}: {error}").into())
    }
}

fn read_device(path: &Path) -> Result<Device> {
    in_file(path, Device::from_json(&read(path)?))
}

/// Checked together with the device, so that an error names the file.
fn read_scenario(path: &Path, device: &Device) -> Result<Scenario> {
    let scenario = in_file(path, Scenario::from_json(&read(path)?))?;
    in_file(path, scenario.check(device))?;
    Ok(scenario)
}

fn read(path: &Path) -> Result<String> {
    in_file(path, std::fs::read_to_string(path))
}

fn in_file<T, E: Error>(path: &Path, result: std::result::Result<T, E>) -> Result<T> {
    result.map_err(|error| format!("{}: {error}", path.display()).into())
}

fn to_json(value: &impl Serialize) -> Result<String> {
    Ok(serde_json::to_string_pretty(value)? + "\n")
}
