//! How uncertain numbers are that follow from a device. Evidence of kind A.

use std::cell::Cell;
use std::convert::Infallible;

use thermo_vision_device::{Device, DocumentError};
use thermo_vision_graph::{Loads, ThermalError, ThermalNetwork};
use thermo_vision_study::{Failure, PropagationError, Sampling, UncertainNumber, propagate};

/// 95 % of a normal distribution lies within so many standard deviations.
const WITHIN: f64 = 1.959_963_984_540_054;

fn quantity(value: f64, range: [f64; 2], distribution: &str) -> serde_json::Value {
    serde_json::json!({
        "value": value, "range": range, "distribution": distribution,
        "source": { "kind": "assumed", "reference": "" }
    })
}

/// Known to a factor with 95 % probability.
fn within_a_factor(value: f64, factor: f64) -> serde_json::Value {
    quantity(value, [value / factor, value * factor], "lognormal")
}

/// A camera that heats itself and loses the heat to the air and through a joint into a bracket.
fn camera(
    air: serde_json::Value,
    joint: serde_json::Value,
    bracket: serde_json::Value,
    power: serde_json::Value,
) -> Device {
    let conductance = |id: &str, a: &str, b: &str, conductance| serde_json::json!({ "kind": "conductance", "id": id, "a": a, "b": b, "conductance": conductance });
    let node = |id: &str| serde_json::json!({ "id": id, "body": { "kind": "lump" } });
    let manifest = serde_json::json!({
        "version": 1, "name": "camera on a bracket",
        "thermal": {
            "ambient": { "reference_temperature": quantity(293.15, [293.15; 2], "normal") },
            "nodes": [node("camera"), node("bracket")],
            "couplings": [
                conductance("air", "camera", "ambient", air),
                conductance("joint", "camera", "bracket", joint),
                conductance("bracket", "bracket", "ambient", bracket),
            ],
            "sources": [{ "id": "camera", "node": "camera", "reference_power": power }]
        }
    });
    Device::from_json(&manifest.to_string()).expect("it is a valid device")
}

/// The example of the book: standard deviations of 25 % and 10 % in the logarithm, and a joint within a factor.
fn example(factor: f64) -> Device {
    let percent = |value: f64, deviation: f64| within_a_factor(value, (WITHIN * deviation).exp());
    camera(
        percent(0.10, 0.25),
        within_a_factor(0.5, factor),
        percent(0.15, 0.10),
        percent(2.5, 0.10),
    )
}

/// How much warmer than the air the camera is.
fn rise(device: &Device) -> Result<Vec<f64>, ThermalError> {
    let loads = Loads::reference(device);
    let state = ThermalNetwork::new(device).steady(&loads)?;
    Ok(vec![state.temperatures[0] - loads.ambient_temperature])
}

/// The three conductances of a camera and its power.
fn values(device: &Device) -> [f64; 4] {
    let quantities = device.manifest().quantities();
    let value = |place: &str| {
        let found = quantities.iter().find(|q| q.place == place);
        found.expect("the camera has it").quantity.value
    };
    [
        value("thermal.couplings[air].conductance"),
        value("thermal.couplings[joint].conductance"),
        value("thermal.couplings[bracket].conductance"),
        value("thermal.sources[camera].reference_power"),
    ]
}

fn many(samples: u32) -> Sampling {
    Sampling {
        samples,
        ..Sampling::default()
    }
}

/// The input at a place, as its effect and its share.
fn input(number: &UncertainNumber, place: &str) -> [f64; 2] {
    let mut inputs = number.inputs.iter().filter(|input| input.place == place);
    let found = inputs.next().expect("it is an uncertain input");
    assert!(inputs.next().is_none(), "{place} is listed twice");
    [found.effect, found.share]
}

