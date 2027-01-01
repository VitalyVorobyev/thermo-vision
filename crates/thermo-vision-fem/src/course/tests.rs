//! Errors of the method in time, which need other limits than the public ones.

use super::*;
use crate::common::ROOM;
use crate::common::given;
use crate::common::row::{BOTH, Body, SIGMA, WIDTH, body, many_walls, row, skin, stored_by};
use thermo_vision_graph::Coefficient;

fn loads(power: f64, bodies: usize) -> Loads {
    let mut source_powers = vec![0.0; bodies];
    source_powers[0] = power;
    Loads {
        ambient_temperature: ROOM,
        source_powers,
    }
}

fn switched_on(power: f64, bodies: usize) -> [LoadPoint; 2] {
    [0.0, power].map(|power| LoadPoint {
        time: 0.0,
        loads: loads(power, bodies),
    })
}

/// How far the temperatures of a course are from those of another one, at each time.
fn distances(one: &PredictionOverTime, other: &PredictionOverTime) -> Vec<f64> {
    let pairs = one.temperatures.iter().zip(&other.temperatures);
    pairs
        .map(|(one, other)| largest_difference(one, other))
        .collect()
}

/// A device with cavities whose temperatures vary along its parts. With a tenth of the limits for a piece and for a step, the course
/// changes by far less than the limit for a piece.
#[test]
fn shorter_pieces() {
    let (device, map, mesh) = row(&many_walls(0.5), &BOTH, [1, 1]);
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let times = [1.0, 30.0, 150.0];
    let history = switched_on(1.0, 5);
    let follow = |limits| on_one_thread(|| model.follow(&history, &times, limits)).unwrap();
    let usual = follow([STEP_ERROR, PIECE_ERROR]);
    let fine = follow([0.1 * STEP_ERROR, 0.1 * PIECE_ERROR]);
    let off = distances(&usual, &fine);
    println!("{off:.5?} K of {:.1?}", fine.temperatures[2]);
    assert!(off.iter().all(|off| *off < 0.1 * PIECE_ERROR));
}

/// Films with a given coefficient, so the only error of a piece is that the air and the radiation follow a parabola in it. What the
/// control of the length sees must be more than this error, also in pieces that are far too long.
#[test]
fn a_piece_knows_its_error() {
    let to_gap = || body(0.03, 0.0, vec![skin("top", Some("gap"), given(4.0), 0.9)]);
    let mut outer: Body = to_gap();
    outer.skins.push(skin("bottom", None, given(1.0), 0.0));
    let (device, map, mesh) = row(&[to_gap(), outer], &[("gap", 3e-6)], [1, 1]);
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let limits = [0.3 * STEP_ERROR, 0.03 * PIECE_ERROR];
    let follower = Follower {
        meshed: &meshed,
        capacities: meshed.capacities().unwrap(),
        varies: true,
        step_error: limits[0],
        piece_error: limits[1],
    };
    let lengths = [1000.0, 2000.0, 4000.0];
    let history = switched_on(0.1, 2);
    let fine = on_one_thread(|| model.follow(&history, &lengths, limits)).unwrap();
    let settled = on_one_thread(|| model.settled(&loads(0.0, 2))).unwrap();
    let start = State {
        faced: meshed.faced(&settled.facing),
        field: settled.temperatures,
    };
    let all = [(); 5].map(|()| loads(0.1, 2));
    let piece = |length: f64| {
        let mut trend = Trend::none(start.faced.len());
        on_one_thread(|| follower.piece(&start, &all, length, &mut trend)).unwrap()
    };
    for (length, fine) in lengths.iter().zip(&fine.temperatures) {
        let (end, seen) = piece(*length).unwrap();
        let end = meshed.means(&end.field, meshed.airs_of(&end.faced));
        let real = largest_difference(&end, fine);
        println!("{length} s: {seen:.1e} K seen, {real:.1e} K real");
        assert!(real < seen);
    }
    // On the way to a result for such a length, the arriving radiation would be negative. This is no error, the piece is divided.
    assert!(piece(8000.0).is_none());
}

