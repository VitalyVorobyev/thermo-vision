//! The balance of heat of one device in the fields of a small model.
//!
//! The temperature is `T = T₀ + Σ aₙ vₙ`. The unknowns are all `aₙ`, then the air of each cavity above `T₀`. The heat that the device stores is the
//! heat that arrives, each multiplied with a field and integrated, as in the finite elements themselves:
//!
//! - **Conduction** and heat capacity are sums of matrices, each times the value of its material or joint.
//! - **Films** have the coefficient of the mean temperature of their surface, and take heat in proportion to the local difference from the air.
//! - **Radiation** of a surface is a line through the mean temperature `T̄`. The bend of `T⁴` adds `6 T̄² var T` to what it emits, evenly over the surface.
//!   Its mean over the surface is right up to the third order in the distance `δ` from the mean. Where on the surface it is emitted is wrong by `6 T̄² (δ² − var T)`.
//! - **Cavities**: the air has its own balance, and the radiation that arrives at a wall is the mean of what all walls emit on average.

use std::sync::Arc;

use nalgebra::{DMatrix, DVector, DVectorView, Dyn, LU, Vector6};
use thermo_fem::thermal::STEFAN_BOLTZMANN;
use thermo_vision_device::Device;
use thermo_vision_graph::{Influence, Loads};

use super::Grade;
use super::fields::STAND_IN;
use super::matrices::{Matrices, NodeOf, OnFilm};
use super::numbers::Numbers;
use crate::FemError;
use crate::meshed::Skin;
use crate::settle::SAME;

/// Temperature in kelvin that the unknowns are counted from. Any number near those of the device gives the same result.
const ORIGIN: f64 = 300.0;
/// First length in seconds of the steps towards the settled state, and their growth.
const FIRST_STEP: f64 = 10.0;
const GROWTH: f64 = 10.0;
/// From this length on, a step has no end: it is one of Newton's method.
const ENDLESS: f64 = 1e8;
const SHORTEST_STEP: f64 = 1e-6;
const MOST_STEPS: usize = 200;
/// A last step in kelvin that does not matter.
const SHORT: f64 = 1e-8;
/// Up to this length, the last steps can be due to rounding.
const ROUNDED: f64 = 1e-6;
/// Nothing is left to do before a step like this, in kelvin.
const AT_REST: f64 = 1e-11;
/// How far the next step may be from what linear equations lead to, as a part of a step.
const MOST_ASTRAY: f64 = 0.5;
/// Rounding of a step in kelvin.
const ROUNDING: f64 = 1e-9;

/// A device in the small model.
pub(super) struct Balance<'s> {
    matrices: &'s Matrices,
    numbers: Arc<Numbers<'s>>,
    conduction: DMatrix<f64>,
    /// Heat capacities of the fields and of the air.
    pub(super) capacity: DMatrix<f64>,
    /// Motions per kelvin of each field.
    motion: DMatrix<f64>,
    /// Only the better one knows that the spread of the temperatures of a surface adds to its radiation.
    grade: Grade,
}

/// Derivatives of the heat that arrives.
pub(super) struct Slopes {
    /// With respect to the unknowns.
    pub(super) unknowns: DMatrix<f64>,
    /// With respect to the temperature of the room.
    pub(super) room: DVector<f64>,
}

/// How a film reacts to the temperatures.
#[derive(Clone, Copy, PartialEq)]
enum Coefficients {
    Follow,
    /// They stay as they are.
    Held,
    /// A wall of a cavity that has the temperature of its air gives no heat to it. The difference is only rounding, and the slope of the coefficient there
    /// would be huge and wrong.
    HeldWhereSame,
}

