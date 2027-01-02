//! The study of a correction with a slow model and a fast one in its place. Here the network plays both, with errors that are known in closed form: evidence of
//! kind A.

use std::num::NonZeroUsize;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use nalgebra::{Vector3, Vector6};
use thermo_vision_device::Device;
use thermo_vision_graph::{LinearModel, Warning};
use thermo_vision_study::{
    CompensationError, CompensationModels, CompensationPlan, CompensationStudy, Conditions,
    DeviceAnswers, DeviceQuestions, KnownLoads, ModelError, RemainingError, Scenario,
    ScenarioFrame, Spread, StudyError,
};

const WARM_ROOM: &str = include_str!("../../../examples/stereo-rig-warm-room.json");
const SWITCHED_ON: &str = include_str!("../../../examples/stereo-rig-switched-on.json");

fn device() -> Device {
    let text = include_str!("../../../examples/stereo-rig.json");
    Device::from_json(text).expect("the example is valid")
}

/// The points belong to the bar, so that a motion of both cameras is an error.
fn on_the_bar(text: &str) -> Scenario {
    let mut scenario = Scenario::from_json(text).expect("the example is valid");
    scenario.volume.points = [2, 2, 2];
    scenario.frame = ScenarioFrame::Device {
        frame: "rig".to_owned(),
    };
    scenario
}

fn plan() -> CompensationPlan {
    CompensationPlan {
        candidates: ["bar_right_front", "camera_left", "camera_right", "board"]
            .map(str::to_owned)
            .to_vec(),
        most: 2,
        known_loads: None,
        noise: 0.05,
        conditions: Conditions {
            room: [288.15, 308.15],
            power: [0.7, 1.3],
            duration: 14_400.0,
            states: 4,
        },
        model_runs: 2,
        runs: 1,
        devices: 12,
        seed: 0,
    }
}

fn network(
    device: &Device,
    questions: &DeviceQuestions,
    scenario: &Scenario,
) -> Result<DeviceAnswers, StudyError> {
    let model = LinearModel::new(device, scenario.datum(device)?, &[])?;
    DeviceAnswers::of_network(&model, questions)
}

/// Both models as the network, with what is wrong in the rougher answer of the fast one and in the slow one.
fn study(
    scenario: &Scenario,
    plan: &CompensationPlan,
    threads: usize,
    rough: impl Fn(&mut DeviceAnswers) + Sync,
    slow: impl Fn(&Device, &mut DeviceAnswers) -> Result<(), StudyError> + Sync,
) -> Result<CompensationStudy, CompensationError> {
    let threads = NonZeroUsize::new(threads).expect("the tests ask for one or more");
    let models = CompensationModels {
        fast: |device: &Device, questions: &DeviceQuestions| {
            let best = network(device, questions, scenario)?;
            let mut other = best.clone();
            rough(&mut other);
            Ok([best, other])
        },
        slow: |device: &Device, questions: &DeviceQuestions| {
            let mut answers = network(device, questions, scenario)?;
            slow(device, &mut answers)?;
            Ok(answers)
        },
        checks: 3,
        fast_at_once: threads,
        slow_at_once: threads,
    };
    CompensationStudy::of_models(&device(), scenario, plan, &models)
}

fn right(_: &mut DeviceAnswers) {}

fn good(_: &Device, _: &mut DeviceAnswers) -> Result<(), StudyError> {
    Ok(())
}

/// The two without their warnings, which the slow model gives for other states than those of the study.
#[track_caller]
fn assert_same(found: &CompensationStudy, alone: &CompensationStudy) {
    let without = |study: &CompensationStudy| {
        let mut study = study.clone();
        (study.fast_model, study.thermal_warnings) = (None, Vec::new());
        study
    };
    assert_eq!(without(found), without(alone));
}

