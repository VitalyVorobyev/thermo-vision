//! Temperatures over time against closed forms (evidence A).

use nalgebra::{DMatrix, DVector};
use thermo_vision_device::{Coupling, Device, Film};
use thermo_vision_graph::{LoadPoint, Loads, ThermalError, ThermalNetwork, Transient, Warning};

mod common;
use common::*;

/// Largest error in kelvin after a change of the temperature by `change`.
///
/// A step of length `h` in a warm-up with the time constant `τ` has the error `0.0404 change (h/τ)³ exp(−t/τ)`,
/// and the solver aims at `0.9³ ε` with `ε = 1e-5 K`. Older errors decay with `τ` as well. The integral over all
/// steps is at most `0.47 ε (0.0404 change / ε)^(1/3)`, reached after 1.65 `τ`. Half of it is added for
/// several time constants, and for radiation, where `τ` changes.
fn allowed(change: f64) -> f64 {
    let step = 1e-5;
    1.5 * 0.47 * step * (0.0404 * change / step).cbrt()
}

fn at(time: f64, ambient_temperature: f64, power: f64) -> LoadPoint {
    LoadPoint {
        time,
        loads: Loads {
            ambient_temperature,
            source_powers: vec![power],
        },
    }
}

fn run(
    device: &Device,
    initial: &[f64],
    history: &[LoadPoint],
    times: &[f64],
) -> Result<Transient, ThermalError> {
    ThermalNetwork::new(device).transient(initial, history, times)
}

/// Rises above `AMBIENT` of a device that starts at this temperature.
fn rises(device: &Device, history: &[LoadPoint], times: &[f64]) -> Vec<Vec<f64>> {
    let initial = vec![AMBIENT; device.manifest().thermal.nodes.len()];
    let result = run(device, &initial, history, times).expect("the device can be computed");
    assert_eq!(result.temperatures.len(), times.len());
    let above = |node: Vec<f64>| node.into_iter().map(|t| t - AMBIENT).collect();
    result.temperatures.into_iter().map(above).collect()
}

/// 81 J/K and 10 K/W, time constant 810 s.
fn body() -> Device {
    let couplings = vec![conductance("body", "ambient", 0.1)];
    device(vec![heavy("body", 81.0)], couplings, 2.5, None)
}

#[track_caller]
fn assert_all(found: &[Vec<f64>], expected: impl Iterator<Item = Vec<f64>>, tolerance: f64) {
    let mut worst = 0.0_f64;
    for (found, expected) in found.iter().zip(expected) {
        assert_eq!(found.len(), expected.len());
        for (found, expected) in found.iter().zip(expected) {
            worst = worst.max((found - expected).abs());
        }
    }
    eprintln!("largest error {worst:.2e} K");
    assert!(worst < tolerance, "{worst:e} K");
}

/// `P R (1 − exp(−t / τ))`: 13.0810 K after 600 s.
#[test]
fn one_body_warms_up() {
    let times = [0.0, 1.0, 60.0, 600.0, 2426.0, 1e5];
    let found = rises(&body(), &[at(0.0, AMBIENT, 2.5)], &times);
    assert!((found[3][0] - 13.0810).abs() < allowed(25.0));
    let exact = times.iter().map(|t| vec![25.0 * -(-t / 810.0).exp_m1()]);
    assert_all(&found, exact, allowed(25.0));
}

/// Two bodies with the time constants 1017 s and 63 s. The amplitudes come from the eigenvectors by hand.
#[test]
fn two_bodies_warm_up() {
    let nodes = vec![heavy("first", 20.0), heavy("second", 80.0)];
    let couplings = vec![
        conductance("first", "second", 0.25),
        conductance("second", "ambient", 0.1),
    ];
    let times = [60.0, 300.0, 900.0, 3600.0];
    let found = rises(
        &device(nodes, couplings, 2.5, None),
        &[at(0.0, AMBIENT, 2.5)],
        &times,
    );
    let printed = [
        [5.391_455, 0.513_275],
        [13.412_883, 5.172_470],
        [23.061_435, 14.000_491],
        [34.160_459, 24.226_495],
    ];
    assert_all(
        &found,
        printed.iter().map(|row| row.to_vec()),
        allowed(35.0),
    );
}

