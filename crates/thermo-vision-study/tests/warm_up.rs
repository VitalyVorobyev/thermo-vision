//! The error of a scenario over time. Evidence of kind A.

use nalgebra::Point3;
use thermo_vision_device::Device;
use thermo_vision_graph::{
    LinearModel, LoadPoint, Loads, MechanicalTree, PredictionOverTime, ThermalNetwork,
    ThermalResponse, Warning,
};
use thermo_vision_optics::RigModel;
use thermo_vision_study::{
    BiasField, Budget, History, LoadsAtTime, MeasurementFrame, NewLoads, Scenario, ScenarioFrame,
    SourcePower, StereoPair, StudyError, WarmUp,
};

const DEVICE: &str = include_str!("../../../examples/stereo-rig.json");
const SWITCHED_ON: &str = include_str!("../../../examples/stereo-rig-switched-on.json");

fn device() -> Device {
    Device::from_json(DEVICE).expect("the example is valid")
}

/// All heat sources go on at time 0, in the room of the calibration.
fn switched_on() -> Scenario {
    Scenario::from_json(SWITCHED_ON).expect("the example has the right form")
}

/// The room gets warmer by 8 K within two hours, and the board gets another power on the way. At the end, one camera is
/// switched off.
fn a_day() -> Scenario {
    let mut scenario = switched_on();
    let entry = |time: f64, temperature: f64, board: f64| LoadsAtTime {
        time,
        loads: NewLoads {
            ambient_temperature: Some(temperature),
            sources: vec![source("board", board)],
        },
    };
    scenario.loads = NewLoads {
        ambient_temperature: Some(304.0),
        sources: vec![source("camera_left", 0.0)],
    };
    scenario.history = Some(History {
        before: vec![
            entry(-100.0, 296.0, 5.0),
            entry(3500.0, 300.0, 5.0),
            entry(3500.0, 300.0, 9.0),
            entry(7100.0, 304.0, 9.0),
        ],
        times: vec![-100.0, 1000.0, 3500.0, 5000.0, 7100.0, 9000.0],
    });
    scenario
}

fn source(source: &str, power: f64) -> SourcePower {
    SourcePower {
        source: source.to_owned(),
        power,
    }
}

fn seen_from(scenario: &Scenario, frame: &str) -> Scenario {
    let mut scenario = scenario.clone();
    scenario.frame = ScenarioFrame::Device {
        frame: frame.to_owned(),
    };
    scenario
}

fn warm_up(scenario: &Scenario) -> WarmUp {
    WarmUp::new(&device(), scenario).expect("the scenario has a warm-up")
}

/// The largest difference of two fields in metres and in pixels.
fn difference(a: &BiasField, b: &BiasField) -> [f64; 2] {
    assert_eq!(a.bias.len(), b.bias.len());
    let pairs = a.bias.iter().zip(&b.bias).map(|(a, b)| *a - *b);
    let position = pairs.clone().map(|pair| pair.position.norm());
    let epipolar = pairs.map(|pair| pair.epipolar_error.abs());
    [position.fold(0.0, f64::max), epipolar.fold(0.0, f64::max)]
}

/// It begins at the budget of the first loads and ends at that of the last ones.
#[test]
fn both_ends_are_budgets() {
    for scenario in [switched_on(), seen_from(&a_day(), "housing_seat_left")] {
        let mut scenario = scenario;
        let history = scenario.history.as_mut().unwrap();
        let first = history.before[0].clone();
        history.times = vec![first.time, 1e7];
        let warm_up = warm_up(&scenario);

        let end = Budget::new(&device(), &scenario).unwrap();
        assert_eq!(warm_up.settled, end.full);
        assert_eq!(warm_up.points, end.points);
        scenario.loads = first.loads;
        let start = Budget::new(&device(), &scenario).unwrap();

        for (step, budget) in warm_up.steps.iter().zip([&start, &end]) {
            let [position, epipolar] = difference(&step.bias, &budget.full);
            // The steps in time are accurate to about 1e-5 K, and the example has about 30 µm/K.
            assert!(
                position < 1e-9 && epipolar < 1e-6,
                "{position:e} {epipolar:e}"
            );
        }
        assert!(start.full.worst.norm() > 1e-6, "{}", start.full.worst);
    }
}

