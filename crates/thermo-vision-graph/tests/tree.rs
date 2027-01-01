//! Motions of frames against closed forms (evidence A).

use nalgebra::{Isometry3, Translation3, UnitQuaternion, Vector3, Vector6};
use thermo_vision_device::{
    Device, Frame, Gradient, Joint, Layer, Link, LinkBody, Material, Mechanics, Part, Pose, Shape,
    WeightedNode,
};
use thermo_vision_graph::{LoadPoint, Loads, MechanicalError, MechanicalTree, ThermalNetwork};

mod common;
use common::*;

/// The value of the worked examples, in 1/K.
const ALPHA: f64 = 24e-6;

fn node(id: &str) -> WeightedNode {
    WeightedNode {
        node: id.into(),
        weight: 1.0,
    }
}

fn pose(isometry: &Isometry3<f64>) -> Pose {
    Pose {
        rotation: isometry.rotation.coords.into(),
        translation: isometry.translation.vector.into(),
    }
}

fn shift(x: f64, y: f64, z: f64) -> Isometry3<f64> {
    Isometry3::translation(x, y, z)
}

/// An arbitrary rotation and translation.
fn oblique() -> Isometry3<f64> {
    Isometry3::from_parts(
        Translation3::new(0.03, -0.05, 0.02),
        UnitQuaternion::from_euler_angles(0.4, -1.1, 2.0),
    )
}

/// Expansion with the mean of the nodes `low` and `high`.
fn uniform() -> LinkBody {
    LinkBody::Solid {
        mean: vec![node("low"), node("high")],
        gradient: None,
    }
}

/// Expansion and bending with the nodes `low` and `high` at the given distance.
fn bending(direction: Vector3<f64>, distance: f64, middle: f64) -> LinkBody {
    LinkBody::Solid {
        mean: vec![node("low"), node("high")],
        gradient: Some(Gradient {
            low: "low".into(),
            high: "high".into(),
            distance,
            direction: direction.into(),
            middle,
        }),
    }
}

/// `(expansion, elastic modulus)` of the materials `first`, which is that of all parts, and `second`.
type Materials = [(f64, f64); 2];

const ALUMINIUM_AND_STEEL: Materials = [(ALPHA, 70e9), (12e-6, 210e9)];

/// Frames `f0`, `f1`, … in a row, all on one part, with a link between neighbours. The nodes are `low` and
/// `high`.
fn chain(links: Vec<(Isometry3<f64>, LinkBody)>, materials: Materials) -> Device {
    let nodes = vec![lump("low"), lump("high")];
    let couplings = vec![
        conductance("low", "high", 1.0),
        conductance("high", "ambient", 1.0),
    ];
    let mut manifest = device(nodes, couplings, 1.0, None).manifest().clone();
    manifest.materials = ["first", "second"]
        .iter()
        .zip(materials)
        .map(|(id, (expansion, modulus))| Material {
            id: (*id).into(),
            density: None,
            specific_heat: None,
            conductivity: None,
            expansion: Some(exact(expansion)),
            elastic_modulus: Some(exact(modulus)),
            poisson_ratio: None,
        })
        .collect();
    manifest.parts = vec![Part {
        id: "part".into(),
        material: "first".into(),
        shape: Shape::Box { size: [0.1; 3] },
    }];
    manifest.mechanics = Some(Mechanics {
        base: "f0".into(),
        frames: (0..=links.len())
            .map(|i| Frame {
                id: format!("f{i}"),
                part: "part".into(),
            })
            .collect(),
        links: links
            .into_iter()
            .enumerate()
            .map(|(i, (a_se3_b, body))| Link {
                id: format!("l{i}"),
                a: format!("f{i}"),
                b: format!("f{}", i + 1),
                a_se3_b: pose(&a_se3_b),
                body,
            })
            .collect(),
        joints: vec![],
    });
    Device::new(manifest).expect("the test device is valid")
}

