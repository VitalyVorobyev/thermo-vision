//! The small model against the whole mesh, for the warm-up of random devices of both examples. Both are parts of this library, so this is a cross-check of the small
//! model and no evidence for what both assume.
//!
//! The whole mesh takes minutes for these devices. So its results are in `small_model/`, and one of them is computed again here. This makes all of them again:
//!
//! `cargo test --release -p thermo-vision-cli --test small_model -- --ignored make_the_stored_results`
//!
//! The intervals that follow from the small model are compared with devices on the whole mesh too. The long comparison is
//!
//! `cargo test --release -p thermo-vision-cli --test small_model -- --ignored --nocapture intervals_from_the_whole_mesh`
//!
//! What a correction from a few thermometers leaves is compared too, after each event that it can meet:
//!
//! `cargo test --release -p thermo-vision-cli --test small_model -- --ignored --nocapture what_a_correction_leaves`
//!
//! No device here was looked at while the small model was made: its fields, options and equations were chosen with other seeds.

use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use nalgebra::{Point3, Vector6};
use serde::{Deserialize, Serialize};
use serde_json::json;
use thermo_fem::mesh::Mesh;
use thermo_vision_device::{Device, VERSION};
use thermo_vision_fem::{
    Estimate, MeshMap, MeshedDevice, MeshedModel, SmallDevice, SmallModel, SmallOptions,
};
use thermo_vision_graph::{LoadPoint, Prediction, PredictionOverTime, ThermalResponse};
use thermo_vision_optics::RigModel;
use thermo_vision_study::{
    Conditions, DriftEstimator, Event, MeasurementFrame, ObservedState, Run, Sampling, Scenario,
    StereoPair, StudyError, Thermometers, TwoModels, WarmUp, WarmUpUncertainty, random_device,
};

/// The devices are the first ones from this seed on whose cameras the library accepts.
const FIRST_SEED: u64 = 201;
/// The same for the examples with glue. The devices from 201 on were in view when the number of elastic states was chosen.
const FIRST_GLUED_SEED: u64 = 301;
const DEVICES: usize = 8;

struct Example {
    name: &'static str,
    device: Device,
    map: MeshMap,
    mesh: Mesh,
    scenario: Scenario,
    /// Largest error of the depth of the devices with stored results, as a part of the largest one of the device over its warm-up.
    limit: f64,
    /// Smallest and largest power of a source in use, so that the scenario is inside.
    power: [f64; 2],
}

type Course = (ThermalResponse, Prediction, PredictionOverTime);

/// What the whole mesh gives for one device.
#[derive(Debug, Serialize, Deserialize)]
struct Full {
    reference: Vec<f64>,
    settled: State,
    course: Vec<State>,
}

/// Temperatures of the nodes in kelvin, and motions of the frames in radians and metres.
#[derive(Debug, Serialize, Deserialize)]
struct State {
    temperatures: Vec<f64>,
    motions: Vec<[f64; 6]>,
}

impl State {
    fn new(temperatures: &[f64], motions: &[Vector6<f64>]) -> Self {
        Self {
            temperatures: temperatures.to_vec(),
            motions: motions.iter().map(|motion| (*motion).into()).collect(),
        }
    }

    fn motions(&self) -> Vec<Vector6<f64>> {
        self.motions.iter().map(|&motion| motion.into()).collect()
    }
}

impl Example {
    fn read(name: &'static str, scenario: &str, limit: f64, power: [f64; 2]) -> Self {
        let path = |file: &str| {
            let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
            examples.join(file)
        };
        let text = |file: &str| std::fs::read_to_string(path(file)).expect("the example is there");
        Self {
            name,
            device: Device::from_json(&text(&format!("{name}.json"))).expect("the example is good"),
            map: MeshMap::from_json(&text(&format!("{name}-map.json")))
                .expect("the example is good"),
            mesh: thermo_fem_io::read_msh(path(&format!("{name}.msh")))
                .expect("the example is good"),
            scenario: Scenario::from_json(&text(scenario)).expect("the example is good"),
            limit,
            power,
        }
    }

    fn both() -> [Self; 2] {
        [
            Self::read(
                "closed-frame",
                "closed-frame-switched-on.json",
                2e-4,
                [0.5, 6.0],
            ),
            Self::read(
                "closed-housing",
                "closed-housing-full-power.json",
                5e-3,
                [0.5, 3.0],
            ),
        ]
    }

