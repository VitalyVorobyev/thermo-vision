//! Blocks that other parts hold by flat faces.

use serde_json::{Value, json};
use thermo_fem::mesh::{Mesh, MeshData};
use thermo_vision_device::Device;
use thermo_vision_fem::MeshMap;

use super::*;

/// Edge of the block and thickness of the walls around it, in metres.
pub const EDGE: f64 = 0.02;
pub const WALL: f64 = 0.004;
/// Expansion of the block and of the walls in 1/K.
pub const OF_BLOCK: f64 = 23e-6;
pub const OF_WALLS: f64 = 9e-6;

/// A contact between the nodes `walls` and `block` that holds them in some way, or that bonds them.
pub fn joint(id: &str, area: f64, holds: Option<&Value>) -> Value {
    let mut joint = json!({ "kind": "contact", "id": id, "a": "walls", "b": "block", "coefficient": exact(3000.0), "area": area });
    if let Some(holds) = holds {
        joint["holds"] = holds.clone();
    }
    joint
}

pub fn sliding() -> Value {
    json!({ "kind": "sliding" })
}

pub fn layer(normal: f64, tangential: f64) -> Value {
    json!({ "kind": "layer", "normal": exact(normal), "tangential": exact(tangential) })
}

/// A cube in a corner of three walls, which are one part. If it is `closed`, a fourth wall is opposite to the first one, and the block fits between them. The origin is
/// the corner. The walls have a frame on their lower side, and the block one on its top, each in the centre of its face.
pub fn pocket(holds: Option<&Value>, closed: bool) -> (Device, MeshMap, Mesh) {
    let (device, map, data) = pocket_data(holds, closed);
    (
        device,
        map,
        Mesh::new(data).expect("the blocks fit together"),
    )
}

/// The same with a mesh that can be changed.
pub fn pocket_data(holds: Option<&Value>, closed: bool) -> (Device, MeshMap, MeshData) {
    let area = EDGE * EDGE;
    let end = if closed { EDGE + WALL } else { EDGE };
    let below = [(end - WALL) / 2.0, (EDGE - WALL) / 2.0, -WALL];
    let top = [EDGE / 2.0, EDGE / 2.0, EDGE];
    let mut names = vec!["x", "y", "z"];
    if closed {
        names.push("far");
    }
    let mut couplings = vec![
        air(
            "air",
            "walls",
            (end + WALL) * (EDGE + WALL),
            given(10.0),
            0.0,
        ),
        air("top_air", "block", area, given(25.0), 0.0),
    ];
    couplings.extend(names.iter().map(|id| joint(id, area, holds)));
    let mut steel = metal("steel", 15.0, OF_WALLS);
    steel["elastic_modulus"] = exact(200e9);
    steel["poisson_ratio"] = exact(0.28);
    let to = |way: [f64; 3], sign: f64| way.map(|way| sign * way);
    let device = device(
        json!([metal("metal", K, OF_BLOCK), steel]),
        json!([part("block", "metal", [EDGE; 3]),
            { "id": "walls", "material": "steel", "shape": { "kind": "irregular", "volume":
                (end + WALL) * (EDGE + WALL).powi(2) - EDGE.powi(3), "length": end + WALL, "thickness": WALL } }]),
        [
            json!([node("walls", "walls", EDGE), node("block", "block", EDGE)]),
            json!(couplings),
            json!([source("heater", "block", 2.0)]),
        ],
        json!({ "base": "rig", "frames": [{ "id": "rig", "part": "walls" }, { "id": "corner", "part": "walls" },
                { "id": "block_corner", "part": "block" }, { "id": "top", "part": "block" }],
            "links": [link("through_walls", "rig", "corner", to(below, -1.0), &["walls"], Value::Null),
                link("through_block", "block_corner", "top", top, &["block"], Value::Null)],
            "joints": [{ "id": "corner", "a": "corner", "b": "block_corner", "released": false }] }),
    );
    let places = names
        .iter()
        .map(|id| json!({ "coupling": id, "surface": id }));
    let air = [("air", "below"), ("top_air", "top")]
        .map(|(id, surface)| json!({ "coupling": id, "surface": surface }));
    let map = map(&json!({
        "version": 1, "mesh_frame": "corner",
        "parts": [{ "part": "walls", "region": "walls" }, { "part": "block", "region": "cube" }],
        "couplings": air.into_iter().chain(places).collect::<Vec<_>>(),
        "sources": [{ "source": "heater", "place": in_region("cube") }],
        "nodes": [{ "node": "walls", "place": in_region("walls") }, { "node": "block", "place": in_region("cube") }],
        "frames": [{ "frame": "rig", "surface": "below" }, { "frame": "top", "surface": "top" }],
        "left_out": { "frames": ["corner", "block_corner"] }
    }));
    let y = join(&[steps(-WALL, 0.0, 1), steps(0.0, EDGE, 3)]);
    let mut x = y.clone();
    if closed {
        x.push(end);
    }
    let cube = ([-1e-9; 3], [EDGE + 1e-9; 3]);
    let mut planes = vec![
        Plane("below", 2, -WALL, LOW, HIGH),
        Plane("top", 2, EDGE, cube.0, cube.1),
        Plane("x", 0, 0.0, cube.0, cube.1),
        Plane("y", 1, 0.0, cube.0, cube.1),
        Plane("z", 2, 0.0, cube.0, cube.1),
    ];
    if closed {
        planes.push(Plane("far", 0, EDGE, cube.0, cube.1));
    }
    let mesh = mesh_data(
        [&x, &y, &y],
        &[
            Block("cube", [0.0; 3], [EDGE; 3]),
            Block("walls", LOW, HIGH),
        ],
        &planes,
    );
    (device, map, mesh)
}

/// Motion of the last frame for one kelvin more in the room.
pub fn of_top(response: &thermo_vision_graph::ThermalResponse) -> [f64; 6] {
    let motions = &response.steady.motions;
    std::array::from_fn(|i| motions[(motions.nrows() - 6 + i, 0)])
}
