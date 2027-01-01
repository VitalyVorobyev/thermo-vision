//! How sure an error budget is. Evidence of kind A.

use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicU32, Ordering};

use thermo_vision_device::{Device, Layer, LinkBody, Quantity, Source, SourceKind, WeightedNode};
use thermo_vision_graph::LinearModel;
use thermo_vision_study::{
    Budget, BudgetUncertainty, NonRepeatable, PropagationError, Sampling, Scenario, SourcePower,
    StereoBias, StudyError, UncertainBias, UncertainNumber, Volume,
};

const DEVICE: &str = include_str!("../../../examples/stereo-rig.json");
const WARM_ROOM: &str = include_str!("../../../examples/stereo-rig-warm-room.json");
const FEW: Sampling = Sampling {
    samples: 150,
    seed: 1,
};

const ROOM: &str = "thermal.ambient.reference_temperature";
const BOARD: &str = "thermal.sources[board].reference_power";

fn device() -> Device {
    Device::from_json(DEVICE).expect("the example is valid")
}

/// The example, in which only the quantities at `places` are uncertain.
fn uncertain_only_in(places: &[&str]) -> Device {
    let mut manifest = device().into_manifest();
    let quantities = manifest.quantities().into_iter();
    let kept: Vec<bool> = quantities
        .map(|q| places.contains(&q.place.as_str()))
        .collect();
    assert_eq!(kept.iter().filter(|kept| **kept).count(), places.len());
    for (quantity, kept) in manifest.quantities_mut().into_iter().zip(kept) {
        if !kept {
            quantity.range = [quantity.value; 2];
        }
    }
    Device::new(manifest).expect("a range without a width is valid")
}

/// 10 K warmer than during the calibration.
fn warm_room() -> Scenario {
    Scenario::from_json(WARM_ROOM).expect("the example has the right form")
}

/// The room of the calibration, and every heat source is off.
fn switched_off() -> Scenario {
    let mut scenario = warm_room();
    scenario.loads.ambient_temperature = None;
    scenario.loads.sources = ["board", "camera_left", "camera_right"]
        .map(|source| SourcePower {
            source: source.to_owned(),
            power: 0.0,
        })
        .to_vec();
    scenario
}

/// The same question for one point instead of a volume.
fn at(scenario: &Scenario, point: [f64; 3]) -> Scenario {
    let mut scenario = scenario.clone();
    scenario.volume = Volume {
        min: point,
        max: point,
        points: [1; 3],
    };
    scenario
}

fn uncertainty(device: &Device, scenario: &Scenario) -> BudgetUncertainty {
    BudgetUncertainty::new(device, scenario, FEW).expect("the scenario has a budget")
}

fn load<'a>(uncertainty: &'a BudgetUncertainty, id: &str) -> &'a UncertainBias {
    let mut loads = uncertainty.loads.iter().filter(|load| load.load == id);
    &loads.next().expect("the device has this load").bias
}

fn effect(number: &UncertainNumber, place: &str) -> f64 {
    let input = number.inputs.iter().find(|input| input.place == place);
    input.expect("it is an uncertain input").effect
}

fn numbers(bias: &UncertainBias) -> [&UncertainNumber; 4] {
    let [x, y, z] = &bias.position;
    [x, y, z, &bias.epipolar_error]
}

/// Compares a depth error with what the book prints in whole micrometres.
#[track_caller]
fn check_depth(
    number: &UncertainNumber,
    linear: [f64; 2],
    interval: [f64; 2],
    inputs: &[(&str, f64)],
) {
    let near = |found: [f64; 2], printed: [f64; 2]| {
        for (found, printed) in found.iter().zip(printed) {
            assert!((1e6 * found - printed).abs() < 0.51, "{found:e} {printed}");
        }
    };
    near(number.linear, linear);
    near(number.interval, interval);
    assert!(!number.methods_differ);
    for (input, (place, percent)) in number.inputs.iter().zip(inputs) {
        assert_eq!(input.place, *place);
        assert!((100.0 * input.share - percent).abs() < 0.51, "{input:?}");
    }
    let sum: f64 = number.inputs.iter().map(|input| input.share).sum();
    assert!((sum - 1.0).abs() < 1e-12);
}

