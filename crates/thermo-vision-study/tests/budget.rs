//! The error budget of a scenario. Evidence of kind A.

use nalgebra::{Isometry3, Point3, Vector3};
use thermo_vision_device::{Coupling, Device, Manifest, Pose, Source, SourceKind};
use thermo_vision_graph::{
    LinearModel, Loads, MechanicalTree, Prediction, ThermalNetwork, ThermalResponse, Warning,
};
use thermo_vision_optics::{OpticsWarning, RigModel};
use thermo_vision_study::{
    BiasField, Budget, LinearBias, MeasurementFrame, NonRepeatable, Scenario, ScenarioFrame,
    SourcePower, StereoBias, StereoPair, StudyError, Volume,
};

const DEVICE: &str = include_str!("../../../examples/stereo-rig.json");
const WARM_ROOM: &str = include_str!("../../../examples/stereo-rig-warm-room.json");
const SOURCES: [&str; 3] = ["board", "camera_left", "camera_right"];

fn device() -> Device {
    Device::from_json(DEVICE).expect("the example is valid")
}

/// 10 K warmer than during the calibration.
fn warm_room() -> Scenario {
    Scenario::from_json(WARM_ROOM).expect("the example has the right form")
}

/// The room of the calibration, and every heat source is off.
fn switched_off() -> Scenario {
    let mut scenario = warm_room();
    scenario.loads.ambient_temperature = None;
    scenario.loads.sources = SOURCES
        .map(|source| SourcePower {
            source: source.to_owned(),
            power: 0.0,
        })
        .to_vec();
    scenario
}

/// Both at once.
fn warm_and_off() -> Scenario {
    let mut scenario = switched_off();
    scenario.loads.ambient_temperature = warm_room().loads.ambient_temperature;
    scenario
}

fn in_the_frame(scenario: &Scenario, frame: &str) -> Scenario {
    let mut scenario = scenario.clone();
    scenario.frame = ScenarioFrame::Device {
        frame: frame.to_owned(),
    };
    scenario
}

fn budget(scenario: &Scenario) -> Budget {
    Budget::new(&device(), scenario).expect("the scenario has a budget")
}

fn parts(bias: &LinearBias<BiasField>) -> [&BiasField; 5] {
    [
        &bias.rotation,
        &bias.translation,
        &bias.focal_length,
        &bias.principal_point,
        &bias.tilt,
    ]
}

/// The largest difference between the sum of some fields and another one, in metres and in pixels.
fn difference<'a>(fields: impl IntoIterator<Item = &'a BiasField>, sum: &BiasField) -> [f64; 2] {
    let mut left = sum.bias.clone();
    for field in fields {
        assert_eq!(field.bias.len(), left.len());
        for (left, bias) in left.iter_mut().zip(&field.bias) {
            *left = *left - *bias;
        }
    }
    let position = left.iter().map(|bias| bias.position.norm());
    let epipolar = left.iter().map(|bias| bias.epipolar_error.abs());
    [position.fold(0.0, f64::max), epipolar.fold(0.0, f64::max)]
}

#[test]
fn parts_and_loads_add_up() {
    for scenario in [
        warm_room(),
        warm_and_off(),
        in_the_frame(&warm_and_off(), "housing_seat_left"),
    ] {
        let budget = budget(&scenario);
        let loads = budget.loads.iter().map(|load| &load.bias);
        for bias in loads.clone().chain([&budget.linear_total]) {
            let [position, epipolar] = difference(parts(bias), &bias.total);
            assert!(
                position < 1e-18 && epipolar < 1e-15,
                "{position:e} {epipolar:e}"
            );
        }
        // The total comes from the temperatures of all loads together, not from the sum. The derivative has a relative
        // error of 1e-9, of contributions up to 0.3 mm and 0.05 px.
        let total = &budget.linear_total;
        let pairs = [
            (difference(loads.clone().map(|b| &b.total), &total.total)),
            (difference(loads.clone().map(|b| &b.rotation), &total.rotation)),
            (difference(loads.clone().map(|b| &b.translation), &total.translation)),
            (difference(loads.clone().map(|b| &b.focal_length), &total.focal_length)),
            (difference(
                loads.clone().map(|b| &b.principal_point),
                &total.principal_point,
            )),
            (difference(loads.clone().map(|b| &b.tilt), &total.tilt)),
        ];
        for [position, epipolar] in pairs {
            assert!(
                position < 1e-12 && epipolar < 1e-9,
                "{position:e} {epipolar:e}"
            );
        }
    }
}