/// The same model in both places gives the study of this model, bit for bit, whatever the number of threads is. Nothing is apart.
#[test]
fn the_network_in_place_of_both() {
    let mut known = plan();
    known.known_loads = Some(KnownLoads {
        ambient_noise: 0.2,
        power_noise: 0.1,
        memory: vec![1200.0],
    });
    for (text, plan) in [
        (WARM_ROOM, plan()),
        (SWITCHED_ON, plan()),
        (SWITCHED_ON, known),
    ] {
        let scenario = on_the_bar(text);
        let alone = CompensationStudy::new(&device(), &scenario, &plan).unwrap();
        assert!(alone.fast_model.is_none());
        for threads in [1, 5] {
            let found = study(&scenario, &plan, threads, right, good).unwrap();
            assert_same(&found, &alone);
            // The warmest settled state is warmer than all runs, so nothing that is doubtful there is missing.
            let subjects = |study: &CompensationStudy| -> Vec<String> {
                let all = study.thermal_warnings.iter().map(ToString::to_string);
                all.map(|text| text.split(['(', ' ']).take(3).collect())
                    .collect()
            };
            let known = subjects(&found);
            assert!(subjects(&alone).iter().all(|one| known.contains(one)));
            let check = found.fast_model.unwrap();
            assert_eq!((check.checked, check.failed, check.doubtful), (3, 0, false));
            assert_eq!(
                (check.reading_difference, check.reading_estimate),
                (0.0, 0.0)
            );
            assert_eq!((check.nominal_model.len(), check.own_runs.len()), (3, 3));
            assert_eq!(check.rough_thermometers, alone.thermometers);
            let errors = check.nominal_model.iter().chain(&check.own_runs);
            for error in errors.chain([&check.before]) {
                assert_eq!(error.largest_difference, Vector3::zeros());
                assert_eq!(error.estimate, Vector3::zeros());
                assert_eq!((error.difference_part, error.estimate_part), (0.0, 0.0));
            }
        }
    }
}

/// Moves both cameras by `shift` along the axes of the bar, in all states since the reference state.
fn move_cameras(answers: &mut DeviceAnswers, shift: Vector3<f64>) {
    let ids = &answers.response.frame_ids;
    let runs = answers.runs.iter_mut().flat_map(|run| &mut run.motions);
    for motions in runs.chain([&mut answers.settled.motions]) {
        let cameras = ids.iter().zip(motions.iter_mut());
        for (_, motion) in cameras.filter(|(id, _)| is_of_a_camera(id)) {
            *motion += Vector6::new(0.0, 0.0, 0.0, shift.x, shift.y, shift.z);
        }
    }
}

fn is_of_a_camera(id: &str) -> bool {
    id.starts_with("lens_") || id.starts_with("sensor_")
}

/// A pair that moves as a whole measures each point wrong by this motion, and no thermometer shows it. So whatever the correction is, both models differ by this
/// length in each state.
#[test]
fn a_known_error() {
    for text in [WARM_ROOM, SWITCHED_ON] {
        let scenario = on_the_bar(text);
        let alone = CompensationStudy::new(&device(), &scenario, &plan()).unwrap();
        // The cameras look along z, and there the error that is left is largest. The smallest one of all cases is the measure.
        let smallest = |errors: &[&thermo_vision_study::RemainingError]| {
            let sets = errors
                .iter()
                .flat_map(|e| e.nominal_model.iter().chain(&e.own_runs));
            sets.map(|spread| spread.median.z)
                .fold(f64::INFINITY, f64::min)
        };
        // The slow model sees the scenario, and the first event if the scenario is settled.
        let checked = match scenario.history {
            Some(_) => smallest(&[&alone.scenario]),
            None => smallest(&[&alone.scenario, &alone.events[0].error]),
        };

        for (part, doubtful) in [(0.099, false), (0.101, true)] {
            let length = Vector3::new(0.0, 0.0, part * checked);
            let slow = |_: &Device, answers: &mut DeviceAnswers| {
                move_cameras(answers, length);
                Ok(())
            };
            let found = study(&scenario, &plan(), 4, right, slow).unwrap();
            let check = found.fast_model.unwrap();
            assert_eq!(check.doubtful, doubtful, "{check:?}");
            assert_eq!((check.nominal_model.len(), check.own_runs.len()), (3, 3));
            let errors = check.nominal_model.iter().chain(&check.own_runs);
            for error in errors.chain([&check.before]) {
                assert_eq!(error.estimate, Vector3::zeros());
                assert_length(error.largest_difference, length);
            }
            assert_eq!(found.all_events, alone.all_events);
        }
    }
}

