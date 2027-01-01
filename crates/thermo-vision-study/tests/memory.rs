//! Does an estimator with memory do better than one that only knows the readings of the moment? Evidence of kind A: computed devices.

use nalgebra::Point3;
use thermo_vision_device::Device;
use thermo_vision_graph::{LinearModel, Loads};
use thermo_vision_optics::RigModel;
use thermo_vision_study::{
    Conditions, DriftEstimator, Event, Judgement, MeasurementFrame, ObservedState, Run, StereoPair,
    Thermometers, random_device,
};

const NODES: [&str; 4] = ["camera_left", "camera_right", "bar_right_front", "board"];
/// The number of thermometers used, the first ones of [`NODES`].
const SETS: [usize; 3] = [1, 2, 4];
/// Of the thermometers, in kelvin.
const NOISE: f64 = 0.05;
/// Time constants of the memory in seconds: from the camera to the whole device.
const MEMORY: [f64; 3] = [300.0, 1200.0, 4800.0];
const DEVICES: usize = 40;

/// Adds slow copies of the readings to each state of a run: `τ · dy/dt = reading − y`, settled at the start, and with readings that are
/// linear between the states. A linear estimator then knows the past, too.
fn with_memory(times: &[f64], states: &[ObservedState], memory: &[f64]) -> Vec<ObservedState> {
    let mut result = states.to_vec();
    for thermometer in 0..states[0].readings.len() {
        for constant in memory {
            let mut slow = states[0].readings[thermometer];
            result[0].readings.push(slow);
            for index in 1..states.len() {
                let [from, to] = [index - 1, index].map(|i| states[i].readings[thermometer]);
                let step = times[index] - times[index - 1];
                // Behind a steady rise, the copy stays back by this much.
                let behind = constant * (to - from) / step;
                slow = to - behind + (slow - from + behind) * (-step / constant).exp();
                result[index].readings.push(slow);
            }
        }
    }
    result
}

/// Adds the loads to each state of a run, slow copies of them, and a constant, since the powers during the calibration are not exactly known. The room
/// is in units of 1 K and the powers of 1 W, as differences from the nominal reference state. Before the event, everything has settled.
fn with_loads(run: &Run, nominal: &Device, states: &[ObservedState]) -> Vec<ObservedState> {
    let [before, after] = [&run.history[0], &run.history[1]];
    let list = |loads: &Loads| {
        let reference = Loads::reference(nominal);
        let powers = loads.source_powers.iter().zip(&reference.source_powers);
        let powers = powers.map(|(now, then)| now - then);
        let mut list = vec![loads.ambient_temperature - reference.ambient_temperature];
        list.extend(powers);
        list
    };
    let (from, to) = (list(&before.loads), list(&after.loads));
    let mut result = states.to_vec();
    for (state, &time) in result.iter_mut().zip(&run.times) {
        // The part of the change that a load has made, and the part that a slow copy of it has followed.
        let part = |constant: f64| {
            let followed = |time: f64| 1.0 - (-time / constant).exp();
            if after.time > 0.0 {
                (time - constant * followed(time)) / after.time
            } else {
                followed(time)
            }
        };
        let now = match (after.time > 0.0, time > 0.0) {
            (true, _) => time / after.time,
            (false, passed) => f64::from(u8::from(passed)),
        };
        state.readings.push(1.0);
        for part in MEMORY.map(part).into_iter().chain([now]) {
            let loads = from.iter().zip(&to);
            let loads = loads.map(|(from, to)| from + (to - from) * part);
            state.readings.extend(loads);
        }
    }
    result
}

/// A reading that rises by 1 K per 1000 s: `y = (t − τ (1 − exp(−t/τ))) / 1000`.
#[test]
fn slow_copy_of_a_ramp() {
    let times = [0.0, 100.0, 1000.0, 2500.0];
    let states = times.map(|time| ObservedState {
        readings: vec![time / 1000.0],
        drifts: Vec::new(),
    });
    let slow = with_memory(&times, &states, &[600.0]);
    for (time, state) in times.into_iter().zip(slow) {
        let expected = (time - 600.0 * (1.0 - (-time / 600.0_f64).exp())) / 1000.0;
        assert_eq!(state.readings[0], time / 1000.0);
        assert!((state.readings[1] - expected).abs() < 1e-14);
    }
}

#[derive(Clone, Copy)]
enum Memory {
    None,
    Readings,
    Loads,
}

/// A run and its states.
type Observed = (Run, Vec<ObservedState>);

/// The errors in micrometres of one device: for each number of thermometers, and without memory, with slow copies of the
/// readings, and with the loads and slow copies of them.
type Errors = [[[f64; 3]; 3]; 3];