/// The same from the single models: temperatures over time, motions against another datum, drift, measured points.
#[test]
fn the_steps_one_by_one() {
    let device = device();
    for scenario in [switched_on(), a_day()] {
        for frame in [None, Some("housing_seat_left")] {
            let scenario = frame.map_or(scenario.clone(), |frame| seen_from(&scenario, frame));
            let found = warm_up(&scenario);

            let absolute = |new: &NewLoads| {
                let mut loads = Loads::reference(&device);
                if let Some(temperature) = new.ambient_temperature {
                    loads.ambient_temperature = temperature;
                }
                let sources = &device.manifest().thermal.sources;
                for (power, source) in loads.source_powers.iter_mut().zip(sources) {
                    for new in new.sources.iter().filter(|new| new.source == source.id) {
                        *power = new.power;
                    }
                }
                loads
            };
            let history = scenario.history.as_ref().unwrap();
            let point = |time: f64, loads: &NewLoads| LoadPoint {
                time,
                loads: absolute(loads),
            };
            let mut points: Vec<_> = history
                .before
                .iter()
                .map(|entry| point(entry.time, &entry.loads))
                .collect();
            points.push(point(history.before.last().unwrap().time, &scenario.loads));

            let network = ThermalNetwork::new(&device);
            let initial = network.steady(&points[0].loads).unwrap().temperatures;
            let course = network
                .transient(&initial, &points, &history.times)
                .unwrap();
            // For the frame of the first camera, any datum gives the same.
            let datum = frame.unwrap_or("housing_seat_right");
            let model = LinearModel::new(&device, datum, &[]).unwrap();
            let reference = &model.response().reference_temperatures;
            let tree = MechanicalTree::new(&device).unwrap();
            let rig = RigModel::new(&device, model.response()).unwrap();
            let frame = frame.map_or(MeasurementFrame::FirstCamera, |_| MeasurementFrame::Datum);
            let pair = StereoPair::new(&rig, "left", "right", frame).unwrap();

            assert_eq!(found.steps.len(), history.times.len());
            for (step, temperatures) in found.steps.iter().zip(&course.temperatures) {
                let changes = temperatures.iter().zip(reference);
                let changes: Vec<f64> = changes.map(|(now, then)| now - then).collect();
                let motions = tree.motions(&changes, datum).unwrap();
                let drifts = rig.drift(&changes, &motions).unwrap();
                let expected = pair.bias(&drifts, &found.points).unwrap();
                for (found, expected) in step.bias.bias.iter().zip(expected) {
                    let error = (*found - expected).position.norm();
                    assert!(error < 1e-14, "{error:e}");
                }
                let ends = found.settled.bias.iter().zip(&step.bias.bias);
                for (to_come, (end, now)) in step.to_come.bias.iter().zip(ends) {
                    assert_eq!(*to_come, *end - *now);
                }
            }
        }
    }
}

/// For small changes, the error follows the linear response over time.
#[test]
fn a_small_step_is_linear() {
    let device = device();
    let times = [30.0, 300.0, 1500.0, 6000.0];
    let model = LinearModel::new(&device, "rig", &times).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
    let per_load = rig.drift_per_load();
    // Small enough for the linear response, and large against the error of a step in time.
    let changes = [0.05, 0.05, 0.05, 0.05];
    for (load, &change) in changes.iter().enumerate() {
        let mut scenario = switched_on();
        scenario.loads = NewLoads::default();
        let reference = Loads::reference(&device);
        if load == 0 {
            scenario.loads.ambient_temperature = Some(reference.ambient_temperature + change);
        } else {
            let id = &per_load.load_ids[load];
            let power = reference.source_powers[load - 1] + change;
            scenario.loads.sources = vec![source(id, power)];
        }
        scenario.history = Some(History {
            before: vec![LoadsAtTime {
                time: 0.0,
                loads: NewLoads::default(),
            }],
            times: times.to_vec(),
        });
        let found = warm_up(&scenario);
        for (step, (_, drifts)) in found.steps.iter().zip(&per_load.after) {
            let drifts: Vec<_> = drifts[load].iter().map(|drift| *drift * change).collect();
            let expected = pair.linear_bias(&drifts, &found.points).unwrap().total;
            let settled = found.settled.worst.norm();
            for (found, expected) in step.bias.bias.iter().zip(expected) {
                let error = (*found - expected).position.norm();
                assert!(
                    error < 1e-3 * settled,
                    "{load} {} {error:e} {settled:e}",
                    step.time
                );
            }
        }
    }
}

#[test]
fn a_scenario_without_history() {
    let mut scenario = switched_on();
    scenario.history = None;
    let error = WarmUp::new(&device(), &scenario).unwrap_err();
    assert_eq!(error, StudyError::NoHistory);
    let error = scenario.history_of(&device()).unwrap_err();
    assert_eq!(error, StudyError::NoHistory);
}

