//! What a correction can be expected to achieve. Evidence of kind A: devices without uncertainty, whose errors the budget and the
//! warm-up know, and drawn devices.

use nalgebra::Vector3;
use thermo_vision_device::{Device, Distribution, DocumentError, Manifest, Source, SourceKind};
use thermo_vision_graph::Warning;
use thermo_vision_study::{
    Budget, CompensationError, CompensationPlan, CompensationStudy, Conditions, Event, KnownLoads,
    NewLoads, NonRepeatable, Scenario, SourcePower, Spread, StudyError, WarmUp,
};

const WARM_ROOM: &str = include_str!("../../../examples/stereo-rig-warm-room.json");
const SWITCHED_ON: &str = include_str!("../../../examples/stereo-rig-switched-on.json");

fn manifest() -> Manifest {
    let text = include_str!("../../../examples/stereo-rig.json");
    let device = Device::from_json(text).expect("the example is valid");
    device.manifest().clone()
}

/// A device without uncertainty: every drawn one is the same.
fn exact(mut manifest: Manifest) -> Device {
    for quantity in manifest.quantities_mut() {
        quantity.range = [quantity.value; 2];
    }
    Device::new(manifest).expect("the values stay as they are")
}

fn scenario(text: &str) -> Scenario {
    let mut scenario = Scenario::from_json(text).expect("the example is valid");
    scenario.volume.points = [2, 2, 2];
    scenario
}

fn plan() -> CompensationPlan {
    let nodes = [
        "bar_left_back",
        "bar_left_front",
        "bar_right_back",
        "bar_right_front",
        "camera_left",
        "camera_right",
        "board",
    ];
    CompensationPlan {
        candidates: nodes.map(str::to_owned).to_vec(),
        most: 4,
        known_loads: None,
        noise: 0.05,
        conditions: Conditions {
            room: [288.15, 308.15],
            power: [0.7, 1.3],
            duration: 14_400.0,
            states: 8,
        },
        model_runs: 10,
        runs: 2,
        devices: 11,
        seed: 0,
    }
}

#[track_caller]
fn near(found: Vector3<f64>, expected: Vector3<f64>, tolerance: f64) {
    let distance = (found - expected).norm();
    assert!(
        distance <= tolerance * expected.norm(),
        "{found} {expected}"
    );
}

/// Without a correction, the error in the scenario is that of the budget, or of the warm-up over all its times.
#[test]
fn the_scenario_without_a_correction() {
    let device = exact(manifest());
    let warm_room = scenario(WARM_ROOM);
    let study = CompensationStudy::new(&device, &warm_room, &plan()).unwrap();
    let budget = Budget::new(&device, &warm_room).unwrap();
    assert_eq!((&study.points, &study.plan), (&budget.points, &plan()));
    for error in [
        study.scenario.before.median,
        study.scenario.before.one_in_ten,
    ] {
        near(error, budget.full.rms, 1e-12);
    }

    let switched_on = scenario(SWITCHED_ON);
    let study = CompensationStudy::new(&device, &switched_on, &plan()).unwrap();
    let steps = WarmUp::new(&device, &switched_on).unwrap().steps;
    let squares = steps
        .iter()
        .map(|step| step.bias.rms.component_mul(&step.bias.rms));
    let expected = (squares.sum::<Vector3<f64>>() / steps.len() as f64).map(f64::sqrt);
    near(study.scenario.before.median, expected, 1e-12);
    // The estimator from the model is right for a device that is as the model says.
    let after = study.scenario.nominal_model[4].median;
    assert!(after.norm() < 0.05 * expected.norm(), "{after} {expected}");
}