/// The part belongs to what is left in the case where both models were compared. Here much is left in the scenario, which no run reaches, and less after the event.
#[test]
fn each_difference_next_to_its_own_case() {
    let mut scenario = on_the_bar(WARM_ROOM);
    scenario.loads.ambient_temperature = Some(360.0);
    let length = Vector3::new(0.0, 0.0, 1e-6);
    let slow = |_: &Device, answers: &mut DeviceAnswers| {
        move_cameras(answers, length);
        Ok(())
    };
    let found = study(&scenario, &plan(), 4, right, slow).unwrap();
    let check = found.fast_model.as_ref().unwrap();
    let event = &found.events[0].error;
    let assert_part = |error: &ModelError, [settled, event]: [Spread; 2]| {
        let [settled, event] = [settled, event].map(|spread| spread.median.z);
        assert!(event < 0.9 * settled, "{event} {settled}");
        let expected = length.z / event;
        assert!((error.difference_part - expected).abs() < 1e-3 * expected);
    };
    assert_part(&check.before, [found.scenario.before, event.before]);
    for set in 0..=2 {
        let of = |case: &RemainingError| [case.nominal_model[set], case.own_runs[set]];
        let [[model, own], [model_event, own_event]] = [&found.scenario, event].map(of);
        assert_part(&check.nominal_model[set], [model, model_event]);
        assert_part(&check.own_runs[set], [own, own_event]);
    }
}

/// The devices of the check are random ones, each another, and none of the study.
#[test]
fn which_devices_are_checked() {
    let scenario = on_the_bar(SWITCHED_ON);
    let nominal = device();
    let [fast, slow] = [(); 2].map(|()| Mutex::new(Vec::new()));
    let ask = |seen: &Mutex<Vec<Device>>, device: &Device, questions: &DeviceQuestions| {
        seen.lock()
            .expect("no test thread panics before")
            .push(device.clone());
        network(device, questions, &scenario)
    };
    let models = CompensationModels {
        fast: |device: &Device, questions: &DeviceQuestions| {
            let found = ask(&fast, device, questions)?;
            Ok([found.clone(), found])
        },
        slow: |device: &Device, questions: &DeviceQuestions| ask(&slow, device, questions),
        checks: 3,
        fast_at_once: NonZeroUsize::MIN,
        slow_at_once: NonZeroUsize::MIN,
    };
    CompensationStudy::of_models(&nominal, &scenario, &plan(), &models).unwrap();
    let [fast, slow] = [fast, slow].map(|seen| {
        let mut seen = seen.into_inner().unwrap();
        seen.retain(|device| *device != nominal);
        seen
    });
    // 12 of the study, and those of the check, which the slow model sees too.
    assert_eq!((fast.len(), slow.len()), (15, 3));
    assert_eq!(fast[12..], slow);
    for (index, device) in fast.iter().enumerate() {
        assert!(!fast[..index].contains(device), "{index}");
    }
}

/// The nominal device counts and each random one, and the largest difference among them is reported, not the last one.
#[test]
fn the_largest_of_all_devices() {
    let scenario = on_the_bar(SWITCHED_ON);
    for parts in [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.5, 0.2],
        [0.3, 0.2, 1.0, 0.0],
        [0.0, 0.1, 0.2, 1.0],
    ] {
        let length = Vector3::new(0.0, 0.0, 1e-3);
        let asked = AtomicUsize::new(0);
        let slow = |_: &Device, answers: &mut DeviceAnswers| {
            move_cameras(
                answers,
                length * parts[asked.fetch_add(1, Ordering::Relaxed)],
            );
            Ok(())
        };
        // With one thread the devices come in order, the nominal one first.
        let found = study(&scenario, &plan(), 1, right, slow).unwrap();
        let check = found.fast_model.unwrap();
        assert!(check.doubtful);
        assert_length(check.before.largest_difference, length);
        assert_length(check.own_runs[2].largest_difference, length);
    }
}

