//! Devices made of blocks, with their meshes.
#![allow(dead_code, reason = "each test file uses some of them")]

pub mod bodies;
pub mod pocket;
pub mod row;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use thermo_fem::element::{TET4_FACES, TET10_FACES};
use thermo_fem::mesh::{Elements, Mesh, MeshData, Triangles};
use thermo_vision_device::Device;
use thermo_vision_fem::MeshMap;

/// Corners of a quadratic tetrahedron that have a node between them, in the order of these nodes.
const EDGES: [[usize; 2]; 6] = [[0, 1], [1, 2], [0, 2], [0, 3], [1, 3], [2, 3]];

/// A cuboid `[low, high]` in metres that is one region of a mesh.
pub struct Block<'a>(pub &'a str, pub [f64; 3], pub [f64; 3]);

/// The part of a plane across an axis, at a coordinate, inside of a box: every face there belongs to the surface.
pub struct Plane<'a>(pub &'a str, pub usize, pub f64, pub [f64; 3], pub [f64; 3]);

/// Everywhere.
pub const LOW: [f64; 3] = [-1e9; 3];
pub const HIGH: [f64; 3] = [1e9; 3];

/// Coordinates from `low` to `high` with equal steps.
pub fn steps(low: f64, high: f64, count: usize) -> Vec<f64> {
    let at = |i: usize| low + (high - low) * i as f64 / count as f64;
    // Exact at the end, so that neighbouring blocks meet.
    (0..count).map(at).chain([high]).collect()
}

/// One after the other, without the common ends.
pub fn join(pieces: &[Vec<f64>]) -> Vec<f64> {
    let mut all = pieces.concat();
    all.dedup();
    all
}

/// Quadratic tetrahedra, six in every cell between the `planes` that lies in a block.
pub fn mesh(planes: [&[f64]; 3], blocks: &[Block], surfaces: &[Plane]) -> Mesh {
    Mesh::new(mesh_data(planes, blocks, surfaces)).expect("the blocks fit together")
}

pub fn mesh_data(planes: [&[f64]; 3], blocks: &[Block], surfaces: &[Plane]) -> MeshData {
    // Corners get even numbers along each axis and the nodes between them odd ones.
    let mut numbers: BTreeMap<[usize; 3], usize> = BTreeMap::new();
    let mut nodes = Vec::new();
    let coordinate = |axis: usize, i: usize| {
        let plane = |i: usize| planes[axis][i];
        if i.is_multiple_of(2) {
            plane(i / 2)
        } else {
            0.5 * (plane(i / 2) + plane(i / 2 + 1))
        }
    };
    let mut number = |at: [usize; 3]| {
        *numbers.entry(at).or_insert_with(|| {
            nodes.push(std::array::from_fn(|axis| coordinate(axis, at[axis])));
            nodes.len() - 1
        })
    };
    let mut elements: Vec<[usize; 10]> = Vec::new();
    let mut regions: Vec<(String, Vec<usize>)> = blocks
        .iter()
        .map(|block| (block.0.to_owned(), Vec::new()))
        .collect();
    let cells = planes.map(|planes| planes.len() - 1);
    for index in 0..cells[0] * cells[1] * cells[2] {
        let cell = [
            index % cells[0],
            index / cells[0] % cells[1],
            index / (cells[0] * cells[1]),
        ];
        let inside = |&Block(_, low, high): &Block| {
            (0..3).all(|d| (low[d]..=high[d]).contains(&coordinate(d, 2 * cell[d] + 1)))
        };
        let Some(block) = blocks.iter().position(inside) else {
            continue;
        };
        // Along the edges of the cell from its first to its last corner, in every order of the axes.
        for (order, even) in [
            ([0, 1, 2], true),
            ([1, 2, 0], true),
            ([2, 0, 1], true),
            ([0, 2, 1], false),
            ([2, 1, 0], false),
            ([1, 0, 2], false),
        ] {
            let mut corners = [cell.map(|c| 2 * c); 4];
            for step in 0..3 {
                for corner in &mut corners[step + 1..] {
                    corner[order[step]] += 2;
                }
            }
            if !even {
                corners.swap(1, 2);
            }
            let between =
                EDGES.map(|[a, b]| std::array::from_fn(|d| (corners[a][d] + corners[b][d]) / 2));
            let mut element = [0; 10];
            for (slot, at) in element.iter_mut().zip(corners.into_iter().chain(between)) {
                *slot = number(at);
            }
            regions[block].1.push(elements.len());
            elements.push(element);
        }
    }

    let surfaces = surfaces.iter().map(|&Plane(name, axis, at, low, high)| {
        let mut seen = BTreeSet::new();
        let mut triangles = Vec::new();
        for element in &elements {
            for (corners, face) in TET4_FACES.iter().zip(TET10_FACES) {
                let mut corners = corners.map(|corner| element[corner]);
                let belongs = corners.iter().all(|&node| {
                    let x: [f64; 3] = nodes[node];
                    x[axis] == at && (0..3).all(|d| (low[d]..=high[d]).contains(&x[d]))
                });
                corners.sort_unstable();
                if belongs && seen.insert(corners) {
                    triangles.push(face.map(|node| element[node]));
                }
            }
        }
        assert!(!triangles.is_empty(), "no face belongs to {name}");
        (name.to_owned(), Triangles::Tri6(triangles))
    });
    MeshData {
        surfaces: surfaces.collect(),
        node_tags: (1..=nodes.len() as u64).collect(),
        element_tags: (1..=elements.len() as u64).collect(),
        nodes,
        elements: Elements::Tet10(elements),
        regions,
        node_sets: Vec::new(),
    }
}

