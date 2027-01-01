//! Natural convection and radiation: the state, and the response as its derivative.

mod common;

use common::*;
use serde_json::{Value, json};
use thermo_vision_device::{Coupling, Device, Film, Frame, NodeBody};
use thermo_vision_fem::{MeshMap, MeshedDevice, MeshedModel};
use thermo_vision_graph::{LinearModel, Loads, ThermalNetwork, Warning};

const SIDE: f64 = 0.03;

fn natural(factor: f64) -> Value {
    json!({ "kind": "natural", "height": SIDE, "factor": exact(factor) })
}

/// A cube in still air, heated inside or on one face. Its six faces are one surface.
fn cube(
    conductivity: f64,
    power: f64,
    heated: &Value,
) -> (Device, MeshMap, thermo_fem::mesh::Mesh) {
    let device = device(
        json!([metal("metal", conductivity, ALPHA)]),
        json!([part("cube", "metal", [SIDE; 3])]),
        [
            json!([node("cube", "cube", SIDE)]),
            json!([air("air", "cube", 6.0 * SIDE * SIDE, natural(1.1), 0.9)]),
            json!([source("electronics", "cube", power)]),
        ],
        json!({ "base": "rig", "frames": [{ "id": "rig", "part": "cube" }], "links": [] }),
    );
    let map = map(&json!({
        "version": 1, "mesh_frame": "rig", "parts": [{ "part": "cube", "region": "cube" }],
        "couplings": [{ "coupling": "air", "surface": "skin" }],
        "sources": [{ "source": "electronics", "place": heated }],
        "nodes": [{ "node": "cube", "place": in_region("cube") }],
        "frames": [{ "frame": "rig", "surface": "back" }]
    }));
    let edges = steps(0.0, SIDE, 3);
    let mut data = mesh_data(
        [&edges, &edges, &edges],
        &[Block("cube", LOW, HIGH)],
        &[
            Plane("x0", 0, 0.0, LOW, HIGH),
            Plane("x1", 0, SIDE, LOW, HIGH),
            Plane("y0", 1, 0.0, LOW, HIGH),
            Plane("y1", 1, SIDE, LOW, HIGH),
            Plane("back", 2, 0.0, LOW, HIGH),
            Plane("z1", 2, SIDE, LOW, HIGH),
        ],
    );
    let skin = data
        .surfaces
        .iter()
        .flat_map(|(_, triangles)| match triangles {
            thermo_fem::mesh::Triangles::Tri6(all) => all.clone(),
            thermo_fem::mesh::Triangles::Tri3(_) => Vec::new(),
        });
    let skin = thermo_fem::mesh::Triangles::Tri6(skin.collect());
    data.surfaces.push(("skin".to_owned(), skin));
    (
        device,
        map,
        thermo_fem::mesh::Mesh::new(data).expect("the cells fit together"),
    )
}

fn loads(ambient_temperature: f64, power: f64) -> Loads {
    Loads {
        ambient_temperature,
        source_powers: vec![power],
    }
}

/// A body that conducts very well has one temperature. The network then describes it exactly, with the same laws for air and
/// radiation.
#[test]
fn one_temperature_as_in_the_network() {
    let (device, map, mesh) = cube(1e7, 2.0, &in_region("cube"));
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let network = ThermalNetwork::new(&device);
    for (ambient, power) in [
        (ROOM, 2.0),
        (ROOM + 15.0, 3.0),
        (ROOM, 0.0),
        (ROOM - 20.0, -0.5),
    ] {
        let loads = loads(ambient, power);
        let expected = network.steady(&loads).unwrap().temperatures[0];
        let found = model.full(&loads).unwrap().prediction.temperatures[0];
        assert!((found - expected).abs() < 1e-5, "{found} {expected}");
    }
    let linear = LinearModel::new(&device, "rig", &[]).unwrap();
    for load in 0..2 {
        let found = model.response().steady.temperatures[(0, load)];
        let expected = linear.response().steady.temperatures[(0, load)];
        assert!((found / expected - 1.0).abs() < 1e-6, "{found} {expected}");
    }
}

/// Evidence A: radiation alone, `T⁴ = T_a⁴ + P / (ε σ A)`, in a body that conducts very well.
#[test]
fn a_body_that_only_radiates() {
    let (device, map, mesh) = cube(1e7, 2.0, &in_region("cube"));
    let mut manifest = device.into_manifest();
    let Coupling::Surface { film, .. } = &mut manifest.thermal.couplings[0] else {
        unreachable!()
    };
    // The smallest coefficient that a manifest accepts.
    *film = serde_json::from_value(given(1e-30)).unwrap();
    let device = Device::new(manifest).unwrap();
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    for power in [-1.0, 0.5, 2.0, 20.0] {
        let found = model.full(&loads(ROOM, power)).unwrap().prediction;
        let radiated = power / (0.9 * 5.670_374_419e-8 * 6.0 * SIDE * SIDE);
        let expected = (ROOM.powi(4) + radiated).powf(0.25);
        let off = found.temperatures[0] - expected;
        println!("{power} W: {expected:.3} K, mesh {off:+.1e} K");
        // The body has not quite one temperature: P / (k L) is up to 7e-5 K.
        assert!(off.abs() < 1e-4, "{off}");
    }
}