    /// Both, with some joints that are glued: the feet and heads of the spacers of the housing with epoxy, the feet of the frame with silicone. The ends of their
    /// ranges differ by more than a factor of ten.
    fn glued() -> [Self; 2] {
        let [frame, housing] = Self::both();
        let silicone = [1e11, 1e10];
        let epoxy = [2.7e13, 3.4e12];
        [
            frame.with_glue("closed-frame-glued", &["foot_left", "foot_right"], silicone),
            Self {
                // Without the additional devices for the joints, a device is above this.
                limit: 1e-3,
                ..housing.with_glue(
                    "closed-housing-glued",
                    &["spacer_feet", "spacer_heads"],
                    epoxy,
                )
            },
        ]
    }

    /// `stiffness` along the normal and along the faces in N/m³.
    fn with_glue(mut self, name: &'static str, joints: &[&str], stiffness: [f64; 2]) -> Self {
        let mut manifest =
            serde_json::to_value(self.device.manifest()).expect("the example is good");
        manifest["version"] = json!(VERSION);
        let [normal, tangential] = stiffness.map(|value| {
            json!({ "value": value, "range": [value / 4.0, value * 4.0], "distribution": "lognormal",
                "source": { "kind": "assumed", "reference": "glue for a test" } })
        });
        let couplings = manifest["thermal"]["couplings"]
            .as_array_mut()
            .expect("the example is good");
        for coupling in couplings {
            if joints.iter().any(|joint| coupling["id"] == *joint) {
                coupling["holds"] =
                    json!({ "kind": "layer", "normal": normal, "tangential": tangential });
            }
        }
        self.device = Device::from_json(&manifest.to_string()).expect("the example is good");
        self.name = name;
        self
    }

    fn is_glued(&self) -> bool {
        self.name.ends_with("-glued")
    }

    fn all() -> impl Iterator<Item = Self> {
        Self::both().into_iter().chain(Self::glued())
    }

    fn times(&self) -> &[f64] {
        &self
            .scenario
            .history
            .as_ref()
            .expect("the example is good")
            .times
    }

    fn with_model<T>(&self, device: &Device, run: impl FnOnce(&MeshedModel<'_>) -> T) -> T {
        let meshed = MeshedDevice::new(device, &self.map, &self.mesh).expect("the example is good");
        let datum = self.scenario.datum(device).expect("the example is good");
        run(&MeshedModel::new(&meshed, datum).expect("the example is good"))
    }

    /// The results at the first `times` of the scenario.
    fn full(&self, device: &Device, times: usize) -> Full {
        let loads = self.scenario.loads_of(device).expect("the example is good");
        let history = self
            .scenario
            .history_of(device)
            .expect("the example is good");
        self.with_model(device, |model| {
            let settled = model.full(&loads).expect("the example is good").prediction;
            let course = model
                .full_over_time(&history, &self.times()[..times])
                .expect("the example is good");
            let states = course.temperatures.iter().zip(&course.motions);
            Full {
                reference: model.response().reference_temperatures.clone(),
                settled: State::new(&settled.temperatures, &settled.motions),
                course: states.map(|(t, m)| State::new(t, m)).collect(),
            }
        })
    }

    /// Made once for all tests, since it takes seconds.
    fn small(&self) -> &'static SmallModel {
        static MADE: [OnceLock<SmallModel>; 4] = [const { OnceLock::new() }; 4];
        let place =
            usize::from(self.name.starts_with("closed-housing")) + 2 * usize::from(self.is_glued());
        let made = &MADE[place];
        made.get_or_init(|| {
            self.with_model(&self.device, |model| {
                SmallModel::new(model, SmallOptions::default()).expect("the example is good")
            })
        })
    }

    fn course(&self, small: &SmallModel, device: &Device) -> Estimate<Course> {
        let loads = self.scenario.loads_of(device).expect("the example is good");
        let history = self
            .scenario
            .history_of(device)
            .expect("the example is good");
        let found = small.over_time(device, &loads, &history, self.times());
        found.expect("the example is good")
    }