/// The full model step by step: temperatures of the nonlinear network, motions against another datum, drift of the
/// cameras, measured points. The stated error of the linearisation is the difference from it.
#[test]
fn the_linear_total_minus_the_full_model() {
    let device = device();
    for scenario in [warm_room(), switched_off(), warm_and_off()] {
        for frame in [None, Some("housing_seat_left")] {
            let scenario = frame.map_or(scenario.clone(), |frame| in_the_frame(&scenario, frame));
            let budget = budget(&scenario);

            let reference = Loads::reference(&device);
            let mut loads = reference.clone();
            if let Some(temperature) = scenario.loads.ambient_temperature {
                loads.ambient_temperature = temperature;
            }
            if !scenario.loads.sources.is_empty() {
                loads.source_powers = vec![0.0; 3];
            }
            let network = ThermalNetwork::new(&device);
            let [now, then] = [&loads, &reference].map(|l| network.steady(l).unwrap().temperatures);
            let changes: Vec<f64> = now
                .iter()
                .zip(&then)
                .map(|(now, then)| now - then)
                .collect();
            let datum = frame.unwrap_or("rig");
            let motions = MechanicalTree::new(&device)
                .unwrap()
                .motions(&changes, datum)
                .unwrap();
            let model = LinearModel::new(&device, datum, &[]).unwrap();
            let rig = RigModel::new(&device, model.response()).unwrap();
            let drifts = rig.drift(&changes, &motions).unwrap();
            let measured_in = match frame {
                Some(_) => MeasurementFrame::Datum,
                None => MeasurementFrame::FirstCamera,
            };
            let pair = StereoPair::new(&rig, "left", "right", measured_in).unwrap();
            let full = pair.bias(&drifts, &budget.points).unwrap();

            assert_eq!(full.len(), budget.full.bias.len());
            let error = budget.linearisation_error.bias.iter();
            let linear = budget.linear_total.total.bias.iter();
            for (((full, stated), linear), error) in
                full.iter().zip(&budget.full.bias).zip(linear).zip(error)
            {
                // Rounding of the depth of 1 m, magnified by the distance over the baseline.
                assert!((full.position - stated.position).norm() < 1e-13);
                assert!((linear.position - full.position - error.position).norm() < 1e-13);
                let epipolar = linear.epipolar_error - full.epipolar_error;
                assert!((epipolar - error.epipolar_error).abs() < 1e-10);
            }
        }
    }
}

fn near(found: f64, printed: f64) {
    // Printed with one digit after the point.
    assert!((1e6 * found - printed).abs() < 0.051, "{found} {printed}");
}

/// The table in the book of the depth error in micrometres by load and part, in the worst corner of the volume.
#[test]
fn the_causes_in_the_book() {
    let budget = budget(&warm_and_off());
    let corner = budget.linear_total.total.worst_point;
    let place = Point3::new(0.2, -0.1, 1.0);
    assert!((budget.points[corner] - place).norm() < 1e-15);
    let printed = [
        ("ambient", 10.0, [0.0, -213.4, -85.3], -298.6, -298.6),
        ("board", -5.0, [-34.7, 161.0, 55.7], 181.9, 181.9),
        // Its own worst point is another one.
        ("camera_right", -2.5, [8.2, 66.4, 25.3], 99.9, 138.4),
        ("camera_left", -2.5, [8.2, 63.2, 58.1], 129.4, 129.4),
    ];
    assert_eq!(budget.loads.len(), printed.len());
    for (load, (id, change, by_part, sum, worst)) in budget.loads.iter().zip(printed) {
        assert_eq!(load.load, id);
        assert!((load.change - change).abs() < 1e-12);
        let by_part = by_part.into_iter().chain([0.0, 0.0]);
        for (part, printed) in parts(&load.bias).iter().zip(by_part) {
            near(part.bias[corner].position.z, printed);
        }
        near(load.bias.total.bias[corner].position.z, sum);
        near(load.bias.total.worst.z, worst);
    }
}