/// The estimate is the distance of two studies, one with the better answers for all devices and one with the rougher ones. So it is that of the numbers that somebody
/// reads, whatever the error of a single device is.
#[test]
fn the_estimate_is_the_move_of_the_numbers() {
    let mut seen = [false; 2];
    for (text, known_loads) in [
        (WARM_ROOM, None),
        (SWITCHED_ON, None),
        (
            SWITCHED_ON,
            Some(KnownLoads {
                ambient_noise: 0.2,
                power_noise: 0.1,
                memory: vec![1200.0],
            }),
        ),
    ] {
        let scenario = on_the_bar(text);
        let plan = CompensationPlan {
            known_loads,
            ..plan()
        };
        let alone = CompensationStudy::new(&device(), &scenario, &plan).unwrap();
        for length in [1e-8, 1e-7, 3e-7, 1e-6, 3e-6] {
            let rough = |answers: &mut DeviceAnswers| {
                move_cameras(answers, Vector3::new(0.0, 0.0, length));
            };
            let found = study(&scenario, &plan, 4, rough, good).unwrap();
            let check = found.fast_model.clone().unwrap();
            assert_same(&found, &alone);

            let other = of_rougher(&scenario, &plan, rough);
            assert_eq!(check.rough_thermometers, other.thermometers);
            // With another set the other study has other numbers.
            let same: Vec<usize> = (0..=2)
                .filter(|&count| other.thermometers[count] == alone.thermometers[count])
                .collect();
            let cases = |study: &CompensationStudy| -> Vec<RemainingError> {
                let events = study.events.iter().map(|found| found.error.clone());
                let all = events.chain([study.scenario.clone(), study.all_events.clone()]);
                all.collect()
            };
            let (one, two) = (cases(&alone), cases(&other));
            let mut largest_part = 0.0_f64;
            let mut assert_moves = |error: &ModelError, of: &dyn Fn(&RemainingError) -> Spread| {
                let (mut moves, mut part) = (Vector3::zeros(), 0.0_f64);
                for (one, two) in one.iter().zip(&two) {
                    let (one, two) = (of(one), of(two));
                    for (one, two) in [(one.median, two.median), (one.one_in_ten, two.one_in_ten)] {
                        let by = (one - two).abs();
                        moves = moves.sup(&by);
                        for (by, one) in by.iter().zip(&one).filter(|(by, _)| **by > 1e-8) {
                            part = part.max(by / one.max(1e-8));
                        }
                    }
                }
                assert_eq!((error.estimate, error.estimate_part), (moves, part));
                largest_part = largest_part.max(part);
            };
            assert_moves(&check.before, &|it| it.before);
            for &set in &same {
                assert_moves(&check.nominal_model[set], &|it| it.nominal_model[set]);
                assert_moves(&check.own_runs[set], &|it| it.own_runs[set]);
            }
            if same.len() < 3 {
                assert!(check.doubtful);
                continue;
            }
            assert_eq!(
                check.doubtful,
                largest_part > 0.05,
                "{length} {largest_part}"
            );
            seen[usize::from(check.doubtful)] = true;
        }
    }
    assert_eq!(seen, [true; 2], "the lengths are on one side of the limit");
}

/// A rougher version that cannot feel the best thermometer chooses another one. The report says so.
#[test]
fn another_choice_of_thermometers() {
    let scenario = on_the_bar(SWITCHED_ON);
    let alone = CompensationStudy::new(&device(), &scenario, &plan()).unwrap();
    let best = &alone.thermometers[1][0];
    let rough = |answers: &mut DeviceAnswers| {
        let mut ids = answers.response.node_ids.iter();
        let node = ids.position(|id| id == best).unwrap();
        let reference = answers.response.reference_temperatures[node];
        let runs = answers.runs.iter_mut();
        for temperatures in runs.flat_map(|run| &mut run.temperatures) {
            temperatures[node] = reference;
        }
    };
    let found = study(&scenario, &plan(), 4, rough, good).unwrap();
    assert_eq!(&found.thermometers, &alone.thermometers);
    let check = found.fast_model.unwrap();
    assert!(check.doubtful && !check.rough_thermometers.concat().contains(best));
    assert!(check.reading_estimate > 1.0);

    // The estimate is for the thermometers of the study all the same: as if the rougher version had to take them.
    let plan = CompensationPlan {
        candidates: alone.thermometers[2].clone(),
        ..plan()
    };
    let other = of_rougher(&scenario, &plan, rough);
    let moved = |of: &dyn Fn(&RemainingError) -> Spread| {
        let [one, two] = [&alone, &other].map(|study| {
            let events = study.events.iter().map(|found| &found.error);
            let cases = events.chain([&study.scenario, &study.all_events]);
            cases.map(of).collect::<Vec<_>>()
        });
        let moves = one
            .iter()
            .zip(&two)
            .flat_map(|(one, two)| [one.median - two.median, one.one_in_ten - two.one_in_ten]);
        moves.fold(Vector3::zeros(), |all, by| all.sup(&by.abs()))
    };
    for (found, expected) in [
        (check.nominal_model[2], moved(&|it| it.nominal_model[2])),
        (check.own_runs[2], moved(&|it| it.own_runs[2])),
    ] {
        let apart = (found.estimate - expected).norm();
        assert!(apart < 1e-6 * expected.norm(), "{apart} {expected}");
    }
}

