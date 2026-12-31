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
    for noise in [0.0, -1.0, f64::NAN] {
        let error = choose(1, noise).unwrap_err();
        assert!(matches!(error, CompensationError::InvalidNoise { .. }));
    }
    let none = Placement::greedy(&pair, &[], &states, &corners(), 0.1, 1);
    assert_eq!(none, Err(CompensationError::NoStates));
    // The states that judge lack a thermometer.
    let fewer = [state(&[1.0, 2.0], 1.0)];
    let missing = Placement::greedy(&pair, &states, &fewer, &corners(), 0.1, 1);
    assert_eq!(
        missing,
        Err(CompensationError::UnknownThermometer { thermometer: 2 })
    );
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
}

/// The table in the book. The places are chosen with the nominal model only, and then used on other devices, with a fit to runs of the
/// device itself. All other sets of the same size are tried there, too.
#[test]
fn the_table_in_the_book() {
    const DEVICES: usize = 12;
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

    let of_size = |errors: &[f64], size: u32| -> Vec<f64> {
        let mut found: Vec<_> = (1_u32..128)
            .filter(|bits| bits.count_ones() == size)
            .map(|bits| errors[bits as usize])
            .collect();
        found.sort_by(f64::total_cmp);
        found
    };
    let median = |mut values: Vec<f64>| {
        values.sort_by(f64::total_cmp);
        0.5 * (values[DEVICES / 2 - 1] + values[DEVICES / 2])
    };
    let order = chosen.0.iter().map(|&i| NODES[i]);
    let expected = [
        "bar_right_front",
        "camera_left",
        "camera_right",
        "board",
        "bar_right_back",
        "bar_left_front",
        "bar_left_back",
    ];
    assert!(order.eq(expected), "{:?}", chosen.0);
    // The greedy choice against the best set, for the model and all devices. For most sizes and devices, they are the same.
    let (mut worst_greedy, mut best) = (0.0_f64, 0);
    for (order, errors) in std::iter::once(&chosen).chain(&tried) {
        for (size, set) in (1..).zip(sets(order)) {
            let ratio = errors[set] / of_size(errors, size)[0];
            worst_greedy = worst_greedy.max(ratio);
            best += u32::from(ratio < 1.001);
        }
    }
    assert!((worst_greedy - 1.407).abs() < 1e-3, "{worst_greedy}");
    assert_eq!(best, 82);
    let expected = [
        [17.4, 17.4, 30.8, 50.4],
        [9.4, 8.5, 17.2, 32.0],
        [2.8, 2.7, 13.4, 25.3],
        [1.3, 1.3, 6.4, 18.9],
        [1.2, 1.1, 4.5, 16.5],
        [1.1, 1.1, 1.1, 8.7],
        [1.0, 1.0, 1.0, 1.0],
    ];
    for ((size, set), expected) in (1..).zip(sets(&chosen.0)).zip(expected) {
        let of =
            |pick: &dyn Fn(&[f64]) -> f64| median(tried.iter().map(|(_, e)| pick(e)).collect());
        let row = [
            of(&|errors| errors[set]),
            of(&|errors| of_size(errors, size)[0]),
            of(&|errors| {
                let all = of_size(errors, size);
                all[all.len() / 2]
            }),
            of(&|errors| *of_size(errors, size).last().unwrap()),
        ];
        // Printed with one digit after the point.
        let mut pairs = row.iter().zip(&expected);
        assert!(
            pairs.all(|(a, b)| (a - b).abs() < 0.051),
            "{size}: {row:.2?}"
        );
    }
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
