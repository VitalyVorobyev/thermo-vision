//! The list of what is in a mesh.

mod common;

use common::*;
use serde_json::json;
use thermo_fem::mesh::Mesh;
use thermo_vision_fem::{MeshContents, MeshMap, MeshedDevice};

/// Two cubes with a side of 1 cm that share half of a side, and a third one apart from them.
fn mesh() -> Mesh {
    let x = join(&[
        steps(0.0, 0.01, 2),
        steps(0.01, 0.02, 2),
        steps(0.02, 0.03, 1),
        steps(0.03, 0.04, 2),
    ]);
    let (y, z) = (
        steps(0.0, 0.01, 2),
        join(&[steps(0.0, 0.01, 2), steps(0.01, 0.015, 1)]),
    );
    Mesh::new(mesh_data(
        [&x, &y, &z],
        &[
            Block("one", [0.0, 0.0, 0.0], [0.01, 0.01, 0.01]),
            Block("two", [0.01, 0.0, 0.005], [0.02, 0.01, 0.015]),
            Block("three", [0.03, 0.0, 0.0], [0.04, 0.01, 0.01]),
        ],
        &[
            Plane("left", 0, 0.0, LOW, HIGH),
            Plane("joint", 0, 0.01, [0.0, 0.0, 0.005], [1.0, 1.0, 0.01]),
            Plane("half free", 0, 0.01, [0.0, 0.0, 0.0], [1.0, 1.0, 0.01]),
            Plane("below", 2, 0.0, LOW, HIGH),
            Plane("all of the joint", 0, 0.01, LOW, HIGH),
        ],
    ))
    .expect("the cells fit together")
}

fn near(found: &[f64], expected: &[f64]) {
    assert_eq!(found.len(), expected.len());
    for (found, expected) in found.iter().zip(expected) {
        assert!((found - expected).abs() < 1e-12, "{found} {expected}");
    }
}

#[test]
fn sizes_and_contacts() {
    let contents = MeshContents::new(&mesh()).unwrap();
    let names: Vec<_> = contents.regions.iter().map(|one| &*one.name).collect();
    assert_eq!(names, ["one", "two", "three"]);
    for (region, air) in contents.regions.iter().zip([5.5e-4, 5.5e-4, 6e-4]) {
        near(&[region.volume, region.air_area], &[1e-6, air]);
        for axis in 0..3 {
            let [low, high, at] = [region.low, region.high, region.inside].map(|one| one[axis]);
            near(&[high - low], &[0.01]);
            assert!(low + 1e-4 < at && at < high - 1e-4, "{low} {at} {high}");
        }
    }
    near(&contents.regions[1].low, &[0.01, 0.0, 0.005]);
    let [contact] = &contents.contacts[..] else {
        panic!("{:?}", contents.contacts);
    };
    assert_eq!(contact.regions, ["one", "two"]);
    near(&[contact.area], &[5e-5]);
    near(&contact.centre, &[0.01, 0.005, 0.0075]);
}

/// The direction is out of the region that lists the face.
#[test]
fn faces_of_a_region() {
    let contents = MeshContents::new(&mesh()).unwrap();
    let face = |region: usize, name: &str| {
        let mut faces = contents.regions[region].faces.iter();
        faces.find(|face| face.name == name).cloned()
    };
    let left = face(0, "left").unwrap();
    near(&[left.area], &[1e-4]);
    near(&left.centre, &[0.0, 0.005, 0.005]);
    near(&left.normal.unwrap(), &[-1.0, 0.0, 0.0]);
    assert_eq!(left.touches, None);
    assert_eq!(face(1, "left"), None);

    for (region, sign, other) in [(0, 1.0, "two"), (1, -1.0, "one")] {
        let joint = face(region, "joint").unwrap();
        near(&joint.normal.unwrap(), &[sign, 0.0, 0.0]);
        assert_eq!(joint.touches.as_deref(), Some(other));
    }

    // Two regions have a part of this one, and only the first has all of it.
    let half = face(0, "half free").unwrap();
    near(&[half.area], &[1e-4]);
    assert_eq!(half.touches, None);
    near(&half.normal.unwrap(), &[1.0, 0.0, 0.0]);
    assert_eq!(face(1, "half free"), None);
}

