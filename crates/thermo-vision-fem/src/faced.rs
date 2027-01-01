//! What the walls of cavities face while time passes.
//!
//! The solver takes the temperature of the air in a cavity and the radiation that arrives at its walls as given, but both follow from the
//! temperatures of the walls at the same time. Here they are parabolas over a short time. Their values in the middle and at the end must agree with
//! the walls at these times. To find them, the solver runs several times. The module [`crate::air`] has the way from the walls to the air.

use nalgebra::{DMatrix, DVector};

use crate::cavity::{Facing, radiation_at, temperature_of};
use crate::{FemError, MeshedDevice};

/// Runs of the solver after which the time is divided instead.
const MOST_RUNS: usize = 12;
/// How much smaller than the tolerance a difference must be in the first run to end the search. One run cannot tell how much of a change comes
/// back from the walls.
const AT_ONCE: f64 = 1e-2;

/// The temperature in kelvin of the air of each cavity, then the radiation that arrives at each radiator, in the unit of [`radiation_at`].
pub(crate) type Faced = DVector<f64>;

/// Temperatures of the mesh and what the walls face, at one time.
#[derive(Debug, Clone)]
pub(crate) struct State {
    pub(crate) field: Vec<f64>,
    pub(crate) faced: Faced,
}

/// What the walls face in the middle and at the end of a time.
#[derive(Debug, Clone)]
pub(crate) struct Path {
    pub(crate) middle: Faced,
    pub(crate) end: Faced,
}

/// Temperatures at some times of a run, and what the walls faced, or what follows from these temperatures.
pub(crate) struct Found {
    pub(crate) fields: Vec<Vec<f64>>,
    pub(crate) path: Path,
}

impl Found {
    pub(crate) fn into_state(mut self) -> State {
        State {
            field: self.fields.pop().unwrap_or_default(),
            faced: self.path.end,
        }
    }
}

/// A parabola through the values at the start, in the middle and at the end of a time.
#[derive(Debug, Clone)]
pub(crate) struct Curve<T> {
    pub(crate) start: T,
    pub(crate) middle: T,
    pub(crate) end: T,
}

impl Curve<f64> {
    /// The value after a part of the time.
    pub(crate) fn at(&self, share: f64) -> f64 {
        let [start, middle, end] = weights_at(share);
        start * self.start + middle * self.middle + end * self.end
    }
}

impl Curve<Faced> {
    /// The value after a part of the time.
    pub(crate) fn at(&self, share: f64) -> Faced {
        let [start, middle, end] = weights_at(share);
        &self.start * start + &self.middle * middle + &self.end * end
    }

    /// Change per second at the end of a time of this length.
    pub(crate) fn rate_at_end(&self, length: f64) -> Faced {
        (&self.start - 4.0 * &self.middle + 3.0 * &self.end) / length
    }
}

fn weights_at(share: f64) -> [f64; 3] {
    let left = 1.0 - share;
    [
        left * (1.0 - 2.0 * share),
        4.0 * share * left,
        share * (2.0 * share - 1.0),
    ]
}

impl Path {
    /// The path from `start` at a constant rate per second.
    pub(crate) fn steady(start: &Faced, rate: &Faced, length: f64) -> Self {
        Self {
            middle: start + rate * (0.5 * length),
            end: start + rate * length,
        }
    }

    pub(crate) fn curve(&self, start: &Faced) -> Curve<Faced> {
        Curve {
            start: start.clone(),
            middle: self.middle.clone(),
            end: self.end.clone(),
        }
    }

    fn joined(&self) -> DVector<f64> {
        let both = self.middle.iter().chain(&self.end).copied();
        DVector::from_iterator(2 * self.end.len(), both)
    }

    fn of_joined(joined: &DVector<f64>) -> Self {
        let count = joined.len() / 2;
        Self {
            middle: joined.rows(0, count).into_owned(),
            end: joined.rows(count, count).into_owned(),
        }
    }
}

