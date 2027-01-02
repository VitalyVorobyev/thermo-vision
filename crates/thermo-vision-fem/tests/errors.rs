//! What is refused, and with which words.

mod common;

use common::*;
use serde_json::{Value, json};
use thermo_fem::mesh::{Elements, Mesh, MeshData, Triangles};
use thermo_vision_device::{Coupling, Device};
use thermo_vision_fem::{FemError, MeshedDevice, MeshedModel};
use thermo_vision_graph::Loads;

/// Two cubes with a joint between them, and a circuit board on the second one that is a lump.
fn cubes() -> Device {
    let size = [0.01; 3];
    device(
        json!([metal("metal", K, ALPHA)]),
        json!([part("first", "metal", size), part("second", "metal", size)]),
        [
            json!([node("first", "first", 0.01), node("second", "second", 0.01),
                { "id": "board", "body": { "kind": "lump", "capacity": null } }]),
            json!([
                { "kind": "contact", "id": "joint", "a": "first", "b": "second", "coefficient": exact(1e4), "area": 1e-4 },
                { "kind": "conductance", "id": "screws", "a": "second", "b": "board", "conductance": exact(0.5) },
                air("air", "first", 1e-4, given(20.0), 0.8)
            ]),
            json!([source("chip", "board", 1.0)]),
        ],
        json!({ "base": "rig", "frames": [{ "id": "rig", "part": "first" }], "links": [] }),
    )
}

fn good_map() -> Value {
    json!({
        "version": 1, "mesh_frame": "rig",
        "parts": [{ "part": "first", "region": "first" }, { "part": "second", "region": "second" }],
        "couplings": [{ "coupling": "joint", "surface": "joint" }, { "coupling": "air", "surface": "left" }],
        "sources": [{ "source": "chip", "place": on_surface("right") }],
        "nodes": [{ "node": "first", "place": in_region("first") }, { "node": "second", "place": in_region("second") }],
        "frames": [{ "frame": "rig", "surface": "left" }],
        "left_out": { "couplings": ["screws"], "nodes": ["board"] }
    })
}

fn good_data() -> MeshData {
    let x = join(&[steps(0.0, 0.01, 2), steps(0.01, 0.02, 1)]);
    mesh_data(
        [&x, &[0.0, 0.01], &[0.0, 0.01]],
        &[
            Block("first", LOW, [0.01, 1.0, 1.0]),
            Block("second", LOW, HIGH),
        ],
        &[
            Plane("left", 0, 0.0, LOW, HIGH),
            Plane("inside", 0, 0.005, LOW, HIGH),
            Plane("joint", 0, 0.01, LOW, HIGH),
            Plane("right", 0, 0.02, LOW, HIGH),
            Plane("top of both", 2, 0.01, LOW, HIGH),
        ],
    )
}

/// The error for a map with other values at some places, in the good mesh.
fn refused(changes: &[(&str, Value)]) -> String {
    let mut document = good_map();
    for (place, value) in changes {
        *document.pointer_mut(place).expect("the place exists") = value.clone();
    }
    let mesh = Mesh::new(good_data()).expect("the cells fit together");
    MeshedDevice::new(&cubes(), &map(&document), &mesh)
        .expect_err("the map is wrong")
        .to_string()
}

/// The cubes with a joint that slides, and a map that leaves it out.
fn sliding_cubes() -> (Device, Value) {
    let mut device = serde_json::to_value(cubes().manifest()).expect("it can be written");
    device["thermal"]["couplings"][0]["holds"] = json!({ "kind": "sliding" });
    let mut without = good_map();
    without["couplings"] = json!([{ "coupling": "air", "surface": "left" }]);
    without["left_out"]["couplings"] = json!(["screws", "joint"]);
    (
        Device::from_json(&device.to_string()).expect("it is valid"),
        without,
    )
}

