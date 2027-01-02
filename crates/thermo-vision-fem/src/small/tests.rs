//! Parts of the small model that cannot be reached from outside. Agreement with the mesh is a cross-check inside of this library, not evidence.

use nalgebra::{DMatrix, DVector, Vector6};
use serde_json::{Value, json};
use thermo_fem::elastic::ElasticError;
use thermo_fem::linsolve::SolveError;
use thermo_fem::mesh::Mesh;
use thermo_vision_device::{Coupling, Hold, Manifest};

use super::*;
use crate::common::pocket::{EDGE, of_top, pocket};
use crate::common::row::{BOTH, DENSITY, HEAT, many_walls, natural, row};
use crate::common::*;
use crate::one_thread::on_one_thread;
use crate::small::motion::{Motions, solvable};
use crate::{MeshMap, MeshedDevice};

/// A number with a range of this part of it on both sides.
fn within(value: f64, part: f64) -> Value {
    let mut quantity = exact(value);
    quantity["range"] = json!([value * (1.0 - part), value * (1.0 + part)]);
    quantity
}

fn strip_of(id: &str, conductivity: f64, expansion: f64, moduli: [f64; 2]) -> Value {
    json!({ "id": id, "conductivity": within(conductivity, 0.2), "expansion": within(expansion, 0.1),
        "elastic_modulus": within(moduli[0], 0.1), "poisson_ratio": within(moduli[1], 0.1),
        "density": exact(DENSITY), "specific_heat": within(HEAT, 0.05) })
}

/// Two strips with a joint between them, natural convection and radiation below, a fan above. The lower one is heated at its left end. They conduct badly, so
/// their temperatures vary.
fn strips() -> (Device, MeshMap, Mesh) {
    let (thick, long, wide) = (0.002, 0.06, 0.01);
    let device = device(
        json!([
            strip_of("light", 20.0, 23e-6, [70e9, 0.33]),
            strip_of("heavy", 8.0, 12e-6, [200e9, 0.28])
        ]),
        json!([
            part("low", "light", [long, wide, thick]),
            part("high", "heavy", [long, wide, thick])
        ]),
        [
            json!([node("low", "low", long), node("high", "high", long)]),
            json!([air("below", "low", long * wide, natural(1.0), 0.9),
                air("above", "high", long * wide, json!({ "kind": "given", "coefficient": within(15.0, 0.3) }), 0.0),
                { "kind": "contact", "id": "bond", "a": "low", "b": "high", "coefficient": within(800.0, 0.5), "area": long * wide }]),
            json!([source("heater", "low", 0.4)]),
        ],
        json!({ "base": "left", "frames": [{ "id": "left", "part": "high" }, { "id": "right", "part": "high" }],
            "links": [link("top", "left", "right", [0.05, 0.0, 0.0], &["high"], Value::Null)] }),
    );
    let map = map(&json!({
        "version": 1, "mesh_frame": "left",
        "parts": [{ "part": "low", "region": "low" }, { "part": "high", "region": "high" }],
        "couplings": [{ "coupling": "below", "surface": "bottom" }, { "coupling": "above", "surface": "top" },
            { "coupling": "bond", "surface": "bond" }],
        "sources": [{ "source": "heater", "place": on_surface("end") }],
        "nodes": [{ "node": "low", "place": in_region("low") }, { "node": "high", "place": in_region("high") }],
        "frames": [{ "frame": "left", "surface": "left" }, { "frame": "right", "surface": "right" }]
    }));
    let middle = [LOW[0], LOW[1], -thick];
    let mesh = mesh(
        [
            &steps(-0.005, 0.055, 12),
            &steps(-0.005, 0.005, 2),
            &[-2.0 * thick, -thick, 0.0],
        ],
        &[
            Block("low", LOW, [1.0, 1.0, -thick]),
            Block("high", LOW, HIGH),
        ],
        &[
            Plane("bottom", 2, -2.0 * thick, LOW, HIGH),
            Plane("top", 2, 0.0, LOW, HIGH),
            Plane("bond", 2, -thick, LOW, HIGH),
            Plane("end", 0, -0.005, LOW, [1.0, 1.0, -thick]),
            Plane("left", 0, -0.005, middle, HIGH),
            Plane("right", 0, 0.055, middle, HIGH),
        ],
    );
    (device, map, mesh)
}

