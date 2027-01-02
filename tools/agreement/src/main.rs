//! Writes results for the example device, one number per line, with all of its bits. A native build prints them;
//! from a browser build, JavaScript reads them.

use std::error::Error;
use std::fmt::Write;
use std::num::NonZeroUsize;

use nalgebra::{Isometry3, Point3};
use thermo_vision_device::{Coupling, Device, Node, NodeBody};
use thermo_vision_graph::{LinearModel, LoadPoint, Loads, MechanicalTree, ThermalNetwork};
use thermo_vision_optics::RigModel;
use thermo_vision_study::{
    BiasField, Budget, BudgetUncertainty, CompensationPlan, CompensationStudy, Conditions,
    DriftEstimator, Event, Judgement, KnownLoads, LinearBias, MeasurementFrame, Placement, Run,
    Sampling, Scenario, StereoPair, Thermometers, UncertainBias, UncertainNumber, WarmUp,
    WarmUpUncertainty, random_device,
};

const DEVICE: &str = include_str!("../../../examples/stereo-rig.json");
const SCENARIO: &str = include_str!("../../../examples/stereo-rig-warm-room.json");
const SWITCHED_ON: &str = include_str!("../../../examples/stereo-rig-switched-on.json");
const DATUM: &str = "lens_left";
/// Enough to see a difference, not enough for a good interval.
const SAMPLING: Sampling = Sampling {
    samples: 150,
    seed: 1,
};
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

impl Lines {
    fn add_field(&mut self, name: &str, field: &BiasField) {
        for bias in &field.bias {
            self.add(name, bias.position.iter());
            self.add(&format!("{name}.epipolar"), &[bias.epipolar_error]);
        }
        self.add(&format!("{name}.worst"), field.worst.iter());
        self.add(&format!("{name}.worst_point"), &[field.worst_point as f64]);
        self.add(&format!("{name}.rms"), field.rms.iter());
        let largest = field.largest_epipolar_error;
        self.add(&format!("{name}.largest_epipolar_error"), &[largest]);
    }

    fn add_parts(&mut self, name: &str, bias: &LinearBias<BiasField>) {
        for (part, field) in [
            ("total", &bias.total),
            ("rotation", &bias.rotation),
            ("translation", &bias.translation),
            ("focal_length", &bias.focal_length),
            ("principal_point", &bias.principal_point),
            ("tilt", &bias.tilt),
        ] {
            self.add_field(&format!("{name}.{part}"), field);
        }
    }

    fn add_uncertain(&mut self, name: &str, number: &UncertainNumber) {
        self.add(&format!("{name}.nominal"), &[number.nominal]);
        self.add(&format!("{name}.linear"), &number.linear);
        self.add(&format!("{name}.median"), &[number.median]);
        self.add(&format!("{name}.interval"), &number.interval);
        let ends = number.interval_ends.iter().flatten();
        self.add(&format!("{name}.interval_ends"), ends);
        self.add(&format!("{name}.difference"), &[number.difference]);
        for input in &number.inputs {
            let name = format!("{name}.{}", input.place);
            self.add(&name, &[input.effect, input.share]);
        }
    }

    fn add_uncertain_bias(&mut self, name: &str, bias: &UncertainBias) {
        for (axis, number) in ["x", "y", "z"].iter().zip(&bias.position) {
            self.add_uncertain(&format!("{name}.{axis}"), number);
        }
        self.add_uncertain(&format!("{name}.epipolar"), &bias.epipolar_error);
    }
}

fn numbers(pose: &Isometry3<f64>) -> [f64; 7] {
    let [x, y, z] = pose.translation.vector.into();
    let [i, j, k, w] = pose.rotation.coords.into();
    [i, j, k, w, x, y, z]
}

