//! Parts of a joint that cannot be reached from outside: forces, and the numbers that a user does not see.

use std::collections::BTreeMap;

use nalgebra::Vector3;
use serde_json::{Value, json};
use thermo_fem::elastic::{ElasticLoads, Elastostatics, VectorValue};
use thermo_fem::linsolve::SparseCholesky;
use thermo_fem::mesh::{Elements, Mesh, MeshData, Triangles};
use thermo_vision_device::Device;

use super::{Plane as SlidingPlane, STIFF, flattened};
use crate::common::bodies::{Case, between_walls, on_a_flexure};
use crate::common::pocket::{EDGE, layer, pocket, sliding};
use crate::common::*;
use crate::meshed::{HOLDS, held};
use crate::{FemError, MeshMap, MeshedDevice, MeshedModel};

const NORMAL: f64 = 3e12;
const TANGENTIAL: f64 = 4e11;
/// Edge of the cubes in metres.
const SIDE: f64 = 0.01;

/// Two cubes of the same metal with a layer of glue between them, one after the other along x.
fn glued() -> (Device, MeshMap, Mesh) {
    let area = SIDE * SIDE;
    let device = device(
        json!([metal("metal", K, ALPHA)]),
        json!([
            part("first", "metal", [SIDE; 3]),
            part("second", "metal", [SIDE; 3])
        ]),
        [
            json!([node("first", "first", SIDE), node("second", "second", SIDE)]),
            json!([{ "kind": "contact", "id": "glue", "a": "first", "b": "second", "coefficient": exact(1e4), "area": area,
                    "holds": layer(NORMAL, TANGENTIAL) },
                air("air", "first", area, given(20.0), 0.0)]),
            json!([]),
        ],
        json!({ "base": "rig", "frames": [{ "id": "rig", "part": "first" }], "links": [] }),
    );
    let map = map(&json!({
        "version": 1, "mesh_frame": "rig",
        "parts": [{ "part": "first", "region": "first" }, { "part": "second", "region": "second" }],
        "couplings": [{ "coupling": "glue", "surface": "glue" }, { "coupling": "air", "surface": "near" }],
        "sources": [], "nodes": [], "left_out": { "nodes": ["first", "second"] },
        "frames": [{ "frame": "rig", "surface": "near" }]
    }));
    let across = steps(0.0, SIDE, 2);
    let mesh = mesh(
        [&steps(0.0, 2.0 * SIDE, 4), &across, &across],
        &[
            Block("first", LOW, [SIDE, 1.0, 1.0]),
            Block("second", LOW, HIGH),
        ],
        &[
            Plane("near", 0, 0.0, LOW, HIGH),
            Plane("far", 0, 2.0 * SIDE, LOW, HIGH),
            Plane("left", 1, 0.0, LOW, HIGH),
            Plane("right", 1, SIDE, LOW, HIGH),
            Plane("glue", 0, SIDE, LOW, HIGH),
        ],
    );
    (device, map, mesh)
}

