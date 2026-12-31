//! The error of a triangulated point after a drift. Evidence of kind A.

use nalgebra::{Matrix2x3, Matrix3, Point3, UnitQuaternion, Vector2, Vector3, Vector6};
use thermo_vision_device::{Device, Manifest, Quantity};
use thermo_vision_graph::{LinearModel, ThermalResponse};
use thermo_vision_optics::{CameraDrift, RigModel};
use thermo_vision_study::{MeasurementFrame, StereoBias, StereoPair, StudyError};

const EXAMPLE: &str = include_str!("../../../examples/stereo-rig.json");

fn example() -> Manifest {
    let device = Device::from_json(EXAMPLE).expect("the example is valid");
    device.into_manifest()
}

fn set(quantity: &mut Quantity, value: f64) {
    (quantity.value, quantity.range) = (value, [value, value]);
}

/// Changes the pose of one link of the example.
fn pose(manifest: &mut Manifest, link: &str, rotation: [f64; 3], translation: [f64; 3]) {
    let mechanics = manifest.mechanics.as_mut().expect("the example has them");
    let mut links = mechanics.links.iter_mut();
    let link = links.find(|l| l.id == link).expect("the example has it");
    let rotation = UnitQuaternion::new(Vector3::from(rotation));
    link.a_se3_b.rotation = rotation.coords.into();
    link.a_se3_b.translation = translation;
}

fn response(manifest: Manifest, datum: &str) -> (Device, ThermalResponse) {
    let device = Device::new(manifest).expect("the change keeps it valid");
    let model = LinearModel::new(&device, datum, &[]).expect("the device has a response");
    let response = model.response().clone();
    (device, response)
}

fn rig<'r>((device, response): &'r (Device, ThermalResponse)) -> RigModel<'r> {
    RigModel::new(device, response).expect("the response belongs to the device")
}

/// Two parallel cameras with thin lenses, sharp at 1 m.
fn parallel(baseline: f64, principal_distance: f64) -> Manifest {
    let mut manifest = example();
    for (link, side) in [("bar_left", -0.5), ("bar_right", 0.5)] {
        pose(&mut manifest, link, [0.0; 3], [side * baseline, 0.0, 0.01]);
    }
    for link in ["sensor_left", "sensor_right"] {
        let place = [0.0, 0.0, 0.05 - principal_distance];
        pose(&mut manifest, link, [0.0; 3], place);
    }
    for camera in &mut manifest.cameras {
        let lens = &mut camera.lens;
        set(
            &mut lens.focal_length,
            1.0 / (1.0 + 1.0 / principal_distance),
        );
        set(&mut lens.focus_distance, 1.0);
        set(&mut lens.pupil_magnification, 1.0);
        set(&mut lens.entrance_pupil, 0.0);
    }
    manifest
}

/// The example with cameras that look at each other's field, are rolled, and have different lenses.
fn converging() -> Manifest {
    let mut manifest = example();
    for (link, side, turn) in [
        ("bar_left", -0.12, [0.03, 0.2, 0.1]),
        ("bar_right", 0.12, [0.05, -0.3, -0.02]),
    ] {
        pose(&mut manifest, link, turn, [side, 0.0, 0.01]);
    }
    // Image distance 8.107 mm, from the lens equation for an object 0.6 m in front of the entrance pupil.
    pose(
        &mut manifest,
        "sensor_right",
        [0.0; 3],
        [0.0, 0.0, 0.041_893],
    );
    let right = &mut manifest.cameras[1];
    set(&mut right.lens.focal_length, 0.008);
    set(&mut right.lens.entrance_pupil, 0.011);
    right.sensor.pixel_pitch = 2.4e-6;
    right.sensor.principal_point = [900.0, 700.0];
    manifest
}

fn drift(change: impl FnOnce(&mut CameraDrift)) -> CameraDrift {
    let mut drift = CameraDrift::default();
    change(&mut drift);
    drift
}

/// Points in the common field of the converging rig, in the frame `rig`.
fn scene() -> Vec<Point3<f64>> {
    let mut points = Vec::new();
    for x in [-0.08, 0.0, 0.07] {
        for y in [-0.06, 0.05] {
            points.extend([0.5, 0.7, 1.0].map(|z| Point3::new(x, y, z)));
        }
    }
    points
}