/// The table in the book for three questions: depth error in micrometres at the worst point, linear, by the full model,
/// their difference, and the root mean square of the full model.
#[test]
fn the_totals_in_the_book() {
    let place = Point3::new(0.2, -0.1, 1.0);
    for (scenario, [linear, full, error, rms]) in [
        (warm_room(), [-298.6, -298.5, -0.1, 242.6]),
        (switched_off(), [411.3, 480.6, -69.4, 387.4]),
        (warm_and_off(), [112.6, 164.1, -51.4, 130.3]),
    ] {
        let budget = budget(&scenario);
        let total = &budget.linear_total.total;
        for (field, printed) in [
            (total, linear),
            (&budget.full, full),
            (&budget.linearisation_error, error),
        ] {
            assert!((budget.points[field.worst_point] - place).norm() < 1e-15);
            near(field.worst.z, printed);
        }
        near(budget.full.rms.z, rms);
        assert!(budget.full.largest_epipolar_error.abs() < 0.02);
    }
}

#[test]
fn what_a_field_says_about_its_points() {
    let budget = budget(&switched_off());
    let loads = budget.loads.iter().map(|load| &load.bias.total);
    for field in loads.chain([&budget.full, &budget.linearisation_error]) {
        let size = |bias: &StereoBias| bias.position.norm();
        let largest = field.bias.iter().map(size).fold(0.0, f64::max);
        assert_eq!(field.worst, field.bias[field.worst_point].position);
        assert!(field.worst.norm() >= largest * (1.0 - 1e-6));
        let earlier = &field.bias[..field.worst_point];
        assert!(earlier.iter().all(|bias| size(bias) < field.worst.norm()));
        for axis in 0..3 {
            let squares: f64 = field.bias.iter().map(|b| b.position[axis].powi(2)).sum();
            let rms = (squares / field.bias.len() as f64).sqrt();
            assert!((field.rms[axis] - rms).abs() <= 1e-12 * rms);
        }
        let epipolar = field.bias.iter().map(|b| b.epipolar_error.abs());
        let largest = epipolar.fold(0.0, f64::max);
        assert!(field.largest_epipolar_error.abs() >= largest * (1.0 - 1e-6));
    }
}

/// A rig that is its own mirror image: both cameras contribute the same, and rounding does not choose between them.
#[test]
fn equal_loads_keep_their_order() {
    let mut manifest = device().into_manifest();
    let thermal = &mut manifest.thermal;
    thermal.nodes.retain(|node| node.id != "board");
    thermal.sources.retain(|source| source.id != "board");
    thermal.couplings.retain(|coupling| {
        let (a, b) = coupling.ends();
        a != "board" && b != "board"
    });
    for coupling in &mut thermal.couplings {
        if let Coupling::Surface { id, area, .. } = coupling
            && id.ends_with("back_air")
        {
            *area = 0.0094;
        }
    }
    let device = Device::new(manifest).unwrap();
    let mut by_rounding = [0; 2];
    for case in 0..48_u32 {
        let mut scenario = in_the_frame(&warm_room(), "rig");
        if case % 2 == 1 {
            let cameras = &mut scenario.cameras;
            std::mem::swap(&mut cameras.first, &mut cameras.second);
        }
        scenario.loads.ambient_temperature = None;
        scenario.loads.sources = SOURCES[1..]
            .iter()
            .map(|source| SourcePower {
                source: (*source).to_owned(),
                power: f64::from(case / 2 % 6),
            })
            .collect();
        let near = 0.6 + 0.07 * f64::from(case / 12);
        scenario.volume = Volume {
            min: [-0.08, -0.1, near],
            max: [0.08, 0.1, near + 0.3],
            points: [2; 3],
        };
        let budget = Budget::new(&device, &scenario).unwrap();
        let ids: Vec<_> = budget.loads.iter().map(|load| &load.load).collect();
        assert_eq!(ids, ["camera_left", "camera_right", "ambient"]);
        let [left, right] = [0, 1].map(|load| budget.loads[load].bias.total.worst.norm());
        assert!((left / right - 1.0).abs() < 1e-6, "{left} {right}");
        by_rounding[usize::from(right > left)] += 1;
    }
    // Rounding would have chosen each of them at times, so the test is not empty.
    assert!(
        by_rounding.iter().all(|&count| count > 0),
        "{by_rounding:?}"
    );
}