    /// Error of the depth at each point, at each time and in the settled state. `None` if the cameras of the device are not possible.
    fn depths(
        &self,
        device: &Device,
        response: &ThermalResponse,
        settled: Prediction,
        course: PredictionOverTime,
    ) -> Option<Vec<f64>> {
        let warm_up = WarmUp::of_course(device, &self.scenario, response, settled, course).ok()?;
        let steps = warm_up.steps.iter().map(|step| &step.bias);
        let points = steps
            .chain([&warm_up.settled])
            .flat_map(|field| &field.bias);
        Some(points.map(|bias| bias.position.z).collect())
    }

    fn stored(&self) -> PathBuf {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/small_model");
        folder.join(format!("{}.json", self.name))
    }

    fn read_stored(&self) -> BTreeMap<u64, Full> {
        let text = std::fs::read_to_string(self.stored()).expect("the results are there");
        serde_json::from_str(&text).expect("the example is good")
    }
}

fn largest(one: &[f64], other: &[f64]) -> f64 {
    assert_eq!(one.len(), other.len());
    let pairs = one.iter().zip(other);
    pairs.map(|(a, b)| (a - b).abs()).fold(0.0, f64::max)
}

/// Every device stays within the limit, and the difference between the two small models covers the error of the depth and of the temperatures.
#[test]
fn random_devices_of_all_examples() {
    for example in Example::all() {
        let small = example.small();
        let all = example.read_stored();
        assert_eq!(all.len(), DEVICES);
        let (mut errors, mut kelvins) = (vec![], vec![]);
        for (seed, full) in &all {
            let device = random_device(&example.device, *seed).unwrap();
            let found = example.course(small, &device);
            let depths = |(response, settled, course): &Course| {
                let found = example.depths(&device, response, settled.clone(), course.clone());
                found.expect("the device was accepted before")
            };
            let temperatures = |(response, settled, course): &Course| {
                let all = course.temperatures.iter().flatten();
                let all = all.chain(&settled.temperatures);
                let all = all.chain(&response.reference_temperatures);
                all.copied().collect::<Vec<f64>>()
            };
            let expected = full.course(&found.best.0);

            let [best, rough, full] = [&found.best, &found.rough, &expected].map(depths);
            let size = full
                .iter()
                .fold(0.0_f64, |size, depth| size.max(depth.abs()));
            let (error, estimate) = (largest(&best, &full), largest(&best, &rough));
            let [best, rough, full] = [&found.best, &found.rough, &expected].map(temperatures);
            let (kelvin, kelvin_estimate) = (largest(&best, &full), largest(&best, &rough));
            println!(
                "{} {seed}: depth {:.3} % of {:.0} µm, estimate {:.3} %; temperature {:.1} mK, estimate {:.1} mK",
                example.name,
                100.0 * error / size,
                1e6 * size,
                100.0 * estimate / size,
                1e3 * kelvin,
                1e3 * kelvin_estimate
            );
            assert!(error < example.limit * size);
            assert!(error < estimate && kelvin < kelvin_estimate);
            errors.push(100.0 * error / size);
            kelvins.push(1e3 * kelvin);
        }
        errors.sort_by(f64::total_cmp);
        let worst_kelvin = kelvins.iter().copied().fold(0.0, f64::max);
        println!("{}: {errors:.3?} %, {worst_kelvin:.1} mK", example.name);
    }
}

/// The depth error that a correction leaves of a device, by the small model and by the whole mesh.
struct Left {
    /// The root mean square of the depth error that is left, by both.
    both: [f64; 2],
    /// The root mean square of the difference of what is left, and what the small model estimates for it.
    apart: f64,
    estimate: f64,
}

/// Standard deviation of a reading in kelvin.
const NOISE: f64 = 0.05;

/// The best four places that `compensate` finds on the mesh of both examples, in these conditions.
const CHOSEN: [&[&str]; 2] = [
    &["base", "post_left", "post_right", "beam"],
    &["lid", "board", "housing_left", "housing_right"],
];

/// Both models may be apart by this in what a correction leaves, in metres. The largest difference is 0.023 µm for the closed frame and 0.32 µm for the closed
/// housing, over the scenario and all events.
const MOST_APART: [f64; 2] = [5e-8, 5e-7];

impl Example {
    /// What the device meets in use, as in the book. The power of a source is a part of its reference power.
    fn conditions(&self, states: u32) -> Conditions {
        Conditions {
            room: [288.15, 308.15],
            power: self.power,
            duration: 14_400.0,
            states,
        }
    }
}

