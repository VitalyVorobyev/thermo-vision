//! Temperatures and motions over time.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use thermo_fem::linsolve::SparseCholesky;
use thermo_fem::thermal::{ThermalLoads, TransientConduction, Value};
use thermo_vision_device::{NodeBody, Part};
use thermo_vision_graph::{LoadPoint, Loads, PredictionOverTime, ThermalNetwork, Warning};

use crate::cavity::Facing;
use crate::faced::{Curve, Faced, Found, Gain, Path, State, agree};
use crate::map::material_of;
use crate::meshed::FilmPlace;
use crate::one_thread::on_one_thread;
use crate::{FemError, MeshedDevice, MeshedModel};

/// Estimated error in kelvin that one step of the solver may add to a temperature.
const STEP_ERROR: f64 = 1e-5;
/// By how much a temperature in the middle or at the end of a piece may depend, in kelvin, on whether the films keep the coefficients of the start or
/// have those of the middle of each half. The result uses the latter, whose error is much smaller.
const PIECE_ERROR: f64 = 1e-2;
/// How well what the walls of cavities face must agree with them, as a part of [`PIECE_ERROR`]: in the run through a whole piece, and in those
/// through its halves.
const ROUGH: f64 = 0.1;
const FINE: f64 = 0.01;
/// Length in seconds of the first piece after a change of the loads, if coefficients vary.
const FIRST_PIECE: f64 = 1.0;
/// A piece that must be shorter than this part of the first one tried at the same time will never be good enough.
const SHORTEST: f64 = 1e-9;
/// Largest difference in kelvin between the temperatures that the solver was given and those it starts from.
const SAME: f64 = 1e-9;

impl MeshedModel<'_> {
    /// The temperatures and motions at `times`, for loads that change with time. The device has settled under the first loads of `history`.
    ///
    /// Between two points the loads change linearly, after the last one they stay constant. Two points at the same time are a sudden change. The rules
    /// for `history` and `times` are those of [`ThermalNetwork::check_times`]. All parts need a density and a specific heat.
    ///
    /// The coefficient of natural convection follows from the mean temperature of its surface. The time is divided into pieces. In each half of a piece the
    /// coefficient is that of the middle of this half. The pieces are so short that this costs about a millikelvin as a rule.
    /// It can be ten in rare cases, and 36 was found by searching for the worst: a surface that passes the temperature of the air while the loads change
    /// slowly. This is no bound. After a long time, the result is that of [`Self::full`].
    ///
    /// In a cavity, the temperature of the air and the radiation that arrives at each wall are parabolas in time within a piece and within each of its
    /// halves. In the middle and at the end they agree with the temperatures of the walls: the radiation follows them at once, and the air by the balance
    /// of its heat, which is solved with its own short steps. The control of the length of the pieces sees the error of the parabolas. With cavities, a
    /// warm-up takes two to three times as long as without.
    ///
    /// # Errors
    ///
    /// Those of [`Self::full`] for the first loads, [`FemError::NoCapacity`], [`FemError::CourseStops`], a history or times that are not possible,
    /// and whatever prevents the solution.
    pub fn full_over_time(
        &self,
        history: &[LoadPoint],
        times: &[f64],
    ) -> Result<PredictionOverTime, FemError> {
        on_one_thread(|| self.follow(history, times, [STEP_ERROR, PIECE_ERROR]))
    }

    fn follow(
        &self,
        history: &[LoadPoint],
        times: &[f64],
        [step_error, piece_error]: [f64; 2],
    ) -> Result<PredictionOverTime, FemError> {
        let meshed = self.meshed;
        let network = ThermalNetwork::new(meshed.device);
        let (first, last) = network.check_times(history, times)?;
        let follower = Follower {
            meshed,
            capacities: meshed.capacities()?,
            varies: meshed.has_cavities()
                || meshed.films.iter().any(FilmPlace::depends_on_temperature),
            step_error,
            piece_error,
        };

        let start = self.settled(&first.loads)?;
        let mut warnings = meshed.warnings(&start.temperatures, &start.facing, true);
        warnings.extend(meshed.heat_not_in_mesh());
        let mut state = State {
            faced: meshed.faced(&start.facing),
            field: start.temperatures,
        };
        let (mut temperatures, mut motions) = (Vec::new(), Vec::new());
        let mut remaining = times.iter().copied().peekable();
        let mut record = |state: &State, now: f64| -> Result<Option<f64>, FemError> {
            while remaining.next_if(|&time| time <= now).is_some() {
                let pairs = state.field.iter().zip(&self.reference);
                let change: Vec<f64> = pairs.map(|(now, then)| now - then).collect();
                temperatures.push(meshed.means(&state.field, meshed.airs_of(&state.faced)));
                motions.push(self.motions(&change)?.relative);
            }
            Ok(remaining.peek().copied())
        };
        let mut next_output = record(&state, first.time)?;

        // The last point holds until the last output.
        let held = LoadPoint {
            time: times.last().map_or(last.time, |time| time.max(last.time)),
            loads: last.loads.clone(),
        };
        for (from, to) in history.iter().zip(history[1..].iter().chain([&held])) {
            let mut now = from.time;
            let mut proposal = if follower.varies {
                FIRST_PIECE
            } else {
                f64::INFINITY
            };
            // What the walls of cavities face does not jump, because walls and air store heat. But its rate does.
            let mut trend = Trend::none(state.faced.len());
            let mut first_tried = None;
            while now < to.time {
                let Some(output) = next_output else {
                    break;
                };
                let target = output.min(to.time);
                let gap = target - now;
                // Two equal pieces instead of a long and a very short one.
                let (length, arrives) = if proposal >= gap {
                    (gap, true)
                } else {
                    (proposal.min(0.5 * gap), false)
                };
                let then = if arrives { target } else { now + length };
                let first_length = first_tried.get_or_insert(length);
                let loads = [
                    between(from, to, now),
                    between(from, to, now + 0.25 * length),
                    between(from, to, now + 0.5 * length),
                    between(from, to, now + 0.75 * length),
                    between(from, to, then),
                ];
                let found = follower.piece(&state, &loads, length, &mut trend)?;
                let error = found.as_ref().map_or(f64::INFINITY, |(_, error)| *error);
                // The difference grows with the square of the length.
                let growth = (0.9 * (piece_error / error).sqrt()).clamp(0.2, 5.0);
                if let Some((next, _)) = found.filter(|_| error <= piece_error) {
                    (state, now) = (next, then);
                    first_tried = None;
                    let facing = meshed.facing_of(&state.faced, loads[4].ambient_temperature);
                    warnings.extend(meshed.warnings(&state.field, &facing, true));
                    next_output = record(&state, now)?;
                    // A piece cut short by an output says little about the longest one possible.
                    proposal = if length < proposal {
                        proposal.max(growth * length)
                    } else {
                        growth * length
                    };
                } else {
                    proposal = growth * length;
                    trend.gain = Gain::none(state.faced.len());
                    if proposal < SHORTEST * *first_length || now + proposal <= now {
                        return Err(FemError::CourseStops { time: now, length });
                    }
                }
            }
        }
        let warnings = Warning::worst(warnings);
        Ok(PredictionOverTime::new(temperatures, motions, warnings))
    }
}

