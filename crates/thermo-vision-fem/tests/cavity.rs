//! Cavities, against closed forms, solutions of the same equations by other methods, and the network.

mod common;

use common::row::*;
use common::*;
use serde_json::json;
use thermo_vision_fem::{FemError, MeshMap, MeshedDevice, MeshedModel, Place};
use thermo_vision_graph::{LinearModel, LoadPoint, Loads, ThermalNetwork, Warning};

/// What the second list has more than the first, printed.
fn deviations(expected: &[f64], found: &[f64]) -> Vec<f64> {
    assert_eq!(expected.len(), found.len());
    let pairs = expected.iter().zip(found);
    let off: Vec<f64> = pairs.map(|(expected, found)| found - expected).collect();
    let text: Vec<String> = off.iter().map(|off| format!("{off:+.1e}")).collect();
    println!("  off by {}", text.join(" "));
    off
}

fn largest(off: &[f64]) -> f64 {
    off.iter().fold(0.0, |largest, off| largest.max(off.abs()))
}

fn loads(ambient_temperature: f64, source_powers: &[f64]) -> Loads {
    Loads {
        ambient_temperature,
        source_powers: source_powers.to_vec(),
    }
}

/// Evidence A: a heated plate that only faces a cavity, and a plate that passes the heat on to the room. Two films in a row and the radiation between
/// two large grey plates: `P = A (h / 2 (T₁ − T₂) + σ (T₁⁴ − T₂⁴) / (1/ε₁ + 1/ε₂ − 1))`, and `P = A h_out (T₂ − T_room)`.
#[test]
fn two_plates() {
    let (inner, outer) = (4.0, 30.0);
    for emissivities in [[0.9, 0.3], [1.0, 1.0], [0.9, 0.0]] {
        let [e1, e2] = emissivities;
        let bodies = [
            body(0.03, 0.2, vec![skin("top", Some("gap"), given(inner), e1)]),
            body(
                0.03,
                0.0,
                vec![
                    skin("top", Some("gap"), given(inner), e2),
                    skin("bottom", None, given(outer), 0.0),
                ],
            ),
        ];
        let (device, map, mesh) = row(&bodies, &[("gap", 1e-6)], [2, 1]);
        let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
        let model = MeshedModel::new(&meshed, "rig").unwrap();
        let area = 0.03 * WIDTH;
        for (room, power) in [
            (ROOM, 0.2),
            (ROOM + 20.0, 1.0),
            (ROOM, 0.0),
            (ROOM, if e2 > 0.0 { 20.0 } else { 0.1 }),
        ] {
            let cold = room + power / (outer * area);
            let exchange = if e2 == 0.0 {
                0.0
            } else {
                SIGMA / (1.0 / e1 + 1.0 / e2 - 1.0)
            };
            let (mut low, mut high) = (cold, cold + 1e4);
            for _ in 0..200 {
                let middle = 0.5 * (low + high);
                let flow = area
                    * (0.5 * inner * (middle - cold) + exchange * (middle.powi(4) - cold.powi(4)));
                if flow < power {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            let expected = [low, cold, 0.5 * (low + cold)];
            let found = model.full(&loads(room, &[power, 0.0])).unwrap().prediction;
            let off = deviations(&expected, &found.temperatures);
            println!("{emissivities:?}, {power} W: {expected:.3?} K");
            // A plate of 10⁶ W/(m K) has a step of `P d / (2 k A)`, 3e-6 K/W, across it, and beside a film of 4 W/(m² K) rounding costs some 1e-6 K.
            let allowed = 1e-5 * (1.0 + power);
            assert!(largest(&off) < allowed);
        }
    }
}

/// Bodies of one temperature are what the network describes, with the same laws for air and radiation. Here they conduct so well that the largest
/// difference inside of one is below 1e-5 K. The network has its own equations and its own solver; only the exchange areas have the same origin.
#[test]
fn bodies_as_in_the_network() {
    let bodies = many_walls(ONE_TEMPERATURE);
    let (device, map, mesh) = row(&bodies, &BOTH, [2, 1]);
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let network = ThermalNetwork::new(&device);
    for (room, powers) in [
        (ROOM, [0.3, 0.0, 0.05, 0.0, 0.1]),
        (ROOM + 30.0, [2.0, 0.0, 0.0, 0.5, 0.0]),
        (ROOM - 20.0, [0.0, 0.2, -0.1, 0.0, 0.0]),
        (ROOM, [0.0; 5]),
    ] {
        let loads = loads(room, &powers);
        let expected = network.steady(&loads).unwrap();
        let found = model.full(&loads).unwrap().prediction;
        println!("{room} K, {powers:?}: {:.2?}", expected.temperatures);
        let off = deviations(&expected.temperatures, &found.temperatures);
        assert!(largest(&off) < 2e-5);
    }
    let linear = LinearModel::new(&device, "rig", &[]).unwrap();
    let (found, expected) = (model.response(), linear.response());
    assert_eq!(found.node_ids, expected.node_ids);
    for (load, id) in found.load_ids.iter().enumerate() {
        println!(
            "response to {id}: {:.3?}",
            expected.steady.temperatures.column(load).as_slice()
        );
        let [expected, found] =
            [expected, found].map(|all| all.steady.temperatures.column(load).into_owned());
        let off = deviations(expected.as_slice(), found.as_slice());
        assert!(largest(&off) < 1e-6 * expected.amax());
    }
}

fn on(surface: &str) -> Place {
    serde_json::from_value(on_surface(surface)).expect("this is the format of a place")
}

/// Evidence A, an independent solution of the same equations: a strip with a heater at one end, above a cold plate. Its temperature falls along it, so each place radiates more or less than the
/// mean, and gives more or less to the air. In the strip, `k d T″ = h (T − T_air) + ε₁ (σ T⁴ − H)`, which finite differences solve here, with `H`,
/// the air and the cold plate from their own balances.
#[test]
fn a_strip_with_a_warm_end() {
    const CELLS: usize = 800;
    let (length, conductivity, film, outer, power) = (0.1, 20.0, 5.0, 40.0, 1.5);
    let (e1, e2) = (0.9, 0.4);
    let bodies = [
        Body {
            length,
            conductivity,
            power,
            skins: vec![skin("top", Some("gap"), given(film), e1)],
        },
        body(
            length,
            0.0,
            vec![
                skin("top", Some("gap"), given(film), e2),
                skin("bottom", None, given(outer), 0.0),
            ],
        ),
    ];
    let area = length * WIDTH;
    let step = length / CELLS as f64;
    let along = conductivity * THICKNESS / (step * step);
    let cold = ROOM + power / (outer * area);
    // Values in the middles of the cells. The heat enters at the first one.
    let mut strip = vec![cold + 20.0; CELLS];
    let weight = |_| 1.0 / CELLS as f64;
    let (mut air, mut arriving) = (cold, SIGMA * cold.powi(4));
    for round in 0.. {
        assert!(round < 20_000, "the finite differences do not settle");
        // One step of Newton's method for the strip, by elimination in both directions.
        let (mut above, mut right) = (vec![0.0; CELLS], vec![0.0; CELLS]);
        for i in 0..CELLS {
            let t = strip[i];
            let neighbours = if i == 0 || i == CELLS - 1 { 1.0 } else { 2.0 };
            let slope = film + 4.0 * e1 * SIGMA * t.powi(3);
            let mut heat = film * air + e1 * (arriving + 3.0 * SIGMA * t.powi(4));
            if i == 0 {
                heat += power / (WIDTH * step);
            }
            let (before, from) = if i == 0 {
                (0.0, 0.0)
            } else {
                (above[i - 1], right[i - 1])
            };
            let pivot = neighbours * along + slope - along * before;
            above[i] = if i == CELLS - 1 { 0.0 } else { along / pivot };
            right[i] = (heat + along * from) / pivot;
        }
        let mut next = right;
        for i in (0..CELLS - 1).rev() {
            next[i] += above[i] * next[i + 1];
        }
        let change = largest(
            &next
                .iter()
                .zip(&strip)
                .map(|(a, b)| a - b)
                .collect::<Vec<_>>(),
        );
        strip = next;
        let mean: f64 = strip.iter().enumerate().map(|(i, t)| weight(i) * t).sum();
        let fourth: f64 = strip
            .iter()
            .enumerate()
            .map(|(i, t)| weight(i) * t.powi(4))
            .sum();
        air = 0.5 * (mean + cold);
        let given = SIGMA * (fourth - cold.powi(4)) / (1.0 / e1 + 1.0 / e2 - 1.0);
        arriving = SIGMA * fourth - given / e1;
        if change < 1e-11 {
            break;
        }
    }
    let mean = strip.iter().sum::<f64>() / CELLS as f64;
    // Half a cell outwards, with the known gradient at the warm end and none at the other one.
    let warm = strip[0] + power / (WIDTH * THICKNESS * conductivity) * 0.5 * step;
    // Across its thickness, the strip is colder at the surface than in the mean by this at most.
    let leaving = film * (warm - air) + e1 * (SIGMA * warm.powi(4) - arriving);
    let across = leaving * THICKNESS / (3.0 * conductivity);
    let expected = [warm, mean, cold, air];
    println!(
        "{expected:.3?} K, {across:.3} K across the strip, {:.1} K at its cold end",
        strip[CELLS - 1]
    );

    for cells in [[5, 1], [10, 2]] {
        let (device, map, mesh) = row(&bodies, &[("gap", 1e-5)], cells);
        let temperatures = |place: &str| {
            let mut map = map.clone();
            map.sources[0].place = on("end");
            map.nodes[0].place = on(place);
            let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
            let model = MeshedModel::new(&meshed, "rig").unwrap();
            let state = model.full(&loads(ROOM, &[power, 0.0])).unwrap();
            state.prediction.temperatures
        };
        let mut found = vec![temperatures("end")[0]];
        found.extend(temperatures("top0"));
        let off = deviations(&expected, &found);
        assert!((0.0..across).contains(&off[0]));
        // All heat leaves through the surface, whose mean temperature therefore hardly feels the thickness.
        assert!(largest(&off[1..]) < 1e-2 * across);
    }
}

/// Every watt arrives in the room, here through films with a given coefficient only, whose heat follows from the mean temperature of their surfaces.
/// Inside, the temperature varies by kelvins along the surfaces of the cavities, so a mean of `T⁴` from other points than those of the solver would
/// show.
#[test]
fn all_heat_reaches_the_room() {
    let mut bodies = many_walls(0.5);
    for (body, outer) in [(1, 12.0), (2, 25.0), (3, 20.0)] {
        for skin in bodies[body]
            .skins
            .iter_mut()
            .filter(|skin| skin.to.is_none())
        {
            (skin.film, skin.emissivity) = (given(outer), 0.0);
        }
    }
    let (device, mut map, mesh) = row(&bodies, &BOTH, [3, 1]);
    for (body, surface) in [(1, "top1"), (2, "top2"), (3, "front3")] {
        map.nodes[body].place = on(surface);
    }
    map.sources[0].place = on("end");
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    for powers in [[0.3, 0.0, 0.05, 0.0, 0.1], [3.0, 0.0, 0.0, 0.0, 1.0]] {
        let found = model.full(&loads(ROOM, &powers)).unwrap().prediction;
        let given: f64 = [(1, 12.0, "top"), (2, 25.0, "top"), (3, 20.0, "front")]
            .map(|(body, film, side)| {
                film * area_of(&bodies[body], side) * (found.temperatures[body] - ROOM)
            })
            .iter()
            .sum();
        let heat: f64 = powers.iter().sum();
        println!("{heat} W in, {given} W out, {:.1e} W missing", given - heat);
        assert!((given - heat).abs() < 1e-9 * heat);
    }
}

/// The response is the derivative of the full model, with all that changes in the cavities. Temperatures vary along the bodies and across them. A
/// central difference has an error of its own, which falls with the square of the step.
#[test]
fn the_response_is_the_derivative() {
    let (device, mut map, mesh) = row(&many_walls(0.5), &BOTH, [2, 1]);
    map.sources[0].place = on("end");
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let response = model.response();
    let reference = response.reference_loads.clone();
    for (load, id) in response.load_ids.iter().enumerate() {
        let expected = response.steady.temperatures.column(load).into_owned();
        let errors = [0.02, 0.005].map(|step| {
            // A kelvin of the room, or as much as a watt does.
            let step = step / expected.amax();
            let at = |step: f64| {
                let mut loads = reference.clone();
                if load == 0 {
                    loads.ambient_temperature += step;
                } else {
                    loads.source_powers[load - 1] += step;
                }
                model.full(&loads).unwrap().prediction.temperatures
            };
            let (above, below) = (at(step), at(-step));
            let slopes = above
                .iter()
                .zip(&below)
                .map(|(a, b)| (a - b) / (2.0 * step));
            let off = slopes
                .zip(&expected)
                .map(|(slope, expected)| slope - expected);
            largest(&off.collect::<Vec<_>>()) / expected.amax()
        });
        println!("{id}: {:.1} K per unit, {errors:?}", expected.amax());
        assert!(errors[1] < 1e-6);
        // A step four times as small has a sixteenth of the error, until rounding of 1e-9 K in the two states shows.
        assert!(
            errors[1] < errors[0] / 10.0 || errors[1] < 2e-8,
            "{errors:?}"
        );
    }
}

/// The film of a wall sees the air of its cavity, which the warnings are about.
#[test]
fn doubtful_air() {
    let mut bodies = many_walls(ONE_TEMPERATURE);
    bodies[0].power = 3.0;
    let (device, map, mesh) = row(&bodies, &BOTH, [1, 1]);
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let unusual = |warnings: &[Warning]| -> Vec<(String, f64)> {
        let found = warnings.iter().filter_map(|warning| match warning {
            Warning::UnusualAir {
                coupling,
                temperature,
            } => Some((coupling.clone(), *temperature)),
            _ => None,
        });
        found.collect()
    };
    let expected = ThermalNetwork::new(&device)
        .steady(&Loads::reference(&device))
        .unwrap();
    let expected = unusual(&Warning::worst(expected.warnings));
    assert!(expected.len() >= 2);
    let constant = [LoadPoint {
        time: 0.0,
        loads: Loads::reference(&device),
    }];
    let over_time = model.full_over_time(&constant, &[10.0]).unwrap().warnings;
    // The air is not in the mesh, but the heat that it stores is counted.
    let missing = |warning: &Warning| matches!(warning, Warning::HeatNotInMesh { .. });
    assert!(!over_time.iter().any(missing));
    for found in [&model.response().warnings, &over_time] {
        let found = unusual(found);
        println!("{found:?}");
        assert_eq!(found.len(), expected.len());
        for (found, expected) in found.iter().zip(&expected) {
            assert_eq!(found.0, expected.0);
            assert!((found.1 - expected.1).abs() < 1e-3);
        }
    }
}

/// A cavity with a wall that is not in the mesh has no balance. Without any wall in the mesh, it is left out like them.
#[test]
fn walls_that_are_not_in_the_mesh() {
    let (device, mut map, mesh) = row(&many_walls(ONE_TEMPERATURE), &BOTH, [1, 1]);
    let leave_out = |map: &mut MeshMap, id: &str| {
        map.couplings.retain(|entry| entry.coupling != id);
        map.left_out.couplings.push(id.into());
    };
    leave_out(&mut map, "top3");
    let error = MeshedDevice::new(&device, &map, &mesh).unwrap_err();
    assert_eq!(
        error,
        FemError::CavityWallLeftOut {
            cavity: "back_room".into(),
            coupling: "top3".into()
        }
    );
    leave_out(&mut map, "top4");
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    // Nothing takes the heat of the body behind it now.
    let error = MeshedModel::new(&meshed, "rig").map(|_| ()).unwrap_err();
    println!("{error}");
    assert!(matches!(error, FemError::Conduction(_)));
}

/// The place of a cavity follows from its surfaces.
#[test]
fn a_map_that_names_a_cavity() {
    let (device, mut map, mesh) = row(&many_walls(ONE_TEMPERATURE), &BOTH, [1, 1]);
    map.left_out.nodes.push("box".into());
    let error = MeshedDevice::new(&device, &map, &mesh).unwrap_err();
    assert_eq!(
        error.to_string(),
        "left_out.nodes[0]: the node `box` is a cavity; its place follows from its surfaces, so a mesh map does not name it"
    );
}

/// Two plates with a cavity between them, and no way from there to the room.
#[test]
fn heat_that_cannot_leave_a_cavity() {
    let plate = |power| {
        body(
            0.03,
            power,
            vec![skin("top", Some("gap"), natural(1.0), 0.9)],
        )
    };
    let mut outer = plate(0.0);
    outer.skins.push(skin("bottom", None, given(1.0), 0.0));
    let (device, mut map, mesh) = row(&[plate(0.1), outer], &[("gap", 1e-6)], [1, 1]);
    map.couplings.retain(|entry| entry.coupling != "bottom1");
    map.left_out.couplings.push("bottom1".into());
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let error = MeshedModel::new(&meshed, "rig").map(|_| ()).unwrap_err();
    assert_eq!(
        error,
        FemError::CavityNotCooled {
            cavity: "gap".into()
        }
    );
}

/// A housing of two bare metal plates with a warm board and one that only gets heat from the others, all with natural convection. Nearly all
/// heat goes through the air, whose films have their least coefficient without a difference of temperature. So the first step of Newton's method
/// goes much too far, above all with surfaces that do not radiate. The network solves the same equations in its own way.
#[test]
fn a_housing_of_bare_metal() {
    let wall = |height: f64| json!({ "kind": "natural", "height": height, "factor": exact(1.0) });
    for emissivity in [0.0, 0.03, 0.08] {
        let plate = |length, height| {
            let inside = skin("top", Some("box"), wall(height), emissivity);
            body(
                length,
                0.0,
                vec![inside, skin("bottom", None, wall(height), 0.1)],
            )
        };
        let board = |length, height, power| {
            let sides = ["top", "bottom"];
            let sides = sides.map(|side| skin(side, Some("box"), wall(height), emissivity));
            body(length, power, sides.to_vec())
        };
        for reference in [0.0, 0.3] {
            let bodies = [
                plate(0.3, 0.2),
                plate(0.1, 0.05),
                board(0.15, 0.1, reference),
                board(0.08, 0.05, 0.0),
            ];
            let (device, map, mesh) = row(&bodies, &[("box", 2e-4)], [2, 1]);
            let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
            let model = MeshedModel::new(&meshed, "rig").unwrap();
            let network = ThermalNetwork::new(&device);
            for power in [0.1, 0.5, 1.5, 3.0] {
                let loads = loads(ROOM, &[0.0, 0.0, power, 0.0]);
                let expected = network.steady(&loads).unwrap().temperatures;
                let found = model.full(&loads).unwrap().prediction.temperatures;
                println!("emissivity {emissivity}, {power} W: {expected:.2?}");
                assert!(largest(&deviations(&expected, &found)) < 1e-4);
                if emissivity == 0.0 {
                    // No radiation reaches the last board, and it gives no heat. So it has the temperature of the air.
                    assert!((found[3] - found[4]).abs() < 1e-5);
                }
            }
        }
    }
}

/// Evidence A: if hardly any heat can leave, tiny powers make large differences, and everything nearly agrees long before they are found. The outer
/// plate is `P / (h A)` warmer than the room, whatever happens in the cavity. Where rounding prevents this, there must be an error.
#[test]
fn a_housing_that_keeps_its_heat() {
    let area = 0.1 * WIDTH;
    let wall = || json!({ "kind": "natural", "height": 0.1, "factor": exact(1.0) });
    let mut refused = 0;
    for (film, conductivity) in [(given(5.0), 160.0), (wall(), 160.0), (given(5.0), 20.0)] {
        for outer in [3e-3, 3e-4, 1e-4, 3e-5, 1e-5] {
            let bodies = [
                body(0.1, 0.0, vec![skin("top", Some("gap"), film.clone(), 0.9)]),
                body(
                    0.1,
                    0.0,
                    vec![
                        skin("top", Some("gap"), film.clone(), 0.9),
                        skin("bottom", None, given(outer), 0.0),
                    ],
                ),
            ]
            .map(|body| Body {
                conductivity,
                ..body
            });
            let (device, map, mesh) = row(&bodies, &[("gap", 1e-5)], [2, 1]);
            let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
            let model = MeshedModel::new(&meshed, "rig").unwrap();
            for rise in [0.1, 1.0, 20.0] {
                let found = model.full(&loads(ROOM, &[rise * outer * area, 0.0]));
                let off = found.map(|full| full.prediction.temperatures[1] - ROOM - rise);
                println!("{conductivity} W/(m K), {outer:e} W/(m² K), {rise} K: {off:?}");
                match off {
                    Ok(off) => assert!(off.abs() < 1e-3_f64.max(1e-3 * rise)),
                    Err(FemError::DoesNotSettle { .. }) => refused += 1,
                    Err(other) => panic!("{other}"),
                }
            }
        }
    }
    println!("{refused} refused");
    assert!(refused < 10);
}

/// Housings with random sizes, finishes and conductivities. Two or three walls give their heat to the room, a warm board and another one hang inside.
/// For each, there are temperatures that agree with everything, and the library must find them from any reference state. That they are right is for
/// the other tests to show.
#[test]
fn random_housings() {
    const HOUSINGS: usize = 60;
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut random = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1_u64 << 53) as f64
    };
    let mut hottest = 0.0_f64;
    for housing in 0..HOUSINGS {
        let conductivity = 0.2 * 800.0_f64.powf(random());
        let walls = if random() < 0.5 { 2 } else { 3 };
        let mut inside = 0.0;
        let mut bodies = vec![];
        for number in 0..walls + 2 {
            let length = 0.04 + 0.2 * random();
            let film = json!({ "kind": "natural", "height": 0.03 + 0.15 * random(), "factor": exact(1.0) });
            let mut finish = || match (4.0 * random()) as usize {
                0 => 0.0,
                1 => 1.0,
                2 => 0.02 + 0.08 * random(),
                _ => random(),
            };
            let (facing, other) = (finish(), finish());
            let is_wall = number < walls;
            let bottom = if is_wall { None } else { Some("box") };
            let skins = vec![
                skin("top", Some("box"), film.clone(), facing),
                skin("bottom", bottom, film, other),
            ];
            inside += length * WIDTH * if is_wall { 1.0 } else { 2.0 };
            bodies.push(Body {
                length,
                conductivity,
                power: 0.0,
                skins,
            });
        }
        let flux = 20.0 * 15.0_f64.powf(random());
        let mut powers = vec![0.0; walls + 2];
        powers[walls] = flux * 2.0 * bodies[walls].length * WIDTH;
        // The reference state is without power, or with half of it.
        bodies[walls].power = if random() < 0.5 {
            0.0
        } else {
            0.5 * powers[walls]
        };
        // A third of the largest possible volume, that of a sphere.
        let volume = inside.powf(1.5) / (6.0 * std::f64::consts::PI.sqrt()) / 3.0;
        let (device, map, mesh) = row(&bodies, &[("box", volume)], [1, 1]);
        let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
        let found =
            MeshedModel::new(&meshed, "rig").and_then(|model| model.full(&loads(ROOM, &powers)));
        let found = found.unwrap_or_else(|error| panic!("housing {housing}: {error}; {bodies:?}"));
        let temperatures = found.prediction.temperatures;
        assert!(temperatures.iter().all(|t| *t > ROOM - 1e-6));
        hottest = temperatures.into_iter().fold(hottest, f64::max);
    }
    println!("{HOUSINGS} housings with up to {hottest:.0} K");
}