/// Below are two regions, and around the joint each region has a part of its own.
#[test]
fn surfaces_of_several_regions() {
    let contents = MeshContents::new(&mesh()).unwrap();
    assert_eq!(contents.spread, ["below", "all of the joint"]);
    let mut faces = contents.regions.iter().flat_map(|region| &region.faces);
    assert!(faces.all(|face| !contents.spread.contains(&face.name)));
}

/// The corners of the tetrahedra lie within, and a node between them outside.
#[test]
fn a_box_around_a_curved_part() {
    let ends = steps(0.0, 0.01, 1);
    let mut data = mesh_data([&ends, &ends, &ends], &[Block("one", LOW, HIGH)], &[]);
    let middle = [0.0, 0.005, 0.005];
    let node = data.nodes.iter_mut().find(|node| **node == middle);
    node.expect("a diagonal has a node in the middle")[0] = -0.0005;
    let contents = MeshContents::new(&Mesh::new(data).unwrap()).unwrap();
    near(&contents.regions[0].low, &[-0.0005, 0.0, 0.0]);
}

/// The point has the decimals that it needs.
#[test]
fn a_point_in_a_thin_layer() {
    for thickness in [1e-5, 3e-6] {
        let z = [0.0, 0.01, 0.01 + thickness, 0.02 + thickness];
        let side = steps(0.0, 1e-4, 1);
        let blocks = ["low", "film", "high"];
        let blocks: Vec<_> = (blocks.iter().enumerate())
            .map(|(i, name)| Block(name, [0.0, 0.0, z[i]], [1.0, 1.0, z[i + 1]]))
            .collect();
        let mesh = Mesh::new(mesh_data([&side, &side, &z], &blocks, &[])).unwrap();
        let contents = MeshContents::new(&mesh).unwrap();
        let film = &contents.regions[1];
        assert!(
            z[1] + 1e-7 < film.inside[2] && film.inside[2] < z[2] - 1e-7,
            "{film:?}"
        );
    }
    let wide = MeshContents::new(&mesh()).unwrap().regions[0].inside;
    for x in wide {
        assert!((x * 1e5 - (x * 1e5).round()).abs() < 1e-9, "{x}");
    }
}

/// What the list says can be copied into a map.
#[test]
fn a_map_from_the_list() {
    let mesh = mesh();
    let contents = MeshContents::new(&mesh).unwrap();
    let size = [0.01; 3];
    let parts = ["a", "b", "c"];
    let device = device(
        json!([metal("metal", K, ALPHA)]),
        json!(parts.map(|id| part(id, "metal", size))),
        [
            json!(parts.map(|id| node(id, id, 0.01))),
            json!([
                { "kind": "contact", "id": "joint", "a": "a", "b": "b", "coefficient": exact(1e4), "area": contents.contacts[0].area },
                air("air", "a", contents.regions[0].air_area, given(20.0), 0.8),
                air("other_air", "c", contents.regions[2].air_area, given(20.0), 0.8),
            ]),
            json!([]),
        ],
        json!({ "base": "rig", "frames": [{ "id": "rig", "part": "a" }], "links": [], "joints": [] }),
    );
    let regions = parts.iter().zip(&contents.regions);
    let regions: Vec<_> = regions
        .map(|(id, region)| json!({ "name": format!("region {id}"), "at": region.inside }))
        .collect();
    let map = json!({
        "version": 1, "mesh_frame": "rig",
        "groups": { "regions": regions, "surfaces": [
            { "name": "glued", "is": { "kind": "between", "regions": ["region a", "region b"] } },
            { "name": "air a", "is": { "kind": "outside", "region": "region a" } },
            { "name": "air c", "is": { "kind": "outside", "region": "region c" } },
        ] },
        "parts": parts.map(|id| json!({ "part": id, "region": format!("region {id}") })),
        "couplings": [{ "coupling": "joint", "surface": "glued" }, { "coupling": "air", "surface": "air a" }, { "coupling": "other_air", "surface": "air c" }],
        "sources": [],
        "nodes": parts.map(|id| json!({ "node": id, "place": in_region(&format!("region {id}")) })),
        "frames": [{ "frame": "rig", "surface": "left" }],
    });
    let map: MeshMap = serde_json::from_value(map).unwrap();
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    for size in meshed.sizes() {
        near(&[size.meshed / size.described], &[1.0]);
    }
}