/// `δZ / Z = −δB / B − δc / c + Z φ / B − Z δd₀ / (c B)` near the axes of two parallel cameras, and what the changes of the
/// scale do across the axis: a longer baseline scales all coordinates, a longer principal distance only the depth.
#[test]
fn two_parallel_cameras() {
    let (baseline, distance) = (0.1, 0.008);
    let device = response(parallel(baseline, distance), "rig");
    let rig = rig(&device);
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
    let pixels = rig.cameras().next().unwrap().focal_length();
    assert!((pixels - distance / 3.45e-6).abs() < 1e-9);

    let none = CameraDrift::default();
    let ppm = 1e-6;
    for depth in [0.3, 1.0, 5.0] {
        let point = Point3::new(baseline / 2.0, 0.0, depth);
        let bias = |left, right| pair.bias(&[left, right], &[point]).unwrap()[0].position;
        let near = |bias: Vector3<f64>, relative: f64| {
            let error = (bias.z - relative * depth).abs();
            assert!(error < 2e-4 * (relative * depth).abs(), "{depth} m: {bias}");
        };
        let longer = drift(|d| d.motion[3] = baseline * ppm);
        let scaled = bias(none, longer);
        near(scaled, -ppm);
        assert!((scaled + point.coords * ppm).norm() < 1e-10 * depth);

        let magnified = drift(|d| d.focal_length = pixels * ppm);
        let compressed = bias(magnified, magnified);
        near(compressed, -ppm);
        assert!(compressed.xy().norm() < 1e-11);

        let converged = drift(|d| d.motion[1] = -ppm);
        // The point is not on the axis of the camera that turns.
        let off_axis = 1.0 + (baseline / 2.0 / depth).powi(2);
        near(bias(none, converged), depth / baseline * off_axis * ppm);

        let shifted = drift(|d| d.principal_point.x = 1e-3);
        near(bias(shifted, none), -depth / (pixels * baseline) * 1e-3);
        near(bias(none, shifted), depth / (pixels * baseline) * 1e-3);
    }
}

/// The table in the chapter on the measurement error: depth error in millimetres, epipolar error in micrometres on the
/// sensor.
#[test]
fn the_table_in_the_book() {
    let (baseline, distance) = (0.1, 0.008);
    let device = response(parallel(baseline, distance), "rig");
    let rig = rig(&device);
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
    let pixels = distance / 3.45e-6;
    let none = CameraDrift::default();
    let angle = 236e-6;
    let magnified = drift(|d| d.focal_length = pixels * 421e-6);
    let turned = |axis: usize, angle: f64| [none, drift(|d| d.motion[axis] = angle)];
    let point = Point3::new(baseline / 2.0, 0.2, 1.0);
    for (name, drifts, depth, epipolar) in [
        ("convergence", turned(1, -angle), 2.37, 0.02),
        ("baseline", turned(3, baseline * 472e-6), -0.47, 0.0),
        ("both principal distances", [magnified; 2], -0.42, 0.0),
        ("one principal distance", [none, magnified], -0.21, 0.67),
        ("roll", turned(2, angle), 0.47, 0.09),
        ("pitch", turned(0, angle), -0.03, 1.96),
    ] {
        let bias = pair.bias(&drifts, &[point]).unwrap()[0];
        let found = [1e3 * bias.position.z, 3.45 * bias.epipolar_error.abs()];
        assert!((found[0] - depth).abs() < 0.005, "{name}: {found:?}");
        assert!((found[1] - epipolar).abs() < 0.005, "{name}: {found:?}");
    }
}

/// The table on the example rig in the same chapter: the settled bias per load, and that ten times the drift gives ten
/// times the bias.
#[test]
fn the_example_in_the_book() {
    let device = response(example(), "rig");
    let rig = rig(&device);
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
    let points = [[0.12, 0.0, 0.6], [0.12, 0.0, 1.0], [0.17, 0.05, 0.6]].map(Point3::from);
    let printed = [
        [-17.9, -29.9, -2.6, 0.0],
        [-22.7, -35.2, -3.1, -0.001],
        [-25.1, -44.2, -1.8, -0.008],
        [-28.4, -47.6, -4.9, 0.008],
    ];
    for (drifts, printed) in rig.drift_per_load().steady.iter().zip(printed) {
        let bias = pair.bias(drifts, &points).unwrap();
        let [near, far, side] = [0, 1, 2].map(|point| bias[point]);
        let micrometres = [near.position.z, far.position.z, near.position.x].map(|v| 1e6 * v);
        for (found, printed) in micrometres.iter().zip(printed) {
            assert!((found - printed).abs() < 0.05, "{found} {printed}");
        }
        assert!((side.epipolar_error - printed[3]).abs() < 5e-4, "{side:?}");
        assert!(near.epipolar_error.abs() < 1e-6 && far.epipolar_error.abs() < 1e-6);

        let ten: Vec<_> = drifts.iter().map(|drift| *drift * 10.0).collect();
        for (ten, one) in pair.bias(&ten, &points).unwrap().iter().zip(&bias) {
            assert!((ten.position - one.position * 10.0).norm() < 0.2e-6);
        }
    }
}

