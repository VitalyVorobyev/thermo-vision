//! Temperatures and motions over time.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use nalgebra::DVector;
use thermo_fem::linsolve::SparseCholesky;
use thermo_fem::thermal::{ThermalLoads, TransientConduction, Value};
use thermo_vision_device::{NodeBody, Part};
use thermo_vision_graph::{LoadPoint, Loads, PredictionOverTime, ThermalNetwork, Warning};

use crate::map::material_of;
use crate::meshed::FilmPlace;
use crate::one_thread::on_one_thread;
use crate::{FemError, MeshedDevice, MeshedModel};

/// Estimated error in kelvin that one step of the solver may add to a temperature.
const STEP_ERROR: f64 = 1e-5;
/// By how much a temperature in the middle or at the end of a piece may depend, in kelvin, on whether the films keep the coefficients of the start or
/// have those of the middle of each half. The result uses the latter, whose error is much smaller.
const PIECE_ERROR: f64 = 1e-2;
/// Length in seconds of the first piece after a change of the loads, if coefficients vary.
const FIRST_PIECE: f64 = 1.0;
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
    /// # Errors
    ///
    /// Those of [`Self::full`] for the first loads, [`FemError::NoCapacity`], a history or times that are not possible, and whatever prevents the
    /// solution.
    pub fn full_over_time(
        &self,
        history: &[LoadPoint],
        times: &[f64],
    ) -> Result<PredictionOverTime, FemError> {
        on_one_thread(|| self.follow(history, times))
    }

    fn follow(&self, history: &[LoadPoint], times: &[f64]) -> Result<PredictionOverTime, FemError> {
        let meshed = self.meshed;
        if let Some(cavity) = meshed.enclosures.first() {
            let cavity = cavity.id.clone();
            return Err(FemError::CavityOverTime { cavity });
        }
        let network = ThermalNetwork::new(meshed.device);
        let (first, last) = network.check_times(history, times)?;
        let capacities = meshed.capacities()?;
        let varies = meshed.films.iter().any(FilmPlace::depends_on_temperature);

        let start = self.settled(&first.loads)?;
        let mut warnings = meshed.warnings(&start.temperatures, &start.facing, true);
        let (mut state, mut facing) = (start.temperatures, start.facing);
        warnings.extend(meshed.heat_not_in_mesh());
        let (mut temperatures, mut motions) = (Vec::new(), Vec::new());
        let mut remaining = times.iter().copied().peekable();
        let mut record = |state: &[f64], now: f64| -> Result<Option<f64>, FemError> {
            while remaining.next_if(|&time| time <= now).is_some() {
                let pairs = state.iter().zip(&self.reference);
                let change: Vec<f64> = pairs.map(|(now, then)| now - then).collect();
                temperatures.push(meshed.means(state, &[]));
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
            let mut proposal = if varies { FIRST_PIECE } else { f64::INFINITY };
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
                let loads = [0.25, 0.5, 0.75].map(|share| between(from, to, now + share * length));
                let [quarter, middle, three_quarters] = &loads;
                let (begin, end) = (between(from, to, now), between(from, to, then));
                let piece = |from, to, length| Piece {
                    meshed,
                    capacities: &capacities,
                    from,
                    to,
                    length,
                };
                let coefficients = |state: &[f64], loads: &Loads| {
                    meshed.coefficients(state, loads.ambient_temperature)
                };
                let of_start = coefficients(&state, &begin);
                let whole = piece(&begin, &end, length);
                let (next, error) = if varies {
                    let half = 0.5 * length;
                    let ends = [0.5 * half, half, 0.75 * length, length];
                    let [early, rough_middle, late, rough_end] =
                        whole.solve(&of_start, &state, ends)?;
                    let of_first = coefficients(&early, quarter);
                    let [halfway] = piece(&begin, middle, half).solve(&of_first, &state, [half])?;
                    let of_second = coefficients(&late, three_quarters);
                    let [next] = piece(middle, &end, half).solve(&of_second, &halfway, [half])?;
                    // Where a surface passes the temperature of the air, the two differences at the end can cancel, but not in the middle.
                    let error = largest_difference(&halfway, &rough_middle)
                        .max(largest_difference(&next, &rough_end));
                    (next, error)
                } else {
                    let [next] = whole.solve(&of_start, &state, [length])?;
                    (next, 0.0)
                };
                // The difference grows with the square of the length.
                let growth = (0.9 * (PIECE_ERROR / error).sqrt()).clamp(0.2, 5.0);
                if error <= PIECE_ERROR {
                    (state, now) = (next, then);
                    facing.room = end.ambient_temperature;
                    warnings.extend(meshed.warnings(&state, &facing, true));
                    next_output = record(&state, now)?;
                    // A piece cut short by an output says little about the longest one possible.
                    proposal = if length < proposal {
                        proposal.max(growth * length)
                    } else {
                        growth * length
                    };
                } else {
                    proposal = growth * length;
                    if now + proposal <= now {
                        return Err(FemError::FilmsDoNotSettle { change: error });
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

/// A time in which the coefficients of the films are constant, and the loads change linearly.
struct Piece<'p> {
    meshed: &'p MeshedDevice<'p>,
    capacities: &'p BTreeMap<String, f64>,
    from: &'p Loads,
    to: &'p Loads,
    length: f64,
}

impl Piece<'_> {
    /// The temperatures at each of `ends`, of which the last one is the end of the piece.
    fn solve<const N: usize>(
        &self,
        coefficients: &[f64],
        start: &[f64],
        ends: [f64; N],
    ) -> Result<[Vec<f64>; N], FemError> {
        let Self {
            meshed,
            from,
            to,
            length,
            ..
        } = *self;
        let model = meshed.conduction(coefficients.iter().copied());
        let conduction =
            TransientConduction::new(&meshed.mesh, &model, self.capacities, &SparseCholesky)?;

        let line = |from: f64, to: f64| [(0.0, from), (length, to)];
        let ambient = line(from.ambient_temperature, to.ambient_temperature);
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
            ..meshed.surroundings(|_| Value::Table(&ambient), |_| Value::Table(&ambient))
        };

        // The solver asks for the temperature of one node after the other, but only tells the position, and at a joint two nodes share it.
        let nodes = meshed.mesh.nodes();
        let next = AtomicUsize::new(0);
        let initial = |at: [f64; 3]| {
            let node = next.fetch_add(1, Ordering::Relaxed);
            if nodes.get(node) == Some(&at) {
                start[node]
            } else {
                f64::NAN
            }
        };
        let mut starts_there = false;
        let mut found = [const { Vec::new() }; N];
        let output = |state: &thermo_fem::thermal::TransientTemperature| {
            if state.time == 0.0 {
                starts_there = largest_difference(&state.values, start) <= SAME
                    && state.values.iter().all(|value| value.is_finite());
            }
            for (found, _) in found
                .iter_mut()
                .zip(ends)
                .filter(|(_, end)| *end == state.time)
            {
                found.clone_from(&state.values);
            }
        };
        conduction.solve_adaptive(Value::Function(&initial), &loads, &ends, STEP_ERROR, output)?;
        if starts_there && found.iter().all(|found| found.len() == start.len()) {
            Ok(found)
        } else {
            Err(FemError::OtherStart)
        }
    }
}

impl MeshedDevice<'_> {
    /// Coefficient of each film for these temperatures.
    fn coefficients(&self, temperatures: &[f64], ambient: f64) -> Vec<f64> {
        let means: DVector<f64> = self.film_means(temperatures);
        let films = self.films.iter().zip(&means);
        films
            .map(|(film, &mean)| film.state(mean, ambient).coefficient)
            .collect()
    }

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