/// Evidence A: two plates over time, against an independent solution of the same equations. The first one only faces the cavity, the second one gives its heat to the room through a poor film, so most of
/// what it gives to the cavity comes back. Three numbers describe this: `C T′` of each plate and of the air. Here a Runge-Kutta method of fourth
/// order follows them in steps that are short for the air.
#[test]
fn two_plates_over_time() {
    let (inner, outer, power) = (4.0, 1.0, 0.1);
    let (e1, e2) = (0.9, 0.3);
    let volume = 3.8e-6;
    let bodies = [
        body(0.03, 0.0, vec![skin("top", Some("gap"), given(inner), e1)]),
        body(
            0.03,
            0.0,
            vec![
                skin("top", Some("gap"), given(inner), e2),
                skin("bottom", None, given(outer), 0.0),
            ],
        ),
    ];
    let area = 0.03 * WIDTH;
    let plate = stored_by(&bodies[0]);
    // Dry air at 1 atm and 296.15 K: 1.192 kg/m³ and 1004.7 J/(kg K).
    let air = 101_325.0 / (287.053 * ROOM) * 3.5 * 287.053 * volume;
    let (warmer, jump) = (8.0, 10_000.0);
    let rates = |time: f64, [t1, t2, t]: [f64; 3]| {
        let room = if time < jump { ROOM } else { ROOM + warmer };
        let radiated = area * SIGMA * (t1.powi(4) - t2.powi(4)) / (1.0 / e1 + 1.0 / e2 - 1.0);
        let [from_1, from_2] = [t1, t2].map(|plate| area * inner * (plate - t));
        [
            (power - from_1 - radiated) / plate,
            (radiated - from_2 - area * outer * (t2 - room)) / plate,
            (from_1 + from_2) / air,
        ]
    };
    let (device, map, mesh) = row(&bodies, &[("gap", volume)], [1, 1]);
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    let history = [
        (0.0, 0.0, 0.0),
        (0.0, 0.0, power),
        (jump, 0.0, power),
        (jump, warmer, power),
    ];
    let history = history.map(|(time, warmer, power)| {
        let mut loads = loads(power, 2);
        loads.ambient_temperature += warmer;
        LoadPoint { time, loads }
    });
    let times = [0.0, 2.0, 20.0, 200.0, 2000.0, 10_000.0, 10_100.0, 15_000.0];
    let limits = [PIECE_ERROR, 0.1 * PIECE_ERROR];
    let found = limits.map(|limit| {
        on_one_thread(|| model.follow(&history, &times, [STEP_ERROR, limit])).unwrap()
    });

    const STEP: f64 = 0.1;
    let mut state = [ROOM; 3];
    let mut steps = 0;
    for (at, time) in times.iter().enumerate() {
        while f64::from(steps) * STEP < time - 0.5 * STEP {
            let now = f64::from(steps) * STEP;
            let moved = |by: f64, rate: [f64; 3]| std::array::from_fn(|i| state[i] + by * rate[i]);
            // No step crosses the jump, whose time is a multiple of it.
            let now = now + 1e-9;
            let a = rates(now, state);
            let b = rates(now, moved(0.5 * STEP, a));
            let c = rates(now, moved(0.5 * STEP, b));
            let d = rates(now, moved(STEP, c));
            state = std::array::from_fn(|i| {
                state[i] + STEP / 6.0 * (a[i] + 2.0 * b[i] + 2.0 * c[i] + d[i])
            });
            steps += 1;
        }
        // The error of the whole course is less than the difference that one piece may show.
        let off = [0, 1].map(|one| largest_difference(&found[one].temperatures[at], &state));
        println!("{time} s: {state:.3?} off by {off:.1e} K", off = off[0]);
        println!("  with a tenth of the limit {:.1e} K", off[1]);
        assert!(off[0] < limits[0] && off[1] < limits[1]);
    }
}

/// Heat capacity of dry air per volume in J/(m³ K): 1 atm and 3.5 R for each mole.
const AIR: f64 = 3.5 * 101_325.0 / ROOM;