/// Nothing changes since the calibration, whatever the reference state of a drawn device is. So there is no error.
#[test]
fn a_scenario_without_a_change() {
    let device = Device::new(manifest()).unwrap();
    let mut settled = scenario(WARM_ROOM);
    settled.loads = NewLoads::default();
    let mut over_time = scenario(SWITCHED_ON);
    over_time.history.as_mut().unwrap().before[0].loads = NewLoads::default();
    // The integration over time keeps a settled state only up to its tolerance.
    for (nothing, tolerance) in [(settled, 0.0), (over_time, 1e-9)] {
        let study = CompensationStudy::new(&device, &nothing, &plan()).unwrap();
        let error = study.scenario.before.one_in_ten;
        assert!(error.norm() <= tolerance, "{error}");
        assert!(study.beyond_runs.is_empty() && study.all_events.before.median.z > 1e-5);
    }
}

/// No run knows a source that is off in the reference state, nor a room that is warmer than in use.
#[test]
fn loads_beyond_the_runs() {
    let mut manifest = manifest();
    let board = manifest.thermal.sources.iter_mut();
    let mut board = board.filter(|source| source.id == "board");
    board.next().unwrap().reference_power.value = 0.0;
    let mut beyond = scenario(SWITCHED_ON);
    beyond.loads.ambient_temperature = Some(310.0);
    beyond.loads.sources = vec![SourcePower {
        source: "board".to_owned(),
        power: 8.0,
    }];
    let study = CompensationStudy::new(&exact(manifest), &beyond, &plan()).unwrap();
    let found = study.beyond_runs.iter();
    let found: Vec<_> = found.map(|b| (b.load.as_str(), b.value, b.range)).collect();
    assert_eq!(
        found,
        [
            ("ambient", 310.0, [288.15, 308.15]),
            ("board", 8.0, [0.0, 0.0])
        ]
    );
    // As good as the correction is in the runs, it is of no use here.
    let [scenario, runs] =
        [&study.scenario, &study.all_events].map(|error| error.own_runs[4].median.z);
    assert!(scenario > 5.0 * runs, "{scenario} {runs}");
}

/// Of the scenario over time, of its settled end, and of the runs.
#[test]
fn all_warnings() {
    let device = exact(manifest());
    let outside = |scenario: &Scenario, plan: &CompensationPlan| {
        let study = CompensationStudy::new(&device, scenario, plan).unwrap();
        let warnings = study.thermal_warnings.into_iter();
        warnings
            .filter(|warning| matches!(warning, Warning::OutsideValidity { .. }))
            .count()
    };
    // Cool enough that no run alone gives a warning.
    let mut usual = plan();
    (usual.conditions.room, usual.conditions.power) = ([288.15, 298.15], [0.7, 1.0]);
    let mut hot_runs = usual.clone();
    assert_eq!(outside(&scenario(WARM_ROOM), &usual), 0);
    let mut hot_start = scenario(SWITCHED_ON);
    assert_eq!(outside(&hot_start, &usual), 0);
    let history = hot_start.history.as_mut().unwrap();
    history.before[0].loads.ambient_temperature = Some(450.0);
    assert!(outside(&hot_start, &usual) > 0);
    let mut hot_end = scenario(WARM_ROOM);
    hot_end.loads.ambient_temperature = Some(450.0);
    assert!(outside(&hot_end, &usual) > 0);
    hot_runs.conditions.room = [440.0, 450.0];
    assert!(outside(&scenario(WARM_ROOM), &hot_runs) > 0);
}