/// The response is the derivative of the full model for temperatures and motions, also where a surface is far from one temperature: with
/// 20 K between two faces of a cube of plastic, the coefficient of the whole surface changes with its mean temperature, and this turns the
/// faces at its sides. A central difference has an error of its own, which falls with the square of the step.
#[test]
fn the_response_is_the_derivative() {
    for conductivity in [0.3, 3.0, 15.0] {
        let (device, _, mesh) = cube(conductivity, 2.0, &on_surface("back"));
        let mut manifest = device.into_manifest();
        let frame = |id: &str| Frame {
            id: id.into(),
            part: "cube".into(),
        };
        let mechanics = manifest.mechanics.as_mut().unwrap();
        mechanics.frames.extend([frame("side"), frame("top")]);
        let rig = &mechanics.frames[0].id;
        mechanics.links = ["side", "top"]
            .map(|id| {
                let way = if id == "side" {
                    [SIDE, 0.0, 0.0]
                } else {
                    [0.0, 0.0, SIDE]
                };
                serde_json::from_value(link(id, rig, id, way, &["cube"], Value::Null)).unwrap()
            })
            .to_vec();
        let mut nodes = vec![json!({ "node": "cube", "place": on_surface("z1") })];
        nodes.push(json!({ "node": "rest", "place": in_region("cube") }));
        let NodeBody::Part { weight, .. } = &mut manifest.thermal.nodes[0].body else {
            unreachable!()
        };
        *weight = 0.5;
        let mut rest = manifest.thermal.nodes[0].clone();
        rest.id = "rest".into();
        manifest.thermal.nodes.push(rest);
        manifest.thermal.couplings.push(
            serde_json::from_value(conduction("cube", "rest", "cube", SIDE, SIDE * SIDE)).unwrap(),
        );
        let device = Device::new(manifest).unwrap();
        let map = map(&json!({
            "version": 1, "mesh_frame": "rig", "parts": [{ "part": "cube", "region": "cube" }],
            "couplings": [{ "coupling": "air", "surface": "skin" }],
            "sources": [{ "source": "electronics", "place": on_surface("back") }], "nodes": nodes,
            "frames": [{ "frame": "rig", "surface": "back" }, { "frame": "side", "surface": "x1" }, { "frame": "top", "surface": "z1" }]
        }));
        let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
        let model = MeshedModel::new(&meshed, "rig").unwrap();
        let response = model.response();
        let at_rest = model.full(&loads(ROOM, 2.0)).unwrap().prediction;
        for (now, then) in at_rest
            .temperatures
            .iter()
            .zip(&response.reference_temperatures)
        {
            assert!((now - then).abs() < 1e-9);
        }
        assert!(at_rest.motions.iter().all(|motion| motion.amax() < 1e-14));
        for load in 0..2 {
            const STEP: f64 = 0.005;
            let at = |step: f64| {
                let (ambient, power) = if load == 0 { (step, 0.0) } else { (0.0, step) };
                model
                    .full(&loads(ROOM + ambient, 2.0 + power))
                    .unwrap()
                    .prediction
            };
            let (above, below) = (at(STEP), at(-STEP));
            let slope = |above: f64, below: f64| (above - below) / (2.0 * STEP);
            for node in 0..2 {
                let found = response.steady.temperatures[(node, load)];
                let difference = slope(above.temperatures[node], below.temperatures[node]);
                println!(
                    "{conductivity}, load {load}, node {node}: {:.1e}",
                    difference / found - 1.0
                );
                assert!(
                    (difference / found - 1.0).abs() < 2e-6,
                    "{conductivity}, {load}: {found} {difference}"
                );
            }
            for frame in 1..3 {
                let found = response
                    .steady
                    .motions
                    .fixed_view::<6, 1>(6 * frame, load)
                    .into_owned();
                let difference = (above.motions[frame] - below.motions[frame]) / (2.0 * STEP);
                let error = (found - difference).amax();
                println!(
                    "{conductivity}, load {load}, frame {frame}: turn {:.3e}, {:.1e} off",
                    found[1], error
                );
                assert!(error < 2e-6 * found.amax(), "{found:?} {difference:?}");
            }
        }
    }
}

