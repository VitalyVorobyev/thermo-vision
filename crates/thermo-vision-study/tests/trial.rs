//! Corrections judged by runs that they do not know. Evidence of kind A: everything is computed, the "real" devices too.

use nalgebra::{Point3, Vector3};
use thermo_vision_device::Device;
use thermo_vision_graph::{LinearModel, Loads};
use thermo_vision_optics::{CameraDrift, RigModel};
use thermo_vision_study::{
    CompensationError, Conditions, DriftEstimator, Event, Judgement, MeasurementFrame,
    ObservedState, Run, StereoPair, Thermometers, random_device,
};

const NODES: [&str; 7] = [
    "bar_left_front",
    "bar_right_front",
    "camera_left",
    "camera_right",
    "bar_left_back",
    "bar_right_back",
    "board",
];

/// Of the thermometers, in kelvin.
const NOISE: f64 = 0.05;

fn device() -> Device {
    let text = include_str!("../../../examples/stereo-rig.json");
    Device::from_json(text).expect("the example is valid")
}

/// Rooms from 15 to 35 °C, four hours.
fn conditions() -> Conditions {
    Conditions {
        room: [288.15, 308.15],
        power: [0.7, 1.3],
        duration: 14_400.0,
        states: 12,
    }
}

fn corners() -> Vec<Point3<f64>> {
    let mut corners = Vec::new();
    for x in [0.04, 0.2] {
        for y in [-0.1, 0.1] {
            corners.extend([0.6, 1.0].map(|z| Point3::new(x, y, z)));
        }
    }
    corners
}

fn switched(source: &str) -> Event {
    Event::Switched {
        source: source.to_owned(),
    }
}

/// The states with only some of the thermometers, given by their positions in [`NODES`].
fn with(states: &[ObservedState], thermometers: &[usize]) -> Vec<ObservedState> {
    let only = |state: &ObservedState| ObservedState {
        readings: thermometers.iter().map(|&i| state.readings[i]).collect(),
        drifts: state.drifts.clone(),
    };
    states.iter().map(only).collect()
}

#[test]
fn runs_within_the_conditions() {
    let device = device();
    let events = Event::all(&device);
    let sources = ["board", "camera_left", "camera_right"];
    let mut expected = vec![Event::WarmUp, Event::RoomStep, Event::RoomRamp];
    expected.extend(sources.map(switched));
    assert_eq!(events, expected);

    let conditions = conditions();
    let runs = Run::draw(&device, &events, &conditions, 40, 7).unwrap();
    assert_eq!(runs.len(), 240);
    assert_eq!(
        runs,
        Run::draw(&device, &events, &conditions, 40, 7).unwrap()
    );
    let others = Run::draw(&device, &events, &conditions, 40, 8).unwrap();
    assert!(
        runs.iter()
            .zip(&others)
            .all(|(a, b)| a.history != b.history)
    );

    let reference = Loads::reference(&device).source_powers;
    let part = |loads: &Loads, source: usize| loads.source_powers[source] / reference[source];
    let is_on = |loads: &Loads, source: usize| (0.7..=1.3).contains(&part(loads, source));
    let mut turned_on = 0;
    for run in &runs {
        let [before, after] = run.history.as_slice() else {
            panic!("two entries")
        };
        let ramp = run.event == Event::RoomRamp;
        assert_eq!(
            (before.time, after.time),
            (0.0, if ramp { 14_400.0 } else { 0.0 })
        );
        let (before, after) = (&before.loads, &after.loads);
        for loads in [before, after] {
            assert!((288.15..=308.15).contains(&loads.ambient_temperature));
        }
        let same_room = before.ambient_temperature == after.ambient_temperature;
        match &run.event {
            Event::WarmUp => {
                assert_eq!(before.source_powers, [0.0; 3]);
                assert!((0..3).all(|source| is_on(after, source)));
                assert!(same_room);
            }
            Event::RoomStep | Event::RoomRamp => {
                assert_eq!(before.source_powers, after.source_powers);
                assert!((0..3).all(|source| is_on(after, source)));
                assert!(!same_room);
            }
            Event::Switched { source } => {
                assert!(same_room);
                for (index, id) in sources.iter().enumerate() {
                    let powers = [before, after].map(|loads| loads.source_powers[index]);
                    if id == source {
                        let on = if powers[0] == 0.0 { after } else { before };
                        turned_on += u32::from(powers[0] == 0.0);
                        assert!(is_on(on, index) && powers.contains(&0.0));
                    } else {
                        assert!(is_on(after, index) && powers[0] == powers[1]);
                    }
                }
            }
        }
        assert_eq!(run.times.len(), 12);
        assert_eq!((run.times[0], run.times[5]), (100.0, 3600.0));
        assert_eq!(run.times[11], 14_400.0);
    }
    // Of 120: five standard deviations of a fair coin are 27.
    assert!((33..88).contains(&turned_on), "{turned_on}");
    // The whole range is used.
    let rooms = runs
        .iter()
        .map(|run| run.history[1].loads.ambient_temperature);
    let (low, high) = rooms.fold((f64::MAX, f64::MIN), |(low, high), room| {
        (low.min(room), high.max(room))
    });
    assert!(low < 289.0 && high > 307.0, "{low} {high}");
}

