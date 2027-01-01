//! Deformation: two bonded strips, a device that is a tree in both models, and a frame that is closed.

mod common;

use common::*;
use nalgebra::Vector6;
use serde_json::{Value, json};
use thermo_vision_fem::{MeshedDevice, MeshedModel};
use thermo_vision_graph::{LinearModel, ThermalResponse};

/// Motion of a frame per unit of a load.
fn motion(response: &ThermalResponse, frame: &str, load: &str) -> Vector6<f64> {
    let frame = response
        .frame_ids
        .iter()
        .position(|id| id == frame)
        .expect("the response has it");
    let load = response
        .load_ids
        .iter()
        .position(|id| id == load)
        .expect("the response has it");
    response
        .steady
        .motions
        .fixed_view::<6, 1>(6 * frame, load)
        .into_owned()
}

fn metal_with(id: &str, expansion: f64, modulus: f64) -> Value {
    let mut metal = metal(id, K, expansion);
    metal["elastic_modulus"] = exact(modulus);
    metal
}

/// Evidence A: two bonded strips of equal thickness in a warmer room have the curvature of Timoshenko (1925),
/// `24 Δα / (h (12 + (1 + n)(1 + 1/n)))` per kelvin, with the total thickness `h` and the ratio `n` of the moduli. With equal
/// Poisson's ratios it is the same for a strip and a wide plate. The ends of the strips bend differently, so the slope is taken between
/// two places of the top, far from the ends.
#[test]
fn two_bonded_strips() {
    let (thick, long) = (0.001, 0.06);
    let device = device(
        json!([
            metal_with("aluminium", 23e-6, 70e9),
            metal_with("steel", 12e-6, 200e9)
        ]),
        json!([
            part("low", "aluminium", [long, 0.002, thick]),
            part("high", "steel", [long, 0.002, thick])
        ]),
        [
            json!([node("low", "low", long), node("high", "high", long)]),
            json!([air("air", "low", long * 0.002, given(10.0), 0.0),
                { "kind": "contact", "id": "bond", "a": "low", "b": "high", "coefficient": exact(1e4), "area": long * 0.002 }]),
            json!([]),
        ],
        json!({ "base": "left", "frames": [{ "id": "left", "part": "high" }, { "id": "right", "part": "high" }],
            "links": [link("top", "left", "right", [0.03, 0.0, 0.0], &["high"], Value::Null)] }),
    );
    let map = map(&json!({
        "version": 1, "mesh_frame": "left",
        "parts": [{ "part": "low", "region": "low" }, { "part": "high", "region": "high" }],
        "couplings": [{ "coupling": "air", "surface": "bottom" }, { "coupling": "bond", "surface": "bond" }],
        "sources": [], "nodes": [{ "node": "low", "place": in_region("low") }, { "node": "high", "place": in_region("high") }],
        "frames": [{ "frame": "left", "surface": "left" }, { "frame": "right", "surface": "right" }]
    }));
    // The first frame is the origin: 15 mm from the end and on the top.
    let x = steps(-0.015, 0.045, 60);
    let near = |at: f64| ([at - 0.0011, -1.0, -1.0], [at + 0.0011, 1.0, 1.0]);
    let (left, right) = (near(0.0), near(0.03));
    let mesh = mesh(
        [&x, &steps(-0.001, 0.001, 2), &[-0.002, -0.001, 0.0]],
        &[
            Block("low", LOW, [1.0, 1.0, -0.001]),
            Block("high", LOW, HIGH),
        ],
        &[
            Plane("bottom", 2, -0.002, LOW, HIGH),
            Plane("bond", 2, -0.001, LOW, HIGH),
            Plane("left", 2, 0.0, left.0, left.1),
            Plane("right", 2, 0.0, right.0, right.1),
        ],
    );
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "left").unwrap();
    let n: f64 = 70.0 / 200.0;
    let curvature = 24.0 * (23e-6 - 12e-6) / (2.0 * thick * (12.0 + (1.0 + n) * (1.0 + 1.0 / n)));
    let found = motion(model.response(), "right", "ambient")[1];
    // The lower strip expands more, so the far end rises, which is a turn against the y axis.
    assert!(
        (found / (-curvature * 0.03) - 1.0).abs() < 1e-8,
        "{found:e}, closed form {:e}",
        curvature * 0.03
    );
}