/// A correction of one device, fitted to runs of this device by the small model.
struct Corrected<'a> {
    example: &'a Example,
    device: &'a Device,
    small: SmallDevice<'a>,
    nodes: &'a [&'a str],
    estimator: DriftEstimator,
}

impl<'a> Corrected<'a> {
    fn new(
        example: &'a Example,
        small: &'a SmallModel,
        device: &'a Device,
        seed: u64,
        nodes: &'a [&'a str],
    ) -> Self {
        let small = small.device(device).expect("the example is good");
        let events = Event::all(&example.device);
        let runs = Run::draw(&example.device, &events, &example.conditions(8), 2, seed)
            .expect("the example is good");
        let states = runs.iter().flat_map(|run| {
            let course = small
                .over_time(&run.history, &run.times)
                .expect("the example is good")
                .best;
            seen(device, small.response().best, &course, nodes)
        });
        let estimator =
            DriftEstimator::fit(&states.collect::<Vec<_>>(), NOISE).expect("the example is good");
        Self {
            example,
            device,
            small,
            nodes,
            estimator,
        }
    }

    /// What is left in a run that the whole mesh has followed. It is computed with the full geometry, and not to first order as in the study.
    fn left(
        &self,
        history: &[LoadPoint],
        times: &[f64],
        response: &ThermalResponse,
        whole: &PredictionOverTime,
    ) -> Left {
        let Estimate { best, rough } = self.small.response();
        let rig = RigModel::new(self.device, best).expect("the example is good");
        let cameras = &self.example.scenario.cameras;
        let frame = MeasurementFrame::FirstCamera;
        let pair = StereoPair::new(&rig, &cameras.first, &cameras.second, frame)
            .expect("the example is good");
        let [low, high] = [
            self.example.scenario.volume.min,
            self.example.scenario.volume.max,
        ];
        let corners = (0..8).map(|corner| {
            Point3::from([0, 1, 2].map(|axis| match corner >> axis & 1 {
                0 => low[axis],
                _ => high[axis],
            }))
        });
        let corners: Vec<Point3<f64>> = corners.collect();
        let of = |response, course| -> Vec<f64> {
            let states = seen(self.device, response, course, self.nodes);
            let depths = states.iter().flat_map(|state| {
                let estimated = self
                    .estimator
                    .drift(&state.readings)
                    .expect("the example is good");
                let left = pair.remaining_bias(&state.drifts, &estimated, &corners);
                left.expect("the example is good")
                    .into_iter()
                    .map(|bias| bias.position.z)
            });
            depths.collect()
        };
        let course = self
            .small
            .over_time(history, times)
            .expect("the example is good");
        let whole = of(response, whole);
        let (best, rough) = (of(best, &course.best), of(rough, &course.rough));
        let size = |errors: &[f64]| {
            let squares: f64 = errors.iter().map(|error| error * error).sum();
            (squares / errors.len() as f64).sqrt()
        };
        let apart = |other: &[f64]| {
            let pairs = best.iter().zip(other);
            size(&pairs.map(|(one, other)| one - other).collect::<Vec<_>>())
        };
        Left {
            both: [size(&best), size(&whole)],
            apart: apart(&whole),
            estimate: apart(&rough),
        }
    }
}

/// The states of a device with its readings at some nodes.
fn seen(
    device: &Device,
    response: &ThermalResponse,
    course: &PredictionOverTime,
    nodes: &[&str],
) -> Vec<ObservedState> {
    let rig = RigModel::new(device, response).expect("the example is good");
    let thermometers = Thermometers::new(&rig, nodes).expect("the example is good");
    let states = course.temperatures.iter().zip(&course.motions);
    let states = states.map(|(temperatures, motions)| thermometers.observe(temperatures, motions));
    states
        .collect::<Result<_, _>>()
        .expect("the example is good")
}

impl Left {
    fn print(&self, name: &str) {
        let [small, whole] = self.both;
        println!(
            "{name}: {:.3} µm left by the small model, {:.3} µm by the whole mesh; apart {:.4} µm ({:.2} %), estimate {:.4} µm",
            1e6 * small,
            1e6 * whole,
            1e6 * self.apart,
            100.0 * self.apart / whole,
            1e6 * self.estimate
        );
    }