/// Known loads help with any number of thermometers, also with none, and the less noise they have the more. With no thermometer and no
/// known loads, nothing is corrected.
#[test]
fn known_loads() {
    let device = Device::new(manifest()).unwrap();
    let study = |known_loads: Option<KnownLoads>, most: usize| {
        let plan = CompensationPlan {
            known_loads,
            most,
            ..plan()
        };
        CompensationStudy::new(&device, &scenario(SWITCHED_ON), &plan).unwrap()
    };
    let loads = |power_noise: f64, memory: &[f64]| {
        Some(KnownLoads {
            ambient_noise: 0.2,
            power_noise,
            memory: memory.to_vec(),
        })
    };
    let memory = [300.0, 1200.0, 4800.0];
    let without = study(None, 2).all_events;
    assert_eq!(without.own_runs[0], without.before);
    assert_eq!(without.nominal_model[0], without.before);
    let with = study(loads(0.1, &memory), 2);
    assert_eq!(
        (with.thermometers.len(), with.all_events.own_runs.len()),
        (3, 3)
    );
    assert_eq!(with.all_events.before, without.before);
    let depth = |spread: Spread| spread.median.z;
    for (with, without) in with.all_events.own_runs.iter().zip(&without.own_runs) {
        assert!(depth(*with) < 0.5 * depth(*without), "{with:?} {without:?}");
    }

    // Whoever knows its power needs no thermometer on the board. Without the loads, it is among the first four.
    for (known, board) in [(None, true), (loads(0.1, &memory), false)] {
        let nodes = &study(known, 4).thermometers[4];
        assert_eq!(nodes.iter().any(|node| node == "board"), board, "{nodes:?}");
    }

    // No thermometer on the device.
    let alone = |known| {
        let study = study(known, 0);
        assert_eq!(study.thermometers, [Vec::<String>::new()]);
        let settled_and_not = [study.all_events, study.scenario];
        settled_and_not.map(|error| depth(error.own_runs[0]))
    };
    let good = alone(loads(0.1, &memory));
    let noisy = alone(loads(1.0, &memory));
    let of_the_moment = alone(loads(0.1, &[]));
    assert!(good.iter().all(|&depth| depth < 20e-6), "{good:?}");
    for (good, worse) in good.iter().zip(noisy).chain(good.iter().zip(of_the_moment)) {
        assert!(*good < 0.5 * worse, "{good} {worse}");
    }
}

/// In a settled scenario without a history, the slow copies are the loads themselves. A device without uncertainty is then nearly corrected.
#[test]
fn known_loads_when_settled() {
    let mut plan = plan();
    plan.most = 0;
    plan.known_loads = Some(KnownLoads {
        ambient_noise: 0.01,
        power_noise: 0.01,
        memory: vec![300.0, 1200.0, 4800.0],
    });
    let error = CompensationStudy::new(&exact(manifest()), &scenario(WARM_ROOM), &plan);
    let error = error.unwrap().scenario;
    let [before, after] = [error.before, error.nominal_model[0]].map(|spread| spread.median.z);
    assert!(after < 0.02 * before, "{after} {before}");
}

/// The loads count from the reference state of each drawn device, not from that of the nominal one. If nothing changes, nothing is corrected.
#[test]
fn known_loads_since_the_calibration() {
    let mut plan = plan();
    plan.most = 0;
    plan.known_loads = Some(KnownLoads {
        ambient_noise: 1e-4,
        power_noise: 1e-4,
        memory: vec![1200.0],
    });
    let mut nothing = scenario(WARM_ROOM);
    nothing.loads = NewLoads::default();
    let device = Device::new(manifest()).unwrap();
    let study = CompensationStudy::new(&device, &nothing, &plan).unwrap();
    let all = study.all_events.before.median.z;
    for error in [
        &study.scenario.own_runs[0],
        &study.scenario.nominal_model[0],
    ] {
        assert!(error.one_in_ten.z < 1e-3 * all, "{error:?} {all}");
    }
}

