//! The drift of a camera against an exact ray through the moved and heated camera, against `etendue-optics`, and
//! in the cases whose result is known beforehand. All of it is evidence of kind A.

use etendue_optics::CameraOptics;
use nalgebra::{
    Isometry3, Matrix3, Point3, Rotation3, Translation3, UnitQuaternion, Vector2, Vector3, Vector6,
};
use thermo_vision_device::{Device, HeatSource, Lens, Manifest, Quantity};
use thermo_vision_optics::{CameraChange, CameraDrift, CameraModel, OpticsError, OpticsWarning};

const EXAMPLE: &str = include_str!("../../../examples/stereo-rig.json");

fn set(quantity: &mut Quantity, value: f64) {
    (quantity.value, quantity.range) = (value, [value, value]);
}

/// The example, whose left camera is changed by `change`.
fn device(change: impl FnOnce(&mut Manifest)) -> Device {
    let mut manifest = Device::from_json(EXAMPLE)
        .expect("the example is valid")
        .into_manifest();
    change(&mut manifest);
    Device::new(manifest).expect("the change keeps it valid")
}

fn lens(manifest: &mut Manifest) -> &mut Lens {
    &mut manifest.cameras[0].lens
}

/// Distance from the sensor to the rear principal point, from the lens equation.
fn image_distance(device: &Device) -> f64 {
    let lens = &device.manifest().cameras[0].lens;
    let f = lens.focal_length.value;
    let e = f - f / lens.pupil_magnification.value;
    let d = lens.focus_distance.value + e;
    1.0 / (1.0 / f - 1.0 / d)
}

fn behind(distance: f64) -> Isometry3<f64> {
    Translation3::new(0.0, 0.0, -distance).into()
}

fn model(device: &Device) -> CameraModel {
    CameraModel::new(device, "left", &behind(image_distance(device))).expect("it is in place")
}

/// Cameras that differ in the ratio of their pupils and in magnification.
fn devices() -> Vec<Device> {
    [
        (0.0125, 2.7, 0.6),
        (0.025, 1.0, 0.5),
        (0.05, 0.4, 0.3),
        (0.05, 1.6, 0.05),
    ]
    .into_iter()
    .map(|(f, pupils, focus)| {
        device(|m| {
            let lens = lens(m);
            set(&mut lens.focal_length, f);
            set(&mut lens.pupil_magnification, pupils);
            set(&mut lens.focus_distance, focus);
            set(&mut lens.focal_length_slope, 7e-6);
            set(&mut lens.principal_point_slope, -3e-6);
            set(&mut lens.pupil_magnification_slope, -4e-6);
        })
    })
    .collect()
}

/// A change in which every number has a different effect.
fn change() -> CameraChange {
    CameraChange {
        sensor_motion: Vector6::new(3e-4, -2e-4, 5e-4, 4e-6, -7e-6, 3e-6),
        lens_motion: Vector6::new(-1e-4, 4e-4, 2e-4, -5e-6, 2e-6, 8e-6),
        sensor_temperature: 25.0,
        lens_temperature: 15.0,
    }
}

/// The camera after `step` times the change, described by nothing but the lens equation, the two principal planes
/// and the places of aperture and sensor.
struct Exact {
    datum_se3_lens: Isometry3<f64>,
    lens_se3_sensor: Isometry3<f64>,
    focal_length: f64,
    /// Coordinates on the axis of the lens, whose origin was the rear principal point in the reference state.
    rear_principal: f64,
    front_principal: f64,
    entrance_pupil: f64,
    pupil_magnification: f64,
    pitch: f64,
    principal_point: Vector2<f64>,
}

