use serde::{Deserialize, Serialize};
use thermo_vision_device::{Device, Problem};
use thermo_vision_graph::{LoadPoint, Loads};

use crate::violations::Violations;

/// Each one adds a column per load to every fit.
const MOST_COPIES: usize = 10;

/// Loads that a device knows while it is in use: the temperature of the room from a thermometer in the air, and the power of each heat
/// source. A correction can use them like thermometers.
///
/// What counts is the change since the calibration. So the loads must be known there, too, in the settled state that is the reference of the
/// device. The thermometers follow the loads only after some time. So each load can come with slow copies of itself, as if it had a large
/// thermal mass: `τ · dy/dt = load − y`. A fit to them learns a linear thermal network without knowing its parts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct KnownLoads {
    /// Standard deviation of the temperature of the room in kelvin, above zero.
    pub ambient_noise: f64,
    /// Standard deviation of the power of each heat source in watts, above zero. An error that is always the same part of the power does
    /// not count for a fit to runs of the device, which absorbs it. For a fit to the nominal model it does.
    pub power_noise: f64,
    /// Time constants of the slow copies in seconds, at most 10. Without any, only the loads of the moment are known.
    pub memory: Vec<f64>,
}

impl KnownLoads {
    /// `path` is the place of the known loads.
    pub(crate) fn check(&self, path: &str, violations: &mut Violations) {
        violations.above_zero(self.ambient_noise, &format!("{path}.ambient_noise"));
        violations.above_zero(self.power_noise, &format!("{path}.power_noise"));
        for (index, &constant) in self.memory.iter().enumerate() {
            violations.above_zero(constant, &format!("{path}.memory[{index}]"));
        }
        let count = self.memory.len();
        violations.unless(count <= MOST_COPIES, &format!("{path}.memory"), || {
            Problem::NonPhysical {
                value: count as f64,
                rule: "at most 10 time constants are possible",
            }
        });
    }

    /// The number of readings for each state.
    pub(crate) fn count(&self, device: &Device) -> usize {
        (1 + device.manifest().thermal.sources.len()) * (1 + self.memory.len())
    }

