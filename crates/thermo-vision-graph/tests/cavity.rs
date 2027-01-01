//! Cavities: closed forms (evidence A), and the response against the full model.

use nalgebra::{DMatrix, DVector};
use thermo_vision_device::{AMBIENT as ROOM, Coupling, Device, Film};
use thermo_vision_graph::{LinearModel, LoadPoint, Loads, SteadyState, ThermalNetwork, Warning};

mod common;
use common::*;

const SIGMA: f64 = 5.670_374_419e-8;

/// The smallest film coefficient that a manifest accepts.
const NO_FILM: f64 = 1e-30;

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

/// Heat between two walls of an area and an emissivity each: the two films in a row, and beside them the radiation of the two-surface
/// enclosure.
fn between(film: f64, warm: (f64, f64), cold: (f64, f64), [hot, cool]: [f64; 2]) -> f64 {
    let surface = |(area, emissivity): (f64, f64)| (1.0 / emissivity - 1.0) / area;
    let resistance = surface(warm) + 1.0 / f64::min(warm.0, cold.0) + surface(cold);
    film / (1.0 / warm.0 + 1.0 / cold.0) * (hot - cool)
        + SIGMA * (hot.powi(4) - cool.powi(4)) / resistance
}

/// Evidence A: two walls of any areas and finishes, and the air between them has the mean of their temperatures, weighted with the areas.
#[test]
fn air_and_radiation_between_two_walls() {
    let (power, film) = (3.0, 4.0);
    for (warm, cold) in [
        ((0.02, 0.9), (0.02, 0.9)),
        ((0.02, 0.9), (0.1, 0.1)),
        ((0.02, 0.9), (0.02, 0.05)),
        ((0.1, 0.1), (0.02, 0.9)),
        ((0.02, 1.0), (0.1, 1.0)),
    ] {
        let state = solve(&pair(
            power,
            (warm.0, given(film), warm.1),
            (cold.0, given(film), cold.1),
        ));
        let [hot, cool, air] = state.temperatures[..] else {
            panic!()
        };
        assert_close(between(film, warm, cold, [hot, cool]), power, 1e-12);
        let mean = (warm.0 * hot + cold.0 * cool) / (warm.0 + cold.0);
        assert!((air - mean).abs() < 1e-11, "{air} {mean}");
    }
    // Without radiation, the two films alone.
    let mirror = (0.02, given(film), 0.0);
    let state = solve(&pair(power, mirror.clone(), mirror));
    let difference = state.temperatures[0] - state.temperatures[1];
    assert_close(difference, 2.0 * power / (film * 0.02), 1e-12);
}

/// The smallest change of an area across the other one does not change the result by more than itself.
#[test]
fn nothing_jumps_at_equal_areas() {
    let rise = |area: f64| {
        let plates = pair(3.0, (0.02, given(4.0), 0.9), (area, given(4.0), 0.3));
        solve(&plates).temperatures[0] - AMBIENT
    };
    for change in [1.0 - 1e-9, 1.0 + 1e-9] {
        assert_close(rise(0.02 * change), rise(0.02), 2e-9);
    }
}