/// The two tables in the book for the room that is 10 K warmer.
#[test]
fn the_warm_room_in_the_book() {
    let found = BudgetUncertainty::new(&device(), &warm_room(), Sampling::default()).unwrap();
    check_depth(
        &found.full.position[2],
        [-386.0, -211.0],
        [-388.0, -216.0],
        &[
            ("cameras[left].lens.focal_length_slope", 70.0),
            (ROOM, 12.0),
            ("cameras[left].lens.principal_point_slope", 11.0),
            ("materials[aluminium_6061_t6].expansion", 4.0),
            ("cameras[right].lens.focal_length_slope", 3.0),
        ],
    );
    // Geometry is exact and the focal length is not, so some samples contradict the drawing.
    assert_eq!(found.failed, 7);
    let reason = found.first_failure.unwrap();
    assert!(reason.contains("the optics put the sensor at"), "{reason}");
}

/// The same with all heat sources switched off.
#[test]
fn the_sources_off_in_the_book() {
    let found = BudgetUncertainty::new(&device(), &switched_off(), Sampling::default()).unwrap();
    check_depth(
        &found.full.position[2],
        [314.0, 648.0],
        [317.0, 654.0],
        &[
            ("cameras[left].lens.focal_length_slope", 70.0),
            ("cameras[left].lens.principal_point_slope", 11.0),
            (BOARD, 5.0),
            ("materials[aluminium_6061_t6].expansion", 3.0),
            ("thermal.sources[camera_left].reference_power", 2.0),
        ],
    );
}

/// The nominal numbers are those of the budget at its worst point, for each load by its id, and the effect of an input is what
/// a budget for a changed device says there.
#[test]
fn effects_against_budgets_of_changed_devices() {
    let places = [
        "materials[aluminium_6061_t6].conductivity",
        "thermal.couplings[mount_right].coefficient",
        BOARD,
        "cameras[left].lens.pupil_magnification",
    ];
    let device = uncertain_only_in(&places);
    let scenario = switched_off();
    let found = uncertainty(&device, &scenario);
    let budget = Budget::new(&device, &scenario).unwrap();
    let worst = budget.full.worst_point;
    assert_eq!(found.point, budget.points[worst]);
    let order: Vec<_> = found.loads.iter().map(|load| &load.load).collect();
    let expected: Vec<_> = budget.loads.iter().map(|load| &load.load).collect();
    assert_eq!(order, expected);

    // At this point alone, the loads have another order.
    let there = at(&scenario, found.point.coords.into());
    let of = |budget: &Budget, point: usize| -> Vec<[f64; 4]> {
        let values = |bias: &StereoBias| {
            let [x, y, z] = bias.position.into();
            [x, y, z, bias.epipolar_error]
        };
        let load = |id: &String| {
            let load = budget.loads.iter().find(|load| load.load == *id);
            values(&load.expect("each budget has all loads").bias.total.bias[point])
        };
        let full = values(&budget.full.bias[point]);
        std::iter::once(full)
            .chain(expected.iter().map(|id| load(id)))
            .collect()
    };
    let alone = Budget::new(&device, &there).unwrap();
    let alone: Vec<_> = alone.loads.iter().map(|load| &load.load).collect();
    assert_ne!(alone, expected);

    let stated: Vec<_> = std::iter::once(&found.full)
        .chain(found.loads.iter().map(|load| &load.bias))
        .map(numbers)
        .collect();
    for (stated, nominal) in stated.iter().zip(of(&budget, worst)) {
        for (stated, nominal) in stated.iter().zip(nominal) {
            assert!((stated.nominal - nominal).abs() <= 1e-9 * nominal.abs() + 1e-15);
        }
    }
    let manifest = device.manifest();
    for place in places {
        let quantities = manifest.quantities();
        let index = quantities.iter().position(|q| q.place == place).unwrap();
        let slope = |step: f64| -> Vec<[f64; 4]> {
            let [more, less] = [step, -step].map(|step| {
                let mut manifest = manifest.clone();
                let quantity = &mut *manifest.quantities_mut()[index];
                quantity.value = quantity.shifted(step);
                of(
                    &Budget::new(&Device::new(manifest).unwrap(), &there).unwrap(),
                    0,
                )
            });
            let pairs = more.into_iter().zip(less);
            pairs
                .map(|(more, less)| std::array::from_fn(|i| (more[i] - less[i]) / (2.0 * step)))
                .collect()
        };
        for step in [0.03, 0.003, 0.0003] {
            for (load, (stated, slopes)) in stated.iter().zip(slope(step)).enumerate() {
                for (i, number) in stated.iter().enumerate() {
                    let error = (effect(number, place) - slopes[i]).abs();
                    // The two sides of the joint differ by a tenth, which leaves an error proportional to the step. Rounding is
                    // 1e-13 m or 1e-10 px over the step.
                    let rounding = if i == 3 { 1e-10 } else { 1e-13 } / step.min(1e-3);
                    let bound = 0.1 * step * slopes[i].abs() + rounding;
                    assert!(
                        error < bound,
                        "{place} {load} {i} {step}: {error:e} of {:e}",
                        slopes[i]
                    );
                }
            }
        }
    }
}