/// Nothing is wrong without a drift.
#[test]
fn no_drift() {
    let device = response(converging(), "rig");
    let rig = rig(&device);
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::Datum).unwrap();
    for bias in pair.bias(&[CameraDrift::default(); 2], &scene()).unwrap() {
        assert!(bias.position.norm() < 1e-12, "{bias:?}");
        assert!(bias.epipolar_error.abs() < 1e-10, "{bias:?}");
    }
}

/// Drifts in which every number has a different effect, large ones for a rig: up to 0.4 px and 60 µrad.
fn drifts(size: f64) -> [CameraDrift; 2] {
    let left = drift(|d| {
        d.focal_length = 0.4;
        d.principal_point = Vector2::new(0.2, -0.1);
        d.tilt = Vector2::new(5e-5, -2e-5);
        d.motion = Vector6::new(3e-5, -5e-5, 2e-5, 4e-6, 1e-6, -7e-6);
    });
    let right = drift(|d| {
        d.focal_length = -0.1;
        d.principal_point = Vector2::new(-0.3, 0.25);
        d.tilt = Vector2::new(-1e-5, 4e-5);
        d.motion = Vector6::new(-2e-5, 6e-5, 4e-5, -8e-6, 3e-6, 5e-6);
    });
    [left * size, right * size]
}

/// Bias and epipolar error to first order, on another way: the pixels move by `pixel_shift`, and the measured point is the
/// one with the smallest sum of squared distances from the two rays.
fn first_order(
    rig: &RigModel,
    drifts: &[CameraDrift; 2],
    point: &Point3<f64>,
) -> (Vector3<f64>, f64) {
    let mut normal_matrix = Matrix3::zeros();
    let mut right_side = Vector3::zeros();
    let mut gap = Vector3::zeros();
    for (camera, model) in rig.cameras().enumerate() {
        let datum_se3_camera = rig.pose(camera).expect("the rig has it");
        let local = datum_se3_camera.inverse_transform_point(point);
        let f = model.focal_length();
        let shift = model.pixel_shift(&drifts[camera], &local);
        let (x, y) = (local.x / local.z, local.y / local.z);
        // How the ray misses the point at its depth, seen across the ray.
        let miss = Vector3::new(shift.x, shift.y, 0.0) * (local.z / f);
        let ray = Vector3::new(x, y, 1.0).normalize();
        let across = Matrix3::identity() - ray * ray.transpose();
        let turn = datum_se3_camera.rotation.to_rotation_matrix();
        let across = turn * across * turn.transpose();
        let miss = across * (turn * miss);
        normal_matrix += across;
        right_side += miss;
        gap += miss * if camera == 0 { -1.0 } else { 1.0 };
    }
    let position = normal_matrix
        .try_inverse()
        .expect("the rays are not parallel")
        * right_side;

    // The gap between the rays lies along their common perpendicular. In the second image, it is a shift across the
    // epipolar line.
    let second = rig.cameras().nth(1).expect("the rig has two");
    let poses = [0, 1].map(|camera| rig.pose(camera).expect("the rig has two"));
    let local = poses[1].inverse_transform_point(point);
    let centre = poses[1].inverse_transform_point(&poses[0].translation.vector.into());
    let jacobian = Matrix2x3::new(
        1.0 / local.z,
        0.0,
        -local.x / local.z.powi(2),
        0.0,
        1.0 / local.z,
        -local.y / local.z.powi(2),
    ) * second.focal_length();
    let perpendicular = centre.coords.cross(&local.coords);
    let gap = poses[1].rotation.inverse() * gap;
    let gap = perpendicular * (perpendicular.dot(&gap) / perpendicular.norm_squared());
    let line = jacobian * (local.coords - centre.coords);
    let across = Vector2::new(-line.y, line.x).normalize();
    (position, (jacobian * gap).dot(&across))
}