/// A wall between two cavities, heated by a board on one side, and behind it a body without any other way for heat. Nothing radiates. So neither
/// the body nor the air behind the wall gets heat, and all three have the same mean temperature there. But the wall has warm and cold places, and the
/// film has a kink at this point.
#[test]
fn a_cavity_without_heat() {
    for conductivity in [0.3, 2.0, 20.0] {
        for reference in [0.0, 0.2] {
            let mut bodies = [
                body(
                    0.1,
                    0.0,
                    vec![
                        skin("top", Some("box"), natural(1.0), 0.0),
                        skin("bottom", None, natural(1.0), 0.0),
                    ],
                ),
                body(
                    0.05,
                    reference,
                    vec![skin("top", Some("box"), natural(1.0), 0.0)],
                ),
                body(
                    0.06,
                    0.0,
                    vec![
                        skin("bottom", Some("box"), natural(1.0), 0.0),
                        skin("top", Some("back_room"), natural(1.0), 0.0),
                        skin("front", None, given(5.0), 0.0),
                    ],
                ),
                body(
                    0.04,
                    0.0,
                    vec![skin("top", Some("back_room"), natural(1.0), 0.0)],
                ),
            ];
            bodies
                .iter_mut()
                .for_each(|body| body.conductivity = conductivity);
            let (device, mut map, mesh) = row(&bodies, &BOTH, [3, 1]);
            map.nodes[2].place = on("top2");
            let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
            let model = MeshedModel::new(&meshed, "rig").unwrap();
            let equal = |t: &[f64]| (t[2] - t[3]).abs().max((t[5] - t[3]).abs());
            for power in [0.1, 0.3, 1.0] {
                let found = model
                    .full(&loads(ROOM, &[0.0, power, 0.0, 0.0]))
                    .unwrap()
                    .prediction
                    .temperatures;
                println!("{found:.3?} K, {:.1e} K apart", equal(&found));
                assert!(equal(&found) < 1e-8);
            }
            // The same for the changes with each load but the heater of this body, with up to 3000 K/W.
            let changes = &model.response().steady.temperatures;
            for change in changes.columns(0, 4).column_iter() {
                assert!(equal(change.into_owned().as_slice()) < 1e-6);
            }
        }
    }
}

