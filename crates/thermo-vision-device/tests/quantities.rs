//! The list of the quantities of a manifest, and their distributions. Evidence of kind A.

use serde_json::Value;
use thermo_vision_device::{
    Coupling, Device, Distribution, DocumentError, Film, Hold, Manifest, Problem, Quantity, Source,
    SourceKind,
};

const EXAMPLE: &str = include_str!("../../../examples/stereo-rig.json");
const ANYTHING: [f64; 2] = [-1e30, 1e30];

fn example() -> Manifest {
    Device::from_json(EXAMPLE)
        .expect("the example is valid")
        .into_manifest()
}

/// The example, with those quantities that it does not have.
fn complete() -> Manifest {
    let mut manifest = example();
    let given = manifest.materials[0].density.clone();
    let mut modulus = given.expect("the example has it");
    (modulus.value, modulus.range) = (70e9, [69e9, 71e9]);
    let mut ratio = modulus.clone();
    (ratio.value, ratio.range) = (0.33, [0.31, 0.35]);
    manifest.materials[0].elastic_modulus = Some(modulus);
    manifest.materials[0].poisson_ratio = Some(ratio);
    manifest.version = 4;
    // Those before hold a lump or nothing.
    for coupling in &mut manifest.thermal.couplings[5..] {
        if let Coupling::Contact {
            holds,
            coefficient: like,
            ..
        }
        | Coupling::Conductance {
            holds,
            conductance: like,
            ..
        } = coupling
        {
            let (mut normal, mut tangential) = (like.clone(), like.clone());
            (normal.value, normal.range) = (3e13, [1e13, 1e14]);
            (tangential.value, tangential.range) = (3e12, [1e12, 1e13]);
            *holds = Some(Hold::Layer { normal, tangential });
        }
    }
    for coupling in &mut manifest.thermal.couplings {
        if let Coupling::Surface { id, film, .. } = coupling
            && id == "board_air"
            && let Film::Natural { factor, .. } = film
        {
            let coefficient = factor.clone();
            *film = Film::Given { coefficient };
        }
    }
    manifest
}

/// Every object of a JSON document that looks like a quantity, with its place and its value.
fn walk(json: &Value, place: &str, found: &mut Vec<(String, f64)>) {
    match json {
        Value::Object(fields) => {
            if let (Some(value), true) = (fields.get("value"), fields.contains_key("range")) {
                let value = value.as_f64().expect("a value is a number");
                found.push((place.to_owned(), value));
            }
            for (name, field) in fields {
                let dot = if place.is_empty() { "" } else { "." };
                walk(field, &format!("{place}{dot}{name}"), found);
            }
        }
        Value::Array(list) => {
            for (index, element) in list.iter().enumerate() {
                let id = element["id"].as_str().map(str::to_owned);
                let id = id.unwrap_or_else(|| index.to_string());
                walk(element, &format!("{place}[{id}]"), found);
            }
        }
        _ => {}
    }
}