impl<'s> Balance<'s> {
    pub(super) fn new(
        matrices: &'s Matrices,
        numbers: Arc<Numbers<'s>>,
        device: &Device,
        grade: Grade,
    ) -> Result<Self, FemError> {
        let count = matrices.count();
        let all = count + numbers.enclosures.len();
        let mut conduction = DMatrix::zeros(count, count);
        let regions = matrices.conduction.iter().zip(&numbers.conductivities);
        for (matrix, value) in regions.chain(matrices.joints.iter().zip(&numbers.joints)) {
            conduction += matrix * *value;
        }
        let mut capacity = DMatrix::zeros(all, all);
        for (matrix, value) in matrices.capacity.iter().zip(&numbers.capacities) {
            let mut fields = capacity.view_mut((0, 0), (count, count));
            fields += matrix * value.unwrap_or(STAND_IN);
        }
        for (cavity, enclosure) in numbers.enclosures.iter().enumerate() {
            capacity[(count + cavity, count + cavity)] = enclosure.capacity;
        }
        let motion = matrices.motions.of(device, &numbers.expansions, grade)?;
        Ok(Self {
            matrices,
            numbers,
            conduction,
            capacity,
            motion,
            grade,
        })
    }

    /// The unknowns of a device with one temperature everywhere.
    pub(super) fn uniform(&self, temperature: f64) -> DVector<f64> {
        let count = self.matrices.count();
        let mut unknowns = DVector::zeros(self.capacity.nrows());
        unknowns[0] = temperature - ORIGIN;
        unknowns
            .rows_mut(count, self.numbers.enclosures.len())
            .fill(temperature - ORIGIN);
        unknowns
    }

    /// Heat in watts that arrives at each unknown.
    pub(super) fn heat(&self, unknowns: &DVector<f64>, loads: &Loads) -> DVector<f64> {
        self.evaluate(unknowns, loads, Coefficients::Follow, None)
    }

    /// The same with its derivatives.
    pub(super) fn heat_and_slopes(
        &self,
        unknowns: &DVector<f64>,
        loads: &Loads,
    ) -> (DVector<f64>, Slopes) {
        self.with_slopes(unknowns, loads, Coefficients::Follow)
    }

    fn with_slopes(
        &self,
        unknowns: &DVector<f64>,
        loads: &Loads,
        coefficients: Coefficients,
    ) -> (DVector<f64>, Slopes) {
        let size = unknowns.len();
        let mut slopes = Slopes {
            unknowns: DMatrix::zeros(size, size),
            room: DVector::zeros(size),
        };
        let heat = self.evaluate(unknowns, loads, coefficients, Some(&mut slopes));
        (heat, slopes)
    }

    fn evaluate(
        &self,
        unknowns: &DVector<f64>,
        loads: &Loads,
        coefficients: Coefficients,
        mut slopes: Option<&mut Slopes>,
    ) -> DVector<f64> {
        let count = self.matrices.count();
        let fields = unknowns.rows(0, count);
        let room = loads.ambient_temperature - ORIGIN;
        let mut heat = DVector::zeros(unknowns.len());
        {
            let mut heat = heat.rows_mut(0, count);
            heat.gemv(-1.0, &self.conduction, &fields, 0.0);
            let sources = self.matrices.sources.column_iter();
            for (source, power) in sources.zip(&loads.source_powers) {
                heat.axpy(*power, &source, 1.0);
            }
        }
        if let Some(slopes) = slopes.as_deref_mut() {
            let mut of_fields = slopes.unknowns.view_mut((0, 0), (count, count));
            of_fields -= &self.conduction;
        }
        let films = || self.numbers.films.iter().zip(&self.matrices.films);
        let mut emitted = Vec::with_capacity(self.numbers.films.len());
        for (film, on) in films() {
            let mean = on.sums.dot(&fields) / on.sums[0];
            let here = Surface {
                mean,
                local: &on.products * fields,
            };
            let air = film.cavity.map_or(room, |cavity| unknowns[count + cavity]);
            let slopes = &mut slopes.as_deref_mut();
            convect(film, on, &here, air, coefficients, &mut heat, slopes);
            emitted.push(if film.emissivity > 0.0 {
                let variance = match self.grade {
                    Grade::Best => Some(here.variance(on, &fields)),
                    Grade::Rough => None,
                };
                emit(film, on, &here, variance, &mut heat, slopes)
            } else {
                Emitted::default()
            });
        }
        for (film, on) in films().filter(|(film, _)| film.emissivity > 0.0) {
            self.absorb(film, on, &emitted, loads, &mut heat, &mut slopes);
        }
        heat
    }