/// Motions relative to `f0` for changes of the nodes `low` and `high`.
fn motions(device: &Device, changes: [f64; 2]) -> Vec<Vector6<f64>> {
    let tree = MechanicalTree::new(device).expect("the test device has a tree");
    tree.motions(&changes, "f0")
        .expect("the changes fit the device")
}

fn last(device: &Device, changes: [f64; 2]) -> Vector6<f64> {
    *motions(device, changes)
        .last()
        .expect("the test device has frames")
}

#[track_caller]
fn assert_motion(found: &Vector6<f64>, rotation: Vector3<f64>, translation: Vector3<f64>) {
    let expected = Vector6::from_iterator(rotation.iter().chain(&translation).copied());
    // Rounding: motions here are about 1e-6 to 1e-3.
    assert!((found - expected).amax() < 1e-17, "{found}{expected}");
}

/// 50 mm of aluminium grow by 12 µm for 10 K. Nothing turns, whatever the axes and the number of links.
#[test]
fn a_uniform_change_is_pure_growth() {
    let found = last(
        &chain(
            vec![(shift(0.05, 0.0, 0.0), uniform())],
            ALUMINIUM_AND_STEEL,
        ),
        [10.0; 2],
    );
    assert_motion(&found, Vector3::zeros(), Vector3::new(12e-6, 0.0, 0.0));

    let device = chain(vec![(oblique(), uniform()); 4], ALUMINIUM_AND_STEEL);
    let tree = MechanicalTree::new(&device).unwrap();
    let poses = tree.poses("f0").unwrap();
    for (pose, motion) in poses.iter().zip(motions(&device, [10.0; 2])) {
        // The distance from the base, in the axes of the frame.
        let grown = pose.rotation.inverse() * pose.translation.vector * (10.0 * ALPHA);
        assert_motion(&motion, Vector3::zeros(), grown);
    }
}

/// Displacement and rotation of a free body with the temperature `gradient × z`:
/// `u = α G (x z, y z, (z² − x² − y²) / 2)` and half of its curl, `α G (−y, x, 0)`.
fn exact_bending(gradient: f64, at: Vector3<f64>) -> (Vector3<f64>, Vector3<f64>) {
    let (x, y, z) = (at.x, at.y, at.z);
    let scale = ALPHA * gradient;
    (
        scale * Vector3::new(-y, x, 0.0),
        scale * Vector3::new(x * z, y * z, 0.5 * (z * z - x * x - y * y)),
    )
}

/// 2 K across 5 mm and a length of 60 mm: 576 µrad, and the end is 17.3 µm away from the tangent. The warm side
/// becomes longer, so the end bends away from it.
#[test]
fn a_gradient_bends_a_free_body() {
    let bar = |x: f64, y: f64, z: f64| {
        let body = bending(Vector3::z(), 0.005, 0.0);
        chain(vec![(shift(x, y, z), body)], ALUMINIUM_AND_STEEL)
    };
    let found = last(&bar(0.06, 0.0, 0.0), [-1.0, 1.0]);
    assert_close(found[1], 576e-6, 1e-12);
    assert_close(found[5], -17.28e-6, 1e-12);
    // To a point outside the axis, for example a seat on the surface.
    let found = last(&bar(0.06, -0.02, 0.01), [-1.0, 1.0]);
    let (rotation, translation) = exact_bending(400.0, Vector3::new(0.06, -0.02, 0.01));
    assert_motion(&found, rotation, translation);
}

/// A frame on the surface of the bar, 2.5 mm above its middle, follows material that is 1 K warmer.
#[test]
fn the_middle_of_the_gradient_matters() {
    let bar = |middle: f64| {
        let body = bending(Vector3::z(), 0.005, middle);
        chain(vec![(shift(0.06, 0.0, 0.0), body)], ALUMINIUM_AND_STEEL)
    };
    assert_eq!(last(&bar(0.0), [-1.0, 1.0])[3], 0.0);
    assert_close(last(&bar(-0.0025), [-1.0, 1.0])[3], ALPHA * 0.06, 1e-12);
}

