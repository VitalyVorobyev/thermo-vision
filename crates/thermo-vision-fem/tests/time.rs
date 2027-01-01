//! Changes over time, against closed forms and the network.

mod common;

use common::*;
use serde_json::{Value, json};
use thermo_fem::mesh::Mesh;
use thermo_vision_device::Device;
use thermo_vision_fem::{FemError, MeshMap, MeshedDevice, MeshedModel};
use thermo_vision_graph::{LinearModel, LoadPoint, Loads, ThermalError};

const DENSITY: f64 = 2700.0;
const HEAT: f64 = 900.0;

fn with_capacity(mut metal: Value) -> Value {
    metal["density"] = exact(DENSITY);
    metal["specific_heat"] = exact(HEAT);
    metal
}

fn point(time: f64, ambient_temperature: f64, power: f64) -> LoadPoint {
    LoadPoint {
        time,
        loads: Loads {
            ambient_temperature,
            source_powers: vec![power],
        },
    }
}

/// A bar that touches the air at one end only, and is heated in its whole volume.
const LENGTH: f64 = 0.05;
const AREA: f64 = 0.02 * 0.01;

fn bar(conductivity: f64, film: &Value) -> (Device, MeshMap, Mesh) {
    bar_of(LENGTH, conductivity, film)
}

fn bar_of(length: f64, conductivity: f64, film: &Value) -> (Device, MeshMap, Mesh) {
    // At least a cube with the volume of the node.
    let size = length.max(0.01);
    let device = device(
        json!([with_capacity(metal("metal", conductivity, ALPHA))]),
        json!([part("bar", "metal", [length, 0.02, 0.01])]),
        [
            json!([node("near", "bar", size), node("far", "bar", size)]),
            json!([
                conduction("near", "far", "bar", length, AREA),
                air("air", "far", AREA, film.clone(), 0.0)
            ]),
            json!([source("heater", "near", 0.0)]),
        ],
        json!({ "base": "rig", "frames": [{ "id": "rig", "part": "bar" }, { "id": "tip", "part": "bar" }],
            "links": [link("bar", "rig", "tip", [length, 0.0, 0.0], &["near", "far"], Value::Null)] }),
    );
    let map = map(&json!({
        "version": 1, "mesh_frame": "rig", "parts": [{ "part": "bar", "region": "bar" }],
        "couplings": [{ "coupling": "air", "surface": "far" }],
        "sources": [{ "source": "heater", "place": in_region("bar") }],
        "nodes": [{ "node": "near", "place": on_surface("near") }, { "node": "far", "place": on_surface("far") }],
        "frames": [{ "frame": "rig", "surface": "near" }, { "frame": "tip", "surface": "far" }]
    }));
    let mesh = mesh(
        [
            &steps(0.0, length, 10),
            &steps(-0.01, 0.01, 2),
            &steps(-0.005, 0.005, 1),
        ],
        &[Block("bar", LOW, HIGH)],
        &[
            Plane("near", 0, 0.0, LOW, HIGH),
            Plane("far", 0, length, LOW, HIGH),
        ],
    );
    (device, map, mesh)
}