/// The room never changes, and there is one source, always with the same power. So all warm-ups are the same, and the source goes either on,
/// which is a warm-up, or off. The error over both events then grows with that of the switch, and so does the median.
#[test]
fn all_events_together() {
    let mut manifest = manifest();
    for source in &mut manifest.thermal.sources {
        if source.id != "board" {
            source.reference_power.value = 0.0;
        }
    }
    let mut plan = plan();
    plan.conditions.room = [300.0; 2];
    plan.conditions.power = [1.0; 2];
    // So long that every state after the event has settled, whatever its time is.
    plan.conditions.duration = 1e14;
    plan.seed = 3;
    let study = CompensationStudy::new(&exact(manifest), &scenario(WARM_ROOM), &plan).unwrap();
    let source = "board".to_owned();
    let events: Vec<_> = study.events.iter().map(|found| &found.event).collect();
    assert_eq!(events, [&Event::WarmUp, &Event::Switched { source }]);

    let [warm_up, switch] = [0, 1].map(|event| study.events[event].error.before);
    assert_eq!(warm_up.median, warm_up.one_in_ten);
    // For most of the devices it goes off, so the two events differ.
    assert_ne!(switch.median, warm_up.median);
    let expected = warm_up
        .median
        .zip_map(&switch.median, |a, b| ((a * a + b * b) / 2.0).sqrt());
    near(study.all_events.before.median, expected, 1e-9);
}

/// New runs, among them a warm-up and a step of the room temperature, on devices that differ from the nominal one: the correction helps, a fit to
/// the device itself helps more, and what does not repeat stays.
#[test]
fn new_runs_of_other_devices() {
    let device = Device::new(manifest()).unwrap();
    let mut scenario = scenario(WARM_ROOM);
    let part = NonRepeatable {
        standard_deviation: [1e-6, 2e-6, 5e-6],
        source: Source {
            kind: SourceKind::Assumed,
            reference: "made up for this test".to_owned(),
        },
    };
    scenario.non_repeatable = Some(part.clone());
    let study = CompensationStudy::new(&device, &scenario, &plan()).unwrap();
    assert_eq!((study.devices + study.failed, study.events.len()), (11, 6));
    assert_eq!(
        study.thermometers,
        [
            &[][..],
            &["bar_right_front"],
            &["bar_right_front", "camera_left"],
            &["bar_right_back", "camera_left", "camera_right"],
            &["bar_right_back", "camera_left", "camera_right", "board"],
        ]
    );
    assert_eq!(study.non_repeatable.as_ref(), Some(&part));

    let floor = Vector3::from(part.standard_deviation);
    let events = study.events.iter().map(|found| &found.error);
    let mut depth = Vec::new();
    for error in events.chain([&study.scenario, &study.all_events]) {
        assert_eq!((error.nominal_model.len(), error.own_runs.len()), (5, 5));
        let [before, model, own] = [error.before, error.nominal_model[4], error.own_runs[4]];
        assert!(own.median.z < 0.3 * model.median.z && model.median.z < 0.3 * before.median.z);
        assert!(own.one_in_ten.z < 0.1 * before.one_in_ten.z);
        for spread in error.nominal_model.iter().chain(&error.own_runs) {
            let total = spread.with_non_repeatable(&part);
            for (error, total) in [
                (spread.median, total.median),
                (spread.one_in_ten, total.one_in_ten),
            ] {
                assert!((0..3).all(|axis| total[axis] >= floor[axis]));
                let squares = error.component_mul(&error) + floor.component_mul(&floor);
                near(total, squares.map(f64::sqrt), 1e-15);
            }
            assert!((0..3).all(|axis| spread.median[axis] < spread.one_in_ten[axis]));
        }
        depth.push(own.median.z * 1e6);
    }
    assert!(depth.iter().all(|&depth| depth < 5.0), "{depth:?}");
}