    /// Checks it against a limit in metres for this example, and against a part of what is left for this device.
    #[track_caller]
    fn check(&self, name: &str, limit: f64, part: f64) {
        let [small, whole] = self.both;
        assert!(self.apart < limit, "{name}");
        assert!(self.apart < part * whole, "{name}");
        assert!((small - whole).abs() <= self.apart * (1.0 + 1e-9));
        // The estimate is no bound. Differences of up to 12 nm exceed it for devices of the closed frame. The report does not count what is below 10 nm.
        assert!(self.apart < self.estimate.max(1.5e-8), "{name}");
    }
}

/// What a correction leaves is much smaller than the error itself, so the error of the small model weighs more there. Here it is, for some of the devices whose
/// warm-up by the whole mesh is stored.
#[test]
fn what_a_correction_leaves() {
    what_is_left_of([8, 2]);
}

#[test]
#[ignore = "takes a minute"]
fn what_a_correction_leaves_of_all_devices() {
    what_is_left_of([DEVICES; 2]);
}

fn what_is_left_of(devices: [usize; 2]) {
    let cases = Example::both().into_iter().zip(CHOSEN).zip(devices);
    for (((example, nodes), devices), limit) in cases.zip(MOST_APART) {
        let example = &example;
        let small = example.small();
        for (seed, full) in example.read_stored().iter().take(devices) {
            let device = random_device(&example.device, *seed).expect("the example is good");
            let corrected = Corrected::new(example, small, &device, *seed, nodes);
            let (response, _, course) = full.course(corrected.small.response().best);
            let history = example
                .scenario
                .history_of(&device)
                .expect("the example is good");
            let left = corrected.left(&history, example.times(), &response, &course);
            let name = format!("{} {seed}", example.name);
            left.print(&name);
            // The limit of the report.
            left.check(&name, limit, 0.1);
            // Over the whole scenario, no device exceeds it.
            assert!(left.apart < left.estimate, "{name}");
        }
    }
}

/// The same after each event that a correction can meet, and not only in the scenario: the room changes, or a single source goes on or off.
#[test]
#[ignore = "takes half an hour or more"]
fn what_a_correction_leaves_after_each_event() {
    const AT_ONCE: usize = 4;
    const FIRST: u64 = 7001;
    let cases = Example::both().into_iter().zip(CHOSEN).zip([4, 2]);
    for (((example, nodes), devices), limit) in cases.zip(MOST_APART) {
        let example = &example;
        let small = example.small();
        let events = Event::all(&example.device);
        let accepted = (FIRST..).filter_map(|seed| {
            let device = random_device(&example.device, seed).unwrap();
            let response = small.response(&device).unwrap().best;
            // Whether its cameras are possible.
            let is_good = RigModel::new(&device, &response).is_ok();
            is_good.then_some((seed, device))
        });
        let devices: Vec<(u64, Device)> = accepted.take(devices).collect();
        let pairs = devices
            .iter()
            .flat_map(|(seed, device)| events.iter().map(move |event| (*seed, device, event)));
        let pairs: Vec<(u64, &Device, &Event)> = pairs.collect();
        let next = AtomicUsize::new(0);
        let work = || {
            let mut found = vec![];
            while let Some(&(seed, device, event)) = pairs.get(next.fetch_add(1, Ordering::Relaxed))
            {
                let one = std::slice::from_ref(event);
                // Other runs than those of the fit, and looked at as densely as in a study.
                let run = Run::draw(
                    &example.device,
                    one,
                    &example.conditions(29),
                    1,
                    seed + 1000,
                );
                let run = &run.unwrap()[0];
                let (response, course) = example.with_model(device, |model| {
                    let course = model.full_over_time(&run.history, &run.times).unwrap();
                    (model.response().clone(), course)
                });
                let corrected = Corrected::new(example, small, device, seed, nodes);
                let left = corrected.left(&run.history, &run.times, &response, &course);
                found.push((format!("{} {seed} {event:?}", example.name), left));
            }
            found
        };
        let mut all: Vec<(String, Left)> = thread::scope(|scope| {
            let workers: Vec<_> = (0..AT_ONCE).map(|_| scope.spawn(work)).collect();
            let found = workers.into_iter().flat_map(|it| it.join().unwrap());
            found.collect()
        });
        all.sort_by(|one, other| one.0.cmp(&other.0));
        for (name, left) in &all {
            left.print(name);
        }
        let above = all.iter().filter(|(_, left)| left.apart > left.estimate);
        println!(
            "{}: {} of {} above the estimate",
            example.name,
            above.count(),
            all.len()
        );
        for (name, left) in &all {
            // The report divides by the median of many devices, which is some micrometres for each event. One of these devices has only 0.5 µm left after a change of the
            // room, and there the difference of 0.08 µm is 15 %.
            left.check(name, limit, 0.2);
        }
    }
}