impl Exact {
    fn new(device: &Device, change: &CameraChange, step: f64) -> Self {
        let moved = |motion: &Vector6<f64>| {
            let motion = motion * step;
            Isometry3::new(
                motion.fixed_rows::<3>(3).into(),
                motion.fixed_rows::<3>(0).into(),
            )
        };
        let camera = &device.manifest().cameras[0];
        let (lens, sensor) = (&camera.lens, &camera.sensor);
        let expansion = |id: &str| {
            let material = device.manifest().materials.iter().find(|m| m.id == id);
            let expansion = material.and_then(|m| m.expansion.as_ref());
            expansion.expect("the example has it").value
        };
        let heated = |value: f64, slope: f64, kelvin: f64| value * (1.0 + slope * kelvin * step);
        let warm = change.lens_temperature;
        let focal_length = heated(lens.focal_length.value, lens.focal_length_slope.value, warm);
        let pupil_magnification = heated(
            lens.pupil_magnification.value,
            lens.pupil_magnification_slope.value,
            warm,
        );
        let mount = expansion("aluminium_6061_t6");
        let entrance_pupil = heated(lens.entrance_pupil.value, mount, warm);
        let datum_se3_lens = moved(&change.lens_motion);
        let datum_se3_sensor = behind(image_distance(device)) * moved(&change.sensor_motion);
        Self {
            lens_se3_sensor: datum_se3_lens.inv_mul(&datum_se3_sensor),
            datum_se3_lens,
            focal_length,
            rear_principal: lens.focal_length.value
                * lens.principal_point_slope.value
                * warm
                * step,
            front_principal: entrance_pupil - focal_length * (1.0 - 1.0 / pupil_magnification),
            entrance_pupil,
            pupil_magnification,
            pitch: heated(
                sensor.pixel_pitch,
                expansion("silicon"),
                change.sensor_temperature,
            ),
            principal_point: Vector2::from(sensor.principal_point),
        }
    }

    /// The image of a point, both in the lens's frame. The pupils are treated like any other point.
    fn image(&self, point: &Point3<f64>) -> Point3<f64> {
        let distance = point.z - self.front_principal;
        let scale = self.focal_length / (self.focal_length - distance);
        let z = self.rear_principal + scale * distance;
        Point3::new(scale * point.x, scale * point.y, z)
    }

    /// Where the ray through the middle of the aperture meets the sensor, in pixels.
    fn pixel(&self, in_datum: &Point3<f64>) -> Vector2<f64> {
        let point = self.image(&self.datum_se3_lens.inverse_transform_point(in_datum));
        let exit = self.image(&Point3::new(0.0, 0.0, self.entrance_pupil));
        let normal = self.lens_se3_sensor * Vector3::z();
        let origin = Point3::from(self.lens_se3_sensor.translation.vector);
        let ray = point - exit;
        let hit = exit + ray * (normal.dot(&(origin - exit)) / normal.dot(&ray));
        let on_sensor = self.lens_se3_sensor.inverse_transform_point(&hit);
        self.principal_point - on_sensor.coords.xy() / self.pitch
    }

    /// Distance from the rear principal point to the sensor along the axis.
    fn image_distance(&self) -> f64 {
        let normal = self.lens_se3_sensor * Vector3::z();
        self.rear_principal - normal.dot(&self.lens_se3_sensor.translation.vector) / normal.z
    }

    /// Distance from the entrance pupil to the sharp point on the axis.
    fn focus_distance(&self) -> f64 {
        let object = 1.0 / (1.0 / self.focal_length - 1.0 / self.image_distance());
        object + self.front_principal - self.entrance_pupil
    }

    /// Distance of the sensor behind the image of the point on the axis `focus_distance` from the entrance pupil.
    fn defocus(&self, focus_distance: f64) -> f64 {
        let sharp = Point3::new(0.0, 0.0, self.entrance_pupil + focus_distance);
        self.image_distance() + self.image(&sharp).z - self.rear_principal
    }
}

/// Derivative of a function of the step by central differences, with the error of the difference cancelled to
/// fourth order.
fn slope<T>(f: impl Fn(f64) -> T) -> T
where
    T: std::ops::Sub<Output = T> + std::ops::Mul<f64, Output = T> + Clone,
{
    let difference = |h: f64| (f(h) - f(-h)) * (0.5 / h);
    difference(0.005) * (4.0 / 3.0) - difference(0.01) * (1.0 / 3.0)
}

#[track_caller]
fn assert_near(found: f64, expected: f64, tolerance: f64) {
    assert!(
        (found - expected).abs() <= tolerance,
        "{found:e} instead of {expected:e}, off by {:e}",
        found - expected
    );
}