/// The smallest part of the heat of a cavity that may reach the room. Two plates of one size: the air gets heat through both films in a row, and
/// the outer film takes it. Evidence A for the temperatures: `P = A h_out (T₂ − T_room)` and `P = A h / 2 (T₁ − T₂)`.
#[test]
fn heat_that_hardly_leaves_a_cavity() {
    const CONDUCTIVITY: f64 = 20.0;
    let inner = 4.0;
    let model_of = |outer: f64, check: &dyn Fn(Result<MeshedModel<'_>, FemError>)| {
        let side = || skin("top", Some("gap"), given(inner), 0.0);
        let mut bodies = [
            body(0.03, 0.0, vec![side()]),
            body(
                0.03,
                0.0,
                vec![side(), skin("bottom", None, given(outer), 0.0)],
            ),
        ];
        bodies
            .iter_mut()
            .for_each(|body| body.conductivity = CONDUCTIVITY);
        let (device, mut map, mesh) = row(&bodies, &[("gap", 1e-6)], [1, 1]);
        map.nodes[0].place = on("top0");
        map.nodes[1].place = on("bottom1");
        let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
        check(MeshedModel::new(&meshed, "rig"));
    };
    for (outer, reaches_the_room) in [(1e-2, true), (5e-6, true), (2.5e-6, false), (1e-8, false)] {
        model_of(outer, &|model| {
            if !reaches_the_room {
                let cavity = "gap".into();
                assert_eq!(
                    model.map(|_| ()).unwrap_err(),
                    FemError::CavityNotCooled { cavity }
                );
                return;
            }
            let rise = 10.0;
            let power = rise * outer * 0.03 * WIDTH;
            let across = rise * outer / (0.5 * inner);
            // The heat also crosses the second plate, whose node is its outer surface.
            let inside = rise * outer * THICKNESS / CONDUCTIVITY;
            let expected = [rise + inside + across, rise, rise + inside + 0.5 * across];
            let expected = expected.map(|rise| ROOM + rise);
            let found = model
                .unwrap()
                .full(&loads(ROOM, &[power, 0.0]))
                .unwrap()
                .prediction;
            // At the limit, the solver rounds 1e-13 of the heat inside of a plate, which is 1e-6 of what leaves.
            assert!(largest(&deviations(&expected, &found.temperatures)) < 1e-5);
        });
    }
}