/// While the ambient temperature rises at a constant rate, a body follows with a delay of its time constant.
#[test]
fn a_body_lags_behind_a_ramp_of_the_ambient() {
    let (rate, tau, end) = (0.01, 810.0, 2000.0);
    let history = [at(0.0, AMBIENT, 0.0), at(end, AMBIENT + rate * end, 0.0)];
    let ramp = |t: f64| rate * (t + tau * (-t / tau).exp_m1());
    let times = [100.0, 1000.0, 2000.0, 3000.0, 20_000.0];
    let found = rises(&body(), &history, &times);
    let exact = times.iter().map(|&t| {
        let after = (t - end).max(0.0);
        // After the ramp, its effect ends: subtract a ramp that starts later.
        vec![ramp(t) - if after > 0.0 { ramp(after) } else { 0.0 }]
    });
    assert_all(&found, exact, allowed(20.0));
}

/// A pulse is the difference of two warm-ups. The history begins at a negative time.
#[test]
fn power_is_switched_on_and_off() {
    let history = [
        at(-500.0, AMBIENT, 0.0),
        at(0.0, AMBIENT, 0.0),
        at(0.0, AMBIENT, 4.0),
        at(700.0, AMBIENT, 4.0),
        at(700.0, AMBIENT, 0.0),
    ];
    let warm = |t: f64| 40.0 * -(-t.max(0.0) / 810.0).exp_m1();
    let times = [
        -500.0, -1.0, 0.0, 350.0, 700.0, 700.0, 701.0, 1500.0, 5000.0,
    ];
    let found = rises(&body(), &history, &times);
    let exact = times.iter().map(|&t| vec![warm(t) - warm(t - 700.0)]);
    assert_all(&found, exact, allowed(40.0));
}

/// Cooling by radiation alone. Separation of `C dT/dt = −ε σ A (T⁴ − T_a⁴)` and partial fractions give the
/// time for a temperature.
#[test]
fn a_body_that_only_radiates_cools_down() {
    let (area, capacity, emissivity, start) = (0.01, 50.0, 0.8, 500.0);
    // The smallest film coefficient that a manifest accepts.
    let couplings = vec![surface("body", area, given(1e-30), emissivity)];
    let device = device(vec![heavy("body", capacity)], couplings, 0.0, None);
    let integral = |t: f64| ((t + AMBIENT) / (t - AMBIENT)).ln() + 2.0 * (t / AMBIENT).atan();
    let scale = capacity / (4.0 * emissivity * 5.670_374_419e-8 * area * AMBIENT.powi(3));
    let targets = [480.0, 400.0, 330.0, 300.0];
    let times = targets.map(|t| scale * (integral(t) - integral(start)));
    let found = run(&device, &[start], &[at(0.0, AMBIENT, 0.0)], &times).unwrap();
    assert_all(
        &found.temperatures,
        targets.iter().map(|&t| vec![t]),
        allowed(204.0),
    );
}

/// The exact solution of a linear network from its modes, for heat in the first node from time zero.
fn modes(capacities: &[f64], conductances: &DMatrix<f64>, power: f64, time: f64) -> Vec<f64> {
    let n = capacities.len();
    let root = DVector::from_iterator(n, capacities.iter().map(|c| c.sqrt()));
    let scaled = DMatrix::from_fn(n, n, |i, j| conductances[(i, j)] / (root[i] * root[j]));
    let eigen = scaled.symmetric_eigen();
    let mut heat = DVector::zeros(n);
    heat[0] = power / root[0];
    let amplitudes = eigen.eigenvectors.transpose() * heat;
    let now = amplitudes.zip_map(&eigen.eigenvalues, |a, rate| {
        a * -(-rate * time).exp_m1() / rate
    });
    (eigen.eigenvectors * now)
        .component_div(&root)
        .as_slice()
        .to_vec()
}