/// The two tables in the book, in kelvin.
#[test]
fn the_example_in_the_book() {
    for (factor, linear, monte_carlo, largest) in [
        (
            3.0,
            [7.7, 15.5],
            [8.3, 16.5],
            "thermal.couplings[air].conductance",
        ),
        (
            10.0,
            [6.7, 16.5],
            [8.1, 20.1],
            "thermal.couplings[joint].conductance",
        ),
    ] {
        let uncertainty = propagate(&example(factor), many(20_000), rise).unwrap();
        assert_eq!((uncertainty.failed, &uncertainty.first_failure), (0, &None));
        let [rise] = uncertainty.numbers.as_slice() else {
            panic!("one number")
        };
        assert!((rise.nominal - 11.6).abs() < 0.05);
        for end in 0..2 {
            // Printed with one digit after the point.
            assert!(
                (rise.linear[end] - linear[end]).abs() < 0.05,
                "{:?}",
                rise.linear
            );
            let [low, high] = rise.interval_ends[end];
            let printed = monte_carlo[end];
            assert!(
                low - 0.05 < printed && printed < high + 0.05,
                "{low} {printed} {high}"
            );
            assert!(low < rise.interval[end] && rise.interval[end] < high);
            assert!(high - low < 0.5, "{low} {high}");
        }
        assert!(rise.methods_differ, "{}", rise.difference);
        assert_eq!(rise.inputs[0].place, largest);

        // The derivatives of P / (air + 1 / (1 / joint + 1 / bracket)) by the logarithms of its inputs.
        let (air, joint, bracket, power) = (0.10, 0.5, 0.15, 2.5);
        let series: f64 = 1.0 / (1.0 / joint + 1.0 / bracket);
        let total = air + series;
        let expected = [
            ("thermal.couplings[air].conductance", -0.25 * air / total),
            (
                "thermal.couplings[joint].conductance",
                -(factor.ln() / WITHIN) * series * series / joint / total,
            ),
            (
                "thermal.couplings[bracket].conductance",
                -0.10 * series * series / bracket / total,
            ),
            ("thermal.sources[camera].reference_power", 0.10),
        ];
        let variance: f64 = expected.iter().map(|(_, effect)| effect.powi(2)).sum();
        for (place, relative) in expected {
            let [effect, share] = input(rise, place);
            // The error of a central difference: a sixth of the square of the step of 0.001, times the third derivative, which
            // is at most that of the exponential of 1.2 deviations: 3e-7. Rounding is far smaller.
            assert!(
                (effect / (relative * power / total) - 1.0).abs() < 1e-6,
                "{place}"
            );
            assert!(
                (share - relative.powi(2) / variance).abs() < 1e-6,
                "{place}"
            );
        }
        assert_eq!(rise.inputs.len(), 4);
        assert!(
            rise.inputs
                .windows(2)
                .all(|pair| pair[0].share >= pair[1].share)
        );
    }
}

/// Weighted sums of normal quantities, whose variance is known. Both methods give the same interval.
#[test]
fn sums_of_normal_quantities() {
    let normal = |value: f64, deviation: f64| {
        let half = WITHIN * deviation;
        quantity(value, [value - half, value + half], "normal")
    };
    let device = camera(
        normal(10.0, 0.3),
        normal(20.0, 0.4),
        normal(30.0, 1.2),
        normal(5.0, 0.0),
    );
    let numbers = |device: &Device| -> Result<_, Infallible> {
        let [a, b, c, power] = values(device);
        Ok(vec![4.0 * a - 3.0 * b + c, 1e-9 * b, power, -7.0])
    };
    let samples = 10_000;
    let uncertainty = propagate(&device, many(samples), numbers).unwrap();
    let [sum, one, exact, constant] = uncertainty.numbers.as_slice() else {
        panic!("four numbers")
    };
    // Each term of the sum has a deviation of 1.2.
    let places =
        ["air", "joint", "bracket"].map(|id| format!("thermal.couplings[{id}].conductance"));
    for ((place, sign), number) in places.iter().zip([1.0, -1.0, 1.0]).zip([sum; 3]) {
        let [effect, share] = input(number, place);
        assert!((effect - sign * 1.2).abs() < 1e-11, "{place} {effect}");
        assert!((share - 1.0 / 3.0).abs() < 1e-11, "{place} {share}");
    }
    for (number, nominal, deviation) in [(sum, 10.0, 1.2 * 3.0_f64.sqrt()), (one, 20e-9, 0.4e-9)] {
        let ends = [-1.0, 1.0].map(|side| nominal + side * WITHIN * deviation);
        // Four standard errors of a quantile: √(p (1 − p) / n) over the density there.
        let density = (-0.5 * WITHIN * WITHIN).exp() / (2.0 * std::f64::consts::PI).sqrt();
        let error = 4.0 * (0.025 * 0.975 / f64::from(samples)).sqrt() / density * deviation;
        for end in 0..2 {
            assert!((number.linear[end] - ends[end]).abs() < 1e-11 * nominal);
            assert!((number.interval[end] - ends[end]).abs() < error);
            let [low, high] = number.interval_ends[end];
            assert!(high - low < 1.5 * error, "{low} {high}");
        }
        assert!((number.median - nominal).abs() < error);
        assert!(!number.methods_differ && number.difference < 0.01);
    }
    let [_, share] = input(one, &places[1]);
    assert_eq!(share, 1.0);
    // The power has a range without a width, so it is no input.
    assert_eq!(sum.inputs.len(), 3);
    for (number, value) in [(exact, 5.0), (constant, -7.0)] {
        assert_eq!(number.linear, [value; 2]);
        assert_eq!(number.interval, [value; 2]);
        assert_eq!((number.difference, number.methods_differ), (0.0, false));
        assert!(number.inputs.iter().all(|input| input.share == 0.0));
    }
}