/// Evidence A: the air gets warmer at once. The bar follows from its end inwards: a series of cosines with `ζ tan ζ = h L / k`. Its change of length
/// belongs to the mean temperature, whatever the profile, because a uniform stress does work only on that.
#[test]
fn heat_enters_a_bar() {
    let (conductivity, film, jump) = (15.0, 300.0, 10.0);
    let (device, map, mesh) = bar(conductivity, &given(film));
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let biot = film * LENGTH / conductivity;
    let per_second = conductivity / (DENSITY * HEAT) / LENGTH.powi(2);
    let times = [20.0, 100.0, 400.0, 1500.0, 1e5];
    let history = [point(0.0, ROOM, 0.0), point(0.0, ROOM + jump, 0.0)];
    let course = model.full_over_time(&history, &times).unwrap();

    let roots = (0..60).map(|n| {
        let pi = std::f64::consts::PI;
        let (mut low, mut high) = (f64::from(n) * pi, (f64::from(n) + 0.5) * pi);
        for _ in 0..80 {
            let middle = 0.5 * (low + high);
            if middle * middle.tan() > biot {
                high = middle;
            } else {
                low = middle;
            }
        }
        0.5 * (low + high)
    });
    let roots: Vec<f64> = roots.collect();
    for (step, &time) in times.iter().enumerate() {
        // What is still missing at the insulated end, at the other one and in the mean, as a part of the jump.
        let missing = roots.iter().fold([0.0; 3], |sum, &root| {
            let decay = (-root * root * per_second * time).exp();
            let size = 4.0 * root.sin() / (2.0 * root + (2.0 * root).sin()) * decay;
            [
                sum[0] + size,
                sum[1] + size * root.cos(),
                sum[2] + size * root.sin() / root,
            ]
        });
        let [near, far, mean] = missing.map(|missing| jump * (1.0 - missing));
        let found = &course.temperatures[step];
        let longer = course.motions[step][1][3];
        let off = [
            found[0] - ROOM - near,
            found[1] - ROOM - far,
            longer / (ALPHA * LENGTH) - mean,
        ];
        println!(
            "{time} s: {near:.3} K, {far:.3} K, {mean:.3} K, mesh {:+.1e} {:+.1e} {:+.1e}",
            off[0], off[1], off[2]
        );
        assert!(off.iter().all(|off| off.abs() < 2e-4), "{off:?}");
    }
}

/// Evidence A: a bar that conducts very well has one temperature with the time constant `τ = ρ c V / (h A)`. First the air gets warmer steadily, so the bar
/// lags behind by nearly `τ` times the rate, then it is heated as well.
#[test]
fn loads_that_change_steadily_and_at_once() {
    let film = 50.0;
    let (device, map, mesh) = bar(1e6, &given(film));
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let constant = DENSITY * HEAT * LENGTH / film;
    let (rate, end, power) = (2e-3, 3000.0, 0.1);
    let warm = ROOM + rate * end;
    let history = [
        point(-100.0, ROOM, 0.0),
        point(0.0, ROOM, 0.0),
        point(end, warm, 0.0),
        point(end, warm, power),
    ];
    let times = [-100.0, 0.0, 700.0, 3000.0, 3500.0, 9000.0, 9000.0];
    let course = model.full_over_time(&history, &times).unwrap();
    let lag = |time: f64| rate * constant * (1.0 - (-time / constant).exp());
    for (&time, found) in times.iter().zip(&course.temperatures) {
        let expected = if time <= 0.0 {
            ROOM
        } else if time <= end {
            ROOM + rate * time - lag(time)
        } else {
            let missing = (-(time - end) / constant).exp();
            let heated = power / (film * AREA);
            warm - lag(end) * missing + heated * (1.0 - missing)
        };
        println!(
            "{time} s: {expected:.4} K, mesh {:+.1e} K",
            found[0] - expected
        );
        assert!((found[0] - expected).abs() < 5e-4, "{time} {found:?}");
    }
    assert_eq!(course.temperatures[5], course.temperatures[6]);
}

/// The air and a heater warm up slowly. The bar lags behind the air first, and is warmer in the end. In between, its film has the smallest
/// coefficient, and long before and after that it has equal ones, so a comparison of only two times would see no change. The bar has one
/// temperature, which the network follows in small steps.
#[test]
fn a_surface_passes_the_temperature_of_the_air() {
    let film = json!({ "kind": "natural", "height": 0.1, "factor": exact(1.0) });
    for (length, end, warmer, power, outputs) in [
        (0.01, 7200.0, 5.0, 0.01, vec![7200.0]),
        (
            0.01,
            7200.0,
            5.0,
            0.01,
            vec![1800.0, 3600.0, 5400.0, 7200.0],
        ),
        (0.00368, 2566.2, 9.944, 0.0293, vec![169.2, 1933.8, 2566.2]),
    ] {
        let (device, map, mesh) = bar_of(length, 500.0, &film);
        let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
        let model = MeshedModel::new(&meshed, "rig").unwrap();
        let history = [point(0.0, ROOM, 0.0), point(end, ROOM + warmer, power)];
        let found = model.full_over_time(&history, &outputs).unwrap();
        let network = LinearModel::new(&device, "rig", &[]).unwrap();
        let expected = network.full_over_time(&history, &outputs).unwrap();
        let states = found.temperatures.iter().zip(&expected.temperatures);
        for (time, (found, expected)) in outputs.iter().zip(states) {
            let off = found[1] - expected[1];
            println!(
                "{length} m, {time} s: {:.3} K, mesh {off:+.1e} K",
                expected[1]
            );
            assert!(off.abs() < 3e-3, "{length} m, {time} s: {off}");
        }
        assert!(expected.temperatures[outputs.len() - 1][1] > ROOM + warmer + 1.0);
    }
}