/// A chain of ten bodies with time constants from 0.02 s to 1 h, and a cross link.
#[test]
fn a_stiff_network_follows_its_modes() {
    let capacities: [f64; 10] = [0.02, 500.0, 1.0, 30.0, 0.05, 200.0, 5.0, 80.0, 0.3, 900.0];
    let n = capacities.len();
    let mut links: Vec<(usize, usize, f64)> =
        (1..n).map(|i| (i - 1, i, [1.0, 0.3, 4.0][i % 3])).collect();
    links.push((1, 7, 0.6));
    let mut couplings = Vec::new();
    let mut matrix = DMatrix::zeros(n, n);
    for &(i, j, g) in &links {
        couplings.push(conductance(&format!("n{i}"), &format!("n{j}"), g));
        matrix[(i, i)] += g;
        matrix[(j, j)] += g;
        matrix[(i, j)] -= g;
        matrix[(j, i)] -= g;
    }
    couplings.push(conductance(&format!("n{}", n - 1), "ambient", 0.4));
    matrix[(n - 1, n - 1)] += 0.4;
    let root = DVector::from_iterator(n, capacities.iter().map(|c| c.sqrt()));
    let rates = DMatrix::from_fn(n, n, |i, j| matrix[(i, j)] / (root[i] * root[j]))
        .symmetric_eigen()
        .eigenvalues;
    assert!(rates.max() / rates.min() > 1e4, "{rates}");

    let nodes = capacities
        .iter()
        .enumerate()
        .map(|(i, &c)| heavy(&format!("n{i}"), c))
        .collect();
    let device = device(nodes, couplings, 2.0, None);
    let times = [0.01, 0.1, 1.0, 30.0, 600.0, 7200.0, 1e6];
    let found = rises(&device, &[at(0.0, AMBIENT, 2.0)], &times);
    let exact = times.iter().map(|&t| modes(&capacities, &matrix, 2.0, t));
    assert_all(&found, exact, allowed(50.0));
}

/// With convection and radiation, the end is the steady state of the other solver, from above and below.
#[test]
fn long_times_reach_the_steady_state() {
    let device = Device::from_json(include_str!("../../../examples/stereo-rig.json")).unwrap();
    let loads = Loads::reference(&device);
    let steady = ThermalNetwork::new(&device).steady(&loads).unwrap();
    let history = [LoadPoint { time: 0.0, loads }];
    for initial in [280.0, 340.0] {
        let initial = vec![initial; steady.temperatures.len()];
        let found = run(&device, &initial, &history, &[1e6]).unwrap();
        for (found, expected) in found.temperatures[0].iter().zip(&steady.temperatures) {
            assert!((found - expected).abs() < 1e-8, "{found} {expected}");
        }
    }
}

/// The table in the book's chapter on heat transfer. Not evidence: the numbers come from this code.
#[test]
fn the_warm_up_as_printed_in_the_book() {
    let device = Device::from_json(include_str!("../../../examples/stereo-rig.json")).unwrap();
    let history = [LoadPoint {
        time: 0.0,
        loads: Loads::reference(&device),
    }];
    let printed = [
        (1.0, 2.3, 0.8, 1.5),
        (5.0, 7.0, 3.9, 3.0),
        (20.0, 13.4, 11.0, 2.4),
        (60.0, 17.5, 15.7, 1.8),
        (600.0, 17.9, 16.2, 1.7),
    ];
    let found = rises(&device, &history, &printed.map(|row| 60.0 * row.0));
    for (found, (_, camera, bar, difference)) in found.iter().zip(printed) {
        for (found, printed) in [
            (found[4], camera),
            (found[0], bar),
            (found[4] - found[0], difference),
        ] {
            assert!((found - printed).abs() <= 0.05, "{found} against {printed}");
        }
    }
}