/// Cameras with different sensors, a third one that does not take part, and a volume below the axes. The points and the epipolar
/// error follow from the pixels, in either order of the cameras.
#[test]
fn different_cameras() {
    let mut manifest = device().into_manifest();
    manifest.cameras[1].sensor.image_size = [1600, 1200];
    manifest.cameras[1].sensor.principal_point = [799.5, 599.5];
    let mut third = manifest.cameras[0].clone();
    third.id = "third".to_owned();
    manifest.cameras.push(third);
    let device = Device::new(manifest).unwrap();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();

    let mut scenario = switched_off();
    scenario.volume.min[1] = 0.0;
    let grid = |axis: usize, step: u32| {
        let (min, max) = (scenario.volume.min[axis], scenario.volume.max[axis]);
        min + (max - min) * f64::from(step) / 4.0
    };
    let mut seen = 0;
    for step in 0..125 {
        let point = Point3::new(grid(0, step % 5), grid(1, step / 5 % 5), grid(2, step / 25));
        let inside = [(0, [2448.0, 2048.0]), (1, [1600.0, 1200.0])].map(|(camera, size)| {
            let pose = rig.relative_pose(camera, 0).unwrap();
            let local = pose * point;
            let f = rig.cameras().nth(camera).unwrap().focal_length();
            // Both principal points are the centres of their images.
            (f * local.x / local.z).abs() <= size[0] / 2.0
                && (f * local.y / local.z).abs() <= size[1] / 2.0
        });
        seen += usize::from(inside == [true; 2]);
    }
    assert!((1..125).contains(&seen), "{seen}");

    let one = Budget::new(&device, &scenario).unwrap();
    assert_eq!((one.points.len(), one.unseen_points), (seen, 125 - seen));
    let warned = |warning: &OpticsWarning| matches!(warning, OpticsWarning::HeatedLens { camera, .. } if camera == "third");
    assert_eq!(one.optical_warnings.len(), 2);
    assert!(!one.optical_warnings.iter().any(warned));

    // The same points in the frame of the other camera. The sign of the epipolar error stays: the direction to the other
    // camera and the direction of the difference both turn round.
    let left_se3_right = rig.relative_pose(0, 1).unwrap();
    let mut swapped = scenario.clone();
    (swapped.cameras.first, swapped.cameras.second) = ("right".to_owned(), "left".to_owned());
    for corner in [&mut swapped.volume.min, &mut swapped.volume.max] {
        *corner = (left_se3_right.inverse() * Point3::from(*corner))
            .coords
            .into();
    }
    let swapped = Budget::new(&device, &swapped).unwrap();
    assert_eq!(swapped.points.len(), seen);
    // The mirror image of the volume above the axes, where the sign is the other one.
    let mut above = scenario.clone();
    (above.volume.min[1], above.volume.max[1]) = (-scenario.volume.max[1], 0.0);
    let above = Budget::new(&device, &above).unwrap();
    let largest = [&one, &swapped, &above].map(|budget| budget.full.largest_epipolar_error);
    assert!(largest[0].abs() > 1e-3, "{largest:?}");
    assert!((largest[1] / largest[0] - 1.0).abs() < 1e-3, "{largest:?}");
    assert!((largest[2] / largest[0] + 1.0).abs() < 1e-3, "{largest:?}");
}

