//! The air in cavities while the temperatures of the walls change.
//!
//! The air takes `C dT/dt = Σ A h (T_wall − T)` from its walls. With natural convection, `h` depends on the same difference. Where the walls have nearly
//! the same temperature, `h` grows several times while the air falls behind them, so no single delay describes the air. The equation has one unknown
//! for each cavity and is solved with its own short steps.

use nalgebra::DVector;

use crate::MeshedDevice;
use crate::cavity::Enclosure;
use crate::faced::Curve;

/// Estimated error in kelvin that one step may add.
const STEP_ERROR: f64 = 1e-7;
/// The air changes within seconds, but one call may cover years. Steps grow five times at most, so this is enough for both.
const MOST_STEPS: usize = 20_000;
/// A change in kelvin below which an implicit step has its temperature.
const FOUND: f64 = 1e-11;
const MOST_ROUNDS: usize = 100;

/// Part of a step that each of the two stages covers, `1 − 1/√2`. With it, the method is of second order, and a large step leads to the balance.
const STAGE: f64 = 1.0 - std::f64::consts::FRAC_1_SQRT_2;

impl MeshedDevice<'_> {
    /// The temperatures of the air in the middle and at the end of a time of this `length`, in which the mean temperatures of the films are parabolas.
    ///
    /// `None` if they cannot be found.
    pub(crate) fn airs_after(
        &self,
        airs: &[f64],
        means: &Curve<&DVector<f64>>,
        length: f64,
    ) -> Option<[Vec<f64>; 2]> {
        let mut found = [Vec::new(), Vec::new()];
        for (enclosure, &start) in self.enclosures.iter().zip(airs) {
            let middle = self.follow_walls(enclosure, means, length, start, [0.0, 0.5])?;
            let end = self.follow_walls(enclosure, means, length, middle, [0.5, 1.0])?;
            found[0].push(middle);
            found[1].push(end);
        }
        Some(found)
    }

    /// The air after the part of the time between two shares of it. Each step is done once and again as two halves, which shows its error.
    fn follow_walls(
        &self,
        enclosure: &Enclosure,
        means: &Curve<&DVector<f64>>,
        length: f64,
        mut air: f64,
        [from, to]: [f64; 2],
    ) -> Option<f64> {
        let step = |air, share, part| self.air_step(enclosure, means, length, air, share, part);
        let mut now = from;
        let mut part = to - from;
        for _ in 0..MOST_STEPS {
            let left = to - now;
            let last = part >= left;
            let taken = if last { left } else { part };
            let half = 0.5 * taken;
            let whole = step(air, now, taken)?;
            let halves = step(step(air, now, half)?, now + half, half)?;
            let error = (whole - halves).abs() / 3.0;
            let growth = (0.9 * libm::cbrt(STEP_ERROR / error)).clamp(0.1, 5.0);
            if error <= STEP_ERROR {
                air = halves;
                if last {
                    return Some(air);
                }
                now += taken;
            }
            part = growth * taken;
        }
        None
    }

    /// One step of the two-stage implicit Runge-Kutta method of second order for stiff equations.
    fn air_step(
        &self,
        enclosure: &Enclosure,
        means: &Curve<&DVector<f64>>,
        length: f64,
        air: f64,
        share: f64,
        part: f64,
    ) -> Option<f64> {
        let weight = STAGE * part * length / enclosure.capacity;
        let stage = |known, share| self.air_stage(enclosure, means, weight, known, share);
        let first = stage(air, share + STAGE * part)?;
        let known = air + (1.0 - STAGE) / STAGE * (first - air);
        stage(known, share + part)
    }

    /// The temperature `T` that is `known + weight Q(T)`, with the heat `Q` in W that the air takes at one time.
    ///
    /// The heat falls with the temperature of the air. So the distance from the solution is at most what is left of the equation, on a known side.
    fn air_stage(
        &self,
        enclosure: &Enclosure,
        means: &Curve<&DVector<f64>>,
        weight: f64,
        known: f64,
        share: f64,
    ) -> Option<f64> {
        let mean = |film: usize| {
            let Curve { start, middle, end } = means;
            Curve {
                start: start[film],
                middle: middle[film],
                end: end[film],
            }
            .at(share)
        };
        let walls: Vec<(usize, f64)> = enclosure
            .walls
            .iter()
            .map(|&film| (film, mean(film)))
            .collect();
        // The solution is between `known` and the walls.
        let temperatures = || walls.iter().map(|&(_, wall)| wall);
        let mut low = temperatures().fold(known, f64::min);
        let mut high = temperatures().fold(known, f64::max);
        if !(low > 0.0 && high.is_finite()) {
            return None;
        }
        let mut air = known;
        for _ in 0..MOST_ROUNDS {
            let (mut heat, mut slope) = (0.0, 0.0);
            for &(film, wall) in &walls {
                let place = &self.films[film].skin;
                let state = place.state(wall, air);
                heat += place.area * state.coefficient * (wall - air);
                slope += place.area * state.per_kelvin_of_air(wall - air);
            }
            let left = known + weight * heat - air;
            if left > 0.0 {
                low = air;
            } else {
                high = air;
            }
            let newton = air + left / (1.0 + weight * slope);
            let next = if newton >= low && newton <= high {
                newton
            } else {
                0.5 * (low + high)
            };
            if (next - air).abs() <= FOUND {
                return Some(next);
            }
            air = next;
        }
        None
    }
}