/// A source that is off in the reference state has no power to go on with.
#[test]
fn a_source_that_is_off() {
    let mut manifest = device().into_manifest();
    let power = &mut manifest.thermal.sources[1].reference_power;
    (power.value, power.range) = (0.0, [0.0; 2]);
    let device = Device::new(manifest).unwrap();
    assert!(!Event::all(&device).contains(&switched("camera_left")));
    assert_eq!(Event::all(&device).len(), 5);
}

#[test]
fn a_random_device() {
    let nominal = device();
    let one = random_device(&nominal, 1).unwrap();
    assert_eq!(one, random_device(&nominal, 1).unwrap());
    assert_ne!(one, random_device(&nominal, 2).unwrap());
    let (nominal, one) = (nominal.manifest().quantities(), one.manifest().quantities());
    for (nominal, one) in nominal.iter().zip(&one) {
        let ([low, high], value) = (nominal.quantity.range, one.quantity.value);
        assert_eq!(one.quantity.range, [value; 2]);
        if low == high {
            assert_eq!(value, nominal.quantity.value);
        } else {
            assert_ne!(value, nominal.quantity.value);
            // Three times the range holds every draw but one in 10⁸ of a normal quantity.
            let beyond = (value - nominal.quantity.value).abs() / (high - low);
            assert!(beyond < 1.5, "{}: {beyond}", nominal.place);
        }
    }
}

/// The parts of a judgement, for states and an estimator that are made up.
#[test]
fn the_judgement_by_hand() {
    let device = device();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
    // The second camera moves away by 1 µm per kelvin of the first thermometer, the second one shows something else.
    let drift = |shift: f64| {
        let mut drift = CameraDrift::default();
        drift.motion[3] = shift * 1e-6;
        vec![CameraDrift::default(), drift]
    };
    let state = |a: f64, b: f64, shift: f64| ObservedState {
        readings: vec![a, b],
        drifts: drift(shift),
    };
    let known = [state(1.0, 0.0, 1.0), state(0.0, 1.0, -0.5)];
    let estimator = DriftEstimator::fit(&known, 0.0).unwrap();
    let points = corners();
    let judge = |states: &[ObservedState], noise| {
        Judgement::new(&pair, &estimator, states, &points, noise).unwrap()
    };
    let rms = |shift: f64| {
        let bias = pair.bias(&drift(shift), &points).unwrap();
        let squares: Vector3<f64> = (bias.iter())
            .map(|bias| bias.position.component_mul(&bias.position))
            .sum();
        (squares / points.len() as f64).map(f64::sqrt)
    };
    // The bias is linear but for a part of the order of the shift by the baseline: 7 µm by 0.24 m.
    let close = |a: Vector3<f64>, b: Vector3<f64>| (a - b).norm() < 1e-4 * b.norm();

    let right = judge(&known, 0.0);
    assert!(right.after.norm() < 1e-14 && right.from_noise == Vector3::zeros());
    // The mean square of 1 and 0.5.
    assert!(close(right.before, rms(0.625_f64.sqrt())), "{right:?}");
    // The first state is wrong by 3 µm, the second by nothing. The noise of 0.2 K acts through 1 and −0.5 µm/K.
    let wrong = judge(&[state(4.0, 0.0, 7.0), state(2.0, 2.0, 1.0)], 0.2);
    assert!(close(wrong.after, rms(3.0 / 2.0_f64.sqrt())), "{wrong:?}");
    assert!(close(wrong.before, rms(5.0)), "{wrong:?}");
    let from_noise = 0.2 * 1.25_f64.sqrt();
    assert!(close(wrong.from_noise, rms(from_noise)), "{wrong:?}");
    let both = (4.5 + from_noise * from_noise).sqrt();
    assert!(close(wrong.remaining(), rms(both)), "{wrong:?}");
}