/// The largest load comes first. Loads without a change have no effect and keep the order of the device.
#[test]
fn the_order_of_the_loads() {
    let ids = |scenario: &Scenario| -> Vec<String> {
        budget(scenario)
            .loads
            .into_iter()
            .map(|load| load.load)
            .collect()
    };
    assert_eq!(
        ids(&warm_room()),
        ["ambient", "board", "camera_left", "camera_right"]
    );
    let mut scenario = warm_room();
    scenario.loads.ambient_temperature = None;
    assert_eq!(
        ids(&scenario),
        ["ambient", "board", "camera_left", "camera_right"]
    );
    scenario.loads.sources = vec![SourcePower {
        source: "camera_left".to_owned(),
        power: 0.0,
    }];
    assert_eq!(
        ids(&scenario),
        ["camera_left", "ambient", "board", "camera_right"]
    );
}

#[test]
fn nothing_changes_without_new_loads() {
    let mut scenario = warm_room();
    scenario.loads.ambient_temperature = None;
    let budget = budget(&scenario);
    assert_eq!(budget.linear_total.total.worst.norm(), 0.0);
    // Rounding of a triangulated point.
    assert!(budget.full.worst.norm() < 1e-13, "{:?}", budget.full.worst);
}

/// Evidence A. What stands between the loads and the error is what the parts of the model give one by one.
#[test]
fn the_state_of_the_device() {
    let device = device();
    let manifest = device.manifest();
    for (first, frame, datum) in [
        (0, None, "lens_left"),
        (1, None, "lens_right"),
        (0, Some("bar_seat_right"), "bar_seat_right"),
    ] {
        let mut scenario = warm_and_off();
        if first == 1 {
            let cameras = &mut scenario.cameras;
            std::mem::swap(&mut cameras.first, &mut cameras.second);
        }
        if let Some(frame) = frame {
            scenario = in_the_frame(&scenario, frame);
        }
        let state = budget(&scenario).state;
        assert_eq!(state.datum, datum);

        let loads = Loads {
            ambient_temperature: 306.15,
            source_powers: vec![0.0; 3],
        };
        let network = ThermalNetwork::new(&device);
        let [then, now] = [&Loads::reference(&device), &loads]
            .map(|loads| network.steady(loads).unwrap().temperatures);
        let nodes = state.nodes.iter().zip(&manifest.thermal.nodes);
        assert_eq!(state.nodes.len(), then.len());
        for ((found, node), (then, now)) in nodes.zip(then.iter().zip(&now)) {
            assert_eq!(found.node, node.id);
            assert_eq!(
                (found.reference_temperature, found.temperature),
                (*then, *now)
            );
        }

        let changes: Vec<f64> = now
            .iter()
            .zip(&then)
            .map(|(now, then)| now - then)
            .collect();
        let tree = MechanicalTree::new(&device).unwrap();
        let (poses, motions) = (
            tree.poses(datum).unwrap(),
            tree.motions(&changes, datum).unwrap(),
        );
        let frames = &manifest.mechanics.as_ref().unwrap().frames;
        assert_eq!(state.frames.len(), frames.len());
        for (index, found) in state.frames.iter().enumerate() {
            assert_eq!(found.frame, frames[index].id);
            assert_eq!(found.motion, motions[index]);
            assert_eq!(found.pose, as_pose(&poses[index]));
        }

        let model = LinearModel::new(&device, datum, &[]).unwrap();
        let rig = RigModel::new(&device, model.response()).unwrap();
        let drifts = rig.drift(&changes, &motions).unwrap();
        let points_pose = if frame.is_some() {
            Isometry3::identity()
        } else {
            *rig.pose(first).unwrap()
        };
        assert_eq!(state.points_pose, as_pose(&points_pose));
        assert_eq!(state.cameras.len(), 2);
        for (index, found) in state.cameras.iter().enumerate() {
            let camera = &manifest.cameras[index];
            assert_eq!(found.camera, camera.id);
            assert_eq!(found.drift, drifts[index]);
            assert_eq!(found.pose, as_pose(rig.pose(index).unwrap()));
            let matrix = rig
                .cameras()
                .nth(index)
                .unwrap()
                .optics()
                .pixel_homography();
            let [width, height] = camera.sensor.image_size.map(f64::from);
            let edges = [[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]];
            for (corner, edge) in found.corners.iter().zip(edges) {
                let pixel = matrix * Vector3::from(*corner);
                let pixel = [pixel.x / pixel.z + 0.5, pixel.y / pixel.z + 0.5];
                assert!(
                    (0..2).all(|axis| (pixel[axis] - edge[axis]).abs() < 1e-9),
                    "{pixel:?}"
                );
            }
        }
    }
}