/// The study of a fast model that has only the rougher answers.
fn of_rougher(
    scenario: &Scenario,
    plan: &CompensationPlan,
    rough: impl Fn(&mut DeviceAnswers) + Sync,
) -> CompensationStudy {
    let models = CompensationModels {
        fast: |device: &Device, questions: &DeviceQuestions| {
            let mut answers = network(device, questions, scenario)?;
            rough(&mut answers);
            Ok([answers.clone(), answers])
        },
        slow: |device: &Device, questions: &DeviceQuestions| network(device, questions, scenario),
        checks: 0,
        fast_at_once: NonZeroUsize::MIN,
        slow_at_once: NonZeroUsize::MIN,
    };
    CompensationStudy::of_models(&device(), scenario, plan, &models)
        .expect("the network has an answer for all devices")
}

/// The best three do not contain the best one. The errors of both models for a number of thermometers are those of its own set: those of a study that can choose nothing else.
#[test]
fn each_number_has_its_own_set() {
    for text in [WARM_ROOM, SWITCHED_ON] {
        let scenario = on_the_bar(text);
        let nodes = [
            "bar_right_back",
            "bar_right_front",
            "camera_left",
            "camera_right",
            "board",
        ];
        let plan = CompensationPlan {
            candidates: nodes.map(str::to_owned).to_vec(),
            most: 4,
            ..plan()
        };
        // Each thermometer is wrong in another way, in both models.
        let wrong = |answers: &mut DeviceAnswers, part: f64| {
            let ids = answers.response.node_ids.iter();
            let parts: Vec<f64> = ids
                .zip(1_u8..)
                .map(|(_, it)| part * f64::from(it))
                .collect();
            let runs = answers
                .runs
                .iter_mut()
                .flat_map(|run| &mut run.temperatures);
            for temperatures in runs.chain([&mut answers.settled.temperatures]) {
                for ((value, part), reference) in temperatures
                    .iter_mut()
                    .zip(&parts)
                    .zip(&answers.response.reference_temperatures)
                {
                    *value += part * (*value - reference);
                }
            }
        };
        let rough = |answers: &mut DeviceAnswers| wrong(answers, 1e-3);
        let slow = |_: &Device, answers: &mut DeviceAnswers| {
            wrong(answers, -2e-3);
            Ok(())
        };
        let all = study(&scenario, &plan, 4, rough, slow).unwrap();
        let sets = &all.thermometers;
        let contains = |pair: &[Vec<String>]| pair[0].iter().all(|id| pair[1].contains(id));
        assert!(!sets.windows(2).all(contains), "{sets:?}");
        let check = all.fast_model.unwrap();
        for (count, set) in sets.iter().enumerate().skip(1) {
            let only = CompensationPlan {
                candidates: set.clone(),
                most: count,
                ..plan.clone()
            };
            let only = study(&scenario, &only, 4, rough, slow)
                .unwrap()
                .fast_model
                .unwrap();
            for (one, other) in [
                (&only.nominal_model, &check.nominal_model),
                (&only.own_runs, &check.own_runs),
            ] {
                assert!(
                    one[count].estimate.norm() > 1e-9
                        && one[count].largest_difference.norm() > 1e-9
                );
                assert_eq!(one[count], other[count], "{set:?}");
            }
        }
    }
}

/// The rougher version has the cameras elsewhere. Readings and drifts are the same, but the drifts are other errors. So another choice can only come from its own cameras.
#[test]
fn another_choice_because_of_the_optics() {
    let scenario = on_the_bar(SWITCHED_ON);
    let plan = CompensationPlan { most: 4, ..plan() };
    let alone = CompensationStudy::new(&device(), &scenario, &plan).unwrap();
    // The pair gets half a metre wider, so depth counts for less.
    let rough = |answers: &mut DeviceAnswers| {
        let response = &mut answers.response;
        let poses = response.frame_ids.iter().zip(&mut response.reference_poses);
        for (_, pose) in poses.filter(|(id, _)| is_of_a_camera(id) && id.ends_with("_left")) {
            pose.translation.vector.x -= 0.5;
        }
    };
    let found = study(&scenario, &plan, 4, rough, good).unwrap();
    assert_same(&found, &alone);
    let chosen = found.fast_model.unwrap().rough_thermometers;
    assert_eq!(chosen.len(), 5);
    assert_ne!(chosen, alone.thermometers);
}

