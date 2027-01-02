use nalgebra::{DMatrix, Point3, Vector3};
use serde::Serialize;

use crate::mean_square::MeanSquare;
use crate::trial::{error_after, error_from_noise};
use crate::{CompensationError, DriftEstimator, Judgement, ObservedState, StereoPair};

/// Limit of the number of sets that are tried. Each takes about a tenth of a millisecond.
const MOST_SETS: usize = 100_000;

/// Which thermometers are worth having: the best set for each number of them.
///
/// What counts is the error of the measurement that remains, not how much a temperature changes. All sets are tried, so none can be missed.
/// The best set need not contain the best one with a thermometer less: two that are good together can each be poor alone.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Placement {
    /// The best single thermometer, then the best set of two, and so on.
    pub sets: Vec<PlacementSet>,
}

/// The best set of its size.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct PlacementSet {
    /// Positions of the thermometers in the readings of the states, in ascending order. The order says nothing about their use.
    pub thermometers: Vec<usize>,
    /// The error with these thermometers.
    pub judgement: Judgement,
}

impl Placement {
    /// Finds the best sets of one, two, … and up to `most` thermometers among those whose readings are in the states.
    ///
    /// Each set is fitted to the states of `fit` and judged by those of `judge`, which should be others, both with the
    /// `noise` of a reading in kelvin. The set with the smallest root mean square distance between the measured and the true
    /// point is taken: the length of [`Judgement::remaining`]. For a stereo pair this is mostly depth. If two sets are equal, rounding can decide
    /// between them, but the same input always gives the same set.
    /// The noise must not be zero, since thermometers that show the same could not be compared without it.
    ///
    /// The time hardly depends on the number of states, since a few take the place of all. It grows with the number of sets, which may be at most 100000: with up to four thermometers,
    /// this is enough for 39 candidates.
    ///
    /// # Errors
    ///
    /// [`CompensationError::NoNoise`], [`CompensationError::InvalidNoise`], [`CompensationError::TooManySets`], and those of [`DriftEstimator::fit`] and
    /// [`Judgement::new`].
    pub fn best(
        pair: &StereoPair<'_, '_>,
        fit: &[ObservedState],
        judge: &[ObservedState],
        points: &[Point3<f64>],
        noise: f64,
        most: usize,
    ) -> Result<Self, CompensationError> {
        Self::in_addition(0, pair, fit, judge, points, noise, most)
    }

    /// As [`Self::best`], but the first `given` readings of each state are no candidates. They are used in every set, and not listed.
    pub(crate) fn in_addition(
        given: usize,
        pair: &StereoPair<'_, '_>,
        fit: &[ObservedState],
        judge: &[ObservedState],
        points: &[Point3<f64>],
        noise: f64,
        most: usize,
    ) -> Result<Self, CompensationError> {
        if noise == 0.0 {
            return Err(CompensationError::NoNoise);
        }
        if !(noise.is_finite() && noise > 0.0) {
            return Err(CompensationError::InvalidNoise { noise });
        }
        // All thermometers together, so that every reading of every state is checked: a set would hide the others.
        let all = DriftEstimator::fit(fit, noise)?;
        let Judgement { before, .. } = Judgement::new(pair, &all, judge, points, noise)?;
        let candidates = all.per_kelvin().len() - given;
        if !can_try_all(candidates, most) {
            return Err(CompensationError::TooManySets { candidates, most });
        }
        let mean_square = MeanSquare::new(pair, points)?;
        let [few_to_fit, few_to_judge] =
            [fit, judge].map(|states| Condensed::new(&mean_square, states));
        let (few_to_fit, few_to_judge) = (few_to_fit?, few_to_judge?);

        let readings_of = |set: &[usize]| -> Vec<usize> {
            (0..given).chain(set.iter().map(|it| given + it)).collect()
        };
        let mut sets = Vec::new();
        for size in 1..=most.min(candidates) {
            let mut best: Option<(f64, Vec<usize>)> = None;
            let mut set: Vec<usize> = (0..size).collect();
            loop {
                let readings = readings_of(&set);
                let estimator = few_to_fit.fit(&readings, noise)?;
                let error = few_to_judge.remaining(&mean_square, &estimator, &readings, noise)?;
                if best.as_ref().is_none_or(|(smallest, _)| error < *smallest) {
                    best = Some((error, readings));
                }
                if !advance(&mut set, candidates) {
                    break;
                }
            }
            let (_, readings) = best.expect("there is a set of each size up to all candidates");
            // The result itself comes from all states.
            let estimator = DriftEstimator::fit(&only(fit, &readings)?, noise)?;
            let judge = only(judge, &readings)?;
            sets.push(PlacementSet {
                judgement: Judgement::after(before, &mean_square, &estimator, &judge, noise)?,
                thermometers: readings[given..].to_vec(),
            });
        }
        Ok(Self { sets })
    }
}