/// The states may come from any model of the device. Those of the network give the warm-up that the library computes alone.
#[test]
fn states_from_elsewhere() {
    let device = device();
    for scenario in [switched_on(), seen_from(&a_day(), "housing_seat_left")] {
        let model = LinearModel::new(&device, scenario.datum(&device).unwrap(), &[]).unwrap();
        let settled = model.full(&scenario.loads_of(&device).unwrap()).unwrap();
        let history = scenario.history_of(&device).unwrap();
        let times = &scenario.history.as_ref().unwrap().times;
        let course = model.full_over_time(&history, times).unwrap();
        let mut response = model.response().clone();
        let found =
            |response: &ThermalResponse, scenario: &Scenario, course: &PredictionOverTime| {
                WarmUp::of_course(&device, scenario, response, settled.clone(), course.clone())
            };
        assert_eq!(
            found(&response, &scenario, &course).unwrap(),
            warm_up(&scenario)
        );

        let (one_less, all) = (times.len() - 1, times.len());
        for (name, less) in [("temperatures", [1, 0]), ("motions", [0, 1])] {
            let short = PredictionOverTime::new(
                course.temperatures[less[0]..].to_vec(),
                course.motions[less[1]..].to_vec(),
                vec![],
            );
            let error = found(&response, &scenario, &short).unwrap_err().to_string();
            let reason = format!("it has {name} at {one_less} times instead of {all}");
            assert!(error.contains(&reason), "{error}");
        }
        let mut without = scenario.clone();
        without.history = None;
        let error = found(&response, &without, &course).unwrap_err();
        assert_eq!(error, StudyError::NoHistory);
        response.datum = "elsewhere".into();
        let error = found(&response, &scenario, &course).unwrap_err();
        assert!(
            error.to_string().contains("measured against `elsewhere`"),
            "{error}"
        );
    }
}

/// The room has one temperature before time 0, another one for a day, and then a third one.
fn rooms(temperatures: [f64; 3], times: &[f64]) -> Scenario {
    let mut scenario = switched_on();
    let entry = |time: f64, room: usize| LoadsAtTime {
        time,
        loads: NewLoads {
            ambient_temperature: Some(temperatures[room]),
            sources: Vec::new(),
        },
    };
    scenario.loads.ambient_temperature = Some(temperatures[2]);
    scenario.history = Some(History {
        before: vec![entry(0.0, 0), entry(0.0, 1), entry(86_400.0, 1)],
        times: times.to_vec(),
    });
    scenario
}

/// A state outside of the limits is reported wherever it is: in the reference state, at the start, on the way, at an
/// output, and when all has settled.
#[test]
fn warnings_of_all_states() {
    // The left camera has 314 K in the reference state, with the room at 296 K.
    let warnings = |valid: [f64; 2], scenario: &Scenario| {
        let mut manifest = device().into_manifest();
        for material in &mut manifest.materials {
            // Not the heat capacity: its limits are followed on another way.
            for (value, valid) in [
                (&mut material.expansion, valid),
                (&mut material.specific_heat, [100.0, 1000.0]),
                (&mut material.density, [100.0, 1000.0]),
            ] {
                value.as_mut().expect("the example has it").valid = Some(valid);
            }
        }
        let device = Device::new(manifest).expect("the change keeps it valid");
        let warm_up = WarmUp::new(&device, scenario).expect("the scenario has a warm-up");
        warm_up.thermal_warnings
    };
    let camera = |valid: [f64; 2], scenario: &Scenario| -> Vec<f64> {
        let found = warnings(valid, scenario).into_iter();
        found
            .filter_map(|warning| match warning {
                Warning::NodeOutsideValidity {
                    node, temperature, ..
                } if node == "camera_left" => Some(temperature),
                _ => None,
            })
            .collect()
    };
    let wide = [200.0, 500.0];
    let (start, late, on_the_way) = (&[0.0], &[1e6], &[80_000.0]);
    assert!(camera(wide, &rooms([296.0; 3], start)).is_empty());

    let near = |found: Vec<f64>, expected: f64| {
        let [found] = found[..] else {
            panic!("expected one warning, got {found:?}")
        };
        assert!((found - expected).abs() < 1.5, "{found} {expected}");
    };
    near(camera([200.0, 310.0], &rooms([280.0; 3], late)), 314.0);
    near(
        camera([290.0, 500.0], &rooms([260.0, 296.0, 296.0], late)),
        279.0,
    );
    near(
        camera([200.0, 340.0], &rooms([296.0, 330.0, 296.0], on_the_way)),
        347.0,
    );
    near(
        camera([200.0, 340.0], &rooms([296.0, 296.0, 330.0], start)),
        347.0,
    );

    // Air that is too warm for the data on air, only at the start or only on the way.
    let unusual = |scenario: &Scenario| {
        let found = warnings([100.0, 1000.0], scenario);
        let unusual = |warning: &Warning| matches!(warning, Warning::UnusualAir { .. });
        found.iter().any(unusual)
    };
    assert!(!unusual(&rooms([296.0; 3], late)));
    assert!(unusual(&rooms([420.0, 296.0, 296.0], start)));
    assert!(unusual(&rooms([296.0, 420.0, 296.0], late)));
}

