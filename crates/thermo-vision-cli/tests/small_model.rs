//! The small model against the whole mesh, for the warm-up of random devices of both examples. Both are parts of this library, so this is a cross-check of the small
//! model and no evidence for what both assume.
//!
//! The whole mesh takes minutes for these devices. So its results are in `small_model/`, and one of them is computed again here. This makes all of them again:
//!
//! `cargo test --release -p thermo-vision-cli --test small_model -- --ignored`
//!
//! No device here was looked at while the small model was made: its fields, options and equations were chosen with other seeds.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::thread;

use nalgebra::Vector6;
use serde::{Deserialize, Serialize};
use thermo_fem::mesh::Mesh;
use thermo_vision_device::Device;
use thermo_vision_fem::{Estimate, MeshMap, MeshedDevice, MeshedModel, SmallModel, SmallOptions};
use thermo_vision_graph::{Prediction, PredictionOverTime, ThermalResponse};
use thermo_vision_study::{Scenario, WarmUp, random_device};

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
            let course = PredictionOverTime::new(
                full.course
                    .iter()
                    .map(|state| state.temperatures.clone())
                    .collect(),
                full.course.iter().map(State::motions).collect(),
                vec![],
            );
            let settled = Prediction::new(
                full.settled.temperatures.clone(),
                full.settled.motions(),
                vec![],
            );
            let response = ThermalResponse {
                reference_temperatures: full.reference.clone(),
                ..found.best.0.clone()
            };
            let expected = (response, settled, course);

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