/// Whether the sets of up to `most` thermometers are few enough.
pub(crate) fn can_try_all(candidates: usize, most: usize) -> bool {
    let (mut of_size, mut all) = (1_usize, 0_usize);
    for size in 1..=most.min(candidates) {
        // Exact, since the product has the factor `size`. Within the limit, it does not overflow.
        of_size = of_size.saturating_mul(candidates + 1 - size) / size;
        all += of_size;
        if all > MOST_SETS {
            return false;
        }
    }
    true
}

/// Makes the next set of the same size out of `0..candidates`, if there is one. Each is in ascending order.
fn advance(set: &mut [usize], candidates: usize) -> bool {
    let size = set.len();
    let Some(place) = (0..size)
        .rev()
        .find(|&place| set[place] < candidates - size + place)
    else {
        return false;
    };
    let next = set[place] + 1;
    for (value, place) in (next..).zip(place..size) {
        set[place] = value;
    }
    true
}

/// The same states with only some of the readings.
pub(crate) fn only(
    states: &[ObservedState],
    thermometers: &[usize],
) -> Result<Vec<ObservedState>, CompensationError> {
    let states = states.iter();
    states.map(|state| state.only(thermometers)).collect()
}

/// A few states in place of many, for fits and errors that are sums of squares over all.
///
/// Let `A` have a row for each of `m` states, with its readings and the drift of the pair, and let `A = Q · R` with orthonormal columns in `Q`. Then
/// `|A · x| = |Qᵀ · A · x|` for every `x`. What a fit leaves is such a product, whatever readings it uses. So the combinations `Qᵀ / √m` of the states
/// have the mean square of all states as the sum of their squares. Their number is at most that of the columns of `A`. None is larger than the states are on average, so drifts that are small
/// stay small.
struct Condensed {
    states: Vec<ObservedState>,
}

impl Condensed {
    /// The states have the same number of readings, and at least one.
    fn new(
        mean_square: &MeanSquare<'_>,
        states: &[ObservedState],
    ) -> Result<Self, CompensationError> {
        let drifts = states
            .iter()
            .map(|state| mean_square.numbers(&state.drifts));
        let drifts = drifts.collect::<Result<Vec<_>, _>>()?;
        let readings = states[0].readings.len();
        let rows =
            DMatrix::from_fn(
                states.len(),
                readings + drifts[0].len(),
                |row, column| match column.checked_sub(readings) {
                    None => states[row].readings[column],
                    Some(number) => drifts[row][number],
                },
            );
        let q = rows.qr().q();
        let weight = 1.0 / (states.len() as f64).sqrt();
        let nothing = states[0].plus(&states[0], -1.0);
        let combined = q.column_iter().map(|parts| {
            let all = states.iter().zip(parts.iter());
            all.fold(nothing.clone(), |sum, (state, part)| {
                sum.plus(state, part * weight)
            })
        });
        Ok(Self {
            states: combined.collect(),
        })
    }

    /// As [`DriftEstimator::fit`] to all states.
    fn fit(&self, readings: &[usize], noise: f64) -> Result<DriftEstimator, CompensationError> {
        // The fit takes the noise times the root of the number of states. Here the sum has the place of the mean.
        let noise = noise / (self.states.len() as f64).sqrt();
        DriftEstimator::fit(&only(&self.states, readings)?, noise)
    }

    /// The length of [`Judgement::remaining`] over all states.
    fn remaining(
        &self,
        mean_square: &MeanSquare<'_>,
        estimator: &DriftEstimator,
        readings: &[usize],
        noise: f64,
    ) -> Result<f64, CompensationError> {
        let after = error_after(mean_square, estimator, &only(&self.states, readings)?)?;
        let after: Vector3<f64> = after * (self.states.len() as f64).sqrt();
        let from_noise = error_from_noise(mean_square, estimator, noise)?;
        Ok((after.norm_squared() + from_noise.norm_squared()).sqrt())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All sets in ascending order, each once. Their number by size is known: 1, 6, 15, 20, 15, 6, 1.
    #[test]
    fn each_set_once() {
        for (size, expected) in (1..).zip([6, 15, 20, 15, 6, 1]) {
            let mut set: Vec<usize> = (0..size).collect();
            let mut all = vec![set.clone()];
            while advance(&mut set, 6) {
                all.push(set.clone());
            }
            assert_eq!(all.len(), expected);
            assert!(all.is_sorted_by(|one, next| one < next));
            let ascending = |set: &Vec<usize>| set.is_sorted_by(|one, next| one < next);
            assert!(all.iter().all(|set| ascending(set) && set[size - 1] < 6));
        }
    }

    /// 92170 and 102090 sets, and 89845 and 109293.
    #[test]
    fn how_many_can_be_tried() {
        for (candidates, most, possible) in [
            (39, 4, true),
            (40, 4, false),
            (17, 9, true),
            (17, 10, false),
            (16, 100, true),
            (0, 3, true),
            (100_000, 1, true),
            (100_001, 1, false),
            (usize::MAX / 2, 5, false),
        ] {
            assert_eq!(
                can_try_all(candidates, most),
                possible,
                "{candidates} {most}"
            );
        }
    }
}