#[test]
fn the_same_seed() {
    let device = Device::new(manifest()).unwrap();
    let scenario = scenario(WARM_ROOM);
    let study = |change: &dyn Fn(&mut CompensationPlan)| {
        let mut plan = plan();
        (plan.most, plan.runs, plan.conditions.states) = (1, 1, 3);
        change(&mut plan);
        CompensationStudy::new(&device, &scenario, &plan).unwrap()
    };
    let first = study(&|_| ());
    assert_eq!(study(&|_| ()), first);
    assert_ne!(study(&|plan| plan.seed = 1).scenario, first.scenario);
    // Each number of runs changes only what is fitted to these runs. The thermometer is the same, and so are the runs that judge.
    let model = study(&|plan| plan.model_runs = 9);
    let own = study(&|plan| plan.runs = 2);
    for (more, of_model) in [(&model, true), (&own, false)] {
        assert_eq!(more.thermometers, first.thermometers);
        let [few, many] = [&first, more].map(|study| &study.scenario);
        assert_eq!(few.before, many.before);
        assert_eq!(few.nominal_model != many.nominal_model, of_model);
        assert_eq!(few.own_runs != many.own_runs, !of_model);
    }
    // Only the places that are allowed.
    let board = study(&|plan| {
        plan.candidates = vec!["board".to_owned()];
        plan.most = 3;
    });
    assert_eq!(board.thermometers, [vec![], vec!["board"]]);
}

/// The best three do not contain the best one. Each number of thermometers has the errors of its own set: those of a study that can choose nothing else. Its runs and devices are the same, so
/// its numbers are the same bit by bit.
#[test]
fn each_number_has_its_own_set() {
    let device = Device::new(manifest()).unwrap();
    let loads = KnownLoads {
        ambient_noise: 0.2,
        power_noise: 0.1,
        memory: vec![1200.0],
    };
    for known_loads in [None, Some(loads)] {
        let plan = CompensationPlan {
            known_loads,
            ..plan()
        };
        let scenario = scenario(SWITCHED_ON);
        let all = CompensationStudy::new(&device, &scenario, &plan).unwrap();
        let sets = &all.thermometers;
        let sizes: Vec<_> = sets.iter().map(Vec::len).collect();
        assert_eq!(sizes, [0, 1, 2, 3, 4]);
        // Otherwise this test shows nothing.
        let contains = |pair: &[Vec<String>]| pair[0].iter().all(|id| pair[1].contains(id));
        assert!(!sets.windows(2).all(contains), "{sets:?}");
        for (count, set) in sets.iter().enumerate().skip(1) {
            // In the order of the candidates.
            let places = set
                .iter()
                .map(|id| plan.candidates.iter().position(|it| it == id));
            assert!(places.is_sorted());
            let only = CompensationPlan {
                candidates: set.clone(),
                most: count,
                ..plan.clone()
            };
            let only = CompensationStudy::new(&device, &scenario, &only).unwrap();
            assert_eq!(&only.thermometers[count], set);
            let cases = |study: &CompensationStudy| {
                let events = study.events.iter().map(|found| &found.error);
                let all = events.chain([&study.scenario, &study.all_events]);
                all.map(|error| (error.nominal_model[count], error.own_runs[count]))
                    .collect::<Vec<_>>()
            };
            assert_eq!(cases(&only), cases(&all), "{set:?}");
        }
    }
}

/// The places are for the use of the device, and not for one scenario, whatever happens there.
#[test]
fn the_scenario_does_not_choose() {
    let device = Device::new(manifest()).unwrap();
    let sets = |ambient| {
        let mut scenario = scenario(WARM_ROOM);
        scenario.loads.ambient_temperature = Some(ambient);
        let plan = CompensationPlan {
            model_runs: 1,
            runs: 1,
            ..plan()
        };
        let study = CompensationStudy::new(&device, &scenario, &plan).unwrap();
        (study.thermometers, study.repeated_choice)
    };
    assert_eq!(sets(300.0), sets(800.0));
}