/// The same body in other axes: the motion turns with them.
#[test]
fn bending_does_not_depend_on_the_axes() {
    let turn = oblique().rotation;
    let way = Vector3::new(0.06, -0.02, 0.01);
    let (rotation, translation) = exact_bending(400.0, way);
    // Frame a turned by `turn`, and frame b by something else.
    let b_axes = UnitQuaternion::from_euler_angles(1.0, 0.2, -0.7);
    let a_se3_b = Isometry3::from_parts(Translation3::from(turn * way), turn * b_axes);
    let body = bending(turn * Vector3::z(), 0.005, 0.0);
    let found = last(
        &chain(vec![(a_se3_b, body)], ALUMINIUM_AND_STEEL),
        [-1.0, 1.0],
    );
    let into_b = b_axes.inverse();
    assert_motion(&found, into_b * rotation, into_b * translation);
}

/// A bent bar in two pieces is the same bar: the pieces fit exactly, also across the thickness.
#[test]
fn a_divided_link_is_the_same_link() {
    let (first, second) = (shift(0.025, 0.01, 0.004), shift(0.035, -0.03, 0.006));
    let whole = chain(
        vec![(first * second, bending(Vector3::z(), 0.005, 0.001))],
        ALUMINIUM_AND_STEEL,
    );
    let divided = chain(
        vec![
            (first, bending(Vector3::z(), 0.005, 0.001)),
            // Its frame a is 4 mm higher.
            (second, bending(Vector3::z(), 0.005, 0.001 - 0.004)),
        ],
        ALUMINIUM_AND_STEEL,
    );
    let changes = [3.0, 8.0];
    let difference = last(&whole, changes) - last(&divided, changes);
    assert!(difference.amax() < 1e-17, "{difference}");
}

fn layer(material: &str, thickness: f64, node_id: &str) -> Layer {
    Layer {
        material: material.into(),
        thickness,
        mean: vec![node(node_id)],
    }
}

/// `first` with the node `low` below `second` with the node `high`.
fn bonded(thicknesses: [f64; 2], interface: f64) -> LinkBody {
    LinkBody::Bonded {
        low: layer("first", thicknesses[0], "low"),
        high: layer("second", thicknesses[1], "high"),
        direction: [0.0, 0.0, 1.0],
        interface,
    }
}

/// Curvature of two bonded strips after Timoshenko (1925), positive if the second one grows more.
fn timoshenko(thicknesses: [f64; 2], [first, second]: Materials, change: f64) -> f64 {
    let [t1, t2] = thicknesses;
    let (m, n) = (t1 / t2, first.1 / second.1);
    let bracket = 3.0 * (1.0 + m).powi(2) + (1.0 + m * n) * (m * m + 1.0 / (m * n));
    6.0 * (second.0 - first.0) * change * (1.0 + m).powi(2) / ((t1 + t2) * bracket)
}

#[test]
fn two_bonded_layers_bend_like_a_bimetal_strip() {
    // 1 mm of aluminium below 1 mm of steel, 10 K warmer: a radius of 12.0 m.
    let strip = |thicknesses, materials, length| {
        chain(
            vec![(shift(length, 0.0, 0.0), bonded(thicknesses, 0.0))],
            materials,
        )
    };
    let found = last(&strip([1e-3; 2], ALUMINIUM_AND_STEEL, 0.05), [10.0; 2]);
    assert_close(found[1] / 0.05, -8.31e-2, 1e-3);
    assert_close(0.05 / found[1], -12.0, 5e-3);

    // A silicon die on a substrate, with E / (1 − ν): 2.12e-2 1/m per kelvin.
    let die = [
        (2.62e-6, 169e9 / (1.0 - 0.26)),
        (14.5e-6, 27.3e9 / (1.0 - 0.19)),
    ];
    let found = last(&strip([0.3e-3, 0.5e-3], die, 0.008), [1.0; 2]);
    assert_close(found[1] / 0.008, 2.12e-2, 3e-3);

    for (thicknesses, materials) in [
        ([1e-3; 2], ALUMINIUM_AND_STEEL),
        ([0.3e-3, 0.5e-3], die),
        ([1e-6, 1e-2], ALUMINIUM_AND_STEEL),
        ([1e-2, 1e-6], ALUMINIUM_AND_STEEL),
        ([2e-3, 1e-3], [(5e-6, 1e3), (100e-6, 1e13)]),
    ] {
        let curvature = timoshenko(thicknesses, materials, 7.0);
        let found = last(&strip(thicknesses, materials, 0.05), [7.0; 2]);
        assert_close(found[1], curvature * 0.05, 1e-6);
        assert_close(found[5], -0.5 * curvature * 0.05 * 0.05, 1e-6);
    }
}