/// Bonded instead of sliding would be a wrong result without a word. So the map cannot leave out a joint that gives way where its parts touch. It can where they do not:
/// then the mesh has no joint there, neither for heat nor for forces, as for any other coupling.
#[test]
fn a_sliding_joint_that_was_left_out() {
    let (device, without) = sliding_cubes();
    let without = map(&without);
    let touching = Mesh::new(good_data()).unwrap();
    assert!(MeshedDevice::new(&cubes(), &without, &touching).is_ok());
    assert_eq!(
        MeshedDevice::new(&device, &without, &touching).err(),
        Some(FemError::JointLeftOut {
            coupling: "joint".to_owned()
        })
    );
    let apart = mesh(
        [&[0.0, 0.01, 0.015, 0.025], &[0.0, 0.01], &[0.0, 0.01]],
        &[
            Block("first", LOW, [0.01, 1.0, 1.0]),
            Block("second", [0.015, 0.0, 0.0], HIGH),
        ],
        &[
            Plane("left", 0, 0.0, LOW, HIGH),
            Plane("right", 0, 0.025, LOW, HIGH),
        ],
    );
    assert!(MeshedDevice::new(&device, &without, &apart).is_ok());
}

/// Nothing holds a cube that only slides on another one: it has three ways to go.
#[test]
fn a_part_that_slides_away() {
    let (device, _) = sliding_cubes();
    let mesh = Mesh::new(good_data()).unwrap();
    let meshed = MeshedDevice::new(&device, &map(&good_map()), &mesh).unwrap();
    let error = MeshedModel::new(&meshed, "rig").map(|_| ()).unwrap_err();
    println!("{error}");
    let FemError::LoosePart {
        parts,
        joints,
        motions,
    } = error
    else {
        panic!("{error}")
    };
    assert_eq!(parts, ["second"]);
    assert_eq!(joints, ["joint"]);
    assert_eq!(motions[..2], ["translation along y", "translation along z"]);
    assert!(motions.len() == 3 && motions[2].starts_with("rotation about x through"));
}

/// A frame on a joint that gives way would have two motions. On a bonded one it has one.
#[test]
fn a_frame_on_a_joint() {
    let mut document = good_map();
    document["frames"][0]["surface"] = json!("joint");
    let (document, mesh) = (map(&document), Mesh::new(good_data()).unwrap());
    assert!(MeshedDevice::new(&cubes(), &document, &mesh).is_ok());
    let (device, _) = sliding_cubes();
    let error = MeshedDevice::new(&device, &document, &mesh).unwrap_err();
    assert!(
        matches!(
            error,
            FemError::TwoSides {
                element: "frame",
                ..
            }
        ),
        "{error}"
    );
}

#[test]
fn a_good_map() {
    let (device, mesh) = (cubes(), Mesh::new(good_data()).unwrap());
    let meshed = MeshedDevice::new(&device, &map(&good_map()), &mesh).unwrap();
    for check in meshed.sizes() {
        assert!(
            (check.meshed / check.described - 1.0).abs() < 1e-12,
            "{check:?}"
        );
    }
    let sizes: Vec<_> = meshed
        .sizes()
        .iter()
        .map(|check| check.id.as_str())
        .collect();
    assert_eq!(sizes, ["first", "second", "air", "joint"]);
    assert!(meshed.seamless().is_empty());

    let error = MeshedModel::new(&meshed, "nothing")
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(error, FemError::DatumNotInMesh { .. }));
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let wrong = Loads {
        ambient_temperature: ROOM,
        source_powers: vec![],
    };
    assert!(matches!(model.full(&wrong), Err(FemError::Loads(_))));
}

#[test]
fn every_element_has_one_place() {
    for (changes, expected) in [
        (
            vec![("/left_out/nodes", json!([]))],
            "the node `board` has no place, and is not in `left_out` either",
        ),
        (
            vec![("/left_out/nodes", json!(["board", "first"]))],
            "left_out.nodes[1]",
        ),
        (
            vec![("/left_out/nodes", json!(["board", "bord"]))],
            "`bord`",
        ),
        (
            vec![("/left_out/couplings", json!([]))],
            "the coupling with a surface `screws` has no place",
        ),
        (
            vec![("/sources", json!([]))],
            "the heat source `chip` has no place",
        ),
        (vec![("/frames", json!([]))], "the frame `rig` has no place"),
        (vec![("/mesh_frame", json!("camera"))], "mesh_frame"),
        (
            vec![("/parts/1/region", json!("first"))],
            "another element has the region `first` already",
        ),
        (
            vec![("/couplings/1/surface", json!("joint"))],
            "another element has the surface `joint` already",
        ),
    ] {
        let message = refused(&changes);
        assert!(message.contains(expected), "{message}");
    }
}