/// Evidence A: a board in a box, where the board or the box consists of two equal halves of the same temperature. The heat is that between two
/// walls, also if the halves see each other, as the halves of a box do: they have nothing to exchange. That holds because the other side is undivided.
/// With both sides in pieces, the areas alone do not tell which pieces see each other, see [`plates_in_pieces`]. Painted parts in a box of bare
/// metal are among the cases.
#[test]
fn halves_of_a_wall_are_one_wall() {
    let (power, film, board) = (1.0, 4.0, 0.02);
    for (halves_of_box, of_box, own, finish) in [
        (true, 0.1, 0.9, 0.9),
        (true, 0.1, 0.1, 0.9),
        (true, 0.1, 0.9, 0.1),
        (true, 0.021, 0.9, 0.1),
        (false, 0.1, 0.9, 0.9),
        (false, 0.02, 0.9, 0.9),
        (false, 0.02, 0.9, 1.0),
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
                }
                names.push(name);
            }
        }
        let nodes = names.iter().map(|name| lump(name));
        let nodes = nodes.chain([cavity("box", 1e-4)]).collect();
        let mut manifest = device(nodes, couplings, power / f64::from(boards), None)
            .manifest()
            .clone();
        if boards == 2 {
            let mut other = manifest.thermal.sources[0].clone();
            (other.id, other.node) = ("other".into(), "board1".into());
            manifest.thermal.sources.push(other);
        }
        let state = solve(&valid(manifest));
        let ends = [state.temperatures[0], state.temperatures[boards as usize]];
        let found = between(film, (board, own), (of_box, finish), ends);
        assert_close(found, power, 1e-11);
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
    // Two bodies that see only the black box around them: each radiates as if it were alone.
    let body = 0.002;
    let couplings = vec![
        inner("warm", "box", body, given(NO_FILM), 0.3),
        inner("other", "box", body, given(NO_FILM), 0.5),
        inner("wall", "box", 0.1, given(NO_FILM), 1.0),
        conductance("wall", "ambient", 0.5),
    ];
    let nodes = ["warm", "other", "wall"].map(lump);
    let nodes = nodes.into_iter().chain([cavity("box", 1e-3)]).collect();
    let state = solve(&device(nodes, couplings, 0.4, None));
    let [warm, other, wall, _] = state.temperatures[..] else {
        panic!()
    };
    let expected = 0.4 / (SIGMA * 0.3 * body);
    assert_close(warm.powi(4) - wall.powi(4), expected, 1e-11);
    // The other one has no source and only the box to follow.
    assert!((other - wall).abs() < 1e-9, "{other} {wall}");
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

/// View factor between two equal parallel rectangles `x` by `y` at distance 1, in closed form.
fn opposite(x: f64, y: f64) -> f64 {
    let (u, v) = ((1.0 + x * x).sqrt(), (1.0 + y * y).sqrt());
    let sum = (u * v / (1.0 + x * x + y * y).sqrt()).ln() + x * v * (x / v).atan() - x * x.atan()
        + y * u * (y / u).atan()
        - y * y.atan();
    2.0 / (std::f64::consts::PI * x * y) * sum
}

/// Areas and view factors of the walls of a box. Walls 0 and 1, 2 and 3, 4 and 5 are opposite. What a wall does not send to the opposite one
/// goes to its neighbours, and with `A_i F_ij = A_j F_ji` the symmetry leaves one solution.
fn box_of(size: [f64; 3]) -> (Vec<f64>, DMatrix<f64>) {
    let others = |axis: usize| (size[(axis + 1) % 3], size[(axis + 2) % 3]);
    let area = |axis: usize| others(axis).0 * others(axis).1;
    let facing = |axis: usize| {
        let (x, y) = others(axis);
        opposite(x / size[axis], y / size[axis])
    };
    let aside = [0, 1, 2].map(|axis| area(axis) * (1.0 - facing(axis)) / 2.0);
    let views = DMatrix::from_fn(6, 6, |i, j| match (i == j, i / 2, j / 2) {
        (true, ..) => 0.0,
        (_, a, b) if a == b => facing(a),
        (_, a, b) => (aside[a] + aside[b] - aside[3 - a - b]) / 2.0 / area(a),
    });
    ((0..6).map(|wall| area(wall / 2)).collect(), views)
}

/// Net radiation of each wall in W per `σ T⁴` of each wall, by the radiosity method.
fn radiosity(areas: &[f64], views: &DMatrix<f64>, emissivities: &[f64]) -> DMatrix<f64> {
    let count = areas.len();
    let one = DMatrix::identity(count, count);
    let reflect =
        DMatrix::from_diagonal(&DVector::from_fn(count, |i, _| 1.0 - emissivities[i])) * views;
    let emit = DMatrix::from_diagonal(&DVector::from_column_slice(emissivities));
    let leaving = (&one - reflect).lu().solve(&emit).expect("walls absorb");
    DMatrix::from_diagonal(&DVector::from_column_slice(areas)) * (one - views) * leaving
}