/// The strain and the slope of the strain, read from the motion, leave no force and no moment in the section. The
/// sums run over many slices.
#[test]
fn bonded_layers_are_in_balance() {
    let thicknesses = [1.3e-3, 0.7e-3];
    let interface = 0.4e-3;
    let changes = [4.0, -9.0];
    let device = chain(
        vec![(shift(0.05, 0.0, 0.0), bonded(thicknesses, interface))],
        ALUMINIUM_AND_STEEL,
    );
    let found = last(&device, changes);
    let slope = found[1] / 0.05;
    // Both frames are `interface` below the bond.
    let strain = found[3] / 0.05 + slope * interface;
    let (mut force, mut moment, mut size) = (0.0, 0.0, 0.0);
    let slices = 2000;
    for layer in 0..2 {
        let (alpha, modulus) = ALUMINIUM_AND_STEEL[layer];
        let thin = thicknesses[layer] / f64::from(slices);
        for i in 0..slices {
            let z = (f64::from(i) + 0.5) * thin * if layer == 0 { -1.0 } else { 1.0 };
            let stress = modulus * (strain + slope * z - alpha * changes[layer]);
            force += stress * thin;
            moment += stress * z * thin;
            size += stress.abs() * thin;
        }
    }
    assert!(force.abs() < 1e-6 * size, "{force} {size}");
    assert!(moment.abs() < 1e-6 * size * 1e-3, "{moment} {size}");
}

/// From the lower face of the first layer to the upper face of the second, 50 mm away: the way along the bottom and
/// then up, the way up and then along the top, and the direct way lead to the same motion. In other axes,
/// everything turns with them.
#[test]
fn bonded_layers_fit_together_at_every_height() {
    let thicknesses = [1.3e-3, 0.7e-3];
    let changes = [4.0, -9.0];
    let (along, up) = (shift(0.05, 0.02, 0.0), shift(0.0, 0.0, 2e-3));
    let run =
        |links: Vec<(Isometry3<f64>, LinkBody)>| last(&chain(links, ALUMINIUM_AND_STEEL), changes);
    let bottom = || bonded(thicknesses, 1.3e-3);
    let top = || bonded(thicknesses, -0.7e-3);
    let direct = run(vec![(along * up, bottom())]);
    let first_along = run(vec![(along, bottom()), (up, bottom())]);
    let first_up = run(vec![(up, bottom()), (along, top())]);
    assert!(direct.fixed_rows::<3>(3).amax() > 1e-6);
    assert!(
        (direct - first_along).amax() < 1e-17,
        "{direct}{first_along}"
    );
    assert!((direct - first_up).amax() < 1e-17, "{direct}{first_up}");

    let turn = oblique().rotation;
    let LinkBody::Bonded {
        low,
        high,
        interface,
        ..
    } = bottom()
    else {
        panic!()
    };
    let turned = LinkBody::Bonded {
        low,
        high,
        direction: (turn * Vector3::z()).into(),
        interface,
    };
    let way = turn * (along * up).translation.vector;
    // Frame b keeps the axes that it had.
    let a_se3_b = Isometry3::from_parts(Translation3::from(way), turn);
    let found = run(vec![(a_se3_b, turned)]);
    assert!((found - direct).amax() < 1e-17, "{found}{direct}");
}