/// The loads at a time between two points.
fn between(from: &LoadPoint, to: &LoadPoint, time: f64) -> Loads {
    if time >= to.time {
        return to.loads.clone();
    }
    let share = (time - from.time) / (to.time - from.time);
    let value = |from: f64, to: f64| from + share * (to - from);
    let (from, to) = (&from.loads, &to.loads);
    let powers = from.source_powers.iter().zip(&to.source_powers);
    Loads {
        ambient_temperature: value(from.ambient_temperature, to.ambient_temperature),
        source_powers: powers.map(|(&from, &to)| value(from, to)).collect(),
    }
}

fn largest_difference(one: &[f64], other: &[f64]) -> f64 {
    let differences = one.iter().zip(other).map(|(a, b)| (a - b).abs());
    differences.fold(0.0, f64::max)
}

/// What is known from the pieces before, to begin the next one with.
struct Trend {
    /// Change per second of what the walls of cavities face.
    rate: Faced,
    gain: Gain,
}

impl Trend {
    fn none(faced: usize) -> Self {
        Self {
            rate: Faced::zeros(faced),
            gain: Gain::none(faced),
        }
    }
}

/// Follows a device through pieces of the time.
struct Follower<'p> {
    meshed: &'p MeshedDevice<'p>,
    capacities: BTreeMap<String, f64>,
    /// Whether coefficients of films depend on temperatures, or there is a cavity.
    varies: bool,
    step_error: f64,
    piece_error: f64,
}

/// A time in which the coefficients of the films are constant, and the loads change linearly.
struct Run<'r> {
    coefficients: &'r [f64],
    loads: [&'r Loads; 2],
    length: f64,
    start: &'r State,
    /// Times of the temperatures that are needed. The last one is the end. With cavities, they divide the time into an even number of equal parts.
    ends: &'r [f64],
}

