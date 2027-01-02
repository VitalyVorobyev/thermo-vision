//! Joints that give way, against closed forms.

mod common;

use common::map as map_of;
use common::pocket::{EDGE, OF_BLOCK, OF_WALLS, WALL, layer, of_top, pocket, pocket_data, sliding};
use common::*;
use serde_json::{Value, json};
use thermo_fem::mesh::{Mesh, Triangles};
use thermo_vision_device::Device;
use thermo_vision_fem::{FemError, MeshMap, MeshedDevice, MeshedModel};
use thermo_vision_graph::ThermalResponse;

fn response(case: &(Device, MeshMap, Mesh), datum: &str) -> Result<ThermalResponse, FemError> {
    let meshed = MeshedDevice::new(&case.0, &case.1, &case.2)?;
    Ok(MeshedModel::new(&meshed, datum)?.response().clone())
}

/// Motion of the block against the walls per kelvin if both expand as if they were alone. The planes through the corner stay where they are.
fn free() -> [f64; 3] {
    let below = [(EDGE - WALL) / 2.0, (EDGE - WALL) / 2.0, -WALL];
    let top = [EDGE / 2.0, EDGE / 2.0, EDGE];
    std::array::from_fn(|i| OF_BLOCK * top[i] - OF_WALLS * below[i])
}

/// Largest deviation from a motion without a turn, as a part of it.
fn off(found: [f64; 6], expected: [f64; 3]) -> f64 {
    let size = expected
        .iter()
        .fold(0.0_f64, |size, way| size.max(way.abs()));
    let turns = found[..3].iter().map(|turn| turn.abs() * EDGE);
    let ways = found[3..].iter().zip(expected);
    let ways = ways.map(|(way, expected)| (way - expected).abs());
    turns.chain(ways).fold(0.0, f64::max) / size
}

/// Evidence A: a block that slides on three flat walls at right angles has no stress at any one temperature, whatever it and the walls expand. Each grows from the corner
/// by `α ΔT x`. Bonded, they hold each other back.
#[test]
fn a_block_slides_in_a_corner() {
    let of = |holds: Option<&Value>| of_top(&response(&pocket(holds, false), "rig").unwrap());
    let slides = off(of(Some(&sliding())), free());
    let bonded = off(of(None), free());
    println!("sliding: {slides:.1e} off; bonded: {bonded:.2}");
    // Exact in the elements, so only the rounding of a solution with a stiff joint is left.
    assert!(slides < 1e-9);
    assert!(bonded > 0.05);
}

/// A layer that is stiff along its normal and soft along its faces lets the block slide, and one that is stiff in both ways bonds it. What is left falls in
/// proportion to the distance of the stiffness from its limit.
#[test]
fn limits_of_a_layer() {
    let of = |holds: &Value| of_top(&response(&pocket(Some(holds), false), "rig").unwrap());
    let soft = [1e9, 1e8].map(|tangential| off(of(&layer(1e14, tangential)), free()));
    let bonded = of_top(&response(&pocket(None, false), "rig").unwrap());
    let stiff = [1e15, 1e16].map(|stiffness| {
        let found = of(&layer(stiffness, stiffness));
        let apart = (0..6).map(|i| (found[i] - bonded[i]).abs() * if i < 3 { EDGE } else { 1.0 });
        apart.fold(0.0, f64::max) / bonded[5]
    });
    println!("soft {soft:?}, stiff {stiff:?}");
    // The first one is not quite near enough for the exact proportion.
    for [far, near] in [soft, stiff] {
        assert!(near < 1e-4);
        assert!((0.09..0.13).contains(&(near / far)), "{}", near / far);
    }
}

/// A plate of a circuit board between two of aluminium, glued on both sides, with Poisson's ratios of zero. So nothing bends, and the length and the width do not know of each
/// other.
fn sandwich(tangential: f64) -> (Device, MeshMap, Mesh) {
    let (long, wide) = (2.0 * HALF, 0.004);
    let plate = |id: &str, expansion: f64, modulus: f64| {
        let mut metal = metal(id, K, expansion);
        metal["elastic_modulus"] = exact(modulus);
        metal["poisson_ratio"] = exact(0.0);
        metal
    };
    let glue = |id: &str, other: &str| {
        json!({ "kind": "contact", "id": id, "a": "board", "b": other, "coefficient": exact(1e4),
            "area": long * wide, "holds": layer(1e15, tangential) })
    };
    let device = device(
        json!([
            plate("laminate", BOARD.2, BOARD.0),
            plate("aluminium", PLATE.2, PLATE.0)
        ]),
        json!([
            part("board", "laminate", [long, wide, 2.0 * BOARD.1]),
            part("below", "aluminium", [long, wide, PLATE.1]),
            part("above", "aluminium", [long, wide, PLATE.1])
        ]),
        [
            json!([
                node("board", "board", long),
                node("below", "below", long),
                node("above", "above", long)
            ]),
            json!([
                air("air", "below", long * wide, given(10.0), 0.0),
                glue("lower", "below"),
                glue("upper", "above")
            ]),
            json!([]),
        ],
        json!({ "base": "left", "frames": [{ "id": "left", "part": "board" }, { "id": "right", "part": "board" }],
            "links": [link("board", "left", "right", [long, 0.0, 0.0], &["board"], Value::Null)] }),
    );
    let map = map(&json!({
        "version": 1, "mesh_frame": "left",
        "parts": [{ "part": "board", "region": "board" }, { "part": "below", "region": "below" }, { "part": "above", "region": "above" }],
        "couplings": [{ "coupling": "air", "surface": "bottom" }, { "coupling": "lower", "surface": "lower" }, { "coupling": "upper", "surface": "upper" }],
        "sources": [], "nodes": [], "left_out": { "nodes": ["board", "below", "above"] },
        "frames": [{ "frame": "left", "surface": "left" }, { "frame": "right", "surface": "right" }]
    }));
    let of_board = ([-1.0, -1.0, -BOARD.1 - 1e-9], [1.0, 1.0, BOARD.1 + 1e-9]);
    let outside = BOARD.1 + PLATE.1;
    let mesh = mesh(
        [
            &steps(0.0, long, 50),
            &steps(-0.5 * wide, 0.5 * wide, 1),
            &[-outside, -BOARD.1, 0.0, BOARD.1, outside],
        ],
        &[
            Block("below", LOW, [1.0, 1.0, -BOARD.1]),
            Block("above", [-1.0, -1.0, BOARD.1], HIGH),
            Block("board", LOW, HIGH),
        ],
        &[
            Plane("bottom", 2, -outside, LOW, HIGH),
            Plane("lower", 2, -BOARD.1, LOW, HIGH),
            Plane("upper", 2, BOARD.1, LOW, HIGH),
            Plane("left", 0, 0.0, of_board.0, of_board.1),
            Plane("right", 0, long, of_board.0, of_board.1),
        ],
    );
    (device, map, mesh)
}

