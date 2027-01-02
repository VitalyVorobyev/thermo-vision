//! The linear response against closed forms (evidence A) and against the full model.

use thermo_vision_device::{
    Coupling, Device, Film, Frame, Gradient, Hold, Joint, Layer, LinkBody, Manifest, NodeBody,
    WeightedNode,
};
use thermo_vision_graph::{
    LinearModel, LoadPoint, Loads, MechanicalTree, ResponseError, ThermalError, ThermalNetwork,
    ThermalResponse, Warning,
};

mod common;
use common::*;

const SIGMA: f64 = 5.670_374_419e-8;

fn loads(ambient_temperature: f64, powers: &[f64]) -> Loads {
    Loads {
        ambient_temperature,
        source_powers: powers.to_vec(),
    }
}

/// A body of 50 J/K that loses heat by radiation alone, with `ε σ A` as returned.
fn radiator(power: f64) -> (Device, f64) {
    let (area, emissivity) = (0.01, 0.8);
    // The smallest film coefficient that a manifest accepts.
    let couplings = vec![surface("body", area, given(1e-30), emissivity)];
    let device = device(vec![heavy("body", 50.0)], couplings, power, None);
    (valid(with_bar(&device)), emissivity * SIGMA * area)
}

/// Evidence A: from `T⁴ = T_a⁴ + P / (ε σ A)`, the derivatives are `T_a³ / T³` and `1 / (4 ε σ A T³)`. The bar turns
/// them into lengths. Over time, the linear body follows `1 − exp(−t / τ)` with `τ = C / (4 ε σ A T³)`.
#[test]
fn a_radiating_body() {
    let power = 3.0;
    let (device, factor) = radiator(power);
    let times = [0.0, 100.0, 2000.0];
    let model = LinearModel::new(&device, "a", &times).unwrap();
    let response = model.response();
    let temperature = |ambient: f64, power: f64| (ambient.powi(4) + power / factor).powf(0.25);
    let hot = temperature(AMBIENT, power);
    assert_close(response.reference_temperatures[0], hot, 1e-12);
    let per_watt = 1.0 / (4.0 * factor * hot.powi(3));
    let columns = [(AMBIENT / hot).powi(3), per_watt];
    assert_eq!(response.load_ids, ["ambient", "heat"]);
    assert_eq!(response.steady.motions.shape(), (12, 2));
    for (load, expected) in columns.into_iter().enumerate() {
        assert_close(response.steady.temperatures[(0, load)], expected, 1e-10);
        // Frame b, translation along x.
        assert_close(response.steady.motions[(9, load)], 20e-6 * expected, 1e-10);
        for (time, influence) in &response.after {
            let share = -(-time / (50.0 * per_watt)).exp_m1();
            let found = influence.temperatures[(0, load)];
            assert!(
                (found - share * expected).abs() < 1e-10 * expected,
                "{time}"
            );
            let found = influence.motions[(9, load)];
            assert!((found - 20e-6 * share * expected).abs() < 1e-14, "{time}");
        }
    }

    // The error of the linearisation, for a change of both loads.
    let now = loads(AMBIENT + 15.0, &[5.0]);
    let linear = hot + 15.0 * columns[0] + 2.0 * columns[1];
    let full = temperature(AMBIENT + 15.0, 5.0);
    let prediction = model.predict(&now).unwrap();
    assert_close(prediction.temperatures[0], linear, 1e-12);
    assert_close(prediction.motions[1][3], 20e-6 * (linear - hot), 1e-9);
    let error = model.linearisation_error(&now).unwrap();
    assert!((linear - full).abs() > 0.1, "the case is too easy");
    assert!((error.temperatures[0] - (linear - full)).abs() < 1e-9);
    assert!((error.motions[1][3] - 20e-6 * (linear - full)).abs() < 1e-14);
    assert_eq!(error.motions[0].amax(), 0.0);
}