fn as_pose(pose: &Isometry3<f64>) -> Pose {
    Pose {
        rotation: pose.rotation.coords.into(),
        translation: pose.translation.vector.into(),
    }
}

/// The grid holds both ends, and points outside of one of the images are counted. Both cameras of the example look along
/// z, 0.24 m apart, with the principal point in the middle of 2448 × 2048 pixels.
#[test]
fn points_that_a_camera_does_not_see() {
    let mut scenario = warm_room();
    scenario.volume = Volume {
        min: [-0.3, -0.3, -0.4],
        max: [0.5, 0.3, 1.2],
        points: [9, 7, 5],
    };
    let budget = budget(&scenario);
    let device = device();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let f = rig.cameras().next().unwrap().focal_length();
    let mut expected = Vec::new();
    for x in 0..9 {
        for y in 0..7 {
            for z in 0..5 {
                let [x, y, z] = [
                    -0.3 + 0.1 * f64::from(x),
                    -0.3 + 0.1 * f64::from(y),
                    -0.4 + 0.4 * f64::from(z),
                ];
                let inside = |x: f64| (f * x / z).abs() < 1224.0;
                if z > 1e-6 && inside(x) && inside(x - 0.24) && (f * y / z).abs() < 1024.0 {
                    expected.push(Point3::new(x, y, z));
                }
            }
        }
    }
    assert!(expected.len() > 10);
    assert_eq!(budget.points.len(), expected.len());
    for (found, expected) in budget.points.iter().zip(&expected) {
        assert!((found - expected).norm() < 1e-12, "{found} {expected}");
    }
    assert_eq!(budget.unseen_points, 9 * 7 * 5 - expected.len());
    assert_eq!(budget.full.bias.len(), expected.len());
    // Both ends are exact.
    let warm = self::budget(&warm_room());
    assert_eq!(warm.unseen_points, 0);
    assert_eq!(warm.points[0], Point3::new(0.04, -0.1, 0.6));
    assert_eq!(warm.points[124], Point3::new(0.2, 0.1, 1.0));
}

/// The image ends half a pixel beyond the centre of its last pixel.
#[test]
fn the_edge_of_an_image() {
    let device = device();
    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let f = rig.cameras().next().unwrap().focal_length();
    let at = |pixel: f64| {
        let mut scenario = warm_room();
        // The row is the same in both images.
        let point = [0.12, (pixel - 1023.5) / f * 0.8, 0.8];
        scenario.volume = Volume {
            min: point,
            max: point,
            points: [1; 3],
        };
        Budget::new(&device, &scenario)
    };
    for inside in [-0.49, 2047.49] {
        assert_eq!(at(inside).unwrap().points.len(), 1);
    }
    for outside in [-0.51, 2047.51] {
        assert_eq!(
            at(outside).unwrap_err(),
            StudyError::NothingInView { points: 1 }
        );
    }
    // Columns: the last one of the left image, and the first one of the right image.
    let column = |x: f64| {
        let mut scenario = warm_room();
        let point = [x, 0.0, 0.8];
        (scenario.volume.min, scenario.volume.max) = (point, point);
        scenario.volume.points = [1; 3];
        Budget::new(&device, &scenario).is_ok()
    };
    let baseline = rig.relative_pose(0, 1).unwrap().translation.x;
    let left = |pixel: f64| (pixel - 1223.5) / f * 0.8;
    // At 0.8 m, both images end at their outer edges.
    assert!(column(left(2447.49)) && !column(left(2447.51)));
    assert!(column(baseline + left(-0.49)) && !column(baseline + left(-0.51)));
}