/// A single input with two different sides, and the number is the input itself. The Monte Carlo method finds its range; the linear
/// interval has the right width in the wrong place, which is reported.
#[test]
fn one_input_with_two_sides() {
    let exact = |value: f64| quantity(value, [value; 2], "normal");
    let joint = |distribution| quantity(5.0, [4.0, 9.0], distribution);
    let own = |device: &Device| -> Result<_, Infallible> { Ok(vec![values(device)[1]]) };
    for distribution in ["normal", "uniform"] {
        let device = camera(exact(1.0), joint(distribution), exact(1.0), exact(1.0));
        let uncertainty = propagate(&device, many(5000), own).unwrap();
        let number = &uncertainty.numbers[0];
        let [low, high] = number.interval_ends;
        assert!(low[0] <= 4.0 && 4.0 <= low[1], "{low:?}");
        assert!(high[0] <= 9.0 && 9.0 <= high[1], "{high:?}");
        assert!((number.median - 5.0).abs() < 0.1);
        assert!(number.methods_differ);
        // The mean deviation of the two sides; for a uniform input that of a rectangle.
        let deviation = match distribution {
            "normal" => 2.5 / WITHIN,
            _ => 2.5 / 0.95 / 3.0_f64.sqrt(),
        };
        let half = WITHIN * deviation;
        for (found, expected) in number.linear.iter().zip([5.0 - half, 5.0 + half]) {
            assert!((found - expected).abs() < 1e-12, "{found} {expected}");
        }
    }
}

