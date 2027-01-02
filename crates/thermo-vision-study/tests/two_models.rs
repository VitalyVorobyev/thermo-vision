//! The interval of a slow model, from a fast one in its place. Here the network plays both, with errors that are known in closed form: evidence of kind A.

use std::num::NonZeroUsize;

use nalgebra::Vector3;
use thermo_vision_device::Device;
use thermo_vision_graph::{LinearModel, Prediction, PredictionOverTime, ThermalResponse};
use thermo_vision_study::{
    BudgetUncertainty, FastModelCheck, PropagationError, Sampling, Scenario, ScenarioFrame,
    StereoBias, StudyError, TwoModels, UncertainBias, WarmUpUncertainty,
};

const DEVICE: &str = include_str!("../../../examples/stereo-rig.json");
const WARM_ROOM: &str = include_str!("../../../examples/stereo-rig-warm-room.json");
const SWITCHED_ON: &str = include_str!("../../../examples/stereo-rig-switched-on.json");
const FEW: Sampling = Sampling {
    samples: 150,
    seed: 1,
};

type Settled = (ThermalResponse, Prediction);
type Course = (ThermalResponse, Prediction, PredictionOverTime);

fn device() -> Device {
    Device::from_json(DEVICE).expect("the example is valid")
}

/// The points belong to the bar, so that a motion of both cameras is an error.
fn on_the_bar(text: &str) -> Scenario {
    let mut scenario = Scenario::from_json(text).expect("the example has the right form");
    scenario.frame = ScenarioFrame::Device {
        frame: "rig".to_owned(),
    };
    scenario
}

fn at_once(number: usize) -> NonZeroUsize {
    NonZeroUsize::new(number).expect("the tests ask for one or more")
}

fn settled(device: &Device, scenario: &Scenario) -> Result<Settled, StudyError> {
    let model = LinearModel::new(device, scenario.datum(device)?, &[])?;
    let full = model.full(&scenario.loads_of(device)?)?;
    Ok((model.response().clone(), full))
}

fn course(device: &Device, scenario: &Scenario) -> Result<Course, StudyError> {
    let model = LinearModel::new(device, scenario.datum(device)?, &[])?;
    let full = model.full(&scenario.loads_of(device)?)?;
    let times = &scenario.history.as_ref().expect("it has a history").times;
    let course = model.full_over_time(&scenario.history_of(device)?, times)?;
    Ok((model.response().clone(), full, course))
}

/// Both models as the network, with an error of the fast one.
fn budget(
    scenario: &Scenario,
    threads: usize,
    checks: u32,
    fast: impl Fn(&Device, Settled) -> Result<[Settled; 2], StudyError> + Sync,
    slow: impl Fn(&Device, Settled) -> Result<Settled, StudyError> + Sync,
) -> Result<BudgetUncertainty, PropagationError<StudyError>> {
    let device = device();
    let models = TwoModels {
        nominal: settled(&device, scenario).expect("the example has a settled state"),
        fast: |device: &Device| fast(device, settled(device, scenario)?),
        slow: |device: &Device| slow(device, settled(device, scenario)?),
        checks,
        fast_at_once: at_once(threads),
        slow_at_once: at_once(threads),
    };
    BudgetUncertainty::of_models(&device, scenario, FEW, &models)
}

fn warm_up(
    scenario: &Scenario,
    threads: usize,
    fast: impl Fn(Course) -> [Course; 2] + Sync,
) -> WarmUpUncertainty {
    let device = device();
    let models = TwoModels {
        nominal: course(&device, scenario).expect("the example has a warm-up"),
        fast: |device: &Device| Ok(fast(course(device, scenario)?)),
        slow: |device: &Device| course(device, scenario),
        checks: 3,
        fast_at_once: at_once(threads),
        slow_at_once: at_once(threads),
    };
    WarmUpUncertainty::of_models(&device, scenario, FEW, &models).expect("it has intervals")
}

fn twice<T: Clone>(one: T) -> [T; 2] {
    [one.clone(), one]
}

fn four(bias: &StereoBias) -> [f64; 4] {
    let [x, y, z] = bias.position.into();
    [x, y, z, bias.epipolar_error]
}

/// The differences of the nominal device, of the random ones, and the estimate.
fn differences(check: &FastModelCheck) -> [[f64; 4]; 3] {
    [
        &check.nominal_difference,
        &check.largest_difference,
        &check.estimate,
    ]
    .map(four)
}

