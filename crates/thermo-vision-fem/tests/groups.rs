//! Regions and surfaces that are found by their place, in a mesh whose own names mean nothing.

mod common;

use common::*;
use serde_json::{Value, json};
use thermo_fem::mesh::Mesh;
use thermo_vision_device::Device;
use thermo_vision_fem::{MeshedDevice, MeshedModel};
use thermo_vision_graph::ThermalResponse;

const SIDE: f64 = 0.01;

/// Two cubes side by side with a joint between them. The chip heats the right end of the second one.
fn cubes() -> Device {
    let size = [SIDE; 3];
    device(
        json!([metal("metal", K, ALPHA)]),
        json!([part("first", "metal", size), part("second", "metal", size)]),
        [
            json!([node("first", "first", SIDE), node("second", "second", SIDE)]),
            json!([
                { "kind": "contact", "id": "joint", "a": "first", "b": "second", "coefficient": exact(1e4), "area": 1e-4 },
                air("air", "first", 4e-4, given(20.0), 0.8),
            ]),
            json!([source("chip", "second", 1.0)]),
        ],
        json!({ "base": "rig",
            "frames": [{ "id": "rig", "part": "first" }, { "id": "end", "part": "second" }, { "id": "foot", "part": "second" }, { "id": "seat", "part": "first" }],
            "links": [link("one", "rig", "seat", [SIDE, 0.0, 0.0], &["first"], Value::Null), link("two", "foot", "end", [SIDE, 0.0, 0.0], &["second"], Value::Null)],
            "joints": [{ "id": "glue", "a": "seat", "b": "foot", "released": false }] }),
    )
}

/// The mesh with these names for the two cubes, the six ends, and the joint.
fn mesh_with(names: [&str; 9]) -> Mesh {
    let x = join(&[steps(0.0, SIDE, 2), steps(SIDE, 2.0 * SIDE, 2)]);
    let across = steps(-SIDE / 2.0, SIDE / 2.0, 2);
    let first = [SIDE, 1.0, 1.0];
    let [one, two, left, right, back, front, low, high, joint] = names;
    let half = SIDE / 2.0;
    Mesh::new(mesh_data(
        [&x, &across, &across],
        &[Block(one, LOW, first), Block(two, LOW, HIGH)],
        &[
            Plane(left, 0, 0.0, LOW, HIGH),
            Plane(right, 0, 2.0 * SIDE, LOW, HIGH),
            Plane(back, 1, -half, LOW, first),
            Plane(front, 1, half, LOW, first),
            Plane(low, 2, -half, LOW, first),
            Plane(high, 2, half, LOW, first),
            Plane(joint, 0, SIDE, LOW, HIGH),
        ],
    ))
    .expect("the cells fit together")
}

fn numbered() -> Mesh {
    mesh_with([
        "solid 1", "solid 2", "face 7", "face 3", "face 1", "face 9", "face 4", "face 5", "face 8",
    ])
}

fn good_map() -> Value {
    json!({
        "version": 1, "mesh_frame": "rig",
        "groups": {
            "regions": [{ "name": "one", "at": [0.004, 0.001, 0.001] }, { "name": "two", "at": [0.013, 0.001, 0.001] }],
            "surfaces": [
                { "name": "glued", "is": { "kind": "between", "regions": ["two", "one"] } },
                { "name": "start", "is": { "kind": "nearest", "region": "one", "to": { "frame": "rig" } } },
                { "name": "tip", "is": { "kind": "nearest", "region": "two", "to": { "point": [0.03, 0.001, 0.0] } } },
                { "name": "sides", "is": { "kind": "outside", "region": "one", "without": ["start"] } }
            ]
        },
        "parts": [{ "part": "first", "region": "one" }, { "part": "second", "region": "two" }],
        "couplings": [{ "coupling": "joint", "surface": "glued" }, { "coupling": "air", "surface": "sides" }],
        "sources": [{ "source": "chip", "place": on_surface("tip") }],
        "nodes": [{ "node": "first", "place": in_region("one") }, { "node": "second", "place": in_region("two") }],
        "frames": [{ "frame": "rig", "surface": "start" }, { "frame": "end", "surface": "tip" }],
        "left_out": { "frames": ["foot", "seat"] }
    })
}