/// More outputs do not change the temperatures by more than the error.
#[test]
fn outputs_do_not_disturb_the_course() {
    let device = Device::from_json(include_str!("../../../examples/stereo-rig.json")).unwrap();
    let history = [LoadPoint {
        time: 0.0,
        loads: Loads::reference(&device),
    }];
    let few = rises(&device, &history, &[3000.0]);
    let times: Vec<f64> = (1..=1000).map(|i| f64::from(i) * 3.0).collect();
    let many = rises(&device, &history, &times);
    assert_all(&few, many.into_iter().skip(999), allowed(40.0));
}

/// The warnings also cover times between the outputs, and name the worst value.
#[test]
fn a_short_overload_is_reported() {
    let film = Film::Natural {
        height: 0.03,
        factor: exact(1.0),
    };
    let couplings = vec![surface("body", 0.01, film, 0.9)];
    let device = device(vec![heavy("body", 10.0)], couplings, 0.0, None);
    let history = [
        at(0.0, AMBIENT, 100.0),
        at(60.0, AMBIENT, 100.0),
        at(60.0, AMBIENT, 0.0),
    ];
    let hottest = run(&device, &[AMBIENT], &history, &[60.0])
        .unwrap()
        .temperatures[0][0];
    let found = run(&device, &[AMBIENT], &history, &[1e5]).unwrap();
    assert!((found.temperatures[0][0] - AMBIENT).abs() < 1e-3);
    let [Warning::UnusualAir { temperature, .. }] = found.warnings[..] else {
        panic!("{:?}", found.warnings)
    };
    assert!((temperature - 0.5 * (hottest + AMBIENT)).abs() < allowed(hottest - AMBIENT));
}

/// The loads that count are those that last: before and after a sudden change, but not one that has no duration.
#[test]
fn warnings_follow_sudden_changes() {
    let device = |capacity: f64, height: f64| {
        let film = Film::Natural {
            height,
            factor: exact(1.0),
        };
        let couplings = vec![surface("body", 0.01, film, 0.9)];
        device(vec![heavy("body", capacity)], couplings, 0.0, None)
    };
    let warnings = |device: &Device, start: f64, history: &[LoadPoint]| {
        run(device, &[start], history, &[1e5]).unwrap().warnings
    };

    // A wall whose air is turbulent only at the first moment after the change.
    let wall = device(81.0, 0.712);
    let sudden = [at(0.0, 340.0, 0.0), at(0.0, 300.0, 0.0)];
    let found = warnings(&wall, 340.0, &sudden);
    assert!(
        matches!(found[..], [Warning::TurbulentAir { .. }]),
        "{found:?}"
    );
    assert_eq!(found, warnings(&wall, 340.0, &sudden[1..]));
    let later = [
        at(0.0, 340.0, 0.0),
        at(50.0, 340.0, 0.0),
        at(50.0, 300.0, 0.0),
    ];
    assert_eq!(found, warnings(&wall, 340.0, &later));

    let body = device(81.0, 0.03);
    let no_duration = [at(0.0, 900.0, 0.0), at(0.0, 300.0, 0.0)];
    assert_eq!(warnings(&body, 300.0, &no_duration), []);

    // Hot or cold at the start only. The mean of 700 or 100 K and 296.15 K.
    for (start, expected) in [(700.0, 498.075), (100.0, 198.075)] {
        let found = warnings(&body, start, &[at(0.0, AMBIENT, 0.0)]);
        let [Warning::UnusualAir { temperature, .. }] = found[..] else {
            panic!("{found:?}")
        };
        assert_close(temperature, expected, 1e-12);
    }
}

/// Two values of one coupling have a warning each, with the temperature that is furthest outside.
#[test]
fn every_value_has_its_own_warning() {
    let couplings = vec![surface("body", 0.01, given(10.0), 0.9)];
    let device = device(vec![heavy("body", 81.0)], couplings, 0.0, None);
    let mut manifest = device.manifest().clone();
    let Coupling::Surface {
        film: Film::Given { coefficient },
        emissivity,
        ..
    } = &mut manifest.thermal.couplings[0]
    else {
        panic!()
    };
    coefficient.valid = Some([290.0, 400.0]);
    emissivity.valid = Some([280.0, 400.0]);
    let device = Device::new(manifest).unwrap();
    let found = run(&device, &[250.0], &[at(0.0, AMBIENT, 0.0)], &[1e5]).unwrap();
    let mut names = Vec::new();
    for warning in &found.warnings {
        let Warning::OutsideValidity {
            quantity,
            temperature,
            ..
        } = warning
        else {
            panic!("{warning}")
        };
        assert_close(*temperature, 250.0, 1e-12);
        names.push(*quantity);
    }
    assert_eq!(names, ["emissivity", "film coefficient"]);
}

