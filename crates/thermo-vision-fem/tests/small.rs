//! The small model against closed forms and against the whole mesh. The whole mesh is a part of this library too, so agreement with it is a cross-check and no evidence.

mod common;

use common::pocket::pocket;
use common::row::{
    BOTH, DENSITY, HEAT, ONE_TEMPERATURE, WIDTH, area_of, body, many_walls, row, skin, stored_by,
};
use common::*;
use serde_json::json;
use thermo_fem::mesh::Mesh;
use thermo_vision_device::{Device, Manifest};
use thermo_vision_fem::{
    Estimate, FemError, MeshMap, MeshedDevice, MeshedModel, SmallModel, SmallOptions,
};
use thermo_vision_graph::{LoadPoint, Loads};

/// The datum is the frame `rig`.
fn small(case: &(Device, MeshMap, Mesh), options: SmallOptions) -> SmallModel {
    let meshed = MeshedDevice::new(&case.0, &case.1, &case.2).expect("the device is good");
    let model = MeshedModel::new(&meshed, "rig").expect("the device is good");
    SmallModel::new(&model, options).expect("the device is good")
}

fn point(time: f64, ambient_temperature: f64, powers: &[f64]) -> LoadPoint {
    let source_powers = powers.to_vec();
    LoadPoint {
        time,
        loads: Loads {
            ambient_temperature,
            source_powers,
        },
    }
}

fn largest(one: &[f64], other: &[f64]) -> f64 {
    assert_eq!(one.len(), other.len());
    let pairs = one.iter().zip(other);
    pairs.map(|(a, b)| (a - b).abs()).fold(0.0, f64::max)
}

/// Evidence A: a block that conducts very well has one temperature. Its heater grows steadily for 1000 s and then stays, and the room jumps at 2000 s. With the
/// time constant `τ = C / (h A)` each part has a closed form: `r (t − τ + τ e^(−t/τ))` for a line with the slope `r`, and an exponential after a jump.
#[test]
fn one_body_over_time() {
    let (coefficient, power, warmer) = (12.0, 1.5, 10.0);
    let bodies = [body(
        0.03,
        0.0,
        vec![skin("top", None, given(coefficient), 0.0)],
    )];
    let conductance = coefficient * area_of(&bodies[0], "top");
    let constant = stored_by(&bodies[0]) / conductance;
    let case = row(&bodies, &[], [1, 1]);
    let small = small(&case, SmallOptions::default());
    let history = [
        point(0.0, ROOM, &[0.0]),
        point(1000.0, ROOM, &[power]),
        point(2000.0, ROOM, &[power]),
        point(2000.0, ROOM + warmer, &[power]),
    ];
    let times = [0.0, 10.0, 400.0, 1000.0, 1500.0, 2000.0, 2100.0, 9000.0];
    let found = small.over_time(&case.0, &history[3].loads, &history, &times);
    let Estimate { best, rough } = found.unwrap();

    let slope = power / conductance / 1000.0;
    let line = |time: f64| {
        let time = time.max(0.0);
        slope * (time - constant * (1.0 - (-time / constant).exp()))
    };
    let jump = |time: f64| warmer * (1.0 - (-time.max(0.0) / constant).exp());
    let mut worst = [0.0_f64; 2];
    for (at, time) in times.iter().enumerate() {
        // A line that ends is a line minus one that begins there.
        let expected = ROOM + line(*time) - line(time - 1000.0) + jump(time - 2000.0);
        let off = [&best, &rough].map(|model| (model.2.temperatures[at][0] - expected).abs());
        println!("{time} s: {expected:.4} K, off by {off:?}");
        // Some tens of steps, each with an error of at most 1e-4 K and 1e-3 K.
        assert!(off[0] < 1e-3 && off[1] < 1e-2);
        worst = [0, 1].map(|model| worst[model].max(off[model]));
    }
    // Only the steps in time differ here, so the estimate of the error needs larger ones in the rougher model.
    assert!(worst[1] > 2.0 * worst[0], "{worst:?}");
    let settled = ROOM + warmer + power / conductance;
    // The node is the whole block, which is `q L / (3 k)` warmer than its surface: 2500 W/m² through 4 mm.
    let inside = power / (0.03 * WIDTH) * 0.004 / (3.0 * ONE_TEMPERATURE);
    let found = best.1.temperatures[0];
    assert!((found - settled - inside).abs() < 1e-7, "{found}");
}

