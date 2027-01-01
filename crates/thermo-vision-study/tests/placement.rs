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
/// last one `a + b` with an error `c`. Alone, the last is best. The best two are the first and the third, which the greedy
/// choice does not find: it needs three.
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
    let choose = |most, noise| Placement::greedy(&pair, &states, &states, &corners(), noise, most);
    let placement = choose(9, 1e-6).unwrap();
    let order: Vec<_> = (placement.steps.iter())
        .map(|step| step.thermometer)
        .collect();
    assert_eq!((order[0], order.len()), (3, 4));
    let error = |step: usize| {
        let judgement = &placement.steps[step].judgement;
        judgement.remaining().norm() / judgement.before.norm()
    };
    // The drift has a variance of 13, of which the last thermometer explains all but 13 · 0.25 / 13.25.
    let alone = (0.25_f64 / 13.25).sqrt();
    assert!((error(0) / alone - 1.0).abs() < 1e-4, "{}", error(0));
    // With a or b in addition, a part is still open. With both, nothing is.
    assert!(error(1) > 0.05 && error(2) < 1e-5);
    assert!(order[1..3].contains(&0) && order[1..3].contains(&2));

    assert_eq!(choose(2, 1e-6).unwrap().steps, placement.steps[..2]);
    assert_eq!(choose(0, 1e-6).unwrap().steps, []);
    assert_eq!(choose(1, 0.0), Err(CompensationError::NoNoise));
    for noise in [-1.0, f64::NAN] {
        let error = choose(1, noise).unwrap_err();
        assert!(matches!(error, CompensationError::InvalidNoise { .. }));
    }
    let none = Placement::greedy(&pair, &[], &states, &corners(), 0.1, 1);
    assert_eq!(none, Err(CompensationError::NoStates));
    // The states that judge have another number of thermometers.
    let fewer = [state(&[1.0, 2.0], 1.0)];
    let more = [state(&[1.0, 2.0, 3.0, 4.0, 5.0], 1.0)];
    for (judge, found) in [(&fewer, 2), (&more, 5)] {
        let wrong = Placement::greedy(&pair, &states, judge, &corners(), 0.1, 1);
        let expected = 4;
        assert_eq!(
            wrong,
            Err(CompensationError::WrongNumberOfReadings { expected, found })
        );
    }
    let mut uneven = states.clone();
    uneven[3].readings.push(f64::NAN);
    let wrong = Placement::greedy(&pair, &uneven, &states, &corners(), 0.1, 1).unwrap_err();
    assert!(matches!(
        wrong,
        CompensationError::WrongNumberOfReadings { .. }
    ));
    let empty = [state(&[], 1.0)];
    let none = Placement::greedy(&pair, &empty, &empty, &corners(), 0.1, 1);
    assert_eq!(none, Err(CompensationError::NoThermometers));
    // Also if no thermometer is asked for.
    let none = Placement::greedy(&pair, &states, &[], &corners(), 0.1, 0);
    assert_eq!(none, Err(CompensationError::NoStates));
    let none = Placement::greedy(&pair, &states, &states, &[], 0.1, 0);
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

/// Equal thermometers: the first is taken.
#[test]
fn the_first_of_equal_ones() {
    let device = device();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
    let states = [state(&[0.1, 2.0, 2.0], 3.0), state(&[0.3, 1.0, 1.0], 1.5)];
    let placement = Placement::greedy(&pair, &states, &states, &corners(), 0.1, 1).unwrap();
    assert_eq!(placement.steps[0].thermometer, 1);

    // The same in a later step: the last two are equal, and the others are taken before them.
    let mut states = Vec::new();
    for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        states.push(state(&[9.0 * a, b, a, a], 3.0 * a + b));
    }
    let placement = Placement::greedy(&pair, &states, &states, &corners(), 0.1, 3).unwrap();
    let order: Vec<_> = placement
        .steps
        .iter()
        .map(|step| step.thermometer)
        .collect();
    assert_eq!(order, [0, 1, 2]);
}