/// The example with the board and the back of its bar around a cavity.
fn with_cavity(device: &Device) -> Result<Device, Box<dyn Error>> {
    let mut manifest = device.manifest().clone();
    manifest.version = 3;
    manifest.thermal.nodes.push(Node {
        id: "gap".to_owned(),
        body: NodeBody::Cavity { volume: 1e-4 },
    });
    for coupling in &mut manifest.thermal.couplings {
        if let Coupling::Surface { node, to, .. } = coupling
            && ["board", "bar_left_back", "bar_right_back"].contains(&node.as_str())
        {
            *to = Some("gap".to_owned());
        }
    }
    Ok(Device::new(manifest)?)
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

    let cavity = with_cavity(&device)?;
    let cavity = LinearModel::new(&cavity, DATUM, &TIMES)?;
    let found = cavity.response();
    lines.add("cavity.temperatures", &found.reference_temperatures);
    let after = found.after.iter().map(|(_, influence)| influence);
    for influence in std::iter::once(&found.steady).chain(after) {
        lines.add("cavity.response", influence.temperatures.iter());
    }
    let course = cavity.full_over_time(&history, &TIMES)?;
    lines.add("cavity.transient", course.temperatures.iter().flatten());

    let poses = response.reference_poses.iter();
    lines.add(
        "reference_poses",
        poses.flat_map(numbers).collect::<Vec<_>>().iter(),
    );

    let rig = RigModel::new(&device, response)?;
    let relative = rig
        .relative_pose(0, 1)
        .ok_or("the example has two cameras")?;
    lines.add("relative_pose", &numbers(&relative));
    let scene = [[0.12, 0.0, 0.6], [0.17, 0.05, 0.6], [0.05, -0.1, 1.0]].map(Point3::from);
    let pair = |frame| StereoPair::new(&rig, "left", "right", frame);
    let pairs = [
        ("datum", pair(MeasurementFrame::Datum)?),
        ("first", pair(MeasurementFrame::FirstCamera)?),
    ];
    let drift = rig.drift_per_load();
    let settled = (f64::INFINITY, &drift.steady);
    let after = drift.after.iter().map(|(time, loads)| (*time, loads));
    for (time, loads) in std::iter::once(settled).chain(after) {
        for (load, cameras) in drift.load_ids.iter().zip(loads) {
            for (camera, drift) in rig.cameras().zip(cameras) {
                let name = format!("drift({time} s).{load}.{}", camera.id());
                let sharp = camera.sharp_distance(drift).ok_or("nothing is sharp")?;
                let numbers = [drift.focal_length, drift.focus, drift.defocus, sharp];
                lines.add(&name, &numbers);
                lines.add(
                    &format!("{name}.principal_point"),
                    drift.principal_point.iter(),
                );
                lines.add(&format!("{name}.tilt"), drift.tilt.iter());
                lines.add(&format!("{name}.motion"), drift.motion.iter());
            }
            let baseline = rig.relative_motion(cameras, 0, 1);
            let baseline = baseline.ok_or("the example has two cameras")?;
            lines.add(&format!("drift({time} s).{load}.baseline"), baseline.iter());
            for (frame, pair) in &pairs {
                let name = format!("bias({time} s).{load}.{frame}");
                for bias in pair.bias(cameras, &scene)? {
                    lines.add(&name, bias.position.iter());
                    lines.add(&format!("{name}.epipolar"), &[bias.epipolar_error]);
                }
            }
        }
    }

    let error = model.linearisation_error(&warmer)?;
    lines.add("linearisation_error.temperatures", &error.temperatures);
    lines.add(
        "linearisation_error.motions",
        error.motions.iter().flat_map(|motion| motion.iter()),
    );

    let nodes = ["camera_left", "bar_left_front", "bar_right_front"];
    let thermometers = Thermometers::new(&rig, &nodes)?;
    let observe = |loads: &Loads| -> Result<_, Box<dyn Error>> {
        let state = model.full(loads)?;
        Ok(thermometers.observe(&state.temperatures, &state.motions)?)
    };
    let mut half_power = Loads::reference(&device);
    half_power
        .source_powers
        .iter_mut()
        .for_each(|power| *power *= 0.5);
    let estimator = DriftEstimator::fit(&[observe(&half_power)?, observe(&warmer)?], 0.1)?;
    let mut new = half_power.clone();
    new.ambient_temperature += 3.0;
    let new = observe(&new)?;
    let estimated = estimator.drift(&new.readings)?;
    let states = [observe(&half_power)?, observe(&warmer)?];
    let placement = Placement::best(&pairs[0].1, &states, &states, &scene, 0.1, 3)?;
    for set in &placement.sets {
        let places: Vec<f64> = set.thermometers.iter().map(|&it| it as f64).collect();
        lines.add("placement", &places);
        lines.add("placement.remaining", set.judgement.remaining().iter());
    }
    let conditions = Conditions {
        room: [288.0, 308.0],
        power: [0.7, 1.3],
        duration: 7200.0,
        states: 3,
    };
    let other = random_device(&device, 1)?;
    let other_model = LinearModel::new(&other, DATUM, &[])?;
    let other_rig = RigModel::new(&other, other_model.response())?;
    let other_thermometers = Thermometers::new(&other_rig, &nodes)?;
    let other_pair = StereoPair::new(&other_rig, "left", "right", MeasurementFrame::Datum)?;
    for run in Run::draw(&device, &Event::all(&device), &conditions, 1, 1)? {
        let states = run.observe(&other_model, &other_thermometers)?;
        let judgement = Judgement::new(&other_pair, &estimator, &states, &scene, 0.1)?;
        for part in [judgement.before, judgement.after, judgement.from_noise] {
            lines.add("judgement", part.iter());
        }
    }
    for bias in pairs[0].1.remaining_bias(&new.drifts, &estimated, &scene)? {
        lines.add("remaining_bias", bias.position.iter());
        lines.add("remaining_bias.epipolar", &[bias.epipolar_error]);
    }

    let scenario = Scenario::from_json(SCENARIO)?;
    let budget = Budget::new(&device, &scenario)?;
    for point in &budget.points {
        lines.add("budget.points", point.iter());
    }
    for load in &budget.loads {
        let name = format!("budget.{}", load.load);
        lines.add(&format!("{name}.change"), &[load.change]);
        lines.add_parts(&name, &load.bias);
    }
    lines.add_parts("budget.linear_total", &budget.linear_total);
    lines.add_field("budget.full", &budget.full);
    lines.add_field("budget.linearisation_error", &budget.linearisation_error);

    let switched_on = Scenario::from_json(SWITCHED_ON)?;
    let warm_up = WarmUp::new(&device, &switched_on)?;
    lines.add_field("warm_up.settled", &warm_up.settled);
    for step in &warm_up.steps {
        lines.add_field("warm_up.bias", &step.bias);
        lines.add_field("warm_up.to_come", &step.to_come);
    }

    let mut few_points = scenario.clone();
    few_points.volume.points = [2, 1, 1];
    few_points.volume.max = [
        few_points.volume.max[0],
        few_points.volume.min[1],
        few_points.volume.min[2],
    ];
    let plan = CompensationPlan {
        candidates: nodes.map(str::to_owned).to_vec(),
        most: 2,
        known_loads: Some(KnownLoads {
            ambient_noise: 0.2,
            power_noise: 0.1,
            memory: vec![600.0, 3600.0],
        }),
        noise: 0.1,
        conditions,
        model_runs: 2,
        runs: 1,
        devices: 10,
        seed: 1,
    };
    let study = CompensationStudy::new(&device, &few_points, &plan)?;
    for error in [&study.scenario, &study.all_events] {
        let spreads = error.nominal_model.iter().chain(&error.own_runs);
        for spread in spreads.chain([&error.before]) {
            lines.add("compensation.median", spread.median.iter());
            lines.add("compensation.one_in_ten", spread.one_in_ten.iter());
        }
    }

    let uncertainty = BudgetUncertainty::new(&device, &scenario, SAMPLING)?;
    lines.add("uncertainty.failed", &[f64::from(uncertainty.failed)]);
    lines.add_uncertain_bias("uncertainty.full", &uncertainty.full);
    for load in &uncertainty.loads {
        lines.add_uncertain_bias(&format!("uncertainty.{}", load.load), &load.bias);
    }

    // Natively on four threads, in a browser on one.
    let at_once = NonZeroUsize::new(4).ok_or("four is not zero")?;
    let uncertainty = WarmUpUncertainty::new(&device, &switched_on, SAMPLING, at_once)?;
    for step in &uncertainty.steps {
        lines.add_uncertain_bias(&format!("warm_up({} s)", step.time), &step.bias);
    }
    lines.add_uncertain_bias("warm_up(settled)", &uncertainty.settled);
    lines.add_uncertain_bias("warm_up(largest)", &uncertainty.largest);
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