/// Bodies that do not touch exchange heat through the cavity, but nothing holds them together, so they have no motion.
#[test]
fn bodies_that_do_not_touch() {
    let bodies = [
        body(0.03, 0.1, vec![skin("top", Some("gap"), natural(1.0), 0.9)]),
        body(
            0.03,
            0.0,
            vec![
                skin("top", Some("gap"), natural(1.0), 0.9),
                skin("bottom", None, given(5.0), 0.0),
            ],
        ),
    ];
    let (device, mut map, _) = row(&bodies, &[("gap", 1e-6)], [1, 1]);
    map.couplings.retain(|entry| entry.coupling != "joint1");
    map.left_out.couplings.push("joint1".into());
    let apart = [0.0, 0.03, 0.04, 0.07];
    let second = [0.04, -1.0, -1.0];
    let mesh = mesh(
        [&apart, &[0.0, WIDTH], &[0.0, THICKNESS]],
        &[
            Block("region0", LOW, [0.03, 1.0, 1.0]),
            Block("region1", second, HIGH),
        ],
        &[
            Plane("end", 0, 0.0, LOW, HIGH),
            Plane("top0", 2, THICKNESS, LOW, [0.03, 1.0, 1.0]),
            Plane("top1", 2, THICKNESS, second, HIGH),
            Plane("bottom1", 2, 0.0, second, HIGH),
        ],
    );
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let error = MeshedModel::new(&meshed, "rig").map(|_| ()).unwrap_err();
    println!("{error}");
    assert!(matches!(error, FemError::Elasticity(_)));
}