/// Whether the computation succeeds does not depend on the outputs, however fast a node is.
#[test]
fn one_late_output_is_enough() {
    for capacity in [1e-3, 1e-9, 1e-15] {
        let nodes = vec![heavy("small", capacity), heavy("body", 50.0)];
        let couplings = vec![
            conductance("small", "body", 1.0),
            conductance("body", "ambient", 0.1),
        ];
        let device = device(nodes, couplings, 1.0, None);
        for times in [&[1e6][..], &[3e8], &[1.0, 1e6]] {
            let found = rises(&device, &[at(0.0, AMBIENT, 1.0)], times);
            let [small, body] = found[times.len() - 1][..] else {
                panic!()
            };
            assert_close(small, 11.0, 1e-6);
            assert_close(body, 10.0, 1e-6);
        }
    }

    // Two bodies that are almost one: refused, as in the steady state.
    let nodes = vec![heavy("first", 100.0), heavy("second", 100.0)];
    let couplings = vec![
        conductance("first", "second", 1e6),
        conductance("second", "ambient", 0.05),
    ];
    let device = device(nodes, couplings, 1.0, None);
    for times in [&[1.0][..], &[1e5]] {
        let error = run(&device, &[AMBIENT; 2], &[at(0.0, AMBIENT, 1.0)], times).unwrap_err();
        assert!(
            matches!(error, ThermalError::TooDifferentConductances { .. }),
            "{error}"
        );
    }
}

/// A part without a node, and one without the data for a heat capacity.
#[test]
fn missing_heat_capacities() {
    let bar = Some((167.0, [0.1, 0.02, 0.02]));
    let couplings = || vec![conductance("body", "ambient", 0.1)];
    let history = [at(0.0, AMBIENT, 1.0)];
    let without = device(vec![heavy("body", 81.0)], couplings(), 1.0, bar);
    let mut manifest = without.manifest().clone();
    let found = run(&without, &[AMBIENT], &history, &[1.0])
        .unwrap()
        .warnings;
    let expected = |capacity| {
        vec![Warning::PartWithoutNode {
            part: "bar".into(),
            capacity,
        }]
    };
    assert_eq!(found, expected(None));
    manifest.materials[0].density = Some(exact(2700.0));
    manifest.materials[0].specific_heat = Some(exact(1000.0));
    let with_data = Device::new(manifest).unwrap();
    let found = run(&with_data, &[AMBIENT], &history, &[1.0])
        .unwrap()
        .warnings;
    let [
        Warning::PartWithoutNode {
            capacity: Some(capacity),
            ..
        },
    ] = found[..]
    else {
        panic!("{found:?}")
    };
    // 2700 × 1000 × 4e-5 m³.
    assert_close(capacity, 108.0, 1e-12);

    let lumps = device(vec![lump("body")], couplings(), 1.0, None);
    let nodes = vec![region("body", 1.0, 0.1)];
    let regions = device(nodes, couplings(), 1.0, bar);
    for (device, reason) in [(lumps, "lump"), (regions, "material `metal`")] {
        match run(&device, &[AMBIENT], &history, &[1.0]) {
            Err(ThermalError::NoCapacity { node, missing }) => {
                assert_eq!(node, "body");
                assert!(missing.contains(reason), "{missing}");
            }
            other => panic!("{other:?}"),
        }
    }
}

