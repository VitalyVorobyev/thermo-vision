//! How sure the error over time is. Evidence of kind A.

use std::num::NonZeroUsize;

use serde_json::{Value, json};
use thermo_vision_device::{Device, Source, SourceKind};
use thermo_vision_study::{
    Budget, BudgetUncertainty, History, LoadsAtTime, NewLoads, NonRepeatable, Sampling, Scenario,
    SourcePower, UncertainBias, UncertainNumber, Volume, WarmUp, WarmUpUncertainty, random_device,
};

const DEVICE: &str = include_str!("../../../examples/stereo-rig.json");
const CHAPTER: &str = include_str!("../../../book/src/uncertainty.md");
const SWITCHED_ON: &str = include_str!("../../../examples/stereo-rig-switched-on.json");
const FEW: Sampling = Sampling {
    samples: 150,
    seed: 1,
};
/// The ends of an interval then have a standard error of 0.5 % of the width, for a normal distribution.
const MANY: Sampling = Sampling {
    samples: 20_000,
    seed: 1,
};

fn device() -> Device {
    Device::from_json(DEVICE).expect("the example is valid")
}

/// All heat sources go on at time 0, in the room of the calibration.
fn switched_on() -> Scenario {
    Scenario::from_json(SWITCHED_ON).expect("the example has the right form")
}

/// The same in a room that is 10 K warmer all the time.
fn in_a_warm_room() -> Scenario {
    let mut scenario = switched_on();
    scenario.loads.ambient_temperature = Some(306.15);
    let history = scenario.history.as_mut().expect("it has a history");
    history.before[0].loads.ambient_temperature = Some(306.15);
    scenario
}

/// The same question for the point with the largest error alone.
fn at_one_point(mut scenario: Scenario) -> Scenario {
    let point = [0.2, -0.1, 1.0];
    scenario.volume = Volume {
        min: point,
        max: point,
        points: [1; 3],
    };
    scenario
}

fn uncertainty(
    device: &Device,
    scenario: &Scenario,
    sampling: Sampling,
    at_once: usize,
) -> WarmUpUncertainty {
    let at_once = NonZeroUsize::new(at_once).expect("the tests ask for one or more");
    WarmUpUncertainty::new(device, scenario, sampling, at_once).expect("it has a warm-up")
}

fn depth(bias: &UncertainBias) -> &UncertainNumber {
    &bias.position[2]
}

fn share(number: &UncertainNumber, place: &str) -> f64 {
    let input = number.inputs.iter().find(|input| input.place == place);
    input.expect("it is an uncertain input").share
}

const CAPACITY: f64 = 400.0;
const CONDUCTANCE: f64 = 0.25;
const POWER: f64 = 2.5;

fn known(value: f64) -> Value {
    normal(value, 0.0)
}

/// 95 % of the values lie within `reach`.
fn normal(value: f64, reach: f64) -> Value {
    json!({
        "value": value, "range": [value - reach, value + reach], "distribution": "normal",
        "source": { "kind": "assumed", "reference": "" }
    })
}

/// The cameras and the bar of the example with one temperature for everything: a body with one way to the surroundings. So the error follows from
/// its rise T alone.
fn one_body(capacity: Value, conductance: Value, reference_power: Value) -> Device {
    fn one_temperature(value: &mut Value) {
        match value {
            Value::Object(fields) => {
                fields.remove("gradient");
                if let Some(mean) = fields.get_mut("mean") {
                    *mean = json!([{ "node": "body", "weight": 1.0 }]);
                }
                fields.values_mut().for_each(one_temperature);
            }
            Value::Array(items) => items.iter_mut().for_each(one_temperature),
            _ => {}
        }
    }
    let mut manifest: Value = serde_json::from_str(DEVICE).expect("the example is JSON");
    one_temperature(&mut manifest);
    manifest["thermal"] = json!({
        "ambient": { "reference_temperature": known(296.15) },
        "nodes": [{ "id": "body", "body": { "kind": "lump", "capacity": capacity } }],
        "couplings": [{
            "kind": "conductance", "id": "loss", "a": "body", "b": "ambient", "conductance": conductance
        }],
        "sources": [{ "id": "heat", "node": "body", "reference_power": reference_power }],
    });
    // Only the thermal values of the test are uncertain.
    let mut manifest = Device::from_json(&manifest.to_string())
        .expect("it is a valid device")
        .into_manifest();
    let thermal: Vec<_> = (manifest.quantities().iter())
        .map(|placed| placed.place.starts_with("thermal."))
        .collect();
    for (quantity, thermal) in manifest.quantities_mut().into_iter().zip(thermal) {
        if !thermal {
            quantity.range = [quantity.value; 2];
        }
    }
    Device::new(manifest).expect("a range without a width is valid")
}