/// A closed frame: two horizontal beams of one piece with two posts between them. The right post is warm.
mod frame {
    use super::*;

    pub const SPAN: f64 = 0.2;
    pub const WIDE: f64 = 0.004;
    /// Between the middles of the beams.
    pub const HEIGHT: f64 = 0.1;
    pub const POST: f64 = HEIGHT - WIDE;

    pub struct Meshed {
        pub response: ThermalResponse,
        pub residuals: nalgebra::DMatrix<f64>,
        pub distances: Vec<f64>,
    }

    pub fn in_both(fine: usize) -> (Meshed, ThermalResponse) {
        let side = 4.0 * WIDE * POST;
        let ends = WIDE * WIDE;
        let bar = [SPAN + WIDE, WIDE, WIDE];
        let joint = |id: &str, a: &str, b: &str| json!({ "kind": "contact", "id": id, "a": a, "b": b, "coefficient": exact(1e7), "area": ends });
        let up = |z: f64| [0.0, 0.0, z];
        let across = |x: f64| [x, 0.0, 0.0];
        let straight = Value::Null;
        let device = device(
            json!([metal("beam", 1e7, ALPHA), metal("post", K, ALPHA)]),
            json!([
                part("base", "beam", bar),
                part("top", "beam", bar),
                part("left", "post", [WIDE, WIDE, POST]),
                part("right", "post", [WIDE, WIDE, POST])
            ]),
            [
                json!([
                    node("base", "base", SPAN),
                    node("top", "top", SPAN),
                    node("left", "left", POST),
                    node("right", "right", POST)
                ]),
                json!([
                    joint("base-left", "base", "left"),
                    joint("left-top", "left", "top"),
                    joint("base-right", "base", "right"),
                    joint("right-top", "right", "top"),
                    air("base-air", "base", ends, given(1e7), 0.0),
                    air("top-air", "top", ends, given(1e7), 0.0),
                    air("left-air", "left", side, given(1e-3), 0.0),
                    air("right-air", "right", side, given(1e-3), 0.0)
                ]),
                json!([source("heater", "right", 0.0)]),
            ],
            json!({ "base": "rig",
                "frames": [
                    { "id": "rig", "part": "base" }, { "id": "base_right", "part": "base" },
                    { "id": "left_foot", "part": "left" }, { "id": "left_head", "part": "left" },
                    { "id": "right_foot", "part": "right" }, { "id": "right_head", "part": "right" },
                    { "id": "top_left", "part": "top" }, { "id": "top_right", "part": "top" }],
                "links": [
                    link("base", "rig", "base_right", across(SPAN), &["base"], straight.clone()),
                    link("left", "left_foot", "left_head", up(HEIGHT), &["left"], straight.clone()),
                    link("right", "right_foot", "right_head", up(HEIGHT), &["right"], straight.clone()),
                    link("top", "top_left", "top_right", across(SPAN), &["top"], straight)],
                "joints": [
                    { "id": "a", "a": "rig", "b": "left_foot", "released": false },
                    { "id": "b", "a": "left_head", "b": "top_left", "released": false },
                    { "id": "c", "a": "base_right", "b": "right_foot", "released": false },
                    { "id": "d", "a": "right_head", "b": "top_right", "released": true }] }),
        );
        let map = map(&json!({
            "version": 1, "mesh_frame": "rig",
            "parts": (["base", "top", "left", "right"].map(|id| json!({ "part": id, "region": id }))),
            "couplings": (["base-left", "left-top", "base-right", "right-top", "base-air", "top-air", "left-air", "right-air"]
                .map(|id| json!({ "coupling": id, "surface": id }))),
            "sources": [{ "source": "heater", "place": in_region("right") }],
            "nodes": (["base", "top", "left", "right"].map(|id| json!({ "node": id, "place": in_region(id) }))),
            "frames": [{ "frame": "rig", "surface": "base-air" }, { "frame": "top_left", "surface": "top-air" },
                { "frame": "base_right", "surface": "base-end" }, { "frame": "top_right", "surface": "top-end" }],
            "left_out": { "frames": ["left_foot", "left_head", "right_foot", "right_head"] }
        }));
        // The origin lies in the middle of the left end of the base.
        let half = WIDE / 2.0;
        let x = join(&[
            steps(-half, half, fine),
            steps(half, SPAN - half, 20 * fine),
            steps(SPAN - half, SPAN + half, fine),
        ]);
        let z = join(&[
            steps(-half, half, fine),
            steps(half, HEIGHT - half, 10 * fine),
            steps(HEIGHT - half, HEIGHT + half, fine),
        ]);
        let (low, high) = ([0.0, 0.0, half], [0.0, 0.0, HEIGHT - half]);
        let post = |x: f64| ([x - half, -1.0, low[2]], [x + half, 1.0, high[2]]);
        let (left, right) = (post(0.0), post(SPAN));
        let base = ([-1.0; 3], [1.0, 1.0, half]);
        let top = ([-1.0, -1.0, HEIGHT - half], [1.0; 3]);
        let mut data = mesh_data(
            [&x, &steps(-half, half, fine), &z],
            &[
                Block("base", base.0, base.1),
                Block("top", top.0, top.1),
                Block("left", left.0, left.1),
                Block("right", right.0, right.1),
            ],
            &[
                Plane("base-left", 2, half, LOW, [half, 1.0, 1.0]),
                Plane("left-top", 2, HEIGHT - half, LOW, [half, 1.0, 1.0]),
                Plane("base-right", 2, half, [SPAN - half, -1.0, -1.0], HIGH),
                Plane(
                    "right-top",
                    2,
                    HEIGHT - half,
                    [SPAN - half, -1.0, -1.0],
                    HIGH,
                ),
                Plane("base-air", 0, -half, base.0, base.1),
                Plane("top-air", 0, -half, top.0, top.1),
                Plane("base-end", 0, SPAN + half, base.0, base.1),
                Plane("top-end", 0, SPAN + half, top.0, top.1),
                Plane("l1", 0, -half, left.0, left.1),
                Plane("l2", 0, half, left.0, left.1),
                Plane("l3", 1, -half, left.0, left.1),
                Plane("l4", 1, half, left.0, left.1),
                Plane("r1", 0, SPAN - half, right.0, right.1),
                Plane("r2", 0, SPAN + half, right.0, right.1),
                Plane("r3", 1, -half, right.0, right.1),
                Plane("r4", 1, half, right.0, right.1),
            ],
        );
        for (name, letter) in [("left-air", 'l'), ("right-air", 'r')] {
            let mut all = Vec::new();
            data.surfaces.retain(|(side, triangles)| {
                let belongs = side.len() == 2 && side.starts_with(letter);
                if let (true, thermo_fem::mesh::Triangles::Tri6(some)) = (belongs, triangles) {
                    all.extend(some);
                }
                !belongs
            });
            data.surfaces
                .push((name.to_owned(), thermo_fem::mesh::Triangles::Tri6(all)));
        }
        let mesh = thermo_fem::mesh::Mesh::new(data).expect("the blocks fit together");
        let meshed = MeshedDevice::new(&device, &map, &mesh).expect("the map fits");
        for check in meshed.sizes() {
            assert!(
                (check.meshed / check.described - 1.0).abs() < 1e-9,
                "{check:?}"
            );
        }
        let model = MeshedModel::new(&meshed, "rig").expect("the device has a state");
        let network = LinearModel::new(&device, "rig", &[]).expect("the device has a state");
        let found = Meshed {
            response: model.response().clone(),
            residuals: model.residuals().clone(),
            distances: model.distances().to_vec(),
        };
        (found, network.response().clone())
    }
}

