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
    let only = states.iter().map(|state| state.only(thermometers));
    only.collect::<Result<_, _>>().expect("all are known")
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
    let mut places = Vec::new();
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
        // Each section of the time has one state, at a place of its own in each run.
        assert_eq!(run.times[0], 0.0);
        for (i, time) in run.times.iter().enumerate().skip(1) {
            let [start, end] = [i - 1, i].map(|i| 14_400.0 * (i * i) as f64 / 121.0);
            assert!((start..=end).contains(time), "{i}: {time}");
            let place = ((time / 14_400.0).sqrt() * 11.0).fract();
            places.push(place);
        }
        // Each source has a power of its own.
        let on = if is_on(before, 0) { before } else { after };
        assert_ne!(part(on, 0), part(after, 1));
        assert_ne!(part(on, 0), part(after, 2));
    }
    // Everywhere in the sections. Five standard deviations of the mean of even numbers from 0 to 1.
    let mean = places.iter().sum::<f64>() / places.len() as f64;
    assert!(
        (mean - 0.5).abs() < 5.0 / (12.0 * places.len() as f64).sqrt(),
        "{mean}"
    );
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

    // Without any source that is on, only the room can change.
    let mut manifest = device.manifest().clone();
    for source in &mut manifest.thermal.sources {
        let power = &mut source.reference_power;
        (power.value, power.range) = (0.0, [0.0; 2]);
    }
    let cold = Device::new(manifest).unwrap();
    assert_eq!(Event::all(&cold), [Event::RoomStep, Event::RoomRamp]);
    let error = Run::draw(&device, &[switched("camera_left")], &conditions(), 1, 1).unwrap_err();
    assert!(matches!(error, CompensationError::SourceIsOff { .. }));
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