/// The second camera moves a little along the line between the cameras, which changes the depth, and a lot across it, which does not. The
/// thermometer that shows the larger error is taken.
#[test]
fn not_only_depth() {
    let device = device();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
    let mut states = Vec::new();
    for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let mut state = state(&[a, b], 0.1 * a);
        state.drifts[1].motion[4] = 20e-6 * b;
        states.push(state);
    }
    let placement = Placement::greedy(&pair, &states, &states, &corners(), 1e-3, 1).unwrap();
    assert_eq!(placement.steps[0].thermometer, 1);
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
    // The order of the greedy choice, and the error in micrometres for each set, given by its bits.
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
        let greedy = Placement::greedy(&pair, &fit, &judge, &points, NOISE, 7).unwrap();
        let mut errors = vec![f64::INFINITY];
        for bits in 1_u32..128 {
            let set: Vec<usize> = (0..7).filter(|i| bits >> i & 1 == 1).collect();
            let estimator = DriftEstimator::fit(&with(&fit, &set), NOISE).unwrap();
            let judgement =
                Judgement::new(&pair, &estimator, &with(&judge, &set), &points, NOISE).unwrap();
            errors.push(judgement.remaining().norm() * 1e6);
        }
        let order: Vec<_> = greedy.steps.iter().map(|step| step.thermometer).collect();
        // The steps have the errors of their sets.
        for (step, set) in greedy.steps.iter().zip(sets(&order)) {
            let error = step.judgement.remaining().norm() * 1e6;
            assert!(
                (error / errors[set] - 1.0).abs() < 1e-3,
                "{error} {}",
                errors[set]
            );
        }
        (order, errors)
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
    let order = chosen.0.iter().map(|&i| NODES[i]);
    let expected = [
        "bar_right_front",
        "camera_left",
        "camera_right",
        "board",
        "bar_left_front",
        "bar_left_back",
        "bar_right_back",
    ];
    assert!(order.eq(expected), "{:?}", chosen.0);
    let chosen = sets(&chosen.0);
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
        [16.8, 29.0, 16.8, 29.8, 49.1],
        [9.2, 20.6, 8.3, 16.2, 34.3],
        [3.5, 4.8, 3.3, 12.8, 28.2],
        [2.0, 2.7, 2.0, 6.6, 19.2],
        [1.4, 1.9, 1.4, 4.5, 14.8],
        [1.3, 1.8, 1.3, 1.4, 10.0],
        [1.3, 1.8, 1.3, 1.3, 1.3],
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
    for (size, expected) in (2..).zip([1.6, 1.2, 1.0, 1.0]) {
        let ratio = summary(&|errors| errors[chosen[size as usize - 1]] / best(errors, size));
        near(&ratio, &[1.0, expected]);
    }
    // A greedy choice on the device itself: how often it is as good as the best set. One and seven thermometers always are.
    let mut same = 0;
    for (order, errors) in &tried {
        let sets = (1..).zip(sets(order)).take(6).skip(1);
        same += sets
            .filter(|&(size, set)| errors[set] / best(errors, size) < 1.001)
            .count();
    }
    assert_eq!((same, 5 * DEVICES), (168, 200));

    // The chosen three have both cameras. In the median, they beat each set of five without one of these.
    let node = |name| 1 << NODES.iter().position(|node| *node == name).unwrap();
    let cameras: usize = node("camera_left") | node("camera_right");
    assert_eq!(chosen[2], cameras | node("bar_right_front"));
    let lacking: Vec<f64> = (1..128_usize)
        .filter(|set| set.count_ones() == 5 && set & cameras != cameras)
        .map(|set| summary(&|errors| errors[set])[0])
        .collect();
    let smallest = lacking.iter().copied().fold(f64::INFINITY, f64::min);
    assert_eq!(lacking.len(), 11);
    near(&[smallest], &[6.7]);
    // The fourth: the board, or the left of the bar.
    for (name, expected) in [
        ("board", 2.0),
        ("bar_left_back", 2.5),
        ("bar_left_front", 2.5),
        ("bar_right_back", 3.5),
    ] {
        near(
            &summary(&|errors| errors[chosen[2] | node(name)])[..1],
            &[expected],
        );
    }
}

/// How much the choice with the nominal model depends on the drawn runs.
#[test]
fn the_order_with_other_runs() {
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
    let mut left_second = 0;
    for seed in 0..40 {
        let [fit, judge] = [1000 + seed, 2000 + seed].map(|seed| {
            let runs = Run::draw(&nominal, &Event::all(&nominal), &conditions, 2, seed).unwrap();
            let states = runs.iter().map(|run| run.observe(&model, &thermometers));
            states.collect::<Result<Vec<_>, _>>().unwrap().concat()
        });
        let placement = Placement::greedy(&pair, &fit, &judge, &corners(), NOISE, 4).unwrap();
        let order: Vec<_> = placement
            .steps
            .iter()
            .map(|step| NODES[step.thermometer])
            .collect();
        assert!(
            order[0].starts_with("bar_right") && order[3] == "board",
            "{order:?}"
        );
        assert!(order[1..3].contains(&"camera_left") && order[1..3].contains(&"camera_right"));
        left_second += u32::from(order[1] == "camera_left");
    }
    assert_eq!(left_second, 39);
}

/// The sets of the first, the first two, … thermometers of an order, as bits.
fn sets(order: &[usize]) -> Vec<usize> {
    let mut bits = 0;
    let more = order.iter().map(|thermometer| {
        bits |= 1 << thermometer;
        bits
    });
    more.collect()
}