#[test]
fn the_part_that_does_not_repeat_stays_apart() {
    let without = budget(&warm_room());
    assert_eq!(without.non_repeatable, None);
    let part = NonRepeatable {
        standard_deviation: [1e-3; 3],
        source: Source {
            kind: SourceKind::Measured,
            reference: "ten cycles".to_owned(),
        },
    };
    let mut scenario = warm_room();
    scenario.non_repeatable = Some(part.clone());
    let mut with = budget(&scenario);
    assert_eq!(with.non_repeatable.take(), Some(part));
    assert_eq!(with, without);
    // A reader of the results sees that it is not known.
    let json = serde_json::to_value(&without).unwrap();
    assert_eq!(json["non_repeatable"], serde_json::Value::Null);
}

#[test]
fn results_as_json() {
    let budget = budget(&warm_room());
    let json = serde_json::to_value(&budget).unwrap();
    assert_eq!(json["points"][0], serde_json::json!([0.04, -0.1, 0.6]));
    assert_eq!(json["loads"][0]["load"], "ambient");
    let z = budget.loads[0].bias.translation.worst.z;
    assert_eq!(json["loads"][0]["bias"]["translation"]["worst"][2], z);
    assert_eq!(json["full"]["bias"].as_array().unwrap().len(), 125);
    assert_eq!(json["optical_warnings"][0]["kind"], "heated_lens");
    assert_eq!(json["thermal_warnings"][0]["kind"], "long_node");
}

#[test]
fn warnings_of_both_states() {
    let changed = |change: fn(&mut Manifest)| {
        let mut manifest = device().into_manifest();
        change(&mut manifest);
        let device = Device::new(manifest).expect("the change keeps it valid");
        Budget::new(&device, &warm_room()).expect("the scenario has a budget")
    };
    let heated = |camera: &str| OpticsWarning::HeatedLens {
        camera: camera.to_owned(),
        source: format!("camera_{camera}"),
    };
    let budget = changed(|manifest| set_valid(manifest, [250.0, 400.0]));
    assert_eq!(budget.optical_warnings, [heated("left"), heated("right")]);
    let outside = |budget: &Budget| -> Vec<f64> {
        let warnings = budget.thermal_warnings.iter();
        warnings
            .filter_map(|warning| match warning {
                Warning::NodeOutsideValidity {
                    node, temperature, ..
                } if node == "camera_left" => Some(*temperature),
                _ => None,
            })
            .collect()
    };
    assert!(outside(&budget).is_empty());
    let state = |warmer: f64| {
        let device = device();
        let mut loads = Loads::reference(&device);
        loads.ambient_temperature += warmer;
        let index = device
            .manifest()
            .thermal
            .nodes
            .iter()
            .position(|n| n.id == "camera_left");
        ThermalNetwork::new(&device)
            .steady(&loads)
            .unwrap()
            .temperatures[index.unwrap()]
    };
    // Too cold for the value in the reference state, or too warm for it in the new one.
    let cold = changed(|manifest| set_valid(manifest, [350.0, 400.0]));
    assert_eq!(outside(&cold), [state(0.0)]);
    let warm = changed(|manifest| set_valid(manifest, [250.0, 300.0]));
    assert_eq!(outside(&warm), [state(10.0)]);
}

/// The temperatures for which all expansion coefficients are meant.
fn set_valid(manifest: &mut Manifest, valid: [f64; 2]) {
    for material in &mut manifest.materials {
        if let Some(expansion) = &mut material.expansion {
            expansion.valid = Some(valid);
        }
    }
}

