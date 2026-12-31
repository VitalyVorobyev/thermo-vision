//! Published cases (evidence P), from the manifest to the image or to the measured point. The expected numbers come from
//! a separate script that integrates the published equations and traces the rays without this library.

use nalgebra::Point3;
use serde_json::{Value, json};
use thermo_vision_device::Device;
use thermo_vision_graph::{LinearModel, LoadPoint, Loads, MechanicalTree, ThermalNetwork};
use thermo_vision_optics::RigModel;
use thermo_vision_study::{MeasurementFrame, StereoPair};

const AMBIENT: f64 = 296.15;

fn exact(value: f64) -> Value {
    json!({ "value": value, "range": [value, value], "distribution": "normal",
        "source": { "kind": "literature", "reference": "the publication" } })
}

fn conductance(a: &str, b: &str, value: f64) -> Value {
    json!({ "kind": "conductance", "id": format!("{a}_{b}"), "a": a, "b": b,
        "conductance": exact(value) })
}

/// A rod that becomes longer with the temperature of one node.
fn rod(a: &str, b: &str, node: &str, length: f64) -> Value {
    json!({ "id": format!("{a}_{b}"), "a": a, "b": b,
        "a_se3_b": { "rotation": [0.0, 0.0, 0.0, 1.0], "translation": [0.0, 0.0, length] },
        "body": { "kind": "solid", "mean": [{ "node": node, "weight": 1.0 }] } })
}

/// A lens whose own focal length and pupils do not change.
fn camera(id: &str, node: &str, focal_length: f64, focus_distance: f64) -> Value {
    json!({ "id": id,
        "sensor": { "frame": format!("{id}_sensor"), "mean": [{ "node": node, "weight": 1.0 }],
            "material": "rigid", "pixel_pitch": 3.45e-6, "image_size": [2448, 2048],
            "principal_point": [1223.5, 1023.5] },
        "lens": { "frame": format!("{id}_lens"), "mean": [{ "node": node, "weight": 1.0 }],
            "focal_length": exact(focal_length), "f_number": 8.0, "focus_distance": exact(focus_distance),
            "pupil_magnification": exact(1.0), "entrance_pupil": exact(0.0),
            "focal_length_slope": exact(0.0), "principal_point_slope": exact(0.0),
            "pupil_magnification_slope": exact(0.0) } })
}

/// A device in which all frames sit on one part with the expansion coefficient `alpha`. It is cold in the reference state.
fn device(
    alpha: f64,
    thermal: [Value; 3],
    frames: &[&str],
    links: Value,
    cameras: Value,
) -> Device {
    let [nodes, couplings, sources] = thermal;
    let frames: Vec<_> = frames
        .iter()
        .map(|id| json!({ "id": id, "part": "body" }))
        .collect();
    let manifest = json!({ "version": 1, "name": "published case",
        "materials": [{ "id": "body", "expansion": exact(alpha) }, { "id": "rigid", "expansion": exact(0.0) }],
        "parts": [{ "id": "body", "material": "body", "shape": { "kind": "box", "size": [0.1, 0.1, 0.1] } }],
        "thermal": { "ambient": { "reference_temperature": exact(AMBIENT) },
            "nodes": nodes, "couplings": couplings, "sources": sources },
        "mechanics": { "base": "rig", "frames": frames, "links": links, "joints": [] },
        "cameras": cameras });
    Device::from_json(&manifest.to_string()).expect("the case is a valid device")
}