/// Evidence A: one material in a warmer room only becomes larger, closed or not. The faces grow by themselves, which the fit leaves over.
#[test]
fn a_closed_frame_in_a_warmer_room() {
    let (model, network) = frame::in_both(1);
    for (name, face_moves_farther) in [
        ("top_left", 0.0),
        ("base_right", frame::WIDE),
        ("top_right", frame::WIDE),
    ] {
        let (found, tree) = (
            motion(&model.response, name, "ambient"),
            motion(&network, name, "ambient"),
        );
        // The faces lie half the width outside of the origins, one to the left and the other to the right.
        let farther = Vector6::new(0.0, 0.0, 0.0, ALPHA * face_moves_farther, 0.0, 0.0);
        assert!(
            (found - tree - farther).amax() < 1e-7 * ALPHA,
            "{name}: {found:?} {tree:?}"
        );
    }
    assert!(
        model
            .distances
            .iter()
            .all(|distance| (distance - frame::WIDE / 2.0).abs() < 1e-12)
    );
    let growth = ALPHA * frame::WIDE / 6.0_f64.sqrt();
    let left: Vec<f64> = model.residuals.column(0).iter().copied().collect();
    assert!(
        left.iter().all(|left| (left / growth - 1.0).abs() < 1e-5),
        "{left:?} {growth}"
    );
}