/// Evidence A: one body in balance with radiation: `P = h A (T − T_room) + ε σ A (T⁴ − T_room⁴)`. And its response: one kelvin of the room and one watt share
/// the denominator `h + 4 ε σ T³`.
#[test]
fn one_body_with_radiation() {
    let (coefficient, emissivity, power) = (5.0, 0.8, 2.0);
    let skins = vec![skin("top", None, given(coefficient), emissivity)];
    let case = row(&[body(0.03, power, skins)], &[], [1, 1]);
    let small = small(&case, SmallOptions::default());
    let response = small.response(&case.0).unwrap().best;
    let hot = response.reference_temperatures[0];
    let area = 0.03 * WIDTH;
    let emissive = emissivity * common::row::SIGMA;
    let given_off = area * (coefficient * (hot - ROOM) + emissive * (hot.powi(4) - ROOM.powi(4)));
    println!("{hot:.2} K gives {given_off} W");
    // The solid has a gradient of 1e-5 K inside.
    assert!((given_off / power - 1.0).abs() < 1e-6);
    let slope = coefficient + 4.0 * emissive * hot.powi(3);
    let expected = [
        (coefficient + 4.0 * emissive * ROOM.powi(3)) / slope,
        1.0 / (area * slope),
    ];
    for (found, expected) in response.steady.temperatures.iter().zip(expected) {
        assert!((found / expected - 1.0).abs() < 1e-5, "{found} {expected}");
    }
}

/// Two boxes with cavities, in which every wall has natural convection and radiates, over a warm-up with loads that jump and loads that change steadily. Against
/// the whole mesh, whose own error is about 10 mK while the coefficients change.
#[test]
fn cavities_over_time() {
    for conductivity in [ONE_TEMPERATURE, 0.5] {
        let case = row(&many_walls(conductivity), &BOTH, [1, 1]);
        let meshed = MeshedDevice::new(&case.0, &case.1, &case.2).unwrap();
        let model = MeshedModel::new(&meshed, "rig").unwrap();
        let small = SmallModel::new(&model, SmallOptions::default()).unwrap();
        let history = [
            point(0.0, ROOM, &[0.0; 5]),
            point(0.0, ROOM, &[0.3, 0.0, 0.05, 0.0, 0.1]),
            point(1200.0, ROOM + 6.0, &[0.1, 0.0, 0.2, 0.0, 0.1]),
        ];
        let times = [0.0, 20.0, 300.0, 1200.0, 2400.0];
        let loads = &history[2].loads;
        let found = small.over_time(&case.0, loads, &history, &times).unwrap();
        let settled = model.full(loads).unwrap().prediction;
        let course = model.full_over_time(&history, &times).unwrap();
        let (response, best_settled, best) = &found.best;
        let off = largest(&best_settled.temperatures, &settled.temperatures);
        let rise = settled.temperatures.iter().copied().fold(0.0, f64::max) - ROOM;
        println!("settled: {off:.1e} K of {rise:.0} K");
        // Radiation in the small model does not know where on a wall the square of the distance from the mean counts.
        assert!(off < 1e-4 * rise);
        for (at, time) in times.iter().enumerate() {
            let off = largest(&best.temperatures[at], &course.temperatures[at]);
            let rough = largest(&best.temperatures[at], &found.rough.2.temperatures[at]);
            println!("{time} s: {off:.1e} K, estimate {rough:.1e} K");
            assert!(off < 1e-2);
        }
        let expected = model.response();
        let off = (&response.steady.temperatures - &expected.steady.temperatures).amax()
            / expected.steady.temperatures.amax();
        println!("response: {off:.1e}");
        // The same in its derivative, whose relative error is larger.
        assert!(off < 1e-3);
        assert_eq!(response.reference_loads, expected.reference_loads);
        assert_eq!(response.load_ids, expected.load_ids);
        assert_eq!(response.node_ids, expected.node_ids);
    }
}