/// Position of the point of an interval among the depths of a device at one time, and their number.
fn reported_point(example: &Example, nominal: &Course) -> (usize, usize) {
    let (response, settled, course) = nominal.clone();
    let warm_up = WarmUp::of_course(
        &example.device,
        &example.scenario,
        &response,
        settled,
        course,
    );
    let warm_up = warm_up.expect("the example is good");
    (warm_up.worst_point, warm_up.points.len())
}

impl Full {
    /// The response belongs to the same device. Its influence of single loads does not matter here.
    fn course(&self, like: &ThermalResponse) -> Course {
        let temperatures = self.course.iter().map(|state| state.temperatures.clone());
        let motions = self.course.iter().map(State::motions);
        let course = PredictionOverTime::new(temperatures.collect(), motions.collect(), vec![]);
        let settled = self.settled.temperatures.clone();
        let response = ThermalResponse {
            reference_temperatures: self.reference.clone(),
            ..like.clone()
        };
        (
            response,
            Prediction::new(settled, self.settled.motions(), vec![]),
            course,
        )
    }
}

/// The devices of the whole mesh lie in the intervals of the small model, and fill them.
#[test]
fn a_few_devices_in_the_intervals() {
    let [example, _] = Example::both();
    let small = example.small();
    let fast = |device: &Device| {
        let Estimate { best, rough } = example.course(small, device);
        Ok([best, rough])
    };
    let nominal = example.course(small, &example.device).best;
    let (point, points) = reported_point(&example, &nominal);
    let models = TwoModels {
        nominal,
        fast,
        slow: |_: &Device| -> Result<Course, StudyError> { unreachable!("nothing is checked") },
        checks: 0,
        fast_at_once: thread::available_parallelism().unwrap_or(NonZeroUsize::MIN),
        slow_at_once: NonZeroUsize::MIN,
    };
    let few = Sampling {
        samples: 150,
        seed: 1,
    };
    let found =
        WarmUpUncertainty::of_models(&example.device, &example.scenario, few, &models).unwrap();

    let all = example.read_stored();
    let depths = all.iter().map(|(seed, full)| {
        let device = random_device(&example.device, *seed).unwrap();
        let (response, settled, course) = full.course(&example.course(small, &device).best.0);
        example
            .depths(&device, &response, settled, course)
            .expect("the device was accepted before")
    });
    let depths: Vec<Vec<f64>> = depths.collect();
    let states = found.steps.iter().map(|step| &step.bias);
    for (at, bias) in states.chain([&found.settled]).enumerate() {
        let [low, high] = bias.position[2].interval;
        let mut there: Vec<f64> = depths.iter().map(|all| all[at * points + point]).collect();
        there.sort_by(f64::total_cmp);
        let inside = there.iter().filter(|&&one| low <= one && one <= high);
        let inside = inside.count();
        let spread = (there[DEVICES - 1] - there[0]) / (high - low);
        println!("state {at}: {inside} of {DEVICES} inside, they cover {spread:.2} of the width");
        // Each device is inside with a probability of 95 %, so more than two are outside in 0.6 % of all cases. The range of eight normal numbers
        // is 2.8 standard deviations on average, 0.7 of the width, and less than 0.3 or more than 1.35 in 1 % of all cases.
        assert!(inside >= DEVICES - 2);
        assert!(0.3 < spread && spread < 1.35, "{spread}");
    }
}

/// The part `p` of the distribution lies below it, as in the intervals of the library.
fn quantile(sorted: &[f64], p: f64) -> f64 {
    let rank = p * (sorted.len() + 1) as f64;
    let (below, part) = (rank.floor() as usize, rank.fract());
    sorted[below - 1] + part * (sorted[below] - sorted[below - 1])
}