fn in_the_text(manifest: &Manifest) -> Vec<(String, f64)> {
    let json = serde_json::to_value(manifest).expect("a manifest can be written");
    let mut found = Vec::new();
    walk(&json, "", &mut found);
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

fn listed(manifest: &Manifest) -> Vec<(String, f64)> {
    let quantities = manifest.quantities().into_iter();
    let mut listed: Vec<_> = quantities.map(|q| (q.place, q.quantity.value)).collect();
    listed.sort_by(|a, b| a.0.cmp(&b.0));
    listed
}

#[test]
fn every_quantity_is_listed_once() {
    assert_eq!(listed(&example()).len(), 44);
    for manifest in [example(), complete()] {
        let found = listed(&manifest);
        assert_eq!(found, in_the_text(&manifest));
        assert!(found.windows(2).all(|pair| pair[0].0 != pair[1].0));
    }
}

/// Every quantity gets a number of its own, and each arrives at the place that the list names.
#[test]
fn replacing_reaches_the_same_places() {
    let mut manifest = complete();
    let count = manifest.quantities().len();
    let quantities = manifest.quantities_mut();
    assert_eq!(quantities.len(), count);
    for (index, quantity) in quantities.into_iter().enumerate() {
        quantity.value = index as f64;
    }
    let numbers = manifest.quantities().into_iter().map(|q| q.quantity.value);
    assert!(numbers.eq((0..count).map(|index| index as f64)));
    assert_eq!(listed(&manifest), in_the_text(&manifest));
}

/// The limits in the list are those that validation applies: the limit itself passes, the next number does not.
#[test]
fn the_limits_are_those_of_the_validation() {
    let manifest = complete();
    assert!(Device::new(manifest.clone()).is_ok());
    let limits: Vec<_> = manifest.quantities().iter().map(|q| q.limits).collect();
    for (index, [low, high]) in limits.into_iter().enumerate() {
        let impossible = |value: f64| {
            let mut manifest = manifest.clone();
            manifest.quantities_mut()[index].value = value;
            let Err(DocumentError::Invalid(violations)) = Device::new(manifest) else {
                return false;
            };
            violations.iter().any(|v| {
                v.path.ends_with(".value") && matches!(v.problem, Problem::NonPhysical { .. })
            })
        };
        assert!(!impossible(low) && !impossible(high), "{index}");
        assert!(
            impossible(low.next_down()) && impossible(high.next_up()),
            "{index}"
        );
    }
}

/// What is possible for each kind of quantity.
#[test]
fn each_quantity_has_its_own_limits() {
    let positive = [1e-30, 1e30];
    let small = [-0.01, 0.01];
    for placed in complete().quantities() {
        let field = placed.place.rsplit('.').next().unwrap();
        let expected = match field {
            "density" | "specific_heat" | "conductivity" | "capacity" | "conductance"
            | "coefficient" | "factor" | "focus_distance" => positive,
            "expansion"
            | "focal_length_slope"
            | "principal_point_slope"
            | "pupil_magnification_slope" => small,
            "elastic_modulus" => [1e3, 1e13],
            "poisson_ratio" => [0.0, 0.4999],
            "normal" | "tangential" => [1e6, 1e16],
            "reference_temperature" => [100.0, 1000.0],
            "emissivity" => [0.0, 1.0],
            "reference_power" => [-1e30, 1e30],
            "focal_length" => [1e-4, 2.0],
            "pupil_magnification" => [0.01, 1e4],
            "entrance_pupil" => [-2.0, 2.0],
            other => panic!("{other} is new"),
        };
        assert_eq!(placed.limits, expected, "{}", placed.place);
    }
}

fn quantity(value: f64, range: [f64; 2], distribution: Distribution) -> Quantity {
    let source = Source {
        kind: SourceKind::Assumed,
        reference: String::new(),
    };
    Quantity {
        value,
        range,
        distribution,
        source,
        valid: None,
    }
}

const DISTRIBUTIONS: [Distribution; 3] = [
    Distribution::Normal,
    Distribution::Lognormal,
    Distribution::Uniform,
];

#[track_caller]
fn near(found: f64, expected: f64) {
    // Rounding of a few operations.
    assert!(
        (found - expected).abs() <= 2e-15 * expected.abs(),
        "{found} {expected}"
    );
}

#[test]
fn the_median_and_the_ends_of_the_range() {
    for distribution in DISTRIBUTIONS {
        let quantity = quantity(5.0, [4.0, 9.0], distribution);
        let at = |p: f64| quantity.quantile(p, ANYTHING).unwrap();
        assert_eq!(at(0.5), 5.0);
        near(at(0.025), 4.0);
        near(at(0.975), 9.0);
        for wrong in [-1e-9, 1.0 + 1e-9, f64::NAN] {
            assert_eq!(quantity.quantile(wrong, ANYTHING), None);
        }
    }
}

/// The quartile of a normal number is 0.6745 standard deviations away, that of a uniform one half of its half-width.
#[test]
fn between_the_median_and_the_ends() {
    let quartile = 0.674_489_750_196_081_7 / 1.959_963_984_540_054;
    let at = |quantity: &Quantity, p| quantity.quantile(p, ANYTHING).unwrap();
    let normal = quantity(5.0, [4.0, 9.0], Distribution::Normal);
    near(at(&normal, 0.25), 5.0 - quartile);
    near(at(&normal, 0.75), 5.0 + 4.0 * quartile);
    let lognormal = quantity(5.0, [4.0, 9.0], Distribution::Lognormal);
    near(at(&lognormal, 0.25), 5.0 * (4.0_f64 / 5.0).powf(quartile));
    near(at(&lognormal, 0.75), 5.0 * (9.0_f64 / 5.0).powf(quartile));
    let uniform = quantity(5.0, [4.0, 9.0], Distribution::Uniform);
    near(at(&uniform, 0.25), 5.0 - 0.25 / 0.475);
    near(at(&uniform, 0.75), 5.0 + 4.0 * 0.25 / 0.475);
    // The density ends where the last 2.5 % are used up.
    near(at(&uniform, 0.0), 5.0 - 0.5 / 0.475);
    near(at(&uniform, 1.0), 5.0 + 4.0 * 0.5 / 0.475);
}

#[test]
fn symmetric_ranges_give_symmetric_distributions() {
    let factor = quantity(4.0, [2.0, 8.0], Distribution::Lognormal);
    let normal = quantity(0.0, [-3.0, 3.0], Distribution::Normal);
    let uniform = quantity(0.0, [-3.0, 3.0], Distribution::Uniform);
    for step in 1..500 {
        let p = f64::from(step) / 1000.0;
        let ends =
            |quantity: &Quantity| [p, 1.0 - p].map(|p| quantity.quantile(p, ANYTHING).unwrap());
        for quantity in [&normal, &uniform] {
            let [low, high] = ends(quantity);
            // 1 − p is rounded, which matters more than the operations.
            assert!((low + high).abs() < 1e-14, "{p}");
        }
        let [low, high] = ends(&factor);
        assert!((low * high / 16.0 - 1.0).abs() < 1e-14, "{p}");
    }
}

/// Probability of a side up to `x`, relative to that up to `limit`: the integral of the density by Simpson's rule.
fn share_of_side(distribution: Distribution, deviation: f64, x: f64, limit: f64) -> f64 {
    let density = |t: f64| match distribution {
        Distribution::Uniform => 1.0,
        _ => (-0.5 * (t / deviation).powi(2)).exp(),
    };
    let integral = |end: f64| {
        let steps = 2000;
        let step = end / f64::from(steps);
        let sum: f64 = (0..=steps)
            .map(|i| {
                let weight = match i {
                    0 => 1.0,
                    i if i == steps => 1.0,
                    i if i % 2 == 1 => 4.0,
                    _ => 2.0,
                };
                weight * density(f64::from(i) * step)
            })
            .sum();
        sum * step / 3.0
    };
    integral(x) / integral(limit)
}

/// A side that reaches a limit keeps half of the probability, with the density of before, scaled up. The other side does not
/// change.
#[test]
fn a_distribution_is_cut_off_at_a_limit() {
    let limits = [0.0, 1.0];
    for distribution in DISTRIBUTIONS {
        // The upper end of the range is the limit.
        let quantity = quantity(0.9, [0.8, 1.0], distribution);
        let at = |p: f64| quantity.quantile(p, limits).unwrap();
        assert_eq!(at(0.5), 0.9);
        assert_eq!(at(1.0), 1.0);
        let distance = |number: f64| match distribution {
            Distribution::Lognormal => (number / 0.9).ln(),
            _ => number - 0.9,
        };
        let deviation = distance(1.0) / 1.959_963_984_540_054;
        for p in [0.6, 0.75, 0.9, 0.975, 0.999] {
            let share = share_of_side(distribution, deviation, distance(at(p)), distance(1.0));
            assert!((share - (p - 0.5) / 0.5).abs() < 1e-12, "{p} {share}");
            assert!(at(p) < quantity.quantile(p, ANYTHING).unwrap());
            assert_eq!(Some(at(1.0 - p)), quantity.quantile(1.0 - p, ANYTHING));
        }
    }
    // Below, for a value that cannot be negative.
    let normal = quantity(1.0, [0.1, 2.0], Distribution::Normal);
    let lowest = normal.quantile(1e-9, [1e-30, 1e30]).unwrap();
    assert!((1e-30..1e-6).contains(&lowest), "{lowest:e}");
    assert!(normal.quantile(1e-9, ANYTHING).unwrap() < 0.0);
}

/// A larger probability never gives a smaller number, and none is beyond a limit.
#[test]
fn quantiles_grow_with_the_probability() {
    for distribution in DISTRIBUTIONS {
        for (range, limits) in [
            ([0.7, 0.95], [0.0, 1.0]),
            ([0.85, 1.0], [0.0, 1.0]),
            ([0.85, 0.85], [0.0, 1.0]),
            ([0.01, 0.9], [0.01, 0.9]),
        ] {
            let quantity = quantity(0.85, range, distribution);
            let mut last = limits[0];
            for step in 0..=10_000 {
                let next = quantity.quantile(f64::from(step) / 1e4, limits).unwrap();
                assert!(last <= next && next <= limits[1], "{step}: {last} {next}");
                last = next;
            }
        }
    }
}

#[test]
fn standard_deviations_on_each_side() {
    let of = |distribution| quantity(5.0, [4.0, 9.0], distribution);
    let within = 1.959_963_984_540_054;
    let normal = of(Distribution::Normal);
    near(normal.shifted(-within), 4.0);
    near(normal.shifted(within), 9.0);
    near(normal.shifted(0.1), 5.0 + 0.4 / within);
    let lognormal = of(Distribution::Lognormal);
    near(lognormal.shifted(-within), 4.0);
    near(lognormal.shifted(within), 9.0);
    // The variance of a rectangle with the half-width 1 / 0.95 is a third of its square.
    let uniform = of(Distribution::Uniform);
    near(
        uniform.shifted(-1.0),
        5.0 - (1.0 / 0.95_f64.powi(2) / 3.0).sqrt(),
    );
    near(
        uniform.shifted(1.0),
        5.0 + 4.0 * (1.0 / 0.95_f64.powi(2) / 3.0).sqrt(),
    );
    assert_eq!(uniform.shifted(0.0), 5.0);
    let one_sided = quantity(5.0, [5.0, 9.0], Distribution::Normal);
    assert_eq!(one_sided.shifted(-1.0), 5.0);
    assert_eq!(one_sided.quantile(0.1, ANYTHING), Some(5.0));
}
