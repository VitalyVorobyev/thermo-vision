//! The choice of thermometers. Evidence of kind A: made-up states with a known answer, and all combinations for the example.

use nalgebra::Point3;
use thermo_vision_device::Device;
use thermo_vision_graph::LinearModel;
use thermo_vision_optics::{CameraDrift, RigModel};
use thermo_vision_study::{
    CompensationError, Conditions, DriftEstimator, Event, Judgement, MeasurementFrame,
    ObservedState, Placement, Run, StereoPair, Thermometers, random_device,
};

const NODES: [&str; 7] = [
    "bar_left_back",
    "bar_left_front",
    "bar_right_back",
    "bar_right_front",
    "camera_left",
    "camera_right",
    "board",
];

/// Of the thermometers, in kelvin.
const NOISE: f64 = 0.05;

fn device() -> Device {
    let text = include_str!("../../../examples/stereo-rig.json");
    Device::from_json(text).expect("the example is valid")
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

/// The second camera moves away by so many micrometres.
fn state(readings: &[f64], shift: f64) -> ObservedState {
    let mut drift = CameraDrift::default();
    drift.motion[3] = shift * 1e-6;
    ObservedState {
        readings: readings.to_vec(),
        drifts: vec![CameraDrift::default(), drift],
    }
}

/// The drift is `a + b`. The first thermometer shows `b`, the second one something that has nothing to do with it, the third `a`, and the
/// last one `a + b` with an error `c`. Alone, the last is best. The best two are the first and the third, without the last: whoever adds one thermometer
/// after the other does not find them.
#[test]
fn a_known_answer() {
    let device = device();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
    let mut states = Vec::new();
    // All combinations of signs, so that a, b, c and the unrelated d are independent.
    for signs in 0..16 {
        let sign = |bit: u32| if signs >> bit & 1 == 1 { 1.0 } else { -1.0 };
        let (a, b, c, d) = (3.0 * sign(0), 2.0 * sign(1), 0.5 * sign(2), 10.0 * sign(3));
        states.push(state(&[b, d, a, a + b + c], a + b));
    }
    let choose = |most, noise| Placement::best(&pair, &states, &states, &corners(), noise, most);
    let placement = choose(9, 1e-6).unwrap();
    let found = placement.sets.iter().map(|set| set.thermometers.as_slice());
    let found: Vec<_> = found.collect();
    assert_eq!(found[..2], [&[3][..], &[0, 2]]);
    assert!(found[2].contains(&0) && found[2].contains(&2));
    assert_eq!((found[3], found.len()), (&[0, 1, 2, 3][..], 4));
    let error = |index: usize| {
        let judgement = &placement.sets[index].judgement;
        judgement.remaining().norm() / judgement.before.norm()
    };
    // The drift has a variance of 13, of which the last thermometer explains all but 13 · 0.25 / 13.25.
    let alone = (0.25_f64 / 13.25).sqrt();
    assert!((error(0) / alone - 1.0).abs() < 1e-4, "{}", error(0));
    // The others know all of it, but for their noise of 1e-6 K next to some kelvin.
    assert!((1..4).all(|index| error(index) < 1e-6));

    assert_eq!(choose(2, 1e-6).unwrap().sets, placement.sets[..2]);
    assert_eq!(choose(0, 1e-6).unwrap().sets, []);
    assert_eq!(choose(1, 0.0), Err(CompensationError::NoNoise));
    for noise in [-1.0, f64::NAN] {
        let error = choose(1, noise).unwrap_err();
        assert!(matches!(error, CompensationError::InvalidNoise { .. }));
    }
    let none = Placement::best(&pair, &[], &states, &corners(), 0.1, 1);
    assert_eq!(none, Err(CompensationError::NoStates));
    // The states that judge have another number of thermometers.
    let fewer = [state(&[1.0, 2.0], 1.0)];
    let more = [state(&[1.0, 2.0, 3.0, 4.0, 5.0], 1.0)];
    for (judge, found) in [(&fewer, 2), (&more, 5)] {
        let wrong = Placement::best(&pair, &states, judge, &corners(), 0.1, 1);
        let expected = 4;
        assert_eq!(
            wrong,
            Err(CompensationError::WrongNumberOfReadings { expected, found })
        );
    }
    let mut uneven = states.clone();
    uneven[3].readings.push(f64::NAN);
    let wrong = Placement::best(&pair, &uneven, &states, &corners(), 0.1, 1).unwrap_err();
    assert!(matches!(
        wrong,
        CompensationError::WrongNumberOfReadings { .. }
    ));
    let empty = [state(&[], 1.0)];
    let none = Placement::best(&pair, &empty, &empty, &corners(), 0.1, 1);
    assert_eq!(none, Err(CompensationError::NoThermometers));
    // Also if no thermometer is asked for.
    let none = Placement::best(&pair, &states, &[], &corners(), 0.1, 0);
    assert_eq!(none, Err(CompensationError::NoStates));
    let none = Placement::best(&pair, &states, &states, &[], 0.1, 0);
    assert_eq!(none, Err(CompensationError::NoPoints));
}

#[test]
fn some_of_the_readings() {
    let all = state(&[1.0, 2.0, 3.0], 4.0);
    let some = all.only(&[2, 0]).unwrap();
    assert_eq!(some, state(&[3.0, 1.0], 4.0));
    let unknown = all.only(&[0, 3]).unwrap_err();
    assert_eq!(unknown.to_string(), "there is no thermometer 3");
}

/// Equal thermometers at the same position of otherwise equal sets, where rounding has no part: the first is taken.
#[test]
fn the_first_of_equal_ones() {
    let device = device();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
    let states = [state(&[0.1, 2.0, 2.0], 3.0), state(&[0.3, 1.0, 1.0], 1.5)];
    let placement = Placement::best(&pair, &states, &states, &corners(), 0.1, 1).unwrap();
    assert_eq!(placement.sets[0].thermometers, [1]);

    // The same in a larger set: the last two are equal.
    let mut states = Vec::new();
    for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        states.push(state(&[9.0 * a, b, a, a], 3.0 * a + b));
    }
    let placement = Placement::best(&pair, &states, &states, &corners(), 0.1, 3).unwrap();
    assert_eq!(placement.sets[2].thermometers, [0, 1, 2]);
}