/// The room was at 296.15 ± 1 K during the calibration and is at 306.15 K now. So the change is 9 to 11 K: each sample counts
/// from its own reference state. If the room has not changed, it has not changed in any sample.
#[test]
fn a_sample_has_its_own_reference_state() {
    let device = uncertain_only_in(&[ROOM, BOARD]);
    let warm = uncertainty(&device, &at(&warm_room(), [0.2, -0.1, 1.0]));
    let depth = &load(&warm, "ambient").position[2];
    let relative = depth.interval.map(|end| end / depth.nominal);
    // The first end is that of the larger magnitude. The other state changes the response by about a percent.
    assert!(relative[0] > 1.06 && relative[0] < 1.13, "{relative:?}");
    assert!(relative[1] < 0.94 && relative[1] > 0.87, "{relative:?}");
    let by_room = effect(depth, ROOM) / depth.nominal;
    assert!((by_room * 1.96 + 0.1).abs() < 0.003, "{by_room}");
    // The power is that of the calibration, whatever that was.
    for number in numbers(load(&warm, "board")) {
        assert_eq!((number.interval, number.linear), ([0.0; 2], [0.0; 2]));
    }

    // 4 to 6 W during the calibration, 0 W now.
    let off = uncertainty(&device, &at(&switched_off(), [0.2, -0.1, 1.0]));
    let depth = &load(&off, "board").position[2];
    let by_power = 1.96 * effect(depth, BOARD) / depth.nominal;
    // A fifth, less what the response per watt falls when the board gets warmer: for convection alone, with the fifth root of the
    // power.
    assert!((0.16..0.2).contains(&by_power), "{by_power}");
    for number in numbers(load(&off, "ambient")) {
        assert_eq!((number.interval, number.linear), ([0.0; 2], [0.0; 2]));
    }
}

/// The point stays, even if the camera of a sample does not see it any more.
#[test]
fn a_point_at_the_edge_of_an_image() {
    let device = uncertain_only_in(&["cameras[left].lens.focal_length"]);
    // The last row that the example sees at 0.8 m; the row grows with the focal length.
    let height =
        |device: &Device, y: f64| Budget::new(device, &at(&warm_room(), [0.12, y, 0.8])).is_ok();
    let (mut seen, mut unseen) = (0.1, 0.5);
    for _ in 0..30 {
        let middle = 0.5 * (seen + unseen);
        if height(&device, middle) {
            seen = middle;
        } else {
            unseen = middle;
        }
    }
    let mut longer = device.manifest().clone();
    longer.cameras[0].lens.focal_length.value = 0.0126;
    assert!(!height(&Device::new(longer).unwrap(), seen));
    let found = uncertainty(&device, &at(&warm_room(), [0.12, seen, 0.8]));
    assert!(found.failed <= 2, "{:?}", found.first_failure);
    let [low, high] = found.full.position[2].interval;
    assert!(low < high);
}