pub fn exact(value: f64) -> Value {
    json!({ "value": value, "range": [value, value], "distribution": "normal",
        "source": { "kind": "assumed", "reference": "" } })
}

/// Aluminium, rounded, without uncertainty.
pub const K: f64 = 160.0;
pub const ALPHA: f64 = 23e-6;

pub fn metal(id: &str, conductivity: f64, expansion: f64) -> Value {
    json!({ "id": id, "conductivity": exact(conductivity), "expansion": exact(expansion),
        "elastic_modulus": exact(70e9), "poisson_ratio": exact(0.33) })
}

pub fn part(id: &str, material: &str, size: [f64; 3]) -> Value {
    json!({ "id": id, "material": material, "shape": { "kind": "box", "size": size } })
}

pub fn node(id: &str, part: &str, length: f64) -> Value {
    json!({ "id": id, "body": { "kind": "part", "part": part, "weight": 1.0, "length": length } })
}

pub fn conduction(a: &str, b: &str, part: &str, length: f64, area: f64) -> Value {
    json!({ "kind": "conduction", "id": format!("{a}-{b}"), "a": a, "b": b, "part": part,
        "length": length, "area": area })
}

pub fn air(id: &str, node: &str, area: f64, film: Value, emissivity: f64) -> Value {
    json!({ "kind": "surface", "id": id, "node": node, "area": area, "film": film,
        "emissivity": exact(emissivity) })
}

pub fn given(coefficient: f64) -> Value {
    json!({ "kind": "given", "coefficient": exact(coefficient) })
}

pub fn source(id: &str, node: &str, power: f64) -> Value {
    json!({ "id": id, "node": node, "reference_power": exact(power) })
}

/// A link without rotation between the axes of its frames.
pub fn link(id: &str, a: &str, b: &str, way: [f64; 3], mean: &[&str], gradient: Value) -> Value {
    let mean: Vec<Value> = mean
        .iter()
        .map(|node| json!({ "node": node, "weight": 1.0 }))
        .collect();
    json!({ "id": id, "a": a, "b": b,
        "a_se3_b": { "rotation": [0.0, 0.0, 0.0, 1.0], "translation": way },
        "body": { "kind": "solid", "mean": mean, "gradient": gradient } })
}

/// A valid device from its parts, in a room of 296.15 K.
pub fn device(materials: Value, parts: Value, thermal: [Value; 3], mechanics: Value) -> Device {
    let [nodes, couplings, sources] = thermal;
    let text = json!({ "version": 4, "name": "test", "materials": materials, "parts": parts,
        "thermal": { "ambient": { "reference_temperature": exact(ROOM) }, "nodes": nodes,
            "couplings": couplings, "sources": sources },
        "mechanics": mechanics, "cameras": [] });
    Device::from_json(&text.to_string()).expect("the test device is valid")
}

pub const ROOM: f64 = 296.15;

pub fn map(document: &Value) -> MeshMap {
    MeshMap::from_json(&document.to_string()).expect("the map has the right form")
}

pub fn in_region(name: &str) -> Value {
    json!({ "kind": "region", "name": name })
}

pub fn on_surface(name: &str) -> Value {
    json!({ "kind": "surface", "name": name })
}