/// Evidence A: two bodies, power in the first. The numbers per 2.5 W are those of the warm-up from the eigenvectors by
/// hand. For the ambient temperature, everything rises by 1 K in the end.
#[test]
fn two_bodies_after_a_step() {
    let nodes = vec![heavy("first", 20.0), heavy("second", 80.0)];
    let couplings = vec![
        conductance("first", "second", 0.25),
        conductance("second", "ambient", 0.1),
    ];
    let device = valid(with_bar(&device(nodes, couplings, 1.0, None)));
    let times = [60.0, 300.0, 900.0, 3600.0];
    let model = LinearModel::new(&device, "a", &times).unwrap();
    let response = model.response();
    let printed = [
        [5.391_455, 0.513_275],
        [13.412_883, 5.172_470],
        [23.061_435, 14.000_491],
        [34.160_459, 24.226_494],
    ];
    for ((_, influence), expected) in response.after.iter().zip(printed) {
        for (node, expected) in expected.into_iter().enumerate() {
            let found = 2.5 * influence.temperatures[(node, 1)];
            // Half of the last printed digit.
            assert!((found - expected).abs() < 6e-7, "{found} {expected}");
        }
    }
    for (found, expected) in response
        .steady
        .temperatures
        .iter()
        .zip([1.0, 1.0, 14.0, 10.0])
    {
        assert_close(*found, expected, 1e-12);
    }
}

/// Evidence A: a body that stores next to nothing follows its neighbour at once, 4 K per watt above it, however little it stores.
#[test]
fn very_different_heat_capacities() {
    for small in [1e-9, 1e-15, 1e-28] {
        let nodes = vec![heavy("first", small), heavy("second", 80.0)];
        let couplings = vec![
            conductance("first", "second", 0.25),
            conductance("second", "ambient", 0.1),
        ];
        let device = valid(with_bar(&device(nodes, couplings, 1.0, None)));
        let times = [1.0, 800.0, 1e5];
        let model = LinearModel::new(&device, "a", &times).unwrap();
        for (time, influence) in &model.response().after {
            let second = -10.0 * (-time / 800.0).exp_m1();
            // The ratio of the capacities is the part that is neglected here.
            let allowed = 1e-11 + 10.0 * small / 80.0;
            assert!((influence.temperatures[(1, 1)] - second).abs() < allowed);
            assert!((influence.temperatures[(0, 1)] - second - 4.0).abs() < allowed);
        }
    }
}

/// The response over time equals the difference of two warm-ups in the full model for a small change of a
/// load, also with a node that is a million million times faster than the others.
#[test]
fn the_response_after_a_step_is_the_derivative_of_a_warm_up() {
    let film = || Film::Natural {
        height: 0.03,
        factor: exact(1.0),
    };
    for fast in [2.0, 1e-9] {
        let nodes = vec![
            heavy("fast", fast),
            heavy("body", 60.0),
            heavy("foot", 900.0),
        ];
        let couplings = vec![
            conductance("fast", "body", 0.8),
            conductance("body", "foot", 0.3),
            surface("body", 0.008, film(), 0.9),
            surface("foot", 0.03, film(), 0.3),
        ];
        let device = valid(with_bar(&device(nodes, couplings, 3.0, None)));
        let times = [1.0, 60.0, 1000.0, 20_000.0];
        let model = LinearModel::new(&device, "a", &times).unwrap();
        let response = model.response();
        let network = ThermalNetwork::new(&device);
        // Large against the error of the solver, and the second order cancels in the central difference.
        let step = [2.0, 0.5];
        for load in 0..2 {
            let run = |sign: f64| {
                let mut loads = Loads::reference(&device);
                if load == 0 {
                    loads.ambient_temperature += sign * step[0];
                } else {
                    loads.source_powers[0] += sign * step[1];
                }
                let history = [LoadPoint { time: 0.0, loads }];
                network
                    .transient(&response.reference_temperatures, &history, &times)
                    .unwrap()
                    .temperatures
            };
            let (up, down) = (run(1.0), run(-1.0));
            for (sample, (_, influence)) in response.after.iter().enumerate() {
                for node in 0..3 {
                    let slope = (up[sample][node] - down[sample][node]) / (2.0 * step[load]);
                    let found = influence.temperatures[(node, load)];
                    // Third order of the change, and 1e-4 K from the solver.
                    assert!(
                        (found - slope).abs() < 2e-3 * slope.abs() + 1e-4 / step[load],
                        "{fast} {load} {sample} {node}: {found} {slope}"
                    );
                }
            }
        }
        // Very late, the response is the settled one.
        let late = LinearModel::new(&device, "a", &[1e9]).unwrap();
        let difference =
            &late.response().after[0].1.temperatures - &late.response().steady.temperatures;
        assert!(difference.amax() < 1e-12, "{difference}");
    }
}