/// The same model in both places gives the interval of this model, bit for bit, with all shares: those of the cameras, which neither model knows, and
/// those of the heat capacities. The number of threads does not matter.
#[test]
fn the_network_in_place_of_both() {
    let scenario = on_the_bar(WARM_ROOM);
    let exact = BudgetUncertainty::new(&device(), &scenario, FEW).unwrap();
    assert!(exact.fast_model.is_none());
    for threads in [1, 6] {
        let same = |_: &Device, answer| Ok(answer);
        let mut found = budget(&scenario, threads, 8, |_, it| Ok(twice(it)), same).unwrap();
        let check = found.fast_model.take().unwrap();
        assert_eq!(found, exact);
        assert_eq!(differences(&check), [[0.0; 4]; 3]);
        assert_eq!((check.checked, check.failed), (8, 0));
        assert!(check.first_failure.is_none() && !check.doubtful);
    }

    let scenario = on_the_bar(SWITCHED_ON);
    let exact = WarmUpUncertainty::new(&device(), &scenario, FEW, at_once(4)).unwrap();
    assert!(exact.fast_model.is_none());
    for threads in [1, 6] {
        let mut found = warm_up(&scenario, threads, twice);
        let check = found.fast_model.take().unwrap();
        assert_eq!(found, exact);
        assert_eq!(differences(&check), [[0.0; 4]; 3]);
        assert_eq!((check.checked, check.failed, check.doubtful), (3, 0, false));
    }
}

/// Moves both cameras by `shift` along the axes of the bar, whose directions are those of all frames of the cameras.
fn shift(ids: &[String], motions: &mut [nalgebra::Vector6<f64>], shift: Vector3<f64>) {
    for (id, motion) in ids.iter().zip(motions) {
        if id.starts_with("lens_") || id.starts_with("sensor_") {
            let moved = motion.fixed_rows::<3>(3) + shift;
            motion.fixed_rows_mut::<3>(3).copy_from(&moved);
        }
    }
}

fn shifted((response, mut full): Settled, by: Vector3<f64>) -> Settled {
    shift(&response.frame_ids, &mut full.motions, by);
    (response, full)
}

fn width(bias: &UncertainBias, axis: usize) -> f64 {
    let [low, high] = bias.position[axis].interval;
    high - low
}

/// Differences of positions are exact but for rounding, 1e-13 m, and the motion of the cameras in the axes of a camera that has turned by up to 1e-3 rad.
#[track_caller]
fn assert_shift(found: [f64; 4], expected: Vector3<f64>) {
    let limit = 2e-3 * expected.norm() + 1e-12;
    for axis in 0..3 {
        let error = (found[axis] - expected[axis].abs()).abs();
        assert!(error < limit, "{axis}: {found:?} {expected:?}");
    }
    assert!(found[3] < 1e-4, "{found:?}");
}

/// A pair that is moved as a whole and does not know it measures each point too near by this motion. So the error of this fast model is known.
#[test]
fn a_fast_model_with_a_known_error() {
    let scenario = on_the_bar(WARM_ROOM);
    let exact = BudgetUncertainty::new(&device(), &scenario, FEW).unwrap();
    let unit = Vector3::from_fn(|axis, _| width(&exact.full, axis));
    let found = |best: Vector3<f64>, rough: Vector3<f64>| {
        let fast = |_: &Device, it: Settled| Ok([shifted(it.clone(), best), shifted(it, rough)]);
        budget(&scenario, 4, 8, fast, |_, it| Ok(it)).unwrap()
    };

    let (best, rough) = (unit * 0.03, unit * -0.01);
    let shifted = found(best, rough);
    let [nominal, largest, estimate] = differences(shifted.fast_model.as_ref().unwrap());
    assert_shift(nominal, best);
    assert_shift(largest, best);
    assert_shift(estimate, best - rough);
    for axis in 0..3 {
        let [found, exact] = [&shifted, &exact].map(|it| &it.full.position[axis]);
        // The nominal number is that of the slow model, and the samples are those of the fast one.
        assert_eq!(found.nominal, exact.nominal);
        for (found, exact) in found.interval.iter().zip(exact.interval) {
            let moved = exact - found;
            assert!((moved - best[axis]).abs() < 2e-3 * best.norm(), "{moved:e}");
        }
    }

    // An error of a twentieth of the width is the limit, for each of the three.
    for (part, doubtful) in [(0.049, false), (0.051, true)] {
        let error = Vector3::new(0.0, 0.0, unit.z * part);
        let zero = Vector3::zeros();
        for (best, rough) in [(error, error), (zero, error)] {
            let check = found(best, rough).fast_model.unwrap();
            assert_eq!(check.doubtful, doubtful, "{check:?}");
        }
    }
}