#[test]
fn the_part_that_does_not_repeat_stays_apart() {
    let device = uncertain_only_in(&[ROOM]);
    let mut scenario = at(&warm_room(), [0.12, 0.0, 0.8]);
    let without = uncertainty(&device, &scenario);
    assert_eq!(without.non_repeatable, None);
    let part = NonRepeatable {
        standard_deviation: [1e-3; 3],
        source: Source {
            kind: SourceKind::Measured,
            reference: "ten cycles".to_owned(),
        },
    };
    scenario.non_repeatable = Some(part.clone());
    let mut with = uncertainty(&device, &scenario);
    assert_eq!(with.non_repeatable.take(), Some(part));
    assert_eq!(with, without);

    let json = serde_json::to_value(&without).unwrap();
    assert_eq!(json["non_repeatable"], serde_json::Value::Null);
    let depth = &json["full"]["position"][2];
    assert_eq!(depth["interval"][0], without.full.position[2].interval[0]);
    assert_eq!(depth["inputs"][0]["place"], ROOM);
    assert_eq!(json["loads"][0]["load"], "ambient");
    assert_eq!(json["sampling"]["samples"], 150);
}

#[test]
fn a_scenario_that_does_not_fit() {
    let mut scenario = warm_room();
    scenario.cameras.first = "middle".to_owned();
    let error = BudgetUncertainty::new(&device(), &scenario, FEW).unwrap_err();
    assert_eq!(
        error.to_string(),
        "cameras.first: there is no camera `middle`"
    );
}

/// Without a change since the calibration there is no error, whatever the inputs are. Rounding must not appear as a cause.
#[test]
fn nothing_has_changed() {
    let mut scenario = warm_room();
    scenario.loads.ambient_temperature = None;
    scenario.loads.sources.clear();
    let uncertainty = uncertainty(&device(), &scenario);
    let loads = uncertainty.loads.iter().map(|load| &load.bias);
    for number in loads.chain([&uncertainty.full]).flat_map(numbers) {
        assert_eq!((number.nominal, number.median), (0.0, 0.0));
        assert_eq!((number.linear, number.interval), ([0.0; 2], [0.0; 2]));
        assert_eq!((number.difference, number.methods_differ), (0.0, false));
        assert!(number.inputs.iter().all(|input| input.share == 0.0));
    }
}

/// The network as if it were slow, and the same with each sample computed by itself. The samples are the same devices, so the intervals
/// differ only by the interpolation. Gives both, and the number of computed devices.
fn at_once(number: usize) -> NonZeroUsize {
    NonZeroUsize::new(number).expect("the tests ask for one or more")
}

fn slow_and_exact(device: &Device, scenario: &Scenario) -> [BudgetUncertainty; 2] {
    let sampling = Sampling {
        samples: 1000,
        seed: 1,
    };
    let computed = AtomicU32::new(0);
    let model = |device: &Device| {
        computed.fetch_add(1, Ordering::Relaxed);
        let model = LinearModel::new(device, scenario.datum(device)?, &[])?;
        let full = model.full(&scenario.loads_of(device)?)?;
        Ok((model.response().clone(), full))
    };
    let found = BudgetUncertainty::of_model(device, scenario, sampling, 8, at_once(4), model)
        .expect("the device has a budget");
    let exact =
        BudgetUncertainty::new(device, scenario, sampling).expect("the device has a budget");
    let interpolation = found
        .interpolation
        .as_ref()
        .expect("the samples are interpolated");
    assert_eq!(interpolation.checked, 8);
    assert_eq!(computed.load(Ordering::Relaxed), interpolation.computed + 8);
    assert!(exact.interpolation.is_none());
    for (found, exact) in found.full.position.iter().zip(&exact.full.position) {
        assert_eq!(found.nominal, exact.nominal);
    }
    [found, exact]
}