/// With one run of each event, the places depend on the draw, and the second one tells it. With ten runs, all draws agree. No number of the study comes from the second
/// draw, and it has no say in the first.
#[test]
fn another_draw_of_the_runs() {
    let device = Device::new(manifest()).unwrap();
    let choices = |model_runs: u32| -> Vec<[Vec<Vec<String>>; 2]> {
        let of_seed = |seed| {
            let plan = CompensationPlan {
                model_runs,
                seed,
                most: 3,
                runs: 1,
                devices: 10,
                ..plan()
            };
            let study = CompensationStudy::new(&device, &scenario(SWITCHED_ON), &plan).unwrap();
            [study.thermometers, study.repeated_choice]
        };
        (0..8).map(of_seed).collect()
    };
    let few = choices(1);
    println!("{few:?}");
    assert!(few.iter().any(|[one, again]| one != again));
    let many = choices(10);
    assert!(
        many.iter().flatten().all(|nodes| *nodes == many[0][0]),
        "{many:?}"
    );
}

#[test]
fn errors() {
    let device = Device::new(manifest()).unwrap();
    let error = |change: &dyn Fn(&mut CompensationPlan)| {
        let mut plan = plan();
        change(&mut plan);
        CompensationStudy::new(&device, &scenario(WARM_ROOM), &plan).unwrap_err()
    };
    let loads = |ambient_noise, power_noise, memory: &[f64]| KnownLoads {
        ambient_noise,
        power_noise,
        memory: memory.to_vec(),
    };
    type Change = Box<dyn Fn(&mut CompensationPlan)>;
    let known = |loads: KnownLoads| -> Change {
        Box::new(move |plan| plan.known_loads = Some(loads.clone()))
    };
    let broken: Vec<(Change, &[&str])> = vec![
        (Box::new(|plan| plan.most = 0), &["most"]),
        (Box::new(|plan| plan.candidates.clear()), &["candidates"]),
        (
            Box::new(|plan| plan.candidates[1] = "lens".to_owned()),
            &["candidates[1]"],
        ),
        (
            Box::new(|plan| plan.candidates[2] = plan.candidates[0].clone()),
            &["candidates[2]"],
        ),
        (Box::new(|plan| plan.noise = 0.0), &["noise"]),
        (Box::new(|plan| plan.noise = f64::INFINITY), &["noise"]),
        (Box::new(|plan| plan.runs = 0), &["runs"]),
        (Box::new(|plan| plan.runs = 1001), &["runs"]),
        (
            Box::new(|plan| (plan.runs, plan.conditions.states) = (101, 100)),
            &["runs"],
        ),
        (Box::new(|plan| plan.model_runs = 0), &["model_runs"]),
        (Box::new(|plan| plan.model_runs = 1001), &["model_runs"]),
        (
            Box::new(|plan| (plan.model_runs, plan.conditions.states) = (101, 100)),
            &["model_runs"],
        ),
        (Box::new(|plan| plan.devices = 9), &["devices"]),
        (Box::new(|plan| plan.devices = 10_001), &["devices"]),
        (
            Box::new(|plan| plan.conditions.states = u32::MAX),
            &["conditions.states", "model_runs", "runs"],
        ),
        (
            Box::new(|plan| {
                plan.conditions.room = [f64::NAN; 2];
                plan.conditions.duration = 0.0;
            }),
            &["conditions.room", "conditions.duration"],
        ),
        (
            known(loads(0.0, 0.1, &[60.0])),
            &["known_loads.ambient_noise"],
        ),
        (
            known(loads(0.1, f64::NAN, &[60.0])),
            &["known_loads.power_noise"],
        ),
        (
            known(loads(0.1, 0.1, &[60.0, -1.0])),
            &["known_loads.memory[1]"],
        ),
        (known(loads(0.1, 0.1, &[60.0; 11])), &["known_loads.memory"]),
    ];
    for (change, places) in &broken {
        let found = error(change);
        let CompensationError::Invalid(DocumentError::Invalid(violations)) = &found else {
            panic!("{found:?}");
        };
        let found: Vec<_> = violations.iter().map(|found| &found.path).collect();
        assert_eq!(&found, places);
    }
    // The names are no nodes, but the number of sets is checked all the same: 92170 sets are possible and 102090 are not.
    for (candidates, possible) in [(39, true), (40, false)] {
        let names = (0..candidates).map(|it: u32| it.to_string()).collect();
        let found = error(&|plan| plan.candidates = Vec::clone(&names)).to_string();
        let words = "most: 4 is not possible, with so many candidates there are more than 100000 sets to try";
        assert_eq!(!found.contains(words), possible, "{found}");
    }
    let mut largest = plan();
    (largest.runs, largest.conditions.states) = (100, 100);
    largest.model_runs = 100;
    (largest.devices, largest.conditions.power) = (10_000, [0.1, 1000.0]);
    largest.conditions.room = [100.0, 1000.0];
    (largest.most, largest.known_loads) = (0, Some(loads(0.1, 0.1, &[60.0; 10])));
    largest.check(&device).unwrap();
    // The runs that judge a fit have more states than a plan may ask for.
    let mut many = plan();
    (many.runs, many.conditions.states, many.devices) = (1, 1000, 10);
    many.model_runs = 1;
    (many.most, many.candidates) = (1, vec!["board".to_owned()]);
    let exact = exact(manifest());
    let study = CompensationStudy::new(&exact, &scenario(WARM_ROOM), &many).unwrap();
    assert_eq!(study.devices, 10);

    let mut wrong = scenario(WARM_ROOM);
    wrong.cameras.second = "middle".to_owned();
    let error = CompensationStudy::new(&device, &wrong, &plan()).unwrap_err();
    assert!(
        matches!(error, CompensationError::Study(StudyError::Scenario(_))),
        "{error:?}"
    );
}