/// The three cases are: a fit to runs of all kinds, judged by runs of all kinds; a fit to warm-ups under nearly the same conditions,
/// judged by such warm-ups; and the latter fit, judged by runs of all kinds.
fn errors(nominal: &Device, seed: u64) -> Option<Errors> {
    let device = random_device(nominal, seed).ok()?;
    let model = LinearModel::new(&device, "rig", &[]).expect("the device is valid");
    let rig = RigModel::new(&device, model.response()).ok()?;
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).ok()?;
    let thermometers = Thermometers::new(&rig, &NODES).expect("the device is valid");
    let mut points = Vec::new();
    for x in [0.04, 0.2] {
        for y in [-0.1, 0.1] {
            points.extend([0.6, 1.0].map(|z| Point3::new(x, y, z)));
        }
    }
    let wide = Conditions {
        room: [288.15, 308.15],
        power: [0.7, 1.3],
        duration: 14_400.0,
        states: 25,
    };
    let narrow = Conditions {
        room: [293.15, 303.15],
        power: [0.95, 1.05],
        ..wide.clone()
    };
    let (all, warm_up) = (Event::all(nominal), [Event::WarmUp]);
    // Seeds of their own for each group of runs.
    let observe = |events: &[Event], conditions: &Conditions, count, offset: u64| -> Vec<_> {
        let runs = Run::draw(nominal, events, conditions, count, offset + seed);
        let runs = runs.expect("the conditions are valid").into_iter();
        let observed = runs.map(|run| {
            let states = run.observe(&model, &thermometers);
            (run.clone(), states.expect("the run fits the model"))
        });
        observed.collect()
    };
    let cases = [
        (
            observe(&all, &wide, 2, 50_000),
            observe(&all, &wide, 1, 60_000),
        ),
        (
            observe(&warm_up, &narrow, 12, 70_000),
            observe(&warm_up, &narrow, 6, 80_000),
        ),
        (
            observe(&warm_up, &narrow, 12, 70_000),
            observe(&all, &wide, 1, 60_000),
        ),
    ];
    let error = |(fit, judge): &(Vec<Observed>, Vec<Observed>), count, memory| {
        let set: Vec<usize> = (0..count).collect();
        let states = |runs: &[Observed]| -> Vec<ObservedState> {
            let of_run = |(run, states): &Observed| {
                let only = states
                    .iter()
                    .map(|state| state.only(&set).expect("all are known"));
                let only: Vec<_> = only.collect();
                match memory {
                    Memory::None => only,
                    Memory::Readings => with_memory(&run.times, &only, &MEMORY),
                    Memory::Loads => with_loads(run, nominal, &only),
                }
            };
            runs.iter().flat_map(of_run).collect()
        };
        let estimator = DriftEstimator::fit(&states(fit), NOISE).expect("the states are valid");
        let judgement = Judgement::new(&pair, &estimator, &states(judge), &points, NOISE);
        judgement.expect("the states are valid").remaining().norm() * 1e6
    };
    Some(cases.map(|case| {
        SETS.map(|count| {
            [Memory::None, Memory::Readings, Memory::Loads]
                .map(|memory| error(&case, count, memory))
        })
    }))
}

/// The table in the book.
#[test]
fn when_memory_pays() {
    let text = include_str!("../../../examples/stereo-rig.json");
    let nominal = Device::from_json(text).unwrap();
    let mut found: Vec<Errors> = std::thread::scope(|scope| {
        let nominal = &nominal;
        // More seeds than devices, since a few drawn devices contradict themselves.
        let threads: Vec<_> = (0..6)
            .map(|thread| {
                let seeds = (5001..5049).filter(move |seed| seed % 6 == thread);
                scope.spawn(move || {
                    seeds
                        .filter_map(|seed| Some((seed, errors(nominal, seed)?)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        let found = threads
            .into_iter()
            .flat_map(|thread| thread.join().unwrap());
        let mut found: Vec<_> = found.collect();
        found.sort_by_key(|(seed, _)| *seed);
        found.into_iter().map(|(_, errors)| errors).collect()
    });
    found.truncate(DEVICES);
    assert_eq!(found.len(), DEVICES);
    // For each case, each number of thermometers and each kind of memory: the median, what one device in ten exceeds, and the number of devices
    // that are better than without a memory.
    let expected = [
        [
            [([40.4, 71.6], 0), ([41.7, 70.2], 23), ([4.2, 5.6], 40)],
            [([12.3, 25.6], 0), ([12.3, 20.1], 24), ([3.0, 3.7], 40)],
            [([2.1, 2.7], 0), ([1.8, 2.2], 38), ([1.3, 1.8], 36)],
        ],
        [
            [([21.0, 35.6], 0), ([11.2, 19.7], 40), ([3.8, 4.2], 40)],
            [([12.0, 20.2], 0), ([4.6, 8.7], 40), ([3.6, 4.1], 40)],
            [([2.4, 3.0], 0), ([1.6, 2.0], 40), ([1.5, 2.0], 40)],
        ],
        [
            [([38.8, 74.6], 0), ([39.0, 68.1], 23), ([12.0, 16.4], 40)],
            [([18.4, 38.1], 0), ([30.2, 45.2], 9), ([10.5, 15.2], 35)],
            [([5.4, 10.2], 0), ([7.4, 10.5], 16), ([2.5, 3.4], 36)],
        ],
    ];
    for (case, expected) in expected.into_iter().enumerate() {
        for (set, expected) in expected.into_iter().enumerate() {
            for (memory, (expected, expected_better)) in expected.into_iter().enumerate() {
                let of = |errors: &Errors| errors[case][set][memory];
                let mut values: Vec<_> = found.iter().map(of).collect();
                values.sort_by(f64::total_cmp);
                let median = 0.5 * (values[DEVICES / 2 - 1] + values[DEVICES / 2]);
                let summary = [median, values[DEVICES - 5]];
                // Printed with one digit after the point.
                let mut pairs = summary.iter().zip(expected);
                let near = pairs.all(|(a, b)| (a - b).abs() < 0.051);
                assert!(near, "{case} {set} {memory}: {summary:.2?} {expected:?}");
                let better = |errors: &&Errors| of(errors) < errors[case][set][0];
                assert_eq!(found.iter().filter(better).count(), expected_better);
            }
        }
    }
}