/// The error is exact but for the turn of the cameras in the reference state, whose axes are those of the bar, and for rounding.
#[track_caller]
fn assert_length(found: Vector3<f64>, length: Vector3<f64>) {
    assert!(
        (found - length).norm() < 1e-3 * length.norm(),
        "{found} {length}"
    );
}

/// A slow model in which one thermometer shows 0.3 K more: the corrections that use it are wrong by what they make of 0.3 K, and the others are not.
#[test]
fn a_known_error_of_a_reading() {
    let scenario = on_the_bar(SWITCHED_ON);
    let mut plan = plan();
    plan.candidates.insert(0, "bar_right_back".to_owned());
    plan.most = 3;
    let alone = CompensationStudy::new(&device(), &scenario, &plan).unwrap();
    let chosen = &alone.thermometers;
    let wrong = |node: &str| {
        // The optics of the camera must not see it, so this is a node without a camera.
        let slow = |_: &Device, answers: &mut DeviceAnswers| {
            let position = answers.response.node_ids.iter().position(|id| id == node);
            let runs = answers
                .runs
                .iter_mut()
                .flat_map(|run| &mut run.temperatures);
            for temperatures in runs.chain([&mut answers.settled.temperatures]) {
                temperatures[position.unwrap()] += 0.3;
            }
            Ok(())
        };
        let found = study(&scenario, &plan, 4, right, slow).unwrap();
        found.fast_model.unwrap()
    };
    println!("{chosen:?}");
    assert!(chosen.iter().flatten().all(|id| id != "board"));
    let check = wrong("board");
    assert_eq!(check.reading_difference, 0.0);

    let uses = |count: usize| chosen[count].iter().any(|id| id == "bar_right_front");
    // It is among the best two and not among the best three. Its reading counts all the same.
    assert!(uses(2) && !uses(3));
    let check = wrong("bar_right_front");
    assert!((check.reading_difference - 0.3).abs() < 1e-9);
    for (count, error) in check.nominal_model.iter().enumerate() {
        assert_eq!(
            error.largest_difference.norm() > 1e-9,
            uses(count),
            "{count} {error:?}"
        );
        // Each random device has a correction of its own, which makes something else of the 0.3 K.
        let own = check.own_runs[count].largest_difference;
        assert_eq!((own - error.largest_difference).norm() > 1e-9, uses(count));
    }
}

fn no_solution() -> StudyError {
    StudyError::OtherModel {
        what: "no solution".to_owned(),
    }
}

/// A slow model that fails for random devices, and no check at all. The study is there, and says that it deserves no trust.
#[test]
fn a_slow_model_that_fails() {
    let scenario = on_the_bar(SWITCHED_ON);
    let alone = CompensationStudy::new(&device(), &scenario, &plan()).unwrap();
    let nominal = device();
    let slow = |device: &Device, _: &mut DeviceAnswers| match *device == nominal {
        true => Ok(()),
        false => Err(no_solution()),
    };
    let found = study(&scenario, &plan(), 2, right, slow).unwrap();
    assert_same(&found, &alone);
    let check = found.fast_model.unwrap();
    assert_eq!((check.checked, check.failed, check.doubtful), (0, 3, true));
    assert_eq!(check.first_failure.as_deref(), Some("no solution"));

    // One failure among good devices is enough, and no check as well.
    let asked = AtomicUsize::new(0);
    let once = |_: &Device, _: &mut DeviceAnswers| match asked.fetch_add(1, Ordering::Relaxed) {
        1 => Err(no_solution()),
        _ => Ok(()),
    };
    let check = study(&scenario, &plan(), 1, right, once)
        .unwrap()
        .fast_model
        .unwrap();
    assert_eq!((check.checked, check.failed, check.doubtful), (2, 1, true));

    // The devices of the check come after the 12 of the study and two draws for the nominal one. If the fast model fails for them, nobody has compared anything.
    let asked = AtomicUsize::new(0);
    let models = CompensationModels {
        fast: |device: &Device, questions: &DeviceQuestions| {
            if asked.fetch_add(1, Ordering::Relaxed) >= 14 {
                return Err(no_solution());
            }
            let found = network(device, questions, &scenario)?;
            Ok([found.clone(), found])
        },
        slow: |device: &Device, questions: &DeviceQuestions| network(device, questions, &scenario),
        checks: 2,
        fast_at_once: NonZeroUsize::MIN,
        slow_at_once: NonZeroUsize::MIN,
    };
    let found = CompensationStudy::of_models(&nominal, &scenario, &plan(), &models).unwrap();
    assert_same(&found, &alone);
    let check = found.fast_model.unwrap();
    assert_eq!((check.checked, check.failed, check.doubtful), (0, 2, true));
    let reason = "the fast model has no result for any of 20 random devices";
    assert_eq!(check.first_failure.as_deref(), Some(reason));

    // Without the nominal device, nobody knows its warnings.
    let error = study(&scenario, &plan(), 2, right, |_, _| Err(no_solution())).unwrap_err();
    assert_eq!(error.to_string(), "no solution");
}