impl MeshedDevice<'_> {
    pub(crate) fn faced(&self, facing: &Facing) -> Faced {
        let airs = facing.airs.iter().copied();
        let arriving = facing
            .radiant
            .iter()
            .map(|&surroundings| radiation_at(surroundings));
        let count = self.enclosures.len() + self.radiators.len();
        DVector::from_iterator(count, airs.chain(arriving))
    }

    /// The temperatures of the air among them.
    pub(crate) fn airs_of<'f>(&self, faced: &'f Faced) -> &'f [f64] {
        &faced.as_slice()[..self.enclosures.len()]
    }

    pub(crate) fn facing_of(&self, faced: &Faced, room: f64) -> Facing {
        let (airs, arriving) = faced.as_slice().split_at(self.enclosures.len());
        Facing {
            room,
            airs: airs.to_vec(),
            radiant: arriving
                .iter()
                .map(|&radiation| temperature_of(radiation))
                .collect(),
        }
    }

    /// Whether a parabola through these temperatures stays above 0 K. Its smallest value is at least `9/8` of the smallest of the three less `1/8` of
    /// the largest.
    pub(crate) fn possible(&self, start: &Faced, path: &Path) -> bool {
        let of = |faced: &Faced| {
            let facing = self.facing_of(faced, 0.0);
            facing.airs.into_iter().chain(facing.radiant)
        };
        let each = of(start).zip(of(&path.middle)).zip(of(&path.end));
        // A radiation below zero has no temperature, and compares as false.
        each.map(|((start, middle), end)| [start, middle, end])
            .all(|three| {
                let largest = three
                    .iter()
                    .fold(0.0, |largest: f64, &value| largest.max(value));
                three.iter().all(|&value| 9.0 * value > largest)
            })
    }

    /// The temperatures of the air of each cavity at some times after `start`, which divide `length` into an even number of equal parts.
    ///
    /// `fields` are the temperatures at these times. The means of the films are parabolas in time through each two parts. `None` if the time
    /// is too long to find the air.
    pub(crate) fn airs_at(
        &self,
        start: &State,
        fields: &[Vec<f64>],
        length: f64,
    ) -> Option<Vec<Vec<f64>>> {
        let (pairs, _) = fields.as_chunks::<2>();
        let length = length / pairs.len() as f64;
        let mut before = self.film_means(&start.field);
        let mut airs = vec![self.airs_of(&start.faced).to_vec()];
        for pair in pairs {
            let [middle, end] = [0, 1].map(|at| self.film_means(&pair[at]));
            let means = Curve {
                start: &before,
                middle: &middle,
                end: &end,
            };
            let found = self.airs_after(airs.last()?, &means, length)?;
            airs.extend(found);
            before = end;
        }
        airs.remove(0);
        Some(airs)
    }

    /// What the walls face with this air and these temperatures. Radiation follows the walls at once.
    pub(crate) fn faced_with(&self, airs: &[f64], field: &[f64]) -> Result<Faced, FemError> {
        let (emitted, _) = self.emitted(field, &[])?;
        let arriving = self.arriving(emitted.as_slice());
        let count = self.enclosures.len() + self.radiators.len();
        let airs = airs.iter().copied();
        Ok(DVector::from_iterator(count, airs.chain(arriving)))
    }
}

/// How what follows from the walls in the middle and at the end of a time depends on what they face then. Learned from the runs of the solver,
/// and kept for the next time.
#[derive(Debug, Clone)]
pub(crate) struct Gain(DMatrix<f64>);

impl Gain {
    /// Nothing comes back, as in a very short time.
    pub(crate) fn none(faced: usize) -> Self {
        Self(DMatrix::zeros(2 * faced, 2 * faced))
    }

    /// The change that ends the `difference` between what follows and what was assumed.
    fn step(&self, difference: &DVector<f64>) -> DVector<f64> {
        let count = difference.len();
        let matrix = DMatrix::identity(count, count) - &self.0;
        let step = matrix.lu().solve(difference);
        step.unwrap_or_else(|| difference.clone())
    }