/// Runs a test with the model of a device in its mesh, which borrows both.
fn with_model<T>(
    (device, map, mesh): &(Device, MeshMap, Mesh),
    datum: &str,
    test: impl FnOnce(&MeshedModel<'_>) -> T,
) -> T {
    let meshed = MeshedDevice::new(device, map, mesh).unwrap();
    test(&MeshedModel::new(&meshed, datum).unwrap())
}

/// Two boxes with cavities, whose walls conduct so badly that their temperatures vary.
fn boxes() -> (Device, MeshMap, Mesh) {
    row(&many_walls(0.5), &BOTH, [1, 1])
}

fn loads(device: &Device, ambient_temperature: f64, factor: f64) -> Loads {
    let mut loads = Loads::reference(device);
    loads.ambient_temperature = ambient_temperature;
    loads
        .source_powers
        .iter_mut()
        .for_each(|power| *power *= factor);
    loads
}

fn changed(device: &Device, change: impl FnOnce(&mut Manifest)) -> Device {
    let mut manifest = device.manifest().clone();
    change(&mut manifest);
    Device::new(manifest).unwrap()
}

/// Any fields without a symmetry, the first one constant.
fn any_fields(mesh: &Mesh, count: usize) -> DMatrix<f64> {
    DMatrix::from_fn(mesh.nodes().len(), count, |node, field| {
        let [x, y, z] = mesh.nodes()[node];
        let n = field as f64;
        if field == 0 {
            1.0
        } else {
            libm::sin(50.0 * n * x + 90.0 * y + n) + libm::cos(300.0 * z * n - 40.0 * x)
        }
    })
}

/// The fields of the solver balance in the matrices of this library, which integrate for themselves: conduction, joints, films, and both kinds of sources. Every
/// node gets as much heat as it gives, up to rounding.
#[test]
fn matrices_of_the_solver() {
    for case in [strips(), boxes()] {
        let meshed = MeshedDevice::new(&case.0, &case.1, &case.2).unwrap();
        let forms = Forms::new(&meshed).unwrap();
        let device = loads(&case.0, 300.0, 1.0);
        // No radiation, which is not a matrix.
        let coefficients: Vec<f64> = (1..=meshed.films.len()).map(|i| 3.0 * i as f64).collect();
        let mut model = meshed.conduction(coefficients.iter().copied());
        model.emissivities.clear();
        let mut given = meshed.loads(
            |film| thermo_fem::thermal::Value::Uniform(290.0 + film.skin.area),
            |_| thermo_fem::thermal::Value::Uniform(300.0),
            &device.source_powers,
        );
        given.surroundings.clear();
        let solver = thermo_fem::linsolve::SparseCholesky;
        let field = thermo_fem::thermal::SteadyConduction::new(&meshed.mesh, &model, &solver)
            .and_then(|conduction| conduction.solve(&given))
            .unwrap()
            .values;

        let places = Places::new(&meshed);
        let numbers = Numbers::new(&places, &case.0).unwrap();
        let count = field.len();
        let mut matrix = thermo_fem::assembly::SymmetricMatrix::with_pattern(count, forms.groups());
        fields::add_conduction(&mut matrix, &forms, &numbers);
        let mut heat = DVector::zeros(count);
        for (form, (film, h)) in forms
            .films
            .iter()
            .zip(meshed.films.iter().zip(&coefficients))
        {
            form.add_to(&mut matrix, *h);
            heat += form.with_one(count) * (h * (290.0 + film.skin.area));
        }
        for (source, power) in forms.sources.iter().zip(&device.source_powers) {
            heat += source * *power;
        }
        let left = DVector::from_vec(matrix.multiply(&field)) - &heat;
        // Each node sums some hundred numbers of the size of a conductance times 300 K.
        let size = DVector::from_vec(matrix.multiply(&vec![300.0; count])).amax();
        let largest = (0..count)
            .map(|node| matrix.values()[matrix.row_starts()[node]].abs() * 300.0)
            .fold(size, f64::max);
        println!("{:.1e} W of {largest:.1e}", left.amax());
        assert!(left.amax() < 1e-11 * largest);
    }
}

/// Heat capacities against volumes. Evidence A: a field that is a linear function of `x` has the product `∫ x² dV` with itself.
#[test]
fn capacities_of_a_block() {
    let case = strips();
    let meshed = MeshedDevice::new(&case.0, &case.1, &case.2).unwrap();
    let forms = Forms::new(&meshed).unwrap();
    let fields = DMatrix::from_fn(2, meshed.mesh.nodes().len(), |field, node| {
        if field == 0 {
            1.0
        } else {
            meshed.mesh.nodes()[node][0]
        }
    });
    let found = forms.capacity[0].between(&fields);
    let section = 0.01 * 0.002;
    let (from, to): (f64, f64) = (-0.005, 0.055);
    let expected = [
        section * (to - from),
        section * (to.powi(2) - from.powi(2)) / 2.0,
        section * (to.powi(3) - from.powi(3)) / 3.0,
    ];
    for (found, expected) in [found[(0, 0)], found[(1, 0)], found[(1, 1)]]
        .iter()
        .zip(expected)
    {
        assert!(
            (found / expected - 1.0).abs() < 1e-12,
            "{found:e} {expected:e}"
        );
    }
}

/// The strips with glue between them, whose stiffnesses in N/m³ are known to a factor of ten. It is so soft that they slide on each other by a part of what they
/// would without it.
fn glued_strips() -> (Device, MeshMap, Mesh) {
    let (device, map, mesh) = strips();
    let glue = |value: f64| {
        let mut quantity = exact(value);
        quantity["range"] = json!([value / 10.0, value * 10.0]);
        quantity["distribution"] = json!("lognormal");
        quantity
    };
    let mut manifest = serde_json::to_value(device.manifest()).unwrap();
    manifest["thermal"]["couplings"][2]["holds"] =
        json!({ "kind": "layer", "normal": glue(1e13), "tangential": glue(1e12) });
    let device = Device::from_json(&manifest.to_string()).unwrap();
    (device, map, mesh)
}

/// The motions of any field by reciprocity are those of an elastic solution for this field.
#[test]
fn motions_of_the_solver() {
    for case in [strips(), glued_strips()] {
        with_model(&case, "left", |model| {
            let fields = any_fields(&model.meshed.mesh, 4);
            let numbers = Numbers::new(&Places::new(model.meshed), &case.0).unwrap();
            let motions = Motions::new(model, std::slice::from_ref(&numbers), &fields).unwrap();
            let found = motions.of(&numbers).unwrap();
            for (field, found) in fields.column_iter().zip(found.column_iter()) {
                let expected = on_one_thread(|| model.motions(field.as_slice()));
                let expected = expected.unwrap().relative;
                let expected = expected.iter().flat_map(|m| m.iter().copied());
                let expected = DVector::from_iterator(12, expected);
                let off = (found - &expected).amax() / expected.amax();
                println!("{off:.1e}");
                // The matrices are products of strains, which are small differences of the displacements. Rounding in them counts with the condition of the elastic
                // equations, about 1e5 for strips of this shape: some 1e-11.
                assert!(off < 1e-10);
            }
        });
    }
}

/// Devices with other moduli and another glue, each value anywhere within its range, against a solution for the same device. Their motions are not in the basis. The
/// rougher basis shows the size of the error. It is no bound: for one of these twelve devices, the error is larger by a tenth.
#[test]
fn motions_of_other_devices() {
    // As many devices as the library takes.
    // Twice of what was found for moduli known to 10 %, and just above it for glue known to a factor of ten.
    for (case, devices, limit) in [(strips(), 8, 2e-4), (glued_strips(), 10, 5e-3)] {
        with_model(&case, "left", |model| {
            let fields = any_fields(&model.meshed.mesh, 12);
            let places = Places::new(model.meshed);
            let domain = Domain::new(&case.0);
            let mut state = 1;
            let ends =
                (1..devices).map(|_| domain.at_ends(|| next_bit(&mut state)).unwrap().unwrap());
            let devices: Vec<Device> = std::iter::once(case.0.clone()).chain(ends).collect();
            let numbers = devices
                .iter()
                .map(|one| Numbers::new(&places, one).unwrap());
            let motions = Motions::new(model, &numbers.collect::<Vec<_>>(), &fields).unwrap();
            let rough = motions.first(fields.ncols());
            for other in 0..6 {
                let mut i = 0;
                let other = changed(&case.0, |manifest| {
                    for quantity in manifest.quantities_mut() {
                        let [low, high] = quantity.range;
                        // Somewhere inside, in the logarithm.
                        let part = 0.5
                            + 0.5 * libm::sin(1.0 + 7.0 * f64::from(other) + 2.3 * f64::from(i));
                        if low < high {
                            quantity.value = low * libm::pow(high / low, part);
                            quantity.range = [quantity.value; 2];
                        }
                        i += 1;
                    }
                });
                let numbers = Numbers::new(&places, &other).unwrap();
                let exact = Motions::new(model, std::slice::from_ref(&numbers), &fields).unwrap();
                let exact = exact.of(&numbers).unwrap();
                let [found, rough] = [&motions, &rough].map(|m| m.of(&numbers).unwrap());
                let (error, estimate) = ((&found - &exact).amax(), (&found - rough).amax());
                let size = exact.amax();
                println!("{:.1e}, estimate {:.1e}", error / size, estimate / size);
                assert!(error < limit * size && error < 2.0 * estimate);
            }
        });
    }
}

/// Evidence A: parts of the same expansion grow without a stress when the whole device gets warmer, whatever their stiffness and that of their glue. The frames move
/// apart by `α L` per kelvin and do not turn.
#[test]
fn free_expansion_with_any_stiffness() {
    const EXPANSION: f64 = 20e-6;
    let (device, map, mesh) = glued_strips();
    let device = changed(&device, |manifest| {
        // Without a source, the whole device follows the room.
        let power = &mut manifest.thermal.sources[0].reference_power;
        (power.value, power.range) = (0.0, [0.0; 2]);
        for material in &mut manifest.materials {
            let expansion = material.expansion.as_mut().unwrap();
            expansion.value = EXPANSION;
            expansion.range = [EXPANSION; 2];
        }
    });
    with_model(&(device, map, mesh), "left", |model| {
        let small = SmallModel::new(model, SmallOptions::default()).unwrap();
        let device = model.meshed.device;
        for factors in [[0.03, 100.0], [30.0, 0.02]] {
            let other = changed(device, |manifest| {
                for (material, factor) in manifest.materials.iter_mut().zip([0.8, 1.2]) {
                    material.elastic_modulus.as_mut().unwrap().value *= factor;
                }
                let Coupling::Contact {
                    holds: Some(Hold::Layer { normal, tangential }),
                    ..
                } = &mut manifest.thermal.couplings[2]
                else {
                    panic!("the strips are glued")
                };
                normal.value *= factors[0];
                tangential.value *= factors[1];
                for quantity in manifest.quantities_mut() {
                    quantity.range = [quantity.value; 2];
                }
            });
            let Estimate { best, rough } = small.response(&other).unwrap();
            for response in [best, rough] {
                // The second frame is 60 mm away in the mesh, and its origin 50 mm in the description. Only the way between the origins counts, see the
                // distances of `MeshedModel`: what is left of it expands with the faces.
                let motion = response
                    .steady
                    .motions
                    .fixed_view::<6, 1>(6, 0)
                    .into_owned();
                let expected = Vector6::new(0.0, 0.0, 0.0, EXPANSION * 0.06, 0.0, 0.0);
                println!("{:.1e}", (motion - expected).amax() / expected.amax());
                assert!((motion - expected).amax() < 1e-9 * expected.amax());
            }
        }
    });
}

/// A block that glue holds between walls, and whose stiffnesses nobody knows better than to a factor of thirty, at both ends of the range and inside. With the nominal stiffness instead,
/// as in a model that does not know of it, the turn of the block would be off by half of its value.
#[test]
fn glue_known_to_a_factor_of_thirty() {
    let wide = |value: f64| {
        let mut quantity = exact(value);
        quantity["range"] = json!([value / 30.0, value * 30.0]);
        quantity["distribution"] = json!("lognormal");
        quantity
    };
    let nominal = 1e10;
    let glue = json!({ "kind": "layer", "normal": wide(1e13), "tangential": wide(nominal) });
    let (device, map, mesh) = pocket(Some(&glue), true);
    let with = |tangential: f64| {
        changed(&device, |manifest| {
            for coupling in &mut manifest.thermal.couplings {
                if let Coupling::Contact {
                    holds: Some(Hold::Layer { tangential: of, .. }),
                    ..
                } = coupling
                {
                    (of.value, of.range) = (tangential, [tangential; 2]);
                }
            }
        })
    };
    // Turns count with the size of the block, all against its largest way.
    let size = |motion: &[f64; 6]| {
        let parts = motion.iter().enumerate();
        let parts = parts.map(|(i, part)| part.abs() * if i < 3 { EDGE } else { 1.0 });
        parts.fold(0.0, f64::max)
    };
    let apart = |one: &ThermalResponse, other: &ThermalResponse| {
        let [one, other] = [one, other].map(of_top);
        size(&std::array::from_fn(|i| one[i] - other[i]))
    };
    with_model(
        &(device.clone(), map.clone(), mesh.clone()),
        "rig",
        |model| {
            let small = SmallModel::new(model, SmallOptions::default()).unwrap();
            for factor in [1.0, 30.0, 1.0 / 30.0, 5.0] {
                let other = with(nominal * factor);
                let case = (other.clone(), map.clone(), mesh.clone());
                let exact = with_model(&case, "rig", |model| model.response().clone());
                let Estimate { best, rough } = small.response(&other).unwrap();
                let all = size(&of_top(&exact));
                let error = apart(&best, &exact) / all;
                let estimate = apart(&best, &rough) / all;
                let nominal = apart(model.response(), &exact) / all;
                println!(
                    "{factor:.2}: {error:.1e}, estimate {estimate:.1e}, nominal stiffness {nominal:.1e}"
                );
                // With four devices for these eight stiffnesses instead of eight, 1.3e-5.
                assert!(error < 5e-6);
            }
        },
    );
}

/// Evidence A: nothing moves if nothing expands. With a single frame, no load does work on a motion either, so there is no elastic state at all.
#[test]
fn nothing_expands() {
    use crate::common::row::{body, skin};
    let single = body(0.03, 1.0, vec![skin("top", None, given(12.0), 0.5)]);
    for (case, datum) in [(row(&[single], &[], [1, 1]), "rig"), (strips(), "left")] {
        let device = changed(&case.0, |manifest| {
            for material in &mut manifest.materials {
                let expansion = material.expansion.as_mut().unwrap();
                (expansion.value, expansion.range) = (0.0, [0.0; 2]);
            }
        });
        let case = (device, case.1, case.2);
        with_model(&case, datum, |model| {
            let small = SmallModel::new(model, SmallOptions::default()).unwrap();
            let Estimate { best, rough } =
                small.settled(&case.0, &loads(&case.0, 310.0, 2.0)).unwrap();
            for (response, settled) in [best, rough] {
                assert!(settled.temperatures[0] > 310.0);
                assert_eq!(response.steady.motions.amax(), 0.0);
                assert!(settled.motions.iter().all(|motion| motion.amax() == 0.0));
            }
        });
    }
}

/// Evidence A: the motions of a device whose states are in the basis are exact. The rougher answer has the states of the first half of the devices, and not those of
/// the others.
#[test]
fn states_of_half_of_the_devices() {
    let case = glued_strips();
    with_model(&case, "left", |model| {
        let fields = any_fields(&model.meshed.mesh, 12);
        let places = Places::new(model.meshed);
        let domain = Domain::new(&case.0);
        let mut state = 1;
        let ends = (1..7).map(|_| domain.at_ends(|| next_bit(&mut state)).unwrap().unwrap());
        let devices: Vec<Device> = std::iter::once(case.0.clone()).chain(ends).collect();
        let numbers = devices
            .iter()
            .map(|one| Numbers::new(&places, one).unwrap());
        let numbers: Vec<_> = numbers.collect();
        let best = Motions::new(model, &numbers, &fields).unwrap();
        let rough = best.first(fields.ncols());
        for (at, numbers) in numbers.iter().enumerate() {
            let [found, other] = [&best, &rough].map(|motions| motions.of(numbers).unwrap());
            let off = (&found - other).amax() / found.amax();
            println!("{at}: {off:.1e}");
            // Seven devices: the first half has four.
            if at < 4 {
                assert!(off < 1e-9);
            } else {
                assert!(off > 1e-5);
            }
        }
    });
}

/// Equations without a solution are an error and not a number.
#[test]
fn no_stiffness_at_all() {
    let case = glued_strips();
    with_model(&case, "left", |model| {
        let fields = any_fields(&model.meshed.mesh, 2);
        let mut numbers = Numbers::new(&Places::new(model.meshed), &case.0).unwrap();
        let motions = Motions::new(model, std::slice::from_ref(&numbers), &fields).unwrap();
        numbers.gives[0] = [0.0; 2];
        numbers.moduli.fill([0.0; 2]);
        let error = motions.of(&numbers).unwrap_err();
        assert!(matches!(
            error,
            FemError::Elasticity(ElasticError::Solve(SolveError::IllConditioned))
        ));
    });
}

/// Evidence A: of two states with the product `1 − δ`, the second pivot is `1 − (1 − δ)² ≈ 2 δ`. Both cases have factors, but in the second one rounding has reached the fourth digit.
/// States of very different sizes are no reason to refuse.
#[test]
fn almost_the_same_state_twice() {
    for (part, is_good) in [(1e-11, true), (1e-13, false)] {
        for size in [1.0, 1e-10] {
            let product = size * (1.0 - part);
            let stiffness = DMatrix::from_row_slice(2, 2, &[1.0, product, product, size * size]);
            assert!(stiffness.clone().cholesky().is_some());
            let found = solvable(stiffness);
            match found {
                Ok((equations, _)) => {
                    assert!(is_good);
                    let pivot = equations.l_dirty()[(1, 1)].powi(2);
                    assert!((pivot / (2.0 * part) - 1.0).abs() < 1e-4);
                }
                Err(error) => {
                    assert!(!is_good);
                    assert!(matches!(
                        error,
                        ElasticError::Solve(SolveError::IllConditioned)
                    ));
                }
            }
        }
    }
}

/// The equations of a device in some fields, for a test.
fn balance_of<T>(
    case: &(Device, MeshMap, Mesh),
    datum: &str,
    fields: &DMatrix<f64>,
    grade: Grade,
    test: impl FnOnce(&Balance<'_>) -> T,
) -> T {
    with_model(case, datum, |model| {
        let forms = Forms::new(model.meshed).unwrap();
        let places = Places::new(model.meshed);
        let numbers = Numbers::new(&places, &case.0).unwrap();
        let devices = std::slice::from_ref(&numbers);
        let matrices = Matrices::new(model, &forms, devices, fields).unwrap();
        test(&Balance::new(&matrices, Arc::new(numbers), grade).unwrap())
    })
}

/// Evidence A: a device that has the temperature of its room everywhere, without a source, neither gets nor gives heat. It settles there, and nothing moves.
#[test]
fn one_temperature_gives_no_heat() {
    for (case, datum) in [(strips(), "left"), (boxes(), "rig")] {
        let mesh = MeshedDevice::new(&case.0, &case.1, &case.2).unwrap().mesh;
        balance_of(
            &case,
            datum,
            &any_fields(&mesh, 6),
            Grade::Best,
            |balance| {
                let reference = balance.uniform(296.15);
                for room in [263.15, 296.15, 333.15] {
                    let loads = loads(&case.0, room, 0.0);
                    let uniform = balance.uniform(room);
                    // Radiation of 1e-2 m² is some watts in each direction.
                    assert!(balance.heat(&uniform, &loads).amax() < 1e-13);
                    let settled = balance.settle(&loads, Some(&reference)).unwrap();
                    let off = (settled - uniform).amax();
                    println!("{room} K: off by {off:.1e}");
                    assert!(off < 1e-9);
                }
            },
        );
    }
}

/// The derivatives of the heat, which Newton's method and the response use, against central differences with the error of their step.
#[test]
fn derivatives_of_the_heat() {
    for (case, datum) in [(strips(), "left"), (boxes(), "rig")] {
        let mesh = MeshedDevice::new(&case.0, &case.1, &case.2).unwrap().mesh;
        for grade in [Grade::Best, Grade::Rough] {
            balance_of(&case, datum, &any_fields(&mesh, 5), grade, |balance| {
                let at = loads(&case.0, 300.0, 1.0);
                let mut state = balance.uniform(305.0);
                for (i, value) in state.iter_mut().enumerate() {
                    *value += 3.0 * libm::sin(1.0 + 2.0 * i as f64);
                }
                let (_, slopes) = balance.heat_and_slopes(&state, &at);
                let size = slopes.unknowns.amax();
                // Smaller than the differences between walls and air, which are some kelvin.
                let errors = [0.2, 0.02].map(|step: f64| {
                    let mut worst = 0.0_f64;
                    for unknown in 0..state.len() {
                        let side = |sign: f64| {
                            let mut moved = state.clone();
                            moved[unknown] += sign * step;
                            balance.heat(&moved, &at)
                        };
                        let slope = (side(1.0) - side(-1.0)) / (2.0 * step);
                        worst = worst.max((slope - slopes.unknowns.column(unknown)).amax() / size);
                    }
                    let side = |sign: f64| {
                        let mut at = at.clone();
                        at.ambient_temperature += sign * step;
                        balance.heat(&state, &at)
                    };
                    let slope = (side(1.0) - side(-1.0)) / (2.0 * step);
                    worst.max((slope - &slopes.room).amax() / size)
                });
                println!("{errors:?}");
                // A tenth of the step has a hundredth of the error.
                assert!(errors[1] < 1e-4 && errors[1] < 0.02 * errors[0]);
            });
        }
    }
}

/// If the fields contain a full solution, the small model finds it. Only radiation is left: for a surface whose temperatures are `δ` from their mean, the model
/// knows `6 T̄² δ²` on average but not where, and not `δ³`. So the error falls at least with the square of the rise of the temperatures, to which `δ` is
/// proportional.
#[test]
fn a_full_solution_in_the_fields() {
    for (case, datum) in [(strips(), "left"), (boxes(), "rig")] {
        with_model(&case, datum, |model| {
            let errors = [1.0, 0.5].map(|factor| {
                let loads = loads(&case.0, ROOM, factor);
                let settled = on_one_thread(|| Ok(model.settled(&loads)?.temperatures)).unwrap();
                let solution = DMatrix::from_vec(settled.len(), 1, settled);
                let forms = Forms::new(model.meshed).unwrap();
                let places = Places::new(model.meshed);
                let numbers = Numbers::new(&places, &case.0).unwrap();
                let fields = main_components(&forms, &numbers, solution, 9).unwrap();
                assert_eq!(fields.ncols(), 2);
                let small =
                    SmallModel::from_fields(model, &forms, std::slice::from_ref(&numbers), &fields)
                        .unwrap();
                let (_, found) = small.settled(&case.0, &loads).unwrap().best;
                let expected = model.full(&loads).unwrap().prediction;
                let warmest = expected.temperatures.iter().copied().fold(0.0, f64::max);
                let off = largest(&found.temperatures, &expected.temperatures);
                println!("off by {off:.1e} K of {:.1} K", warmest - ROOM);
                [off, warmest - ROOM]
            });
            let [[large, high], [small, low]] = errors;
            assert!(large < 1e-4 * high);
            assert!(small < 1.1 * (low / high).powi(2) * large);
        });
    }
}

/// The response per kelvin of the room and per watt of each source, temperatures and motions, and the state under other loads, against the whole mesh. The joint
/// between the strips is given per area, or for all of it.
#[test]
fn response_of_strips() {
    let (device, map, mesh) = strips();
    let mut whole_joint: Value = serde_json::to_value(device.manifest()).unwrap();
    whole_joint["thermal"]["couplings"][2] = json!({
        "kind": "conductance", "id": "bond", "a": "low", "b": "high", "conductance": within(800.0 * 0.06 * 0.01, 0.5)
    });
    let whole_joint = Device::from_json(&whole_joint.to_string()).unwrap();
    for device in [device, whole_joint] {
        let case = (device, map.clone(), mesh.clone());
        with_model(&case, "left", |model| {
            let small = SmallModel::new(model, SmallOptions::default()).unwrap();
            let loads = loads(&case.0, 310.0, 2.0);
            let Estimate {
                best: (response, settled),
                ..
            } = small.settled(&case.0, &loads).unwrap();
            let expected = model.response();
            let off = |found: &DMatrix<f64>, expected: &DMatrix<f64>| {
                // Each load by itself: one kelvin and one watt are no matter of comparison.
                let columns = found.column_iter().zip(expected.column_iter());
                columns
                    .map(|(a, b)| (a - b).amax() / b.amax())
                    .fold(0.0, f64::max)
            };
            let temperatures = off(&response.steady.temperatures, &expected.steady.temperatures);
            let motions = off(&response.steady.motions, &expected.steady.motions);
            let full = model.full(&loads).unwrap().prediction;
            let moved = full.motions.iter().map(Vector6::amax).fold(0.0, f64::max);
            let pairs = settled.motions.iter().zip(&full.motions);
            let under_loads = pairs.map(|(a, b)| (a - b).amax()).fold(0.0, f64::max) / moved;
            println!("response: {temperatures:.1e}, {motions:.1e}; motions: {under_loads:.1e}");
            assert!(temperatures < 1e-3 && motions < 1e-3 && under_loads < 1e-3);
        });
    }
}

/// Without any heat, each wall of a cavity has the temperature of its air up to rounding. The response leaves out the slope of the film there, as on the whole mesh.
#[test]
fn response_of_cold_cavities() {
    let (device, map, mesh) = boxes();
    let device = changed(&device, |manifest| {
        for source in &mut manifest.thermal.sources {
            source.reference_power.value = 0.0;
            source.reference_power.range = [0.0; 2];
        }
    });
    let case = (device, map, mesh);
    with_model(&case, "rig", |model| {
        let small = SmallModel::new(model, SmallOptions::default()).unwrap();
        let found = small.response(&case.0).unwrap().best.steady.temperatures;
        let expected = &model.response().steady.temperatures;
        let off = (&found - expected).amax() / expected.amax();
        println!("{off:.1e}");
        assert!(off < 1e-3);
    });
}

fn largest(one: &[f64], other: &[f64]) -> f64 {
    assert_eq!(one.len(), other.len());
    let pairs = one.iter().zip(other);
    pairs.map(|(a, b)| (a - b).abs()).fold(0.0, f64::max)
}
