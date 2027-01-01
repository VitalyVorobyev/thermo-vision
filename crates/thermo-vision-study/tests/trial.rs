//! Corrections judged by runs that they do not know. Evidence of kind A: everything is computed, the "real" devices too.

use nalgebra::{Point3, Vector2, Vector3, Vector6};
use thermo_vision_device::{Device, DocumentError};
use thermo_vision_graph::{LinearModel, Loads};
use thermo_vision_optics::{CameraDrift, RigModel};
use thermo_vision_study::{
    CompensationError, Conditions, DriftEstimator, Event, Judgement, MeasurementFrame,
    ObservedState, Run, StereoPair, StudyError, Thermometers, random_device,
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
    let mut all_times = Vec::new();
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
        assert!(all_times.iter().all(|times| *times != &run.times[1..]));
        all_times.push(&run.times[1..]);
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

/// The error with a correction is of first order in the drift. Here it is compared with the full calculation, in both frames, and for more and
/// fewer points than a pair has numbers that drift. Each of these has a part of its own: the one of state `i` is the `i`-th of 22.
#[test]
fn the_first_order_is_enough() {
    let device = device();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    // 0.1 mrad, 10 µm or 0.2 pixels, about what heat does here, and less for everything else.
    let drift = |number: usize, size: f64| {
        let of_camera = |camera: usize| {
            let part = |index: usize| {
                let own = number == 11 * camera + index;
                size * if own {
                    1.0
                } else {
                    0.03 * (1 + camera + index) as f64 / 12.0
                }
            };
            let mut drift = CameraDrift::default();
            drift.motion = Vector6::from_fn(|i, _| part(i) * if i < 3 { 1e-4 } else { 1e-5 });
            drift.focal_length = 0.2 * part(6);
            drift.principal_point = Vector2::new(0.2 * part(7), 0.2 * part(8));
            drift.tilt = Vector2::new(1e-4 * part(9), 1e-4 * part(10));
            drift
        };
        vec![of_camera(0), of_camera(1)]
    };
    // The estimate is 0.9 or 0.3 of the truth.
    for right in [0.9, 0.3] {
        let state = |number: usize, size: f64| ObservedState {
            readings: (0..22).map(|i| f64::from(u8::from(i == number))).collect(),
            drifts: drift(number, size),
        };
        let known: Vec<_> = (0..22).map(|number| state(number, right)).collect();
        let estimator = DriftEstimator::fit(&known, 0.0).unwrap();
        for frame in [MeasurementFrame::Datum, MeasurementFrame::FirstCamera] {
            let pair = StereoPair::new(&rig, "left", "right", frame).unwrap();
            for number in 0..22 {
                let truth = state(number, 1.0);
                for points in [&corners()[..], &corners()[..2], &corners().repeat(4)] {
                    let estimated = estimator.drift(&truth.readings).unwrap();
                    let left = pair.remaining_bias(&truth.drifts, &estimated, points);
                    let squares = left.unwrap().into_iter();
                    let sum: Vector3<f64> = squares
                        .map(|bias| bias.position.component_mul(&bias.position))
                        .sum();
                    let full = (sum / points.len() as f64).map(f64::sqrt);
                    let states = std::slice::from_ref(&truth);
                    let judged = Judgement::new(&pair, &estimator, states, points, 0.0).unwrap();
                    let difference = (judged.after - full).norm() / full.norm();
                    assert!(
                        difference < 1.5e-3,
                        "{frame:?} {number} {right}: {difference}"
                    );
                }
            }
        }
    }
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
    let squares_of = |seed: u64| -> Option<[f64; 2]> {
        let device = random_device(&nominal, seed).ok()?;
        let model = LinearModel::new(&device, "rig", &[]).unwrap();
        let rig = RigModel::new(&device, model.response()).ok()?;
        let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
        let nodes = ["bar_right_front", "camera_left", "camera_right", "board"];
        let thermometers = Thermometers::new(&rig, &nodes).unwrap();
        let observe = |runs: &[Run]| -> Vec<ObservedState> {
            let states = runs.iter().map(|run| run.observe(&model, &thermometers));
            states.collect::<Result<Vec<_>, _>>().unwrap().concat()
        };
        let draw = |seed| Run::draw(&nominal, &events, &conditions, 2, seed).unwrap();
        let estimator = DriftEstimator::fit(&observe(&draw(100 + seed)), NOISE).unwrap();
        let new = draw(200 + seed);
        // The settled state keeps its weight, and each of the seven sections has ten states instead of one.
        let mut dense = new.clone();
        let sections = (0..70).map(|i| 14_400.0 * ((f64::from(i) + 0.5) / 70.0).powi(2));
        let times: Vec<_> = [0.0; 10].into_iter().chain(sections).collect();
        for run in &mut dense {
            run.times.clone_from(&times);
        }
        Some([new, dense].map(|runs| {
            let judged = Judgement::new(&pair, &estimator, &observe(&runs), &corners(), NOISE);
            judged.unwrap().after.norm_squared()
        }))
    };
    let squares: Vec<_> = (1..=24).filter_map(squares_of).collect();
    assert!(squares.len() >= 20, "{}", squares.len());
    let [few, many] = [0, 1].map(|i| squares.iter().map(|squares| squares[i]).sum::<f64>());
    let ratio = (many / few).sqrt();
    assert!((0.9..1.1).contains(&ratio), "{ratio}");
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
        (10..=20).contains(&counts[0]) && counts[1..].iter().all(|&count| count >= 20),
        "{counts:?}"
    );
    let expected: [&[[f64; 2]]; 10] = [
        &[
            [195.2, 283.2],
            [136.7, 242.0],
            [109.7, 258.4],
            [120.9, 244.7],
            [148.8, 238.1],
            [144.5, 295.3],
        ],
        &[
            [45.7, 82.5],
            [42.9, 66.6],
            [25.5, 73.5],
            [28.1, 76.8],
            [30.7, 64.0],
            [78.1, 128.6],
            [38.2, 100.2],
        ],
        &[
            [28.1, 38.5],
            [23.2, 39.4],
            [24.1, 53.7],
            [23.2, 44.7],
            [20.8, 50.3],
            [73.4, 127.5],
            [37.9, 63.0],
        ],
        &[
            [37.1, 52.0],
            [25.6, 66.4],
            [24.1, 41.6],
            [23.0, 55.1],
            [21.6, 50.7],
            [71.4, 114.9],
            [37.2, 63.8],
        ],
        &[
            [37.0, 50.6],
            [36.0, 55.2],
            [21.2, 45.8],
            [16.6, 48.2],
            [19.5, 58.2],
            [30.2, 53.6],
            [37.0, 72.5],
        ],
        &[
            [13.8, 25.3],
            [15.2, 23.6],
            [11.3, 23.8],
            [4.5, 13.5],
            [13.5, 26.4],
            [14.6, 40.8],
            [16.3, 46.4],
        ],
        &[
            [12.3, 20.4],
            [17.1, 26.9],
            [9.7, 18.7],
            [7.7, 13.7],
            [10.2, 18.3],
            [20.7, 42.6],
            [10.2, 20.7],
        ],
        &[
            [24.7, 45.7],
            [31.3, 52.6],
            [14.9, 45.4],
            [14.6, 44.2],
            [15.0, 51.1],
            [22.0, 41.8],
            [15.4, 63.6],
        ],
        &[
            [3.1, 3.8],
            [3.5, 5.3],
            [1.7, 3.7],
            [1.5, 2.8],
            [5.2, 9.3],
            [2.7, 4.9],
            [2.2, 5.7],
        ],
        &[
            [2.1, 2.7],
            [3.4, 4.9],
            [1.3, 1.8],
            [1.2, 2.0],
            [3.5, 6.1],
            [1.6, 2.2],
            [1.5, 2.3],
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

/// Where the rules are broken.
#[track_caller]
fn places(error: &CompensationError) -> Vec<&str> {
    let CompensationError::Invalid(DocumentError::Invalid(violations)) = error else {
        panic!("{error:?}");
    };
    violations.iter().map(|found| found.path.as_str()).collect()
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
        ("states", |c| c.states = 1001),
        ("room", |c| c.room = [99.0, 290.0]),
        ("room", |c| c.room = [290.0, 1001.0]),
        ("power", |c| c.power = [1.0, 1001.0]),
        ("power", |c| c.power = [1.0, 0.9]),
    ] {
        let error = draw(&change).unwrap_err();
        assert_eq!(places(&error), [field]);
    }
    let same_room = Conditions {
        room: [300.0; 2],
        ..valid.clone()
    };
    for event in [Event::RoomStep, Event::RoomRamp] {
        let error = Run::draw(&device, &[event], &same_room, 1, 1).unwrap_err();
        assert_eq!(places(&error), ["room"]);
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
    // The drift is small, but the estimate is not.
    let far_off = ObservedState {
        readings: vec![0.11 / 0.2],
        ..steep.clone()
    };
    let error = Judgement::new(&pair, &steep_fit, &[far_off], &points, 0.0).unwrap_err();
    assert!(matches!(
        error,
        CompensationError::Study(StudyError::DriftNotSmall { .. })
    ));
}