    /// For each of the times, which are in order: the changes of all loads since the reference state of the device, then their slow copies
    /// for each time constant. Before the history, everything has settled. If a load jumps at one of the times, it still has the old value.
    ///
    /// The units are such that each reading has the standard deviation `noise`, independent of the others. That is too much for the slow copies if
    /// the error is white, which they average, and too little for an offset, which a load and its copies have together.
    pub(crate) fn readings(
        &self,
        device: &Device,
        history: &[LoadPoint],
        times: &[f64],
        noise: f64,
    ) -> Vec<Vec<f64>> {
        let reference = Loads::reference(device);
        let scaled = |loads: &Loads| -> Vec<f64> {
            let ambient = loads.ambient_temperature - reference.ambient_temperature;
            let powers = loads.source_powers.iter().zip(&reference.source_powers);
            let powers = powers.map(|(now, then)| (now - then) * (noise / self.power_noise));
            let ambient = std::iter::once(ambient * (noise / self.ambient_noise));
            ambient.chain(powers).collect()
        };
        let Some((first, mut rest)) = history.split_first() else {
            return Vec::new();
        };
        let mut time = first.time;
        let mut now = scaled(&first.loads);
        let mut copies = vec![now.clone(); self.memory.len()];
        // The loads go evenly from `now` to `end`.
        let mut advance = |time: &mut f64, now: &mut Vec<f64>, to: f64, end: Vec<f64>| {
            let step = to - *time;
            if step > 0.0 {
                for (copy, constant) in copies.iter_mut().zip(&self.memory) {
                    let left = libm::exp(-step / constant);
                    for ((slow, from), to) in copy.iter_mut().zip(now.iter()).zip(&end) {
                        // Behind a steady rise, the copy stays back by this much.
                        let behind = constant * (to - from) / step;
                        *slow = to - behind + (*slow - from + behind) * left;
                    }
                }
            }
            (*time, *now) = (to, end);
            copies.concat()
        };
        let mut readings = Vec::with_capacity(times.len());
        for &at in times {
            while let [point, later @ ..] = rest
                && point.time < at
            {
                advance(&mut time, &mut now, point.time, scaled(&point.loads));
                rest = later;
            }
            let end = match rest.first() {
                Some(point) if at > time => {
                    let part = (at - time) / (point.time - time);
                    let end = scaled(&point.loads);
                    now.iter()
                        .zip(end)
                        .map(|(from, to)| from + (to - from) * part)
                        .collect()
                }
                _ => now.clone(),
            };
            let slow = advance(&mut time, &mut now, at, end);
            readings.push([now.clone(), slow].concat());
        }
        readings
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEMORY: [f64; 2] = [300.0, 5000.0];

    fn device() -> Device {
        let text = include_str!("../../../examples/stereo-rig.json");
        Device::from_json(text).expect("the example is valid")
    }

    /// The room is so much warmer than in the reference state, and the board has so much more power.
    fn point(time: f64, [room, board]: [f64; 2]) -> LoadPoint {
        let mut loads = Loads::reference(&device());
        loads.ambient_temperature += room;
        loads.source_powers[0] += board;
        LoadPoint { time, loads }
    }

    fn readings(history: &[LoadPoint], times: &[f64]) -> Vec<Vec<f64>> {
        let loads = KnownLoads {
            ambient_noise: 0.5,
            power_noise: 0.02,
            memory: MEMORY.to_vec(),
        };
        let device = device();
        let readings = loads.readings(&device, history, times, 0.1);
        assert!(readings.iter().all(|r| r.len() == loads.count(&device)));
        readings
    }

    /// The room and the board, without a copy, and for each time constant. The other sources never change.
    #[track_caller]
    fn check(readings: &[f64], room: [f64; 3], board: [f64; 3]) {
        for part in 0..3 {
            // 0.1 K / 0.5 K and 0.1 K / 0.02 W.
            let expected = [0.2 * room[part], 5.0 * board[part], 0.0, 0.0];
            let found = &readings[4 * part..][..4];
            for (found, expected) in found.iter().zip(expected) {
                assert!(
                    (found - expected).abs() < 1e-11,
                    "{part}: {found} {expected}"
                );
            }
        }
    }

    /// Evidence A. A step at 100 s, and the step back at 700 s: `1 − exp(−t/τ)`, and the superposition of both.
    #[test]
    fn steps() {
        let [low, high] = [[2.0, -3.0], [6.0, -1.0]];
        let history = [
            point(0.0, low),
            point(100.0, low),
            point(100.0, high),
            point(700.0, high),
            point(700.0, low),
        ];
        let times = [0.0, 100.0, 100.0, 250.0, 700.0, 4000.0];
        let up = |time: f64, constant: f64| {
            let since = |start: f64| 1.0 - libm::exp(-(time - start).max(0.0) / constant);
            since(100.0) - since(700.0)
        };
        let now = [0.0, 0.0, 0.0, 1.0, 1.0, 0.0];
        for ((time, now), found) in times.iter().zip(now).zip(readings(&history, &times)) {
            let parts = [now, up(*time, MEMORY[0]), up(*time, MEMORY[1])];
            check(
                &found,
                parts.map(|part| 2.0 + 4.0 * part),
                parts.map(|part| -3.0 + 2.0 * part),
            );
        }
    }

    /// Evidence A. A ramp from 0 to 1000 s: `(t − τ (1 − exp(−t/τ))) / 1000 s`, and after its end the copy comes closer by `exp(−t/τ)`.
    #[test]
    fn a_ramp() {
        let history = [point(0.0, [0.0, 0.0]), point(1000.0, [10.0, 4.0])];
        let times = [10.0, 400.0, 1000.0, 1001.0, 9000.0];
        for (&time, found) in times.iter().zip(readings(&history, &times)) {
            let copy = |constant: f64| {
                let during = time.min(1000.0);
                let end = (during - constant * (1.0 - libm::exp(-during / constant))) / 1000.0;
                1.0 - (1.0 - end) * libm::exp(-(time - during) / constant)
            };
            let parts = [(time / 1000.0).min(1.0), copy(MEMORY[0]), copy(MEMORY[1])];
            check(
                &found,
                parts.map(|part| 10.0 * part),
                parts.map(|part| 4.0 * part),
            );
        }
    }
}