/// With constant coefficients, nothing is lost: the response to all loads together is that of the full model.
#[test]
fn superposition_holds_in_a_linear_network() {
    let nodes = vec![lump("one"), lump("two"), lump("three")];
    let couplings = vec![
        conductance("one", "two", 0.7),
        conductance("two", "three", 0.2),
        conductance("three", "one", 0.4),
        surface("two", 0.01, given(12.0), 0.0),
        conductance("ambient", "three", 0.05),
    ];
    let mut manifest = with_bar(&device(nodes, couplings, 1.5, None));
    let mut second = manifest.thermal.sources[0].clone();
    second.id = "second".into();
    second.node = "three".into();
    manifest.thermal.sources.push(second);
    let device = valid(manifest);
    let model = LinearModel::new(&device, "a", &[]).unwrap();
    let response = model.response();
    // The ambient temperature carries everything with it.
    for found in response.steady.temperatures.column(0).iter() {
        assert_close(*found, 1.0, 1e-12);
    }
    let now = loads(AMBIENT - 40.0, &[70.0, -3.0]);
    let error = model.linearisation_error(&now).unwrap();
    for (found, prediction) in error
        .temperatures
        .iter()
        .zip(model.predict(&now).unwrap().temperatures)
    {
        assert!(found.abs() < 1e-11, "{found} of {prediction}");
    }
    assert!(error.motions[1].amax() < 1e-15);
    // Reciprocity: a watt in the first node warms the third as much as a watt in the third warms the first.
    let influence = &response.steady.temperatures;
    assert_close(influence[(2, 1)], influence[(0, 2)], 1e-12);
}

/// The painted camera box: the derivative is 15 % smaller than temperature rise over power, so that the response
/// may only be multiplied with changes. The derivative is compared with the full model.
#[test]
fn derivative_and_state_are_different() {
    let painted = |factor: f64| {
        let film = Film::Natural {
            height: 0.029,
            factor: exact(factor),
        };
        let couplings = vec![surface("box", 8.6768e-3, film, 0.9)];
        valid(with_bar(&device(vec![lump("box")], couplings, 2.5, None)))
    };
    let derivative_in = |device: &Device| {
        let model = LinearModel::new(device, "a", &[]).unwrap();
        let response = model.response();
        let network = ThermalNetwork::new(device);
        let steady = |ambient: f64, power: f64| {
            let state = network.steady(&loads(ambient, &[power])).unwrap();
            state.temperatures[0]
        };
        let step = 1e-2;
        let of_ambient = steady(AMBIENT + step, 2.5) - steady(AMBIENT - step, 2.5);
        let of_power = steady(AMBIENT, 2.5 + step) - steady(AMBIENT, 2.5 - step);
        let found = &response.steady.temperatures;
        assert_close(found[(0, 0)], of_ambient / (2.0 * step), 1e-6);
        assert_close(found[(0, 1)], of_power / (2.0 * step), 1e-6);
        found[(0, 1)]
    };
    derivative_in(&painted(1.7));
    let device = painted(1.0);
    let per_watt = derivative_in(&device);
    let model = LinearModel::new(&device, "a", &[]).unwrap();
    let response = model.response();
    let state = (response.reference_temperatures[0] - AMBIENT) / 2.5;
    let ratio = per_watt / state;
    assert!((ratio - 0.85).abs() < 0.01, "{ratio}");
    // For small changes the error is of second order: twice the change, four times the error.
    let error = |change: f64| {
        let now = loads(AMBIENT, &[2.5 + change]);
        model.linearisation_error(&now).unwrap().temperatures[0]
    };
    let ratio = error(0.1) / error(0.05);
    assert!((ratio - 4.0).abs() < 0.1, "{ratio}");
}