/// Two layers of the same material at the same temperature are one body. A frame above the bond also rises with
/// the thickness below it.
#[test]
fn bonded_layers_without_a_difference_only_grow() {
    let same = [(ALPHA, 70e9), (ALPHA, 200e9)];
    let way = Vector3::new(0.05, 0.02, 0.003);
    let link = (shift(way.x, way.y, way.z), bonded([1e-3, 2e-3], 1e-3));
    let found = last(&chain(vec![link.clone()], same), [10.0; 2]);
    assert!((found.fixed_rows::<3>(3) - way * 10.0 * ALPHA).amax() < 1e-17);
    assert!(found.fixed_rows::<3>(0).amax() < 1e-17);

    // From 1 mm below the bond to 2 mm above it: each layer grows with its own material.
    let across = (shift(0.0, 0.0, 0.003), bonded([1e-3, 2e-3], 1e-3));
    let found = last(&chain(vec![across], ALUMINIUM_AND_STEEL), [10.0, 5.0]);
    assert_close(found[5], 1e-3 * 24e-6 * 10.0 + 2e-3 * 12e-6 * 5.0, 1e-12);
}

/// The motion of a chain is linear in the temperatures. Compared with the product of the moved poses, the error is
/// of second order.
#[test]
fn the_chain_is_the_linear_part_of_the_exact_one() {
    let bodies = [
        bending(Vector3::x(), 0.01, 0.002),
        bonded([1e-3, 2e-3], 0.0),
        uniform(),
    ];
    let links = |range: std::ops::Range<usize>| -> Vec<(Isometry3<f64>, LinkBody)> {
        range
            .map(|i| {
                let turn = UnitQuaternion::from_euler_angles(0.3 * i as f64, 0.5, -0.2);
                // The frames of the bonded link lie in its layers.
                let way = if i == 1 {
                    Isometry3::from_parts(Translation3::new(0.05, 0.03, 0.001), oblique().rotation)
                } else {
                    oblique()
                };
                (way * turn, bodies[i].clone())
            })
            .collect()
    };
    let device = chain(links(0..3), ALUMINIUM_AND_STEEL);
    let error = |scale: f64| {
        let changes = [-10.0 * scale, 25.0 * scale];
        let moved = |range: std::ops::Range<usize>| {
            links(range)
                .into_iter()
                .fold(Isometry3::identity(), |pose, (a_se3_b, body)| {
                    let motion = last(&chain(vec![(a_se3_b, body)], ALUMINIUM_AND_STEEL), changes);
                    let turn = UnitQuaternion::new(motion.fixed_rows::<3>(0).into_owned());
                    let step = Translation3::from(motion.fixed_rows::<3>(3).into_owned());
                    pose * a_se3_b * Isometry3::from_parts(step, turn)
                })
        };
        let rest = links(0..3)
            .into_iter()
            .fold(Isometry3::identity(), |pose, (step, _)| pose * step);
        let change = rest.inv_mul(&moved(0..3));
        let found = last(&device, changes);
        let rotation = change.rotation.scaled_axis() - found.fixed_rows::<3>(0);
        let translation = change.translation.vector - found.fixed_rows::<3>(3);
        (rotation.norm() + translation.norm(), found.norm())
    };
    let ((coarse, size), (fine, _)) = (error(1.0), error(0.5));
    assert!(size > 1e-3 && coarse < size * size, "{coarse:e} {size:e}");
    assert!((coarse / fine - 4.0).abs() < 0.01, "{}", coarse / fine);
}

fn example() -> Device {
    Device::from_json(include_str!("../../../examples/stereo-rig.json"))
        .expect("the example is valid")
}