/// What the book says about waiting: when half of the change is done, how much after an hour, when the error in the warmer
/// room is zero, and that the largest error first grows.
#[test]
fn the_times_in_the_book() {
    let mut scenario = switched_on();
    scenario.volume.min = [0.2, -0.1, 1.0];
    scenario.volume.max = scenario.volume.min;
    scenario.volume.points = [1; 3];
    let steps = (0..=720).map(|step| f64::from(step) * 5.0);
    scenario.history.as_mut().unwrap().times = steps.collect();
    let mut warmer = scenario.clone();
    warmer.loads.ambient_temperature = Some(306.15);
    let history = warmer.history.as_mut().unwrap();
    history.before[0].loads.ambient_temperature = Some(306.15);
    let [calibrated, warmer] = [scenario, warmer].map(|scenario| warm_up(&scenario));
    let depth = |field: &BiasField| field.bias[0].position.z;
    for warm_up in [&calibrated, &warmer] {
        let to_come: Vec<_> = warm_up
            .steps
            .iter()
            .map(|step| depth(&step.to_come))
            .collect();
        let half = to_come.iter().position(|value| value / to_come[0] < 0.5);
        let half = 5.0 * half.unwrap() as f64;
        assert!((700.0..=750.0).contains(&half), "{half}");
        let done = 1.0 - to_come[720] / to_come[0];
        assert!((0.965..0.975).contains(&done), "{done}");
    }
    let zero = warmer
        .steps
        .iter()
        .find(|step| depth(&step.bias) < 0.0)
        .unwrap();
    assert_eq!(zero.time, 450.0);
    assert!((depth(&zero.to_come) * 1e6 + 298.0).abs() < 1.0);

    let mut whole = switched_on();
    whole.history.as_mut().unwrap().times = vec![0.0, 20.0, 60.0, 180.0];
    let steps = warm_up(&whole).steps.into_iter();
    let sizes: Vec<_> = steps.map(|step| step.bias.worst.norm() * 1e6).collect();
    assert!((sizes[0] - 486.0).abs() < 0.6 && (sizes[1] - 496.0).abs() < 0.6);
    assert!(sizes[1] > sizes[2] && sizes[2] > sizes[3], "{sizes:?}");
}

/// Depth error in µm in the corner at (0.2, −0.1, 1.0) m, for the example and for a room that is 10 K warmer all the time.
#[test]
fn the_table_in_the_book() {
    let calibrated = switched_on();
    let mut warmer = switched_on();
    warmer.loads.ambient_temperature = Some(306.15);
    let history = warmer.history.as_mut().unwrap();
    history.before[0].loads.ambient_temperature = Some(306.15);
    let times = [
        0.0, 60.0, 300.0, 600.0, 1200.0, 1800.0, 3600.0, 7200.0, 14400.0,
    ];
    for (scenario, printed) in [
        (
            calibrated,
            [480.6, 467.0, 361.5, 273.0, 155.0, 87.1, 15.0, 0.4, 0.0],
        ),
        (
            warmer,
            [
                164.1, 150.5, 46.0, -40.9, -154.9, -219.3, -285.6, -298.2, -298.5,
            ],
        ),
    ] {
        let warm_up = warm_up(&scenario);
        let corner = Point3::new(0.2, -0.1, 1.0);
        let mut points = warm_up.points.iter();
        let corner = points
            .position(|point| (point - corner).norm() < 1e-12)
            .unwrap();
        assert_eq!(warm_up.steps.len(), times.len());
        for ((step, time), printed) in warm_up.steps.iter().zip(times).zip(printed) {
            assert_eq!(step.time, time);
            let found = step.bias.bias[corner].position.z * 1e6;
            assert!((found - printed).abs() < 0.06, "{time} {found} {printed}");
            assert_eq!(step.to_come.worst_point, corner);
        }
    }
}