/// Motions of the response are those of the mechanical tree for the temperatures of the response.
#[test]
fn motions_follow_the_temperatures() {
    let device = example();
    let model = LinearModel::new(&device, "lens_left", &[300.0]).unwrap();
    let response = model.response();
    let tree = MechanicalTree::new(&device).unwrap();
    for influence in [&response.steady, &response.after[0].1] {
        for (load, temperatures) in influence.temperatures.column_iter().enumerate() {
            let changes: Vec<f64> = temperatures.iter().copied().collect();
            let expected = tree.motions(&changes, "lens_left").unwrap();
            for (frame, expected) in expected.iter().enumerate() {
                let found = influence.motions.fixed_view::<6, 1>(6 * frame, load);
                assert!((found - expected).amax() < 1e-18);
            }
        }
    }
}

fn example() -> Device {
    Device::from_json(include_str!("../../../examples/stereo-rig.json"))
        .expect("the example is valid")
}

/// The tables in the book's chapter on the response. Not evidence: the numbers come from this code.
#[test]
fn the_example_as_printed_in_the_book() {
    let device = example();
    let model = LinearModel::new(&device, "lens_left", &[]).unwrap();
    let response = model.response();
    let right = response
        .frame_ids
        .iter()
        .position(|id| id == "lens_right")
        .unwrap();
    assert_eq!(
        response.load_ids,
        ["ambient", "board", "camera_left", "camera_right"]
    );
    let columns = [
        [0.94, 0.94, 5.12, 0.00],
        [1.29, 0.94, 7.75, -1.66],
        [2.94, 0.74, 6.19, 0.78],
        [0.74, 2.97, 6.25, 0.79],
    ];
    for (load, printed) in columns.into_iter().enumerate() {
        let found = [
            response.steady.temperatures[(4, load)],
            response.steady.temperatures[(5, load)],
            1e6 * response.steady.motions[(6 * right + 3, load)],
            1e6 * response.steady.motions[(6 * right + 1, load)],
        ];
        for (found, printed) in found.iter().zip(printed) {
            assert!(
                (found - printed).abs() <= 0.005,
                "{load}: {found} against {printed}"
            );
        }
    }

    let reference = response.reference_loads.clone();
    let warmer = loads(
        reference.ambient_temperature + 10.0,
        &reference.source_powers,
    );
    let off = loads(reference.ambient_temperature, &[0.0; 3]);
    for (loads, linear, full) in [(warmer, 51.2, 51.2), (off, -69.8, -81.5)] {
        let found = 1e6 * model.predict(&loads).unwrap().motions[right][3];
        assert!((found - linear).abs() <= 0.051, "{found}");
        let error = model.linearisation_error(&loads).unwrap();
        let found = found - 1e6 * error.motions[right][3];
        assert!((found - full).abs() <= 0.051, "{found}");
    }
}

/// Two bodies without power, so that both have the ambient temperature, and a bar that follows the first.
fn at_ambient(change: impl FnOnce(&mut Manifest)) -> Device {
    let nodes = vec![heavy("first", 20.0), heavy("second", 80.0)];
    let couplings = vec![
        conductance("first", "second", 0.25),
        surface("second", 0.01, given(10.0), 0.5),
    ];
    let mut manifest = with_bar(&device(nodes, couplings, 0.0, None));
    change(&mut manifest);
    valid(manifest)
}

/// Id, temperature and limits of the nodes with a warning.
fn limited(warnings: &[Warning]) -> Vec<(&str, f64, [f64; 2])> {
    warnings
        .iter()
        .filter_map(|warning| match warning {
            Warning::NodeOutsideValidity {
                node,
                temperature,
                valid,
            } => Some((node.as_str(), temperature.round(), *valid)),
            _ => None,
        })
        .collect()
}