/// Which frame is the base, and in which direction a link is written, changes nothing between two frames.
#[test]
fn the_base_does_not_matter() {
    let device = example();
    let mut manifest = device.manifest().clone();
    let changes: Vec<f64> = (0..manifest.thermal.nodes.len())
        .map(|i| 5.0 + 3.0 * (i as f64).sin())
        .collect();
    let frames = manifest.mechanics.clone().unwrap().frames;
    let tree = MechanicalTree::new(&device).unwrap();
    for datum in &frames {
        let expected = tree.motions(&changes, &datum.id).unwrap();
        let poses = tree.poses(&datum.id).unwrap();
        for base in &frames {
            manifest.mechanics.as_mut().unwrap().base = base.id.clone();
            let device = Device::new(manifest.clone()).unwrap();
            let tree = MechanicalTree::new(&device).unwrap();
            let found = tree.motions(&changes, &datum.id).unwrap();
            for (found, expected) in found.iter().zip(&expected) {
                assert!((found - expected).amax() < 1e-17, "{found}{expected}");
            }
            for (found, expected) in tree.poses(&datum.id).unwrap().iter().zip(&poses) {
                let difference = found.translation.vector - expected.translation.vector;
                assert!(difference.amax() < 1e-15);
            }
        }
    }

    // An expanding, bending link written from its other end: the gradient has other axes and another middle.
    let a_se3_b = oblique();
    let b_se3_a = a_se3_b.inverse();
    let normal = Vector3::new(0.6, 0.0, 0.8);
    let middle = 0.002;
    // The height of the origin of frame b above that of frame a.
    let height = normal.dot(&a_se3_b.translation.vector);
    let forward = chain(
        vec![(a_se3_b, bending(normal, 0.01, middle))],
        ALUMINIUM_AND_STEEL,
    );
    let backward = chain(
        vec![(
            b_se3_a,
            bending(b_se3_a.rotation * normal, 0.01, middle - height),
        )],
        ALUMINIUM_AND_STEEL,
    );
    let forward = last(&forward, [2.0, 9.0]);
    let tree = MechanicalTree::new(&backward).unwrap();
    let backward = tree.motions(&[2.0, 9.0], "f1").unwrap()[0];
    assert!((forward - backward).amax() < 1e-17, "{forward}{backward}");
}

/// The table in the book's chapter on deformation. Not evidence: the numbers come from this code.
#[test]
fn the_warm_up_as_printed_in_the_book() {
    let device = example();
    let network = ThermalNetwork::new(&device);
    let tree = MechanicalTree::new(&device).unwrap();
    let loads = Loads::reference(&device);
    let reference = network.steady(&loads).unwrap().temperatures;
    let frames = &device.manifest().mechanics.as_ref().unwrap().frames;
    let right = frames.iter().position(|f| f.id == "lens_right").unwrap();
    let printed = [
        (0.0, -81.5, 4.3),
        (1.0, -79.3, 0.4),
        (5.0, -65.2, 2.0),
        (20.0, -28.3, 1.0),
        (60.0, -2.7, 0.1),
        (600.0, 0.0, 0.0),
    ];
    let cold = vec![loads.ambient_temperature; reference.len()];
    let history = [LoadPoint { time: 0.0, loads }];
    let course = network
        .transient(&cold, &history, &printed.map(|row| 60.0 * row.0))
        .unwrap();
    for (temperatures, (_, baseline, turn)) in course.temperatures.iter().zip(printed) {
        let changes: Vec<f64> = temperatures
            .iter()
            .zip(&reference)
            .map(|(now, then)| now - then)
            .collect();
        let motion = 1e6 * tree.motions(&changes, "lens_left").unwrap()[right];
        assert!((motion[3] - baseline).abs() <= 0.051, "{motion}");
        assert!((motion[1] - turn).abs() <= 0.051, "{motion}");
    }
}

