//! Steady temperatures against closed forms (evidence A), a published camera (P) and balances.
//!
//! The manifest has one ambient temperature, so nothing can hold a node at a second fixed temperature. Where
//! a textbook does so, the tests release heat in the node and compare conductances.

use thermo_vision_device::{
    Ambient, Coupling, Device, Distribution, Film, HeatSource, Manifest, Material, Node, NodeBody,
    Part, Quantity, Shape, Source, SourceKind, Thermal, VERSION,
};
use thermo_vision_graph::{Loads, SteadyState, ThermalError, ThermalNetwork, Warning};

const AMBIENT: f64 = 296.15;

fn exact(value: f64) -> Quantity {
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

fn lump(id: &str) -> Node {
    Node {
        id: id.into(),
        body: NodeBody::Lump { capacity: None },
    }
}

fn conductance(a: &str, b: &str, value: f64) -> Coupling {
    Coupling::Conductance {
        id: format!("{a}-{b}"),
        a: a.into(),
        b: b.into(),
        conductance: exact(value),
    }
}

/// Conduction in the only part, `bar`.
fn conduction(a: &str, b: &str, length: f64, area: f64) -> Coupling {
    Coupling::Conduction {
        id: format!("{a}-{b}"),
        a: a.into(),
        b: b.into(),
        part: "bar".into(),
        length,
        area,
    }
}

fn surface(node: &str, area: f64, film: Film, emissivity: f64) -> Coupling {
    Coupling::Surface {
        id: format!("{node}-air"),
        node: node.into(),
        area,
        film,
        emissivity: exact(emissivity),
    }
}

fn given(coefficient: f64) -> Film {
    Film::Given {
        coefficient: exact(coefficient),
    }
}

/// A device with one source in the first node.
fn device(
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

fn solve(device: &Device) -> SteadyState {
    ThermalNetwork::new(device)
        .steady(&Loads::reference(device))
        .expect("the test device has a steady state")
}

fn rises(state: &SteadyState) -> Vec<f64> {
    state.temperatures.iter().map(|t| t - AMBIENT).collect()
}

#[track_caller]
fn assert_close(found: f64, expected: f64, relative: f64) {
    assert!(
        (found / expected - 1.0).abs() < relative,
        "{found} instead of {expected}"
    );
}

/// A bar of 0.1 m, a joint of 3000 W/(m² K), the same bar again, 2 W. By hand:
/// 1.49701 + 0.83333 + 1.49701 = 3.82735 K/W; with 0.05 W/K in parallel 3.21257 K/W. The tolerance is that of
/// the six digits.
#[test]
fn conduction_in_series_and_parallel() {
    let area = 4e-4;
    let nodes = || vec![lump("hot"), lump("upper"), lump("lower")];
    let series = || {
        vec![
            conduction("hot", "upper", 0.1, area),
            Coupling::Contact {
                id: "joint".into(),
                a: "upper".into(),
                b: "lower".into(),
                coefficient: exact(3000.0),
                area,
            },
            conduction("lower", "ambient", 0.1, area),
        ]
    };
    let bar = Some((167.0, [0.1, 0.02, 0.02]));
    let state = solve(&device(nodes(), series(), 2.0, bar));
    let rises = rises(&state);
    assert_close(rises[0], 7.654_69, 1e-6);
    assert_close(rises[2], 2.0 * 1.497_006, 1e-6);
    for flow in state.heat_flows {
        assert_close(flow, 2.0, 1e-12);
    }

    let mut couplings = series();
    couplings.push(conductance("hot", "ambient", 0.05));
    let state = solve(&device(nodes(), couplings, 2.0, bar));
    assert_close(state.temperatures[0] - AMBIENT, 2.0 * 3.212_57, 2e-6);
}

/// The fin of 20 × 3 × 100 mm, k = 167, h = 10, in `n` equal elements. Returns heat flow over base
/// temperature, relative to `sqrt(h P k A) tanh(m L)` of the closed form, and the solution.
fn fin(n: usize) -> (f64, SteadyState) {
    let (length, width, height, k, h) = (0.1, 0.02, 0.003, 167.0, 10.0);
    let (area, perimeter) = (width * height, 2.0 * (width + height));
    let step = length / n as f64;
    let mut nodes = vec![lump("base")];
    let mut couplings = Vec::new();
    for i in 0..n {
        let id = format!("fin{i}");
        nodes.push(Node {
            id: id.clone(),
            body: NodeBody::Part {
                part: "bar".into(),
                weight: 1.0,
            },
        });
        couplings.push(if i == 0 {
            conduction("base", &id, 0.5 * step, area)
        } else {
            conduction(&format!("fin{}", i - 1), &id, step, area)
        });
        couplings.push(surface(&id, perimeter * step, given(h), 0.0));
    }
    let device = device(nodes, couplings, 0.4, Some((k, [length, width, height])));
    let state = solve(&device);
    let m = (h * perimeter / (k * area)).sqrt();
    let expected = (h * perimeter * k * area).sqrt() * (m * length).tanh();
    (0.4 / (state.temperatures[0] - AMBIENT) / expected, state)
}

/// Halving the elements divides the error by four. The errors of 6.59 % to 0.007 % come from a
/// separate finite volume script.
#[test]
fn a_fin_converges_with_second_order() {
    let errors: Vec<f64> = [1, 2, 4, 8, 16, 32]
        .iter()
        .map(|&n| 1.0 - fin(n).0)
        .collect();
    for (error, percent) in errors.iter().zip([6.59, 1.75, 0.446, 0.112, 0.028, 0.0070]) {
        assert_close(100.0 * error, percent, 6e-3);
    }
    for pair in errors[1..].windows(2) {
        let order = (pair[0] / pair[1]).log2();
        assert!((order - 2.0).abs() < 0.03, "{order}");
    }
}

/// The number along the part predicts the error of the heat flow: between an eighth of it, for a long fin,
/// and a sixth, for a short one.
#[test]
fn the_check_along_a_part_predicts_the_error() {
    for n in [2, 4, 8] {
        let (ratio, state) = fin(n);
        let along = state.checks[0].along;
        let share = (1.0 - ratio) / along;
        assert!((1.0 / 8.0..1.0 / 6.0).contains(&share), "{n}: {share}");
        assert_eq!(state.checks.len(), n);
    }
    // One node for the fin: (m L)² = 0.677556².
    let (_, state) = fin(1);
    assert_close(state.checks[0].along, 0.677_556 * 0.677_556, 1e-5);
    assert!(
        matches!(&state.warnings[..], [Warning::LongNode { node, .. }] if node == "fin0"),
        "{:?}",
        state.warnings
    );
    assert!(fin(4).1.warnings.is_empty());
}

/// A bar of 0.5 m in one node passes the check across and fails the one along: (m L)² = 3.0.
#[test]
fn a_long_bar_passes_across_and_fails_along() {
    let bar = Node {
        id: "bar".into(),
        body: NodeBody::Part {
            part: "bar".into(),
            weight: 1.0,
        },
    };
    let size = [0.5, 0.02, 0.02];
    let couplings = vec![surface("bar", 0.5 * 0.08, given(10.0), 0.0)];
    let state = solve(&device(
        vec![bar.clone()],
        couplings.clone(),
        1.0,
        Some((167.0, size)),
    ));
    assert_close(state.checks[0].along, 2.994, 1e-3);
    assert_close(state.checks[0].across, 10.0 * 0.02 / 167.0, 1e-12);
    assert_eq!(state.warnings.len(), 1, "{:?}", state.warnings);

    // The same bar of plastic fails both.
    let state = solve(&device(vec![bar], couplings, 1.0, Some((0.2, size))));
    let [Warning::ThickNode { biot, .. }, Warning::LongNode { .. }] = &state.warnings[..] else {
        panic!("{:?}", state.warnings)
    };
    assert_close(*biot, 1.0, 1e-12);
}

/// A bar of 0.5 × 0.02 × 0.02 m, k = 167, h = 10, with (m L)² = 2.994 for its whole length.
fn along(nodes: &[(&str, f64)], inside: Vec<Coupling>) -> Vec<f64> {
    let total: f64 = nodes.iter().map(|(_, weight)| weight).sum();
    let mut couplings = inside;
    for (id, weight) in nodes {
        let area = 0.5 * 0.08 * weight / total;
        couplings.push(surface(id, area, given(10.0), 0.0));
    }
    let nodes = nodes
        .iter()
        .map(|&(id, weight)| Node {
            id: id.into(),
            body: NodeBody::Part {
                part: "bar".into(),
                weight,
            },
        })
        .collect();
    let bar = Some((167.0, [0.5, 0.02, 0.02]));
    let state = solve(&device(nodes, couplings, 1.0, bar));
    state.checks.iter().map(|check| check.along).collect()
}

/// Front and back nodes divide the bar for bending. Each is still as long as the bar.
#[test]
fn a_division_across_does_not_hide_the_length() {
    let whole = 10.0 * 0.08 * 0.25 / (167.0 * 4e-4);
    let across = |a, b, length| conduction(a, b, 0.01, length * 0.02);
    for found in along(
        &[("back", 1.0), ("front", 1.0)],
        vec![across("back", "front", 0.5)],
    ) {
        assert_close(found, whole, 1e-12);
    }
    // Divided into two halves as well: each is a quarter of the whole by its square.
    let nodes = [("lb", 1.0), ("lf", 1.0), ("rb", 1.0), ("rf", 1.0)];
    let couplings = vec![
        across("lb", "lf", 0.25),
        across("rb", "rf", 0.25),
        conduction("lb", "rb", 0.25, 2e-4),
        conduction("lf", "rf", 0.25, 2e-4),
    ];
    for found in along(&nodes, couplings) {
        assert_close(found, whole / 4.0, 1e-12);
    }
}

#[test]
fn unequal_nodes_are_measured_by_their_own_length() {
    let whole = 10.0 * 0.08 * 0.25 / (167.0 * 4e-4);
    let couplings = vec![conduction("long", "short", 0.25, 4e-4)];
    let found = along(&[("long", 98.0), ("short", 2.0)], couplings);
    assert_close(found[0], whole * 0.98 * 0.98, 1e-12);
    assert_close(found[1], whole * 0.02 * 0.02, 1e-12);
    // Nodes without conduction between them cannot be placed; the length of the part is the safe guess.
    for found in along(&[("a", 1.0), ("b", 1.0)], vec![]) {
        assert_close(found, 2.0 * whole / 2.0, 1e-12);
    }
}

/// Radiation alone: `T⁴ = T_a⁴ + P / (ε σ A)`.
#[test]
fn a_body_that_only_radiates() {
    let area = 0.01;
    for power in [-2.0, 0.5, 5.0, 200.0] {
        // The smallest film coefficient that a manifest accepts.
        let couplings = vec![surface("body", area, given(1e-30), 0.8)];
        let state = solve(&device(vec![lump("body")], couplings, power, None));
        let expected = (AMBIENT.powi(4) + power / (0.8 * 5.670_374_419e-8 * area)).powf(0.25);
        assert_close(state.temperatures[0], expected, 1e-13);
    }
}

/// A closed camera box of 60.3 × 29 × 29 mm with natural convection and radiation. The temperatures come
/// from a separate bisection with the same formulas, so this tests the solver and not the formulas. The
/// tolerance is that of the printed digits.
#[test]
fn a_camera_box_in_still_air() {
    for (power, emissivity, rise) in [
        (1.0, 0.9, 9.716),
        (2.5, 0.9, 21.475),
        (4.0, 0.9, 31.959),
        (2.5, 0.05, 33.392),
    ] {
        let film = Film::Natural {
            height: 0.029,
            factor: exact(1.0),
        };
        let couplings = vec![surface("box", 8.6768e-3, film, emissivity)];
        let state = solve(&device(vec![lump("box")], couplings, power, None));
        assert_close(state.temperatures[0] - AMBIENT, rise, 1e-4);
    }
}

/// Evidence P: the camera of Zhou, Zhu et al. (2020), Eq. 3 with Table 1, conductances per watt. The first
/// check is against the solution of the printed equations, the second against the plateaus read from
/// Fig. 7, for which 0.6 K cover the reading and the authors' own residuals. The authors fitted the
/// coefficients to the same camera, so agreement says nothing about a prediction from geometry, and with a
/// rise below 1 K the lens is hardly tested.
#[test]
fn a_published_camera() {
    let nodes = ["board", "case", "mount", "lens"].map(lump).to_vec();
    let couplings = vec![
        conductance("board", "case", 0.21),
        conductance("case", "ambient", 0.03),
        conductance("case", "mount", 0.09),
        conductance("mount", "ambient", 0.06),
        conductance("mount", "lens", 0.03),
        conductance("lens", "ambient", 0.21),
    ];
    let rises = rises(&solve(&device(nodes, couplings, 1.0, None)));
    for (rise, expected) in rises.iter().zip([18.268, 13.506, 6.897, 0.862]) {
        assert_close(*rise, expected, 6e-4);
    }
    for plateau in [[13.7, 7.2, 0.9], [13.6, 7.1, 0.8]] {
        for (rise, measured) in rises[1..].iter().zip(plateau) {
            assert!((rise - measured).abs() < 0.6, "{rise} against {measured}");
        }
    }
}

fn example() -> Device {
    Device::from_json(include_str!("../../../examples/stereo-rig.json")).expect("it is valid")
}

/// What the sources release arrives in the surroundings, and nothing stays in a node.
#[test]
fn heat_is_balanced() {
    let device = example();
    let network = ThermalNetwork::new(&device);
    let thermal = &device.manifest().thermal;
    for (ambient, powers) in [
        (296.15, vec![5.0, 2.5, 2.5]),
        (250.0, vec![0.0, 0.0, 30.0]),
        (320.0, vec![-4.0, 2.5, 0.0]),
    ] {
        let state = network
            .steady(&Loads {
                ambient_temperature: ambient,
                source_powers: powers.clone(),
            })
            .unwrap();
        let mut balance = vec![0.0; thermal.nodes.len() + 1];
        let position = |id: &str| {
            let node = thermal.nodes.iter().position(|node| node.id == id);
            node.unwrap_or(thermal.nodes.len())
        };
        for (source, power) in thermal.sources.iter().zip(&powers) {
            balance[position(&source.node)] += power;
        }
        for (coupling, flow) in thermal.couplings.iter().zip(&state.heat_flows) {
            let (a, b) = coupling.ends();
            balance[position(a)] -= flow;
            balance[position(b)] += flow;
        }
        let to_ambient = balance.pop().unwrap();
        // Rounding of temperature differences times the best conductance of about 100 W/K.
        assert!(
            (to_ambient - powers.iter().sum::<f64>()).abs() < 1e-10,
            "{to_ambient}"
        );
        assert!(balance.iter().all(|left| left.abs() < 1e-10), "{balance:?}");
    }
}

/// Without sources everything has the ambient temperature, exactly.
#[test]
fn no_load_no_rise() {
    let device = example();
    let loads = Loads {
        ambient_temperature: 310.0,
        source_powers: vec![0.0; 3],
    };
    let state = ThermalNetwork::new(&device).steady(&loads).unwrap();
    assert!(state.temperatures.iter().all(|&t| t == 310.0));
}

/// Conductances six decades apart leave ten digits. Nine decades would leave noise, which is refused.
#[test]
fn very_different_conductances() {
    let pair = |good: f64, bad: f64| {
        let couplings = vec![
            conductance("a", "b", good),
            conductance("b", "ambient", bad),
        ];
        let device = device(vec![lump("a"), lump("b")], couplings, 100.0 * bad, None);
        ThermalNetwork::new(&device).steady(&Loads::reference(&device))
    };
    let state = pair(1e4, 1e-2).unwrap();
    assert_close(state.temperatures[1] - AMBIENT, 100.0, 1e-10);
    let error = pair(1e8, 1e-2).unwrap_err();
    let node = "b".to_owned();
    assert_eq!(error, ThermalError::TooDifferentConductances { node });

    // Two nodes that hang on the rest by next to nothing. Without the check they stay at ambient
    // temperature instead of 100 K above it.
    let couplings = vec![
        conductance("hot", "ambient", 1.0),
        conductance("hot", "b", 7.45e-16),
        conductance("b", "c", 4.25e8),
    ];
    let device = device(
        vec![lump("hot"), lump("b"), lump("c")],
        couplings,
        100.0,
        None,
    );
    let result = ThermalNetwork::new(&device).steady(&Loads::reference(&device));
    assert!(
        matches!(result, Err(ThermalError::TooDifferentConductances { .. })),
        "{result:?}"
    );
}

/// Twice the factor on the film is the same as twice the area, if nothing radiates.
#[test]
fn the_film_factor_scales_the_coefficient() {
    let rise = |area: f64, factor: f64| {
        let film = Film::Natural {
            height: 0.05,
            factor: exact(factor),
        };
        let couplings = vec![surface("body", area, film, 0.0)];
        solve(&device(vec![lump("body")], couplings, 1.0, None)).temperatures[0] - AMBIENT
    };
    assert_close(rise(0.01, 2.0), rise(0.02, 1.0), 1e-12);
    assert!(rise(0.01, 2.0) < 0.7 * rise(0.01, 1.0));
}

#[test]
fn sources_in_one_node_add_up() {
    let couplings = vec![conductance("a", "ambient", 0.5)];
    let mut manifest = device(vec![lump("a")], couplings, 1.0, None).into_manifest();
    let mut second = manifest.thermal.sources[0].clone();
    second.id = "second".into();
    second.reference_power = exact(2.0);
    manifest.thermal.sources.push(second);
    let state = solve(&Device::new(manifest).unwrap());
    assert_close(state.temperatures[0] - AMBIENT, 6.0, 1e-12);
}

#[test]
fn wrong_loads_are_errors() {
    let device = example();
    let network = ThermalNetwork::new(&device);
    let with = |change: fn(&mut Loads)| {
        let mut loads = Loads::reference(&device);
        change(&mut loads);
        network.steady(&loads).unwrap_err()
    };
    assert_eq!(
        with(|loads| loads.source_powers.truncate(1)),
        ThermalError::WrongNumberOfPowers {
            found: 1,
            expected: 3
        }
    );
    assert_eq!(
        with(|loads| loads.source_powers[1] = f64::INFINITY),
        ThermalError::InvalidPower {
            source_id: "camera_left".into(),
            value: f64::INFINITY
        }
    );
    assert_eq!(
        with(|loads| loads.ambient_temperature = 23.0),
        ThermalError::InvalidAmbient { value: 23.0 }
    );
    assert!(matches!(
        with(|loads| loads.ambient_temperature = f64::NAN),
        ThermalError::InvalidAmbient { .. }
    ));
}

/// At absolute zero, the example can take in only a limited amount of heat.
#[test]
fn a_cooler_that_takes_too_much_has_no_steady_state() {
    let device = example();
    let mut loads = Loads::reference(&device);
    loads.source_powers[0] = -1000.0;
    let error = ThermalNetwork::new(&device).steady(&loads).unwrap_err();
    assert!(
        matches!(error, ThermalError::NoSteadyState { .. }),
        "{error}"
    );
}

#[test]
fn values_outside_their_temperatures_are_reported() {
    let mut warm = exact(0.5);
    warm.valid = Some([280.0, 300.0]);
    let couplings = vec![
        Coupling::Conductance {
            id: "pad".into(),
            a: "chip".into(),
            b: "sink".into(),
            conductance: warm,
        },
        conductance("sink", "ambient", 1.0),
    ];
    let nodes = || vec![lump("chip"), lump("sink")];
    // Rises of 6 and 2 K: only the chip leaves the range.
    let state = solve(&device(nodes(), couplings.clone(), 2.0, None));
    let [
        Warning::OutsideValidity {
            coupling,
            quantity: "conductance",
            temperature,
            valid: [280.0, 300.0],
        },
    ] = &state.warnings[..]
    else {
        panic!("{:?}", state.warnings)
    };
    assert_eq!(coupling, "pad");
    assert_close(*temperature, AMBIENT + 6.0, 1e-12);
    assert!(
        solve(&device(nodes(), couplings, 1.0, None))
            .warnings
            .is_empty()
    );
}

#[test]
fn turbulent_and_hot_air_are_reported() {
    let wall = |height| {
        let film = Film::Natural {
            height,
            factor: exact(1.0),
        };
        let couplings = vec![surface("wall", height, film, 0.9)];
        solve(&device(vec![lump("wall")], couplings, 200.0 * height, None)).warnings
    };
    assert!(wall(0.3).is_empty());
    // The data on air end long before the solver does.
    let film = Film::Natural {
        height: 0.03,
        factor: exact(1.0),
    };
    let couplings = vec![surface("wall", 0.01, film, 0.9)];
    let warnings = solve(&device(vec![lump("wall")], couplings, 100.0, None)).warnings;
    assert!(
        matches!(warnings[..], [Warning::UnusualAir { temperature, .. }] if temperature > 400.0),
        "{warnings:?}"
    );
    assert!(matches!(wall(2.0)[..], [Warning::TurbulentAir { .. }]));
}

#[test]
fn a_part_without_conductivity_is_reported_as_not_checked() {
    let mut manifest = example().into_manifest();
    let mut unknown = manifest.materials[0].clone();
    unknown.id = "unknown".into();
    unknown.conductivity = None;
    manifest.materials.push(unknown);
    manifest.parts[1].material = "unknown".into();
    let state = solve(&Device::new(manifest).unwrap());
    let expected = Warning::NotChecked {
        node: "camera_left".into(),
        material: "unknown".into(),
    };
    assert!(state.warnings.contains(&expected), "{:?}", state.warnings);
}

/// The table in the book's chapter on heat transfer. Not evidence: the numbers come from this code.
#[test]
fn the_example_as_printed_in_the_book() {
    let state = solve(&example());
    let printed = [16.2, 16.2, 13.9, 13.9, 17.9, 16.1, 17.3];
    for (rise, printed) in rises(&state).iter().zip(printed) {
        assert!((rise - printed).abs() <= 0.05, "{rise} against {printed}");
    }
    let long: Vec<&str> = state
        .warnings
        .iter()
        .map(|warning| match warning {
            Warning::LongNode { node, .. } => node.as_str(),
            other => panic!("{other}"),
        })
        .collect();
    let bar = [
        "bar_left_back",
        "bar_left_front",
        "bar_right_back",
        "bar_right_front",
    ];
    assert_eq!(long, bar);
}