fn convection(height: f64) -> serde_json::Value {
    serde_json::json!({ "kind": "natural", "height": height, "factor": crate::common::exact(1.0) })
}

/// Two plates around a cavity, with natural convection inside and a given film to the room outside.
struct Pair {
    length: f64,
    height: f64,
    volume: f64,
    outer: [f64; 2],
}

impl Pair {
    const EMISSIVITY: f64 = 0.9;

    fn bodies(&self) -> [Body; 2] {
        self.outer.map(|outer| {
            let inside = skin(
                "top",
                Some("gap"),
                convection(self.height),
                Self::EMISSIVITY,
            );
            let outside = skin("bottom", None, given(outer), 0.0);
            body(self.length, 0.0, vec![inside, outside])
        })
    }

    /// Both plates and the air at `times`, by a Runge-Kutta method of fourth order with steps of 0.2 s, for a room that warms by `warming` K/s. The
    /// coefficient of natural convection comes from the function that the network uses too. Its own tests compare it with a table.
    fn by_runge_kutta(&self, times: &[f64], room: f64, warming: f64, power: f64) -> Vec<[f64; 3]> {
        const STEP: f64 = 0.2;
        let film = thermo_vision_device::Film::Natural {
            height: self.height,
            factor: serde_json::from_value(crate::common::exact(1.0)).unwrap(),
        };
        let area = self.length * WIDTH;
        let plate = stored_by(&self.bodies()[0]);
        let rates = |time: f64, [one, other, air]: [f64; 3]| {
            let room = room + warming * time;
            let radiated =
                area * SIGMA * (one.powi(4) - other.powi(4)) / (2.0 / Self::EMISSIVITY - 1.0);
            let to_air = [one, other]
                .map(|wall| area * Coefficient::of_film(&film, wall, air).secant * (wall - air));
            let out = [0, 1].map(|i| area * self.outer[i] * ([one, other][i] - room));
            [
                (power - to_air[0] - radiated - out[0]) / plate,
                (power - to_air[1] + radiated - out[1]) / plate,
                (to_air[0] + to_air[1]) / (AIR * self.volume),
            ]
        };
        let (mut state, mut steps) = ([ROOM; 3], 0);
        let at = times.iter().map(|time| {
            while f64::from(steps) * STEP < time - 0.5 * STEP {
                let now = f64::from(steps) * STEP;
                let moved =
                    |by: f64, rate: [f64; 3]| std::array::from_fn(|i| state[i] + by * rate[i]);
                let a = rates(now, state);
                let b = rates(now + 0.5 * STEP, moved(0.5 * STEP, a));
                let c = rates(now + 0.5 * STEP, moved(0.5 * STEP, b));
                let d = rates(now + STEP, moved(STEP, c));
                state = std::array::from_fn(|i| {
                    state[i] + STEP / 6.0 * (a[i] + 2.0 * b[i] + 2.0 * c[i] + d[i])
                });
                steps += 1;
            }
            state
        });
        at.collect()
    }
}