/// Every value of a link reports the nodes on which it depends, in the reference state, in a prediction and in the
/// full model.
#[test]
fn values_of_links_outside_their_range() {
    fn solid(m: &mut Manifest) {
        m.materials[0].expansion.as_mut().unwrap().valid = Some([280.0, 310.0]);
    }
    fn bent(m: &mut Manifest) {
        solid(m);
        let LinkBody::Solid { gradient, .. } = &mut m.mechanics.as_mut().unwrap().links[0].body
        else {
            panic!()
        };
        *gradient = Some(Gradient {
            low: "first".into(),
            high: "second".into(),
            distance: 0.01,
            direction: [0.0, 0.0, 1.0],
            middle: 0.0,
        });
    }
    /// The limit is that of the second layer, on the second node.
    fn bonded(m: &mut Manifest, modulus: bool) {
        m.materials[0].elastic_modulus = Some(exact(70e9));
        let mut other = m.materials[0].clone();
        other.id = "other".into();
        let value = if modulus {
            &mut other.elastic_modulus
        } else {
            &mut other.expansion
        };
        value.as_mut().unwrap().valid = Some([280.0, 310.0]);
        m.materials.push(other);
        let layer = |material: &str, node: &str| Layer {
            material: material.into(),
            thickness: 0.005,
            mean: vec![WeightedNode {
                node: node.into(),
                weight: 1.0,
            }],
        };
        m.mechanics.as_mut().unwrap().links[0].body = LinkBody::Bonded {
            low: layer("bar_metal", "first"),
            high: layer("other", "second"),
            direction: [0.0, 0.0, 1.0],
            interface: 0.0,
        };
    }
    /// Two ranges on one node, which overlap in the expected one.
    fn overlap(m: &mut Manifest) {
        bonded(m, false);
        let other = m.materials.last_mut().unwrap();
        other.expansion.as_mut().unwrap().valid = Some([270.0, 310.0]);
        other.elastic_modulus.as_mut().unwrap().valid = Some([280.0, 330.0]);
    }
    type Case = (fn(&mut Manifest), &'static [&'static str]);
    let cases: [Case; 5] = [
        (solid, &["first"]),
        (bent, &["first", "second"]),
        (|m| bonded(m, false), &["second"]),
        (|m| bonded(m, true), &["second"]),
        (overlap, &["second"]),
    ];
    for (case, (change, nodes)) in cases.into_iter().enumerate() {
        let device = at_ambient(change);
        let model = LinearModel::new(&device, "a", &[]).unwrap();
        let response = model.response();
        assert_eq!(limited(&response.warnings), [], "{case}");
        let expected = |temperature: f64| -> Vec<(&str, f64, [f64; 2])> {
            let warning = |node: &&'static str| (*node, temperature, [280.0, 310.0]);
            nodes.iter().map(warning).collect()
        };
        for ambient in [270.0, 320.0] {
            let now = loads(ambient, &[0.0]);
            let found = model.predict(&now).unwrap().warnings;
            assert_eq!(limited(&found), expected(ambient), "{case}");
            let found = model.linearisation_error(&now).unwrap().warnings;
            assert_eq!(limited(&found), expected(ambient), "{case}");
        }
        let mut manifest = device.manifest().clone();
        manifest.thermal.ambient.reference_temperature = exact(320.0);
        let device = valid(manifest);
        let model = LinearModel::new(&device, "a", &[]).unwrap();
        let response = model.response();
        assert_eq!(limited(&response.warnings), expected(320.0), "{case}");
    }
}