/// Evidence A: the warm post is longer by `δ`. Its ends are as cold as the beams, so nothing else strains the corners. The frame then
/// bends like four beams with stiff corners: the upper left one turns by `3 H δ / (L (L + 3 H))` against the lower left one,
/// for the span `L` and the height `H` between the middles of the beams. The corners are not stiff but 4 mm of metal in 200 mm, so 2 % are
/// left. The network, which has released the joint at the upper right, has no turn at all.
///
/// The face of the frame stays flat to a thousandth of its motion, so its pose means something.
#[test]
fn a_closed_frame_with_a_warm_post() {
    for fine in [1, 2] {
        let (model, network) = frame::in_both(fine);
        let warm =
            model.response.steady.temperatures[(3, 1)] - model.response.steady.temperatures[(2, 1)];
        let longer = ALPHA * warm * frame::POST;
        let (span, height) = (frame::SPAN, frame::HEIGHT);
        let turn = 3.0 * height * longer / (span * (span + 3.0 * height));
        let found = motion(&model.response, "top_left", "heater");
        let left = model.residuals[(1, 1)] / found.fixed_rows::<3>(3).norm();
        println!(
            "{}x: turn {:.3e}, beams {turn:.3e}, left over {left:.1e}",
            fine, found[1]
        );
        assert!((found[1] / -turn - 1.0).abs() < 0.02);
        assert!(left < 2e-3);
        assert!(motion(&network, "top_left", "heater")[1].abs() < 1e-12);
    }
}

/// A device that is a tree: a plate that is heated on its back and cooled on its front, and a post on the front near one end. Both models
/// give the motion of the top of the post against the other end of the plate.
///
/// In a warmer room they agree, because everything only grows. With the heater they differ by 2 to 6 %, and not because of the mesh, as the
/// finer one shows: no heat leaves the plate under the foot of the post. There the plate and the post are warmer than one temperature
/// for the whole front says, which makes the post longer, and the foot stiffens the plate.
#[test]
fn a_tree_in_both_models() {
    let (coarse, network) = tree::in_both(1);
    let (fine, _) = tree::in_both(2);
    let of = |response: &ThermalResponse, load| motion(response, "head", load);
    let room = of(&network, "ambient");
    assert!((of(&coarse, "ambient") - room).amax() < 1e-9 * room.amax());

    let (coarse, found, tree) = (
        of(&coarse, "heater"),
        of(&fine, "heater"),
        of(&network, "heater"),
    );
    for (i, name, allowed) in [
        (1, "turn about y", 0.03),
        (3, "along x", 0.03),
        (5, "along z", 0.06),
    ] {
        println!(
            "{name}: mesh {:.3e}, network {:.3e}, {:+.1} %",
            found[i],
            tree[i],
            100.0 * (found[i] / tree[i] - 1.0)
        );
        assert!((found[i] / tree[i] - 1.0).abs() < allowed, "{name}");
        assert!((found[i] / coarse[i] - 1.0).abs() < 1e-3, "{name}");
    }
    // The warmer post explains most of the height.
    let warmer = fine.steady.temperatures[(2, 1)] - network.steady.temperatures[(2, 1)];
    let part = ALPHA * warmer * 0.05 / (found[5] - tree[5]);
    println!("{part}");
    assert!((0.7..1.0).contains(&part), "{part}");
}

mod tree {
    use super::*;

    const LONG: f64 = 0.2;
    const WIDE: f64 = 0.04;
    const THICK: f64 = 0.01;
    /// Of the post, which is as wide as the plate.
    const FOOT: f64 = 0.01;
    const HIGH_POST: f64 = 0.05;