impl Follower<'_> {
    /// The state after a piece, and by how much the two ways to compute it differ in kelvin. `loads` are those at each quarter of it. `None` if the
    /// piece is too long to find what the walls of cavities face.
    fn piece(
        &self,
        start: &State,
        loads: &[Loads; 5],
        length: f64,
        trend: &mut Trend,
    ) -> Result<Option<(State, f64)>, FemError> {
        let [begin, quarter, middle, three_quarters, end] = loads;
        let of_start = self.coefficients(&start.field, self.meshed.airs_of(&start.faced), begin);
        let half = 0.5 * length;
        let whole = Run {
            coefficients: &of_start,
            loads: [begin, end],
            length,
            start,
            ends: if self.varies {
                &[0.5 * half, half, 0.75 * length, length]
            } else {
                &[length]
            },
        };
        let guess = Path::steady(&start.faced, &trend.rate, length);
        let Some(rough) = self.solve(&whole, guess, &mut trend.gain, ROUGH)? else {
            return Ok(None);
        };
        if !self.varies {
            return Ok(Some((rough.into_state(), 0.0)));
        }

        let curve = rough.path.curve(&start.faced);
        let [early, rough_middle, late, rough_end] = [0, 1, 2, 3].map(|end| &rough.fields[end][..]);
        let Some(airs) = self.meshed.airs_at(start, &rough.fields, length) else {
            return Ok(None);
        };
        // Without a cavity, only the end is needed.
        let ends = [0.5 * half, half];
        let ends = if self.meshed.has_cavities() {
            &ends[..]
        } else {
            &ends[1..]
        };
        let first = Run {
            coefficients: &self.coefficients(early, &airs[0], quarter),
            loads: [begin, middle],
            length: half,
            start,
            ends,
        };
        let guess = Path {
            middle: curve.at(0.25),
            end: curve.at(0.5),
        };
        let Some(first) = self.solve(&first, guess, &mut trend.gain, FINE)? else {
            return Ok(None);
        };
        let halfway = first.into_state();
        let second = Run {
            coefficients: &self.coefficients(late, &airs[2], three_quarters),
            loads: [middle, end],
            length: half,
            start: &halfway,
            ends,
        };
        let guess = Path {
            middle: curve.at(0.75),
            end: curve.at(1.0),
        };
        let Some(second) = self.solve(&second, guess, &mut trend.gain, FINE)? else {
            return Ok(None);
        };
        trend.rate = second.path.curve(&halfway.faced).rate_at_end(half);
        let next = second.into_state();
        // Where a surface passes the temperature of the air, the two differences at the end can cancel, but not in the middle.
        let error = largest_difference(&halfway.field, rough_middle)
            .max(largest_difference(&next.field, rough_end));
        Ok(Some((next, error)))
    }

    /// Coefficient of each film for these temperatures.
    fn coefficients(&self, field: &[f64], airs: &[f64], loads: &Loads) -> Vec<f64> {
        let means = self.meshed.film_means(field);
        let room = loads.ambient_temperature;
        let films = self.meshed.films.iter().zip(&means);
        films
            .map(|(film, &mean)| {
                let air = film.cavity.map_or(room, |cavity| airs[cavity]);
                film.state(mean, air).coefficient
            })
            .collect()
    }

    /// The result of a run in which what the walls of cavities face agrees with their temperatures, up to a part `accuracy` of the error allowed for
    /// a piece.
    fn solve(
        &self,
        run: &Run<'_>,
        guess: Path,
        gain: &mut Gain,
        accuracy: f64,
    ) -> Result<Option<Found>, FemError> {
        let meshed = self.meshed;
        let model = meshed.conduction(run.coefficients.iter().copied());
        let conduction =
            TransientConduction::new(&meshed.mesh, &model, &self.capacities, &SparseCholesky)?;
        if !meshed.has_cavities() {
            let fields = self.run(run, &conduction, &guess)?;
            return Ok(Some(Found {
                fields,
                path: guess,
            }));
        }
        agree(guess, gain, accuracy * self.piece_error, |path| {
            if !meshed.possible(&run.start.faced, path) {
                return Ok(None);
            }
            let fields = self.run(run, &conduction, path)?;
            let Some(airs) = meshed.airs_at(run.start, &fields, run.length) else {
                return Ok(None);
            };
            let [middle, end] = [fields.len() / 2 - 1, fields.len() - 1];
            let path = Path {
                middle: meshed.faced_with(&airs[middle], &fields[middle])?,
                end: meshed.faced_with(&airs[end], &fields[end])?,
            };
            Ok(Some(Found { fields, path }))
        })
    }

    /// The temperatures at the ends of a run for a path of what the walls of cavities face.
    fn run(
        &self,
        run: &Run<'_>,
        conduction: &TransientConduction<'_>,
        path: &Path,
    ) -> Result<Vec<Vec<f64>>, FemError> {
        let &Run {
            loads: [from, to],
            length,
            start,
            ends,
            ..
        } = run;
        let meshed = self.meshed;
        let line = |from: f64, to: f64| [(0.0, from), (length, to)];
        let ambient = line(from.ambient_temperature, to.ambient_temperature);
        let faced =
            [&start.faced, &path.middle, &path.end].map(|faced| meshed.facing_of(faced, 0.0));
        let curves = |of: &dyn Fn(&Facing) -> &[f64]| -> Vec<_> {
            let [start, middle, end] = faced.each_ref().map(of);
            let each = start.iter().zip(middle).zip(end);
            each.map(|((&start, &middle), &end)| {
                let curve = Curve { start, middle, end };
                move |_: [f64; 3], time: f64| curve.at(time / length)
            })
            .collect()
        };
        let airs = curves(&|facing| &facing.airs);
        let radiant = curves(&|facing| &facing.radiant);
        let [from, to] = [from, to].map(|loads| meshed.densities(&loads.source_powers));
        // Both have the same places.
        let lines = |from: &BTreeMap<String, f64>, to: &BTreeMap<String, f64>| {
            let pairs = from.iter().zip(to.values());
            let lines = pairs.map(|((name, &from), &to)| (name.clone(), line(from, to)));
            lines.collect::<BTreeMap<_, _>>()
        };
        let (volumes, areas) = (
            lines(&from.volumes, &to.volumes),
            lines(&from.areas, &to.areas),
        );
        fn tables(lines: &BTreeMap<String, [(f64, f64); 2]>) -> BTreeMap<String, Value<'_>> {
            let tables = lines
                .iter()
                .map(|(name, line)| (name.clone(), Value::Table(line)));
            tables.collect()
        }
        let loads = ThermalLoads {
            fluxes: tables(&areas),
            sources: tables(&volumes),
            ..meshed.surroundings(
                |film| match film.cavity {
                    Some(cavity) => Value::History(&airs[cavity]),
                    None => Value::Table(&ambient),
                },
                |film| match film.radiator {
                    Some(wall) => Value::History(&radiant[wall]),
                    None => Value::Table(&ambient),
                },
            )
        };

        // The solver asks for the temperature of one node after the other, but only tells the position, and at a joint two nodes share it.
        let nodes = meshed.mesh.nodes();
        let next = AtomicUsize::new(0);
        let initial = |at: [f64; 3]| {
            let node = next.fetch_add(1, Ordering::Relaxed);
            if nodes.get(node) == Some(&at) {
                start.field[node]
            } else {
                f64::NAN
            }
        };
        let mut starts_there = false;
        let mut found = vec![Vec::new(); ends.len()];
        let output = |state: &thermo_fem::thermal::TransientTemperature| {
            if state.time == 0.0 {
                starts_there = largest_difference(&state.values, &start.field) <= SAME
                    && state.values.iter().all(|value| value.is_finite());
            }
            for (found, _) in found
                .iter_mut()
                .zip(ends)
                .filter(|(_, end)| **end == state.time)
            {
                found.clone_from(&state.values);
            }
        };
        conduction.solve_adaptive(
            Value::Function(&initial),
            &loads,
            ends,
            self.step_error,
            output,
        )?;
        if starts_there && found.iter().all(|found| found.len() == start.field.len()) {
            Ok(found)
        } else {
            Err(FemError::OtherStart)
        }
    }
}