/// Two cubes that conduct very well, with a joint between them, natural convection and radiation. The network describes them exactly. At the joint, two nodes of the
/// mesh share each place but not their temperature.
#[test]
fn two_bodies_as_in_the_network() {
    const SIDE: f64 = 0.03;
    let film = json!({ "kind": "natural", "height": SIDE, "factor": exact(1.1) });
    let device = device(
        json!([with_capacity(metal("metal", 1e6, ALPHA))]),
        json!([
            part("warm", "metal", [SIDE; 3]),
            part("cold", "metal", [SIDE; 3])
        ]),
        [
            json!([node("warm", "warm", SIDE), node("cold", "cold", SIDE)]),
            json!([
                { "kind": "contact", "id": "joint", "a": "warm", "b": "cold", "coefficient": exact(50.0), "area": SIDE * SIDE },
                air("air_of_warm", "warm", SIDE * SIDE, film.clone(), 0.9),
                air("air_of_cold", "cold", SIDE * SIDE, film, 0.5)
            ]),
            json!([source("heater", "warm", 0.0)]),
        ],
        json!({ "base": "rig", "frames": [{ "id": "rig", "part": "warm" }, { "id": "tip", "part": "cold" }],
            "joints": [{ "id": "seat", "a": "rig", "b": "tip", "released": false }], "links": [] }),
    );
    let map = map(&json!({
        "version": 1, "mesh_frame": "rig",
        "parts": [{ "part": "warm", "region": "first" }, { "part": "cold", "region": "second" }],
        "couplings": [{ "coupling": "joint", "surface": "joint" }, { "coupling": "air_of_warm", "surface": "near" },
            { "coupling": "air_of_cold", "surface": "far" }],
        "sources": [{ "source": "heater", "place": in_region("first") }],
        "nodes": [{ "node": "warm", "place": in_region("first") }, { "node": "cold", "place": in_region("second") }],
        "frames": [{ "frame": "rig", "surface": "joint" }], "left_out": { "frames": ["tip"] }
    }));
    let across = steps(0.0, SIDE, 2);
    let mesh = mesh(
        [&steps(-SIDE, SIDE, 4), &across, &across],
        &[
            Block("first", [-SIDE, 0.0, 0.0], [0.0, SIDE, SIDE]),
            Block("second", [0.0; 3], [SIDE; 3]),
        ],
        &[
            Plane("near", 0, -SIDE, LOW, HIGH),
            Plane("joint", 0, 0.0, LOW, HIGH),
            Plane("far", 0, SIDE, LOW, HIGH),
        ],
    );
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let history = [
        point(0.0, ROOM, 0.0),
        point(0.0, ROOM, 0.5),
        point(2e4, ROOM, 0.5),
        point(2e4, ROOM + 10.0, 0.0),
    ];
    let times = [0.0, 30.0, 300.0, 3000.0, 2e4, 2.1e4, 4e4, 1e6];
    let found = model.full_over_time(&history, &times).unwrap();
    let network = LinearModel::new(&device, "rig", &[]).unwrap();
    let expected = network.full_over_time(&history, &times).unwrap();
    for ((time, found), expected) in times
        .iter()
        .zip(&found.temperatures)
        .zip(&expected.temperatures)
    {
        let off = [found[0] - expected[0], found[1] - expected[1]];
        println!(
            "{time} s: {:.3} K, {:.3} K, mesh {:+.1e} {:+.1e}",
            expected[0], expected[1], off[0], off[1]
        );
        assert!(off.iter().all(|off| off.abs() < 6e-4), "{time}: {off:?}");
    }
    // After a long time, as if the model had been asked for the settled state.
    let settled = model.full(&history[3].loads).unwrap().prediction;
    let last = found.temperatures.last().unwrap();
    for (found, expected) in last.iter().zip(&settled.temperatures) {
        assert!((found - expected).abs() < 1e-4, "{found} {expected}");
    }
}

