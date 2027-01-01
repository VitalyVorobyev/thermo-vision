use nalgebra::Point3;
use serde::Serialize;

use crate::mean_square::MeanSquare;
use crate::{CompensationError, DriftEstimator, Judgement, ObservedState, StereoPair};

/// Which thermometers are worth having: a list in the order of their use.
///
/// The choice is greedy. The first thermometer is the one that is best alone, the next one the best in addition to it, and so on.
/// What counts is the error of the measurement that remains, not how much a temperature changes. The best set of a given
/// size can be a different one; to find it, one would have to try all.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Placement {
    /// The thermometers in the order of the choice, each with the error that remains together with those before it.
    pub steps: Vec<PlacementStep>,
}

/// One more thermometer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[non_exhaustive]
pub struct PlacementStep {
    /// Position of the thermometer in the readings of the states.
    pub thermometer: usize,
    /// The error with this thermometer and all those before it.
    pub judgement: Judgement,
}

impl Placement {
    /// Chooses up to `most` thermometers among those whose readings are in the states.
    ///
    /// Each candidate set is fitted to the states of `fit` and judged by those of `judge`, which should be others, both with the
    /// `noise` of a reading in kelvin. The set with the smallest root mean square distance between the measured and the true
    /// point is taken: the length of [`Judgement::remaining`]. For a stereo pair this is mostly depth. Of equal sets, it is the first.
    /// The noise must not be zero, since thermometers that show the same could not be compared without it.
    ///
    /// # Errors
    ///
    /// [`CompensationError::NoNoise`], [`CompensationError::InvalidNoise`], and those of [`DriftEstimator::fit`] and [`Judgement::new`].
    pub fn greedy(
        pair: &StereoPair<'_, '_>,
        fit: &[ObservedState],
        judge: &[ObservedState],
        points: &[Point3<f64>],
        noise: f64,
        most: usize,
    ) -> Result<Self, CompensationError> {
        Self::in_addition(0, pair, fit, judge, points, noise, most)
    }

    /// As [`Self::greedy`], but the first `given` readings of each state are no candidates. They are used from the beginning.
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
        let mean_square = MeanSquare::new(pair, points)?;
        let mut left: Vec<usize> = (given..all.per_kelvin().len()).collect();
        let mut chosen: Vec<usize> = (0..given).collect();
        let mut steps = Vec::new();
        while !left.is_empty() && steps.len() < most {
            let mut best: Option<(usize, PlacementStep)> = None;
            for (position, &thermometer) in left.iter().enumerate() {
                chosen.push(thermometer);
                let only = |states: &[ObservedState]| -> Result<Vec<_>, _> {
                    states.iter().map(|state| state.only(&chosen)).collect()
                };
                let estimator = DriftEstimator::fit(&only(fit)?, noise)?;
                let judgement =
                    Judgement::after(before, &mean_square, &estimator, &only(judge)?, noise)?;
                chosen.pop();
                let error = |judgement: &Judgement| judgement.remaining().norm();
                if best.is_none_or(|(_, step)| error(&judgement) < error(&step.judgement)) {
                    best = Some((
                        position,
                        PlacementStep {
                            thermometer,
                            judgement,
                        },
                    ));
                }
            }
            if let Some((position, step)) = best {
                left.remove(position);
                chosen.push(step.thermometer);
                steps.push(step);
            }
        }
        Ok(Self { steps })
    }
}