    /// Radiation that arrives at a surface.
    fn absorb(
        &self,
        film: &Skin<'_>,
        on: &OnFilm,
        emitted: &[Emitted],
        loads: &Loads,
        heat: &mut DVector<f64>,
        slopes: &mut Option<&mut Slopes>,
    ) {
        let count = on.sums.len();
        let emissive = film.emissivity * STEFAN_BOLTZMANN;
        let room = loads.ambient_temperature;
        let mut arriving = 0.0;
        match film.radiator {
            None => {
                arriving = room.powi(4);
                if let Some(slopes) = slopes {
                    let mut of_room = slopes.room.rows_mut(0, count);
                    of_room.axpy(emissive * 4.0 * room.powi(3), &on.sums, 1.0);
                }
            }
            Some(radiator) => {
                let radiators = &self.numbers.radiators;
                for &(other, weight) in &radiators[radiator].from {
                    let other = &emitted[radiators[other].film];
                    arriving += weight * other.mean;
                    if let Some(slopes) = slopes {
                        let mut of_fields = slopes.unknowns.view_mut((0, 0), (count, count));
                        of_fields.ger(emissive * weight, &on.sums, &other.per_field, 1.0);
                    }
                }
            }
        }
        let mut heat = heat.rows_mut(0, count);
        heat.axpy(emissive * arriving, &on.sums, 1.0);
    }

    /// The matrix of a step of some length with the linearly implicit method of Euler: `C − length · slopes`.
    pub(super) fn step_matrix(&self, slopes: &Slopes, length: f64) -> LU<f64, Dyn, Dyn> {
        (&self.capacity - &slopes.unknowns * length).lu()
    }

    /// The unknowns of a device that has settled under these loads.
    ///
    /// It follows the device in time with steps that grow until they are those of Newton's method. Where a surface has nearly the temperature of its air,
    /// the coefficient of natural convection has a slope without limit. If a step with this slope goes astray, the same step with constant coefficients follows,
    /// and then a shorter one.
    pub(super) fn settle(
        &self,
        loads: &Loads,
        start: Option<&DVector<f64>>,
    ) -> Result<DVector<f64>, FemError> {
        let at_room = self.uniform(loads.ambient_temperature);
        let mut now = start.unwrap_or(&at_room).clone();
        let mut length = FIRST_STEP;
        let mut shortest_step = f64::INFINITY;
        for _ in 0..MOST_STEPS {
            let ways = [Coefficients::Follow, Coefficients::Held];
            let mut found = ways
                .iter()
                .map(|way| self.advance(&now, loads, length, *way));
            let Some((next, step)) = found.find_map(|found| found) else {
                length /= GROWTH * GROWTH;
                if length < SHORTEST_STEP {
                    break;
                }
                continue;
            };
            if length >= ENDLESS {
                if step <= AT_REST || (step <= ROUNDED && step >= shortest_step) {
                    return Ok(now);
                }
                if step <= SHORT {
                    return Ok(next);
                }
                shortest_step = shortest_step.min(step);
            }
            now = next;
            length = (length * GROWTH).min(ENDLESS);
        }
        Err(FemError::DoesNotSettle {
            change: shortest_step,
        })
    }

    /// The unknowns after a step, and its size in kelvin. `None` if the next step is so far from what it would be in linear equations that this one is not
    /// to be trusted.
    fn advance(
        &self,
        now: &DVector<f64>,
        loads: &Loads,
        length: f64,
        coefficients: Coefficients,
    ) -> Option<(DVector<f64>, f64)> {
        let (heat, slopes) = self.with_slopes(now, loads, coefficients);
        let (matrix, factor) = if length >= ENDLESS {
            ((-slopes.unknowns).lu(), 1.0)
        } else {
            (self.step_matrix(&slopes, length), length)
        };
        let step_for = |heat: DVector<f64>| {
            let step = matrix.solve(&(heat * factor));
            step.filter(|step| step.iter().all(|value| value.is_finite()))
        };
        let step = step_for(heat)?;
        let next = now + &step;
        if !self.is_possible(&next) {
            return None;
        }
        // If the equations were linear, this part of the step would follow in the next one of the same length.
        let expected = if length >= ENDLESS {
            DVector::zeros(step.len())
        } else {
            matrix.solve(&(&self.capacity * &step))?
        };
        let astray = (step_for(self.heat(&next, loads))? - expected).amax();
        let size = step.amax();
        (astray <= MOST_ASTRAY * size + ROUNDING).then_some((next, size))
    }