/// Evidence A, as above, for natural convection between walls of nearly the same temperature. They exchange hardly any heat, and the air only follows
/// them. Its film starts with conduction alone and becomes several times better while the air falls behind. In the cases, the outer films are equal or
/// differ by 1, 3 or 10 %, the room gets warmer at once or by 10 K/h, or both plates are heated alike.
#[test]
fn walls_of_nearly_one_temperature() {
    let small = |split: f64| Pair {
        length: 0.3,
        height: 0.1,
        volume: 1.2e-4,
        outer: [10.0, 10.0 * (1.0 + split)],
    };
    let large = Pair {
        length: 1.0,
        height: 0.5,
        volume: 7e-4,
        outer: [10.0; 2],
    };
    let cases = [
        (small(0.0), 20.0, 0.0, 0.0),
        (small(0.01), 20.0, 0.0, 0.0),
        (small(0.03), 20.0, 0.0, 0.0),
        (small(0.1), 20.0, 0.0, 0.0),
        (small(0.0), 0.0, 10.0 / 3600.0, 0.0),
        (small(0.1), 0.0, 10.0 / 3600.0, 0.0),
        (large, 0.0, 0.0, 5.0),
    ];
    let times = [10.0, 60.0, 300.0, 900.0, 3600.0];
    for (pair, jump, warming, power) in cases {
        let (device, map, mesh) = row(&pair.bodies(), &[("gap", pair.volume)], [1, 1]);
        let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
        let model = MeshedModel::new(&meshed, "rig").unwrap();
        let point = |time: f64, room: f64, power: f64| LoadPoint {
            time,
            loads: Loads {
                ambient_temperature: room,
                source_powers: vec![power; 2],
            },
        };
        let history = [
            point(0.0, ROOM, 0.0),
            point(0.0, ROOM + jump, power),
            point(3600.0, ROOM + jump + warming * 3600.0, power),
        ];
        let expected = pair.by_runge_kutta(&times, ROOM + jump, warming, power);
        println!(
            "films {:?}, room +{jump} K and {warming:.4} K/s, {power} W",
            pair.outer
        );
        let found = model.full_over_time(&history, &times).unwrap();
        let pairs = expected.iter().zip(&found.temperatures);
        let off: Vec<f64> = pairs
            .map(|(expected, found)| largest_difference(expected, found))
            .collect();
        println!(
            "  {:.4?} at 300 s, off by {off:.1e}",
            expected[2],
            off = largest_difference(&off, &[0.0; 5])
        );
        // What one piece may show is an upper limit of its error, which is much smaller as a rule.
        assert!(off.iter().all(|off| *off < 0.2 * PIECE_ERROR));
    }
}

/// Nearly no heat leaves a housing whose outer films are poor. So plates and air must have what the heater gave, less the little that the films take.
/// This shows whether the walls give the same heat to the air that it takes, though each side is computed in its own way.
#[test]
fn the_air_takes_what_the_walls_give() {
    let pair = Pair {
        length: 0.3,
        height: 0.1,
        volume: 1.2e-4,
        outer: [1e-3; 2],
    };
    let bodies = pair.bodies();
    let (device, map, mesh) = row(&bodies, &[("gap", pair.volume)], [1, 1]);
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    const STEP: f64 = 20.0;
    let times: Vec<f64> = (0..=90).map(|step| f64::from(step) * STEP).collect();
    let power = 2.0;
    let found = model
        .full_over_time(&switched_on(power, 2), &times)
        .unwrap();
    let area = pair.length * WIDTH;
    let loss = |t: &[f64]| area * 1e-3 * (t[0] + t[1] - 2.0 * ROOM);
    let (mut lost, mut worst) = (0.0, 0.0_f64);
    for (both, time) in found.temperatures.windows(2).zip(&times[1..]) {
        let [before, now] = both else { unreachable!() };
        lost += 0.5 * STEP * (loss(before) + loss(now));
        let stored = stored_by(&bodies[0]) * (now[0] + now[1] - 2.0 * ROOM)
            + AIR * pair.volume * (now[2] - ROOM);
        worst = worst.max((stored + lost - power * time).abs());
    }
    println!(
        "{worst:.2e} J of {} J are missing at most, {lost:.1} J left; {:.2?} K",
        power * times[90],
        found.temperatures[90]
    );
    // The sum for the loss has an error of some 1e-5 of it.
    assert!(worst < 1e-3);
}

/// If no piece is good enough, the search for a shorter one ends, and says when.
#[test]
fn no_piece_is_good_enough() {
    let (device, map, mesh) = row(&many_walls(0.5), &BOTH, [1, 1]);
    let meshed = MeshedDevice::new(&device, &map, &mesh).unwrap();
    let model = MeshedModel::new(&meshed, "rig").unwrap();
    // No error is below this limit.
    let error = on_one_thread(|| model.follow(&switched_on(1.0, 5), &[100.0], [STEP_ERROR, -1.0]))
        .unwrap_err();
    println!("{error}");
    assert!(matches!(error, FemError::CourseStops { time: 0.0, length } if length < 1e-7));
}