#[test]
fn pixels_move_as_the_exact_ray() {
    for device in devices() {
        let model = model(&device);
        let drift = model.drift(&change());
        let focus = device.manifest().cameras[0].lens.focus_distance.value;
        let pupil = model.lens_se3_projection();
        for [x, y, z] in [
            [0.0, 0.0, 1.0],
            [0.3, 0.0, 1.0],
            [0.0, -0.25, 0.8],
            [-0.2, 0.3, 1.5],
            [0.1, 0.1, 6.0],
        ] {
            let point = Point3::new(x, y, z) * focus;
            let exact = slope(|h| Exact::new(&device, &change(), h).pixel(&(pupil * point)));
            let found = model.pixel_shift(&drift, &point);
            assert!(exact.norm() > 0.5, "{exact}");
            // Rounding of a pixel coordinate of 1e4 over a step of 0.005.
            assert!((found - exact).norm() < 1e-8, "{found} {exact}");
        }
    }
}

#[test]
fn focus_moves_as_the_exact_ray() {
    for device in devices() {
        let drift = model(&device).drift(&change());
        let exact = |h: f64| Exact::new(&device, &change(), h);
        let focus = device.manifest().cameras[0].lens.focus_distance.value;
        assert_near(exact(0.0).focus_distance(), focus, 1e-12);
        let distance = slope(|h| exact(h).focus_distance());
        assert_near(drift.focus_distance, distance, 1e-7 * distance.abs());
        let defocus = slope(|h| exact(h).defocus(focus));
        assert_near(drift.defocus, defocus, 1e-13);
        assert!(defocus.abs() > 1e-7);
    }
}

/// The intrinsics alone, without the pose, against the homography of `etendue-optics`.
#[test]
fn intrinsics_move_as_the_homography_of_the_optics() {
    for device in devices() {
        let model = model(&device);
        let drift = model.drift(&change());
        let homography = |h: f64| {
            let exact = Exact::new(&device, &change(), h);
            let lens = etendue_optics::Lens::new(exact.focal_length, 4.0)
                .with_pupil_magnification(exact.pupil_magnification);
            // The tilt of the sensor against the lens, and where the optical axis meets it.
            let tilt = (change().sensor_motion - change().lens_motion) * h;
            let axis = Vector3::z() * (exact.rear_principal - exact.image_distance());
            let axis = exact.lens_se3_sensor.inverse_transform_point(&axis.into());
            let principal = exact.principal_point - axis.coords.xy() / exact.pitch;
            CameraOptics::from_image_distance(
                lens,
                exact.pitch,
                exact.image_distance(),
                [tilt.x, tilt.y],
                principal.into(),
            )
            .unwrap()
            .pixel_homography()
        };
        let moved = slope(homography);
        let calibrated = homography(0.0);
        let tilted = Matrix3::new(
            0.0,
            0.0,
            0.0, //
            0.0,
            0.0,
            0.0, //
            drift.tilt.y,
            -drift.tilt.x,
            0.0,
        );
        let change = Matrix3::new(
            drift.focal_length,
            0.0,
            drift.principal_point.x, //
            0.0,
            drift.focal_length,
            drift.principal_point.y, //
            0.0,
            0.0,
            0.0,
        );
        assert_near(model.focal_length(), calibrated[(0, 0)], 1e-9);
        let error = moved - (change + calibrated * tilted);
        assert!(error.abs().max() < 1e-7, "{error}");
    }
}