/// The warm-up of the camera of Zhou, Zhu et al. (2020): Eq. 13 with Table 3, minutes and kelvin, and the measured expansion
/// of case, mount and lens. Returns the four temperature rises after 100 minutes, and the relative change of the scale
/// from the camera alone and for an object in the distance `object`.
fn zhou(focus: f64, object: f64) -> ([f64; 4], f64, f64) {
    // Metres per kelvin: sensor against the case, then case, mount and lens.
    let [sensor, case, mount, lens] = [0.746e-6, 0.765e-6, 1.709e-6, 1.706e-6];
    let image_distance = 0.105 * focus / (focus - 0.105);
    // Rods of one material whose lengths give these numbers and put the lens in front of the sensor.
    let alpha = (case + mount + lens - sensor) / image_distance;
    let lump = |id: &str, capacity: f64| json!({ "id": id, "body": { "kind": "lump", "capacity": exact(60.0 * capacity) } });
    let thermal = [
        json!([
            lump("board", 0.955),
            lump("case", 0.061),
            lump("mount", 0.841),
            lump("lens", 0.718)
        ]),
        json!([
            conductance("board", "case", 0.100),
            conductance("case", "ambient", 0.055),
            conductance("case", "mount", 0.176),
            conductance("mount", "ambient", 0.052),
            conductance("mount", "lens", 0.034),
            conductance("lens", "ambient", 0.049)
        ]),
        json!([{ "id": "board", "node": "board", "reference_power": exact(0.0) }]),
    ];
    let links = json!([
        rod("rig", "zhou_sensor", "case", sensor / alpha),
        rod("rig", "case_front", "case", case / alpha),
        rod("case_front", "mount_front", "mount", mount / alpha),
        rod("mount_front", "zhou_lens", "lens", lens / alpha),
    ]);
    let frames = [
        "rig",
        "zhou_sensor",
        "case_front",
        "mount_front",
        "zhou_lens",
    ];
    let device = device(
        alpha,
        thermal,
        &frames,
        links,
        json!([camera("zhou", "case", 0.105, focus)]),
    );

    let network = ThermalNetwork::new(&device);
    let on = Loads {
        ambient_temperature: AMBIENT,
        source_powers: vec![1.0],
    };
    let history = [LoadPoint {
        time: 0.0,
        loads: on,
    }];
    let course = network
        .transient(&[AMBIENT; 4], &history, &[6000.0])
        .expect("the nodes have capacities");
    let rises: Vec<f64> = course.temperatures[0].iter().map(|t| t - AMBIENT).collect();
    let tree = MechanicalTree::new(&device).expect("the frames are a tree");
    let motions = tree.motions(&rises, "rig").expect("the frame exists");

    let model = LinearModel::new(&device, "rig", &[]).expect("the device has a response");
    let rig = RigModel::new(&device, model.response()).expect("the response belongs to it");
    let drift = rig.drift(&rises, &motions).expect("the sizes fit")[0];
    let camera = rig.cameras().next().expect("there is one");
    let point = Point3::new(0.01, 0.0, object);
    let image = camera.focal_length() * point.x / point.z;
    (
        rises.try_into().expect("there are four nodes"),
        drift.focal_length / camera.focal_length(),
        camera.pixel_shift(&drift, &point).x / image,
    )
}

/// The object distance is not published. The measured plateau of about 180 ppm, read from a figure, lies above both
/// results for a plausible 0.9 m: with a lens focused there, and with an image distance of 105 mm.
#[test]
fn warm_up_of_a_camera() {
    let near = |found: f64, expected: f64, tolerance: f64| {
        assert!((found - expected).abs() < tolerance, "{found} {expected}");
    };
    let (rises, focal, total) = zhou(0.9, 0.9);
    for (rise, expected) in rises.iter().zip([19.2210, 9.3070, 6.5843, 2.6712]) {
        near(*rise, expected, 1e-3);
    }
    near(1e6 * focal, 134.49, 0.02);
    near(1e6 * total, 159.97, 0.02);
    let (_, focal, total) = zhou(1e6, 0.9);
    near(1e6 * focal, 152.25, 0.02);
    near(1e6 * total, 177.73, 0.02);
}