/// Each device costs the slow model one run, or two states of rest more for the nominal one. Its warnings count.
#[test]
fn what_the_slow_model_is_asked() {
    let warning = |node: &str| Warning::LongNode {
        node: node.to_owned(),
        ratio: 1.0,
    };
    for (text, has_history) in [(WARM_ROOM, false), (SWITCHED_ON, true)] {
        let scenario = on_the_bar(text);
        let nominal = device();
        let asked = AtomicU32::new(0);
        let slow = |device: &Device, answers: &mut DeviceAnswers| {
            asked.fetch_add(1, Ordering::Relaxed);
            let states: Vec<usize> = answers.runs.iter().map(|run| run.motions.len()).collect();
            // A run that judges a correction has 4 · 3 + 1 states.
            let first = scenario
                .history
                .as_ref()
                .map_or(13, |history| history.times.len());
            if *device == nominal {
                assert_eq!(states, [first, 1, 1]);
                let room = |run: usize| answers.runs[run].temperatures[0][0];
                assert!(room(1) > 308.15 && (room(2) - 288.15).abs() < 1e-6);
                answers.runs[1].warnings.push(warning("warm"));
                answers.runs[2].warnings.push(warning("cold"));
            } else {
                assert_eq!(states, [first]);
                answers.settled.warnings.push(warning("random"));
            }
            Ok::<_, StudyError>(())
        };
        let models = CompensationModels {
            fast: |device: &Device, questions: &DeviceQuestions| {
                let mut best = network(device, questions, &scenario)?;
                best.settled.warnings.push(warning("fast"));
                best.runs[0].warnings.push(warning("fast"));
                best.response.warnings.push(warning("fast"));
                Ok([best.clone(), best])
            },
            slow: |device: &Device, questions: &DeviceQuestions| {
                let mut answers = network(device, questions, &scenario)?;
                slow(device, &mut answers)?;
                Ok(answers)
            },
            checks: 3,
            fast_at_once: NonZeroUsize::MIN,
            slow_at_once: NonZeroUsize::MIN,
        };
        let found = CompensationStudy::of_models(&nominal, &scenario, &plan(), &models).unwrap();
        assert_eq!(asked.into_inner(), 4);
        let warnings = &found.thermal_warnings;
        let has = |node: &str| warnings.contains(&warning(node));
        assert!(has("warm") && has("cold") && !has("fast") && !has("random"));
        assert_eq!(scenario.history.is_some(), has_history);
    }
}

/// Answers that do not fit the questions, and a thermometer without a temperature.
#[test]
fn answers_that_do_not_fit() {
    let scenario = on_the_bar(SWITCHED_ON);
    let error = |slow: &(dyn Fn(&mut DeviceAnswers) + Sync)| {
        let slow = |_: &Device, answers: &mut DeviceAnswers| {
            slow(answers);
            Ok(())
        };
        study(&scenario, &plan(), 1, right, slow)
            .unwrap_err()
            .to_string()
    };
    let found = error(&|answers| answers.runs.truncate(1));
    assert!(found.ends_with("it has 1 runs instead of 3"), "{found}");
    let found = error(&|answers| answers.runs[0].motions.truncate(2));
    assert!(found.contains("a run has 2 states instead of"), "{found}");
    let found = error(&|answers| answers.response.datum = "board".to_owned());
    assert!(found.contains("measured against `board`"), "{found}");
    let found = error(&|answers| {
        let ids = answers.response.node_ids.iter_mut();
        ids.filter(|id| *id == "board").for_each(|id| id.push('s'));
    });
    assert_eq!(
        found,
        "the model has no temperature for the node `board`, so no thermometer can sit there"
    );
}