/// Half of the length of the plates in metres.
const HALF: f64 = 0.05;
/// Young's modulus in Pa, half of the thickness of the board or the thickness of a plate in m, expansion in 1/K.
const BOARD: (f64, f64, f64) = (16.9e9, 0.8e-3, 13.5e-6);
const PLATE: (f64, f64, f64) = (70e9, 2.0e-3, 24e-6);

/// Evidence A: shear lag after Volkersen with thermal expansion (Chen and Nelson 1979, Eqs. 12 to 14). With `S = E t` of the plate and of half of the board and
/// `β² = kₜ (1/S₁ + 1/S₂)`, the plates slip by `δ = (α₂ − α₁) ΔT tanh(β ℓ) / β` at the end. From the balance of the forces, the end of the board moves by
/// `ℓ ΔT (S₁ α₁ + S₂ α₂) / (S₁ + S₂) − δ S₂ / (S₁ + S₂)`.
#[test]
fn a_glued_board_between_plates() {
    let (one, two) = (BOARD.0 * BOARD.1, PLATE.0 * PLATE.1);
    for tangential in [1e9, 1e10] {
        let beta = (tangential * (1.0 / one + 1.0 / two)).sqrt();
        let slip = (PLATE.2 - BOARD.2) * (beta * HALF).tanh() / beta;
        let end = (HALF * (one * BOARD.2 + two * PLATE.2) - slip * two) / (one + two);
        let found = of_top(&response(&sandwich(tangential), "left").unwrap());
        // Between both limits, free and bonded.
        let range = HALF * (PLATE.2 - BOARD.2) * two / (one + two);
        let error = (0.5 * found[3] - end) / range;
        println!(
            "{tangential:e}: {:.5} µm/K, closed form {:.5}, {error:.1e} of the range",
            0.5e6 * found[3],
            1e6 * end
        );
        // The closed form leaves out the shear of the plates, which adds t/(3 G) of each to the compliance 1/kₜ of the glue.
        let shear = tangential * 2.0 / 3.0 * (BOARD.1 / BOARD.0 + PLATE.1 / PLATE.0);
        println!("   shear of the plates: {shear:.1e}");
        assert!(error.abs() < shear);
    }
}

/// Evidence A: a shaft that can turn must not be held by its mesh. So nothing slides on a curved face, however little it is curved. Rounding of a mesh file is not a curve,
/// and a layer may have any shape.
#[test]
fn sliding_needs_a_flat_face() {
    let bent = |holds: &Value, by: f64| {
        let (device, map, mut data) = pocket_data(Some(holds), false);
        for [x, y, _] in &mut data.nodes {
            // All planes across x become parts of a wide cylinder.
            *x += by * (*y / EDGE).powi(2);
        }
        response(&(device, map, Mesh::new(data).unwrap()), "rig")
    };
    assert!(bent(&sliding(), 1e-9 * EDGE).is_ok());
    match bent(&sliding(), 1e-4 * EDGE) {
        Err(FemError::SlidesOnCurve {
            coupling, angle, ..
        }) => {
            assert_eq!(coupling, "x");
            // The slope goes from 0 to 2e-4 rad, so its ends are 1e-4 from the mean. The last sample is not quite at the end.
            assert!((0.9e-4..1.0e-4).contains(&angle), "{angle:e}");
        }
        other => panic!("{other:?}"),
    }
    assert!(bent(&layer(1e13, 1e12), 1e-4 * EDGE).is_ok());
}

/// Two parallel faces, as of a slot, are two couplings. As one, they would have no normal.
#[test]
fn a_slot_is_no_flat_face() {
    assert!(response(&pocket(Some(&sliding()), true), "rig").is_ok());
    let (device, map, mut data) = pocket_data(Some(&sliding()), true);
    let (_, far) = data.surfaces.pop().unwrap();
    let (_, x) = data
        .surfaces
        .iter_mut()
        .find(|(name, _)| name == "x")
        .unwrap();
    if let (Triangles::Tri6(x), Triangles::Tri6(far)) = (x, far) {
        x.extend(far);
    }
    let mut document = serde_json::to_value(&map).unwrap();
    document["couplings"].as_array_mut().unwrap().pop();
    document["left_out"]["couplings"] = json!(["far"]);
    let case = (device, map_of(&document), Mesh::new(data).unwrap());
    let error = response(&case, "rig").unwrap_err();
    assert!(matches!(error, FemError::SlidesOnCurve { .. }), "{error}");
}
