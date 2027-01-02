//! Parts of the small model that cannot be reached from outside. Agreement with the mesh is a cross-check inside of this library, not evidence.

use nalgebra::{DMatrix, DVector, Vector6};
use serde_json::{Value, json};
use thermo_fem::mesh::Mesh;
use thermo_vision_device::Manifest;

use super::*;
use crate::common::row::{BOTH, DENSITY, HEAT, many_walls, natural, row};
use crate::common::*;
use crate::one_thread::on_one_thread;
use crate::small::motion::Motions;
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

/// The motions of any field by reciprocity are those of an elastic solution for this field.
#[test]
fn motions_of_the_solver() {
    with_model(&strips(), "left", |model| {
        let fields = any_fields(&model.meshed.mesh, 4);
        let places = Places::new(model.meshed);
        let motions = Motions::new(model, &places.materials(), &fields).unwrap();
        let expansions = [12e-6, 23e-6];
        let found = motions
            .of(model.meshed.device, &expansions, Grade::Best)
            .unwrap();
        for (field, found) in fields.column_iter().zip(found.column_iter()) {
            let expected = on_one_thread(|| model.motions(field.as_slice()))
                .unwrap()
                .relative;
            let expected =
                DVector::from_iterator(12, expected.iter().flat_map(|m| m.iter().copied()));
            let off = (found - &expected).amax();
            println!("{off:.1e} of {:.1e}", expected.amax());
            // Two solutions of the same system, whose condition is about 1e5 for strips of this shape.
            assert!(off < 1e-11 * expected.amax());
        }
    });
}

/// With the derivative in the elastic moduli, an error of the second order is left: half of the change leaves a quarter of it.
#[test]
fn derivative_in_the_moduli() {
    let case = strips();
    let fields = any_fields(
        &MeshedDevice::new(&case.0, &case.1, &case.2).unwrap().mesh,
        4,
    );
    let places = with_model(&case, "left", |model| Places::new(model.meshed));
    let motions = with_model(&case, "left", |model| {
        Motions::new(model, &places.materials(), &fields).unwrap()
    });
    for (material, is_young) in [(0, true), (1, true), (0, false), (1, false)] {
        let error = |change: f64| {
            let other = changed(&case.0, |manifest| {
                let material = &mut manifest.materials[material];
                let modulus = if is_young {
                    &mut material.elastic_modulus
                } else {
                    &mut material.poisson_ratio
                };
                let modulus = modulus.as_mut().unwrap();
                modulus.value *= 1.0 + change;
                modulus.range = [modulus.value; 2];
            });
            let numbers = Numbers::new(&places, &other).unwrap();
            let exact = with_model(
                &(other.clone(), case.1.clone(), case.2.clone()),
                "left",
                |model| Motions::new(model, &places.materials(), &fields).unwrap(),
            );
            let exact = exact.of(&other, &numbers.expansions, Grade::Best).unwrap();
            let [best, rough] = [Grade::Best, Grade::Rough].map(|grade| {
                (motions.of(&other, &numbers.expansions, grade).unwrap() - &exact).amax()
                    / exact.amax()
            });
            [best, rough]
        };
        let [whole, half] = [0.2, 0.1].map(error);
        println!("{whole:?} {half:?}");
        for (whole, half) in whole.iter().zip(half) {
            assert!(*whole < 0.02);
            assert!((3.0..5.0).contains(&(whole / half)), "{}", whole / half);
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
        let matrices = Matrices::new(model, &forms, &places.materials(), fields).unwrap();
        let numbers = Numbers::new(&places, &case.0).unwrap();
        test(&Balance::new(&matrices, Arc::new(numbers), &case.0, grade).unwrap())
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
                let small = SmallModel::from_fields(model, &forms, &fields).unwrap();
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
