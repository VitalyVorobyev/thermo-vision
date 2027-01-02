//! How good the fast model of a study is.

use nalgebra::Vector3;
use thermo_vision_device::Device;
use thermo_vision_graph::{LoadPoint, Loads, Warning};

use super::tried::{
    Answers, Apart, Asked, CarriedOut, Differences, Failure, Nominal, OfDevice, Trial,
};
use super::{CompensationStudy, RemainingError, Spread};
use crate::random::Generator;
use crate::several::for_each;
use crate::{
    CompensationError, CompensationModels, CorrectionCheck, DeviceAnswers, DeviceQuestions,
    ModelError, RunQuestion, StudyError,
};

/// For a single device, both models may differ by this part of the median of what is left.
const CLEAR: f64 = 0.1;

/// A number of the study may move by this part of itself if the rougher answers are used.
const CLEAR_MOVE: f64 = 0.05;

/// An error in metres that matters to nobody.
const NOTHING: f64 = 1e-8;

/// So often another random device is drawn if the fast model has no result for it.
const MOST_DRAWS: usize = 20;

/// What the slow model says about a device.
enum Compared {
    Nominal(Result<(Apart, Vec<Warning>), CompensationError>),
    Random(Result<OfDevice, Failure>),
}

impl Trial<'_> {
    /// Adds the comparison with the slow model to a study.
    pub(super) fn check<F, S>(
        &self,
        found: CarriedOut,
        fast: impl Fn(&Device, &DeviceQuestions) -> Result<Answers, StudyError> + Sync,
        models: &CompensationModels<F, S>,
    ) -> Result<CompensationStudy, CompensationError>
    where
        F: Fn(&Device, &DeviceQuestions) -> Result<[DeviceAnswers; 2], StudyError> + Sync,
        S: Fn(&Device, &DeviceQuestions) -> Result<DeviceAnswers, StudyError> + Sync,
    {
        let CarriedOut {
            mut study,
            nominal,
            rough,
        } = found;
        let rough = rough.ok_or_else(|| StudyError::OtherResponse {
            what: "it has no rougher answer".to_owned(),
        })?;
        // The rougher answers of the checked devices say nothing.
        let fast = |device: &Device, questions: &DeviceQuestions| {
            let (best, _) = fast(device, questions)?;
            Ok((best, None))
        };
        // Other devices than those of the study. The number is arbitrary.
        let mut seeds = Generator::new(self.plan.seed ^ 0x6375_7276_6573);
        let random = (0..models.checks).map(|_| Some(seeds.seed()));
        let devices: Vec<Option<u64>> = std::iter::once(None).chain(random).collect();
        let by_slow = |device: &Device, asked: &Asked| {
            let (cases, _) = self.by_slow(device, asked, &models.slow, Vec::new())?;
            Ok(Some(cases))
        };
        let compared = for_each(&devices, models.slow_at_once, |seed| match seed {
            None => Compared::Nominal(self.check_nominal(&nominal, &models.slow)),
            Some(seed) => {
                let mut seeds = Generator::new(*seed);
                let draws = 0..MOST_DRAWS;
                let mut found = draws.map(|_| self.device(seeds.seed(), &nominal, fast, by_slow));
                // What the fast model cannot compute is missing in the study too, and counted there.
                let found = found.find(|it| !matches!(it, Err(Failure::Itself(_))));
                Compared::Random(found.unwrap_or_else(|| {
                    let reason = format!(
                        "the fast model has no result for any of {MOST_DRAWS} random devices"
                    );
                    Err(Failure::Other(reason))
                }))
            }
        });

        let mut apart = Vec::new();
        let (mut checked, mut failed, mut first_failure) = (0, 0, None);
        for found in compared {
            match found {
                Compared::Nominal(found) => {
                    let (difference, warnings) = found?;
                    apart.push(difference);
                    study.thermal_warnings = warnings;
                }
                Compared::Random(Ok(found)) => {
                    checked += 1;
                    apart.extend(found.apart);
                }
                Compared::Random(Err(Failure::Itself(reason) | Failure::Other(reason))) => {
                    failed += 1;
                    first_failure.get_or_insert(reason);
                }
            }
        }

        let events = study.events.iter().map(|found| &found.error);
        let cases: Vec<&RemainingError> = std::iter::once(&study.scenario)
            .chain(events)
            .chain([&study.all_events])
            .collect();
        let errors = |left: &dyn Fn(&RemainingError) -> Spread,
                      of: &dyn Fn(&Apart) -> &Differences| {
            let differences = apart.iter().flat_map(of);
            let differences =
                differences.map(|(case, difference)| (*difference, left(cases[*case]).median));
            let both = cases.iter().zip(&rough.cases);
            ModelError::new(
                differences,
                both.map(|(one, other)| [left(one), left(other)]),
            )
        };
        let sets = 0..study.thermometers.len();
        let nominal_model = sets
            .clone()
            .map(|set| errors(&|it| it.nominal_model[set], &|it| &it.nominal_model[set]));
        let own_runs = sets.map(|set| errors(&|it| it.own_runs[set], &|it| &it.own_runs[set]));
        let mut check = CorrectionCheck {
            doubtful: false,
            checked,
            failed,
            first_failure,
            reading_difference: apart.iter().map(|it| it.readings).fold(0.0, f64::max),
            reading_estimate: rough.readings,
            before: errors(&|it| it.before, &|it| &it.before),
            nominal_model: nominal_model.collect(),
            own_runs: own_runs.collect(),
            rough_thermometers: rough.thermometers,
        };
        check.doubtful = check.is_doubtful(&study.thermometers);
        study.fast_model = Some(check);
        Ok(study)
    }

    /// Both models of the nominal device, and its warnings in the scenario and at the ends of the conditions.
    fn check_nominal(
        &self,
        nominal: &Nominal,
        slow: impl Fn(&Device, &DeviceQuestions) -> Result<DeviceAnswers, StudyError>,
    ) -> Result<(Apart, Vec<Warning>), CompensationError> {
        let conditions = &self.plan.conditions;
        let settled = |room: f64, power: f64| {
            let mut loads = Loads::reference(self.nominal);
            loads.ambient_temperature = room;
            loads.source_powers.iter_mut().for_each(|it| *it *= power);
            RunQuestion {
                history: vec![LoadPoint { time: 0.0, loads }],
                times: vec![0.0],
            }
        };
        let ends = vec![
            settled(conditions.room[1], conditions.power[1]),
            settled(conditions.room[0], 0.0),
        ];
        let (cases, warnings) = self.by_slow(self.nominal, &nominal.asked, slow, ends)?;
        Ok((self.nominal_apart(nominal, &cases)?, warnings))
    }
}