#[test]
fn the_view_factors_of_a_box() {
    // A cube: numerical integration gives the same four digits.
    assert!((opposite(1.0, 1.0) - 0.199_825).abs() < 1e-6);
    let (areas, views) = box_of([3.0, 2.0, 1.0]);
    for i in 0..6 {
        assert!((views.row(i).sum() - 1.0).abs() < 1e-14);
        for j in 0..6 {
            assert!((areas[i] * views[(i, j)] - areas[j] * views[(j, i)]).abs() < 1e-14);
        }
    }
}

/// Surfaces of a closed cavity, with the view factors between them.
struct Enclosure {
    /// Name of each surface, and the wall of which it is a piece.
    names: Vec<(&'static str, Option<&'static str>)>,
    areas: Vec<f64>,
    views: DMatrix<f64>,
}

impl Enclosure {
    fn of_box(size: [f64; 3]) -> Self {
        let (areas, views) = box_of(size);
        let names = ["a", "b", "c", "d", "e", "f"].map(|name| (name, None));
        Self {
            names: names.to_vec(),
            areas,
            views,
        }
    }

    /// The network against a reference of its own: the exact radiosity, and the air apart from it. Each surface has a film, 2 W/(m² K) to the room
    /// and its own power. The air is exact, so the error is that of the view factors, which the network takes from the areas.
    /// Returns the temperatures of the reference and those of the network, and the error of the radiation at the temperatures of the network, as
    /// root mean square over the surfaces.
    fn compare(
        &self,
        film: f64,
        emissivities: &[f64],
        powers: &[f64],
    ) -> (DVector<f64>, DVector<f64>, f64) {
        let (out, areas, count) = (2.0, &self.areas, self.areas.len());
        let couplings = (0..count).flat_map(|i| {
            let (name, of) = self.names[i];
            let mut surface = inner(name, "box", areas[i], given(film), emissivities[i]);
            let Coupling::Surface { wall, .. } = &mut surface else {
                unreachable!("it is a surface")
            };
            *wall = of.map(Into::into);
            [surface, conductance(name, "ambient", out * areas[i])]
        });
        let nodes = self.names.iter().map(|(name, _)| lump(name));
        let nodes = nodes.chain([cavity("box", 1e-6)]).collect();
        let mut manifest = device(nodes, couplings.collect(), powers[0], None)
            .manifest()
            .clone();
        for i in 1..count {
            let mut source = manifest.thermal.sources[0].clone();
            (source.id, source.node) = (format!("heat{i}"), self.names[i].0.into());
            source.reference_power = exact(powers[i]);
            manifest.thermal.sources.push(source);
        }
        let state = solve(&valid(manifest));

        let exchange = SIGMA * radiosity(areas, &self.views, emissivities);
        let total: f64 = areas.iter().sum();
        let mut walls = DVector::from_element(count, AMBIENT);
        let radiation = |walls: &DVector<f64>| &exchange * walls.map(|t| t.powi(4));
        for _ in 0..30 {
            let air = (0..count).map(|i| areas[i] * walls[i]).sum::<f64>() / total;
            let radiation = radiation(&walls);
            let residual = DVector::from_fn(count, |i, _| {
                powers[i]
                    - radiation[i]
                    - areas[i] * (film * (walls[i] - air) + out * (walls[i] - AMBIENT))
            });
            let slope = DMatrix::from_fn(count, count, |i, j| {
                let own = if i == j { areas[i] * (film + out) } else { 0.0 };
                own - film * areas[i] * areas[j] / total + exchange[(i, j)] * 4.0 * walls[j].powi(3)
            });
            walls += slope.lu().solve(&residual).expect("there is a way out");
        }
        let found = DVector::from_column_slice(&state.temperatures[..count]);
        let air = state.temperatures[count];
        let exact = radiation(&found);
        let ours = DVector::from_fn(count, |i, _| {
            state.heat_flows[2 * i] - film * areas[i] * (found[i] - air)
        });
        let error = (ours - &exact).norm() / exact.norm();
        (
            walls.add_scalar(-AMBIENT),
            found.add_scalar(-AMBIENT),
            error,
        )
    }