/// The stereo system of Yu & Lubineau (2019), Table 1 and the corrected Eq. 2: focal length 50 mm, base 330 mm, axes at 76° to
/// the base. Per kelvin of the cameras, sensors move forward by 3.1 µm and lenses by 4.4 µm. The error of a strain is that
/// of the distance between two measured points.
#[test]
fn strain_error_of_a_stereo_system() {
    let [sensor, lens] = [3.1e-6, 4.4e-6];
    let alpha = (lens - sensor) / 0.05;
    let turn = 14.0_f64.to_radians();
    let mut nodes = vec![json!({ "id": "base", "body": { "kind": "lump" } })];
    let mut couplings = vec![conductance("base", "ambient", 1.0)];
    let mut sources = Vec::new();
    let mut links = Vec::new();
    let mut cameras = Vec::new();
    for (id, side) in [("left", -1.0), ("right", 1.0)] {
        nodes.push(json!({ "id": id, "body": { "kind": "lump" } }));
        couplings.push(conductance(id, "ambient", 1.0));
        sources.push(json!({ "id": id, "node": id, "reference_power": exact(0.0) }));
        // The lens lies on the base line; the seat is behind it on the axis.
        let half = -side * turn / 2.0;
        let axis = [(-side * turn).sin(), 0.0, turn.cos()];
        let behind = lens / alpha;
        let seat = format!("{id}_seat");
        links.push(json!({ "id": seat, "a": "rig", "b": seat,
            "a_se3_b": { "rotation": [0.0, half.sin(), 0.0, half.cos()],
                "translation": [side * 0.165 - behind * axis[0], 0.0, -behind * axis[2]] },
            "body": { "kind": "solid", "mean": [{ "node": "base", "weight": 1.0 }] } }));
        links.push(rod(&seat, &format!("{id}_sensor"), id, sensor / alpha));
        links.push(rod(&seat, &format!("{id}_lens"), id, behind));
        // The paper sets the image distance equal to the focal length, as for a distant object.
        cameras.push(camera(id, id, 0.05, 1e6));
    }
    let frames = [
        "rig",
        "left_seat",
        "left_sensor",
        "left_lens",
        "right_seat",
        "right_sensor",
        "right_lens",
    ];
    let thermal = [json!(nodes), json!(couplings), json!(sources)];
    let device = device(alpha, thermal, &frames, json!(links), json!(cameras));

    let model = LinearModel::new(&device, "rig", &[]).unwrap();
    let rig = RigModel::new(&device, model.response()).unwrap();
    let pair = StereoPair::new(&rig, "left", "right", MeasurementFrame::Datum).unwrap();
    // One watt warms each camera by one kelvin.
    let per_load = rig.drift_per_load();
    let drifts: Vec<_> = (0..2)
        .map(|camera| per_load.steady[1][camera] + per_load.steady[2][camera])
        .collect();
    let strain = |depth: f64| {
        let h = 0.005;
        let points = [[-h, 0.0], [h, 0.0], [0.0, -h], [0.0, h]];
        let points = points.map(|[x, y]| Point3::new(x, y, depth));
        let bias = pair.bias(&drifts, &points).unwrap();
        let along = |axis: usize, from: usize| {
            (bias[from + 1].position[axis] - bias[from].position[axis]) / (2.0 * h)
        };
        [1e6 * along(0, 0), 1e6 * along(1, 2)]
    };
    // Where the axes meet, the image grows by 1.3 / 50 000 and the cameras come 4.4 µm closer to a point at 682 mm.
    let crossing = 0.165 / turn.tan();
    let expected = 26.0 + 4.4e-6 / (0.165 / turn.sin()) * 1e6;
    for found in strain(crossing) {
        assert!((found - expected).abs() < 0.01, "{found} {expected}");
    }
    for (found, expected) in strain(0.73).iter().zip([34.83, 34.97]) {
        assert!((found - expected).abs() < 0.01, "{found} {expected}");
    }
}

/// The drift of the principal distance for the example camera, all parts of which get warmer by 1 K. Measured drifts of other
/// cameras lie between 14 and 35 ppm/K. With equal pupils the example is among them; with its own it is below.
#[test]
fn drift_of_the_principal_distance() {
    let example = include_str!("../../../examples/stereo-rig.json");
    let drift = |pupil_magnification: Option<f64>| {
        let device = Device::from_json(example).unwrap();
        let mut manifest = device.into_manifest();
        for source in &mut manifest.thermal.sources {
            source.reference_power.value = 0.0;
            source.reference_power.range = [0.0; 2];
        }
        for camera in &mut manifest.cameras {
            if let Some(value) = pupil_magnification {
                camera.lens.pupil_magnification.value = value;
                camera.lens.pupil_magnification.range = [value; 2];
            }
        }
        let device = Device::new(manifest).unwrap();
        let model = LinearModel::new(&device, "rig", &[]).unwrap();
        let rig = RigModel::new(&device, model.response()).unwrap();
        let ambient = rig.drift_per_load().steady[0][0];
        1e6 * ambient.focal_length / rig.cameras().next().unwrap().focal_length()
    };
    let [own, equal] = [drift(None), drift(Some(1.0))];

    assert!((own - 9.0).abs() < 0.1, "{own}");
    assert!((equal - 20.0).abs() < 0.1, "{equal}");
}