/// The distance of the two methods for a single input, relative to the width of the wider interval. Evidence of kind A.
#[test]
fn the_difference_in_closed_form() {
    let exact = |value: f64| quantity(value, [value; 2], "normal");
    let own = |device: &Device| -> Result<_, Infallible> {
        let value = values(device)[1];
        Ok(vec![value, -value])
    };
    let root = 3.0_f64.sqrt();
    // The last number bounds the span of the statistical error at one end, relative to the width. It is 2 · 1.96 √(p (1 − p) / n) over the
    // density at the end: 0.004, 0.019 and 0.088, plus a quarter for its own scatter.
    for (joint, expected, clear, span) in [
        // A rectangle with the half-width a: 1.96 a / √3 against 0.95 a.
        (
            quantity(5.0, [4.0, 6.0], "uniform"),
            (WITHIN / root - 0.95) / (2.0 * WITHIN / root),
            true,
            0.005,
        ),
        // Sides a and b: each end is off by (b − a) / 2, the width is a + b.
        (quantity(5.0, [4.0, 6.2], "normal"), 0.1 / 2.2, false, 0.024),
        // The linear interval is 1 ± ln 10, the other one from 0.1 to 10.
        (
            within_a_factor(1.0, 10.0),
            (9.0 - 10.0_f64.ln()) / 9.9,
            true,
            0.11,
        ),
    ] {
        let device = camera(exact(1.0), joint, exact(1.0), exact(1.0));
        let uncertainty = propagate(&device, many(20_000), own).unwrap();
        let [number, mirrored] = uncertainty.numbers.as_slice() else {
            panic!("two numbers")
        };
        // The statistical error of the ends counts in favour of an agreement.
        let ends = number.interval_ends.map(|[low, high]| high - low);
        let width = number.linear[1] - number.linear[0];
        let error = ends[0].max(ends[1]) / width.max(number.interval[1] - number.interval[0]);
        let difference = number.difference;
        assert!(
            expected - error < difference && difference < expected,
            "{difference} {expected} {error}"
        );
        assert!(error < span, "{error} {span}");
        assert_eq!(number.methods_differ, clear, "{difference}");
        // The ends of the negative number are the same samples.
        let [low, high] = number.interval_ends;
        let negative = |[a, b]: [f64; 2]| [-b, -a];
        assert_eq!(mirrored.interval_ends, [negative(high), negative(low)]);
        assert!((mirrored.difference - difference).abs() < 1e-12);
    }
}

/// The stated error of the ends of an interval holds the true end in 95 % of all cases.
#[test]
fn the_error_of_the_ends_is_right() {
    let exact = |value: f64| quantity(value, [value; 2], "normal");
    let device = camera(
        exact(1.0),
        within_a_factor(0.5, 3.0),
        exact(1.0),
        exact(1.0),
    );
    let own = |device: &Device| -> Result<_, Infallible> { Ok(vec![values(device)[1]]) };
    let mut inside = 0;
    let runs = 300;
    for seed in 0..runs {
        let sampling = Sampling { samples: 200, seed };
        let uncertainty = propagate(&device, sampling, own).unwrap();
        let ends = uncertainty.numbers[0].interval_ends;
        for ([low, high], truth) in ends.into_iter().zip([0.5 / 3.0, 0.5 * 3.0]) {
            inside += u32::from(low <= truth && truth <= high);
        }
    }
    // For 200 samples, the ranks 1 and 11 of the binomial distribution hold the end with a probability of 0.981: the ranks are
    // whole numbers. Four standard deviations of 600 trials are 0.022.
    let part = f64::from(inside) / (2.0 * runs as f64);
    assert!((part - 0.981).abs() < 0.022, "{part}");
}

#[test]
fn the_seed_decides() {
    let device = example(3.0);
    let run = |seed| {
        let sampling = Sampling { samples: 200, seed };
        propagate(&device, sampling, rise).unwrap()
    };
    assert_eq!(run(5), run(5));
    assert_ne!(run(5).numbers[0].interval, run(6).numbers[0].interval);
}

/// Samples without a result are counted, and the others are the same as if nothing had failed.
#[test]
fn failed_samples_are_counted() {
    let device = example(3.0);
    let samples = 2000;
    let run = |largest: f64| {
        let refused = Cell::new(0);
        let number = |device: &Device| {
            let [air, ..] = values(device);
            if air > largest {
                refused.set(refused.get() + 1);
                return Err("too windy");
            }
            // Not a number for the few smallest, which is a failure too.
            let joint = values(device)[1];
            if joint < 0.12 {
                refused.set(refused.get() + 1);
                return Ok(vec![f64::NAN]);
            }
            Ok(vec![air])
        };
        (
            propagate(&device, many(samples), number),
            refused.into_inner(),
        )
    };
    // The largest 1 % of a lognormal quantity with a deviation of 0.25, and a joint 2.5 deviations below its median.
    let (result, refused) = run(0.10 * (2.326_f64 * 0.25).exp());
    let uncertainty = result.unwrap();
    assert_eq!(uncertainty.failed, refused);
    assert!((15..50).contains(&refused), "{refused}");
    let reason = uncertainty.first_failure.unwrap();
    assert!(
        reason == "too windy" || reason == "number 0 is NaN",
        "{reason}"
    );

    let (result, refused) = run(0.10 * (1.5_f64 * 0.25).exp());
    let error = result.unwrap_err();
    let PropagationError::TooManyFailed {
        failed,
        samples: all,
        ..
    } = &error
    else {
        panic!("{error}")
    };
    assert_eq!((*failed, *all), (refused, samples));
    assert!(
        error.to_string().contains("of 2000 samples have no result"),
        "{error}"
    );
}

