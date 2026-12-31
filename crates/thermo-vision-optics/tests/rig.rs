//! The drift of a whole rig, from the manifest through temperatures and motions. Evidence of kind A.

use nalgebra::{Isometry3, Point3, Translation3, UnitQuaternion, Vector2, Vector3, Vector6};
use thermo_vision_device::{Device, Manifest, Quantity};
use thermo_vision_graph::{LinearModel, Loads, MechanicalTree, ThermalNetwork, ThermalResponse};
use thermo_vision_optics::{CameraChange, CameraDrift, OpticsError, RigModel};

const EXAMPLE: &str = include_str!("../../../examples/stereo-rig.json");
const TIMES: [f64; 2] = [60.0, 1800.0];

fn example() -> Device {
    Device::from_json(EXAMPLE).expect("the example is valid")
}

/// Rotation of the seat of each camera on the bar in the converging rig.
fn seats() -> [UnitQuaternion<f64>; 2] {
    [[0.03, 0.2, 0.1], [0.05, -0.3, -0.02]].map(|r| UnitQuaternion::new(Vector3::from(r)))
}

/// The entrance pupils of the converging rig in front of the rear principal point.
const PUPILS: [f64; 2] = [0.008, 0.011];

/// The example with cameras that look at each other's field, are rolled, and have different lenses.
fn converging() -> Device {
    let mut manifest = example().into_manifest();
    for (camera, seat) in seats().iter().enumerate() {
        let id = ["bar_left", "bar_right"][camera];
        let links = &mut manifest
            .mechanics
            .as_mut()
            .expect("the example has mechanics")
            .links;
        let link = links
            .iter_mut()
            .find(|link| link.id == id)
            .expect("it is in the example");
        link.a_se3_b.rotation = seat.coords.into();
        set(
            &mut manifest.cameras[camera].lens.entrance_pupil,
            PUPILS[camera],
        );
    }
    Device::new(manifest).expect("the rotations are unit quaternions")
}

fn response(device: &Device, datum: &str) -> ThermalResponse {
    let model = LinearModel::new(device, datum, &TIMES).expect("the device has a response");
    model.response().clone()
}

fn rig<'r>(device: &Device, response: &'r ThermalResponse) -> RigModel<'r> {
    RigModel::new(device, response).expect("the response belongs to the device")
}

/// All numbers of a drift: three in pixels, then radians and metres, but the focus in 1/m.
fn numbers(drift: &CameraDrift) -> [f64; 13] {
    let m = &drift.motion;
    [
        drift.focal_length,
        drift.principal_point.x,
        drift.principal_point.y,
        drift.tilt.x,
        drift.tilt.y,
        m[0],
        m[1],
        m[2],
        m[3],
        m[4],
        m[5],
        drift.focus,
        drift.defocus,
    ]
}

/// The drift per load is the derivative of the drift of the full model.
#[test]
fn each_load_against_the_full_model() {
    let device = example();
    let response = response(&device, "rig");
    let rig = rig(&device, &response);
    let per_load = rig.drift_per_load();
    assert_eq!(per_load.camera_ids, ["left", "right"]);
    assert_eq!(per_load.load_ids, response.load_ids);

    let network = ThermalNetwork::new(&device);
    let tree = MechanicalTree::new(&device).unwrap();
    let full = |loads: &Loads| {
        let state = network.steady(loads).unwrap();
        let pairs = state
            .temperatures
            .iter()
            .zip(&response.reference_temperatures);
        let changes: Vec<f64> = pairs.map(|(now, then)| now - then).collect();
        let motions = tree.motions(&changes, "rig").unwrap();
        rig.drift(&changes, &motions).unwrap()
    };
    // In kelvin or watts. The error of the difference is of second order, about (0.01 / 10)².
    let step = 0.01;
    for (load, cameras) in per_load.steady.iter().enumerate() {
        let changed = |step: f64| {
            let mut loads = Loads::reference(&device);
            match load {
                0 => loads.ambient_temperature += step,
                source => loads.source_powers[source - 1] += step,
            }
            full(&loads)
        };
        let (above, below) = (changed(step), changed(-step));
        for (camera, drift) in cameras.iter().enumerate() {
            let found = numbers(drift);
            let slope = (above[camera] + below[camera] * -1.0) * (0.5 / step);
            for (which, (found, expected)) in found.iter().zip(numbers(&slope)).enumerate() {
                // Pixels, the focus in 1/m, and the rest in radians and metres.
                let scale = match which {
                    0..3 => 1.0,
                    11 => 1e-2,
                    _ => 1e-4,
                };
                assert!(
                    (found - expected).abs() < 1e-6 * scale,
                    "load {load}, camera {camera}, number {which}: {found:e} {expected:e}"
                );
            }
        }
        assert!(cameras[0].focal_length.abs() > 1e-3);
    }
}