/// The values behind a heat capacity matter only over time.
#[test]
fn heat_capacities_outside_their_range() {
    fn lump(m: &mut Manifest) {
        let NodeBody::Lump {
            capacity: Some(capacity),
        } = &mut m.thermal.nodes[1].body
        else {
            panic!()
        };
        capacity.valid = Some([280.0, 310.0]);
    }
    fn part(m: &mut Manifest, density: bool) {
        let material = &mut m.materials[0];
        material.density = Some(exact(2700.0));
        material.specific_heat = Some(exact(900.0));
        let value = if density {
            &mut material.density
        } else {
            &mut material.specific_heat
        };
        value.as_mut().unwrap().valid = Some([280.0, 310.0]);
        m.thermal.nodes[1].body = NodeBody::Part {
            part: "long_bar".into(),
            weight: 1.0,
            length: 1.0,
        };
    }
    let cases: [fn(&mut Manifest); 3] = [lump, |m| part(m, true), |m| part(m, false)];
    for change in cases {
        let expected = [("second", 320.0, [280.0, 310.0])];
        let mut manifest = at_ambient(change).manifest().clone();
        manifest.thermal.ambient.reference_temperature = exact(320.0);
        let warm = valid(manifest);
        for (times, expected) in [(&[][..], &[][..]), (&[1.0], &expected)] {
            let model = LinearModel::new(&warm, "a", times).unwrap();
            assert_eq!(limited(&model.response().warnings), expected);
        }

        // Settled temperatures do not depend on it.
        let device = at_ambient(change);
        let model = LinearModel::new(&device, "a", &[1.0]).unwrap();
        let now = loads(320.0, &[0.0]);
        assert_eq!(limited(&model.predict(&now).unwrap().warnings), []);
        let error = model.linearisation_error(&now).unwrap();
        assert_eq!(limited(&error.warnings), []);

        let network = ThermalNetwork::new(&device);
        let run = |initial: f64, ambient: f64| {
            let history = [LoadPoint {
                time: 0.0,
                loads: loads(ambient, &[0.0]),
            }];
            let found = network.transient(&[initial; 2], &history, &[1e7]).unwrap();
            found.warnings
        };
        // At the start, and at the end.
        assert_eq!(limited(&run(320.0, 300.0)), expected);
        assert_eq!(limited(&run(300.0, 320.0)), expected);
    }
}

/// A prediction reports the limits of the air data and of the values of couplings, like the full model.
#[test]
fn predictions_check_the_air_and_the_couplings() {
    let film = |height| Film::Natural {
        height,
        factor: exact(1.0),
    };
    let device = |height| {
        let mut wall = surface("wall", 0.5, film(height), 0.9);
        let Coupling::Surface { emissivity, .. } = &mut wall else {
            panic!()
        };
        emissivity.valid = Some([250.0, 380.0]);
        valid(with_bar(&device(vec![lump("wall")], vec![wall], 0.0, None)))
    };
    let kinds = |height: f64, ambient: f64, power: f64| {
        let device = device(height);
        let model = LinearModel::new(&device, "a", &[]).unwrap();
        let now = loads(ambient, &[power]);
        let predicted = model.predict(&now).unwrap().warnings;
        let full = model.linearisation_error(&now).unwrap().warnings;
        let kinds = |warnings: &[Warning]| {
            let kinds = warnings.iter().map(|warning| match warning {
                Warning::UnusualAir { .. } => "air",
                Warning::TurbulentAir { .. } => "turbulent",
                Warning::OutsideValidity { quantity, .. } => *quantity,
                other => panic!("{other}"),
            });
            kinds.collect::<Vec<_>>()
        };
        assert_eq!(kinds(&predicted), kinds(&full));
        kinds(&predicted)
    };
    assert_eq!(kinds(0.1, 300.0, 1.0), [""; 0]);
    assert_eq!(kinds(0.1, 390.0, 1.0), ["emissivity"]);
    assert_eq!(kinds(0.1, 430.0, 0.0), ["emissivity", "air"]);
    assert_eq!(kinds(0.1, 160.0, 0.0), ["emissivity", "air"]);
    assert_eq!(kinds(1.5, 296.15, 40.0), ["turbulent"]);
}