/// More sets than anybody wants to wait for. 39 places for four thermometers are possible.
#[test]
fn too_many_sets() {
    let device = device();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
    for (candidates, most, possible) in [
        (30, 2, true),
        (40, 4, false),
        (17, 10, false),
        (70, 70, false),
    ] {
        // Each thermometer shows something else, and the first one the drift.
        let states: Vec<_> = (0..candidates)
            .map(|one| {
                let readings: Vec<f64> = (0..candidates)
                    .map(|it| f64::from(u8::from(it == one)))
                    .collect();
                state(&readings, readings[0])
            })
            .collect();
        let found = Placement::best(&pair, &states, &states, &corners(), 1e-3, most);
        if possible {
            assert!(
                found
                    .unwrap()
                    .sets
                    .iter()
                    .all(|set| set.thermometers[0] == 0)
            );
        } else {
            assert_eq!(
                found,
                Err(CompensationError::TooManySets { candidates, most })
            );
        }
    }
}

/// The second camera moves a little along the line between the cameras, which changes the depth, and a lot across it, which does not. The
/// thermometer that shows the larger error is taken, although the other one leaves less error of the depth.
#[test]
fn not_only_depth() {
    let device = device();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
    let mut states = Vec::new();
    for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let mut state = state(&[a, b], a);
        state.drifts[1].motion[4] = 20e-6 * b;
        states.push(state);
    }
    let depth = |thermometer: usize| {
        let only = states.iter().map(|state| state.only(&[thermometer]));
        let only: Vec<_> = only.collect::<Result<_, _>>().unwrap();
        let estimator = DriftEstimator::fit(&only, 1e-3).unwrap();
        let judgement = Judgement::new(&pair, &estimator, &only, &corners(), 1e-3).unwrap();
        judgement.remaining().z
    };
    assert!(depth(0) < 0.5 * depth(1), "{} {}", depth(0), depth(1));
    let placement = Placement::best(&pair, &states, &states, &corners(), 1e-3, 1).unwrap();
    assert_eq!(placement.sets[0].thermometers, [1]);
}