/// The mean and the gradient use the weights and nodes of the manifest.
#[test]
fn weights_of_a_mean() {
    let body = LinkBody::Solid {
        mean: vec![
            WeightedNode {
                node: "low".into(),
                weight: 1.0,
            },
            WeightedNode {
                node: "high".into(),
                weight: 3.0,
            },
        ],
        gradient: None,
    };
    let device = chain(vec![(shift(0.0, 1.0, 0.0), body)], ALUMINIUM_AND_STEEL);
    assert_close(last(&device, [4.0, 8.0])[4], 7.0 * ALPHA, 1e-12);
}

/// Moves the right camera's seat on the bar out of place and releases its joint.
#[test]
fn a_released_joint_must_be_closed_in_the_reference_state() {
    let mut manifest = example().manifest().clone();
    let mechanics = manifest.mechanics.as_mut().unwrap();
    // A second connection between housing and bar, 20 mm above the seat.
    for (id, part) in [("slot_bar", "bar"), ("slot_housing", "housing_left")] {
        mechanics.frames.push(Frame {
            id: id.into(),
            part: part.into(),
        });
    }
    for (id, a, b) in [
        ("to_slot_bar", "bar_seat_left", "slot_bar"),
        ("to_slot_housing", "housing_seat_left", "slot_housing"),
    ] {
        let mut link = mechanics.links[2].clone();
        (link.id, link.a, link.b) = (id.into(), a.into(), b.into());
        link.a_se3_b = pose(&shift(0.0, 0.02, 0.0));
        mechanics.links.push(link);
    }
    mechanics.joints.push(Joint {
        id: "slot".into(),
        a: "slot_bar".into(),
        b: "slot_housing".into(),
        released: true,
    });
    let check = |change: Isometry3<f64>| {
        let mut manifest = manifest.clone();
        let link = manifest.mechanics.as_mut().unwrap().links.last_mut();
        link.unwrap().a_se3_b = pose(&(shift(0.0, 0.02, 0.0) * change));
        let device = Device::new(manifest).unwrap();
        MechanicalTree::new(&device).map(|_| ())
    };
    // Rounded to a hundredth of a millimetre or better.
    assert_eq!(check(shift(0.0, 5e-6, 0.0)), Ok(()));
    let turned = Isometry3::rotation(Vector3::new(0.0, 0.0, 2e-5));
    for (change, expected) in [(shift(2e-5, 0.0, 0.0), [2e-5, 0.0]), (turned, [0.0, 2e-5])] {
        match check(change) {
            Err(MechanicalError::OpenJoint {
                joint,
                distance,
                angle,
            }) => {
                assert_eq!(joint, "slot");
                assert!((distance - expected[0]).abs() < 1e-12, "{distance}");
                assert!((angle - expected[1]).abs() < 1e-12, "{angle}");
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn impossible_inputs_are_refused() {
    let device = example();
    let tree = MechanicalTree::new(&device).unwrap();
    assert_eq!(
        tree.motions(&[1.0], "rig").unwrap_err(),
        MechanicalError::WrongNumberOfChanges {
            found: 1,
            expected: 7
        }
    );
    let mut changes = [0.0; 7];
    let unknown = MechanicalError::UnknownDatum {
        datum: "nowhere".into(),
    };
    assert_eq!(tree.motions(&changes, "nowhere").unwrap_err(), unknown);
    assert_eq!(tree.poses("nowhere").unwrap_err(), unknown);
    changes[6] = f64::NAN;
    assert!(tree.motions(&changes, "rig").is_err());
    changes[6] = f64::INFINITY;
    assert_eq!(
        tree.motions(&changes, "rig").unwrap_err(),
        MechanicalError::InvalidChange {
            node: "board".into(),
            value: f64::INFINITY
        }
    );
    let mut manifest = device.manifest().clone();
    manifest.mechanics = None;
    manifest.cameras.clear();
    let device = Device::new(manifest).unwrap();
    assert_eq!(
        MechanicalTree::new(&device).unwrap_err(),
        MechanicalError::NoMechanics
    );
}
