//! Small devices for the tests.
#![allow(dead_code, reason = "each test file uses some of them")]

use thermo_vision_device::{
    Ambient, Coupling, Device, Distribution, Film, HeatSource, Manifest, Material, Node, NodeBody,
    Part, Quantity, Shape, Source, SourceKind, Thermal, VERSION,
};
use thermo_vision_graph::{Loads, SteadyState, ThermalNetwork};

pub const AMBIENT: f64 = 296.15;

pub fn exact(value: f64) -> Quantity {
    Quantity {
        value,
        range: [value; 2],
        distribution: Distribution::Normal,
        source: Source {
            kind: SourceKind::Assumed,
            reference: String::new(),
        },
        valid: None,
    }
}

pub fn lump(id: &str) -> Node {
    Node {
        id: id.into(),
        body: NodeBody::Lump { capacity: None },
    }
}

pub fn region(id: &str, weight: f64, length: f64) -> Node {
    Node {
        id: id.into(),
        body: NodeBody::Part {
            part: "bar".into(),
            weight,
            length,
        },
    }
}

pub fn conductance(a: &str, b: &str, value: f64) -> Coupling {
    Coupling::Conductance {
        id: format!("{a}-{b}"),
        a: a.into(),
        b: b.into(),
        conductance: exact(value),
    }
}

/// Conduction in the only part, `bar`.
pub fn conduction(a: &str, b: &str, length: f64, area: f64) -> Coupling {
    Coupling::Conduction {
        id: format!("{a}-{b}"),
        a: a.into(),
        b: b.into(),
        part: "bar".into(),
        length,
        area,
    }
}

pub fn surface(node: &str, area: f64, film: Film, emissivity: f64) -> Coupling {
    Coupling::Surface {
        id: format!("{node}-air"),
        node: node.into(),
        area,
        film,
        emissivity: exact(emissivity),
    }
}

pub fn given(coefficient: f64) -> Film {
    Film::Given {
        coefficient: exact(coefficient),
    }
}

/// A device with one source in the first node.
pub fn device(
    nodes: Vec<Node>,
    couplings: Vec<Coupling>,
    power: f64,
    bar: Option<(f64, [f64; 3])>,
) -> Device {
    let (materials, parts) = bar
        .map(|(conductivity, size)| {
            (
                Material {
                    id: "metal".into(),
                    density: None,
                    specific_heat: None,
                    conductivity: Some(exact(conductivity)),
                    expansion: None,
                    elastic_modulus: None,
                    poisson_ratio: None,
                },
                Part {
                    id: "bar".into(),
                    material: "metal".into(),
                    shape: Shape::Box { size },
                },
            )
        })
        .into_iter()
        .unzip();
    let sources = vec![HeatSource {
        id: "heat".into(),
        node: nodes[0].id.clone(),
        reference_power: exact(power),
    }];
    Device::new(Manifest {
        version: VERSION,
        name: "test".into(),
        materials,
        parts,
        thermal: Thermal {
            ambient: Ambient {
                reference_temperature: exact(AMBIENT),
            },
            nodes,
            couplings,
            sources,
        },
        mechanics: None,
        cameras: vec![],
    })
    .expect("the test device is valid")
}

pub fn solve(device: &Device) -> SteadyState {
    ThermalNetwork::new(device)
        .steady(&Loads::reference(device))
        .expect("the test device has a steady state")
}

pub fn rises(state: &SteadyState) -> Vec<f64> {
    state.temperatures.iter().map(|t| t - AMBIENT).collect()
}

#[track_caller]
pub fn assert_close(found: f64, expected: f64, relative: f64) {
    assert!(
        (found / expected - 1.0).abs() < relative,
        "{found} instead of {expected}"
    );
}

/// A lump with a heat capacity in J/K.
pub fn heavy(id: &str, capacity: f64) -> Node {
    Node {
        id: id.into(),
        body: NodeBody::Lump {
            capacity: Some(exact(capacity)),
        },
    }
}