/// Half of the drawn devices contradict themselves: a result would not stand for the ranges.
#[test]
fn too_many_devices_without_a_result() {
    let mut manifest = manifest();
    // The sensor is where the mechanics put it, so a focal length can only differ a little.
    let focal_length = &mut manifest.cameras[0].lens.focal_length;
    focal_length.range = [0.0115, 0.0135];
    focal_length.distribution = Distribution::Uniform;
    let device = Device::new(manifest).unwrap();
    let mut plan = plan();
    (plan.most, plan.runs, plan.devices) = (1, 1, 40);
    let error = CompensationStudy::new(&device, &scenario(WARM_ROOM), &plan).unwrap_err();
    let CompensationError::TooFewDevices {
        usable,
        fewest,
        first,
    } = error
    else {
        panic!("{error:?}");
    };
    assert!(
        (10..36).contains(&usable) && fewest == 36,
        "{usable} {fewest}"
    );
    assert!(
        first
            .unwrap()
            .starts_with("camera `left`: the optics put the sensor at")
    );
}

/// A plan is read as strictly as a manifest.
#[test]
fn the_plan_as_json() {
    let mut plan = plan();
    plan.known_loads = Some(KnownLoads {
        ambient_noise: 0.2,
        power_noise: 0.1,
        memory: vec![300.0],
    });
    let text = serde_json::to_string(&plan).unwrap();
    assert_eq!(CompensationPlan::from_json(&text).unwrap(), plan);
    for (from, to, place) in [
        ("\"runs\":2", "\"runs\":-2", "runs"),
        ("\"model_runs\":10", "\"more\":10", "more"),
        ("\"seed\":0", "\"seed\":0,\"more\":1", "more"),
        ("\"states\":8", "\"states\":8,\"more\":1", "conditions.more"),
        (
            "{\"ambient_noise\":0.2,\"power_noise\":0.1,\"memory\":[300.0]}",
            "[0.2,0.1,[300.0]]",
            "known_loads",
        ),
    ] {
        assert_eq!(text.matches(from).count(), 1, "{from}");
        let error = CompensationPlan::from_json(&text.replace(from, to)).unwrap_err();
        assert!(
            matches!(&error, DocumentError::Syntax { path, .. } if path == place),
            "{error:?}"
        );
    }
    assert!(CompensationPlan::from_json(&(text + " {}")).is_err());
}