/// A camera of one material: sensor, lens and all distances grow alike. A scene that grows with it looks the same.
#[test]
fn uniform_growth_moves_no_pixel() {
    let alpha = 2.3e-5;
    for device in devices() {
        let device = {
            let mut manifest = device.into_manifest();
            for material in &mut manifest.materials {
                set(material.expansion.as_mut().unwrap(), alpha);
            }
            set(&mut lens(&mut manifest).focal_length_slope, alpha);
            set(&mut lens(&mut manifest).principal_point_slope, 0.0);
            set(&mut lens(&mut manifest).pupil_magnification_slope, 0.0);
            Device::new(manifest).unwrap()
        };
        let model = model(&device);
        let kelvin = 12.0;
        // Growth about a point anywhere.
        let fixed = Vector3::new(0.3, -0.1, 0.2);
        let grown = |place: Vector3<f64>| (place - fixed) * alpha * kelvin;
        let motion = |place| {
            let t = grown(place);
            Vector6::new(0.0, 0.0, 0.0, t.x, t.y, t.z)
        };
        let drift = model.drift(&CameraChange {
            lens_motion: motion(Vector3::zeros()),
            sensor_motion: motion(Vector3::z() * -image_distance(&device)),
            sensor_temperature: kelvin,
            lens_temperature: kelvin,
        });
        let scale = model.focal_length() * alpha * kelvin;
        assert_near(drift.focal_length, 0.0, 1e-12 * scale);
        assert_eq!((drift.principal_point, drift.tilt), Default::default());
        let focus = device.manifest().cameras[0].lens.focus_distance.value;
        assert_near(drift.focus_distance, focus * alpha * kelvin, 1e-12 * focus);
        for [x, y] in [[0.0, 0.0], [0.4, -0.3]] {
            let point = Point3::new(x, y, 1.0) * focus;
            let in_lens = model.lens_se3_projection() * point;
            // The scene moves as well, which is an opposite motion of the camera.
            let mut relative = drift;
            let moved = grown(in_lens.coords);
            for axis in 0..3 {
                relative.motion[3 + axis] -= moved[axis];
            }
            let shift = model.pixel_shift(&relative, &point);
            assert!(shift.norm() < 1e-11, "{shift}");
        }
    }
}