/// A block with values that have ranges.
fn uncertain() -> (Device, MeshMap, Mesh) {
    let bodies = [
        body(0.03, 1.0, vec![skin("top", None, given(12.0), 0.5)]),
        body(0.02, 0.0, vec![skin("bottom", None, given(12.0), 0.5)]),
    ];
    let (device, map, mesh) = row(&bodies, &[], [2, 1]);
    let device = changed(&device, |manifest| {
        for material in &mut manifest.materials {
            let conductivity = material.conductivity.as_mut().expect("the device is good");
            conductivity.value = 10.0;
            conductivity.range = [8.0, 12.0];
        }
    });
    (device, map, mesh)
}

fn changed(device: &Device, change: impl FnOnce(&mut Manifest)) -> Device {
    let mut manifest = device.manifest().clone();
    change(&mut manifest);
    Device::new(manifest).expect("the device is good")
}

/// Every value at 0.3 of the way to the upper end of its range.
fn towards_the_end(device: &Device) -> Device {
    changed(device, |manifest| {
        for quantity in manifest.quantities_mut() {
            quantity.value += 0.3 * (quantity.range[1] - quantity.value);
        }
    })
}

/// The same numbers to the last bit, however many threads make the model, and others for another seed.
#[test]
fn threads_change_nothing() {
    let glue = |value: f64| {
        let mut stiffness = exact(value);
        stiffness["range"] = json!([value / 10.0, value * 10.0]);
        stiffness["distribution"] = json!("lognormal");
        stiffness
    };
    let glue = json!({ "kind": "layer", "normal": glue(1e13), "tangential": glue(1e11) });
    let (glued, map, mesh) = pocket(Some(&glue), true);
    let glued = changed(&glued, |manifest| {
        for material in &mut manifest.materials {
            let quantity = |value| serde_json::from_value(exact(value)).expect("it is a quantity");
            (material.density, material.specific_heat) = (quantity(DENSITY), quantity(HEAT));
        }
    });
    for case in [uncertain(), (glued, map, mesh)] {
        // The device of the mesh itself has its own elastic states, whatever the seed.
        let other = towards_the_end(&case.0);
        let with = |threads: usize, seed: u64| {
            let pool = rayon::ThreadPoolBuilder::new().num_threads(threads);
            let options = SmallOptions {
                seed,
                ..SmallOptions::default()
            };
            let small = pool.build().unwrap().install(|| small(&case, options));
            let mut powers = Loads::reference(&case.0).source_powers;
            powers.fill(0.0);
            let off = point(0.0, ROOM, &powers);
            powers[0] = 2.0;
            let history = [off, point(0.0, ROOM, &powers)];
            let found = small.over_time(&other, &history[1].loads, &history, &[5.0, 500.0]);
            found.unwrap()
        };
        let one = with(1, 7);
        assert_eq!(one, with(3, 7));
        assert_eq!(one, with(8, 7));
        assert_ne!(one, with(3, 8));
    }
}

/// A device that answers several questions gives the same numbers as one call for each.
#[test]
fn several_questions_about_a_device() {
    let case = uncertain();
    let small = small(&case, SmallOptions::default());
    let other = towards_the_end(&case.0);
    let device = small.device(&other).unwrap();
    let loads = Loads::reference(&other);
    let times = [0.0, 20.0, 300.0];
    for (room, power) in [(ROOM, 1.0), (ROOM + 20.0, 0.0), (ROOM, 1.0)] {
        let history = [
            point(0.0, ROOM, &[0.0, 0.0]),
            point(0.0, room, &[power, 0.2]),
        ];
        let alone = small.over_time(&other, &loads, &history, &times).unwrap();
        let settled = device.settled(&loads).unwrap();
        let course = device.over_time(&history, &times).unwrap();
        let response = device.response();
        assert_eq!(
            alone.best,
            (response.best.clone(), settled.best, course.best)
        );
        assert_eq!(
            alone.rough,
            (response.rough.clone(), settled.rough, course.rough)
        );
    }
}