    /// Whether no surface and no air is colder than absolute zero.
    fn is_possible(&self, unknowns: &DVector<f64>) -> bool {
        let count = self.matrices.count();
        let fields = unknowns.rows(0, count);
        let means = self
            .matrices
            .films
            .iter()
            .map(|on| on.sums.dot(&fields) / on.sums[0]);
        let airs = unknowns.rows_range(count..);
        means
            .chain(airs.iter().copied())
            .all(|above| ORIGIN + above > 0.0)
    }

    /// Temperatures of the nodes in kelvin.
    pub(super) fn temperatures(&self, unknowns: &DVector<f64>) -> Vec<f64> {
        let of_nodes = self.of_nodes(unknowns);
        of_nodes.map(|above| ORIGIN + above).collect()
    }

    fn of_nodes(&self, unknowns: &DVector<f64>) -> impl Iterator<Item = f64> {
        let count = self.matrices.count();
        self.matrices.nodes.iter().map(move |node| match node {
            NodeOf::Fields(values) => values.dot(&unknowns.rows(0, count)),
            NodeOf::Air(cavity) => unknowns[count + cavity],
        })
    }

    /// Motions of the frames between two states.
    pub(super) fn motions(
        &self,
        unknowns: &DVector<f64>,
        reference: &DVector<f64>,
    ) -> Vec<Vector6<f64>> {
        let count = self.matrices.count();
        let all = &self.motion * (unknowns.rows(0, count) - reference.rows(0, count));
        let frames = all.as_slice().chunks(6);
        frames.map(Vector6::from_column_slice).collect()
    }

    /// The change per kelvin of the room and per watt of each source in a settled state.
    pub(super) fn influence(
        &self,
        settled: &DVector<f64>,
        loads: &Loads,
    ) -> Result<Influence, FemError> {
        let count = self.matrices.count();
        let (_, slopes) = self.with_slopes(settled, loads, Coefficients::HeldWhereSame);
        let columns = 1 + self.matrices.sources.ncols();
        let mut heats = DMatrix::zeros(settled.len(), columns);
        heats.set_column(0, &slopes.room);
        heats
            .view_mut((0, 1), (count, columns - 1))
            .copy_from(&self.matrices.sources);
        let changes = (-slopes.unknowns).lu().solve(&heats);
        let changes = changes
            .filter(|changes| changes.iter().all(|value| value.is_finite()))
            .ok_or(FemError::DoesNotSettle {
                change: f64::INFINITY,
            })?;
        let temperatures = changes.column_iter().map(|change| {
            let change = change.into_owned();
            DVector::from_iterator(self.matrices.nodes.len(), self.of_nodes(&change))
        });
        Ok(Influence {
            temperatures: DMatrix::from_columns(&temperatures.collect::<Vec<_>>()),
            motions: &self.motion * changes.rows(0, count),
        })
    }
}

/// The temperatures of a surface above [`ORIGIN`].
struct Surface {
    mean: f64,
    /// Integral of the temperature times each field.
    local: DVector<f64>,
}

impl Surface {
    /// Integral of the distance from a temperature, times each field.
    fn distances(&self, on: &OnFilm, from: f64) -> DVector<f64> {
        &self.local - &on.sums * from
    }

    /// The mean of the square of the distance from the mean.
    fn variance(&self, on: &OnFilm, fields: &DVectorView<'_, f64>) -> f64 {
        let square = self.distances(on, self.mean).dot(fields) / on.sums[0];
        // A square that is zero can be less because of rounding.
        square.max(0.0)
    }
}

/// The mean of `T⁴` over a surface in K⁴, and its change with each field.
#[derive(Default)]
struct Emitted {
    mean: f64,
    /// Empty if nobody asks for it.
    per_field: DVector<f64>,
}