    /// The largest error of a temperature over the largest rise, and the error of the radiation.
    fn errors(&self, film: f64, emissivities: &[f64], powers: &[f64]) -> [f64; 2] {
        let (exact, found, radiation) = self.compare(film, emissivities, powers);
        [(found - &exact).amax() / exact.amax(), radiation]
    }
}

/// `A₁ F₁₂` of two parallel rectangles at a distance, in closed form. Each is given by its limits along two axes.
fn facing(a: [[f64; 2]; 2], b: [[f64; 2]; 2], distance: f64) -> f64 {
    let mut sum = 0.0;
    for corner in 0..16_usize {
        let bit = |place: usize| (corner >> place) & 1;
        let (u, v) = (a[0][bit(0)] - b[0][bit(1)], a[1][bit(2)] - b[1][bit(3)]);
        let (p, q) = (u.hypot(distance), v.hypot(distance));
        let square = distance * distance;
        let value = v * p * (v / p).atan() + u * q * (u / q).atan()
            - 0.5 * square * (u * u + v * v + square).ln();
        sum += if corner.count_ones() % 2 == 0 {
            value
        } else {
            -value
        };
    }
    sum / (2.0 * std::f64::consts::PI)
}

/// The same for two rectangles at a right angle. The first limits are distances from the line where their planes meet, the others lie along it.
fn at_right_angle(a: [[f64; 2]; 2], b: [[f64; 2]; 2]) -> f64 {
    let mut sum = 0.0;
    for corner in 0..16_usize {
        let bit = |place: usize| (corner >> place) & 1;
        let square = a[0][bit(0)].powi(2) + b[0][bit(1)].powi(2);
        let (v, p) = (a[1][bit(2)] - b[1][bit(3)], square.sqrt());
        let mut value = if p > 0.0 { v * p * (v / p).atan() } else { 0.0 };
        if square + v * v > 0.0 {
            value -= 0.25 * (square - v * v) * (square + v * v).ln();
        }
        sum += if corner.count_ones() % 2 == 0 {
            value
        } else {
            -value
        };
    }
    sum / (2.0 * std::f64::consts::PI)
}

/// A flat box of 1 x 0.5 x 0.05 m, whose lid and floor are divided into halves along the first edge.
fn halved_box(named: bool) -> Enclosure {
    let [x, y, z] = [1.0, 0.5, 0.05];
    let half = 0.5 * x;
    let (near, far) = ([0.0, half], [half, x]);
    let (wide, high) = ([0.0, y], [0.0, z]);
    let wall = |name| named.then_some(name);
    let names = vec![
        ("lid1", wall("lid")),
        ("lid2", wall("lid")),
        ("floor1", wall("floor")),
        ("floor2", wall("floor")),
        ("x1", None),
        ("x2", None),
        ("y1", None),
        ("y2", None),
    ];
    let areas = [[half * y; 4].as_slice(), &[y * z; 2], &[x * z; 2]].concat();
    let mut exchange = DMatrix::zeros(8, 8);
    let mut put = |i: usize, j: usize, value: f64| {
        (exchange[(i, j)], exchange[(j, i)]) = (value, value);
    };
    let along = [near, far, near, far];
    for i in 0..4 {
        for j in 2..4 {
            if i < 2 {
                put(i, j, facing([along[i], wide], [along[j], wide], z));
            }
        }
        // From the other end, the halves change their places.
        put(i, 4, at_right_angle([along[i], wide], [high, wide]));
        put(i, 5, at_right_angle([along[i ^ 1], wide], [high, wide]));
        for j in 6..8 {
            put(i, j, at_right_angle([wide, along[i]], [high, [0.0, x]]));
        }
    }
    put(4, 5, facing([wide, high], [wide, high], x));
    put(6, 7, facing([[0.0, x], high], [[0.0, x], high], y));
    for i in 4..6 {
        for j in 6..8 {
            put(i, j, at_right_angle([wide, high], [[0.0, x], high]));
        }
    }
    let views = DMatrix::from_fn(8, 8, |i, j| exchange[(i, j)] / areas[i]);
    for row in views.row_iter() {
        assert!((row.sum() - 1.0).abs() < 1e-12, "not closed: {}", row.sum());
    }
    Enclosure {
        names,
        areas,
        views,
    }
}