#[test]
fn places_that_do_not_fit_the_mesh() {
    for (changes, expected) in [
        (
            vec![("/parts/0/region", json!("frist"))],
            "part `first`: the mesh has no region `frist`",
        ),
        (
            vec![("/couplings/1/surface", json!("lft"))],
            "coupling `air`: the mesh has no surface `lft`",
        ),
        (
            vec![("/frames/0/surface", json!("lft"))],
            "frame `rig`: the mesh has no surface `lft`",
        ),
        (
            vec![
                ("/couplings/1/surface", json!("joint")),
                ("/couplings/0/surface", json!("left")),
            ],
            "must lie",
        ),
        // On the outside, but of another part, or not only of this one.
        (
            vec![("/couplings/1/surface", json!("right"))],
            "coupling `air` belongs to the part `first`",
        ),
        (
            vec![("/couplings/1/surface", json!("top of both"))],
            "coupling `air` belongs to the part `first`",
        ),
        (
            vec![("/nodes/0/place", in_region("second"))],
            "node `first` belongs to the part `first`",
        ),
        (
            vec![("/frames/0/surface", json!("right"))],
            "frame `rig` belongs to the part `first`",
        ),
        (
            vec![
                ("/parts/0/region", json!("second")),
                ("/parts/1/region", json!("first")),
            ],
            "belongs to the part",
        ),
        (vec![("/nodes/0/place", on_surface("joint"))], "two sides"),
        (vec![("/sources/0/place", on_surface("joint"))], "two sides"),
        (
            vec![
                ("/parts", json!([{ "part": "first", "region": "first" }])),
                (
                    "/left_out",
                    json!({ "parts": ["second"],
                "couplings": ["screws", "joint"], "nodes": ["board", "second"] }),
                ),
                (
                    "/couplings",
                    json!([{ "coupling": "air", "surface": "left" }]),
                ),
                (
                    "/nodes",
                    json!([{ "node": "first", "place": in_region("first") }]),
                ),
            ],
            "the region `second` of the mesh belongs to no part",
        ),
        // The board is no part, so its screws are nowhere in the mesh, and least of all at the joint of two others.
        (
            vec![
                ("/couplings/0/coupling", json!("screws")),
                ("/left_out/couplings", json!(["joint"])),
            ],
            "coupling `screws` does not connect two different parts",
        ),
        (
            vec![("/couplings/1/surface", json!("inside"))],
            "coupling `air`: the surface `inside` must lie on the outside",
        ),
        (
            vec![("/frames/0/surface", json!("inside"))],
            "frame `rig`: ",
        ),
        (
            vec![("/nodes/0/place", on_surface("inside"))],
            "node `first`: ",
        ),
    ] {
        let message = refused(&changes);
        assert!(message.contains(expected), "{message}");
    }
}

/// Without the joint in the map, heat crosses the common face without resistance. That is said.
#[test]
fn a_joint_that_was_left_out() {
    let mut document = good_map();
    document["left_out"]["couplings"] = json!(["screws", "joint"]);
    document["couplings"] = json!([{ "coupling": "air", "surface": "left" }]);
    let (device, mesh) = (cubes(), Mesh::new(good_data()).unwrap());
    let meshed = MeshedDevice::new(&device, &map(&document), &mesh).unwrap();
    assert_eq!(
        meshed.seamless(),
        [["first".to_owned(), "second".to_owned()]]
    );
}