impl CorrectionCheck {
    /// Whether one of the reasons holds for a study that chose these sets of thermometers.
    fn is_doubtful(&self, thermometers: &[Vec<String>]) -> bool {
        let corrected = self.nominal_model.iter().chain(&self.own_runs);
        let mut errors = corrected.chain([&self.before]);
        self.failed > 0
            || self.checked == 0
            || self.rough_thermometers != thermometers
            || errors.any(|error| error.doubtful)
    }
}

impl ModelError {
    /// From the differences between both models, each with what is left there, and from the numbers of the study, each with that from the rougher answers.
    fn new(
        differences: impl Iterator<Item = (Vector3<f64>, Vector3<f64>)>,
        numbers: impl Iterator<Item = [Spread; 2]>,
    ) -> Self {
        let (largest_difference, difference_part) = largest(differences);
        let moves = numbers.flat_map(|[best, rough]| {
            [
                ((best.median - rough.median).abs(), best.median),
                ((best.one_in_ten - rough.one_in_ten).abs(), best.one_in_ten),
            ]
        });
        let (estimate, estimate_part) = largest(moves);
        Self {
            largest_difference,
            difference_part,
            estimate,
            estimate_part,
            doubtful: difference_part > CLEAR || estimate_part > CLEAR_MOVE,
        }
    }
}