fn response(document: &Value, mesh: &Mesh) -> ThermalResponse {
    let device = cubes();
    let meshed = MeshedDevice::new(&device, &map(document), mesh).expect("the map fits");
    for check in meshed.sizes() {
        assert!(
            (check.meshed / check.described - 1.0).abs() < 1e-12,
            "{check:?}"
        );
    }
    let model = MeshedModel::new(&meshed, "rig").expect("it has a response");
    model.response().clone()
}

/// The rules find the same places as names that somebody has given by hand.
#[test]
fn as_with_names_by_hand() {
    let by_rules = response(&good_map(), &numbered());
    let mut document = good_map();
    document.as_object_mut().unwrap().remove("groups");
    document["couplings"][1]["surface"] = json!("left out");
    let named = mesh_with([
        "one", "two", "start", "tip", "back", "front", "low", "high", "glued",
    ]);
    // The sides have four names here, so they need a rule.
    let sides = json!([{ "name": "left out", "is": { "kind": "outside", "region": "one", "without": ["start"] } }]);
    document["groups"] = json!({ "surfaces": sides });
    // The faces have another order, so sums are rounded differently.
    let by_hand = response(&document, &named);
    let temperatures = &by_rules.steady.temperatures - &by_hand.steady.temperatures;
    assert!(temperatures.amax() < 1e-9, "{temperatures}");
    let motions = &by_rules.steady.motions - &by_hand.steady.motions;
    assert!(motions.amax() < 1e-15, "{motions}");
    assert!(by_rules.steady.temperatures[(1, 1)] > 1.0);
}

#[test]
fn rules_without_an_answer() {
    let refused = |place: &str, value: Value| {
        let mut document = good_map();
        *document.pointer_mut(place).expect("the place exists") = value;
        let device = cubes();
        let error = MeshedDevice::new(&device, &map(&document), &numbered());
        error.expect_err("the rule is wrong").to_string()
    };
    let nearest = |to: Value| json!({ "kind": "nearest", "region": "one", "to": to });
    for (place, value, expected) in [
        (
            "/groups/regions/0/at",
            json!([0.0, 0.0, 1.0]),
            "region `one`: the point [0.0, 0.0, 1.0] m lies in 0 regions",
        ),
        // On the common face.
        (
            "/groups/regions/0/at",
            json!([SIDE, 0.001, 0.0005]),
            "lies in 2 regions",
        ),
        (
            "/groups/regions/0/name",
            json!("solid 2"),
            "the mesh already has a region `solid 2`",
        ),
        (
            "/groups/surfaces/0/name",
            json!("face 1"),
            "the mesh already has a surface `face 1`",
        ),
        (
            "/groups/surfaces/0/is/regions/0",
            json!("solid 2"),
            "surface `glued`: the mesh has no region `solid 2`",
        ),
        (
            "/groups/surfaces/3/is/without/0",
            json!("end"),
            "surface `sides`: the mesh has no surface `end`",
        ),
        // The corners of the box are exchanged.
        (
            "/groups/surfaces/3/is",
            json!({ "kind": "within", "region": "one", "low": [0.02, 0.02, 0.02], "high": [-0.02, -0.02, -0.02] }),
            "surface `sides`: no face is left for it",
        ),
        (
            "/groups/surfaces/0/is/regions",
            json!(["one", "one"]),
            "surface `glued`: no face is left for it",
        ),
        // The middle of the cube is as far from the joint as from the other five faces.
        (
            "/groups/surfaces/1/is",
            nearest(json!({ "point": [SIDE / 2.0, 0.0, 0.0] })),
            "are equally near",
        ),
        // Not quite as far, but too close to tell on a curved face.
        (
            "/groups/surfaces/1/is",
            nearest(json!({ "point": [SIDE / 2.0 - 1e-5, 0.0, 0.0] })),
            "are equally near",
        ),
        // Millimetres, and a number that overflows.
        (
            "/groups/surfaces/1/is",
            nearest(json!({ "point": [0.0, 0.0, 8.0] })),
            "surface `start`: its place is 7.9",
        ),
        (
            "/groups/surfaces/1/is",
            nearest(json!({ "point": [0.0, 0.0, 1e200] })),
            "surface `start`: its place is inf m",
        ),
        (
            "/groups/surfaces/3/is/without/0",
            json!("tip"),
            "surface `sides`: `tip` has no face on the outside of `one`",
        ),
        (
            "/groups/regions/1/at",
            json!([0.006, 0.001, 0.001]),
            "`one` and `two` are the same region",
        ),
        (
            "/groups/surfaces/1/is",
            nearest(json!({ "frame": "camera" })),
            "surface `start`: the device has no frame `camera`",
        ),
    ] {
        let message = refused(place, value);
        assert!(message.contains(expected), "{message}");
    }
}