/// The network gives the same numbers whatever a joint says, and names it, also in a warm-up. Without mechanics nothing moves, and there
/// is nothing to say.
#[test]
fn a_joint_that_gives_way_is_named() {
    let text = include_str!("../../../examples/stereo-rig.json");
    let mut manifest = Device::from_json(text).unwrap().into_manifest();
    manifest.version = 4;
    for coupling in &mut manifest.thermal.couplings {
        if let Coupling::Contact { holds, .. } = coupling {
            *holds = Some(Hold::Sliding {});
        }
        // Both kinds of a joint.
        if let Coupling::Contact {
            id,
            a,
            b,
            coefficient,
            holds,
            ..
        } = coupling
            && id == "mount_right"
        {
            *coupling = Coupling::Conductance {
                id: id.clone(),
                a: a.clone(),
                b: b.clone(),
                conductance: coefficient.clone(),
                holds: holds.take(),
            };
        }
    }
    let sliding = Device::new(manifest.clone()).unwrap();
    let mut without = manifest.clone();
    for coupling in &mut without.thermal.couplings {
        if let Coupling::Contact { holds, .. } | Coupling::Conductance { holds, .. } = coupling {
            *holds = None;
        }
    }
    let bonded = Device::new(without).unwrap();
    let ignored = |warnings: &[Warning]| {
        let named = warnings.iter().filter_map(|warning| match warning {
            Warning::HoldNotUsed { coupling } => Some(coupling.clone()),
            _ => None,
        });
        named.collect::<Vec<_>>()
    };
    let now = loads(303.15, &[4.0, 1.0, 1.0]);
    let of = |device: &Device| {
        let model = LinearModel::new(device, "rig", &[]).unwrap();
        let predicted = model.predict(&now).unwrap();
        let later = LoadPoint {
            time: 60.0,
            loads: now.clone(),
        };
        let over_time = model.full_over_time(&[later], &[600.0]).unwrap();
        (model.response().clone(), predicted, over_time)
    };
    let (of_bonded, predicted_bonded, later_bonded) = of(&bonded);
    let (of_sliding, predicted_sliding, later_sliding) = of(&sliding);
    assert_eq!(of_bonded.steady, of_sliding.steady);
    assert_eq!(predicted_bonded.motions, predicted_sliding.motions);
    assert_eq!(later_bonded.motions, later_sliding.motions);
    let both = ["mount_left", "mount_right"];
    assert_eq!(ignored(&of_sliding.warnings), both);
    assert_eq!(ignored(&predicted_sliding.warnings), both);
    assert_eq!(ignored(&later_sliding.warnings), both);
    assert!(ignored(&of_bonded.warnings).is_empty());

    (manifest.mechanics, manifest.cameras) = (None, Vec::new());
    let device = Device::new(manifest).unwrap();
    let state = ThermalNetwork::new(&device).steady(&now).unwrap();
    assert!(ignored(&state.warnings).is_empty());
}

#[test]
fn the_response_names_its_parts_and_assumptions() {
    let device = example();
    let model = LinearModel::new(&device, "lens_left", &[]).unwrap();
    let response = model.response();
    let thermal = &device.manifest().thermal;
    assert_eq!(response.load_ids.len(), 1 + thermal.sources.len());
    assert_eq!(response.node_ids.len(), thermal.nodes.len());
    assert_eq!(response.frame_ids[3], "lens_left");
    assert_eq!(response.released_joints, [""; 0]);
    assert!(
        !response.warnings.is_empty(),
        "the bar is too long for one node"
    );
    // Over time, a part without a node is reported.
    let mut lonely = radiator(1.0).0.manifest().clone();
    lonely.materials[0].density = Some(exact(2700.0));
    lonely.materials[0].specific_heat = Some(exact(900.0));
    let device = valid(lonely);
    let over_time = LinearModel::new(&device, "a", &[1.0]).unwrap();
    let is_part = |warning: &Warning| matches!(warning, Warning::PartWithoutNode { .. });
    assert!(
        over_time.response().warnings.iter().any(is_part),
        "{:?}",
        over_time.response().warnings
    );
    let motions = &response.steady.motions;
    assert_eq!(motions.rows(18, 6).amax(), 0.0, "the datum does not move");

    // A second bar beside the first, connected by a slot.
    let mut manifest = with_bar(&radiator(1.0).0);
    let mut parallel = manifest.parts[0].clone();
    parallel.id = "other_bar".into();
    manifest.parts.truncate(1);
    manifest.materials.truncate(1);
    manifest.parts.push(parallel);
    let mechanics = manifest.mechanics.as_mut().unwrap();
    for id in ["c", "d"] {
        mechanics.frames.push(Frame {
            id: id.into(),
            part: "other_bar".into(),
        });
    }
    let mut link = mechanics.links[0].clone();
    (link.id, link.a, link.b) = ("cd".into(), "c".into(), "d".into());
    mechanics.links.push(link);
    for (id, a, b, released) in [("bolt", "a", "c", false), ("slot", "b", "d", true)] {
        mechanics.joints.push(Joint {
            id: id.into(),
            a: a.into(),
            b: b.into(),
            released,
        });
    }
    let device = valid(manifest);
    let model = LinearModel::new(&device, "a", &[]).unwrap();
    let response = model.response();
    assert_eq!(response.released_joints, ["slot"]);
}