/// The correlation for natural convection has limits. The mesh uses the same one as the network, so it warns in the same cases.
#[test]
fn doubtful_films() {
    let (device, map, mesh) = cube(1e7, 2.0, &in_region("cube"));
    let mut manifest = device.into_manifest();
    let Coupling::Surface {
        film: Film::Natural { height, factor },
        emissivity,
        ..
    } = &mut manifest.thermal.couplings[0]
    else {
        unreachable!()
    };
    *height = 3.0;
    factor.valid = Some([280.0, 290.0]);
    emissivity.valid = Some([280.0, 330.0]);
    let device = Device::new(manifest).unwrap();
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let network = LinearModel::new(&device, "rig", &[]).unwrap();
    for power in [2.0, 30.0] {
        let found = model.full(&loads(ROOM, power)).unwrap().prediction.warnings;
        let expected = network.full(&loads(ROOM, power)).unwrap().warnings;
        let of_the_film = |warning: &&Warning| {
            !matches!(
                warning,
                Warning::ThickNode { .. } | Warning::LongNode { .. }
            )
        };
        let kinds = |all: &[Warning]| -> Vec<_> {
            all.iter()
                .filter(of_the_film)
                .map(std::mem::discriminant)
                .collect()
        };
        assert_eq!(kinds(&found), kinds(&Warning::worst(expected)));
        assert!(found.len() >= 2, "{found:?}");
    }
    assert!(!model.response().warnings.is_empty());
}

/// One face is heated and the opposite one cooled by almost the same power. The mean of the surface is almost that of the air, and a small
/// load changes the coefficient, and with it the temperatures, by hundreds of kelvin per watt. That is a large response and no error.
#[test]
fn heated_and_cooled() {
    let (device, map, mesh) = cube(0.3, 2.0, &on_surface("back"));
    let mut manifest = device.into_manifest();
    let Coupling::Surface { emissivity, .. } = &mut manifest.thermal.couplings[0] else {
        unreachable!()
    };
    *emissivity = serde_json::from_value(exact(0.0)).unwrap();
    let mut cooler = manifest.thermal.sources[0].clone();
    cooler.id = "cooler".into();
    cooler.reference_power = serde_json::from_value(exact(-1.99)).unwrap();
    manifest.thermal.sources.push(cooler);
    let device = Device::new(manifest).unwrap();
    let mut map = map;
    let mut entry = map.sources[0].clone();
    entry.source = "cooler".into();
    entry.place = serde_json::from_value(on_surface("z1")).unwrap();
    map.sources.push(entry);
    map.nodes[0].place = serde_json::from_value(on_surface("back")).unwrap();
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let at = |power: f64| {
        let loads = Loads {
            ambient_temperature: ROOM,
            source_powers: vec![power, -1.99],
        };
        model.full(&loads).unwrap().prediction.temperatures[0]
    };
    let difference = (at(2.0 + 1e-5) - at(2.0 - 1e-5)) / 2e-5;
    let found = model.response().steady.temperatures[(0, 1)];
    println!("{found} {difference}");
    assert!(
        (difference / found - 1.0).abs() < 1e-4,
        "{found} {difference}"
    );
}

/// One face is heated and much warmer than the rest. A value of the material is meant for the mean of the part, but not for its ends.
#[test]
fn a_material_that_gets_too_warm() {
    let (device, map, mesh) = cube(0.3, 2.0, &on_surface("back"));
    let mut manifest = device.into_manifest();
    let material = &mut manifest.materials[0];
    let conductivity = material.conductivity.as_mut().expect("the cube conducts");
    conductivity.valid = Some([250.0, 345.0]);
    let expansion = material.expansion.as_mut().expect("the cube expands");
    expansion.valid = Some([250.0, 450.0]);
    let device = Device::new(manifest).unwrap();
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let hot = |warnings: &[Warning]| -> Option<f64> {
        match warnings {
            [] => None,
            [
                Warning::PartOutsideValidity {
                    part,
                    quantity,
                    temperature,
                    valid: [250.0, 345.0],
                },
            ] => {
                assert_eq!((part.as_str(), *quantity), ("cube", "conductivity"));
                Some(*temperature)
            }
            _ => panic!("{warnings:?}"),
        }
    };
    let state = |power: f64| model.full(&loads(ROOM, power)).unwrap().prediction;
    let warm = hot(&model.response().warnings).expect("the heated face is too warm");
    assert!(warm > 345.0 && model.response().reference_temperatures[0] < 345.0);
    assert!(hot(&state(3.0).warnings).expect("it gets warmer") > warm);
    assert_eq!(hot(&state(0.1).warnings), None);
}