#[test]
fn linear_elements() {
    let mut data = good_data();
    let Elements::Tet10(elements) = &data.elements else {
        unreachable!()
    };
    data.elements = Elements::Tet4(
        elements
            .iter()
            .map(|nodes| [nodes[0], nodes[1], nodes[2], nodes[3]])
            .collect(),
    );
    for (_, triangles) in &mut data.surfaces {
        let Triangles::Tri6(all) = triangles else {
            unreachable!()
        };
        *triangles = Triangles::Tri3(
            all.iter()
                .map(|nodes| [nodes[0], nodes[1], nodes[2]])
                .collect(),
        );
    }
    // Only the corners stay.
    let mut used: Vec<usize> = match &data.elements {
        Elements::Tet4(all) => all.iter().flatten().copied().collect(),
        Elements::Tet10(_) => unreachable!(),
    };
    used.sort_unstable();
    used.dedup();
    let new = |old: &mut usize| *old = used.binary_search(old).unwrap();
    if let Elements::Tet4(all) = &mut data.elements {
        all.iter_mut().flatten().for_each(new);
    }
    for (_, triangles) in &mut data.surfaces {
        if let Triangles::Tri3(all) = triangles {
            all.iter_mut().flatten().for_each(new);
        }
    }
    data.nodes = used.iter().map(|&old| data.nodes[old]).collect();
    data.node_tags.truncate(data.nodes.len());
    let error =
        MeshedDevice::new(&cubes(), &map(&good_map()), &Mesh::new(data).unwrap()).unwrap_err();
    assert_eq!(error, FemError::LinearElements);
}

/// Parts that do not touch cannot be held together.
#[test]
fn two_bodies() {
    let mut document = good_map();
    document["left_out"]["couplings"] = json!(["screws", "joint"]);
    document["couplings"] = json!([{ "coupling": "air", "surface": "left" }]);
    let x = [0.0, 0.01, 0.015, 0.025];
    let mesh = mesh(
        [&x, &[0.0, 0.01], &[0.0, 0.01]],
        &[
            Block("first", LOW, [0.01, 1.0, 1.0]),
            Block("second", [0.015, 0.0, 0.0], HIGH),
        ],
        &[
            Plane("left", 0, 0.0, LOW, HIGH),
            Plane("right", 0, 0.025, LOW, HIGH),
        ],
    );
    let device = cubes();
    let meshed = MeshedDevice::new(&device, &map(&document), &mesh).unwrap();
    let error = MeshedModel::new(&meshed, "rig").map(|_| ()).unwrap_err();
    println!("{error}");
    assert!(matches!(error, FemError::Conduction(_)), "{error:?}");
}

/// The same faces under two names, for two films of one part.
#[test]
fn two_films_on_one_face() {
    let mut manifest = cubes().into_manifest();
    let mut second = manifest.thermal.couplings[2].clone();
    if let Coupling::Surface { id, .. } = &mut second {
        *id = "draught".into();
    }
    manifest.thermal.couplings.push(second);
    let device = Device::new(manifest).unwrap();
    let mut data = good_data();
    let left = data.surfaces[0].1.clone();
    data.surfaces.push(("the left again".to_owned(), left));
    let mut document = good_map();
    let entry = json!({ "coupling": "draught", "surface": "the left again" });
    document["couplings"].as_array_mut().unwrap().push(entry);
    let error = MeshedDevice::new(&device, &map(&document), &Mesh::new(data).unwrap()).unwrap_err();
    assert_eq!(
        error,
        FemError::CommonFaces {
            first: "air".into(),
            second: "draught".into()
        }
    );
}

#[test]
fn a_mesh_in_millimetres() {
    let mut data = good_data();
    data.nodes.iter_mut().flatten().for_each(|x| *x *= 1e3);
    let error =
        MeshedDevice::new(&cubes(), &map(&good_map()), &Mesh::new(data).unwrap()).unwrap_err();
    assert!(
        matches!(error, FemError::OtherSize { element: "part", ratio, .. } if (ratio / 1e9 - 1.0).abs() < 1e-9),
        "{error}"
    );
}