/// Evidence A: under a pull `σ` on both ends the glue opens by `σ / kₙ` everywhere, and under a shear stress `τ` around the cubes its sides move by `τ / kₜ`. The stress is the same
/// everywhere, so quadratic elements are exact.
#[test]
fn a_layer_under_a_known_load() {
    let (device, map, mesh) = glued();
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let elastic =
        Elastostatics::new(&meshed.mesh, &meshed.elasticity().unwrap(), &SparseCholesky).unwrap();
    let stress = 2e6;
    let uniform = |name: &str, traction: [f64; 3]| {
        (
            name.to_owned(),
            VectorValue::Uniform(traction.map(|part| part * stress)),
        )
    };
    let pull = vec![
        uniform("near", [-1.0, 0.0, 0.0]),
        uniform("far", [1.0, 0.0, 0.0]),
    ];
    let shear = vec![
        uniform("near", [0.0, -1.0, 0.0]),
        uniform("far", [0.0, 1.0, 0.0]),
        uniform("left", [-1.0, 0.0, 0.0]),
        uniform("right", [1.0, 0.0, 0.0]),
    ];
    let (pairs, side) = {
        let glue = meshed.mesh.surface("glue").unwrap();
        let first = glue.facets()[0].face;
        let sign = if meshed.mesh.nodes()[meshed.mesh.elements().nodes(first.element)[0]][0]
            < SIDE + 1e-9
        {
            1.0
        } else {
            -1.0
        };
        let pairs: Vec<[usize; 2]> = glue
            .facets()
            .iter()
            .flat_map(|facet| {
                let other: Vec<usize> = meshed.mesh.face_nodes(facet.opposite.unwrap()).collect();
                let tag = |node: usize| meshed.mesh.node_tags()[node];
                let mesh = &meshed.mesh;
                mesh.face_nodes(facet.face)
                    .map(move |one| {
                        [
                            one,
                            other
                                .iter()
                                .copied()
                                .find(|&other| tag(other) == tag(one))
                                .unwrap(),
                        ]
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        (pairs, sign)
    };
    for (tractions, expected) in [
        (pull, Vector3::new(stress / NORMAL, 0.0, 0.0)),
        (shear, Vector3::new(0.0, stress / TANGENTIAL, 0.0)),
    ] {
        let loads = ElasticLoads {
            tractions: tractions.into_iter().collect::<BTreeMap<_, _>>(),
            ..Default::default()
        };
        let moved = elastic.solve(&loads).unwrap().values;
        for &[one, other] in &pairs {
            let jump = side * (Vector3::from(moved[other]) - Vector3::from(moved[one]));
            assert!(
                (jump - expected).norm() < 1e-9 * expected.norm(),
                "{jump:?} {expected:?}"
            );
        }
    }
}

/// A device whose sliding joints are so many times stiffer than usual: motions of all frames per kelvin.
fn with_stiffness((device, map, mesh): &(Device, MeshMap, Mesh), factor: f64) -> Vec<f64> {
    let mut meshed = MeshedDevice::new(device, map, mesh).unwrap();
    for joint in &mut meshed.joints {
        joint.stiff *= factor;
    }
    let first = &meshed.frames[0].0;
    let model = MeshedModel::new(&meshed, first).unwrap();
    let motions = &model.response().steady.motions;
    motions.column(0).iter().copied().collect()
}

/// The normal stiffness of a sliding joint is a number of ours, and its error must not matter. It falls in proportion to the inverse of the stiffness, so a tenth of the stiffness
/// moves the motions by nine times the error. The limit for the error is 10⁻⁴, a twentieth of what a small model of the mesh is off. Parts expand differently, so that they press on
/// each other: an aluminium block between steel walls, a slender flexure and a steel block in walls of rubber.
#[test]
fn the_stiffness_of_sliding_does_not_matter() {
    let of = |case: Case| {
        let mesh = case.mesh();
        (case.device, case.map, mesh)
    };
    let closed = pocket(Some(&sliding()), true);
    let flexure = of(on_a_flexure(0.1e-3, [11e-6, 20e-6]));
    let soft = of(between_walls(1e6, [200e-6, 11e-6]));
    // Turns count with the length of the device.
    let apart = |one: &[f64], other: &[f64]| {
        let size = |i: usize| if i % 6 < 3 { 0.1 } else { 1.0 };
        let largest = (0..one.len()).map(|i| one[i].abs() * size(i));
        let apart = (0..one.len()).map(|i| (one[i] - other[i]).abs() * size(i));
        apart.fold(0.0, f64::max) / largest.fold(0.0, f64::max)
    };
    for (name, case) in [("closed", &closed), ("flexure", &flexure), ("soft", &soft)] {
        let usual = with_stiffness(case, 1.0);
        let error = apart(&usual, &with_stiffness(case, 0.1)) / 9.0;
        println!("{name}: {error:.1e}");
        assert!(error < 1e-4);
    }
    // The same error from the other side, where only the block between firm walls has no trouble with rounding.
    let usual = with_stiffness(&closed, 1.0);
    let error = apart(&usual, &with_stiffness(&closed, 0.1)) / 9.0;
    let found = apart(&usual, &with_stiffness(&closed, 100.0)) / 0.99;
    println!("closed, against a hundred times the stiffness: {found:.1e}");
    assert!((found / error - 1.0).abs() < 0.1);
}

/// A node on two sliding faces goes to both planes, also if they are not at right angles.
#[test]
fn a_node_on_two_planes() {
    let (_, _, mesh) = glued();
    let node = Vector3::from(mesh.nodes()[0]);
    let planes = [[1.0, 0.0, 0.0], [0.5, 0.75_f64.sqrt(), 0.0]].map(|normal| SlidingPlane {
        centre: node + Vector3::new(3e-9, -5e-9, 0.0),
        normal: normal.into(),
        nodes: vec![0],
    });
    let flat = flattened(&mesh, &planes).unwrap();
    let moved = Vector3::from(flat.nodes()[0]);
    for plane in &planes {
        assert!((moved - plane.centre).dot(&plane.normal).abs() < 1e-17);
    }
    // No farther than necessary, and no other one.
    assert!((moved - node).norm() < 6e-9);
    assert_eq!(flat.nodes()[1..], mesh.nodes()[1..]);
}

/// It follows the stiffer part: the softer one can be a thin shim in a loop of firm parts.
#[test]
fn the_stiffer_part_counts() {
    let (device, map, mesh) = pocket(Some(&sliding()), true);
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    assert_eq!(meshed.joints.len(), 4);
    for joint in &meshed.joints {
        // The walls are of steel, the block of aluminium.
        let expected = STIFF * 200e9 / EDGE;
        assert!((joint.stiff / expected - 1.0).abs() < 1e-12);
    }
}

/// Four elements around an edge, each of them a part with two joints. Nothing but the middle of one edge is off the joints in any of them.
#[test]
fn nothing_to_hold_the_mesh() {
    let corners = [
        [0.0, 0.0, -1.0],
        [0.0, 0.0, 1.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, -1.0, 0.0],
    ];
    let mut nodes: Vec<[f64; 3]> = corners.to_vec();
    let mut between = BTreeMap::new();
    let elements: Vec<[usize; 10]> = (0..4)
        .map(|i| {
            let ends = [0, 1, 2 + i, 2 + (i + 1) % 4];
            let edges = [[0, 1], [1, 2], [0, 2], [0, 3], [1, 3], [2, 3]];
            let middles = edges.map(|[a, b]| {
                let [a, b] = [ends[a].min(ends[b]), ends[a].max(ends[b])];
                *between.entry([a, b]).or_insert_with(|| {
                    nodes.push([0, 1, 2].map(|axis| 0.5 * (corners[a][axis] + corners[b][axis])));
                    nodes.len() - 1
                })
            });
            let all: Vec<usize> = ends.into_iter().chain(middles).collect();
            all.try_into().unwrap()
        })
        .collect();
    // The face between the edge and each of the other corners.
    let faces = (0..4).map(|i| {
        let face = thermo_fem::element::TET10_FACES
            .map(|face| face.map(|node| elements[i][node]))
            .into_iter()
            .find(|face| [0, 1, 2 + i].iter().all(|corner| face.contains(corner)));
        face.unwrap()
    });
    let data = MeshData {
        surfaces: vec![("joints".to_owned(), Triangles::Tri6(faces.collect()))],
        regions: (0..4).map(|i| (format!("part {i}"), vec![i])).collect(),
        node_tags: (1..=nodes.len() as u64).collect(),
        element_tags: (1..=4).collect(),
        nodes,
        elements: Elements::Tet10(elements),
        node_sets: Vec::new(),
    };
    let mesh = Mesh::new(data).unwrap();
    let error = held(&mesh, mesh.surface("joints").into_iter()).err();
    assert_eq!(error, Some(FemError::NothingToHold));
    // Without joints, its corners can.
    assert!(held(&mesh, std::iter::empty()).is_ok());
}

/// Each of the three nodes that hold the device is one node. At a joint that gives way, both sides have a copy, and the supports would hold the joint itself.
#[test]
fn no_support_on_a_joint() {
    // A cube in two wedges. Its corners are farther from each other than any other nodes, and four of them are on the joint.
    let (device, map, _) = glued();
    let mut data = mesh_data(
        [
            &steps(0.0, SIDE, 2),
            &steps(0.0, SIDE, 2),
            &steps(0.0, SIDE, 2),
        ],
        &[Block("second", LOW, HIGH)],
        &[Plane("near", 0, 0.0, LOW, HIGH)],
    );
    let Elements::Tet10(elements) = &data.elements else {
        unreachable!()
    };
    let beyond = |element: &[usize; 10]| {
        element[..4]
            .iter()
            .map(|&node| data.nodes[node][0] - data.nodes[node][1])
            .sum::<f64>()
            > 0.0
    };
    let (second, first) = (0..elements.len()).partition(|&i| beyond(&elements[i]));
    let mut glue = BTreeMap::new();
    for element in elements {
        for face in thermo_fem::element::TET10_FACES {
            let nodes = face.map(|node| element[node]);
            if nodes
                .iter()
                .all(|&node| (data.nodes[node][0] - data.nodes[node][1]).abs() < 1e-12)
            {
                let mut key = nodes;
                key.sort_unstable();
                glue.insert(key, nodes);
            }
        }
    }
    data.surfaces.push((
        "glue".to_owned(),
        Triangles::Tri6(glue.into_values().collect()),
    ));
    data.regions = vec![("first".to_owned(), first), ("second".to_owned(), second)];
    let mesh = Mesh::new(data).unwrap();
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    for name in HOLDS {
        assert_eq!(meshed.mesh.node_set(name).unwrap().nodes().len(), 1);
    }
    // Without the field, the layer is bonded, and its nodes can hold the device.
    let mut manifest: Value = serde_json::to_value(device.manifest()).unwrap();
    manifest["thermal"]["couplings"][0]
        .as_object_mut()
        .unwrap()
        .remove("holds");
    let bonded = Device::from_json(&manifest.to_string()).unwrap();
    let meshed = MeshedDevice::new(&bonded, &map, &mesh).unwrap();
    assert!(
        HOLDS
            .iter()
            .any(|name| meshed.mesh.node_set(name).unwrap().nodes().len() > 1)
    );
}
