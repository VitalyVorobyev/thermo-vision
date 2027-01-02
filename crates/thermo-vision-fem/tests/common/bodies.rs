//! Devices of blocks that touch, each part of a metal of its own.

use serde_json::{Value, json};
use thermo_fem::mesh::{Mesh, MeshData};
use thermo_fem::surface::SurfaceView;
use thermo_vision_device::Device;
use thermo_vision_fem::{FemError, MeshMap, MeshedDevice, MeshedModel};

use super::pocket::sliding;
use super::*;

/// Young's modulus of steel in Pa.
pub const STEEL: f64 = 200e9;
/// Takes in the ends of a box in spite of rounding.
pub const NEAR: f64 = 1e-9;

/// A part: Young's modulus in Pa, expansion in 1/K, and the boxes `[low, high]` it consists of. Where two parts overlap, the first one counts.
pub struct Body {
    pub id: &'static str,
    pub modulus: f64,
    pub expansion: f64,
    pub boxes: Vec<([f64; 3], [f64; 3])>,
}

/// A contact between two parts on a plane, which gives it its name.
pub struct Contact {
    pub parts: [&'static str; 2],
    pub place: Plane<'static>,
    pub holds: Option<Value>,
    pub left_out: bool,
}

pub fn contact(parts: [&'static str; 2], place: Plane<'static>, holds: Option<Value>) -> Contact {
    Contact {
        parts,
        place,
        holds,
        left_out: false,
    }
}

pub struct Case {
    pub device: Device,
    pub map: MeshMap,
    pub data: MeshData,
}

/// `frames` are faces of parts, and each frame is in the centre of its face. Air blows on the first one.
pub fn assembly(
    planes: [&[f64]; 3],
    bodies: &[Body],
    contacts: &[Contact],
    frames: &[(&str, Plane)],
) -> Case {
    let blocks: Vec<Block> = bodies
        .iter()
        .flat_map(|body| {
            body.boxes
                .iter()
                .map(|&(low, high)| Block(body.id, low, high))
        })
        .collect();
    let in_map = || contacts.iter().filter(|contact| !contact.left_out);
    let places = in_map().map(|contact| &contact.place);
    let surfaces: Vec<Plane> = places
        .chain(frames.iter().map(|(_, place)| place))
        .map(|&Plane(name, axis, at, low, high)| Plane(name, axis, at, low, high))
        .collect();
    let mut data = mesh_data(planes, &blocks, &surfaces);
    // All boxes of a part are one region.
    let mut regions: Vec<(String, Vec<usize>)> = Vec::new();
    for (name, elements) in std::mem::take(&mut data.regions) {
        match regions.iter_mut().find(|(known, _)| *known == name) {
            Some((_, all)) => all.extend(elements),
            None => regions.push((name, elements)),
        }
    }
    data.regions = regions;
    let whole = Mesh::new(data.clone()).expect("the blocks fit together");
    let area = |name: &str| {
        whole
            .surface(name)
            .map_or(1e-4, |surface| whole.area(surface))
    };

    let origin = |part: &str| format!("origin_of_{part}");
    let (mut all_frames, mut links, mut joints) = (Vec::new(), Vec::new(), Vec::new());
    for body in bodies {
        all_frames.push(json!({ "id": origin(body.id), "part": body.id }));
        if body.id != bodies[0].id {
            joints.push(
                json!({ "id": format!("with_{}", body.id), "a": origin(bodies[0].id),
                "b": origin(body.id), "released": false }),
            );
        }
    }
    for (part, place) in frames {
        all_frames.push(json!({ "id": place.0, "part": part }));
        links.push(link(
            &format!("to_{}", place.0),
            &origin(part),
            place.0,
            centre(&whole, place.0),
            &[part],
            Value::Null,
        ));
    }
    let materials = bodies.iter().map(|body| {
        let mut metal = metal(body.id, K, body.expansion);
        metal["elastic_modulus"] = exact(body.modulus);
        metal
    });
    let parts = bodies.iter().map(|body| {
        let volume = whole.volume(whole.region(body.id).expect("it has blocks"));
        json!({ "id": body.id, "material": body.id,
            "shape": { "kind": "irregular", "volume": volume, "length": 0.5, "thickness": 2e-5 } })
    });
    let couplings = contacts.iter().map(|contact| {
        let [a, b] = contact.parts;
        let mut coupling = json!({ "kind": "contact", "id": contact.place.0, "a": a, "b": b,
            "coefficient": exact(1e4), "area": area(contact.place.0) });
        if let Some(holds) = &contact.holds {
            coupling["holds"] = holds.clone();
        }
        coupling
    });
    let first = &frames[0];
    let device = device(
        materials.collect(),
        parts.collect(),
        [
            bodies
                .iter()
                .map(|body| node(body.id, body.id, 0.05))
                .collect(),
            couplings
                .chain([air("air", first.0, area(first.1.0), given(20.0), 0.0)])
                .collect(),
            json!([]),
        ],
        json!({ "base": origin(bodies[0].id), "frames": all_frames, "links": links, "joints": joints }),
    );
    let place = |id: &str, surface: &str| json!({ "coupling": id, "surface": surface });
    let map = map(&json!({
        "version": 1, "mesh_frame": origin(bodies[0].id),
        "parts": bodies.iter().map(|body| json!({ "part": body.id, "region": body.id })).collect::<Vec<_>>(),
        "couplings": in_map().map(|contact| place(contact.place.0, contact.place.0))
            .chain([place("air", first.1.0)]).collect::<Vec<_>>(),
        "sources": [],
        "nodes": bodies.iter().map(|body| json!({ "node": body.id, "place": in_region(body.id) })).collect::<Vec<_>>(),
        "frames": frames.iter().map(|(_, place)| json!({ "frame": place.0, "surface": place.0 })).collect::<Vec<_>>(),
        "left_out": { "frames": bodies.iter().map(|body| origin(body.id)).collect::<Vec<_>>(),
            "couplings": contacts.iter().filter(|contact| contact.left_out).map(|contact| contact.place.0).collect::<Vec<_>>() }
    }));
    Case { device, map, data }
}

/// The centre of a surface.
pub fn centre(mesh: &Mesh, name: &str) -> [f64; 3] {
    let view = SurfaceView::new(mesh, name).expect("it is in the mesh");
    let samples = view.samples();
    let area: f64 = samples.iter().map(|sample| sample.area).sum();
    std::array::from_fn(|i| {
        let moments = samples
            .iter()
            .map(|sample| sample.area * sample.position[i]);
        moments.sum::<f64>() / area
    })
}

impl Case {
    pub fn mesh(&self) -> Mesh {
        Mesh::new(self.data.clone()).expect("the blocks fit together")
    }

    /// Motions of all frames against the first one per kelvin of the room, three turns in rad and three ways in m each.
    pub fn motions(&self) -> Result<Vec<f64>, FemError> {
        let mesh = self.mesh();
        let meshed = MeshedDevice::new(&self.device, &self.map, &mesh)?;
        let frames = &self
            .device
            .manifest()
            .mechanics
            .as_ref()
            .expect("it has frames")
            .frames;
        let faces = &self.map.frames;
        let first = frames.iter().find(|frame| frame.id == faces[0].frame);
        let model = MeshedModel::new(&meshed, &first.expect("it has one").id)?;
        Ok(model
            .response()
            .steady
            .motions
            .column(0)
            .iter()
            .copied()
            .collect())
    }

    /// Moves every node by up to `size` in each direction, without a pattern.
    pub fn shaken(mut self, size: f64) -> Self {
        let mut state = 1_u64;
        for value in self.data.nodes.iter_mut().flatten() {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            *value += size * ((state >> 32) as f64 / f64::from(1_u32 << 31) - 1.0);
        }
        self
    }
}

/// Two steel plates of 50 mm x 50 mm x 10 mm at the end of a flexure that is 12.5 mm wide, 40 mm long and `thin`. The plates are bonded along one edge and slide on the rest. The
/// expansions in 1/K are that of the lower plate with its flexure and that of the upper one.
pub fn on_a_flexure(thin: f64, [of_base, of_plate]: [f64; 2]) -> Case {
    let (root, end, bonded) = (0.01, 0.05, 0.0625);
    let x = join(&[vec![0.0], steps(root, end, 16), steps(end, 0.1, 4)]);
    assembly(
        [&x, &steps(0.0, 0.05, 4), &[-0.01, 0.0, thin, 0.01, 0.02]],
        &[
            Body {
                id: "base",
                modulus: STEEL,
                expansion: of_base,
                boxes: vec![
                    ([0.0, 0.0, -1.0], [root, 1.0, 0.01]),
                    ([root, 0.0125, 0.0], [end, 0.025, thin]),
                    ([end, 0.0, -1.0], [1.0, 1.0, 0.01]),
                ],
            },
            Body {
                id: "plate",
                modulus: STEEL,
                expansion: of_plate,
                boxes: vec![([end, 0.0, 0.01], HIGH)],
            },
        ],
        &[
            contact(
                ["base", "plate"],
                Plane(
                    "bonded",
                    2,
                    0.01,
                    [end - NEAR, -1.0, -1.0],
                    [bonded + NEAR, 1.0, 1.0],
                ),
                None,
            ),
            contact(
                ["base", "plate"],
                Plane("slides", 2, 0.01, [bonded - NEAR, -1.0, -1.0], HIGH),
                Some(sliding()),
            ),
        ],
        &[
            ("base", Plane("root", 0, 0.0, LOW, HIGH)),
            ("plate", Plane("top", 2, 0.02, LOW, HIGH)),
        ],
    )
}

/// A steel block that slides between walls of this modulus on five sides. The expansions in 1/K are those of the walls and of the block.
pub fn between_walls(modulus: f64, [of_walls, of_block]: [f64; 2]) -> Case {
    let (edge, wall) = (0.02, 0.004);
    let inside = steps(0.0, edge, 3);
    let x = [vec![-wall], inside.clone(), vec![edge + wall]].concat();
    let z = [vec![-wall], inside].concat();
    let (low, high) = ([-NEAR; 3], [edge + NEAR; 3]);
    let slides = |name, axis, at| {
        contact(
            ["walls", "block"],
            Plane(name, axis, at, low, high),
            Some(sliding()),
        )
    };
    assembly(
        [&x, &x, &z],
        &[
            Body {
                id: "block",
                modulus: STEEL,
                expansion: of_block,
                boxes: vec![([0.0; 3], [edge; 3])],
            },
            Body {
                id: "walls",
                modulus,
                expansion: of_walls,
                boxes: vec![(LOW, HIGH)],
            },
        ],
        &[
            slides("left", 0, 0.0),
            slides("right", 0, edge),
            slides("front", 1, 0.0),
            slides("back", 1, edge),
            slides("floor", 2, 0.0),
        ],
        &[
            ("walls", Plane("below", 2, -wall, LOW, HIGH)),
            ("block", Plane("top", 2, edge, low, high)),
        ],
    )
}