/// The source is off until time 0, and then has `power`.
fn heated(power: f64, times: &[f64]) -> Scenario {
    let source = |power: f64| NewLoads {
        ambient_temperature: None,
        sources: vec![SourcePower {
            source: "heat".to_owned(),
            power,
        }],
    };
    let mut scenario = at_one_point(switched_on());
    scenario.loads = source(power);
    scenario.history = Some(History {
        before: vec![LoadsAtTime {
            time: 0.0,
            loads: source(0.0),
        }],
        times: times.to_vec(),
    });
    scenario
}

/// The depth error of the body when it is warmer than in the calibration by `rise`. It comes from the settled state under the power that
/// holds this temperature, so nothing of it depends on time.
fn depth_error(rise: f64) -> f64 {
    let device = one_body(known(CAPACITY), known(CONDUCTANCE), known(0.0));
    let mut scenario = heated(rise * CONDUCTANCE, &[0.0]);
    scenario.history = None;
    let budget = Budget::new(&device, &scenario).expect("the scenario has a budget");
    budget.full.bias[0].position.z
}

/// `T = P / G (1 − exp(−G t / C))`
fn rise(capacity: f64, conductance: f64, time: f64) -> f64 {
    POWER / conductance * -(-conductance * time / capacity).exp_m1()
}

/// The ends of an interval against the closed form, as a part of its width.
#[track_caller]
fn check_ends(number: &UncertainNumber, mut expected: [f64; 2]) {
    expected.sort_by(f64::total_cmp);
    let width = expected[1] - expected[0];
    for end in 0..2 {
        let error = (number.interval[end] - expected[end]).abs() / width;
        // Three standard errors.
        println!("end {end}: off by {error:.4} of the width");
        assert!(error < 0.015, "{error} {number:?}");
        let [low, high] = number.interval_ends[end];
        assert!(low <= expected[end] && expected[end] <= high, "{number:?}");
    }
}

const TIMES: [f64; 4] = [100.0, 400.0, 1600.0, 6400.0];

/// A monotone function of one input has its quantiles where the input has them. The heat capacity matters on the way, and not at all when
/// the body has settled.
#[test]
fn one_body_with_an_uncertain_heat_capacity() {
    let reach = 0.3 * CAPACITY;
    let device = one_body(normal(CAPACITY, reach), known(CONDUCTANCE), known(0.0));
    let found = uncertainty(&device, &heated(POWER, &TIMES), MANY, 4);
    assert_eq!(found.failed, 0);
    for step in &found.steps {
        let ends = [-reach, reach].map(|more| rise(CAPACITY + more, CONDUCTANCE, step.time));
        let number = depth(&step.bias);
        check_ends(number, ends.map(depth_error));
        // The only input has the whole variance.
        assert_eq!(share(number, "thermal.nodes[body].body.capacity"), 1.0);
        // dT/dC × C = −P t / C exp(−G t / C). The change of the error per kelvin is that of the nominal device.
        let now = rise(CAPACITY, CONDUCTANCE, step.time);
        let slope = (depth_error(now + 0.01) - depth_error(now - 0.01)) / 0.02;
        let decay = (-CONDUCTANCE * step.time / CAPACITY).exp();
        let per_capacity = -POWER * step.time / CAPACITY.powi(2) * decay;
        let deviation = reach / 1.959_963_984_540_054;
        let expected = slope * per_capacity * deviation;
        let error = (number.inputs[0].effect / expected - 1.0).abs();
        // The steps in time add up to some 1e-5 K, and their error changes with the capacity.
        assert!(error < 2e-3, "{} s: {error:e}", step.time);
    }
    let settled = depth(&found.settled);
    assert!((settled.nominal - depth_error(POWER / CONDUCTANCE)).abs() < 1e-15);
    assert_eq!(settled.interval, [settled.nominal; 2]);
    assert!(settled.inputs.iter().all(|input| input.share == 0.0));
    // All devices get there from below, so the largest error is the settled one.
    assert_eq!(depth(&found.largest).interval, [settled.nominal.abs(); 2]);
}