/// A device and a run with the same seed must not have the same random numbers: here, the first one of each.
#[test]
fn one_seed_for_a_device_and_a_run() {
    let nominal = device();
    let known = nominal.manifest().quantities();
    let first = known
        .iter()
        .position(|one| one.quantity.range[0] < one.quantity.range[1]);
    let first = first.unwrap();
    let same = (0..100).filter(|&seed| {
        // Few drawn devices contradict themselves; they do not count.
        let Ok(one) = random_device(&nominal, seed) else {
            return false;
        };
        let above = one.manifest().quantities()[first].quantity.value > known[first].quantity.value;
        let run = Run::draw(&nominal, &[Event::WarmUp], &conditions(), 1, seed).unwrap();
        above == (run[0].history[1].loads.ambient_temperature > 298.15)
    });
    // Four standard deviations of a fair coin are 20.
    let same = same.count();
    assert!((30..70).contains(&same), "{same}");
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

/// The error that is left does not depend on how many states of the new runs are looked at. It did if all runs had the same times: between these,
/// the error was nearly twice as large, since the fit did not know of it.
#[test]
fn a_denser_look() {
    let nominal = device();
    let events = Event::all(&nominal);
    let conditions = Conditions {
        states: 8,
        ..conditions()
    };
    let mut squares = [0.0; 2];
    for seed in [1, 2, 3, 4, 5, 6] {
        let Ok(device) = random_device(&nominal, seed) else {
            continue;
        };
        let model = LinearModel::new(&device, "rig", &[]).unwrap();
        let rig = RigModel::new(&device, model.response()).unwrap();
        let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
        let thermometers = Thermometers::new(
            &rig,
            &["bar_right_front", "camera_left", "camera_right", "board"],
        )
        .unwrap();
        let observe = |runs: &[Run]| -> Vec<ObservedState> {
            let states = runs.iter().map(|run| run.observe(&model, &thermometers));
            states.collect::<Result<Vec<_>, _>>().unwrap().concat()
        };
        let draw = |seed| Run::draw(&nominal, &events, &conditions, 2, seed).unwrap();
        let estimator = DriftEstimator::fit(&observe(&draw(100 + seed)), NOISE).unwrap();
        let new = draw(200 + seed);
        let mut dense = new.clone();
        for run in &mut dense {
            run.times = (0..60)
                .map(|i| 14_400.0 * (f64::from(i) / 59.0).powi(2))
                .collect();
        }
        for (squares, runs) in squares.iter_mut().zip([new, dense]) {
            let judged = Judgement::new(&pair, &estimator, &observe(&runs), &corners(), NOISE);
            *squares += judged.unwrap().after.norm_squared();
        }
    }
    let ratio = (squares[1] / squares[0]).sqrt();
    assert!((0.85..1.18).contains(&ratio), "{ratio}");
}

/// The tables in the book: depth error in micrometres for devices drawn from the ranges of the example, each with runs of its own.
#[test]
fn the_tables_in_the_book() {
    const DEVICES: usize = 30;
    let nominal = device();
    let events = Event::all(&nominal);
    let conditions = conditions();
    let draw = |events: &[Event], count, seed| {
        Run::draw(&nominal, events, &conditions, count, seed).unwrap()
    };
    let observe = |device: &Device, runs: &[Run]| -> Vec<Vec<ObservedState>> {
        let model = LinearModel::new(device, "rig", &[]).unwrap();
        let rig = RigModel::new(device, model.response()).unwrap();
        let thermometers = Thermometers::new(&rig, &NODES).unwrap();
        let states = runs.iter().map(|run| run.observe(&model, &thermometers));
        states.collect::<Result<_, _>>().unwrap()
    };
    let of_the_model = observe(&nominal, &draw(&events, 4, 0)).concat();
    // The optics refuse some devices whose drawing does not fit their focal length.
    let devices: Vec<(u64, Device)> = (1..)
        .filter_map(|seed| Some((seed, random_device(&nominal, seed).ok()?)))
        .filter(|(_, device)| {
            let model = LinearModel::new(device, "rig", &[]).unwrap();
            RigModel::new(device, model.response()).is_ok()
        })
        .take(DEVICES)
        .collect();

    let points = corners();
    let sets: [&[usize]; 3] = [&[2], &[2, 3], &[0, 1, 2, 3]];
    // For one device: the error without a correction in a new run of each kind, and then for each set of thermometers and each
    // way to fit the error in the runs of the fit and in the new ones.
    let judge_all = |seed: u64, device: &Device| -> Vec<Vec<f64>> {
        let warm_ups = observe(device, &draw(&[Event::WarmUp], 6, 1000 + seed)).concat();
        let mixed = observe(device, &draw(&events, 1, 2000 + seed)).concat();
        let new = observe(device, &draw(&events, 1, 3000 + seed));
        let model = LinearModel::new(device, "rig", &[]).unwrap();
        let rig = RigModel::new(device, model.response()).unwrap();
        let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
        let mut rows = vec![Vec::new()];
        for set in sets {
            for (fitted, own) in [
                (&of_the_model, &mixed),
                (&warm_ups, &warm_ups),
                (&mixed, &mixed),
            ] {
                let estimator = DriftEstimator::fit(&with(fitted, set), NOISE).unwrap();
                let judge = |states: &Vec<ObservedState>| {
                    let states = with(states, set);
                    Judgement::new(&pair, &estimator, &states, &points, NOISE).unwrap()
                };
                let judged: Vec<_> = std::iter::once(own).chain(&new).map(judge).collect();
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
            .chunks(DEVICES.div_ceil(6))
            .map(|devices| {
                scope.spawn(move || {
                    let judged = devices
                        .iter()
                        .map(|(seed, device)| judge_all(*seed, device));
                    judged.collect::<Vec<_>>()
                })
            })
            .collect();
        let judged = threads.into_iter().map(|thread| thread.join().unwrap());
        judged.flatten().collect()
    });
    // The median, and what three of the thirty devices exceed.
    let summary = |row: usize| -> Vec<[f64; 2]> {
        let columns = 0..judged[0][row].len();
        columns
            .map(|column| {
                let mut values: Vec<_> = judged.iter().map(|rows| rows[row][column]).collect();
                values.sort_by(f64::total_cmp);
                [0.5 * (values[14] + values[15]), values[26]]
            })
            .collect()
    };
    let better = |a: usize, b: usize, column: usize| {
        let better = judged
            .iter()
            .filter(|rows| rows[a][column] < rows[b][column]);
        better.count()
    };
    // Four thermometers, for each kind of new run: a fit to warm-ups of the device against the model, and a fit to different runs
    // against warm-ups.
    for event in 1..=events.len() {
        assert!(better(8, 7, event) >= 27);
    }
    let counts: Vec<_> = (1..=events.len())
        .map(|event| better(9, 8, event))
        .collect();
    assert!(
        (10..=20).contains(&counts[0]) && counts[1..].iter().all(|&count| count >= 22),
        "{counts:?}"
    );
    let expected: [&[[f64; 2]]; 10] = [
        &[
            [199.3, 283.3],
            [110.2, 204.7],
            [122.9, 206.7],
            [145.8, 247.2],
            [108.8, 280.2],
            [115.9, 243.0],
        ],
        &[
            [48.1, 68.5],
            [40.7, 67.6],
            [27.5, 53.1],
            [28.7, 50.1],
            [33.6, 64.4],
            [67.6, 120.5],
            [34.3, 65.1],
        ],
        &[
            [27.2, 40.0],
            [22.1, 41.4],
            [21.4, 37.8],
            [16.5, 36.9],
            [22.5, 47.6],
            [57.0, 118.8],
            [28.7, 62.3],
        ],
        &[
            [42.4, 60.8],
            [25.4, 47.1],
            [20.2, 37.1],
            [20.4, 39.2],
            [25.5, 56.2],
            [60.9, 114.6],
            [35.0, 62.2],
        ],
        &[
            [33.0, 48.9],
            [34.7, 59.9],
            [20.3, 43.4],
            [18.3, 41.2],
            [26.1, 42.3],
            [28.4, 67.3],
            [27.7, 82.3],
        ],
        &[
            [14.6, 21.2],
            [15.3, 23.4],
            [8.5, 18.8],
            [5.9, 24.8],
            [12.1, 27.7],
            [14.7, 68.7],
            [13.8, 36.3],
        ],
        &[
            [11.7, 20.3],
            [16.4, 28.5],
            [7.0, 19.5],
            [4.9, 15.7],
            [11.1, 24.0],
            [13.6, 48.8],
            [12.2, 32.6],
        ],
        &[
            [23.9, 39.9],
            [31.7, 52.8],
            [15.3, 48.7],
            [16.0, 33.6],
            [19.1, 42.8],
            [16.0, 58.5],
            [16.4, 36.2],
        ],
        &[
            [3.1, 3.8],
            [2.9, 5.2],
            [1.7, 4.2],
            [1.7, 3.1],
            [4.7, 8.9],
            [2.9, 9.3],
            [2.4, 4.9],
        ],
        &[
            [2.2, 2.8],
            [3.3, 4.6],
            [1.2, 1.8],
            [1.2, 1.5],
            [4.0, 5.4],
            [1.7, 2.4],
            [1.6, 2.3],
        ],
    ];
    for (row, expected) in expected.into_iter().enumerate() {
        let found = summary(row);
        assert_eq!(found.len(), expected.len());
        // Printed with one digit after the point.
        let mut differences = found.as_flattened().iter().zip(expected.as_flattened());
        assert!(
            differences.all(|(a, b)| (a - b).abs() < 0.051),
            "{row}: {found:.2?}"
        );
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
    assert!(draw(&|c| (c.room, c.power) = ([300.0; 2], [1.0; 2])).is_ok());
    for (field, change) in [
        ("room", (|c| c.room = [300.0, 290.0]) as fn(&mut Conditions)),
        ("room", |c| c.room = [0.0, 290.0]),
        ("room", |c| c.room = [290.0, f64::INFINITY]),
        ("power", |c| c.power = [0.0, 1.0]),
        ("power", |c| c.power = [f64::NAN, 1.0]),
        ("duration", |c| c.duration = 0.0),
        ("duration", |c| c.duration = f64::INFINITY),
        ("states", |c| c.states = 1),
    ] {
        let error = draw(&change).unwrap_err();
        assert_eq!(error, CompensationError::InvalidConditions { field });
    }
    let same_room = Conditions {
        room: [300.0; 2],
        ..valid.clone()
    };
    for event in [Event::RoomStep, Event::RoomRamp] {
        let error = Run::draw(&device, &[event], &same_room, 1, 1).unwrap_err();
        assert_eq!(
            error,
            CompensationError::InvalidConditions { field: "room" }
        );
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
    assert_eq!(judge(&states, &[], 0.1), Err(CompensationError::NoPoints));
    // A large drift per kelvin of a noise that is small or zero.
    let steep = ObservedState {
        readings: vec![1e-5],
        drifts: vec![states[0].drifts[0], {
            let mut drift = CameraDrift::default();
            drift.motion[1] = 2e-6;
            drift
        }],
    };
    let steep_fit = DriftEstimator::fit(std::slice::from_ref(&steep), 0.0).unwrap();
    for noise in [0.0, 1e-6] {
        assert!(
            Judgement::new(
                &pair,
                &steep_fit,
                std::slice::from_ref(&steep),
                &points,
                noise
            )
            .is_ok()
        );
    }
    assert!(matches!(
        judge(&states, &points, -0.1),
        Err(CompensationError::InvalidNoise { .. })
    ));
}