/// The numbers on the example rig in the lens chapter.
#[test]
fn the_example_in_the_book() {
    let device = example();
    let model = LinearModel::new(&device, "rig", &[60.0, 600.0, 330.0, 360.0, 390.0]).unwrap();
    let rig = rig(&device, model.response());
    let drift = rig.drift_per_load();
    let scale = |cameras: &[CameraDrift]| {
        let models = rig.cameras().zip(cameras);
        let scales: Vec<f64> = models
            .map(|(model, drift)| 1e6 * drift.focal_length / model.focal_length())
            .collect();
        [scales[0], scales[1]]
    };
    let near = |found: f64, printed: f64, digit: f64| {
        assert!((found - printed).abs() < 0.51 * digit, "{found} {printed}");
    };
    // Load by load: scales, sharp plane, baseline, rotation.
    let printed = [
        [8.5, 8.5, -0.48, 5.12, 0.00],
        [11.7, 8.5, -0.65, 7.74, -1.66],
        [26.6, 6.7, -1.49, 6.19, 0.78],
        [6.7, 26.9, -0.37, 6.25, 0.79],
    ];
    assert_eq!(
        drift.load_ids,
        ["ambient", "board", "camera_left", "camera_right"]
    );
    for (cameras, printed) in drift.steady.iter().zip(printed) {
        let [left, right] = scale(cameras);
        near(left, printed[0], 0.1);
        near(right, printed[1], 0.1);
        let sharp = rig.cameras().next().unwrap().sharp_distance(&cameras[0]);
        near(1e3 * (sharp.unwrap() - 0.6), printed[2], 0.01);
        let relative = rig.relative_motion(cameras, 0, 1).unwrap();
        near(1e6 * relative[3], printed[3], 0.01);
        near(1e6 * relative[1], printed[4], 0.01);
        assert!(
            cameras
                .iter()
                .all(|drift| drift.principal_point.norm() < 1e-12)
        );
    }
    let after = |time: usize| &drift.after[time].1[2];
    let [own, other] = scale(after(0));
    near(own, 7.8, 0.1);
    near(other, 0.0, 0.1);
    let [own, other] = scale(after(1));
    near(own, 21.0, 0.1);
    near(other, 1.5, 0.1);
    let rotation = |time| 1e6 * rig.relative_motion(after(time), 0, 1).unwrap()[1];
    near(rotation(3), 0.94, 0.01);
    assert!((0..5).all(|time| rotation(time) <= rotation(3)));
}

/// After a long time, the drift is the settled one; at the start there is none.
#[test]
fn the_drift_over_time() {
    let device = example();
    let model = LinearModel::new(&device, "rig", &[0.0, 600.0, 1e7]).unwrap();
    let rig = rig(&device, model.response());
    let drift = rig.drift_per_load();
    let times: Vec<f64> = drift.after.iter().map(|(time, _)| *time).collect();
    assert_eq!(times, [0.0, 600.0, 1e7]);
    for (load, cameras) in drift.steady.iter().enumerate() {
        for (camera, settled) in cameras.iter().enumerate() {
            let settled = settled.focal_length;
            let at = |time: usize| drift.after[time].1[load][camera].focal_length;
            assert_eq!(at(0), 0.0);
            assert!(
                at(1) / settled > 0.0 && at(1) / settled < 0.9,
                "{}",
                at(1) / settled
            );
            assert!((at(2) - settled).abs() < 1e-9);
        }
    }
}

