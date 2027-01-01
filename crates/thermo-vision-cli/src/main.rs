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
use thermo_vision_device::Device;
use thermo_vision_study::{
    Budget, BudgetUncertainty, CompensationPlan, CompensationStudy, Conditions, KnownLoads,
    Sampling, Scenario, WarmUp,
};

mod response;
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
    },
    /// What one kelvin of ambient temperature and one watt of each heat source do to the cameras
    Response {
        /// Description of the device (JSON)
        device: PathBuf,
        /// Frame against which motions are measured [default: the base of the device]
        #[arg(long)]
        datum: Option<String>,
        /// Also at these times in seconds after the change, separated by commas
        #[arg(long, value_delimiter = ',', allow_negative_numbers = true)]
        times: Vec<f64>,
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
    },
    /// The error over time, for a scenario with a history
    WarmUp(Question),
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
    /// Nodes where a thermometer can sit, separated by commas [default: all nodes]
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
            candidates.extend(nodes.map(|node| node.id.clone()));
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
        Command::Check { device, scenario } => {
            let known = read_device(device)?;
            let mut text = format!("{}: valid\n", device.display());
            if let Some(path) = scenario {
                read_scenario(path, &known)?;
                text += &format!("{}: valid\n", path.display());
            }
            Ok(text)
        }
        Command::Response {
            device,
            datum,
            times,
            json,
        } => {
            let known = read_device(device)?;
            let response = response::Response::new(&known, datum.as_deref(), times);
            let response = response.map_err(|error| format!("{}: {error}", device.display()))?;
            if *json {
                to_json(&response)
            } else {
                Ok(text::response(&response))
            }
        }
        Command::Budget { question, samples } => {
            let (device, scenario) = question.read()?;
            let budget = question.named(Budget::new(&device, &scenario))?;
            let uncertainty = question.uncertainty(&device, &scenario, *samples)?;
            if question.json {
                to_json(&BudgetReport {
                    budget: &budget,
                    uncertainty: uncertainty.as_ref(),
                })
            } else {
                let uncertainty = uncertainty.as_ref();
                Ok(text::budget(
                    &scenario.name,
                    &budget,
                    uncertainty,
                    question.axis,
                ))
            }
        }
        Command::WarmUp(question) => {
            let (device, scenario) = question.read()?;
            let warm_up = question.named(WarmUp::new(&device, &scenario))?;
            if question.json {
                to_json(&warm_up)
            } else {
                Ok(text::warm_up(&scenario.name, &warm_up, question.axis))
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

/// What `budget --json` prints.
#[derive(Serialize)]
struct BudgetReport<'a> {
    budget: &'a Budget,
    /// `null` if it was not asked for.
    uncertainty: Option<&'a BudgetUncertainty>,
}

impl Question {
    fn read(&self) -> Result<(Device, Scenario)> {
        let device = read_device(&self.device)?;
        let scenario = read_scenario(&self.scenario, &device)?;
        Ok((device, scenario))
    }

    fn uncertainty(
        &self,
        device: &Device,
        scenario: &Scenario,
        samples: u32,
    ) -> Result<Option<BudgetUncertainty>> {
        if samples == 0 {
            return Ok(None);
        }
        let sampling = Sampling {
            samples,
            ..Sampling::default()
        };
        let uncertainty = BudgetUncertainty::new(device, scenario, sampling);
        let uncertainty = uncertainty.map_err(|error| {
            format!("no uncertainty: {error}; `--samples 0` gives the budget without it")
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