/// Distance of both ends of an interval from those of the exact one, as a part of its width.
fn off(interval: [f64; 2], exact: [f64; 2]) -> f64 {
    let width = exact[1] - exact[0];
    let ends = interval.iter().zip(exact);
    ends.map(|(end, exact)| (end - exact).abs() / width)
        .fold(0.0, f64::max)
}

/// 47 devices instead of 1000. What is left comes from pairs of inputs, such as a power and the film that it passes.
#[test]
fn between_the_ends_of_the_ranges() {
    for scenario in [warm_room(), switched_off()] {
        let [found, exact] = slow_and_exact(&device(), &scenario);
        assert_eq!(found.failed, exact.failed);
        let interpolation = found.interpolation.as_ref().unwrap();
        // Heat capacities, silicon and the lenses have no effect on temperatures and motions.
        assert_eq!(interpolation.computed, 47);
        assert!(!interpolation.doubtful);
        let pairs = found.full.position.iter().zip(&exact.full.position);
        for ((found, exact), limit) in pairs.zip([0.03, 0.005, 0.005]) {
            let off = off(found.interval, exact.interval);
            assert!(off < limit, "{off}");
        }
        for (found, exact) in found.loads.iter().zip(&exact.loads) {
            assert_eq!(found.load, exact.load);
            let [found, exact] = [found, exact].map(|load| load.bias.position[2].interval);
            assert!(found == exact || off(found, exact) < 0.02);
        }
    }
}

/// The screws under the board conduct 0.3 W/K, known to a factor of 10. A joint cannot get better than perfect, so the error is far from linear.
/// The linear interval misses an end by a third of the width, a parabola through the ends of the range does not.
#[test]
fn a_joint_that_is_hardly_known() {
    const SCREWS: &str = "thermal.couplings[board_screws].conductance";
    for (device, limit) in [(uncertain_only_in(&[SCREWS]), 0.01), (device(), 0.04)] {
        let mut manifest = device.into_manifest();
        let mut places = manifest.quantities().into_iter();
        let screws = places.position(|q| q.place == SCREWS).unwrap();
        let screws = &mut *manifest.quantities_mut()[screws];
        (screws.value, screws.range) = (0.3, [0.03, 3.0]);
        let device = Device::new(manifest).unwrap();
        // In the warm room, the joint matters little. Its interval is narrow, and the curve is off by more of it.
        let warm = slow_and_exact(&device, &warm_room());
        let [found, exact] = warm.map(|uncertainty| uncertainty.full.position[2].clone());
        assert!(off(found.interval, exact.interval) < 0.08);
        let [found, exact] = slow_and_exact(&device, &switched_off());
        for (found, exact) in found.full.position.iter().zip(&exact.full.position) {
            let off = [found.interval, exact.linear].map(|interval| off(interval, exact.interval));
            assert!(off[0] < limit, "{off:?}");
            assert!(limit > 0.01 || off[1] > 0.3, "{off:?}");
        }
        // A random device beyond the range can be far off, which is no harm to the interval. The check says it anyway.
        assert!(found.interpolation.unwrap().doubtful);
    }
}

/// A strip of aluminium and steel carries the left camera. No part is made of the steel, but its expansion decides how the strip bends.
#[test]
fn a_material_that_only_a_layer_has() {
    let mut manifest = device().into_manifest();
    let mut steel = manifest.materials[0].clone();
    "steel".clone_into(&mut steel.id);
    let known = |value: f64, range: [f64; 2]| Quantity {
        value,
        range,
        ..manifest.thermal.ambient.reference_temperature.clone()
    };
    steel.expansion = Some(known(1.2e-5, [1.0e-5, 1.4e-5]));
    steel.elastic_modulus = Some(known(2.0e11, [2.0e11; 2]));
    let modulus = known(6.9e10, [6.9e10; 2]);
    manifest.materials[0].elastic_modulus = Some(modulus);
    manifest.materials.push(steel);
    let layer = |material: &str, node: &str| Layer {
        material: material.to_owned(),
        thickness: 0.01,
        mean: vec![WeightedNode {
            node: node.to_owned(),
            weight: 1.0,
        }],
    };
    let mut links = manifest
        .mechanics
        .iter_mut()
        .flat_map(|mechanics| &mut mechanics.links);
    links.find(|link| link.id == "bar_left").unwrap().body = LinkBody::Bonded {
        low: layer("aluminium_6061_t6", "bar_left_back"),
        high: layer("steel", "bar_left_front"),
        direction: [0.0, 0.0, 1.0],
        interface: 0.0,
    };
    let device = Device::new(manifest).unwrap();
    let [found, exact] = slow_and_exact(&device, &warm_room());
    let [found, exact] = [found, exact].map(|uncertainty| uncertainty.full.position[2].clone());
    assert_eq!(found.inputs[0].place, "materials[steel].expansion");
    let off = off(found.interval, exact.interval);
    assert!(off < 0.02, "{off}");
}