/// The full computation tends to the linear one: the difference falls with the square of the drift.
#[test]
fn the_full_computation_against_first_order() {
    let device = response(converging(), "rig");
    let rig = rig(&device);
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::Datum).unwrap();
    let points = scene();
    let error = |size: f64| {
        let drifts = drifts(size);
        let mut worst = [0.0_f64; 4];
        for (bias, point) in pair.bias(&drifts, &points).unwrap().iter().zip(&points) {
            let (position, epipolar) = first_order(&rig, &drifts, point);
            for (slot, value) in worst.iter_mut().zip([
                (bias.position - position).norm(),
                bias.position.norm(),
                bias.epipolar_error - epipolar,
                bias.epipolar_error,
            ]) {
                *slot = slot.max(value.abs());
            }
        }
        worst
    };
    let [full, half] = [error(1.0), error(0.5)];
    // A depth that is wrong by δZ changes the first order by the share δZ / Z, and the points are at 0.5 m and more.
    assert!(full[0] < 2.0 * full[1].powi(2) / 0.5);
    assert!(full[2] < 1e-3 * full[3]);
    for number in [0, 2] {
        let ratio = full[number] / half[number];
        assert!((ratio - 4.0).abs() < 0.2, "{ratio}");
    }
}

/// Two cameras that move together measure their own surroundings correctly. Seen from the datum, the scene has moved
/// the other way.
#[test]
fn a_pair_that_moves_as_one() {
    let device = response(converging(), "rig");
    let rig = rig(&device);
    let motion = Vector6::new(2e-6, -3e-6, 1e-6, 5e-7, -4e-7, 3e-7);
    let (turn, shift) = (
        Vector3::from(motion.fixed_rows::<3>(0)),
        Vector3::from(motion.fixed_rows::<3>(3)),
    );
    let drifts = [0, 1].map(|camera| {
        // The same motion, in the axes and at the origin of each camera.
        let pose = rig.pose(camera).unwrap();
        let shift = shift + turn.cross(&pose.translation.vector);
        let [turn, shift] = [turn, shift].map(|v| pose.rotation.inverse() * v);
        drift(|d| d.motion = Vector6::new(turn.x, turn.y, turn.z, shift.x, shift.y, shift.z))
    });
    let points = scene();
    let datum = StereoPair::new(&rig, "left", "right", MeasurementFrame::Datum).unwrap();
    for (bias, point) in datum.bias(&drifts, &points).unwrap().iter().zip(&points) {
        let expected = -(shift + turn.cross(&point.coords));
        assert!((bias.position - expected).norm() < 1e-10, "{bias:?}");
        assert!(bias.epipolar_error.abs() < 1e-6);
    }
    let own = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
    let points: Vec<_> = points
        .iter()
        .map(|point| rig.pose(0).unwrap().inverse_transform_point(point))
        .collect();
    for bias in own.bias(&drifts, &points).unwrap() {
        assert!(bias.position.norm() < 1e-10, "{bias:?}");
    }
}

/// The order of the cameras does not matter for the position; the epipolar error is that of the other image.
#[test]
fn the_other_order_of_the_cameras() {
    let device = response(converging(), "rig");
    let rig = rig(&device);
    let bias = |a, b| {
        let pair = StereoPair::new(&rig, a, b, MeasurementFrame::Datum).unwrap();
        pair.bias(&drifts(1.0), &scene()).unwrap()
    };
    let ways = bias("left", "right").into_iter().zip(bias("right", "left"));
    for (one, other) in ways {
        assert!((one.position - other.position).norm() < 1e-12);
        let ratio = one.epipolar_error / other.epipolar_error;
        assert!((0.5..2.0).contains(&ratio.abs()), "{one:?} {other:?}");
    }
}

/// A rig of one material in a warmer room. Its measure has grown, so a scene that stays as it is seems smaller: by the
/// expansion of the rig, about the origin of the measurement frame.
#[test]
fn a_uniform_rig_in_a_warmer_room() {
    let alpha = 2.26e-5;
    let mut manifest = converging();
    for material in &mut manifest.materials {
        set(material.expansion.as_mut().unwrap(), alpha);
    }
    for source in &mut manifest.thermal.sources {
        set(&mut source.reference_power, 0.0);
    }
    for camera in &mut manifest.cameras {
        set(&mut camera.lens.focal_length_slope, alpha);
    }
    // The example rounds the place of the sensor to 0.01 mm. Here, the difference would count.
    let rough = response(manifest.clone(), "rig");
    let model = rig(&rough);
    let links = ["sensor_left", "sensor_right"].into_iter();
    for (link, camera) in links.zip(model.cameras()) {
        let image_distance = camera.optics().image_distance_m();
        pose(
            &mut manifest,
            link,
            [0.0; 3],
            [0.0, 0.0, 0.05 - image_distance],
        );
    }
    let kelvin = 0.01;
    for (datum, frame) in [
        ("rig", MeasurementFrame::Datum),
        ("sensor_right", MeasurementFrame::Datum),
        ("rig", MeasurementFrame::FirstCamera),
    ] {
        let device = response(manifest.clone(), datum);
        let rig = rig(&device);
        let warm: Vec<_> = rig.drift_per_load().steady[0]
            .iter()
            .map(|drift| *drift * kelvin)
            .collect();
        let pair = StereoPair::new(&rig, "left", "right", frame).unwrap();
        // The scene is given in the first camera.
        for local in [[0.0, 0.0, 0.6], [0.05, -0.04, 0.8], [0.02, 0.05, 0.5]] {
            let point = match frame {
                MeasurementFrame::Datum => rig.pose(0).unwrap() * Point3::from(local),
                MeasurementFrame::FirstCamera => Point3::from(local),
            };
            let StereoBias {
                position,
                epipolar_error,
                ..
            } = pair.bias(&warm, &[point]).unwrap()[0];
            let expected = -point.coords * (alpha * kelvin);
            assert!(
                (position - expected).norm() < 1e-12,
                "{position} {expected}"
            );
            assert!(epipolar_error.abs() < 1e-9);
        }
    }
}