/// The table in the book. The places are chosen with the nominal model only, and then used on other devices, with a fit to runs of the
/// device itself. All other sets of the same size are tried there, too.
#[test]
fn the_table_in_the_book() {
    const DEVICES: usize = 40;
    let nominal = device();
    let events = Event::all(&nominal);
    let conditions = Conditions {
        room: [288.15, 308.15],
        power: [0.7, 1.3],
        duration: 14_400.0,
        states: 8,
    };
    let points = corners();
    let with = |states: &[ObservedState], set: &[usize]| -> Vec<ObservedState> {
        let only = states.iter().map(|state| state.only(set));
        only.collect::<Result<_, _>>().unwrap()
    };
    // The best set of each size, and the error in micrometres for each set. The sets are given by their bits.
    let try_all = |device: &Device, seed: u64| -> (Vec<usize>, Vec<f64>) {
        let model = LinearModel::new(device, "rig", &[]).unwrap();
        let rig = RigModel::new(device, model.response()).unwrap();
        let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
        let thermometers = Thermometers::new(&rig, &NODES).unwrap();
        let [fit, judge] = [1000 + seed, 2000 + seed].map(|seed| {
            let runs = Run::draw(&nominal, &events, &conditions, 2, seed).unwrap();
            let states = runs.iter().map(|run| run.observe(&model, &thermometers));
            states.collect::<Result<Vec<_>, _>>().unwrap().concat()
        });
        let placement = Placement::best(&pair, &fit, &judge, &points, NOISE, 7).unwrap();
        let mut errors = vec![f64::INFINITY];
        for bits in 1_u32..128 {
            let set: Vec<usize> = (0..7).filter(|i| bits >> i & 1 == 1).collect();
            let estimator = DriftEstimator::fit(&with(&fit, &set), NOISE).unwrap();
            let judgement =
                Judgement::new(&pair, &estimator, &with(&judge, &set), &points, NOISE).unwrap();
            errors.push(judgement.remaining().norm() * 1e6);
        }
        let mut best = Vec::new();
        for (size, found) in (1..).zip(&placement.sets) {
            let bits: usize = found.thermometers.iter().map(|it| 1 << it).sum();
            let error = found.judgement.remaining().norm() * 1e6;
            assert!((error / errors[bits] - 1.0).abs() < 1e-9);
            // No other set of this size is better, here with all states and no short cut.
            let of_size = (1..128_usize).filter(|bits| bits.count_ones() == size);
            let smallest = of_size
                .map(|bits| errors[bits])
                .fold(f64::INFINITY, f64::min);
            assert!(errors[bits] <= smallest * (1.0 + 1e-9), "{bits:b}");
            best.push(bits);
        }
        assert_eq!(best.len(), 7);
        (best, errors)
    };
    let devices: Vec<(u64, Device)> = (1..)
        .filter_map(|seed| Some((seed, random_device(&nominal, seed).ok()?)))
        .filter(|(_, device)| {
            let model = LinearModel::new(device, "rig", &[]).unwrap();
            RigModel::new(device, model.response()).is_ok()
        })
        .take(DEVICES)
        .collect();
    let (chosen, tried) = std::thread::scope(|scope| {
        let (try_all, nominal) = (&try_all, &nominal);
        let first = scope.spawn(move || try_all(nominal, 0));
        let threads: Vec<_> = (devices.chunks(DEVICES.div_ceil(5)))
            .map(|devices| {
                scope.spawn(move || {
                    let tried = devices.iter().map(|(seed, device)| try_all(device, *seed));
                    tried.collect::<Vec<_>>()
                })
            })
            .collect();
        let tried = threads
            .into_iter()
            .flat_map(|thread| thread.join().unwrap());
        let tried: Vec<_> = tried.collect();
        (first.join().unwrap(), tried)
    });

    // The errors of all sets of a size that fulfil a condition, the smallest first.
    let of_size = |errors: &[f64], size: u32, condition: &dyn Fn(usize) -> bool| -> Vec<f64> {
        let mut found: Vec<_> = (1..128)
            .filter(|bits: &usize| bits.count_ones() == size && condition(*bits))
            .map(|bits| errors[bits])
            .collect();
        found.sort_by(f64::total_cmp);
        found
    };
    let best = |errors: &[f64], size: u32| of_size(errors, size, &|_| true)[0];
    // Over the devices: the median, and what four of the forty exceed.
    let summary = |of: &dyn Fn(&[f64]) -> f64| -> [f64; 2] {
        let mut values: Vec<_> = tried.iter().map(|(_, errors)| of(errors)).collect();
        values.sort_by(f64::total_cmp);
        let middle = 0.5 * (values[DEVICES / 2 - 1] + values[DEVICES / 2]);
        [middle, values[DEVICES - 5]]
    };
    let chosen = chosen.0;
    let names = |bits: usize| -> Vec<&str> {
        let places = (0..7).filter(|place| bits >> place & 1 == 1);
        places.map(|place| NODES[place]).collect()
    };
    let cameras = ["camera_left", "camera_right"];
    let board = [&["bar_right_back"], &cameras[..], &["board"]].concat();
    assert_eq!(names(chosen[0]), ["bar_right_front"]);
    assert_eq!(names(chosen[1]), ["bar_right_front", "camera_left"]);
    assert_eq!(names(chosen[2]), board[..3]);
    assert_eq!(names(chosen[3]), board);
    assert_eq!(names(chosen[4])[1..], board);
    assert_eq!(names(chosen[4])[0], "bar_left_front");
    assert_eq!(names(chosen[5])[..2], ["bar_left_back", "bar_left_front"]);
    assert_eq!(names(chosen[5])[2..], board);
    // Printed with one digit after the point.
    let near = |found: &[f64], expected: &[f64]| {
        let mut pairs = found.iter().zip(expected);
        let near = pairs.all(|(a, b)| (a - b).abs() < 0.051);
        assert!(
            near && found.len() == expected.len(),
            "{found:.2?} {expected:?}"
        );
    };
    // The chosen set: median and what one device in ten exceeds. Then the medians of the best, the middle and the worst set.
    let expected = [
        [17.0, 25.7, 17.0, 29.3, 49.3],
        [9.7, 18.8, 8.8, 16.6, 32.2],
        [3.6, 5.2, 3.5, 12.8, 26.3],
        [2.0, 2.5, 1.9, 6.9, 18.5],
        [1.3, 1.9, 1.3, 4.6, 15.0],
        [1.3, 1.8, 1.2, 1.3, 9.6],
        [1.2, 1.7, 1.2, 1.2, 1.2],
    ];
    for ((size, &set), expected) in (1..).zip(&chosen).zip(expected) {
        let all = |errors: &[f64]| of_size(errors, size, &|_| true);
        let [median, tail] = summary(&|errors| errors[set]);
        let [best, ..] = summary(&|errors| best(errors, size));
        let [middle, ..] = summary(&|errors| all(errors)[all(errors).len() / 2]);
        let [worst, ..] = summary(&|errors| *all(errors).last().unwrap());
        near(&[median, tail, best, middle, worst], &expected);
    }

    // The chosen set against the best one of the device, for two to five thermometers.
    for (size, expected) in (2..).zip([1.6, 1.3, 1.0, 1.0]) {
        let ratio = summary(&|errors| errors[chosen[size as usize - 1]] / best(errors, size));
        near(&ratio, &[1.0, expected]);
    }

    // The chosen three have both cameras. In the median, they beat each set of five without one of these.
    let node = |name| 1 << NODES.iter().position(|node| *node == name).unwrap();
    let cameras: usize = node("camera_left") | node("camera_right");
    let lacking: Vec<f64> = (1..128_usize)
        .filter(|set| set.count_ones() == 5 && set & cameras != cameras)
        .map(|set| summary(&|errors| errors[set])[0])
        .collect();
    let smallest = lacking.iter().copied().fold(f64::INFINITY, f64::min);
    assert_eq!(lacking.len(), 11);
    near(&[smallest], &[6.6]);
    // Both ends of the right bar are equally good in each of these sets. The fourth is the board, or the left of the bar.
    for right in ["bar_right_front", "bar_right_back"] {
        for (others, expected) in [
            (0, 17.0),
            (node("camera_left"), 9.75),
            (cameras, 3.6),
            (cameras | node("board"), 2.0),
            (cameras | node("bar_left_back"), 2.3),
            (cameras | node("bar_left_front"), 2.4),
            (
                cameras | node("bar_right_front") | node("bar_right_back"),
                3.6,
            ),
        ] {
            let found = summary(&|errors| errors[node(right) | others]);
            near(&found[..1], &[expected]);
        }
    }
}