    pub fn in_both(fine: usize) -> (ThermalResponse, ThermalResponse) {
        let area = LONG * WIDE;
        let free = (LONG - FOOT) * WIDE;
        let gradient = json!({ "low": "back", "high": "front", "distance": THICK, "direction": [0.0, 0.0, 1.0], "middle": THICK / 2.0 });
        let device = device(
            json!([metal("metal", K, ALPHA)]),
            json!([
                part("plate", "metal", [LONG, WIDE, THICK]),
                part("post", "metal", [FOOT, WIDE, HIGH_POST])
            ]),
            [
                json!([
                    node("back", "plate", LONG),
                    node("front", "plate", LONG),
                    node("post", "post", HIGH_POST)
                ]),
                json!([conduction("back", "front", "plate", THICK, area), air("air", "front", free, given(500.0), 0.0),
                    { "kind": "contact", "id": "foot", "a": "front", "b": "post", "coefficient": exact(1e4), "area": FOOT * WIDE }]),
                json!([source("heater", "back", 4.0)]),
            ],
            json!({ "base": "end",
                "frames": [{ "id": "end", "part": "plate" }, { "id": "below", "part": "plate" },
                    { "id": "foot", "part": "post" }, { "id": "head", "part": "post" }],
                "links": [link("plate", "end", "below", [0.18, 0.0, THICK / 2.0], &["back", "front"], gradient),
                    link("post", "foot", "head", [0.0, 0.0, HIGH_POST], &["post"], Value::Null)],
                "joints": [{ "id": "foot", "a": "below", "b": "foot", "released": false }] }),
        );
        let map = map(&json!({
            "version": 1, "mesh_frame": "end",
            "parts": [{ "part": "plate", "region": "plate" }, { "part": "post", "region": "post" }],
            "couplings": [{ "coupling": "air", "surface": "front" }, { "coupling": "foot", "surface": "foot" }],
            "sources": [{ "source": "heater", "place": on_surface("back") }],
            "nodes": [{ "node": "back", "place": on_surface("back") }, { "node": "front", "place": on_surface("front") },
                { "node": "post", "place": in_region("post") }],
            "frames": [{ "frame": "end", "surface": "end" }, { "frame": "head", "surface": "head" }],
            "left_out": { "frames": ["below", "foot"] }
        }));
        // The origin lies in the middle of the left end of the plate. The post stands 15 to 25 mm from the other end.
        let (near, far) = (0.18 - FOOT / 2.0, 0.18 + FOOT / 2.0);
        let x = join(&[
            steps(0.0, near, 9 * fine),
            steps(near, far, fine),
            steps(far, LONG, fine),
        ]);
        let top = THICK / 2.0;
        let z = join(&[
            steps(-top, top, fine),
            steps(top, top + HIGH_POST, 4 * fine),
        ]);
        let mut data = mesh_data(
            [&x, &steps(-WIDE / 2.0, WIDE / 2.0, 2 * fine), &z],
            &[
                Block("plate", LOW, [1.0, 1.0, top]),
                Block("post", [near, -1.0, top], [far, 1.0, 1.0]),
            ],
            &[
                Plane("back", 2, -top, LOW, HIGH),
                Plane("foot", 2, top, [near, -1.0, -1.0], [far, 1.0, 1.0]),
                Plane("front", 2, top, LOW, [near, 1.0, 1.0]),
                Plane("rest", 2, top, [far, -1.0, -1.0], HIGH),
                Plane("end", 0, 0.0, LOW, HIGH),
                Plane("head", 2, top + HIGH_POST, LOW, HIGH),
            ],
        );
        let rest = data.surfaces.remove(3).1;
        if let (thermo_fem::mesh::Triangles::Tri6(all), thermo_fem::mesh::Triangles::Tri6(rest)) =
            (&mut data.surfaces[2].1, rest)
        {
            all.extend(rest);
        }
        let mesh = thermo_fem::mesh::Mesh::new(data).expect("the blocks fit together");
        let meshed = MeshedDevice::new(&device, &map, &mesh).expect("the map fits");
        for check in meshed.sizes() {
            assert!(
                (check.meshed / check.described - 1.0).abs() < 1e-9,
                "{check:?}"
            );
        }
        let model = MeshedModel::new(&meshed, "end").expect("the device has a state");
        let network = LinearModel::new(&device, "end", &[]).expect("the device has a state");
        (model.response().clone(), network.response().clone())
    }
}