/// The tables in the book: depth error in micrometres, for five devices drawn from the ranges of the example, as the median and the
/// worst of them.
#[test]
fn the_tables_in_the_book() {
    let nominal = device();
    let events = Event::all(&nominal);
    let conditions = conditions();
    let draw = |events: &[Event], count, seed| {
        Run::draw(&nominal, events, &conditions, count, seed).unwrap()
    };
    let (known_warm_ups, known) = (draw(&[Event::WarmUp], 6, 1), draw(&events, 1, 2));
    let new: Vec<_> = events
        .iter()
        .zip(3..)
        .map(|(event, seed)| draw(std::slice::from_ref(event), 3, seed))
        .collect();
    let observe = |device: &Device, runs: &[&[Run]]| -> Vec<Vec<ObservedState>> {
        let model = LinearModel::new(device, "rig", &[]).unwrap();
        let rig = RigModel::new(device, model.response()).unwrap();
        let thermometers = Thermometers::new(&rig, &NODES).unwrap();
        let states = |runs: &[Run]| {
            let states = runs.iter().map(|run| run.observe(&model, &thermometers));
            states.collect::<Result<Vec<_>, _>>().unwrap().concat()
        };
        runs.iter().map(|runs| states(runs)).collect()
    };
    let of_the_model = observe(&nominal, &[&known]).remove(0);
    // The optics refuse some devices whose drawing does not fit their focal length.
    let devices: Vec<Device> = (1..)
        .filter_map(|seed| random_device(&nominal, seed).ok())
        .filter(|device| {
            let model = LinearModel::new(device, "rig", &[]).unwrap();
            RigModel::new(device, model.response()).is_ok()
        })
        .take(5)
        .collect();

    let points = corners();
    let sets: [&[usize]; 3] = [&[2], &[2, 3], &[0, 1, 2, 3]];
    // For one device: the error without a correction in the new runs of each kind, and then for each set of thermometers and each
    // way to fit the error in the known runs and in the new ones of each kind.
    let judge_all = |device: &Device| -> Vec<Vec<f64>> {
        let mut runs: Vec<&[Run]> = vec![&known, &known_warm_ups];
        runs.extend(new.iter().map(Vec::as_slice));
        let states = observe(device, &runs);
        let (known, warm_ups, new) = (&states[0], &states[1], &states[2..]);
        let model = LinearModel::new(device, "rig", &[]).unwrap();
        let rig = RigModel::new(device, model.response()).unwrap();
        let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
        let mut rows = vec![Vec::new()];
        for set in sets {
            for (fitted, own) in [(&of_the_model, known), (warm_ups, warm_ups), (known, known)] {
                let estimator = DriftEstimator::fit(&with(fitted, set), NOISE).unwrap();
                let judge = |states: &Vec<ObservedState>| {
                    let states = with(states, set);
                    Judgement::new(&pair, &estimator, &states, &points, NOISE).unwrap()
                };
                let judged: Vec<_> = std::iter::once(own).chain(new).map(judge).collect();
                if rows[0].is_empty() {
                    rows[0] = judged[1..].iter().map(|new| new.before.z * 1e6).collect();
                }
                rows.push(judged.iter().map(|one| one.remaining().z * 1e6).collect());
            }
        }
        rows
    };
    let judged: Vec<_> = std::thread::scope(|scope| {
        let judge_all = &judge_all;
        let threads: Vec<_> = devices
            .iter()
            .map(|device| scope.spawn(move || judge_all(device)))
            .collect();
        threads
            .into_iter()
            .map(|thread| thread.join().unwrap())
            .collect()
    });
    let summary = |row: usize| -> Vec<[f64; 2]> {
        let columns = 0..judged[0][row].len();
        columns
            .map(|column| {
                let mut values: Vec<_> = judged.iter().map(|rows| rows[row][column]).collect();
                values.sort_by(f64::total_cmp);
                [values[2], values[4]]
            })
            .collect()
    };
    let expected: [&[[f64; 2]]; 10] = [
        &[
            [168.0, 205.3],
            [130.6, 139.1],
            [163.4, 170.6],
            [79.2, 107.8],
            [203.7, 257.6],
            [139.6, 142.4],
        ],
        &[
            [40.5, 49.1],
            [34.8, 53.2],
            [25.3, 34.5],
            [30.0, 49.8],
            [28.8, 36.7],
            [55.7, 66.1],
            [41.3, 52.7],
        ],
        &[
            [22.8, 39.8],
            [16.3, 29.2],
            [27.9, 35.5],
            [29.8, 38.3],
            [24.1, 26.1],
            [49.0, 84.5],
            [61.3, 66.2],
        ],
        &[
            [23.9, 41.5],
            [30.0, 45.6],
            [20.6, 28.7],
            [25.4, 42.3],
            [18.7, 34.0],
            [32.3, 53.4],
            [29.1, 40.6],
        ],
        &[
            [19.2, 42.8],
            [23.2, 44.8],
            [16.5, 26.4],
            [19.9, 30.4],
            [16.3, 38.6],
            [18.8, 58.5],
            [45.5, 99.8],
        ],
        &[
            [7.1, 16.7],
            [8.6, 20.6],
            [3.7, 15.0],
            [8.9, 18.7],
            [14.5, 17.3],
            [11.6, 16.5],
            [29.9, 66.0],
        ],
        &[
            [8.0, 11.8],
            [10.1, 25.6],
            [4.8, 13.0],
            [9.1, 17.0],
            [15.9, 17.8],
            [9.1, 10.9],
            [33.4, 67.5],
        ],
        &[
            [15.8, 44.2],
            [12.2, 48.5],
            [10.3, 27.7],
            [12.9, 31.6],
            [14.7, 45.2],
            [16.8, 59.6],
            [9.9, 30.8],
        ],
        &[
            [2.0, 2.5],
            [3.5, 4.2],
            [1.8, 1.9],
            [3.1, 3.5],
            [11.6, 12.9],
            [4.7, 5.5],
            [4.4, 6.7],
        ],
        &[
            [1.5, 1.9],
            [3.9, 4.6],
            [2.0, 2.2],
            [2.1, 3.1],
            [12.4, 12.7],
            [2.7, 2.8],
            [4.5, 7.9],
        ],
    ];
    for (row, expected) in expected.into_iter().enumerate() {
        let found = summary(row);
        assert_eq!(found.len(), expected.len());
        // Printed with one digit after the point.
        let differences = found.as_flattened().iter().zip(expected.as_flattened());
        let close = differences.into_iter().all(|(a, b)| (a - b).abs() < 0.051);
        assert!(close, "{row}: {found:.2?}");
    }
}

