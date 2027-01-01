//! Cavities: closed forms (evidence A), and the response against the full model.

use thermo_vision_device::{AMBIENT as ROOM, Coupling, Device, Film};
use thermo_vision_graph::{
    CavityWall, LinearModel, LoadPoint, Loads, SteadyState, ThermalNetwork, Warning,
    cavity_emissivities,
};

mod common;
use common::*;

const SIGMA: f64 = 5.670_374_419e-8;

/// The smallest film coefficient that a manifest accepts.
const NO_FILM: f64 = 1e-30;

/// The `x` between the limits where the rising `f` is zero.
fn zero_of(f: impl Fn(f64) -> f64, mut low: f64, mut high: f64) -> f64 {
    for _ in 0..200 {
        let middle = 0.5 * (low + high);
        if f(middle) < 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}

/// A warm and a cold body with a cavity between them. All heat of the warm one crosses it to the cold one, and then 0.5 W/K to
/// the room.
fn pair(power: f64, warm: (f64, Film, f64), cold: (f64, Film, f64)) -> Device {
    let couplings = vec![
        inner("warm", "gap", warm.0, warm.1, warm.2),
        inner("cold", "gap", cold.0, cold.1, cold.2),
        conductance("cold", "ambient", 0.5),
    ];
    let nodes = vec![lump("warm"), lump("cold"), cavity("gap", 1e-4)];
    device(nodes, couplings, power, None)
}

/// `T⁴` of the warm body minus that of the cold one.
fn fourth_powers(state: &SteadyState) -> f64 {
    state.temperatures[0].powi(4) - state.temperatures[1].powi(4)
}

/// Evidence A: two parallel plates of the same area exchange `σ A (T₁⁴ − T₂⁴) / (1/ε₁ + 1/ε₂ − 1)`.
#[test]
fn parallel_plates_radiate() {
    let (area, power) = (0.02, 3.0);
    for (one, other) in [(0.9, 0.9), (0.9, 0.05), (0.3, 1.0), (1.0, 1.0)] {
        let plates = pair(
            power,
            (area, given(NO_FILM), one),
            (area, given(NO_FILM), other),
        );
        let state = solve(&plates);
        assert_close(state.temperatures[1] - AMBIENT, 6.0, 1e-12);
        let expected = power / (SIGMA * area) * (1.0 / one + 1.0 / other - 1.0);
        assert_close(fourth_powers(&state), expected, 1e-11);
    }
}

/// Evidence A: films alone are two conductances in a row. With radiation, the balance of each plate is solved by hand, one after the
/// other: the heat is known, so the cold plate gives the temperature of the cavity and this one that of the warm plate.
#[test]
fn parallel_plates_with_air() {
    let (area, power, film) = (0.02, 3.0, 4.0);
    let plates = |emissivity: f64| {
        pair(
            power,
            (area, given(film), emissivity),
            (area, given(film), emissivity),
        )
    };
    let state = solve(&plates(0.0));
    let [warm, cold, gap] = state.temperatures[..] else {
        panic!()
    };
    assert_close(warm - cold, 2.0 * power / (film * area), 1e-12);
    assert_close(gap - cold, power / (film * area), 1e-12);

    let emissivity = 0.9;
    let state = solve(&plates(emissivity));
    // Half of the resistance 2/ε − 1 on each side of the middle.
    let flux = |t: f64, below: f64| {
        film * (t - below) + SIGMA * (t.powi(4) - below.powi(4)) / (1.0 / emissivity - 0.5)
    };
    let cold = AMBIENT + power / 0.5;
    let gap = zero_of(|t| flux(t, cold) - power / area, cold, 1000.0);
    let warm = zero_of(|t| flux(t, gap) - power / area, gap, 1000.0);
    for (found, expected) in state.temperatures.iter().zip([warm, cold, gap]) {
        assert!((found - expected).abs() < 1e-9, "{found} {expected}");
    }
    // Air and radiation side by side, as if each had its own way: that one temperature stands for both costs the curvature of T⁴, the square
    // of the relative difference of the temperatures, here (22 K / 313 K)² = 0.005, in a part of the heat.
    let beside = 0.5 * film * (warm - cold)
        + SIGMA * (warm.powi(4) - cold.powi(4)) / (2.0 / emissivity - 1.0);
    assert_close(beside, power / area, 1e-3);
}

/// Evidence A: for two walls with equal films, air and radiation have ways of their own, whatever the areas and finishes: `h / (1/A₁ + 1/A₂)`
/// beside the two-surface enclosure.
#[test]
fn air_and_radiation_between_two_walls() {
    let film = 4.0;
    for (warm, cold) in [
        ((0.02, 0.9), (0.1, 0.1)),
        ((0.02, 0.9), (0.02, 0.05)),
        ((0.02, 0.1), (0.1, 0.9)),
    ] {
        let state = solve(&pair(
            1.0,
            (warm.0, given(film), warm.1),
            (cold.0, given(film), cold.1),
        ));
        // The curvature of T⁴, the square of a relative difference of 0.05 at most, in a part of the heat.
        assert_close(
            apart(
                film,
                warm,
                cold,
                [state.temperatures[0], state.temperatures[1]],
            ),
            1.0,
            1e-3,
        );
    }
}

/// Heat between two walls of an area and an emissivity each, if it crosses the air and the radiation separately.
fn apart(film: f64, warm: (f64, f64), cold: (f64, f64), [hot, cool]: [f64; 2]) -> f64 {
    let surface = |(area, emissivity): (f64, f64)| (1.0 / emissivity - 1.0) / area;
    let resistance = surface(warm) + 1.0 / f64::min(warm.0, cold.0) + surface(cold);
    film / (1.0 / warm.0 + 1.0 / cold.0) * (hot - cool)
        + SIGMA * (hot.powi(4) - cool.powi(4)) / resistance
}

/// What one temperature for air and radiation costs with three walls, as printed in the book's chapter on heat transfer: a board in a box,
/// where the board or the box consists of two equal halves. Both halves have the same temperature, so the heat can be compared with that
/// between two walls.
#[test]
fn air_takes_part_of_the_radiation_between_three_walls() {
    let film = 4.0;
    let board = 0.02;
    for (halves_of_box, of_box, own, finish, printed) in [
        (true, 0.1, 0.9, 0.9, 1.00),
        (true, 0.1, 0.1, 0.9, 1.09),
        (true, 0.1, 0.9, 0.1, 1.30),
        (false, 0.1, 0.9, 0.9, 1.05),
        (false, 0.02, 0.9, 0.9, 1.17),
    ] {
        let (boards, walls) = if halves_of_box { (1, 2) } else { (2, 1) };
        let mut couplings = Vec::new();
        let mut names = Vec::new();
        for (kind, count, area, emissivity) in [
            ("board", boards, board, own),
            ("wall", walls, of_box, finish),
        ] {
            for i in 0..count {
                let name = format!("{kind}{i}");
                let area = area / f64::from(count);
                couplings.push(inner(&name, "box", area, given(film), emissivity));
                if kind == "wall" {
                    couplings.push(conductance(&name, "ambient", 0.5));
                } else if i > 0 {
                    // Halves that share the heat of the source.
                    couplings.push(conductance("board0", &name, 1e3));
                }
                names.push(name);
            }
        }
        let nodes = names.iter().map(|name| lump(name));
        let nodes = nodes.chain([cavity("box", 1e-3)]).collect();
        let state = solve(&device(nodes, couplings, 1.0, None));
        let ends = [state.temperatures[0], state.temperatures[boards as usize]];
        let ratio = 1.0 / apart(film, (board, own), (of_box, finish), ends);
        assert!((ratio - printed).abs() < 0.005, "{ratio} {printed}");
    }
}

/// Evidence A: a small body in a large box, `σ A₂ (T₂⁴ − T₁⁴) / (1/ε₂ + A₂/A₁ (1/ε₁ − 1))`. Far smaller than the box, its own emissivity is
/// all that counts.
#[test]
fn a_small_body_in_a_box() {
    for (body, large, own, of_box) in [
        (0.002, 0.1, 0.3, 0.8),
        (0.002, 0.1, 0.9, 0.05),
        (0.01, 0.012, 0.6, 0.6),
        (1e-6, 1.0, 0.7, 0.1),
    ] {
        let power = 200.0 * body;
        let state = solve(&pair(
            power,
            (body, given(NO_FILM), own),
            (large, given(NO_FILM), of_box),
        ));
        let resistance = 1.0 / own + body / large * (1.0 / of_box - 1.0);
        assert_close(
            fourth_powers(&state),
            power / (SIGMA * body) * resistance,
            1e-9,
        );
    }
    // Two bodies that see only the box: with a black one, each radiates as if it were alone. Less than black, as that of a device must be,
    // the box reflects a little to both.
    let (body, of_box) = (0.002, 0.999);
    let couplings = vec![
        inner("warm", "box", body, given(NO_FILM), 0.3),
        inner("other", "box", body, given(NO_FILM), 0.5),
        inner("wall", "box", 0.1, given(NO_FILM), of_box),
        conductance("wall", "ambient", 0.5),
    ];
    let nodes = ["warm", "other", "wall"].map(lump);
    let nodes = nodes.into_iter().chain([cavity("box", 1e-3)]).collect();
    let state = solve(&device(nodes, couplings, 0.4, None));
    let [warm, other, wall, _] = state.temperatures[..] else {
        panic!()
    };
    let expected = 0.4 / (SIGMA * 0.3 * body);
    // The box adds (1/0.999 − 1) / 0.1 to 1 / (0.3 × 0.002), 6e-6 of it.
    assert_close(warm.powi(4) - wall.powi(4), expected, 2e-5);
    // The other one has no source and takes the temperature of the centre, which differs from that of the wall by the same small part.
    let (warm, other, wall) = (warm.powi(4), other.powi(4), wall.powi(4));
    assert!((other - wall) / (warm - wall) < 1e-5);
}

/// Evidence A: by symmetry, if each of the six equal walls sees the others alike, the radiosities can be eliminated by hand. Wall `i` loses
/// `6 ε / (6 − ε) σ A (T_i⁴ − mean of all T⁴)`.
#[test]
fn six_walls_of_a_cube() {
    let (area, emissivity) = (0.01, 0.85);
    let names = ["a", "b", "c", "d", "e", "f"];
    let mut couplings: Vec<Coupling> = names
        .iter()
        .map(|name| inner(name, "cube", area, given(NO_FILM), emissivity))
        .collect();
    for (name, value) in names.iter().zip([0.02, 0.5, 0.1, 0.05, 1.0, 0.2]) {
        couplings.push(conductance(name, "ambient", value));
    }
    let nodes = names.into_iter().map(lump);
    let nodes = nodes.chain([cavity("cube", 1e-3)]).collect();
    let state = solve(&device(nodes, couplings, 5.0, None));
    let powers: Vec<f64> = state.temperatures[..6].iter().map(|t| t.powi(4)).collect();
    let mean = powers.iter().sum::<f64>() / 6.0;
    let factor = 6.0 * emissivity / (6.0 - emissivity) * SIGMA * area;
    for (flow, power) in state.heat_flows.iter().zip(&powers) {
        let expected = factor * (power - mean);
        assert!((flow - expected).abs() < 1e-11, "{flow} {expected}");
    }
    assert!(state.heat_flows[0] > 1.0, "the case is too easy");
}

/// Evidence A: the radiosity of a cube, whose view factors are known in closed form, against the star. The star is
/// exact for walls that all see each other alike, and the opposite walls of a cube nearly do: 0.199825 instead of the mean 0.2.
#[test]
fn a_cube_against_its_radiosity() {
    // The view factor of two opposite unit squares at distance 1. Numerical integration gives the same four digits.
    let root = 2.0_f64.sqrt();
    let opposite = 2.0 / std::f64::consts::PI
        * ((4.0_f64 / 3.0).sqrt().ln() + 2.0 * root * (1.0 / root).atan() - 2.0 * 1.0_f64.atan());
    assert!((opposite - 0.199_825).abs() < 1e-6, "{opposite}");
    let beside = (1.0 - opposite) / 4.0;
    let (emissivity, power) = (0.85, [1.0, 0.1, 0.5, 0.9, 0.3, 0.0]);
    // Walls 0 and 1, 2 and 3, 4 and 5 are opposite. The radiosities by iteration, which shrinks the error by 0.15 each time.
    let view = |i: usize, j: usize| match (i == j, i / 2 == j / 2) {
        (true, _) => 0.0,
        (_, true) => opposite,
        _ => beside,
    };
    let mut radiosity = power;
    let arriving =
        |radiosity: &[f64; 6], i: usize| (0..6).map(|j| view(i, j) * radiosity[j]).sum::<f64>();
    for _ in 0..30 {
        radiosity = std::array::from_fn(|i| {
            emissivity * power[i] + (1.0 - emissivity) * arriving(&radiosity, i)
        });
    }
    let wall = CavityWall {
        area: 1.0,
        emissivity,
    };
    let star = cavity_emissivities(&[wall; 6]);
    let weight: f64 = star.iter().sum();
    let centre = star.iter().zip(power).map(|(e, p)| e * p).sum::<f64>() / weight;
    for i in 0..6 {
        let exact = radiosity[i] - arriving(&radiosity, i);
        let found = star[i] * (power[i] - centre);
        // The two view factors differ by 0.0002 from each other.
        assert!((found - exact).abs() < 3e-4, "{found} {exact}");
    }
}

/// Two bodies of 40 and 90 J/K, a cavity between them, and 0.3 W/K to the room. Without radiation, the two films in a row conduct 0.06 W/K.
fn two_bodies(volume: f64) -> Device {
    let couplings = vec![
        inner("warm", "gap", 0.02, given(5.0), 0.0),
        inner("cold", "gap", 0.03, given(5.0), 0.0),
        conductance("cold", "ambient", 0.3),
    ];
    let nodes = vec![
        heavy("warm", 40.0),
        heavy("cold", 90.0),
        cavity("gap", volume),
    ];
    valid(with_bar(&device(nodes, couplings, 2.0, None)))
}

/// Evidence A: `T(t)` of two bodies in a row from the two rates of the equations, by hand.
#[test]
fn a_warm_up_through_a_cavity() {
    let (between, out, power) = (1.0_f64 / (1.0 / 0.1 + 1.0 / 0.15), 0.3_f64, 2.0_f64);
    // C₁ x' = P − g (x − y), C₂ y' = g (x − y) − G y.
    let (a, b) = (between / 40.0, between / 90.0);
    let c = (between + out) / 90.0;
    let middle = 0.5 * (a + c);
    let root = (middle * middle - a * out / 90.0).sqrt();
    let rates = [middle + root, middle - root];
    let (end_warm, end_cold) = (power / between + power / out, power / out);
    // The missing rise u of the warm body is a sum of both modes: u(0) is its end, and u'(0) = −P / C₁.
    let first = (power / 40.0 - rates[1] * end_warm) / (rates[0] - rates[1]);
    let amplitudes = [first, end_warm - first];
    let exact = |time: f64| {
        let parts: [f64; 2] = std::array::from_fn(|i| amplitudes[i] * (-rates[i] * time).exp());
        let warm = end_warm - parts[0] - parts[1];
        // From the first equation: y_missing = x_missing (1 − rate / a).
        let cold: f64 = (0..2).map(|i| parts[i] * (1.0 - rates[i] / a)).sum();
        (warm, end_cold - cold)
    };
    assert!(b > 0.0 && exact(0.0).0.abs() < 1e-12 && exact(0.0).1.abs() < 1e-12);

    // The air of a cubic millimetre.
    let device = two_bodies(1e-9);
    let times = [10.0, 100.0, 500.0, 3000.0];
    let loads = Loads::reference(&device);
    let history = [LoadPoint { time: 0.0, loads }];
    let found = ThermalNetwork::new(&device)
        .transient(&[AMBIENT; 3], &history, &times)
        .unwrap();
    let model = LinearModel::new(&device, "a", &times).unwrap();
    for (i, &time) in times.iter().enumerate() {
        let (warm, cold) = exact(time);
        for (node, expected) in [warm, cold].into_iter().enumerate() {
            let rise = found.temperatures[i][node] - AMBIENT;
            // The solver keeps 1e-5 K per step, which adds up to this for 40 K.
            assert!((rise - expected).abs() < 4e-4, "{time} {rise} {expected}");
            let linear = power * model.response().after[i].1.temperatures[(node, 1)];
            // The air stores 1e-6 J/K, 3e-8 of what the bodies store.
            assert!(
                (linear - expected).abs() < 1e-6,
                "{time} {linear} {expected}"
            );
        }
    }
}

/// Evidence A: air between two bodies that are so heavy that they keep their temperature follows them with `τ = C / (g₁ + g₂)`, where `C` is
/// 7/2 of the pressure over the temperature, per volume.
#[test]
fn the_air_of_a_cavity_stores_heat() {
    let couplings = vec![
        inner("warm", "gap", 2.0, given(5.0), 0.0),
        inner("cold", "gap", 3.0, given(5.0), 0.0),
        conductance("cold", "ambient", 1.0),
    ];
    let nodes = vec![heavy("warm", 1e12), heavy("cold", 1e12), cavity("gap", 2.0)];
    let device = device(nodes, couplings, 0.0, None);
    let loads = Loads::reference(&device);
    let history = [LoadPoint { time: 0.0, loads }];
    let (warm, cold, start) = (320.0, 300.0, 290.0);
    let times = [20.0, 95.0, 300.0];
    let found = ThermalNetwork::new(&device)
        .transient(&[warm, cold, start], &history, &times)
        .unwrap();
    let end = (2.0 * warm + 3.0 * cold) / 5.0;
    let constant = 2.0 * 3.5 * 101_325.0 / AMBIENT / 25.0;
    for (time, found) in times.iter().zip(&found.temperatures) {
        let expected = end + (start - end) * (-time / constant).exp();
        assert!((found[2] - expected).abs() < 3e-4, "{time}: {found:?}");
    }
}

/// A box in the room with a board on spacers and a hot chip in it, all with natural convection and radiation. In the reference state, chip, box
/// and room are tens of kelvin apart. The capacities are small enough to settle in the longest time below.
fn boxed() -> Device {
    let couplings = vec![
        inner("chip", "inside", 0.002, natural(0.02), 0.9),
        inner("board", "inside", 0.02, natural(0.1), 0.8),
        inner("lid", "inside", 0.03, natural(0.15), 0.2),
        inner("box", "inside", 0.07, natural(0.06), 0.9),
        conductance("chip", "board", 0.05),
        conductance("board", "box", 0.04),
        conductance("lid", "box", 0.5),
        surface("lid", 0.03, natural(0.15), 0.9),
        surface("box", 0.08, natural(0.06), 0.3),
    ];
    let nodes = vec![
        heavy("chip", 5.0),
        heavy("board", 60.0),
        heavy("lid", 80.0),
        heavy("box", 300.0),
        cavity("inside", 1e-3),
    ];
    let mut manifest = with_bar(&device(nodes, couplings, 8.0, None));
    let mut second = manifest.thermal.sources[0].clone();
    (second.id, second.node) = ("second".into(), "box".into());
    second.reference_power = exact(20.0);
    manifest.thermal.sources.push(second);
    valid(manifest)
}

/// What the sources release arrives in the room, and nothing stays in a node or in the cavity.
#[test]
fn heat_is_balanced() {
    let device = boxed();
    let thermal = &device.manifest().thermal;
    for powers in [vec![8.0, 20.0], vec![-1.0, 5.0], vec![12.0, 0.0]] {
        let loads = Loads {
            ambient_temperature: 300.0,
            source_powers: powers.clone(),
        };
        let state = ThermalNetwork::new(&device).steady(&loads).unwrap();
        for (i, node) in thermal.nodes.iter().enumerate() {
            let released = thermal.sources.iter().zip(&powers);
            let released = released.filter(|(source, _)| source.node == node.id);
            let mut balance: f64 = released.map(|(_, power)| power).sum();
            for (coupling, flow) in thermal.couplings.iter().zip(&state.heat_flows) {
                let (a, b) = coupling.ends();
                balance -= if a == node.id { *flow } else { 0.0 };
                balance += if b == node.id { *flow } else { 0.0 };
            }
            // Rounding of the temperatures near 300 K times the conductances.
            assert!(balance.abs() < 1e-11, "{i}: {balance:e}");
        }
        let couplings = thermal.couplings.iter().zip(&state.heat_flows);
        let to_room = couplings.filter(|(coupling, _)| coupling.ends().1 == ROOM);
        let to_room: f64 = to_room.map(|(_, flow)| flow).sum();
        assert!((to_room - powers.iter().sum::<f64>()).abs() < 1e-11);
    }
}

/// Without sources everything has the temperature of the room, exactly, and it warms with the room.
#[test]
fn no_load_no_rise() {
    let device = boxed();
    let loads = Loads {
        ambient_temperature: 310.0,
        source_powers: vec![0.0; 2],
    };
    let state = ThermalNetwork::new(&device).steady(&loads).unwrap();
    assert!(state.temperatures.iter().all(|&t| t == 310.0));
}

/// The linear response is the derivative of the full model, settled and over time, for each load. The full model only adds up the flows, so it
/// does not know the matrix of the response.
#[test]
fn the_response_is_the_derivative_of_the_full_model() {
    let device = boxed();
    let times = [30.0, 600.0, 6000.0];
    let model = LinearModel::new(&device, "a", &times).unwrap();
    let response = model.response();
    let reference = &response.reference_temperatures;
    let (chip, lid, inside) = (reference[0], reference[2], reference[4]);
    assert!(
        chip - inside > 30.0 && inside - lid > 10.0 && lid - AMBIENT > 15.0,
        "the case is too easy: {reference:?}"
    );
    let network = ThermalNetwork::new(&device);
    let with = |load: usize, change: f64| {
        let mut loads = Loads::reference(&device);
        match load {
            0 => loads.ambient_temperature += change,
            source => loads.source_powers[source - 1] += change,
        }
        loads
    };
    for load in 0..3 {
        let settled = |change: f64| network.steady(&with(load, change)).unwrap().temperatures;
        let error_at = |step: f64| {
            let (up, down) = (settled(step), settled(-step));
            (0..5)
                .map(|node| {
                    let slope = (up[node] - down[node]) / (2.0 * step);
                    (response.steady.temperatures[(node, load)] / slope - 1.0).abs()
                })
                .fold(0.0, f64::max)
        };
        // Of second order until rounding takes over.
        let (coarse, fine) = (error_at(0.4), error_at(0.1));
        eprintln!("load {load}: {coarse:.1e}, {fine:.1e}");
        assert!(fine < 1e-5 && coarse / fine > 10.0, "{coarse} {fine}");

        let step = 1.0;
        let run = |change: f64| {
            let loads = with(load, change);
            let history = [LoadPoint { time: 0.0, loads }];
            network
                .transient(reference, &history, &times)
                .unwrap()
                .temperatures
        };
        let (up, down) = (run(step), run(-step));
        for (i, (time, influence)) in response.after.iter().enumerate() {
            for node in 0..5 {
                let slope = (up[i][node] - down[i][node]) / (2.0 * step);
                let found = influence.temperatures[(node, load)];
                // Third order of the change, and 2e-4 K from the solver.
                assert!(
                    (found - slope).abs() < 2e-3 * slope.abs() + 2e-4,
                    "{load} {time} {node}: {found} {slope}"
                );
            }
        }
    }
    // A watt in the box warms the chip as much as a watt in the chip warms the box only if the matrix is symmetric.
    let influence = &response.steady.temperatures;
    let asymmetry = (influence[(0, 2)] / influence[(3, 1)] - 1.0).abs();
    eprintln!("asymmetry {asymmetry:.1e}");
    assert!(asymmetry > 1e-3, "{asymmetry}");
}

/// The air at a wall has the mean temperature of the wall and the cavity, not of the wall and the room.
#[test]
fn warnings_use_the_temperature_of_the_cavity() {
    // 440 K in the cavity: no air for which the data are meant, while the mean of wall and room stays below 400 K.
    let hot = pair(70.0, (0.05, natural(0.05), 0.9), (0.05, natural(0.05), 0.9));
    let state = solve(&hot);
    let [_, cold, gap] = state.temperatures[..] else {
        panic!()
    };
    assert!(0.5 * (cold + AMBIENT) < 400.0 && 0.5 * (cold + gap) > 400.0);
    let found: Vec<_> = state
        .warnings
        .iter()
        .map(|warning| match warning {
            Warning::UnusualAir {
                coupling,
                temperature,
            } => (coupling.as_str(), *temperature),
            other => panic!("{other}"),
        })
        .collect();
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[1].0, "cold-gap");
    assert_close(found[1].1, 0.5 * (cold + gap), 1e-14);
}

/// A bar in a tube: the check of its thickness uses the heat that a warmer place loses, with the emissivity of the bar and not with the larger
/// number of the way to the centre.
#[test]
fn the_checks_of_a_wall_in_a_cavity() {
    let (emissivity, film, thickness) = (0.95, 5.0, 0.02);
    let couplings = vec![
        inner("bar", "tube", 0.03, given(film), emissivity),
        inner("one", "tube", 0.01, given(film), 0.9),
        inner("other", "tube", 0.01, given(film), 0.9),
        conductance("one", "ambient", 0.2),
        conductance("other", "ambient", 0.2),
    ];
    let nodes = vec![
        region("bar", 1.0, 0.2),
        lump("one"),
        lump("other"),
        cavity("tube", 1e-4),
    ];
    let bar = Some((1.0, [0.2, thickness, thickness]));
    let state = solve(&device(nodes, couplings, 1.0, bar));
    let (bar, tube) = (state.temperatures[0], state.temperatures[3]);
    let coefficient = film + emissivity * SIGMA * (bar * bar + tube * tube) * (bar + tube);
    assert_eq!(state.checks.len(), 1);
    assert_close(state.checks[0].across, coefficient * thickness, 1e-12);
}