/// The pose of one camera against the other depends on neither the datum nor the base of the tree.
#[test]
fn relative_motions_do_not_depend_on_the_datum() {
    let device = converging();
    let relative = |datum: &str| {
        let response = response(&device, datum);
        let rig = rig(&device, &response);
        let drifts = rig.drift_per_load().steady;
        let pose = rig.relative_pose(0, 1).unwrap();
        let motions: Vec<_> = drifts
            .iter()
            .map(|cameras| rig.relative_motion(cameras, 0, 1).unwrap())
            .collect();
        (pose, motions)
    };
    let (pose, motions) = relative("rig");
    // From the numbers of the manifest: seat on the bar, lens 50 mm in front of it, then the pupil.
    let [left, right] = [0, 1].map(|camera| {
        let seat = Translation3::new([-0.12, 0.12][camera], 0.0, 0.01);
        Isometry3::from_parts(seat, seats()[camera])
            * Translation3::new(0.0, 0.0, 0.05 + PUPILS[camera])
    });
    let expected = left.inv_mul(&right);
    assert!((pose.to_homogeneous() - expected.to_homogeneous()).amax() < 1e-15);
    for datum in ["lens_left", "housing_seat_right", "sensor_right"] {
        let (other_pose, others) = relative(datum);
        assert!((other_pose.to_homogeneous() - pose.to_homogeneous()).amax() < 1e-15);
        for (motion, other) in motions.iter().zip(others) {
            // Per kelvin or watt, motions are of the order of 1e-5.
            assert!((motion - other).amax() < 1e-17, "{motion} {other}");
        }
    }
}

/// The relative motion against the poses themselves.
#[test]
fn relative_motion_of_two_moved_cameras() {
    let device = converging();
    let response = response(&device, "rig");
    let rig = rig(&device, &response);
    let motions = [
        Vector6::new(3e-1, -2e-1, 5e-1, 4e-2, -7e-2, 3e-2),
        Vector6::new(-1e-1, 4e-1, 2e-1, -5e-2, 2e-2, 8e-2),
    ];
    let drifts = motions.map(|motion| {
        let mut drift = CameraDrift::default();
        drift.motion = motion;
        drift
    });
    let found = rig.relative_motion(&drifts, 0, 1).unwrap();
    let pose = rig.relative_pose(0, 1).unwrap();
    let exp = |motion: Vector6<f64>| {
        Isometry3::new(
            motion.fixed_rows::<3>(3).into(),
            motion.fixed_rows::<3>(0).into(),
        )
    };
    let relative = |step: f64| {
        let moved = exp(motions[0] * step).inverse() * pose * exp(motions[1] * step);
        let motion = pose.inv_mul(&moved);
        let (r, t) = (motion.rotation.scaled_axis(), motion.translation.vector);
        Vector6::new(r.x, r.y, r.z, t.x, t.y, t.z)
    };
    let slope = (relative(1e-5) - relative(-1e-5)) / 2e-5;
    assert!((found - slope).amax() < 1e-9, "{found} {slope}");
    assert_eq!(rig.relative_motion(&drifts, 0, 2), None);
    assert_eq!(rig.relative_motion(&drifts[..1], 0, 1), None);
    assert_eq!(rig.relative_pose(2, 0), None);
}

fn set(quantity: &mut Quantity, value: f64) {
    (quantity.value, quantity.range) = (value, [value, value]);
}

/// A rig of one material, lenses and sensors included, without sources of heat. When the room gets warmer, it grows
/// alike in all directions, and a scene that grows with it looks the same in every camera.
#[test]
fn a_uniform_rig_in_a_warmer_room_sees_no_change() {
    uniform_rig(example());
    uniform_rig(converging());
}