/// The way to the surroundings is the reverse: after 100 s, the body stores nearly all heat, whatever the conductance. When it has settled, the rise
/// is P / G.
#[test]
fn one_body_with_an_uncertain_conductance() {
    let reach = 0.3 * CONDUCTANCE;
    let device = one_body(known(CAPACITY), normal(CONDUCTANCE, reach), known(0.0));
    let found = uncertainty(&device, &heated(POWER, &TIMES), MANY, 4);
    let ends = |time: f64| {
        let ends = [-reach, reach].map(|more| rise(CAPACITY, CONDUCTANCE + more, time));
        ends.map(depth_error)
    };
    for step in &found.steps {
        check_ends(depth(&step.bias), ends(step.time));
    }
    let settled = depth(&found.settled);
    check_ends(settled, ends(f64::INFINITY));
    let relative = |number: &UncertainNumber| {
        let [low, high] = number.interval;
        (high - low) / number.nominal.abs()
    };
    assert!(relative(depth(&found.steps[0].bias)) < 0.03);
    assert!(relative(settled) > 0.6);
}

/// The start belongs to each device too. Before time 0, the body has settled under a power `P₀`, so `T = (P + (P₀ − P) exp(−G t / C)) / G`, which falls
/// with G if `P₀ > P`. At the start, the interval is as wide as it gets.
#[test]
fn each_device_starts_from_its_own_state() {
    let reach = 0.3 * CONDUCTANCE;
    let device = one_body(known(CAPACITY), normal(CONDUCTANCE, reach), known(0.0));
    let (before, after) = (POWER, 0.4 * POWER);
    let mut scenario = heated(after, &[0.0, 400.0, 1600.0]);
    let history = scenario.history.as_mut().expect("it has one");
    history.before[0].loads.sources[0].power = before;
    let found = uncertainty(&device, &scenario, MANY, 4);
    for step in &found.steps {
        let ends = [-reach, reach].map(|more| {
            let conductance = CONDUCTANCE + more;
            let left = (-conductance * step.time / CAPACITY).exp();
            (after + (before - after) * left) / conductance
        });
        check_ends(depth(&step.bias), ends.map(depth_error));
    }
}

/// A source that the scenario does not list before time 0 has the power of the calibration, which differs from device to device. So no device has an
/// error at the start, and after it `T` changes by `(P − P₀) / G (1 − exp(−G t / C))`.
#[test]
fn each_device_starts_from_its_own_calibration() {
    let reach = 0.2 * POWER;
    let reference = 0.4 * POWER;
    let device = one_body(
        known(CAPACITY),
        known(CONDUCTANCE),
        normal(reference, reach),
    );
    let mut scenario = heated(POWER, &[0.0, 400.0, 1600.0]);
    let history = scenario.history.as_mut().expect("it has one");
    history.before[0].loads.sources.clear();
    let found = uncertainty(&device, &scenario, MANY, 4);
    let [start, later @ ..] = &found.steps[..] else {
        panic!("it has three times");
    };
    assert!(
        depth(&start.bias)
            .interval
            .iter()
            .all(|end| end.abs() < 1e-12)
    );
    for step in later {
        let part = rise(CAPACITY, CONDUCTANCE, step.time) / POWER;
        let ends = [-reach, reach].map(|more| (POWER - reference - more) * part);
        check_ends(depth(&step.bias), ends.map(depth_error));
    }
}