#[test]
fn impossible_inputs_are_refused() {
    let (device, _) = radiator(1.0);
    for time in [-1.0, f64::NAN, f64::INFINITY] {
        let error = LinearModel::new(&device, "a", &[1.0, time]).unwrap_err();
        assert!(
            matches!(error, ResponseError::InvalidTime { .. }),
            "{error}"
        );
    }
    let error = LinearModel::new(&device, "nowhere", &[]).unwrap_err();
    assert!(matches!(error, ResponseError::Mechanical(_)), "{error}");
    let model = LinearModel::new(&device, "a", &[]).unwrap();
    assert_eq!(
        model.predict(&loads(AMBIENT, &[])).unwrap_err(),
        ResponseError::Thermal(ThermalError::WrongNumberOfPowers {
            found: 0,
            expected: 1
        })
    );
    // In °C.
    let error = model.predict(&loads(23.0, &[1.0])).unwrap_err();
    assert_eq!(
        error,
        ResponseError::Thermal(ThermalError::InvalidAmbient { value: 23.0 })
    );
    for (power, expected) in [(-1e6, "a cooler"), (1e308, "too much")] {
        let error = model.predict(&loads(AMBIENT, &[power])).unwrap_err();
        assert!(
            matches!(error, ResponseError::Impossible { .. }),
            "{expected}: {error}"
        );
    }

    // The temperature stays finite, the motion does not.
    let mut long = radiator(0.0).0.manifest().clone();
    long.thermal.couplings = vec![conductance("body", "ambient", 1.0)];
    long.mechanics.as_mut().unwrap().links[0]
        .a_se3_b
        .translation = [1e30, 0.0, 0.0];
    let device = valid(long);
    let model = LinearModel::new(&device, "a", &[]).unwrap();
    let error = model.predict(&loads(AMBIENT, &[1e290])).unwrap_err();
    assert!(
        matches!(&error, ResponseError::InfiniteMotion { frame } if frame == "b"),
        "{error}"
    );

    // Only the response over time needs heat capacities.
    let couplings = vec![conductance("body", "ambient", 0.1)];
    let device = common::device(vec![lump("body")], couplings, 1.0, None);
    let device = valid(with_bar(&device));
    assert!(LinearModel::new(&device, "a", &[]).is_ok());
    let error = LinearModel::new(&device, "a", &[1.0]).unwrap_err();
    assert!(
        matches!(
            error,
            ResponseError::Thermal(ThermalError::NoCapacity { .. })
        ),
        "{error}"
    );
}

/// The fields of a response are public, so they may not fit together. That is an error and no panic.
#[test]
fn a_response_that_does_not_fit_together() {
    let device = Device::from_json(include_str!("../../../examples/stereo-rig.json")).unwrap();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let loads = Loads::reference(&device);
    let good = model.response();
    assert_eq!(
        good.predict(&loads).unwrap().temperatures,
        good.reference_temperatures
    );
    type Change = fn(&mut ThermalResponse);
    let changes: [(Change, &str); 5] = [
        (|r| r.load_ids.clear(), "reference powers"),
        (
            |r| r.reference_loads.source_powers.truncate(1),
            "reference powers",
        ),
        (
            |r| r.reference_temperatures.clear(),
            "reference temperatures",
        ),
        (
            |r| r.steady.temperatures = r.steady.temperatures.clone().remove_column(0),
            "temperatures",
        ),
        (
            |r| r.steady.motions = r.steady.motions.clone().remove_row(0),
            "motions",
        ),
    ];
    for (change, expected) in changes {
        let mut response = good.clone();
        change(&mut response);
        let error = response.predict(&loads).unwrap_err();
        assert_eq!(error, ResponseError::WrongSize { what: expected });
    }
}