fn uniform_rig(device: Device) {
    let alpha = 2.26e-5;
    let mut manifest: Manifest = device.into_manifest();
    for material in &mut manifest.materials {
        set(
            material.expansion.as_mut().expect("the example has it"),
            alpha,
        );
    }
    for source in &mut manifest.thermal.sources {
        set(&mut source.reference_power, 0.0);
    }
    for camera in &mut manifest.cameras {
        set(&mut camera.lens.focal_length_slope, alpha);
        set(&mut camera.lens.principal_point_slope, 0.0);
        set(&mut camera.lens.pupil_magnification_slope, 0.0);
    }
    // The example rounds the place of the sensor to 0.01 mm. Here, the difference would count.
    let sensor = 0.05 - {
        let rough = Device::new(manifest.clone()).expect("the change keeps it valid");
        let response = response(&rough, "rig");
        let rig = rig(&rough, &response);
        rig.cameras()
            .next()
            .expect("it is in the example")
            .optics()
            .image_distance_m()
    };
    for link in &mut manifest
        .mechanics
        .as_mut()
        .expect("the example has mechanics")
        .links
    {
        if link.b.starts_with("sensor") {
            link.a_se3_b.translation[2] = sensor;
        }
    }
    let device = Device::new(manifest).expect("the change keeps it valid");
    let response = response(&device, "rig");
    let rig = rig(&device, &response);
    let drifts = &rig.drift_per_load().steady[0];
    let tree_poses = &response.reference_poses;
    for (camera, (model, drift)) in rig.cameras().zip(drifts).enumerate() {
        assert!(drift.focal_length.abs() < 1e-11, "{drift:?}");
        assert!(drift.principal_point.norm() < 1e-11 && drift.tilt.norm() < 1e-15);
        let frame = format!("lens_{}", model.id());
        let lens = response
            .frame_ids
            .iter()
            .position(|id| *id == frame)
            .expect("it is in the example");
        let datum_se3_projection = tree_poses[lens] * model.lens_se3_projection();
        for point in [[0.0, 0.0, 0.6], [0.2, -0.1, 0.8], [-0.1, 0.15, 0.5]] {
            let point = Point3::from(point);
            // The growth of the scene is the opposite motion of the camera.
            let growth = (datum_se3_projection * point).coords * alpha;
            let growth = datum_se3_projection.rotation.inverse() * growth;
            let mut relative = *drift;
            for axis in 0..3 {
                relative.motion[3 + axis] -= growth[axis];
            }
            let shift = model.pixel_shift(&relative, &point);
            assert!(shift.norm() < 1e-10, "camera {camera}: {shift}");
        }
    }
    let baseline = rig
        .relative_motion(drifts, 0, 1)
        .expect("it is in the example");
    let pose = rig.relative_pose(0, 1).expect("it is in the example");
    let growth = pose.rotation.inverse() * pose.translation.vector * alpha;
    let expected = Vector6::new(0.0, 0.0, 0.0, growth.x, growth.y, growth.z);
    assert!((baseline - expected).amax() < 1e-17, "{baseline}");
}

/// Nodes and frames are found by their ids.
#[test]
fn a_response_in_another_order() {
    let device = converging();
    let response = response(&device, "lens_right");
    let mut manifest = device.manifest().clone();
    manifest.thermal.nodes.reverse();
    manifest.mechanics.as_mut().unwrap().frames.reverse();
    let reversed = Device::new(manifest).unwrap();
    let other = self::response(&reversed, "lens_right");
    assert_ne!(response.frame_ids, other.frame_ids);
    let [found, expected] = [&other, &response].map(|r| rig(&device, r).drift_per_load().steady);
    for (found, expected) in found.iter().flatten().zip(expected.iter().flatten()) {
        let pairs = numbers(found).into_iter().zip(numbers(expected));
        for (which, (found, expected)) in pairs.enumerate() {
            // Some are zero but for rounding, which is larger in pixels than in radians and metres.
            let rounding = if which < 3 { 1e-14 } else { 1e-17 };
            let error = (found - expected).abs();
            assert!(
                error < 1e-11 * expected.abs() + rounding,
                "{which}: {error:e}"
            );
        }
    }
}

