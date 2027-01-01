//! A bar that is heated at one end, and a plate that is heated on its back, against closed forms.

mod common;

use common::*;
use nalgebra::{Isometry3, UnitQuaternion, Vector3};
use serde_json::{Value, json};
use thermo_vision_device::Device;
use thermo_vision_fem::{MeshMap, MeshedDevice, MeshedModel};
use thermo_vision_graph::{LinearModel, Loads, ThermalResponse};

fn close(found: f64, expected: f64, tolerance: f64) {
    assert!(
        (found - expected).abs() <= tolerance,
        "{found:e} instead of {expected:e}"
    );
}

/// Two bars of 50 mm end to end with a joint of 5000 W/(m² K). Heat enters at one end and leaves at the other.
const LENGTH: f64 = 0.05;
const AREA: f64 = 0.02 * 0.01;
const JOINT: f64 = 5000.0;
const FILM: f64 = 800.0;

fn two_bars() -> (Device, MeshMap, thermo_fem::mesh::Mesh) {
    let gradient = Value::Null;
    let device = device(
        json!([metal("metal", K, ALPHA), metal("steel", 15.0, ALPHA)]),
        json!([
            part("warm", "metal", [LENGTH, 0.02, 0.01]),
            part("cold", "steel", [LENGTH, 0.02, 0.01])
        ]),
        [
            json!([
                node("warm_end", "warm", 0.02),
                node("warm_joint", "warm", 0.02),
                node("cold_joint", "cold", 0.02),
                node("cold_end", "cold", 0.02)
            ]),
            json!([
                conduction("warm_end", "warm_joint", "warm", LENGTH, AREA),
                { "kind": "contact", "id": "joint", "a": "warm_joint", "b": "cold_joint",
                    "coefficient": exact(JOINT), "area": AREA },
                conduction("cold_joint", "cold_end", "cold", LENGTH, AREA),
                air("air", "cold_end", AREA, given(FILM), 0.0)
            ]),
            json!([source("heater", "warm_end", 1.5)]),
        ],
        json!({ "base": "rig", "frames": [{ "id": "rig", "part": "warm" }, { "id": "seat", "part": "warm" },
                { "id": "seat_of_cold", "part": "cold" }, { "id": "tip", "part": "cold" }],
            "links": [
                link("warm", "rig", "seat", [LENGTH, 0.0, 0.0], &["warm_end", "warm_joint"], gradient.clone()),
                link("cold", "seat_of_cold", "tip", [LENGTH, 0.0, 0.0], &["cold_joint", "cold_end"], gradient)],
            "joints": [{ "id": "seat", "a": "seat", "b": "seat_of_cold", "released": false }] }),
    );
    let map = map(&json!({
        "version": 1, "mesh_frame": "rig",
        "parts": [{ "part": "warm", "region": "first" }, { "part": "cold", "region": "second" }],
        "couplings": [{ "coupling": "joint", "surface": "joint" }, { "coupling": "air", "surface": "far" }],
        "sources": [{ "source": "heater", "place": on_surface("near") }],
        "nodes": [{ "node": "warm_end", "place": on_surface("near") }, { "node": "cold_end", "place": on_surface("far") }],
        "frames": [{ "frame": "rig", "surface": "near" }, { "frame": "tip", "surface": "far" }],
        "left_out": { "nodes": ["warm_joint", "cold_joint"], "frames": ["seat", "seat_of_cold"] }
    }));
    let (low, high) = ([0.0, -0.01, -0.005], [LENGTH, 0.01, 0.005]);
    let x = join(&[steps(0.0, LENGTH, 5), steps(LENGTH, 2.0 * LENGTH, 5)]);
    let mesh = mesh(
        [&x, &steps(-0.01, 0.01, 2), &steps(-0.005, 0.005, 1)],
        &[
            Block("first", low, high),
            Block(
                "second",
                [LENGTH, low[1], low[2]],
                [2.0 * LENGTH, high[1], high[2]],
            ),
        ],
        &[
            Plane("near", 0, 0.0, LOW, HIGH),
            Plane("joint", 0, LENGTH, LOW, HIGH),
            Plane("far", 0, 2.0 * LENGTH, LOW, HIGH),
        ],
    );
    (device, map, mesh)
}