/// A plate of 0.04 m² and 4 W over another one, both in some pieces that each have their share of everything. The rise of the warm one.
fn plates_in(pieces: u32, named: bool, emissivity: f64) -> f64 {
    let share = 1.0 / f64::from(pieces);
    let (mut nodes, mut couplings) = (Vec::new(), Vec::new());
    for plate in ["warm", "cold"] {
        for i in 0..pieces {
            let name = format!("{plate}{i}");
            let mut surface = inner(&name, "gap", 0.04 * share, given(5.0), emissivity);
            if let Coupling::Surface { wall, .. } = &mut surface
                && named
            {
                *wall = Some(plate.into());
            }
            couplings.push(surface);
            if plate == "cold" {
                couplings.push(conductance(&name, "ambient", 1e3 * share));
            }
            nodes.push(lump(&name));
        }
    }
    nodes.push(cavity("gap", 1e-4));
    let mut manifest = device(nodes, couplings, 4.0 * share, None)
        .manifest()
        .clone();
    for i in 1..pieces {
        let mut source = manifest.thermal.sources[0].clone();
        (source.id, source.node) = (format!("heat{i}"), format!("warm{i}"));
        manifest.thermal.sources.push(source);
    }
    solve(&valid(manifest)).temperatures[0] - AMBIENT
}

/// Evidence A: pieces of one temperature give the undivided result, if they have a common `wall`. Without it, they count as walls that see each
/// other, and too little heat reaches the other plate.
#[test]
fn plates_in_pieces() {
    for emissivity in [0.1, 0.9, 1.0] {
        let whole = plates_in(1, false, emissivity);
        for pieces in [1, 2, 4, 8] {
            assert_close(plates_in(pieces, true, emissivity), whole, 1e-11);
        }
    }
    let rises = [1, 2, 4].map(|pieces| plates_in(pieces, false, 0.9));
    assert!(rises[0] < rises[1] && rises[1] < rises[2]);
}