/// The largest errors along each axis, and the largest part that one of them is of what is left. If nothing is left, the part is large but finite.
fn largest(errors: impl Iterator<Item = (Vector3<f64>, Vector3<f64>)>) -> (Vector3<f64>, f64) {
    let (mut all, mut part) = (Vector3::zeros(), 0.0_f64);
    for (error, left) in errors {
        all = all.sup(&error);
        for (error, left) in error.iter().zip(&left) {
            if *error > NOTHING {
                part = part.max(error / left.max(NOTHING));
            }
        }
    }
    (all, part)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: f64 = 1e-5;

    fn spread() -> Spread {
        Spread {
            median: Vector3::repeat(LEFT),
            one_in_ten: Vector3::repeat(3.0 * LEFT),
        }
    }

    fn none() -> ModelError {
        ModelError::new(std::iter::empty(), std::iter::empty())
    }

    /// Each axis of each difference counts next to what is left in its own case, also if a smaller one follows.
    #[test]
    fn a_difference_from_the_slow_model() {
        for (place, axis) in (0..3).flat_map(|place| (0..3).map(move |axis| (place, axis))) {
            for (part, doubtful) in [(0.099, false), (0.101, true)] {
                let mut differences = [(Vector3::repeat(1e-8), Vector3::repeat(LEFT)); 3];
                differences[place].0[axis] = part * LEFT;
                // Much more is left in the other cases.
                for (other, (_, left)) in differences.iter_mut().enumerate() {
                    *left *= if other == place { 1.0 } else { 100.0 };
                }
                let found = ModelError::new(differences.into_iter(), std::iter::empty());
                assert_eq!(found.doubtful, doubtful, "{place} {axis} {part}");
                assert!((found.difference_part - part).abs() < 1e-12);
                assert!((found.largest_difference[axis] - part * LEFT).abs() < 1e-18);
                assert_eq!(found.estimate_part, 0.0);
            }
        }
    }

    /// Each axis of the median and of what one in ten exceeds counts next to itself, in each case and in both directions.
    #[test]
    fn a_number_that_moves() {
        for (place, number) in (0..3).flat_map(|place| (0..6).map(move |number| (place, number))) {
            for (part, doubtful) in [
                (0.0499, false),
                (-0.0499, false),
                (0.0501, true),
                (-0.0501, true),
            ] {
                let mut numbers = [[spread(); 2]; 3];
                let rough = &mut numbers[place][1];
                let axis = number % 3;
                let moved = match number < 3 {
                    true => &mut rough.median[axis],
                    false => &mut rough.one_in_ten[axis],
                };
                let length = part * *moved;
                *moved += length;
                let found = ModelError::new(std::iter::empty(), numbers.into_iter());
                assert_eq!(found.doubtful, doubtful, "{place} {number} {part}");
                assert!((found.estimate[axis] - length.abs()).abs() < 1e-18);
                assert_eq!(found.difference_part, 0.0);
            }
        }
    }

    /// Below 10 nm nothing counts, even if nothing is left.
    #[test]
    fn what_matters_to_nobody() {
        for (length, doubtful) in [(0.99e-8, false), (1.01e-8, true)] {
            let error = Vector3::new(0.0, length, 0.0);
            let found =
                ModelError::new([(error, Vector3::zeros())].into_iter(), std::iter::empty());
            assert_eq!(found.doubtful, doubtful);
            let [zero, moved] = [Vector3::zeros(), error].map(|median| Spread {
                median,
                one_in_ten: Vector3::zeros(),
            });
            let found = ModelError::new(std::iter::empty(), [[zero, moved]].into_iter());
            assert_eq!(found.doubtful, doubtful);
        }
    }

    /// Each reason is enough alone.
    #[test]
    fn each_reason_to_doubt() {
        let chosen = [vec![], vec!["a"], vec!["b", "c"]];
        let chosen = chosen.map(|set| set.into_iter().map(str::to_owned).collect::<Vec<_>>());
        let good = CorrectionCheck {
            checked: 2,
            failed: 0,
            first_failure: None,
            reading_difference: 0.0,
            reading_estimate: 0.0,
            before: none(),
            nominal_model: vec![none(); 3],
            own_runs: vec![none(); 3],
            rough_thermometers: chosen.to_vec(),
            doubtful: false,
        };
        assert!(!good.is_doubtful(&chosen));
        let doubtful = |change: &dyn Fn(&mut CorrectionCheck)| {
            let mut check = good.clone();
            change(&mut check);
            check.is_doubtful(&chosen)
        };
        assert!(doubtful(&|it| it.checked = 0));
        assert!(doubtful(&|it| it.failed = 1));
        for set in 1..3 {
            assert!(doubtful(
                &|it| it.rough_thermometers[set][0] = "d".to_owned()
            ));
        }
        assert!(doubtful(&|it| it.before.doubtful = true));
        for set in 0..3 {
            assert!(doubtful(&|it| it.nominal_model[set].doubtful = true));
            assert!(doubtful(&|it| it.own_runs[set].doubtful = true));
        }
    }
}
