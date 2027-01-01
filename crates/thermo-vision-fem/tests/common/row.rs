//! Blocks in a row along x, for devices with cavities. What faces a cavity follows from areas only, so its walls can lie anywhere.

use serde_json::{Value, json};
use thermo_fem::mesh::Mesh;
use thermo_vision_device::Device;
use thermo_vision_fem::MeshMap;

use super::*;

pub const WIDTH: f64 = 0.02;
pub const SIGMA: f64 = 5.670_374_419e-8;
pub const THICKNESS: f64 = 0.004;

/// A surface of a block, towards a cavity or, without one, the room.
#[derive(Debug, Clone)]
pub struct Skin {
    /// `bottom` and `top` are as wide as the block, `front` and `back` as high.
    pub side: &'static str,
    pub to: Option<&'static str>,
    pub film: Value,
    pub emissivity: f64,
    pub wall: Option<&'static str>,
}

pub fn skin(side: &'static str, to: Option<&'static str>, film: Value, emissivity: f64) -> Skin {
    Skin {
        side,
        to,
        film,
        emissivity,
        wall: None,
    }
}

/// A block with a node `body0`, `body1` and so on and a heater `heater0` in its whole volume.
#[derive(Debug, Clone)]
pub struct Body {
    pub length: f64,
    pub conductivity: f64,
    pub power: f64,
    pub skins: Vec<Skin>,
}

/// Any number so large that a block of a few centimetres has one temperature.
pub const ONE_TEMPERATURE: f64 = 1e6;

pub fn body(length: f64, power: f64, skins: Vec<Skin>) -> Body {
    Body {
        length,
        conductivity: ONE_TEMPERATURE,
        power,
        skins,
    }
}

pub const DENSITY: f64 = 2700.0;
pub const HEAT: f64 = 900.0;

/// Heat capacity of a block in J/K.
pub fn stored_by(body: &Body) -> f64 {
    DENSITY * HEAT * body.length * WIDTH * THICKNESS
}

pub fn area_of(body: &Body, side: &str) -> f64 {
    match side {
        "bottom" | "top" => body.length * WIDTH,
        _ => body.length * THICKNESS,
    }
}