/// Up to 2.5 % of the samples may fail, and 146 must be left.
#[test]
fn the_largest_number_of_failures() {
    let device = example(3.0);
    let run = |samples: u32, failures: u32| {
        // The device itself and two shifts of each of its four inputs come first.
        let calls = Cell::new(0);
        propagate(&device, many(samples), |_: &Device| {
            calls.set(calls.get() + 1);
            if (10..10 + failures).contains(&calls.get()) {
                Err("broken")
            } else {
                Ok(vec![1.0])
            }
        })
    };
    assert_eq!(run(200, 5).unwrap().failed, 5);
    let error = run(200, 6).unwrap_err();
    assert!(
        matches!(error, PropagationError::TooManyFailed { failed: 6, .. }),
        "{error}"
    );
    assert_eq!(run(147, 1).unwrap().failed, 1);
    assert_eq!(
        run(146, 1).unwrap_err().to_string(),
        "145 of 146 samples have a result, but an interval needs at least 146"
    );
}

/// The distributions of two quantities can reach combinations that validation refuses.
#[test]
fn a_sample_that_is_no_device() {
    let text = include_str!("../../../examples/stereo-rig.json");
    let mut manifest = Device::from_json(text).unwrap().into_manifest();
    for camera in &mut manifest.cameras {
        let focus = &mut camera.lens.focus_distance;
        // Sharp from 4.6 mm on; that is 2.7 deviations below the median.
        (focus.value, focus.range) = (0.0075, [0.0054, 0.0095]);
    }
    let device = Device::new(manifest).unwrap();
    let focus = |device: &Device| -> Result<_, Infallible> {
        let cameras = device.manifest().cameras.iter();
        Ok(cameras
            .map(|camera| camera.lens.focus_distance.value)
            .collect())
    };
    let uncertainty = propagate(&device, Sampling::default(), focus).unwrap();
    assert!(
        (1..25).contains(&uncertainty.failed),
        "{}",
        uncertainty.failed
    );
    let reason = uncertainty.first_failure.unwrap();
    assert!(reason.contains("lens.focus_distance.range[0]"), "{reason}");
}

#[test]
fn errors() {
    let device = example(3.0);
    let fine = |_: &Device| -> Result<_, &str> { Ok(vec![1.0]) };
    let error = propagate(&device, many(145), fine).unwrap_err();
    assert_eq!(
        error.to_string(),
        "samples: 145 is not possible, an interval needs from 146 to 1000000 samples"
    );
    assert!(propagate(&device, many(146), fine).is_ok());

    let broken = |_: &Device| -> Result<Vec<f64>, _> { Err("broken") };
    let error = propagate(&device, many(200), broken).unwrap_err();
    assert_eq!(
        error,
        PropagationError::Nominal(Failure::Computation("broken"))
    );

    let first = Cell::new(true);
    let only_once = |_: &Device| {
        if first.replace(false) {
            Ok(vec![1.0])
        } else {
            Err("broken")
        }
    };
    let error = propagate(&device, many(200), only_once).unwrap_err();
    assert_eq!(
        error.to_string(),
        "with a small change of thermal.couplings[air].conductance: broken"
    );

    let count = Cell::new(1);
    let more = |_: &Device| -> Result<_, DocumentError> {
        count.set(count.get() + 1);
        Ok(vec![0.0; count.get()])
    };
    let error = propagate(&device, many(200), more).unwrap_err();
    assert!(
        error
            .to_string()
            .ends_with("there are 3 numbers instead of 2"),
        "{error}"
    );
}
