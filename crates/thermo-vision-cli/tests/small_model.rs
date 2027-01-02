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
//! No device here was looked at while the small model was made: its fields, options and equations were chosen with other seeds.

use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use nalgebra::Vector6;
use serde::{Deserialize, Serialize};
use thermo_fem::mesh::Mesh;
use thermo_vision_device::Device;
use thermo_vision_fem::{Estimate, MeshMap, MeshedDevice, MeshedModel, SmallModel, SmallOptions};
use thermo_vision_graph::{Prediction, PredictionOverTime, ThermalResponse};
use thermo_vision_study::{
    Sampling, Scenario, StudyError, TwoModels, WarmUp, WarmUpUncertainty, random_device,
};

/// The devices are the first ones from this seed on whose cameras the library accepts.
const FIRST_SEED: u64 = 201;
const DEVICES: usize = 8;

struct Example {
    name: &'static str,
    device: Device,
    map: MeshMap,
    mesh: Mesh,
    scenario: Scenario,
    /// Largest error of the depth, as a part of the largest one of the device over its warm-up.
    limit: f64,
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
    fn read(name: &'static str, scenario: &str, limit: f64) -> Self {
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
        }
    }

    fn both() -> [Self; 2] {
        [
            Self::read("closed-frame", "closed-frame-switched-on.json", 2e-4),
            Self::read("closed-housing", "closed-housing-full-power.json", 5e-3),
        ]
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

    fn small(&self) -> SmallModel {
        self.with_model(&self.device, |model| {
            SmallModel::new(model, SmallOptions::default()).expect("the example is good")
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
fn random_devices_of_both_examples() {
    for example in Example::both() {
        let small = example.small();
        let all = example.read_stored();
        assert_eq!(all.len(), DEVICES);
        let (mut errors, mut kelvins) = (vec![], vec![]);
        for (seed, full) in &all {
            let device = random_device(&example.device, *seed).unwrap();
            let found = example.course(&small, &device);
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
        let Estimate { best, rough } = example.course(&small, device);
        Ok([best, rough])
    };
    let nominal = example.course(&small, &example.device).best;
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
        let (response, settled, course) = full.course(&example.course(&small, &device).best.0);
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
        let nominal = example.course(&small, &example.device).best;
        let (point, points) = reported_point(example, &nominal);
        let next = AtomicUsize::new(0);
        let work = || {
            let mut found = vec![];
            while let Some(seed) = (FIRST..)
                .take(SEEDS)
                .nth(next.fetch_add(1, Ordering::Relaxed))
            {
                let device = random_device(&example.device, seed).unwrap();
                let fast = example.course(&small, &device).best;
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
    for example in &Example::both() {
        let small = example.small();
        let accepted = (FIRST_SEED..).filter_map(|seed| {
            let device = random_device(&example.device, seed).ok()?;
            let (response, settled, course) = example.course(&small, &device).best;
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