/// How much the choice with the nominal model depends on the drawn runs.
#[test]
fn the_sets_with_other_runs() {
    let nominal = device();
    let model = LinearModel::new(&nominal, "rig", &[]).unwrap();
    let rig = RigModel::new(&nominal, model.response()).unwrap();
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
    let thermometers = Thermometers::new(&rig, &NODES).unwrap();
    let conditions = Conditions {
        room: [288.15, 308.15],
        power: [0.7, 1.3],
        duration: 14_400.0,
        states: 8,
    };
    let mut draws: Vec<Vec<Vec<usize>>> = Vec::new();
    for seed in 0..40 {
        let [fit, judge] = [1000 + seed, 2000 + seed].map(|seed| {
            let runs = Run::draw(&nominal, &Event::all(&nominal), &conditions, 2, seed).unwrap();
            let states = runs.iter().map(|run| run.observe(&model, &thermometers));
            states.collect::<Result<Vec<_>, _>>().unwrap().concat()
        });
        let placement = Placement::best(&pair, &fit, &judge, &corners(), NOISE, 4).unwrap();
        draws.push(
            placement
                .sets
                .into_iter()
                .map(|set| set.thermometers)
                .collect(),
        );
    }
    // The sets of each size, with their number. Both ends of the right bar are equally good, so either can be chosen.
    for (size, expected) in [
        &[(&["bar_right_front"][..], 40)][..],
        &[
            (&["bar_right_front", "camera_left"], 37),
            (&["bar_right_front", "camera_right"], 3),
        ],
        &[(&["bar_right_back", "camera_left", "camera_right"], 40)],
        &[
            (
                &["bar_right_back", "camera_left", "camera_right", "board"],
                34,
            ),
            (
                &["bar_right_front", "camera_left", "camera_right", "board"],
                6,
            ),
        ],
    ]
    .into_iter()
    .enumerate()
    {
        for (set, count) in expected {
            let same = draws.iter().filter(|sets| {
                sets[size]
                    .iter()
                    .map(|&it| NODES[it])
                    .eq(set.iter().copied())
            });
            assert_eq!(same.count(), *count, "{set:?}");
        }
    }
}