/// Only surfaces that the mesh has itself can be the nearest, so the order of the rules does not matter for them.
#[test]
fn nearest_ignores_surfaces_of_other_rules() {
    let mut document = good_map();
    let rules = document["groups"]["surfaces"].as_array_mut().unwrap();
    let all = json!({ "name": "all around", "is": { "kind": "outside", "region": "one" } });
    rules.insert(0, all);
    assert_eq!(
        response(&document, &numbered()),
        response(&good_map(), &numbered())
    );
}

/// Regions exchanged, with every frame close to its face: only the parts on which the frames lie tell it.
#[test]
fn exchanged_regions() {
    let device = cubes();
    let astray = |document: &Value| {
        let meshed = MeshedDevice::new(&device, &map(document), &numbered()).expect("it fits");
        let frames = meshed.astray().iter().map(|found| {
            assert!((found.distance - SIDE).abs() < 1e-12, "{found:?}");
            assert!(
                found.nearest_distance < 1e-12 && found.nearest != found.part,
                "{found:?}"
            );
            found.frame.clone()
        });
        frames.collect::<Vec<_>>()
    };
    assert!(astray(&good_map()).is_empty());
    let mut document = good_map();
    for (region, x) in [(0, 0.013), (1, 0.004)] {
        document["groups"]["regions"][region]["at"][0] = json!(x);
    }
    // The film is described for five free faces, and both cubes have five.
    let surfaces = &mut document["groups"]["surfaces"];
    surfaces[1]["is"]["to"] = json!({ "point": [2.0 * SIDE, 0.0, 0.0] });
    surfaces[2]["is"]["to"] = json!({ "point": [0.0, 0.0, 0.0] });
    // The frames at the joint touch both cubes.
    assert_eq!(astray(&document), ["rig", "end"]);
}

/// A box around all but the face at the start, and a smaller one around that face, which the sides then leave out.
#[test]
fn faces_within_a_box() {
    let expected = response(&good_map(), &numbered());
    let (low, high) = ([1e-4, -SIDE, -SIDE], [2.0 * SIDE, SIDE, SIDE]);
    let mut document = good_map();
    let sides = json!({ "kind": "within", "region": "one", "low": low, "high": high });
    document["groups"]["surfaces"][3]["is"] = sides;
    assert_eq!(response(&document, &numbered()), expected);

    let mut document = good_map();
    let (low, high) = ([-1e-4, -SIDE, -SIDE], [1e-4, SIDE, SIDE]);
    let start = json!({ "kind": "within", "region": "one", "low": low, "high": high });
    document["groups"]["surfaces"][1]["is"] = start;
    assert_eq!(response(&document, &numbered()), expected);

    // One side of the cube after the other: each limit counts.
    let (device, half) = (cubes(), SIDE / 2.0);
    for (axis, at) in [(0, 0.0), (1, -half), (1, half), (2, -half), (2, half)] {
        let (mut low, mut high) = ([-SIDE; 3], [SIDE; 3]);
        (low[axis], high[axis]) = (at - 1e-4, at + 1e-4);
        let mut document = good_map();
        let side = json!({ "kind": "within", "region": "one", "low": low, "high": high });
        document["groups"]["surfaces"][3]["is"] = side;
        let (document, mesh) = (map(&document), numbered());
        let meshed = MeshedDevice::new(&device, &document, &mesh).expect("the map fits");
        let air = meshed.sizes().iter().find(|size| size.id == "air");
        let area = air.expect("the film has a place").meshed;
        assert!(
            (area / (SIDE * SIDE) - 1.0).abs() < 1e-12,
            "{axis} {at}: {area}"
        );
    }
}