/// The limits are printed in the book's chapter on heat transfer. Halves of the same temperature are right. If they differ, the radiation in
/// so flat a box stays near its half, while the network spreads it over the whole floor.
#[test]
fn a_flat_box_in_halves() {
    let enclosure = halved_box(true);
    // Powers of the halves of the lid, and limits for the temperatures and for the radiation.
    for (powers, limits) in [
        ([6.0, 6.0], [0.005, 0.01]),
        ([9.0, 3.0], [0.07, 0.35]),
        ([12.0, 0.0], [0.11, 0.5]),
    ] {
        let powers = [powers[0], powers[1], 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let found = enclosure.errors(4.0, &[0.9; 8], &powers);
        assert!(
            found[0] < limits[0] && found[1] < limits[1],
            "{powers:?}: {found:?}"
        );
    }
    // A weaker film leaves more to the radiation.
    let powers = [12.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let found = enclosure.errors(0.5, &[0.9; 8], &powers);
    assert!(0.21 < found[0] && found[0] < 0.225, "{found:?}");
    // Without the common names, the halves see each other, and even the equal ones are wrong.
    let powers = [6.0, 6.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let found = halved_box(false).errors(4.0, &[0.9; 8], &powers);
    assert!(found[0] > 0.02 && found[1] > 0.2, "{found:?}");
}

/// The largest errors of a temperature in an undivided box, as printed in the book: an independent program tried equal powers in all sets of walls and
/// found at most 2.0 % of the largest rise with a film of 4 W/(m² K), and 2.7 % with 1 W/(m² K), for two small walls that face each other.
#[test]
fn heat_in_the_small_walls_of_a_flat_box() {
    let enclosure = Enclosure::of_box([0.6, 0.4, 0.1]);
    for first in [0, 2] {
        let mut powers = [0.0; 6];
        (powers[first], powers[first + 1]) = (3.0, 3.0);
        for (film, limit) in [(4.0, 0.02), (1.0, 0.03)] {
            let found = enclosure.errors(film, &[0.9; 6], &powers);
            assert!(found[0] < limit, "{first} {film}: {found:?}");
        }
    }
}

/// The limits are printed in the book's chapter on heat transfer. They are those of Carroll's factors, which know only the areas of the walls:
/// nearly zero for a cube, where the walls see each other nearly alike, and a few percent of the radiation for a flat box. An independent
/// program with random temperatures and an emissivity of 0.85 found at most 4.1 % and 7.3 % for the last two boxes.
#[test]
fn a_box_against_its_radiosity() {
    // A painted board at one wall of a box of bare metal, apart from the others.
    let bare = [0.1, 0.1, 0.1, 0.1, 0.9, 0.1];
    let finishes = [
        [0.85; 6],
        [0.9, 0.9, 0.9, 0.9, 0.1, 0.9],
        [0.9, 0.1, 0.5, 0.9, 0.9, 0.1],
    ];
    // Errors of the temperatures and of the radiation. The view factors of a cube differ by 2e-4 from each other.
    for (size, limits, limits_bare) in [
        ([1.0, 1.0, 1.0], [1e-4, 2e-4], [1e-4, 2e-4]),
        ([2.0, 1.5, 1.0], [0.005, 0.03], [0.001, 0.01]),
        ([6.0, 4.0, 1.0], [0.01, 0.06], [0.001, 0.01]),
    ] {
        let cases = finishes.map(|finish| (finish, limits));
        for (finish, limits) in cases.into_iter().chain([(bare, limits_bare)]) {
            for hot in 0..6 {
                // One hot wall and a warm one beside it.
                let mut powers = [0.0; 6];
                (powers[hot], powers[(hot + 2) % 6]) = (3.0, 1.0);
                let enclosure = Enclosure::of_box(size.map(|edge| 0.1 * edge));
                let found = enclosure.errors(4.0, &finish, &powers);
                assert!(
                    found[0] < limits[0] && found[1] < limits[1],
                    "{size:?} {finish:?} {hot}: {found:?}"
                );
            }
        }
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
        inner("warm", "gap", 4.0, given(5.0), 0.0),
        inner("cold", "gap", 6.0, given(5.0), 0.0),
        conductance("cold", "ambient", 1.0),
    ];
    let nodes = vec![heavy("warm", 1e12), heavy("cold", 1e12), cavity("gap", 2.0)];
    let device = device(nodes, couplings, 0.0, None);
    let loads = Loads::reference(&device);
    let history = [LoadPoint { time: 0.0, loads }];
    let (warm, cold, start) = (320.0, 300.0, 290.0);
    let times = [10.0, 48.0, 150.0];
    let found = ThermalNetwork::new(&device)
        .transient(&[warm, cold, start], &history, &times)
        .unwrap();
    let end = (4.0 * warm + 6.0 * cold) / 10.0;
    let constant = 2.0 * 3.5 * 101_325.0 / AMBIENT / 50.0;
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

/// A bar in a tube: the check of its thickness uses the heat that a warmer place loses, with the emissivity of the bar and not with
/// the resistance of the way to the other walls.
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