/// The same random devices by both models: how far the ends of the intervals of the depth are apart. Over time for the closed frame, and settled for both.
#[test]
#[ignore = "takes half an hour or more"]
fn intervals_from_the_whole_mesh() {
    const FIRST: u64 = 5000;
    const SEEDS: usize = 160;
    const AT_ONCE: usize = 4;
    for (example, over_time) in Example::both().iter().zip([true, false]) {
        let small = example.small();
        let times = if over_time { example.times().len() } else { 0 };
        let nominal = example.course(small, &example.device).best;
        let (point, points) = reported_point(example, &nominal);
        let next = AtomicUsize::new(0);
        let work = || {
            let mut found = vec![];
            while let Some(seed) = (FIRST..)
                .take(SEEDS)
                .nth(next.fetch_add(1, Ordering::Relaxed))
            {
                let device = random_device(&example.device, seed).unwrap();
                let fast = example.course(small, &device).best;
                let Some(fast_depths) =
                    example.depths(&device, &fast.0, fast.1.clone(), fast.2.clone())
                else {
                    continue;
                };
                let slow = example.full(&device, times);
                // What was not computed is not compared.
                let (response, settled, mut course) = slow.course(&fast.0);
                for at in times..example.times().len() {
                    course.temperatures.push(fast.2.temperatures[at].clone());
                    course.motions.push(fast.2.motions[at].clone());
                }
                let slow_depths = example.depths(&device, &response, settled, course);
                let slow_depths = slow_depths.expect("its cameras are possible");
                found.push((seed, fast_depths, slow_depths));
            }
            found
        };
        let mut all: Vec<_> = thread::scope(|scope| {
            let workers: Vec<_> = (0..AT_ONCE).map(|_| scope.spawn(work)).collect();
            let found = workers.into_iter().flat_map(|it| it.join().unwrap());
            found.collect()
        });
        all.sort_by_key(|(seed, ..)| *seed);
        let last = example.times().len();
        for at in (0..times).chain([last]) {
            let pick = |depths: &[f64]| depths[at * points + point];
            let (mut fast, mut slow): (Vec<f64>, Vec<f64>) = (all.iter())
                .map(|(_, fast, slow)| (pick(fast), pick(slow)))
                .unzip();
            let single = largest(&fast, &slow);
            fast.sort_by(f64::total_cmp);
            slow.sort_by(f64::total_cmp);
            let [fast, slow] =
                [fast, slow].map(|all| [0.025, 0.975].map(|p| 1e6 * quantile(&all, p)));
            let width = slow[1] - slow[0];
            let off = largest(&fast, &slow) / width;
            println!(
                "{} {}: {} devices, small {fast:.2?}, mesh {slow:.2?} µm; ends {:.3} %, one device {:.3} % of the width",
                example.name,
                example
                    .times()
                    .get(at)
                    .map_or("settled".to_owned(), |time| format!("{time} s")),
                all.len(),
                100.0 * off,
                1e8 * single / width,
            );
            assert!(off < 0.01);
        }
    }
}

/// The settled state of many devices by both models: the largest error of the depth, as a part of the largest depth error of the device over its warm-up, and how many
/// devices have a larger error than the estimate. These numbers are in the book. The estimate does not cover every device, so their number is printed and not checked.
#[test]
#[ignore = "takes ten minutes"]
fn settled_devices() {
    const FIRST: u64 = 95001;
    const SEEDS: u64 = 60;
    // Each one needs a gigabyte for the closed housing.
    const AT_ONCE: usize = 2;
    // Among so many devices, some are farther off than the eight with stored results.
    for (example, limit) in Example::all().zip([2e-4, 5e-3, 2e-4, 5e-3]) {
        let example = &example;
        let small = example.small();
        let next = AtomicUsize::new(0);
        let work = || {
            let mut found = vec![];
            while let Some(seed) = (FIRST..FIRST + SEEDS).nth(next.fetch_add(1, Ordering::Relaxed))
            {
                let device = random_device(&example.device, seed).unwrap();
                let course = example.course(small, &device);
                let depths = |(response, settled, course): &Course| {
                    example.depths(&device, response, settled.clone(), course.clone())
                };
                let (Some(best), Some(rough)) = (depths(&course.best), depths(&course.rough))
                else {
                    continue;
                };
                // The settled state is the last one.
                let from = best.len() - best.len() / (example.times().len() + 1);
                let mut whole = course.best.clone();
                whole.1 = example.with_model(&device, |model| {
                    let loads = example.scenario.loads_of(&device).unwrap();
                    model.full(&loads).unwrap().prediction
                });
                let whole = depths(&whole).expect("its cameras are possible");
                let size = best
                    .iter()
                    .fold(0.0_f64, |size, depth| size.max(depth.abs()));
                let error = largest(&best[from..], &whole[from..]) / size;
                found.push((error, largest(&best[from..], &rough[from..]) / size, seed));
            }
            found
        };
        let mut all: Vec<(f64, f64, u64)> = thread::scope(|scope| {
            let workers: Vec<_> = (0..AT_ONCE).map(|_| scope.spawn(work)).collect();
            let found = workers.into_iter().flat_map(|it| it.join().unwrap());
            found.collect()
        });
        all.sort_by(|one, other| one.0.total_cmp(&other.0));
        let above = all.iter().filter(|(error, estimate, _)| error > estimate);
        let above: Vec<_> = above.collect();
        let (worst, _, seed) = all[all.len() - 1];
        let mut estimates: Vec<f64> = all.iter().map(|one| one.1).collect();
        estimates.sort_by(f64::total_cmp);
        println!(
            "{}: {} devices, error {:.4} % and {:.4} % ({seed}), estimate {:.4} % and {:.4} %; {} above it: {above:?}",
            example.name,
            all.len(),
            100.0 * all[all.len() / 2].0,
            100.0 * worst,
            100.0 * estimates[all.len() / 2],
            100.0 * estimates[all.len() - 1],
            above.len(),
        );
        assert!(worst < limit);
    }
}