#[test]
fn reference_poses_are_relative_to_the_datum() {
    let device = converging();
    let response = response(&device, "lens_right");
    let pose = |id: &str| {
        let frame = response.frame_ids.iter().position(|known| known == id);
        response.reference_poses[frame.unwrap()]
    };
    let own = pose("lens_right").to_homogeneous();
    assert!((own - nalgebra::Matrix4::identity()).amax() < 1e-15);
    let seat = Isometry3::from_parts(Translation3::new(0.12, 0.0, 0.01), seats()[1]);
    let rig_se3_lens = seat * Translation3::new(0.0, 0.0, 0.05);
    let expected = rig_se3_lens.inverse().to_homogeneous();
    assert!((pose("rig").to_homogeneous() - expected).amax() < 1e-15);
}

#[test]
fn drifts_add_up() {
    let device = example();
    let response = response(&device, "rig");
    let rig = rig(&device, &response);
    let model = rig.cameras().next().unwrap();
    let motion = |seed: f64| Vector6::from_fn(|i, _| 1e-4 * (seed + 1.7 * i as f64).cos());
    let [a, b, sum] = [(1.0, 0.0), (0.0, 1.0), (1.0, -2.5)].map(|(a, b)| {
        model.drift(&CameraChange {
            sensor_motion: motion(0.3) * a + motion(1.1) * b,
            lens_motion: motion(2.0) * a + motion(4.0) * b,
            sensor_temperature: 10.0 * a + 7.0 * b,
            lens_temperature: -4.0 * a + 9.0 * b,
        })
    });
    let found = numbers(&(a + b * -2.5));
    for (found, expected) in found.iter().zip(numbers(&sum)) {
        assert!(expected != 0.0);
        assert!(
            (found - expected).abs() < 1e-12 * expected.abs(),
            "{found} {expected}"
        );
    }
}

/// Only the numbers of the response count, not the model behind it.
#[test]
fn a_response_from_elsewhere() {
    let device = example();
    let mut response = response(&device, "rig");
    // The left sensor goes 1 µm to the right per kelvin, all else rests.
    response.steady.temperatures.fill(0.0);
    response.steady.motions.fill(0.0);
    let sensor = response
        .frame_ids
        .iter()
        .position(|id| id == "sensor_left")
        .unwrap();
    response.steady.motions[(6 * sensor + 3, 0)] = 1e-6;
    let drift = rig(&device, &response).drift_per_load();
    let left = drift.steady[0][0];
    assert!((left.principal_point - Vector2::new(1.0 / 3.45, 0.0)).norm() < 1e-14);
    assert_eq!(numbers(&drift.steady[0][1]), [0.0; 13]);
    assert_eq!(numbers(&drift.steady[1][0]), [0.0; 13]);
}

/// The temperatures of a sensor and a lens are weighted means.
#[test]
fn a_mean_of_two_nodes() {
    let mut manifest = example().into_manifest();
    let mean = &mut manifest.cameras[0].sensor.mean;
    mean.push(mean[0].clone());
    mean[0].weight = 3.0;
    mean[1].node = "board".into();
    let device = Device::new(manifest).unwrap();
    let response = response(&device, "rig");
    let rig = rig(&device, &response);
    let still = vec![Vector6::zeros(); response.frame_ids.len()];
    let warm = |node: &str| {
        let ids = response.node_ids.iter();
        let changes: Vec<f64> = ids.map(|id| f64::from(u8::from(id == node))).collect();
        rig.drift(&changes, &still).unwrap()[0].focal_length
    };
    // Only the sensor follows the board. The camera also warms the lens.
    let pixels = -2.56e-6 * rig.cameras().next().unwrap().focal_length();
    assert!((warm("board") - 0.25 * pixels).abs() < 1e-14);
    assert_eq!(warm("bar_left_back"), 0.0);
}