/// Over time, an error counts wherever it is largest, and the widest interval is the measure. Here it is at one time alone.
#[test]
fn a_fast_model_with_a_known_error_at_one_time() {
    let scenario = on_the_bar(SWITCHED_ON);
    let exact = WarmUpUncertainty::new(&device(), &scenario, FEW, at_once(4)).unwrap();
    let steps = exact.steps.iter().map(|step| width(&step.bias, 2));
    let widths: Vec<f64> = steps.chain([width(&exact.settled, 2)]).collect();
    let widest = widths.iter().copied().fold(0.0, f64::max);
    // After 20 minutes. The interval is much narrower there.
    let step = 4;
    assert!(widths[step] < 0.5 * widest);
    for (part, doubtful) in [(0.049, false), (0.051, true)] {
        let error = Vector3::new(0.0, 0.0, part * widest);
        let fast = |(response, full, mut course): Course| {
            let truth = (response.clone(), full.clone(), course.clone());
            shift(&response.frame_ids, &mut course.motions[step], error);
            [(response, full, course), truth]
        };
        let found = warm_up(&scenario, 4, fast);
        let check = found.fast_model.unwrap();
        for difference in differences(&check) {
            assert_shift(difference, error);
        }
        assert_eq!(check.doubtful, doubtful, "{check:?}");
        for (at, (found, exact)) in found.steps.iter().zip(&exact.steps).enumerate() {
            assert_eq!(found.bias == exact.bias, at != step);
        }
        assert_eq!(found.settled, exact.settled);
    }
}

/// Power of the board above its median, in half-widths of its range. One in sixty devices exceeds 1.1.
fn power(of: &Device) -> f64 {
    let nominal = device();
    let [nominal, power] =
        [&nominal, of].map(|device| device.manifest().thermal.sources[0].reference_power.clone());
    (power.value - nominal.value) / (nominal.range[1] - nominal.value)
}

fn no_solution() -> StudyError {
    StudyError::OtherModel {
        what: "no solution".to_owned(),
    }
}

/// One of the models has no result for some devices, or nonsense. The report says so, and the interval is there.
#[test]
fn a_model_that_fails_now_and_then() {
    let scenario = on_the_bar(WARM_ROOM);
    let exact = BudgetUncertainty::new(&device(), &scenario, FEW).unwrap();
    let same = |_: &Device, it| Ok(it);
    let twice = |_: &Device, it| Ok(twice(it));
    let take = |found: &mut BudgetUncertainty| found.fast_model.take().unwrap();

    for nonsense in [false, true] {
        let slow = |device: &Device, (response, mut full): Settled| {
            if power(device) > 0.0 {
                if !nonsense {
                    return Err(no_solution());
                }
                full.motions[3].x = f64::NAN;
            }
            Ok((response, full))
        };
        let mut found = budget(&scenario, 4, 20, twice, slow).unwrap();
        let check = take(&mut found);
        println!("{check:?}");
        assert!(check.failed > 4 && check.checked > 4 && check.doubtful);
        assert!(check.checked + check.failed <= 20);
        let reason = check.first_failure.unwrap();
        assert_eq!(reason == "no solution", !nonsense, "{reason}");
        // The samples do not need the slow model.
        assert_eq!(found, exact);
    }

    let fast = |device: &Device, it| {
        if power(device) > 1.1 {
            Err(no_solution())
        } else {
            twice(device, it)
        }
    };
    let found = budget(&scenario, 4, 300, fast, same).unwrap();
    let check = found.fast_model.unwrap();
    println!("{check:?} {} samples", found.failed);
    assert!((1..10).contains(&check.failed) && check.checked > 280 && check.doubtful);
    assert_eq!(check.first_failure.as_deref(), Some("no solution"));
    // A device that neither can compute says nothing about the difference between both.
    let slow = |device: &Device, it| fast(device, it).map(|[it, _]| it);
    let both = budget(&scenario, 4, 300, fast, slow).unwrap();
    let both = both.fast_model.unwrap();
    assert_eq!((both.checked, both.failed), (check.checked, 0));
    assert!(!both.doubtful);

    // Without a check, nobody knows.
    let mut found = budget(&scenario, 4, 0, twice, same).unwrap();
    let check = take(&mut found);
    assert!(check.doubtful && check.checked == 0 && check.failed == 0);
    assert_eq!(found, exact);
}

/// Without a result for the device itself, there is nothing to report.
#[test]
fn a_fast_model_without_the_nominal_device() {
    let scenario = on_the_bar(WARM_ROOM);
    let fast = |_: &Device, _| Err(no_solution());
    let error = budget(&scenario, 4, 8, fast, |_, it| Ok(it)).unwrap_err();
    assert!(matches!(error, PropagationError::Nominal(_)));
    assert_eq!(error.to_string(), "no solution");
}