/// A device that the model was not made for is refused, and the reason names the value.
#[test]
fn what_is_refused() {
    let case = uncertain();
    let small = small(&case, SmallOptions::default());
    let conductivity = |value: f64| {
        changed(&case.0, |manifest| {
            let quantity = manifest.materials[0].conductivity.as_mut().unwrap();
            (quantity.value, quantity.range) = (value, [value; 2]);
        })
    };
    // The range is 1.96 standard deviations wide on each side, and a draw can be 8.2 away.
    for value in [8.0, 12.0, 18.0, 2.0] {
        assert!(small.response(&conductivity(value)).is_ok(), "{value}");
    }
    let too_low = small.response(&conductivity(1.5));
    assert!(matches!(
        too_low,
        Err(FemError::OutOfReach { value: 1.5, .. })
    ));
    let error = small.response(&conductivity(18.5)).unwrap_err();
    assert!(matches!(error, FemError::OutOfReach { value: 18.5, .. }));
    println!("{error}");
    assert!(error.to_string().contains("materials[metal0].conductivity"));

    // Without a range, there is only one value.
    let other = changed(&case.0, |manifest| {
        let quantity = manifest.materials[0].density.as_mut().unwrap();
        quantity.value *= 1.001;
        quantity.range = [quantity.value; 2];
    });
    assert!(matches!(
        small.response(&other),
        Err(FemError::OutOfReach { .. })
    ));
    let other = changed(&case.0, |manifest| {
        manifest.parts.iter_mut().for_each(|part| {
            if let thermo_vision_device::Shape::Box { size } = &mut part.shape {
                size[0] *= 1.001;
            }
        });
    });
    assert_eq!(small.response(&other), Err(FemError::OtherDevice));
    let other = changed(&case.0, |manifest| {
        manifest.thermal.couplings.pop();
    });
    assert_eq!(small.response(&other), Err(FemError::OtherDevice));

    let good = Loads::reference(&case.0);
    let bad = Loads {
        source_powers: vec![1.0],
        ..good.clone()
    };
    assert!(matches!(
        small.settled(&case.0, &bad),
        Err(FemError::Loads(_))
    ));
    let history = [point(10.0, ROOM, &[0.0, 0.0])];
    let found = small.over_time(&case.0, &good, &history, &[5.0]);
    assert!(matches!(found, Err(FemError::Loads(_))));
}

/// Without heat capacities there is a settled state, but no course. Too few devices or fields are no model.
#[test]
fn what_a_model_needs() {
    let (device, map, mesh) = uncertain();
    let device = changed(&device, |manifest| {
        manifest.materials[1].specific_heat = None;
    });
    let case = (device, map, mesh);
    let meshed = MeshedDevice::new(&case.0, &case.1, &case.2).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let small = SmallModel::new(&model, SmallOptions::default()).unwrap();
    let loads = Loads::reference(&case.0);
    let found = small.settled(&case.0, &loads).unwrap().best.1;
    let expected = model.full(&loads).unwrap().prediction;
    let off = largest(&found.temperatures, &expected.temperatures);
    println!("{off:.1e} K");
    assert!(off < 1e-3);
    let history = [point(0.0, ROOM, &[0.0, 0.0])];
    let found = small.over_time(&case.0, &loads, &history, &[5.0]);
    let region = "region1".to_owned();
    assert_eq!(found, Err(FemError::NoCapacity { region }));

    for (devices, fields) in [(0, 80), (8, 1)] {
        let options = SmallOptions {
            devices,
            fields,
            seed: 1,
        };
        let found = SmallModel::new(&model, options).err();
        assert_eq!(found, Some(FemError::NoFields { devices, fields }));
    }
}