/// A settled device does not care what stores heat, a warm-up does.
#[test]
fn heat_that_is_not_in_the_mesh() {
    let (device, _, mesh) = bar(K, &given(50.0));
    let mut manifest = serde_json::to_value(device.manifest()).unwrap();
    let push = |list: &mut Value, entry: Value| list.as_array_mut().unwrap().push(entry);
    push(
        &mut manifest["parts"],
        part("cover", "metal", [0.1, 0.1, 0.01]),
    );
    let thermal = &mut manifest["thermal"];
    push(
        &mut thermal["nodes"],
        json!({ "id": "board", "body": { "kind": "lump", "capacity": exact(12.5) } }),
    );
    push(
        &mut thermal["couplings"],
        json!({ "kind": "conductance", "id": "screws", "a": "board", "b": "near", "conductance": exact(0.1) }),
    );
    let device = Device::from_json(&manifest.to_string()).unwrap();
    let map = map(&json!({
        "version": 1, "mesh_frame": "rig", "parts": [{ "part": "bar", "region": "bar" }],
        "couplings": [{ "coupling": "air", "surface": "far" }],
        "sources": [{ "source": "heater", "place": in_region("bar") }], "nodes": [],
        "frames": [{ "frame": "rig", "surface": "near" }],
        "left_out": { "parts": ["cover"], "nodes": ["near", "far", "board"], "couplings": ["screws"], "frames": ["tip"] }
    }));
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let history = [point(0.0, ROOM, 0.0), point(0.0, ROOM, 1.0)];
    let course = model.full_over_time(&history, &[10.0]).unwrap();
    let texts: Vec<_> = course.warnings.iter().map(ToString::to_string).collect();
    let missing = "is not in the mesh, so the heat that it stores is missing";
    assert_eq!(
        texts,
        [
            format!("node `board` {missing} (12.5 J/K)"),
            format!("part `cover` {missing} (243.0 J/K)"),
        ]
    );
    let settled = model.full(&history[1].loads).unwrap().prediction;
    assert!(settled.warnings.is_empty(), "{:?}", settled.warnings);
}

#[test]
fn what_cannot_be_followed() {
    let (device, map, mesh) = bar(K, &given(50.0));
    let history = [point(0.0, ROOM, 0.0), point(0.0, ROOM, 1.0)];
    {
        let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
        let model = MeshedModel::new(&meshed, "rig").unwrap();
        let error = |history: &[LoadPoint], times: &[f64]| {
            model.full_over_time(history, times).unwrap_err()
        };
        assert_eq!(error(&[], &[1.0]), FemError::Loads(ThermalError::NoLoads));
        for times in [[-1.0, 1.0], [2.0, 1.0], [1.0, f64::NAN]] {
            let error = error(&history, &times);
            assert!(
                matches!(error, FemError::Loads(ThermalError::InvalidTime { .. })),
                "{error}"
            );
        }
        assert!(
            model
                .full_over_time(&history, &[])
                .unwrap()
                .motions
                .is_empty()
        );
    }
    let mut manifest = device.into_manifest();
    manifest.materials[0].specific_heat = None;
    let device = Device::new(manifest).unwrap();
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    assert_eq!(
        model
            .full_over_time(&history, &[1.0])
            .unwrap_err()
            .to_string(),
        "the material of region `bar` needs a density and a specific heat"
    );
}