/// The table of the lens chapter: 25 mm, object at 500 mm from the front principal plane, 5 ppm/K of the focal
/// length, aluminium with 23.6 ppm/K between lens and sensor, silicon with 2.56 ppm/K.
#[test]
fn the_example_of_the_book() {
    for (pupils, scales) in [(1.0, [-2.6, 21.0, 21.0]), (2.7, [0.5, 6.5, 9.6])] {
        let f = 0.025;
        let device = device(|m| {
            set(m.materials[1].expansion.as_mut().unwrap(), 2.56e-6);
            let lens = lens(m);
            set(&mut lens.focal_length, f);
            set(&mut lens.pupil_magnification, pupils);
            set(&mut lens.focus_distance, 0.5 - f * (1.0 - 1.0 / pupils));
            set(&mut lens.focal_length_slope, 5e-6);
            set(&mut lens.principal_point_slope, 0.0);
            set(&mut lens.pupil_magnification_slope, 0.0);
        });
        let model = model(&device);
        let per_kelvin = |glass: f64, mount: f64| {
            let growth = mount * 23.6e-6 * image_distance(&device);
            // The chip has the temperature of the rest, the table counts its expansion in every row.
            let drift = model.drift(&CameraChange {
                sensor_motion: Vector6::new(0.0, 0.0, 0.0, 0.0, 0.0, -growth),
                lens_temperature: glass,
                sensor_temperature: 1.0,
                ..CameraChange::default()
            });
            let scale = 1e6 * drift.focal_length / model.focal_length();
            (scale, 1e6 * drift.defocus)
        };
        let rows = [(1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|(g, m)| per_kelvin(g, m));
        for ((scale, defocus), (printed, focus)) in rows
            .into_iter()
            .zip(scales.into_iter().zip([-0.14, 0.62, 0.48]))
        {
            assert_near(scale, printed, 0.051);
            // The table keeps the object at rest against the lens. The way of the pupil adds m² × 0.08 µm.
            assert_near(defocus, focus, 0.0051 + 2e-3);
        }
    }
}

/// The table on the drift of a camera in the lens chapter: the left camera of the example.
#[test]
fn single_changes_in_the_book() {
    let device = device(|_| ());
    let model = model(&device);
    let motion = |axis: usize, size: f64| {
        let mut motion = Vector6::zeros();
        motion[axis] = size;
        motion
    };
    let still = CameraChange::default();
    let growth = 2.26e-5 * 10.0 * image_distance(&device);
    let changes = [
        CameraChange {
            sensor_motion: motion(3, 1e-6),
            ..still
        },
        CameraChange {
            sensor_motion: motion(5, -1e-6),
            ..still
        },
        CameraChange {
            lens_motion: motion(3, 1e-6),
            ..still
        },
        CameraChange {
            lens_motion: motion(1, 5e-5),
            ..still
        },
        CameraChange {
            sensor_motion: motion(5, -growth),
            sensor_temperature: 10.0,
            lens_temperature: 10.0,
            ..still
        },
    ];
    let printed = [
        [0.0, 0.29, 0.29, 0.0],
        [29.0, 0.0, 0.04, -2.3],
        [0.0, -0.29, -0.30, 0.0],
        [0.0, 0.18, -0.01, 0.0],
        [90.0, 0.0, 0.11, -5.1],
    ];
    for (change, printed) in changes.iter().zip(printed) {
        let drift = model.drift(change);
        let shift = model.pixel_shift(&drift, &Point3::new(0.2, 0.0, 0.6));
        let scale = 1e6 * drift.focal_length / model.focal_length();
        assert_near(scale, printed[0], 0.51);
        assert_near(drift.principal_point.x, printed[1], 0.0051);
        assert_near(shift.x, printed[2], 0.0051);
        assert_near(1e3 * drift.focus_distance, printed[3], 0.051);
    }
}

/// With equal pupils, a change of the focal length blurs the image and leaves the scale as it is. Otherwise the
/// share `1 − 1 / m_p` of it reaches the scale.
#[test]
fn a_change_of_the_glass_alone() {
    for pupils in [0.5, 1.0, 2.7] {
        let device = device(|m| {
            set(&mut lens(m).pupil_magnification, pupils);
            set(&mut lens(m).focal_length_slope, 1e-5);
            set(&mut lens(m).principal_point_slope, 0.0);
            set(&mut lens(m).pupil_magnification_slope, 0.0);
        });
        let model = model(&device);
        let drift = model.drift(&CameraChange {
            lens_temperature: 10.0,
            ..CameraChange::default()
        });
        let focal = 0.0125 * 1e-5 * 10.0;
        let expected = (1.0 - 1.0 / pupils) * focal / 3.45e-6;
        assert_near(drift.focal_length, expected, 1e-15);
        assert!(drift.defocus < -1e-6, "{}", drift.defocus);
    }
}

/// Moving the whole camera is a change of its pose and of nothing else.
#[test]
fn a_rigid_motion_changes_only_the_pose() {
    let device = device(|_| ());
    let model = model(&device);
    let motion = Vector6::new(1e-3, -2e-3, 3e-3, 1e-4, 2e-4, -3e-4);
    let [rotation, translation]: [Vector3<f64>; 2] = [
        motion.fixed_rows::<3>(0).into(),
        motion.fixed_rows::<3>(3).into(),
    ];
    let at = |z: f64| {
        let t = translation + rotation.cross(&(Vector3::z() * z));
        Vector6::new(rotation.x, rotation.y, rotation.z, t.x, t.y, t.z)
    };
    let drift = model.drift(&CameraChange {
        lens_motion: motion,
        sensor_motion: at(-image_distance(&device)),
        ..CameraChange::default()
    });
    assert!((drift.motion - at(0.008)).amax() < 1e-18);
    assert_eq!(drift.tilt, Vector2::zeros());
    assert!(drift.principal_point.norm() < 1e-12, "{drift:?}");
    assert_near(drift.focal_length, 0.0, 1e-12);
    assert_near(drift.defocus, 0.0, 1e-18);
}

#[test]
fn nothing_happens_without_a_change() {
    let drift = model(&device(|_| ())).drift(&CameraChange::default());
    let still = CameraDrift::default();
    assert_eq!(drift.focal_length, 0.0);
    assert_eq!(drift.motion, still.motion);
    assert_eq!(drift.defocus, 0.0);
}

#[test]
fn the_optics_are_those_of_the_manifest() {
    let device = device(|m| set(&mut lens(m).entrance_pupil, 0.011));
    let model = model(&device);
    let optics = model.optics();
    let points = optics.cardinal_points();
    assert_near(points.entrance_pupil - points.rear_principal, 0.011, 1e-16);
    let focus = optics.focus_distance_from_m(etendue_optics::FocusReference::EntrancePupil);
    assert_near(focus, 0.6, 1e-13);
    assert_near(optics.pupil_magnification(), 2.7, 1e-14);
    assert_eq!(optics.lens().f_number, 4.0);
    assert_eq!(optics.principal_point(), [1223.5, 1023.5]);
    assert_eq!(
        model.lens_se3_projection(),
        Translation3::new(0.0, 0.0, 0.011).into()
    );
}

// What is refused

fn error(device: &Device, camera: &str, lens_se3_sensor: &Isometry3<f64>) -> OpticsError {
    CameraModel::new(device, camera, lens_se3_sensor).expect_err("it is refused")
}

#[test]
fn an_unknown_camera() {
    let device = device(|_| ());
    let found = error(&device, "middle", &behind(0.0128));
    assert_eq!(found.to_string(), "there is no camera `middle`");
}

#[test]
fn a_sensor_out_of_place() {
    let device = device(|_| ());
    let expected = image_distance(&device);
    let found = error(&device, "left", &behind(0.0175));
    assert_eq!(
        found.to_string(),
        "camera `left`: the optics put the sensor at [0, 0, -0.012762] m in the lens's frame, the mechanics at \
         [0.000000, 0.000000, -0.017500] m; the origin of the lens's frame is the rear principal point"
    );
    for (place, is_accepted) in [
        ([0.0, 0.0, -1.049 * expected], true),
        ([0.0, 0.0, -0.951 * expected], true),
        ([0.0, 0.0, -1.051 * expected], false),
        ([0.0, 0.0, -0.949 * expected], false),
        ([0.0, 0.0, expected], false),
        ([0.051 * expected, 0.0, -expected], false),
        ([0.0, f64::NAN, -expected], false),
    ] {
        let pose = Translation3::from(place).into();
        let found = CameraModel::new(&device, "left", &pose);
        assert_eq!(found.is_ok(), is_accepted, "{place:?}");
    }
}

#[test]
fn a_tilted_or_rotated_sensor() {
    let device = device(|_| ());
    let place = Translation3::new(0.0, 0.0, -image_distance(&device));
    for axis in [Vector3::x_axis(), Vector3::y_axis(), Vector3::z_axis()] {
        let turned = |angle: f64| {
            let rotation =
                UnitQuaternion::from_rotation_matrix(&Rotation3::from_axis_angle(&axis, angle));
            CameraModel::new(&device, "left", &Isometry3::from_parts(place, rotation))
        };
        assert!(turned(0.9e-5).is_ok());
        assert!(matches!(
            turned(1.1e-5),
            Err(OpticsError::TiltedSensor { .. })
        ));
    }
}

/// The sharp plane lies one rounding step in front of the front focal point, so its image is at infinity.
#[test]
fn an_image_at_infinity() {
    let device = device(|m| {
        set(&mut lens(m).focus_distance, (0.0125_f64 / 2.7).next_up());
        set(&mut lens(m).focal_length, 0.0125);
        set(&mut lens(m).pupil_magnification, 2.7);
    });
    let found = error(&device, "left", &behind(0.0128));
    assert!(matches!(found, OpticsError::Lens { .. }), "{found:?}");
}

#[test]
fn heat_next_to_the_lens_is_reported() {
    let heated = |source: &str| OpticsWarning::HeatedLens {
        camera: "left".into(),
        source: source.into(),
    };
    assert_eq!(model(&device(|_| ())).warnings(), [heated("camera_left")]);
    let two = device(|m| {
        let source: &HeatSource = &m.thermal.sources[1];
        let mut again = source.clone();
        again.id = "ring_light".into();
        m.thermal.sources.push(again);
    });
    assert_eq!(
        model(&two).warnings(),
        [heated("camera_left"), heated("ring_light")]
    );
    let elsewhere = device(|m| lens(m).mean[0].node = "bar_left_front".into());
    assert_eq!(model(&elsewhere).warnings(), []);
}
