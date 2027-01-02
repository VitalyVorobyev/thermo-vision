//! The settled state of a device with cavities, or of one for which the simple way fails.
//!
//! Newton's method with whole steps can leave the range of possible temperatures. Between bare walls with natural convection this is common:
//! without a difference of temperature, a film is several times poorer than in use, so the first step goes much too far. Here a step
//! must bring the unknowns nearer to what follows from them, or it is made shorter. If this does not help, a step follows in which the
//! coefficients of the films stay as they are. It changes a coefficient by less than the temperatures, because natural convection follows only the
//! fourth root of the difference.

use nalgebra::DVector;
use thermo_fem::thermal::STEFAN_BOLTZMANN;
use thermo_vision_graph::Loads;

use crate::cavity::radiation_at;
use crate::state::{Field, FilmState, Influence, SETTLED};
use crate::{FemError, MeshedDevice};

/// Fields that are computed until the search ends.
const MOST_FIELDS: usize = 200;
/// Parts of a step of Newton's method that are tried.
const PARTS: [f64; 2] = [1.0, 0.25];
/// With a reduction like this, the influences of an earlier field are good enough, and each costs as much as a solution.
const FAST: f64 = 0.1;
/// A start that is nearer than this, in kelvin, needs no other.
const NEAR: f64 = 1.0;
/// Natural convection begins to grow at this difference in kelvin instead of zero.
const FLAT: f64 = 1e-9;
/// Difference in kelvin up to which a wall has the temperature of the air.
pub(crate) const SAME: f64 = 1e-6;
/// Distance in kelvin of a device that has the temperature of its room, up to rounding.
const AT_REST: f64 = 1e-11;
/// A step in kelvin that does not matter.
const SHORT: f64 = 1e-7;
const MOST_LAST_STEPS: usize = 20;
/// Steps that are shorter than this, in kelvin, or than the other number times the largest difference from the room, can be due to rounding. If the last
/// one is longer than both, there is no result.
const LONG: f64 = 1e-3;
const LONG_PART: f64 = 1e-3;
/// By what factor the temperature of air or surroundings changes at most in one step.
const MOST_TIMES: f64 = 2.0;
/// Parts of a step with constant coefficients that are tried until the solver accepts the field.
const HELD_PARTS: [f64; 4] = [1.0, 0.5, 0.25, 0.125];
/// Largest distance that is taken for rounding, in units of the estimate. In a trial with 1100 random devices of very good conductors with films down to 0.05
/// W/(m² K), the search stopped within 12 of them.
const ROUNDED: f64 = 30.0;
/// If rounding makes more than this, in kelvin, there is no result.
const MOST_ROUNDING: f64 = 1e-4;

/// Unknowns as in [`MeshedDevice::unknowns_of`], but each film has the difference between the mean of its surface and its air. Its coefficient
/// depends on the fourth root of this number, so a difference of two rounded temperatures would be too rough.
#[derive(Debug, Clone)]
struct Guess(DVector<f64>);

/// A field with the distance of its guess from what follows from it.
struct Trial<'m> {
    guess: Guess,
    field: Field<'m>,
    off: DVector<f64>,
}

impl Trial<'_> {
    fn size(&self) -> f64 {
        self.off.amax()
    }
}