/// The curves have a result for every device. If the model has none for some of them, or nonsense, the report says so.
#[test]
fn a_slow_model_that_fails_now_and_then() {
    for nonsense in [false, true] {
        let (calls, scenario) = (AtomicU32::new(0), warm_room());
        let model = |device: &Device| {
            let call = calls.fetch_add(1, Ordering::Relaxed) + 1;
            let model = LinearModel::new(device, scenario.datum(device)?, &[])?;
            let mut full = model.full(&scenario.loads_of(device)?)?;
            // The first 47 belong to the curves.
            if call > 47 && call % 2 == 0 {
                if !nonsense {
                    return Err(StudyError::OtherModel {
                        what: "no solution".to_owned(),
                    });
                }
                full.motions[0].x = f64::NAN;
            }
            Ok((model.response().clone(), full))
        };
        let found =
            BudgetUncertainty::of_model(&device(), &scenario, FEW, 8, at_once(1), model).unwrap();
        let found = found.interpolation.unwrap();
        assert_eq!((found.checked, found.failed, found.doubtful), (4, 4, true));
        let reason = if nonsense {
            "the thermal response does not fit: one of its numbers is not finite"
        } else {
            "no solution"
        };
        assert_eq!(found.first_failure.as_deref(), Some(reason));
    }
    // Without a check, nobody knows.
    let scenario = warm_room();
    let model = |device: &Device| {
        let model = LinearModel::new(device, scenario.datum(device)?, &[])?;
        Ok((
            model.response().clone(),
            model.full(&scenario.loads_of(device)?)?,
        ))
    };
    let found =
        BudgetUncertainty::of_model(&device(), &scenario, FEW, 0, at_once(1), model).unwrap();
    assert!(found.interpolation.unwrap().doubtful);
}

/// Several devices at the same time do not change a result.
#[test]
fn a_slow_model_on_several_threads() {
    let (device, scenario) = (device(), warm_room());
    let model = |device: &Device| {
        let model = LinearModel::new(device, scenario.datum(device)?, &[])?;
        let full = model.full(&scenario.loads_of(device)?)?;
        Ok((model.response().clone(), full))
    };
    let [one, six] = [1, 6].map(|number| {
        BudgetUncertainty::of_model(&device, &scenario, FEW, 8, at_once(number), model).unwrap()
    });
    assert_eq!(one, six);
}

/// A model that fails says for which input.
#[test]
fn a_slow_model_without_a_result() {
    let model = |device: &Device| {
        let powers = &device.manifest().thermal.sources;
        if powers[0].reference_power.value
            > device.manifest().thermal.sources[1].reference_power.value * 2.2
        {
            return Err(StudyError::OtherModel {
                what: "too hot".to_owned(),
            });
        }
        let scenario = warm_room();
        let model = LinearModel::new(device, scenario.datum(device)?, &[])?;
        Ok((
            model.response().clone(),
            model.full(&scenario.loads_of(device)?)?,
        ))
    };
    let error = |number| {
        BudgetUncertainty::of_model(&device(), &warm_room(), FEW, 0, at_once(number), model)
            .unwrap_err()
    };
    let first = error(1);
    assert!(
        matches!(first, PropagationError::EndOfRange { .. }),
        "{first}"
    );
    assert_eq!(error(6).to_string(), first.to_string());
}