/// Two halves of a bar share its heat capacity by weight.
#[test]
fn a_part_divides_its_heat_capacity() {
    let nodes = vec![region("small", 1.0, 0.1), region("large", 3.0, 0.1)];
    let couplings = vec![
        conductance("small", "ambient", 1e-6),
        conductance("large", "ambient", 1e-6),
    ];
    let device = device(nodes, couplings, 1.0, Some((167.0, [0.1, 0.02, 0.02])));
    let mut manifest = device.manifest().clone();
    manifest.materials[0].density = Some(exact(2700.0));
    manifest.materials[0].specific_heat = Some(exact(1000.0));
    let mut second = manifest.thermal.sources[0].clone();
    second.id = "second".into();
    second.node = "large".into();
    manifest.thermal.sources.push(second);
    let device = Device::new(manifest).unwrap();
    let history = [LoadPoint {
        time: 0.0,
        loads: Loads {
            ambient_temperature: AMBIENT,
            source_powers: vec![1.0, 1.0],
        },
    }];
    // Almost no heat is lost: 27 and 81 J/K.
    let found = rises(&device, &history, &[27.0]);
    assert!((found[0][0] - 1.0).abs() < allowed(1.0), "{found:?}");
    assert!((found[0][1] - 1.0 / 3.0).abs() < allowed(1.0), "{found:?}");
}

#[test]
fn impossible_inputs_are_refused() {
    let device = body();
    let history = [at(0.0, AMBIENT, 1.0), at(10.0, AMBIENT, 1.0)];
    let refuse = |initial: &[f64], history: &[LoadPoint], times: &[f64]| {
        run(&device, initial, history, times).unwrap_err()
    };
    assert_eq!(refuse(&[AMBIENT], &[], &[1.0]), ThermalError::NoLoads);
    for times in [&[-1.0][..], &[2.0, 1.0], &[f64::NAN], &[f64::INFINITY]] {
        let error = refuse(&[AMBIENT], &history, times);
        assert!(matches!(error, ThermalError::InvalidTime { .. }), "{error}");
    }
    // Both times are finite, the time between them is not.
    assert_eq!(
        refuse(&[AMBIENT], &[at(-1e308, AMBIENT, 1.0)], &[1e308]),
        ThermalError::InvalidTime { time: 1e308 }
    );
    let mut swapped = history.clone();
    swapped.swap(0, 1);
    assert_eq!(
        refuse(&[AMBIENT], &swapped, &[20.0]),
        ThermalError::InvalidTime { time: 0.0 }
    );
    assert_eq!(
        refuse(&[AMBIENT; 2], &history, &[1.0]),
        ThermalError::WrongNumberOfTemperatures {
            found: 2,
            expected: 1
        }
    );
    for value in [22.5, f64::NAN] {
        let error = refuse(&[value], &history, &[1.0]);
        assert!(
            matches!(error, ThermalError::InvalidInitial { .. }),
            "{error}"
        );
    }
    // Every point is checked, also one after the last output.
    let celsius = [at(0.0, AMBIENT, 1.0), at(10.0, 22.5, 1.0)];
    assert_eq!(
        refuse(&[AMBIENT], &celsius, &[1.0]),
        ThermalError::InvalidAmbient { value: 22.5 }
    );
}

/// 100 W out of a body that can take in 30 W at most: `100 t − ...` reaches absolute zero.
#[test]
fn a_cooler_that_is_too_strong_ends_the_computation() {
    let couplings = vec![conductance("body", "ambient", 0.1)];
    let device = device(vec![heavy("body", 100.0)], couplings, 0.0, None);
    let history = [at(0.0, AMBIENT, -100.0)];
    // −1000 (1 − exp(−t / 1000 s)) = −296.15.
    let end = -1000.0 * (1.0_f64 - 0.296_15).ln();
    match run(&device, &[AMBIENT], &history, &[1e4]) {
        Err(ThermalError::NoTransient { time }) => assert!((time - end).abs() < 1e-3, "{time}"),
        other => panic!("{other:?}"),
    }
    assert!(run(&device, &[AMBIENT], &history, &[0.99 * end]).is_ok());
}
