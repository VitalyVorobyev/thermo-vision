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
use thermo_vision_study::{Budget, BudgetUncertainty, Sampling, Scenario, WarmUp};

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