/// Evidence A: resistances in series. The temperature is linear in each bar, so the elements are exact, and the network is too.
#[test]
fn conduction_in_series() {
    let (device, map, mesh) = two_bars();
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    assert!(meshed.seamless().is_empty());
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let response = model.response();
    assert_eq!(response.node_ids, ["warm_end", "cold_end"]);

    let air = 1.0 / (FILM * AREA);
    let bars = LENGTH / (K * AREA) + 1.0 / (JOINT * AREA) + LENGTH / (15.0 * AREA);
    for (row, per_watt) in [bars + air, air].into_iter().enumerate() {
        close(
            response.reference_temperatures[row],
            ROOM + 1.5 * per_watt,
            1e-8,
        );
        close(response.steady.temperatures[(row, 0)], 1.0, 1e-10);
        close(
            response.steady.temperatures[(row, 1)],
            per_watt,
            1e-9 * per_watt,
        );
    }

    // A warmer room only makes the device larger. The heater also makes the temperature jump at the joint. There, the two bonded
    // faces strain each other, which the links do not know; the length changes little by that.
    let network = LinearModel::new(&device, "rig", &[]).unwrap();
    for (load, tolerance) in [(0, 1e-9), (1, 1e-2)] {
        let expected = network
            .response()
            .steady
            .motions
            .fixed_view::<6, 1>(18, load);
        let found = response.steady.motions.fixed_view::<6, 1>(6, load);
        println!("{load}: {found:?} {expected:?}");
        close(found[3], expected[3], tolerance * expected[3].abs());
    }
}

/// A fin: a bar heated at one end that gives heat to the air on its four long sides.
///
/// Evidence A: the tip has `1 / cosh(m L)` of the rise of the root, with `m² = h P / (k A)`. The closed form takes each
/// cross-section as one temperature, which costs about `h b / (2 k)` for the half width `b`, here 1.3e-3.
#[test]
fn a_fin() {
    let (film, width, length) = (15.0, 0.005, 0.1);
    let device = device(
        json!([metal("metal", 15.0, ALPHA)]),
        json!([part("bar", "metal", [length, width, width])]),
        [
            json!([node("root", "bar", length), node("tip", "bar", length)]),
            json!([
                air("top", "root", length * width, given(film), 0.0),
                air("bottom", "root", length * width, given(film), 0.0),
                air("left", "tip", length * width, given(film), 0.0),
                air("right", "tip", length * width, given(film), 0.0)
            ]),
            json!([source("heater", "root", 0.0)]),
        ],
        json!({ "base": "rig", "frames": [{ "id": "rig", "part": "bar" }], "links": [] }),
    );
    let map = map(&json!({
        "version": 1, "mesh_frame": "rig", "parts": [{ "part": "bar", "region": "bar" }],
        "couplings": [{ "coupling": "top", "surface": "z1" }, { "coupling": "bottom", "surface": "z0" },
            { "coupling": "left", "surface": "y0" }, { "coupling": "right", "surface": "y1" }],
        "sources": [{ "source": "heater", "place": on_surface("x0") }],
        "nodes": [{ "node": "root", "place": on_surface("x0") }, { "node": "tip", "place": on_surface("x1") }],
        "frames": [{ "frame": "rig", "surface": "x0" }]
    }));
    let ends = [0.0, width];
    let mesh = mesh(
        [&steps(0.0, length, 20), &ends, &ends],
        &[Block("bar", LOW, HIGH)],
        &[
            Plane("x0", 0, 0.0, LOW, HIGH),
            Plane("x1", 0, length, LOW, HIGH),
            Plane("y0", 1, 0.0, LOW, HIGH),
            Plane("y1", 1, width, LOW, HIGH),
            Plane("z0", 2, 0.0, LOW, HIGH),
            Plane("z1", 2, width, LOW, HIGH),
        ],
    );
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let per_watt = model.response().steady.temperatures.column(1);

    let m = (film * 4.0 * width / (15.0 * width * width)).sqrt();
    let root = 1.0 / ((film * 4.0 * width * 15.0 * width * width).sqrt() * (m * length).tanh());
    println!(
        "root {} tip {}",
        per_watt[0] / root - 1.0,
        per_watt[1] * (m * length).cosh() / root - 1.0
    );
    close(per_watt[0] / root, 1.0, 3e-3);
    close(per_watt[1] * (m * length).cosh() / root, 1.0, 3e-3);
}

/// A pose in the form of the manifest.
fn pose(pose: &Isometry3<f64>) -> Value {
    json!({ "rotation": pose.rotation.coords.as_slice(), "translation": pose.translation.vector.as_slice() })
}

fn isometry(way: [f64; 3], angles: [f64; 3]) -> Isometry3<f64> {
    Isometry3::from_parts(
        way.into(),
        UnitQuaternion::from_euler_angles(angles[0], angles[1], angles[2]),
    )
}