#[test]
fn a_scenario_that_does_not_fit() {
    let mut scenario = warm_room();
    scenario.cameras.first = "middle".to_owned();
    let error = Budget::new(&device(), &scenario).unwrap_err();
    assert!(matches!(error, StudyError::Scenario(_)));
    assert_eq!(
        error.to_string(),
        "cameras.first: there is no camera `middle`"
    );
}

/// An error says which load or which point it is about.
#[test]
fn where_an_error_belongs() {
    let mut scenario = warm_room();
    scenario.loads.sources = vec![SourcePower {
        source: "board".to_owned(),
        power: 1e5,
    }];
    let error = Budget::new(&device(), &scenario).unwrap_err();
    assert!(
        matches!(&error, StudyError::Load { load, .. } if load == "board"),
        "{error}"
    );
    let mut scenario = switched_off();
    scenario.volume.min = [0.12, 0.0, 1e6];
    scenario.volume.max = [0.12, 0.0, 1e6];
    scenario.volume.points = [1; 3];
    let error = Budget::new(&device(), &scenario).unwrap_err().to_string();
    assert!(error.contains("[0.12, 0.0, 1000000.0] m"), "{error}");
}

/// The response may come from any model of the device. That of the network gives the budget that the library computes alone.
#[test]
fn a_response_from_elsewhere() {
    let device = device();
    for scenario in [warm_room(), in_the_frame(&warm_and_off(), "rig")] {
        let datum = scenario.datum(&device).unwrap();
        let model = LinearModel::new(&device, datum, &[]).unwrap();
        let full = model.full(&scenario.loads_of(&device).unwrap()).unwrap();
        let mut response = model.response().clone();
        let budget = Budget::of_response(&device, &scenario, &response, &full).unwrap();
        assert_eq!(budget, Budget::new(&device, &scenario).unwrap());

        let refused = |response: &ThermalResponse, full: &Prediction| {
            let error = Budget::of_response(&device, &scenario, response, full).unwrap_err();
            error.to_string()
        };
        let short = Prediction::new(
            full.temperatures.clone(),
            full.motions[1..].to_vec(),
            vec![],
        );
        assert!(refused(&response, &short).contains("motions"));
        let whole = response.clone();
        response.steady.motions = whole.steady.motions.clone().remove_column(0);
        assert!(refused(&response, &full).contains("the motions do not fit"));
        response = whole.clone();
        response.reference_temperatures.insert(0, 300.0);
        assert!(refused(&response, &full).contains("the reference temperatures do not fit"));
        response = whole;
        response.reference_loads.source_powers[0] += 1.0;
        assert!(
            refused(&response, &full).contains("its reference loads are not those of the device")
        );
        response.load_ids.swap(1, 2);
        assert!(refused(&response, &full).contains("its loads are not those of the device"));
        response.datum = "elsewhere".into();
        assert!(refused(&response, &full).contains("measured against `elsewhere`, not against"));
    }
}

/// Of several things that are wrong, the first one on the way from the device to the error is named, and a load alone before all of them.
#[test]
fn the_first_cause_is_named() {
    let device = device();
    let mut scenario = warm_room();
    let power = |source: &str, power: f64| SourcePower {
        source: source.to_owned(),
        power,
    };
    scenario.loads.sources = vec![power("board", -1e4), power("camera_left", 1e4)];
    let error = Budget::new(&device, &scenario).unwrap_err();
    assert!(
        matches!(&error, StudyError::Load { load, .. } if load == "board"),
        "{error:?}"
    );

    scenario.loads.sources = vec![power("board", -500.0)];
    let Volume { min, max, .. } = &mut scenario.volume;
    (min[2], max[2]) = (-max[2], -min[2]);
    let error = Budget::new(&device, &scenario).unwrap_err();
    assert!(
        matches!(error, StudyError::NothingInView { .. }),
        "{error:?}"
    );
}