impl MeshedDevice<'_> {
    /// The temperatures that the device reaches when the loads stay constant. `start` has the unknowns to begin with.
    pub(crate) fn temperatures(
        &self,
        loads: &Loads,
        start: DVector<f64>,
    ) -> Result<Field<'_>, FemError> {
        loads.check_for(self.device)?;
        let at_room = self.all_at(loads.ambient_temperature);
        if !self.has_cavities() {
            let whole = self.whole_steps(loads, &start);
            let whole = whole.or_else(|_| self.whole_steps(loads, &at_room));
            if whole.is_ok() {
                return whole;
            }
        }
        // The linear response is a good start. Far away from the reference state it may be a bad one, or not possible at all.
        let begin = |unknowns: &DVector<f64>| self.trial(loads, self.guess(unknowns, loads));
        let has_power = loads.source_powers.iter().any(|&power| power != 0.0);
        let start = if has_power { start } else { at_room.clone() };
        let start = match begin(&start) {
            Ok(near) if near.size() <= NEAR || start == at_room => near,
            Ok(far) => {
                let other = begin(&at_room)?;
                if far.size() <= other.size() {
                    far
                } else {
                    other
                }
            }
            Err(_) => begin(&at_room)?,
        };
        match self.search(loads, start) {
            Ok(Trial {
                guess, mut field, ..
            }) => {
                // A wall that gives no heat to its cavity has the temperature of the air. The difference is only rounding, and the slope of the
                // coefficient there would be huge and wrong.
                for ((place, film), &difference) in
                    self.films.iter().zip(&mut field.films).zip(&guess.0)
                {
                    if place.skin.cavity.is_some() && difference.abs() <= SAME {
                        *film = film.held();
                    }
                }
                Ok(field)
            }
            Err(error) => {
                // Without power, everything has the temperature of the room. If heat could not leave from there, there is nothing to find.
                let at_rest = Loads {
                    source_powers: vec![0.0; loads.source_powers.len()],
                    ..loads.clone()
                };
                let field = self.trial(&at_rest, self.guess(&at_room, loads))?.field;
                let influences = self.influences(&field, &at_rest)?;
                self.check_cooled(&field, &influences)?;
                Err(error)
            }
        }
    }

    /// The guess for unknowns that have the mean temperature of each film.
    fn guess(&self, means: &DVector<f64>, loads: &Loads) -> Guess {
        let mut guess = means.clone();
        for (row, film) in self.films.iter().enumerate() {
            let air = film
                .skin
                .cavity
                .map_or(loads.ambient_temperature, |cavity| self.airs(means)[cavity]);
            guess[row] -= air;
        }
        Guess(guess)
    }

    fn trial(&self, loads: &Loads, guess: Guess) -> Result<Trial<'_>, FemError> {
        let Guess(unknowns) = &guess;
        let facing = self.facing(unknowns, loads.ambient_temperature);
        let films: Vec<FilmState> = self
            .films
            .iter()
            .zip(unknowns)
            .map(|(film, &difference)| {
                // Without it, the search would follow rounding where a wall has the temperature of the air, because the slope has no limit there.
                let beyond = (difference.abs() - FLAT).max(0.0).copysign(difference);
                film.skin
                    .state_at(beyond, facing.air(film) + 0.5 * difference)
            })
            .collect();
        let field = self.field(films, facing, loads)?;
        let means = self.film_means(&field.temperatures);
        let airs: Vec<f64> = (0..self.enclosures.len())
            .map(|cavity| {
                let air = field.facing.airs[cavity];
                self.mean_at_walls(&field, cavity, |film| means[film] - air)
            })
            .collect();
        let (emitted, _) = self.emitted(&field.temperatures, &[])?;
        let radiators = unknowns.rows(self.radiator_row(0), self.radiators.len());
        let differences = self
            .films
            .iter()
            .enumerate()
            .map(|(row, film)| means[row] - field.facing.air(film) - unknowns[row]);
        let differences = DVector::from_iterator(self.films.len(), differences);
        let off = self.joined(differences, airs.into_iter(), &(emitted - radiators));
        Ok(Trial { guess, field, off })
    }

    /// The guess after a part of a step. No temperature of air or surroundings gets more than twice as high or less than half as high.
    fn moved(&self, from: &Guess, step: &DVector<f64>, part: f64) -> Guess {
        let mut guess = from.0.clone();
        let airs = self.films.len();
        let radiators = self.radiator_row(0);
        for row in airs..guess.len() {
            let most = if row < radiators {
                MOST_TIMES
            } else {
                MOST_TIMES.powi(4)
            };
            let now = guess[row];
            guess[row] = (now + part * step[row]).clamp(now / most, now * most);
        }
        for (row, film) in self.films.iter().enumerate() {
            let air = film
                .skin
                .cavity
                .map_or(0.0, |cavity| guess[airs + cavity] - from.0[airs + cavity]);
            guess[row] += part * step[row] - air;
        }
        Guess(guess)
    }

    /// Goes from guess to guess until the largest difference between one and what follows from it is small.
    fn search<'s>(&'s self, loads: &Loads, start: Trial<'s>) -> Result<Trial<'s>, FemError> {
        let mut now = start;
        let mut closest = now.size();
        let mut influences: Vec<Influence> = Vec::new();
        let mut fields = 1;
        while now.size() > SETTLED.max(self.rounding(&now.field)) {
            if fields >= MOST_FIELDS {
                return Err(FemError::DoesNotSettle { change: closest });
            }
            let fresh = influences.is_empty();
            if fresh {
                influences = self.influences(&now.field, loads)?;
            }
            let step = |follow| self.solve_unknowns(&now.field, &influences, &now.off, 0.0, follow);
            let mut nearer = None;
            // Influences of an earlier field are good for a whole step, or not at all.
            let parts = if fresh { &PARTS[..] } else { &PARTS[..1] };
            if let Ok(step) = step(true) {
                for &part in parts {
                    let guess = self.moved(&now.guess, &step, part);
                    fields += 1;
                    let trial = self.trial(loads, guess).ok();
                    nearer = trial.filter(|trial| trial.size() <= (1.0 - 0.5 * part) * now.size());
                    if nearer.is_some() {
                        break;
                    }
                }
            }
            let next = match nearer {
                Some(nearer) => {
                    if nearer.size() > FAST * now.size() {
                        influences.clear();
                    }
                    nearer
                }
                None if !fresh => {
                    influences.clear();
                    continue;
                }
                None => {
                    let step =
                        step(false).map_err(|_| FemError::DoesNotSettle { change: closest })?;
                    let mut parts = HELD_PARTS.iter();
                    let next = parts.find_map(|&part| {
                        fields += 1;
                        let guess = self.moved(&now.guess, &step, part);
                        self.trial(loads, guess).ok()
                    });
                    influences.clear();
                    let Some(next) = next else {
                        return Err(FemError::DoesNotSettle { change: closest });
                    };
                    next
                }
            };
            now = next;
            closest = closest.min(now.size());
        }
        self.finish(loads, now, influences)
    }

    /// The last steps, until the next one would be so short that it does not matter.
    ///
    /// Where nearly all heat of a cavity comes back to its walls, a tiny distance can still need a long step. So here a step counts if the next one is
    /// shorter. Rounding may prevent that the steps get short. Then the result is the field with the shortest one, or none if it is still long.
    fn finish<'s>(
        &'s self,
        loads: &Loads,
        start: Trial<'s>,
        influences: Vec<Influence>,
    ) -> Result<Trial<'s>, FemError> {
        if start.size() <= AT_REST {
            return Ok(start);
        }
        let mut fresh = influences.is_empty();
        let mut influences = if fresh {
            self.influences(&start.field, loads)?
        } else {
            influences
        };
        let step_from = |trial: &Trial<'_>, influences: &[Influence]| {
            self.solve_unknowns(&trial.field, influences, &trial.off, 0.0, true)
        };
        let longest = |trial: &Trial<'_>| {
            let room = loads.ambient_temperature;
            let temperatures = trial.field.temperatures.iter();
            let rise = temperatures.fold(0.0_f64, |rise, at| rise.max((at - room).abs()));
            LONG.max(LONG_PART * rise)
        };
        let mut step = step_from(&start, &influences)?;
        let mut change = step.amax();
        let (mut guess, mut best) = (start.guess.clone(), start);
        for _ in 0..MOST_LAST_STEPS {
            if change <= SHORT {
                break;
            }
            let trial = self.trial(loads, self.moved(&guess, &step, 1.0)).ok();
            let after = trial.and_then(|trial| {
                let next = step_from(&trial, &influences).ok()?;
                Some((trial, next))
            });
            let is_slow = match after {
                Some((trial, next)) if next.amax() < change => {
                    let is_slow = next.amax() > FAST * change;
                    change = next.amax();
                    (guess, step) = (trial.guess.clone(), next);
                    best = trial;
                    fresh = fresh && !is_slow;
                    is_slow
                }
                // Short steps that do not get shorter follow rounding. One of the next may still be better.
                Some((trial, next)) if fresh && next.amax() <= longest(&best) => {
                    (guess, step) = (trial.guess, next);
                    false
                }
                _ if fresh => break,
                _ => true,
            };
            if is_slow {
                influences = self.influences(&best.field, loads)?;
                step = step_from(&best, &influences)?;
                change = step.amax();
                guess = best.guess.clone();
                fresh = true;
            }
        }
        if change <= longest(&best) {
            Ok(best)
        } else {
            Err(FemError::DoesNotSettle { change })
        }
    }

    /// Distance in kelvin that remains only because the solver rounds.
    ///
    /// A part that conducts well and gives little heat away has one temperature, which follows from a small sum of large numbers. So its error
    /// is that of a temperature, times the conductance inside of the part over that of its films.
    fn rounding(&self, field: &Field<'_>) -> f64 {
        let largest = |values: &mut dyn Iterator<Item = f64>| values.fold(0.0, f64::max);
        let warmest = largest(&mut field.temperatures.iter().copied());
        let inside = largest(&mut self.solids.iter().map(|(name, solid)| {
            let region = self.mesh.region(name);
            let volume = region.map_or(0.0, |region| self.mesh.volume(region));
            solid.conductivity.tensor()[0][0] * libm::cbrt(volume)
        }));
        let films = self.films.iter().zip(&field.films);
        let given = films.map(|(place, film)| {
            let radiation = place.skin.emissivity * STEFAN_BOLTZMANN * 4.0 * warmest.powi(3);
            place.skin.area * (film.coefficient + radiation)
        });
        let least = given.fold(f64::INFINITY, f64::min);
        let estimate = f64::EPSILON * (warmest * inside / least).max(radiation_at(warmest));
        (ROUNDED * estimate).min(MOST_ROUNDING)
    }
}