/// Calibrated with about half of the power, the body is too cold at first and too warm in the end. The two errors are P₀ / G and (P − P₀) / G. With
/// P₀ = P / 2 + δ, the larger one is (P / 2 + |δ|) / G, and the quantiles of |δ| are those of half a normal distribution.
#[test]
fn the_largest_error_has_another_sign_in_another_device() {
    let deviation = 0.1 * POWER;
    let reference_power = normal(0.5 * POWER, 1.959_963_984_540_054 * deviation);
    let device = one_body(known(CAPACITY), known(CONDUCTANCE), reference_power);
    let found = uncertainty(&device, &heated(POWER, &[0.0, 100.0]), MANY, 4);
    let rise = |deviations: f64| (0.5 * POWER + deviations * deviation) / CONDUCTANCE;
    let largest = depth(&found.largest);
    // Half a normal distribution has 2.5 % below 0.03134 and above 2.24140.
    for (end, deviations) in [(0, 0.031_337_98), (1, 2.241_402_7)] {
        let expected = depth_error(rise(deviations)).abs();
        let scale = depth_error(rise(1.0)).abs() - depth_error(rise(0.0)).abs();
        let error = (largest.interval[end] - expected).abs() / scale;
        // Three standard errors: √(0.025 · 0.975 / 20000) over the density, 0.798 at the lower end and 0.065 at the upper one. The errors for a
        // rise and for the same fall differ by 4e-4, which is 0.003 of the scale.
        let limit = [0.0042, 0.051][end] + 0.003;
        println!("end {end}: {error:.4} of {limit:.4}");
        assert!(error < limit, "{end}: {error}");
    }
    // Neither end of the history shows this: there, half of the devices have a smaller error than the nominal one.
    for bias in [&found.steps[0].bias, &found.settled] {
        let magnitudes = depth(bias).interval.map(f64::abs);
        assert!(magnitudes[0].min(magnitudes[1]) < 0.7 * largest.interval[0]);
    }
    // At the kink, a small change of the input says nothing.
    assert!(largest.methods_differ);
}

/// The last state is that of the budget: same point, same devices, same numbers.
#[test]
fn the_settled_state_is_that_of_the_budget() {
    let device = device();
    let off = at_one_point(in_a_warm_room());
    for scenario in [in_a_warm_room(), off] {
        let found = uncertainty(&device, &scenario, Sampling::default(), 4);
        let budget = BudgetUncertainty::new(&device, &scenario, Sampling::default()).unwrap();
        assert_eq!(found.point, budget.point);
        assert_eq!(found.settled, budget.full);
        assert_eq!(found.failed, budget.failed);
        assert_eq!(found.first_failure, budget.first_failure);
        assert!(depth(&found.settled).interval[1] - depth(&found.settled).interval[0] > 1e-4);
    }
}

/// The nominal numbers are those of the warm-up at its worst point, and the number of threads does not show.
#[test]
fn the_nominal_device_and_the_threads() {
    let device = device();
    let scenario = in_a_warm_room();
    let found = uncertainty(&device, &scenario, FEW, 1);
    assert_eq!(found, uncertainty(&device, &scenario, FEW, 7));

    let warm_up = WarmUp::new(&device, &scenario).unwrap();
    let point = warm_up.worst_point;
    assert_eq!(found.point, warm_up.points[point]);
    let fields = warm_up.steps.iter().map(|step| &step.bias);
    let largest_distance = fields.chain([&warm_up.settled]).map(|f| f.worst.norm());
    let largest_distance = largest_distance.fold(0.0, f64::max);
    let steps = warm_up.steps.iter().map(|step| (step.time, &step.bias));
    let states = steps.chain([(f64::INFINITY, &warm_up.settled)]);
    let times = found.steps.iter().map(|step| (step.time, &step.bias));
    let times = times.chain([(f64::INFINITY, &found.settled)]);
    assert_eq!(found.steps.len(), warm_up.steps.len());
    let mut largest = [0.0_f64; 4];
    let mut distance = 0.0_f64;
    for ((time, field), (found_time, bias)) in states.zip(times) {
        assert_eq!(time, found_time);
        let expected = &field.bias[point];
        let [x, y, z] = expected.position.into();
        distance = distance.max(expected.position.norm());
        let expected = [x, y, z, expected.epipolar_error];
        let [a, b, c] = &bias.position;
        for (i, number) in [a, b, c, &bias.epipolar_error].into_iter().enumerate() {
            assert_eq!(number.nominal, expected[i]);
            largest[i] = largest[i].max(expected[i].abs());
        }
    }
    assert_eq!(distance, largest_distance);
    assert_eq!(depth(&found.largest).nominal, largest[2]);
    assert_eq!(found.largest.epipolar_error.nominal, largest[3]);
}

const SPECIFIC_HEAT: &str = "materials[aluminium_6061_t6].specific_heat";
const DENSITY: &str = "materials[aluminium_6061_t6].density";
const BOARD_CAPACITY: &str = "thermal.nodes[board].body.capacity";
const BOARD_POWER: &str = "thermal.sources[board].reference_power";

