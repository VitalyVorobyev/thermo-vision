//! Temperatures over time in the fields of a small model.
//!
//! The steps are those of Euler's method, linearly implicit, so a part that settles in seconds does not force short steps. The same step is made in
//! one, two, three and four pieces. Each time the error has the same series in the length of a piece, so the four results together give one of
//! the fourth order (Aitken and Neville), and the last improvement is the estimate of its error.

use nalgebra::DVector;
use thermo_vision_graph::{LoadPoint, Loads};

use super::balance::Balance;
use crate::FemError;
use crate::course::between;

const STAGES: usize = 4;
/// Length in seconds of the first step after a change of the loads.
const FIRST: f64 = 1.0;
/// A step that must be shorter than this, in seconds, will never be good enough.
const SHORTEST: f64 = 1e-9;

impl Balance<'_> {
    /// The unknowns at each of `times`, from a state at the first point of `history`. Both must have been checked. Each step may add `tolerance`
    /// to an error, in kelvin.
    pub(super) fn follow(
        &self,
        start: &DVector<f64>,
        history: &[LoadPoint],
        times: &[f64],
        tolerance: f64,
    ) -> Result<Vec<DVector<f64>>, FemError> {
        let mut found = Vec::with_capacity(times.len());
        let (Some(first), Some(last)) = (history.first(), history.last()) else {
            return Ok(found);
        };
        let mut state = start.clone();
        let mut remaining = times.iter().copied().peekable();
        while remaining.next_if(|&time| time <= first.time).is_some() {
            found.push(state.clone());
        }
        // The last point holds until the last output.
        let held = LoadPoint {
            time: times.last().map_or(last.time, |time| time.max(last.time)),
            loads: last.loads.clone(),
        };
        for (from, to) in history.iter().zip(history[1..].iter().chain([&held])) {
            let mut now = from.time;
            let mut proposal = FIRST;
            while now < to.time {
                let Some(&output) = remaining.peek() else {
                    break;
                };
                let target = output.min(to.time);
                let gap = target - now;
                // Two equal steps instead of a long and a very short one.
                let (length, arrives) = if proposal >= gap {
                    (gap, true)
                } else {
                    (proposal.min(0.5 * gap), false)
                };
                let (next, error) = match self.step(&state, [from, to], now, length) {
                    Some((next, error)) => (Some(next), error),
                    None => (None, f64::INFINITY),
                };
                // The error of a step grows with the fourth power of its length.
                let growth = (0.8 * (tolerance / error).sqrt().sqrt()).clamp(0.2, 6.0);
                if let Some(next) = next.filter(|_| error <= tolerance) {
                    state = next;
                    now = if arrives { target } else { now + length };
                    // A step cut short by an output says little about the longest one possible.
                    proposal = if length < proposal {
                        proposal.max(growth * length)
                    } else {
                        growth * length
                    };
                    while remaining.next_if(|&time| time <= now).is_some() {
                        found.push(state.clone());
                    }
                } else {
                    proposal = growth * length;
                    if proposal < SHORTEST || now + proposal <= now {
                        return Err(FemError::CourseStops { time: now, length });
                    }
                }
            }
        }
        Ok(found)
    }

    /// The state after a step and the estimate of its error in kelvin. `None` if the step leads nowhere.
    fn step(
        &self,
        start: &DVector<f64>,
        [from, to]: [&LoadPoint; 2],
        now: f64,
        length: f64,
    ) -> Option<(DVector<f64>, f64)> {
        let loads = |time: f64| -> Loads { between(from, to, time) };
        let (_, slopes) = self.heat_and_slopes(start, &loads(now));
        let mut before: Vec<DVector<f64>> = Vec::new();
        let mut error = f64::INFINITY;
        for pieces in 1..=STAGES {
            let piece = length / pieces as f64;
            let matrix = self.step_matrix(&slopes, piece);
            let mut state = start.clone();
            for done in 1..=pieces {
                // Loads that change count with their value at the end of the piece.
                let heat = self.heat(&state, &loads(now + piece * done as f64));
                state += matrix.solve(&(heat * piece))?;
            }
            let mut better = vec![state];
            for (order, coarse) in before.iter().enumerate() {
                let ratio = pieces as f64 / (pieces - order - 1) as f64;
                let fine = &better[order];
                let next = fine + (fine - coarse) / (ratio - 1.0);
                better.push(next);
            }
            if let [.., one, other] = &better[..] {
                error = (other - one).amax();
            }
            before = better;
        }
        let state = before.pop()?;
        let is_finite = error.is_finite() && state.iter().all(|value| value.is_finite());
        is_finite.then_some((state, error))
    }
}