fn point(time: f64, room: f64, powers: &[f64]) -> LoadPoint {
    LoadPoint {
        time,
        loads: loads(room, powers),
    }
}

/// Bodies of one temperature each, over time, as in the network. This is a cross-check of two parts of the library. The network has its own method in time. Both take the state of the air from the same
/// formulas, and the temperatures of the walls and of the air from different ones. A sudden start, a jump of the room and a slow change of
/// the powers are in it. After a long time the device is in its settled state.
#[test]
fn a_warm_up_as_in_the_network() {
    let (device, map, mesh) = row(&many_walls(ONE_TEMPERATURE), &BOTH, [1, 1]);
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let (off, on, less) = (
        [0.0; 5],
        [0.5, 0.0, 0.05, 0.0, 0.1],
        [0.2, 0.0, 0.05, 0.1, 0.0],
    );
    let history = [
        point(0.0, ROOM, &off),
        point(0.0, ROOM, &on),
        point(1500.0, ROOM, &on),
        point(1500.0, ROOM + 10.0, &on),
        point(3000.0, ROOM, &less),
    ];
    let times = [0.0, 1.0, 10.0, 100.0, 600.0, 1510.0, 2200.0, 4000.0, 1e6];
    let found = model.full_over_time(&history, &times).unwrap();
    let network = LinearModel::new(&device, "rig", &[]).unwrap();
    let expected = network.full_over_time(&history, &times).unwrap();

    // The limit for the difference that a piece of the time may show.
    const LIMIT: f64 = 1e-2;
    let pairs = found.temperatures.iter().zip(&expected.temperatures);
    for (time, (found, expected)) in times.iter().zip(pairs) {
        println!("{time} s: {expected:.2?}");
        assert!(largest(&deviations(expected, found)) < LIMIT);
    }
    let settled = model.full(&loads(ROOM, &less)).unwrap();
    println!("settled: {:.2?}", settled.prediction.temperatures);
    let last = found.temperatures.last().unwrap();
    assert!(largest(&deviations(&settled.prediction.temperatures, last)) < 1e-4);
}