/// The stored results are those of the library: the reference state, the settled one and the first minute of one of them.
#[test]
fn a_stored_result() {
    let [example, _] = Example::both();
    let all = example.read_stored();
    let (seed, stored) = all.first_key_value().unwrap();
    let device = random_device(&example.device, *seed).unwrap();
    let times = example.times().partition_point(|&time| time <= 60.0);
    let found = example.full(&device, times);
    // Another platform rounds differently. The steps of the solver in time can then differ too, whose error is 1e-5 K.
    assert!(largest(&found.reference, &stored.reference) < 1e-7);
    for (found, stored, limit) in std::iter::once((&found.settled, &stored.settled, 1e-7)).chain(
        found
            .course
            .iter()
            .zip(&stored.course)
            .map(|(a, b)| (a, b, 1e-5)),
    ) {
        let off = largest(&found.temperatures, &stored.temperatures);
        println!("{off:.1e} K");
        assert!(off < limit);
        for (found, stored) in found.motions.iter().zip(&stored.motions) {
            // At most some tens of micrometres per kelvin.
            assert!(largest(found, stored) < 1e-4 * limit);
        }
    }
}

/// Any device that can be drawn is accepted, and finds its reference state.
#[test]
fn no_random_device_is_refused() {
    let [example, _] = Example::both();
    let small = example.small();
    for seed in 1000..1200 {
        let device = random_device(&example.device, seed).unwrap();
        if let Err(error) = small.response(&device) {
            panic!("{seed}: {error}");
        }
    }
}

/// Computes what the other tests read.
#[test]
#[ignore = "takes ten minutes or more and writes the results of the whole mesh"]
fn make_the_stored_results() {
    const AT_ONCE: usize = 4;
    for example in &Example::all().collect::<Vec<_>>() {
        let small = example.small();
        let first = if example.is_glued() {
            FIRST_GLUED_SEED
        } else {
            FIRST_SEED
        };
        let accepted = (first..).filter_map(|seed| {
            let device = random_device(&example.device, seed).ok()?;
            let (response, settled, course) = example.course(small, &device).best;
            // Whether its cameras are possible does not depend on the temperatures.
            example.depths(&device, &response, settled, course)?;
            Some((seed, device))
        });
        let devices: Vec<(u64, Device)> = accepted.take(DEVICES).collect();
        let mut all = BTreeMap::new();
        for some in devices.chunks(AT_ONCE) {
            thread::scope(|scope| {
                let runs: Vec<_> = some
                    .iter()
                    .map(|(seed, device)| {
                        let run = || example.full(device, example.times().len());
                        (*seed, scope.spawn(run))
                    })
                    .collect();
                all.extend(
                    runs.into_iter()
                        .map(|(seed, run)| (seed, run.join().unwrap())),
                );
            });
        }
        let text = serde_json::to_string(&all).unwrap();
        std::fs::create_dir_all(example.stored().parent().unwrap()).unwrap();
        std::fs::write(example.stored(), text + "\n").unwrap();
    }
}