#[test]
fn errors() {
    let device = device();
    let valid = conditions();
    let draw = |change: &dyn Fn(&mut Conditions)| {
        let mut conditions = valid.clone();
        change(&mut conditions);
        Run::draw(&device, &[Event::WarmUp], &conditions, 1, 1)
    };
    assert!(draw(&|_| {}).is_ok());
    // A range without a width is fine.
    assert!(draw(&|c| (c.room, c.power) = ([300.0; 2], [0.0; 2])).is_ok());
    for (field, change) in [
        ("room", (|c| c.room = [300.0, 290.0]) as fn(&mut Conditions)),
        ("room", |c| c.room = [0.0, 290.0]),
        ("room", |c| c.room = [290.0, f64::INFINITY]),
        ("power", |c| c.power = [-0.1, 1.0]),
        ("power", |c| c.power = [f64::NAN, 1.0]),
        ("duration", |c| c.duration = 0.0),
        ("duration", |c| c.duration = f64::INFINITY),
        ("states", |c| c.states = 0),
    ] {
        let error = draw(&change).unwrap_err();
        assert_eq!(error, CompensationError::InvalidConditions { field });
    }
    let unknown = Run::draw(&device, &[switched("fan")], &valid, 1, 1).unwrap_err();
    assert_eq!(unknown.to_string(), "there is no heat source `fan`");

    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::Datum).unwrap();
    let states = [ObservedState {
        readings: vec![1.0],
        drifts: vec![CameraDrift::default(); 2],
    }];
    let estimator = DriftEstimator::fit(&states, 0.0).unwrap();
    let judge = |states: &[ObservedState], points: &[Point3<f64>], noise| {
        Judgement::new(&pair, &estimator, states, points, noise)
    };
    let points = corners();
    assert_eq!(judge(&[], &points, 0.1), Err(CompensationError::NoStates));
    assert_eq!(judge(&states, &[], 0.1), Err(CompensationError::NoStates));
    assert!(matches!(
        judge(&states, &points, -0.1),
        Err(CompensationError::InvalidNoise { .. })
    ));
}