impl MeshedDevice<'_> {
    /// Heat capacity per volume of each region in J/(m³ K).
    fn capacities(&self) -> Result<BTreeMap<String, f64>, FemError> {
        let solids = self.solids.iter();
        let capacities = solids.map(|(region, solid)| {
            let missing = || FemError::NoCapacity {
                region: region.clone(),
            };
            Ok((region.clone(), solid.capacity.ok_or_else(missing)?))
        });
        capacities.collect()
    }

    /// What stores heat in the description, but is not in the mesh.
    fn heat_not_in_mesh(&self) -> impl Iterator<Item = Warning> {
        let manifest = self.device.manifest();
        let absent = |part: &&Part| !self.parts.iter().any(|(id, ..)| *id == part.id);
        let parts = manifest.parts.iter().filter(absent).map(|part| {
            let material = material_of(self.device, &part.id);
            let values = material.and_then(|material| {
                material
                    .density
                    .as_ref()
                    .zip(material.specific_heat.as_ref())
            });
            Warning::HeatNotInMesh {
                element: "part",
                id: part.id.clone(),
                capacity: values
                    .map(|(density, heat)| density.value * heat.value * part.shape.volume()),
            }
        });
        let lumps = manifest.thermal.nodes.iter().filter_map(|node| {
            let NodeBody::Lump { capacity } = &node.body else {
                return None;
            };
            Some(Warning::HeatNotInMesh {
                element: "node",
                id: node.id.clone(),
                capacity: capacity.as_ref().map(|capacity| capacity.value),
            })
        });
        parts.chain(lumps)
    }
}

#[cfg(test)]
mod tests;