/// Heat from the air to a surface, and from the surface to the air if this is that of a cavity.
fn convect(
    film: &Skin<'_>,
    on: &OnFilm,
    here: &Surface,
    air: f64,
    coefficients: Coefficients,
    heat: &mut DVector<f64>,
    slopes: &mut Option<&mut Slopes>,
) {
    let (count, area) = (on.sums.len(), on.sums[0]);
    let difference = here.mean - air;
    let mut state = film.state_at(difference, ORIGIN + 0.5 * (here.mean + air));
    let is_held = match coefficients {
        Coefficients::Follow => false,
        Coefficients::Held => true,
        Coefficients::HeldWhereSame => film.cavity.is_some() && difference.abs() <= SAME,
    };
    if is_held {
        state = state.held();
    }
    let differences = here.distances(on, air);
    let mut of_fields = heat.rows_mut(0, count);
    of_fields.axpy(-state.coefficient, &differences, 1.0);
    if let Some(cavity) = film.cavity {
        heat[count + cavity] += state.coefficient * area * difference;
    }

    let Some(slopes) = slopes else { return };
    let mut of_fields = slopes.unknowns.view_mut((0, 0), (count, count));
    of_fields.zip_apply(&on.products, |slope, product| {
        *slope -= state.coefficient * product;
    });
    of_fields.ger(-state.per_kelvin / area, &differences, &on.sums, 1.0);
    let per_air = &on.sums * state.coefficient - &differences * state.per_kelvin_of_ambient;
    let Some(cavity) = film.cavity else {
        let mut of_room = slopes.room.rows_mut(0, count);
        of_room += per_air;
        return;
    };
    let air = count + cavity;
    let mut of_air = slopes.unknowns.view_mut((0, air), (count, 1));
    of_air += per_air;
    let per_mean = state.coefficient + state.per_kelvin * difference;
    let mut to_air = slopes.unknowns.view_mut((air, 0), (1, count));
    to_air += (&on.sums * per_mean).transpose();
    slopes.unknowns[(air, air)] -= area * state.per_kelvin_of_air(difference);
}

/// Radiation that leaves a surface. Without the variance of its temperature, `T⁴` is only a line through the mean.
fn emit(
    film: &Skin<'_>,
    on: &OnFilm,
    here: &Surface,
    variance: Option<f64>,
    heat: &mut DVector<f64>,
    slopes: &mut Option<&mut Slopes>,
) -> Emitted {
    let (count, area) = (on.sums.len(), on.sums[0]);
    let emissive = film.emissivity * STEFAN_BOLTZMANN;
    let at = ORIGIN + here.mean;
    let per_kelvin = 4.0 * at.powi(3);
    let bend = 6.0 * at * at;
    let uneven = here.distances(on, here.mean);
    let mean = at.powi(4) + bend * variance.unwrap_or(0.0);
    let mut of_fields = heat.rows_mut(0, count);
    of_fields.axpy(-emissive * per_kelvin, &uneven, 1.0);
    of_fields.axpy(-emissive * mean, &on.sums, 1.0);

    let Some(slopes) = slopes else {
        return Emitted {
            mean,
            ..Emitted::default()
        };
    };
    let per_mean = per_kelvin + 12.0 * at * variance.unwrap_or(0.0);
    let mut per_field = &on.sums * (per_mean / area);
    if variance.is_some() {
        per_field.axpy(2.0 * bend / area, &uneven, 1.0);
    }
    let mut of_fields = slopes.unknowns.view_mut((0, 0), (count, count));
    of_fields.zip_apply(&on.products, |slope, product| {
        *slope -= emissive * per_kelvin * product;
    });
    // The line goes through the mean, and it gets steeper with it.
    of_fields.ger(emissive * per_kelvin / area, &on.sums, &on.sums, 1.0);
    of_fields.ger(-emissive * 2.0 * bend / area, &uneven, &on.sums, 1.0);
    of_fields.ger(-emissive, &on.sums, &per_field, 1.0);
    Emitted { mean, per_field }
}