/// The device, its map and its mesh. Neighbours touch, but hardly any heat crosses. `cells` are those of a block along x and across its thickness.
pub fn row(
    bodies: &[Body],
    cavities: &[(&str, f64)],
    cells: [usize; 2],
) -> (Device, MeshMap, Mesh) {
    let name = |kind: &str, index: usize| format!("{kind}{index}");
    let (mut materials, mut parts, mut nodes, mut couplings, mut sources) =
        (vec![], vec![], vec![], vec![], vec![]);
    let (mut regions, mut places, mut nodes_in, mut sources_in) = (vec![], vec![], vec![], vec![]);
    let (mut along, mut ranges) = (vec![], vec![]);
    let mut start = 0.0;
    for (i, body) in bodies.iter().enumerate() {
        let end = start + body.length;
        let mut material = metal(&name("metal", i), body.conductivity, ALPHA);
        material["density"] = exact(DENSITY);
        material["specific_heat"] = exact(HEAT);
        materials.push(material);
        parts.push(part(
            &name("part", i),
            &name("metal", i),
            [body.length, WIDTH, THICKNESS],
        ));
        nodes.push(node(&name("body", i), &name("part", i), body.length));
        sources.push(source(&name("heater", i), &name("body", i), body.power));
        regions.push(json!({ "part": name("part", i), "region": name("region", i) }));
        nodes_in.push(json!({ "node": name("body", i), "place": in_region(&name("region", i)) }));
        sources_in
            .push(json!({ "source": name("heater", i), "place": in_region(&name("region", i)) }));
        for skin in &body.skins {
            let id = format!("{}{i}", skin.side);
            let mut coupling = air(
                &id,
                &name("body", i),
                area_of(body, skin.side),
                skin.film.clone(),
                skin.emissivity,
            );
            if let Some(to) = skin.to {
                coupling["to"] = json!(to);
            }
            if let Some(wall) = skin.wall {
                coupling["wall"] = json!(wall);
            }
            couplings.push(coupling);
            places.push(json!({ "coupling": id, "surface": id }));
        }
        if i > 0 {
            let id = name("joint", i);
            couplings.push(
                json!({ "kind": "contact", "id": id, "a": name("body", i - 1), "b": name("body", i),
                "coefficient": exact(1e-12), "area": WIDTH * THICKNESS }),
            );
            places.push(json!({ "coupling": id, "surface": id }));
        }
        along.push(steps(start, end, cells[0]));
        ranges.push((start, end));
        start = end;
    }
    nodes.extend(
        cavities.iter().map(
            |(id, volume)| json!({ "id": id, "body": { "kind": "cavity", "volume": volume } }),
        ),
    );
    let device = device(
        json!(materials),
        json!(parts),
        [json!(nodes), json!(couplings), json!(sources)],
        json!({ "base": "rig", "frames": [{ "id": "rig", "part": "part0" }], "links": [] }),
    );
    let map = map(&json!({
        "version": 1, "mesh_frame": "rig", "parts": regions, "couplings": places, "sources": sources_in,
        "nodes": nodes_in, "frames": [{ "frame": "rig", "surface": "end" }]
    }));

    let mut names = vec![];
    for (i, (body, &(from, to))) in bodies.iter().zip(&ranges).enumerate() {
        for skin in &body.skins {
            let (axis, at) = match skin.side {
                "bottom" => (2, 0.0),
                "top" => (2, THICKNESS),
                "front" => (1, 0.0),
                "back" => (1, WIDTH),
                other => panic!("no side {other}"),
            };
            names.push((
                format!("{}{i}", skin.side),
                axis,
                at,
                [from, -1.0, -1.0],
                [to, 1.0, 1.0],
            ));
        }
        if i > 0 {
            names.push((name("joint", i), 0, from, LOW, HIGH));
        }
    }
    names.push(("end".into(), 0, 0.0, LOW, HIGH));
    let planes: Vec<Plane> = names
        .iter()
        .map(|(name, axis, at, low, high)| Plane(name, *axis, *at, *low, *high))
        .collect();
    let region_names: Vec<String> = (0..bodies.len()).map(|i| name("region", i)).collect();
    let blocks: Vec<Block> = region_names
        .iter()
        .zip(&ranges)
        .map(|(name, &(from, to))| Block(name, [from, -1.0, -1.0], [to, 1.0, 1.0]))
        .collect();
    let mesh = mesh(
        [
            &join(&along),
            &steps(0.0, WIDTH, 2),
            &steps(0.0, THICKNESS, cells[1]),
        ],
        &blocks,
        &planes,
    );
    (device, map, mesh)
}

/// Natural convection on a low wall.
pub fn natural(factor: f64) -> Value {
    json!({ "kind": "natural", "height": 0.03, "factor": exact(factor) })
}

fn piece(mut of: Skin, wall: &'static str) -> Skin {
    of.wall = Some(wall);
    of
}

/// A box whose lid is in two pieces, with a board in it that has both of its sides in the box. Its back wall is thick and closes a second cavity, in
/// which a body has no other way for its heat. Every film is natural convection, and every surface has an emissivity of its own.
pub fn many_walls(conductivity: f64) -> Vec<Body> {
    let (near, far) = (Some("box"), Some("back_room"));
    let mut bodies = vec![
        body(
            0.03,
            0.3,
            vec![
                skin("bottom", near, natural(0.9), 0.85),
                skin("top", near, natural(1.3), 0.4),
            ],
        ),
        body(
            0.02,
            0.0,
            vec![
                piece(skin("bottom", near, natural(0.7), 0.95), "lid"),
                skin("top", None, natural(1.0), 0.9),
            ],
        ),
        body(
            0.04,
            0.05,
            vec![
                piece(skin("bottom", near, natural(0.7), 0.2), "lid"),
                skin("top", None, natural(1.2), 0.6),
            ],
        ),
        body(
            0.03,
            0.0,
            vec![
                skin("bottom", near, natural(1.0), 0.1),
                skin("top", far, natural(1.0), 0.7),
                skin("front", None, given(20.0), 0.3),
            ],
        ),
        body(0.02, 0.1, vec![skin("top", far, natural(1.1), 0.5)]),
    ];
    bodies
        .iter_mut()
        .for_each(|body| body.conductivity = conductivity);
    bodies
}

pub const BOTH: [(&str, f64); 2] = [("box", 1e-5), ("back_room", 1e-6)];