/// What stores heat is an input on the way, and has no share in the end. Everything with a range is listed at every time.
#[test]
fn an_input_that_matters_only_on_the_way() {
    let device = device();
    let found = uncertainty(&device, &in_a_warm_room(), FEW, 4);
    let at = |time: f64| {
        let step = found.steps.iter().find(|step| step.time == time);
        depth(&step.expect("the history has this time").bias)
    };
    assert!(share(at(1200.0), SPECIFIC_HEAT) > 0.03);
    assert!(share(at(1200.0), BOARD_CAPACITY) > 0.01);
    let settled = depth(&found.settled);
    for place in [SPECIFIC_HEAT, BOARD_CAPACITY] {
        assert_eq!(share(settled, place), 0.0);
        // The device has settled before, too.
        assert_eq!(share(at(0.0), place), 0.0);
    }
    let quantities = device.manifest().quantities();
    let uncertain = quantities
        .iter()
        .filter(|placed| placed.quantity.range[0] < placed.quantity.range[1]);
    let mut uncertain: Vec<_> = uncertain.map(|placed| placed.place.as_str()).collect();
    uncertain.sort_unstable();
    for number in [settled, at(300.0), depth(&found.largest)] {
        let mut listed: Vec<_> = (number.inputs.iter())
            .map(|input| input.place.as_str())
            .collect();
        listed.sort_unstable();
        assert_eq!(listed, uncertain);
    }
}

/// The effect of an input is what warm-ups of changed devices say, over a range of steps.
#[test]
fn effects_against_warm_ups_of_changed_devices() {
    let mut manifest = device().into_manifest();
    // The example has an exact density. It acts like the specific heat.
    let places: Vec<_> = (manifest.quantities().iter())
        .map(|placed| placed.place.clone())
        .collect();
    let index = |place: &str| places.iter().position(|known| known == place).unwrap();
    {
        let density = &mut *manifest.quantities_mut()[index(DENSITY)];
        density.range = [0.95 * density.value, 1.05 * density.value];
    }
    let device = Device::new(manifest).unwrap();
    let scenario = at_one_point(in_a_warm_room());
    let found = uncertainty(&device, &scenario, FEW, 4);
    let mut largest = 0.0_f64;
    for place in [DENSITY, SPECIFIC_HEAT, BOARD_CAPACITY, BOARD_POWER] {
        for step in [0.1, 0.03, 0.01] {
            let [more, less] = [step, -step].map(|deviations| {
                let mut manifest = device.manifest().clone();
                let quantity = &mut *manifest.quantities_mut()[index(place)];
                quantity.value = quantity.shifted(deviations);
                WarmUp::new(&Device::new(manifest).unwrap(), &scenario).unwrap()
            });
            let pairs = more.steps.iter().zip(&less.steps);
            for ((more, less), at) in pairs.zip(&found.steps) {
                let [more, less] = [more, less].map(|step| step.bias.bias[0].position.z);
                let slope = (more - less) / (2.0 * step);
                let inputs = &depth(&at.bias).inputs;
                let input = inputs.iter().find(|input| input.place == place).unwrap();
                let error = (input.effect - slope).abs();
                // The square of the step times the third derivative. The steps in time leave 0.1 nm, which the difference magnifies.
                let bound = step * step * slope.abs() + 1e-10 / step;
                largest = largest.max(error / bound);
                assert!(
                    error < bound,
                    "{place} {} s, step {step}: {error:e} of {slope:e}",
                    at.time
                );
            }
        }
    }
    println!("at most {largest:.2} of what is allowed");
}