    /// The smallest change that explains what a change of the assumption has led to, which is Broyden's update.
    fn learn(&mut self, assumed: &DVector<f64>, followed: &DVector<f64>) {
        let size = assumed.norm_squared();
        if size > 0.0 {
            let mut expected = DVector::zeros(followed.len());
            expected.gemv(1.0, &self.0, assumed, 0.0);
            self.0.ger(1.0 / size, &(followed - expected), assumed, 1.0);
        }
    }
}

/// One run of the solver.
struct Trial {
    assumed: DVector<f64>,
    difference: DVector<f64>,
    fields: Vec<Vec<f64>>,
}

/// Finds what the walls face during a time, and the temperatures at some times until its end.
///
/// `run` gives the temperatures and what follows from them, for an assumption, and `None` for an impossible one. All runs start from the same
/// state and the equations are linear except for the fourth power of temperatures, so a weighted mean of several runs is almost the run for the
/// mean of their assumptions. The result is the mean with the smallest difference. `None` if nothing is found in [`MOST_RUNS`] runs.
pub(crate) fn agree(
    guess: Path,
    gain: &mut Gain,
    tolerance: f64,
    run: impl Fn(&Path) -> Result<Option<Found>, FemError>,
) -> Result<Option<Found>, FemError> {
    let mut trials: Vec<Trial> = Vec::new();
    let mut assumed = guess.joined();
    while trials.len() < MOST_RUNS {
        let Some(found) = run(&Path::of_joined(&assumed))? else {
            return Ok(None);
        };
        let difference = found.path.joined() - &assumed;
        if let Some(last) = trials.last() {
            let change = &assumed - &last.assumed;
            gain.learn(&change, &(&change + &difference - &last.difference));
        }
        trials.push(Trial {
            assumed: assumed.clone(),
            difference,
            fields: found.fields,
        });
        let weights = best_mean(&trials);
        let mean = |value: &dyn Fn(&Trial) -> &DVector<f64>| {
            let pairs = trials.iter().zip(&weights);
            pairs.fold(DVector::zeros(assumed.len()), |sum, (trial, &weight)| {
                sum + value(trial) * weight
            })
        };
        let step = gain.step(&mean(&|trial| &trial.difference));
        let next = mean(&|trial| &trial.assumed) + &step;
        let enough = if trials.len() == 1 {
            AT_ONCE * tolerance
        } else {
            tolerance
        };
        if step.amax() <= enough {
            let field = |at: usize| {
                let mut field = vec![0.0; trials[0].fields[at].len()];
                for (trial, weight) in trials.iter().zip(&weights) {
                    field
                        .iter_mut()
                        .zip(&trial.fields[at])
                        .for_each(|(sum, value)| *sum += weight * value);
                }
                field
            };
            let fields = (0..trials[0].fields.len()).map(field).collect();
            let path = Path::of_joined(&next);
            return Ok(Some(Found { fields, path }));
        }
        assumed = next;
    }
    Ok(None)
}

/// Weights with the sum 1 for which the weighted sum of the differences is smallest.
fn best_mean(trials: &[Trial]) -> Vec<f64> {
    let (last, others) = trials.split_last().expect("there has been a run");
    let mut weights = vec![0.0; others.len()];
    if !others.is_empty() {
        let columns: Vec<_> = others
            .iter()
            .map(|trial| &last.difference - &trial.difference)
            .collect();
        let parts = DMatrix::from_columns(&columns).svd(true, true);
        // Directions that differ by rounding only say nothing.
        let smallest = 1e-6 * parts.singular_values.amax();
        if let Ok(found) = parts.solve(&last.difference, smallest) {
            weights.copy_from_slice(found.as_slice());
        }
    }
    let rest = 1.0 - weights.iter().sum::<f64>();
    weights.push(rest);
    weights
}