/// A plate with two heaters on its back and a film on its front bends. The temperature is linear across it. The frames at its ends are turned in any
/// direction, and that of the mesh is neither the base nor the datum.
fn plate(film: &Value, emissivity: f64) -> (Device, MeshMap, thermo_fem::mesh::Mesh) {
    let area = 0.2 * 0.04;
    let left = isometry([-0.1, 0.0, 0.005], [0.3, -0.7, 1.1]);
    let right = isometry([0.1, 0.0, 0.005], [-1.2, 0.4, 2.0]);
    let up = left.rotation.inverse() * Vector3::z();
    let gradient = json!({ "low": "back", "high": "front", "distance": 0.01, "direction": up.as_slice(), "middle": 0.0 });
    let from_left = |id: &str, to: &Isometry3<f64>| {
        let mut link = link(
            id,
            "left",
            id,
            [0.0; 3],
            &["back", "front"],
            gradient.clone(),
        );
        link["a_se3_b"] = pose(&left.inv_mul(to));
        link
    };
    let device = device(
        json!([metal("metal", K, ALPHA)]),
        json!([part("plate", "metal", [0.2, 0.04, 0.01])]),
        [
            json!([node("back", "plate", 0.2), node("front", "plate", 0.2)]),
            json!([
                conduction("back", "front", "plate", 0.01, area),
                air("air", "front", area, film.clone(), emissivity)
            ]),
            json!([source("first", "back", 1.5), source("second", "back", 2.5)]),
        ],
        json!({ "base": "left",
            "frames": [{ "id": "rig", "part": "plate" }, { "id": "left", "part": "plate" }, { "id": "right", "part": "plate" }],
            "links": [from_left("rig", &Isometry3::identity()), from_left("right", &right)] }),
    );
    let map = map(&json!({
        "version": 1, "mesh_frame": "rig", "parts": [{ "part": "plate", "region": "plate" }],
        "couplings": [{ "coupling": "air", "surface": "front" }],
        "sources": [{ "source": "second", "place": on_surface("back") }, { "source": "first", "place": on_surface("back") }],
        "nodes": [{ "node": "back", "place": on_surface("back") }, { "node": "front", "place": on_surface("front") }],
        "frames": [{ "frame": "right", "surface": "right" }, { "frame": "left", "surface": "left" }],
        "left_out": { "frames": ["rig"] }
    }));
    let mesh = mesh(
        [
            &steps(-0.1, 0.1, 8),
            &steps(-0.02, 0.02, 2),
            &steps(0.0, 0.01, 1),
        ],
        &[Block("plate", LOW, HIGH)],
        &[
            Plane("back", 2, 0.0, LOW, HIGH),
            Plane("front", 2, 0.01, LOW, HIGH),
            Plane("left", 0, -0.1, LOW, HIGH),
            Plane("right", 0, 0.1, LOW, HIGH),
        ],
    );
    (device, map, mesh)
}

/// Evidence A: the free plate bends into a sphere. Its displacement is a quadratic polynomial, which the elements contain, so all
/// components agree with the closed form of the network: per load, and for other loads by the full model with its curved laws for air and
/// radiation.
#[test]
fn a_plate_with_a_gradient() {
    let natural = json!({ "kind": "natural", "height": 0.2, "factor": exact(1.0) });
    for (film, emissivity) in [(given(500.0), 0.0), (natural, 0.7)] {
        let (device, map, mesh) = plate(&film, emissivity);
        let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
        for (datum, other) in [("left", 1), ("right", 0)] {
            let model = MeshedModel::new(&meshed, datum).unwrap();
            let network = LinearModel::new(&device, datum, &[]).unwrap();
            let (found, expected) = (model.response(), network.response());
            assert_eq!(found.frame_ids, ["left", "right"]);
            assert_eq!(found.load_ids, expected.load_ids);
            // The network has the frame `rig` in front.
            let pose = found.reference_poses[other].inv_mul(&expected.reference_poses[other + 1]);
            assert!(pose.rotation.angle() < 1e-12 && pose.translation.vector.norm() < 1e-15);
            for load in 0..3 {
                let of = |response: &ThermalResponse, frame: usize| {
                    response
                        .steady
                        .motions
                        .fixed_view::<6, 1>(6 * frame, load)
                        .into_owned()
                };
                let (found, expected) = (of(found, other), of(expected, other + 1));
                assert!(
                    (found - expected).amax() < 1e-9 * expected.amax(),
                    "{found:?} {expected:?}"
                );
            }
            let changes = (&found.steady.temperatures - &expected.steady.temperatures).amax();
            assert!(
                changes < 1e-9 * expected.steady.temperatures.amax(),
                "{changes}"
            );

            let loads = Loads {
                ambient_temperature: ROOM + 10.0,
                source_powers: vec![6.0, 0.5],
            };
            let (found, expected) = (
                model.full(&loads).unwrap().prediction,
                network.full(&loads).unwrap(),
            );
            assert!(
                (found.motions[other] - expected.motions[other + 1]).amax()
                    < 1e-9 * expected.motions[other + 1].amax()
            );
            for (found, expected) in found.temperatures.iter().zip(&expected.temperatures) {
                close(*found, *expected, 1e-7);
            }
        }
    }
}