#[test]
fn a_response_that_does_not_fit() {
    let device = example();
    let good = response(&device, "rig");
    let refused = |change: fn(&mut ThermalResponse)| {
        let mut bad = good.clone();
        change(&mut bad);
        let rig = RigModel::new(&device, &bad).map(|_| ());
        rig.unwrap_err().to_string()
    };
    assert_eq!(
        refused(|r| r.frame_ids[4] = "elsewhere".into()),
        "the thermal response has no frame `sensor_left`"
    );
    assert_eq!(
        refused(|r| r.node_ids[5] = "elsewhere".into()),
        "the thermal response has no node `camera_right`"
    );
    assert_eq!(
        refused(|r| r.load_ids[1] = "elsewhere".into()),
        "the thermal response has no load `board`"
    );
    assert_eq!(
        refused(|r| r.load_ids[0] = "elsewhere".into()),
        "the thermal response has no load `ambient`"
    );
    let twice = |entry: &str| format!("the thermal response has more than one {entry}");
    assert_eq!(
        refused(|r| r.node_ids[0] = "camera_left".into()),
        twice("node `camera_left`")
    );
    assert_eq!(
        refused(|r| r.frame_ids[0] = "sensor_left".into()),
        twice("frame `sensor_left`")
    );
    assert_eq!(
        refused(|r| r.load_ids[3] = "board".into()),
        twice("load `board`")
    );
    let time = |time: &str| {
        format!("the thermal response has the time {time} s, a time is finite and not negative")
    };
    assert_eq!(refused(|r| r.after[0].0 = f64::NAN), time("NaN"));
    assert_eq!(refused(|r| r.after[1].0 = -5.0), time("-5"));
    let wrong = |what: &str| {
        format!("the {what} do not fit the nodes, frames and loads of the thermal response")
    };
    assert_eq!(
        refused(|r| r.reference_poses.truncate(8)),
        wrong("reference poses")
    );
    assert_eq!(
        refused(|r| r.steady.motions = r.steady.motions.clone().remove_row(0)),
        wrong("motions")
    );
    assert_eq!(
        refused(|r| r.after[1].1.temperatures = r.steady.temperatures.clone().remove_column(0)),
        wrong("temperatures")
    );
    let not_finite = |what: &str| format!("the {what} contain a value that is not finite");
    assert_eq!(
        refused(|r| r.steady.motions[(7, 2)] = f64::NAN),
        not_finite("motions")
    );
    assert_eq!(
        refused(|r| r.after[0].1.temperatures[(1, 1)] = f64::INFINITY),
        not_finite("temperatures")
    );
    assert_eq!(
        refused(|r| r.reference_poses[0].translation.x = f64::NAN),
        not_finite("reference poses")
    );
    let rig = rig(&device, &good);
    let motions = vec![Vector6::zeros(); 9];
    let what = "temperature changes";
    assert_eq!(
        rig.drift(&[0.0; 6], &motions),
        Err(OpticsError::WrongSize { what })
    );
    let what = "motions";
    assert_eq!(
        rig.drift(&[0.0; 7], &motions[1..]),
        Err(OpticsError::WrongSize { what })
    );
    let what = "temperature changes or motions";
    assert_eq!(
        rig.drift(&[f64::NAN; 7], &motions),
        Err(OpticsError::NotFinite { what })
    );
}

/// The rig uses the poses of the response, so a misplaced sensor is found there.
#[test]
fn a_misplaced_sensor() {
    let mut manifest = example().into_manifest();
    manifest.mechanics.as_mut().unwrap().links[3]
        .a_se3_b
        .translation[2] = 0.03;
    let device = Device::new(manifest).unwrap();
    let found = RigModel::new(&device, &response(&device, "rig")).map(|_| ());
    assert!(
        matches!(found, Err(OpticsError::SensorOutOfPlace { .. })),
        "{found:?}"
    );
}
