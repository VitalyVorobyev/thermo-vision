//! Writes results for the example device, one number per line, with all of its bits. A native build prints them;
//! from a browser build, JavaScript reads them.

use std::error::Error;
use std::fmt::Write;

use thermo_vision_device::Device;
use thermo_vision_graph::{LinearModel, LoadPoint, Loads, MechanicalTree, ThermalNetwork};

const DEVICE: &str = include_str!("../../../examples/stereo-rig.json");
const DATUM: &str = "camera_left";
const TIMES: [f64; 4] = [1.0, 60.0, 1200.0, 36_000.0];

struct Lines(String);

impl Lines {
    fn add<'a>(&mut self, name: &str, values: impl IntoIterator<Item = &'a f64>) {
        for (index, value) in values.into_iter().enumerate() {
            // Writing into a string cannot fail.
            let _ = writeln!(self.0, "{name}[{index}] {:016x} {value:e}", value.to_bits());
        }
    }
}

fn results() -> Result<String, Box<dyn Error>> {
    let mut lines = Lines(String::new());
    let device = Device::from_json(DEVICE)?;
    let network = ThermalNetwork::new(&device);
    let reference = Loads::reference(&device);
    let mut warmer = reference.clone();
    warmer.ambient_temperature += 10.0;

    let state = network.steady(&reference)?;
    lines.add("steady.temperatures", &state.temperatures);

    let point = |time: f64, loads: &Loads| LoadPoint {
        time,
        loads: loads.clone(),
    };
    let start = vec![reference.ambient_temperature; state.temperatures.len()];
    let history = [point(0.0, &reference), point(1800.0, &warmer)];
    let course = network.transient(&start, &history, &TIMES)?;
    for (time, temperatures) in TIMES.iter().zip(&course.temperatures) {
        lines.add(&format!("transient({time} s)"), temperatures);
    }

    let tree = MechanicalTree::new(&device)?;
    let changes: Vec<f64> = state.temperatures.iter().map(|t| t - start[0]).collect();
    let motions = tree.motions(&changes, DATUM)?;
    lines.add("motions", motions.iter().flat_map(|motion| motion.iter()));

    let model = LinearModel::new(&device, DATUM, &TIMES)?;
    let response = model.response();
    let settled = (f64::INFINITY, &response.steady);
    let after = response
        .after
        .iter()
        .map(|(time, influence)| (*time, influence));
    for (time, influence) in std::iter::once(settled).chain(after) {
        for (load, id) in response.load_ids.iter().enumerate() {
            let name = format!("response({time} s).{id}");
            let temperatures = influence.temperatures.column(load);
            lines.add(&format!("{name}.temperatures"), temperatures.iter());
            lines.add(
                &format!("{name}.motions"),
                influence.motions.column(load).iter(),
            );
        }
    }
    let error = model.linearisation_error(&warmer)?;
    lines.add("linearisation_error.temperatures", &error.temperatures);
    Ok(lines.0)
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn Error>> {
    print!("{}", results()?);
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn main() {}

/// What JavaScript calls.
#[cfg(target_arch = "wasm32")]
#[allow(unsafe_code)]
mod exports {
    use std::sync::OnceLock;

    static TEXT: OnceLock<String> = OnceLock::new();

    fn text() -> &'static str {
        TEXT.get_or_init(|| super::results().unwrap_or_else(|error| format!("error: {error}\n")))
    }

    /// Address of the text in UTF-8.
    #[unsafe(no_mangle)]
    extern "C" fn text_address() -> *const u8 {
        text().as_ptr()
    }

    /// Length of the text in bytes.
    #[unsafe(no_mangle)]
    extern "C" fn text_length() -> usize {
        text().len()
    }
}
