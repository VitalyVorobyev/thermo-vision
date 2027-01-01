//! `thermo-vision`: what heat does to the measurements of a camera device.
//!
//! It reads files, calls the library and prints the result, as a table or with `--json` as JSON in SI units, with image
//! quantities in pixels.

use std::error::Error;
use std::fmt::Display;
use std::io::{self, Write};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;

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
        /// Number of random devices for the intervals that follow from the ranges of the inputs, at least 146; 0 leaves them out. On a mesh
        /// there are none [default: 1000]
        #[arg(long, value_parser = clap::value_parser!(u32).range(..=1_000_000))]
        samples: Option<u32>,
        #[command(flatten)]
        mesh: MeshFiles,
    },
    /// How much of the error a correction from a few thermometers could remove, and where they should sit
    Compensate {
        #[command(flatten)]
        question: Question,
        #[command(flatten)]
        trial: Trial,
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
    /// Nodes where a thermometer can sit, separated by commas [default: all nodes but cavities]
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
    /// Number of calibration runs for each kind of event
    #[arg(long, default_value_t = 2, value_parser = clap::value_parser!(u32).range(1..=1000))]
    runs: u32,
    /// Number of random devices that play the real one
    #[arg(long, default_value_t = 40, value_parser = clap::value_parser!(u32).range(10..=10_000))]
    devices: u32,
}

/// States that are looked at in each run.
const STATES: u32 = 8;

/// Random devices that are computed on the mesh to check the interpolation between the others.
const CHECKS: u32 = 8;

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
    fn plan(&self, device: &Device) -> Result<CompensationPlan> {
        let mut candidates = self.nodes.clone();
        if candidates.is_empty() {
            let nodes = device.manifest().thermal.nodes.iter();
            let solid = nodes.filter(|node| !matches!(node.body, NodeBody::Cavity { .. }));
            candidates.extend(solid.map(|node| node.id.clone()));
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
        Ok(CompensationPlan {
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
            runs: self.runs,
            devices: self.devices,
            seed: 0,
        })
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
                        in_file(path, mesh.budget(&known, &scenario))?.1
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
            let (result, mesh) = match mesh.read()? {
                Some(mesh) => question.budget_on(&mesh, &device, &scenario, *samples)?,
                None => (question.budget(&device, &scenario, *samples)?, None),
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
            let (result, mesh) = if let Some(mesh) = mesh.read()? {
                // Before the mesh is computed for minutes.
                if samples.is_some_and(|samples| samples > 0) {
                    return Err(
                        "--samples: a warm-up on a mesh has no interval; leave the option out"
                            .into(),
                    );
                }
                let (warm_up, report) = question.named(mesh.warm_up(&device, &scenario))?;
                (WarmUpReport::new(warm_up, None), Some(report))
            } else {
                let samples = samples.unwrap_or(Sampling::default().samples);
                (question.warm_up(&device, &scenario, samples)?, None)
            };
            if question.json {
                to_json(&WithMesh { result, mesh })
            } else {
                let text = text::warm_up(&scenario.name, &result, question.axis, mesh.is_some());
                Ok(text + &mesh.as_ref().map(text::mesh).unwrap_or_default())
            }
        }
        Command::Compensate { question, trial } => {
            let (device, scenario) = question.read()?;
            let plan = trial.plan(&device)?;
            let study = question.named(CompensationStudy::new(&device, &scenario, &plan))?;
            if question.json {
                to_json(&study)
            } else {
                Ok(text::compensate(&scenario.name, &study, question.axis))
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

    fn budget(&self, device: &Device, scenario: &Scenario, samples: u32) -> Result<BudgetReport> {
        let budget = self.named(Budget::new(device, scenario))?;
        let uncertainty = self.uncertainty(samples, |sampling| {
            BudgetUncertainty::new(device, scenario, sampling)
        })?;
        Ok(BudgetReport::new(budget, uncertainty))
    }

    fn warm_up(&self, device: &Device, scenario: &Scenario, samples: u32) -> Result<WarmUpReport> {
        let warm_up = self.named(WarmUp::new(device, scenario))?;
        let at_once = thread::available_parallelism().unwrap_or(NonZeroUsize::MIN);
        let uncertainty = self.uncertainty(samples, |sampling| {
            WarmUpUncertainty::new(device, scenario, sampling, at_once)
        })?;
        Ok(WarmUpReport::new(warm_up, uncertainty))
    }

    /// The budget of the device on a mesh.
    fn budget_on(
        &self,
        mesh: &OnMesh,
        device: &Device,
        scenario: &Scenario,
        samples: u32,
    ) -> Result<(BudgetReport, Option<MeshReport>)> {
        let progress = Progress::new();
        let (budget, report, at_once) = self.named(mesh.budget(device, scenario))?;
        progress.device();
        let uncertainty = self.uncertainty(samples, |sampling| {
            BudgetUncertainty::of_model(device, scenario, sampling, CHECKS, at_once, |device| {
                let found = mesh.state(device, scenario)?;
                progress.device();
                Ok((found.response, found.full))
            })
        });
        progress.end();
        Ok((BudgetReport::new(budget, uncertainty?), Some(report)))
    }

    fn uncertainty<U>(
        &self,
        samples: u32,
        compute: impl FnOnce(Sampling) -> std::result::Result<U, PropagationError<StudyError>>,
    ) -> Result<Option<U>> {
        if samples == 0 {
            return Ok(None);
        }
        let uncertainty = compute(Sampling {
            samples,
            ..Sampling::default()
        });
        let uncertainty = uncertainty.map_err(|error| {
            format!("no uncertainty: {error}; `--samples 0` gives the result without it")
        });
        self.named(uncertainty).map(Some)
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