#[test]
fn what_is_refused() {
    let device = response(example(), "rig");
    let rig = rig(&device);
    let new = |a, b| StereoPair::new(&rig, a, b, MeasurementFrame::Datum);
    let camera = |id: &str| id.to_owned();
    assert_eq!(
        new("left", "middle").unwrap_err(),
        StudyError::UnknownCamera {
            camera: camera("middle")
        }
    );
    assert_eq!(
        new("left", "left").unwrap_err(),
        StudyError::SameCamera {
            camera: camera("left")
        }
    );
    let pair = new("left", "right").unwrap();
    let none = CameraDrift::default();
    let good = Point3::new(0.0, 0.0, 0.6);
    let refused = |drifts: &[CameraDrift], point| pair.bias(drifts, &[good, point]).unwrap_err();
    assert_eq!(
        refused(&[none; 3], good),
        StudyError::WrongNumberOfDrifts {
            expected: 2,
            found: 3
        }
    );
    let not_small: [fn(&mut CameraDrift); 8] = [
        |d| d.focal_length = f64::NAN,
        |d| d.principal_point.y = f64::INFINITY,
        |d| d.tilt.x = f64::NAN,
        |d| d.motion[5] = f64::NAN,
        |d| d.focal_length = -1000.0,
        |d| d.principal_point.x = 1000.0,
        |d| d.tilt.y = 0.2,
        |d| d.motion[2] = -0.2,
    ];
    for change in not_small {
        assert_eq!(
            refused(&[none, drift(change)], good),
            StudyError::DriftNotSmall {
                camera: camera("right")
            }
        );
    }
    for point in [
        [0.0, 0.0, -0.6],
        [f64::NAN, 0.0, 0.6],
        [0.0, 0.0, f64::INFINITY],
    ] {
        assert_eq!(
            refused(&[none; 2], Point3::from(point)),
            StudyError::NotInFront {
                point: 1,
                camera: camera("left")
            }
        );
    }
    let far = refused(&[none; 2], Point3::new(0.0, 0.0, 1e17));
    assert!(
        matches!(far, StudyError::NoIntersection { point: 1, .. }),
        "{far}"
    );
}

/// Cameras that turn towards each other by 0.3 mrad see a point at 1 km along rays that part in front of them.
#[test]
fn rays_that_part() {
    let device = response(example(), "rig");
    let rig = rig(&device);
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::FirstCamera).unwrap();
    let bias = |angle: f64, depth| {
        let turned = drift(|d| d.motion[1] = angle);
        pair.bias(
            &[CameraDrift::default(), turned],
            &[Point3::new(0.12, 0.0, depth)],
        )
    };
    // The limit is at 0.24 m / 0.3 mrad = 800 m.
    assert!(bias(-3e-4, 600.0).unwrap()[0].position.z > 1000.0);
    assert!(matches!(
        bias(-3e-4, 1000.0),
        Err(StudyError::NoIntersection { point: 0, .. })
    ));
    assert!(bias(3e-4, 1000.0).unwrap()[0].position.z < 0.0);
}

/// Two cameras at the same place see no depth, whatever the drift makes of their rays.
#[test]
fn cameras_without_a_baseline() {
    for baseline in [0.0, 1e-12, 1e-8] {
        let device = response(parallel(baseline, 0.008), "rig");
        let rig = rig(&device);
        let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::Datum).unwrap();
        for shift in [0.0, 0.1, -0.1] {
            let shifted = drift(|d| d.principal_point.x = shift);
            let point = Point3::new(0.0, 0.0, 0.6);
            let bias = pair.bias(&[CameraDrift::default(), shifted], &[point]);
            assert!(
                matches!(bias, Err(StudyError::NoIntersection { point: 0, .. })),
                "{bias:?}"
            );
        }
    }
}