/// Each interval has 95 % of the devices, but fewer of them stay inside of all intervals. As in the book.
#[test]
fn the_part_that_stays_inside_all_the_time() {
    let (device, scenario) = (device(), at_one_point(switched_on()));
    let found = uncertainty(&device, &scenario, Sampling::default(), 4);
    // Other devices than the samples. Once the error is gone, the rounding of the steps in time would decide.
    let states = warm_ups(&device, &scenario, 300);
    let intervals = found.steps.iter().map(|step| depth(&step.bias).interval);
    let intervals: Vec<_> = intervals.take(8).collect();
    let part = |is_inside: &dyn Fn(&[f64]) -> bool| {
        let inside = states.iter().filter(|errors| is_inside(errors)).count();
        inside as f64 / states.len() as f64
    };
    let inside = |error: f64, [low, high]: [f64; 2]| low <= error && error <= high;
    for (time, interval) in intervals.iter().enumerate() {
        // 300 devices leave a standard error of 1.3 %.
        let part = part(&|errors| inside(errors[time], *interval));
        assert!((part - 0.95).abs() < 0.04, "{time}: {part}");
    }
    let all = part(&|errors| {
        let mut pairs = errors.iter().zip(&intervals);
        pairs.all(|(error, interval)| inside(*error, *interval))
    });
    println!("{:.1} % stay inside", 100.0 * all);
    // Who is above the nominal device after a minute is above it after five, and nearly all are worst before.
    let nominal: Vec<_> = (found.steps.iter())
        .map(|step| depth(&step.bias).nominal)
        .collect();
    let same_side = part(&|errors| (errors[1] > nominal[1]) == (errors[2] > nominal[2]));
    let worst_early = part(&|errors| {
        errors[2..]
            .iter()
            .all(|later| later.abs() < errors[0].max(errors[1]))
    });
    println!("same side {same_side}, worst early {worst_early}");
    assert!(same_side > 0.9 && worst_early > 0.95);
    // 88 % of 6000 devices. Here, 1.9 % is the standard error.
    assert!((all - 0.88).abs() < 3.0 * 0.019, "{all}");
}

/// The depth errors of random devices at the times of the history.
fn warm_ups(device: &Device, scenario: &Scenario, count: u64) -> Vec<Vec<f64>> {
    let errors = (0..count).filter_map(|seed| {
        let device = random_device(device, seed).ok()?;
        let warm_up = WarmUp::new(&device, scenario).ok()?;
        let errors = warm_up.steps.iter();
        Some(errors.map(|step| step.bias.bias[0].position.z).collect())
    });
    errors.collect()
}

/// The table of the book for the warm room.
#[test]
fn the_warm_room_in_the_book() {
    let sampling = Sampling::default();
    let found = uncertainty(&device(), &at_one_point(in_a_warm_room()), sampling, 4);
    let signed = |value: f64| format!("{:+.1}", value * 1e6).replace('-', "−");
    let steps = found.steps.iter().map(|step| (step.time, &step.bias));
    let states: Vec<_> = steps.chain([(f64::INFINITY, &found.settled)]).collect();
    for (time, name) in [
        (0.0, "0"),
        (300.0, "5 min"),
        (600.0, "10 min"),
        (1800.0, "30 min"),
        (f64::INFINITY, "settled"),
    ] {
        let (_, bias) = states.iter().find(|(known, _)| *known == time).unwrap();
        let number = depth(bias);
        let [low, high] = number.interval.map(signed);
        let start = format!(
            "| {name} | {} µm | {low} to {high} µm | ",
            signed(number.nominal)
        );
        let row = CHAPTER.lines().find_map(|line| line.strip_prefix(&start));
        let row = row.unwrap_or_else(|| panic!("{start}"));
        for (cause, input) in row.split(", ").zip(&number.inputs) {
            let words = match input.place.as_str() {
                "cameras[left].lens.focal_length_slope" => "focal length",
                "thermal.ambient.reference_temperature" => "room temperature",
                BOARD_POWER => "power of the board",
                other => panic!("{other}"),
            };
            let share = format!(" {:.0} %", 100.0 * input.share);
            assert!(
                cause.starts_with(words) && cause.contains(&share),
                "{cause}"
            );
        }
    }
}

#[test]
fn what_does_not_repeat_and_what_is_refused() {
    let device = device();
    let mut scenario = at_one_point(switched_on());
    let part = NonRepeatable {
        standard_deviation: [1e-3; 3],
        source: Source {
            kind: SourceKind::Measured,
            reference: "ten cycles".to_owned(),
        },
    };
    let without = uncertainty(&device, &scenario, FEW, 4);
    scenario.non_repeatable = Some(part.clone());
    let mut with = uncertainty(&device, &scenario, FEW, 4);
    assert_eq!(with.non_repeatable.take(), Some(part));
    assert_eq!(with, without);

    let refused = |scenario: &Scenario, samples: u32| {
        let sampling = Sampling { samples, seed: 1 };
        let error = WarmUpUncertainty::new(&device, scenario, sampling, NonZeroUsize::MIN);
        error.expect_err("it is refused").to_string()
    };
    assert!(refused(&scenario, 20).contains("an interval needs from 146 to 1000000 samples"));
    scenario.history = None;
    assert!(refused(&scenario, 150).contains("the scenario has no `history`"));
}