/// A course is judged at all its times, not only at those of the output, and a wall of a cavity by the air in it. Here the heaters are on for a while,
/// and there is no output before all is cold again. The plates around the cavity get much warmer than the room, but not than the air between them. Only
/// the board inside does, so the air is turbulent along this one alone.
#[test]
fn doubtful_air_in_a_course() {
    let high = || json!({ "kind": "natural", "height": 1.0, "factor": exact(1.0) });
    let plate = || {
        let inside = skin("top", Some("box"), high(), 0.9);
        body(
            0.3,
            0.0,
            vec![inside, skin("bottom", None, given(5.0), 0.0)],
        )
    };
    let board = body(0.05, 0.0, vec![skin("top", Some("box"), high(), 0.1)]);
    let (device, map, mesh) = row(&[plate(), plate(), board], &[("box", 1e-4)], [1, 1]);
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let (off, on) = ([0.0; 3], [2.0, 2.0, 0.4]);
    let history = [
        point(0.0, ROOM, &off),
        point(0.0, ROOM, &on),
        point(2000.0, ROOM, &on),
        point(2000.0, ROOM, &off),
    ];
    let turbulent = |warnings: &[Warning]| -> Vec<(String, f64)> {
        let found = warnings.iter().filter_map(|warning| match warning {
            Warning::TurbulentAir { coupling, rayleigh } => Some((coupling.clone(), *rayleigh)),
            _ => None,
        });
        found.collect()
    };
    let hot = model.full_over_time(&history, &[2000.0]).unwrap();
    println!("{:.2?} K when it is hot", hot.temperatures[0]);
    let found = turbulent(&model.full_over_time(&history, &[1e6]).unwrap().warnings);
    let network = LinearModel::new(&device, "rig", &[]).unwrap();
    let expected = turbulent(&network.full_over_time(&history, &[1e6]).unwrap().warnings);
    println!("{found:?}, in the network {expected:?}");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, "top2");
    assert_eq!(expected.len(), 1);
    assert_eq!(found[0].0, expected[0].0);
}
