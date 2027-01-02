//! Temperatures that no longer change, and how they react to the loads.

use nalgebra::{DMatrix, DVector};
use thermo_fem::linsolve::SparseCholesky;
use thermo_fem::surface::SurfaceSample;
use thermo_fem::thermal::{SteadyConduction, ThermalLoads, Value};
use thermo_vision_device::Film;
use thermo_vision_graph::{Coefficient, Loads};

use crate::cavity::{Facing, per_radiation, radiation_at, temperature_of};
use crate::meshed::{FilmPlace, Law, Skin, view};
use crate::{FemError, MeshedDevice};

/// Largest difference in kelvin between an unknown and the one that follows from the field. Each round squares it.
pub(crate) const SETTLED: f64 = 1e-9;
const MOST_ROUNDS: usize = 50;

/// With a smaller part of their heat reaching the room, rounding would decide the temperatures of cavities.
const WORST_HELD: f64 = 1e-7;

/// Temperatures at the nodes of the mesh, with what depends on them.
pub(crate) struct Field<'m> {
    conduction: SteadyConduction<'m>,
    pub(crate) temperatures: Vec<f64>,
    pub(crate) films: Vec<FilmState>,
    pub(crate) facing: Facing,
}

/// The coefficient of a film in W/(m² K) and its change with the mean temperature of the surface and with the temperature of the air.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FilmState {
    pub(crate) coefficient: f64,
    pub(crate) per_kelvin: f64,
    pub(crate) per_kelvin_of_ambient: f64,
}

/// A number that the solver takes as given and that follows from the unknowns: the coefficient of a film, the temperature of the air in a cavity, or
/// that of the surroundings of a radiator.
pub(crate) struct Influence {
    /// Change of all temperatures per unit of the number. Empty if it cannot change.
    field: Vec<f64>,
    /// The same for the unknowns, see [`MeshedDevice::observed`].
    observed: DVector<f64>,
    /// Change of the number per kelvin of some of the unknowns, and of the room.
    per_unknown: Vec<(usize, f64)>,
    per_kelvin_of_room: f64,
}

/// # Unknowns
///
/// The solver takes coefficients of films and temperatures outside of the surfaces as given. They follow from a few temperatures, which are the
/// unknowns here, in this order:
///
/// - the mean temperature of each film, which decides its coefficient,
/// - the air of each cavity, in balance with its walls: `Σ A h (T_wall − T_air) = 0`,
/// - the mean radiation of a black surface with the temperatures of each radiator, in the unit of [`radiation_at`]. All of them together decide what
///   arrives at each.
///
/// Newton's method finds those that agree with the field they lead to. The field is linear in what the solver takes as given, apart from radiation,
/// so each of these numbers has one column, and the unknowns have a small system of equations.
impl MeshedDevice<'_> {
    fn air_row(&self, cavity: usize) -> usize {
        self.films.len() + cavity
    }

    pub(crate) fn radiator_row(&self, radiator: usize) -> usize {
        self.films.len() + self.enclosures.len() + radiator
    }

    /// The temperatures of the air among the unknowns.
    pub(crate) fn airs<'u>(&self, unknowns: &'u DVector<f64>) -> &'u [f64] {
        &unknowns.as_slice()[self.films.len()..self.radiator_row(0)]
    }

    /// Number of unknowns.
    pub(crate) fn unknowns(&self) -> usize {
        self.radiator_row(self.radiators.len())
    }

    /// The unknowns of a device that has one temperature, like its room.
    pub(crate) fn all_at(&self, temperature: f64) -> DVector<f64> {
        let temperatures = vec![temperature; self.radiator_row(0)];
        let emitted = vec![radiation_at(temperature); self.radiators.len()];
        DVector::from_iterator(self.unknowns(), temperatures.into_iter().chain(emitted))
    }

    /// What the surfaces face if the unknowns have these values.
    pub(crate) fn facing(&self, unknowns: &DVector<f64>, room: f64) -> Facing {
        let radiators = self.radiator_row(0);
        Facing {
            room,
            airs: self.airs(unknowns).to_vec(),
            radiant: self
                .arriving(&unknowns.as_slice()[radiators..])
                .map(temperature_of)
                .collect(),
        }
    }

    /// The temperatures for given coefficients of the films and given surroundings.
    pub(crate) fn field(
        &self,
        films: Vec<FilmState>,
        facing: Facing,
        loads: &Loads,
    ) -> Result<Field<'_>, FemError> {
        let conduction = SteadyConduction::new(
            &self.mesh,
            &self.conduction(films.iter().map(|film| film.coefficient)),
            &SparseCholesky,
        )?;
        let given = self.loads(
            |film| Value::Uniform(facing.air(film)),
            |film| Value::Uniform(facing.surroundings(film)),
            &loads.source_powers,
        );
        let temperatures = conduction.solve(&given)?.values;
        Ok(Field {
            conduction,
            temperatures,
            films,
            facing,
        })
    }

    /// The temperatures that a device without cavities reaches when the loads stay constant.
    ///
    /// `start` has the unknowns to begin with. Each round takes the whole step of Newton's method, which nearly always works for films alone.
    pub(crate) fn whole_steps(
        &self,
        loads: &Loads,
        start: &DVector<f64>,
    ) -> Result<Field<'_>, FemError> {
        let mut unknowns = start.clone();
        let mut change = f64::INFINITY;
        for _ in 0..MOST_ROUNDS {
            let facing = self.facing(&unknowns, loads.ambient_temperature);
            let films = self.films.iter().zip(&unknowns);
            let films = films
                .map(|(film, &mean)| film.skin.state(mean, facing.air(film)))
                .collect();
            let field = self.field(films, facing, loads)?;
            let difference = self.film_means(&field.temperatures) - &unknowns;
            change = difference.amax();
            if change <= SETTLED || !self.depends_on_temperature() {
                return Ok(field);
            }
            let influences = self.influences(&field, loads)?;
            unknowns += self.solve_unknowns(&field, &influences, &difference, 0.0, true)?;
        }
        Err(FemError::DoesNotSettle { change })
    }

    /// The unknowns that belong to a field.
    pub(crate) fn unknowns_of(&self, field: &Field<'_>) -> Result<DVector<f64>, FemError> {
        let (emitted, _) = self.emitted(&field.temperatures, &[])?;
        Ok(self.joined(
            self.film_means(&field.temperatures),
            field.facing.airs.iter().copied(),
            &emitted,
        ))
    }

    /// Changes of the unknowns that follow directly from changes of a field, with constant coefficients of the films.
    fn observed(
        &self,
        field: &Field<'_>,
        changes: &[&[f64]],
    ) -> Result<Vec<DVector<f64>>, FemError> {
        let (_, emitted) = self.emitted(&field.temperatures, changes)?;
        let all = changes.iter().zip(emitted).map(|(change, emitted)| {
            let means = self.film_means(change);
            let airs: Vec<f64> = (0..self.enclosures.len())
                .map(|cavity| self.mean_at_walls(field, cavity, |film| means[film]))
                .collect();
            self.joined(means, airs.into_iter(), &emitted)
        });
        Ok(all.collect())
    }

    pub(crate) fn joined(
        &self,
        means: DVector<f64>,
        airs: impl Iterator<Item = f64>,
        emitted: &DVector<f64>,
    ) -> DVector<f64> {
        let all = means.iter().copied().chain(airs);
        DVector::from_iterator(self.unknowns(), all.chain(emitted.iter().copied()))
    }

    /// The mean of a value of the walls of a cavity, weighted with their conductances to the air.
    pub(crate) fn mean_at_walls(
        &self,
        field: &Field<'_>,
        cavity: usize,
        value: impl Fn(usize) -> f64,
    ) -> f64 {
        let walls = || self.enclosures[cavity].walls.iter();
        let weight = |film: usize| self.films[film].skin.area * field.films[film].coefficient;
        let sum: f64 = walls().map(|&film| weight(film) * value(film)).sum();
        sum / walls().map(|&film| weight(film)).sum::<f64>()
    }

    /// Change of the temperatures in a state per unit change of one load: the ambient temperature, or a heat source.
    ///
    /// `influences` are those of [`Self::influences`]. The second result has the change of the unknowns.
    pub(crate) fn respond(
        &self,
        field: &Field<'_>,
        influences: &[Influence],
        loads: &Loads,
        load: usize,
    ) -> Result<(Vec<f64>, DVector<f64>), FemError> {
        let ambient = if load == 0 { 1.0 } else { 0.0 };
        let mut powers = vec![0.0; self.sources.len()];
        if load > 0 {
            powers[load - 1] = 1.0;
        }
        // With constant coefficients of the films, and constant temperatures in the cavities.
        let of_room =
            |place: Option<usize>| Value::Uniform(if place.is_none() { ambient } else { 0.0 });
        let change = self.loads(
            |film| of_room(film.skin.cavity),
            |film| of_room(film.skin.radiator),
            &powers,
        );
        let mut change = field.respond(self, loads, &change)?;
        let direct = self.observed(field, &[&change])?.remove(0);
        let unknowns = self.solve_unknowns(field, influences, &direct, ambient, true)?;
        for influence in influences {
            let of_unknowns = influence.per_unknown.iter();
            let size: f64 = of_unknowns
                .map(|&(row, per_kelvin)| per_kelvin * unknowns[row])
                .sum();
            let size = size + influence.per_kelvin_of_room * ambient;
            for (change, column) in change.iter_mut().zip(&influence.field) {
                *change += size * column;
            }
        }
        Ok((change, unknowns))
    }

    /// Everything that the solver takes as given and that depends on the unknowns.
    pub(crate) fn influences(
        &self,
        field: &Field<'_>,
        loads: &Loads,
    ) -> Result<Vec<Influence>, FemError> {
        let none = || Value::Uniform(0.0);
        let no_powers = vec![0.0; self.sources.len()];
        let mut found = Vec::with_capacity(self.unknowns());
        for (index, (place, film)) in self.films.iter().zip(&field.films).enumerate() {
            let mut influence = Influence {
                field: Vec::new(),
                observed: DVector::zeros(self.unknowns()),
                per_unknown: vec![(index, film.per_kelvin)],
                per_kelvin_of_room: 0.0,
            };
            match place.skin.cavity {
                Some(cavity) => influence
                    .per_unknown
                    .push((self.air_row(cavity), film.per_kelvin_of_ambient)),
                None => influence.per_kelvin_of_room = film.per_kelvin_of_ambient,
            }
            if film.per_kelvin != 0.0 || film.per_kelvin_of_ambient != 0.0 {
                // A larger coefficient takes heat in proportion to the local difference from the temperature of the air.
                let lookup = Lookup::new(self, place, &field.temperatures)?;
                let air = field.facing.air(place);
                let less = |at: [f64; 3]| (air - lookup.at(at)) / film.coefficient;
                let change = self.loads(
                    |other| {
                        if other.surface == place.surface {
                            Value::Function(&less)
                        } else {
                            none()
                        }
                    },
                    |_| none(),
                    &no_powers,
                );
                influence.field = field.respond(self, loads, &change)?;
            }
            found.push(influence);
        }
        let one_if = |is: bool| Value::Uniform(if is { 1.0 } else { 0.0 });
        for cavity in 0..self.enclosures.len() {
            let change = self.loads(
                |film| one_if(film.skin.cavity == Some(cavity)),
                |_| none(),
                &no_powers,
            );
            found.push(Influence {
                field: field.respond(self, loads, &change)?,
                observed: DVector::zeros(self.unknowns()),
                per_unknown: vec![(self.air_row(cavity), 1.0)],
                per_kelvin_of_room: 0.0,
            });
        }
        for (index, radiator) in self.radiators.iter().enumerate() {
            let change = self.loads(
                |_| none(),
                |film| one_if(film.skin.radiator == Some(index)),
                &no_powers,
            );
            let here = per_radiation(field.facing.radiant[index]);
            let from = radiator.from.iter();
            found.push(Influence {
                field: field.respond(self, loads, &change)?,
                observed: DVector::zeros(self.unknowns()),
                per_unknown: from
                    .map(|&(wall, weight)| (self.radiator_row(wall), weight * here))
                    .collect(),
                per_kelvin_of_room: 0.0,
            });
        }
        let fields: Vec<&[f64]> = found
            .iter()
            .filter(|influence| !influence.field.is_empty())
            .map(|influence| influence.field.as_slice())
            .collect();
        let mut observed = self.observed(field, &fields)?.into_iter();
        for influence in found.iter_mut().filter(|found| !found.field.is_empty()) {
            influence.observed = observed.next().expect("each field has been observed");
        }
        Ok(found)
    }

    /// The change of the unknowns, with the effect of all `influences`.
    ///
    /// `direct` is the same without it. If the coefficients of the films do not `follow` the temperatures, their part is left out.
    pub(crate) fn solve_unknowns(
        &self,
        field: &Field<'_>,
        influences: &[Influence],
        direct: &DVector<f64>,
        ambient: f64,
        follow: bool,
    ) -> Result<DVector<f64>, FemError> {
        let matrix = self.matrix(field, influences, follow);
        let mut right = direct.clone();
        if follow {
            for influence in influences
                .iter()
                .filter(|influence| !influence.field.is_empty())
            {
                right += &influence.observed * (influence.per_kelvin_of_room * ambient);
            }
        }
        let unknowns = matrix.lu().solve(&right);
        unknowns
            .filter(|unknowns| unknowns.iter().all(|unknown| unknown.is_finite()))
            .ok_or(FemError::DoesNotSettle {
                change: f64::INFINITY,
            })
    }

    /// The matrix of the equations for the changes of the unknowns. The influences of the films come first.
    fn matrix(&self, field: &Field<'_>, influences: &[Influence], follow: bool) -> DMatrix<f64> {
        let mut matrix = DMatrix::identity(self.unknowns(), self.unknowns());
        let skipped = if follow { 0 } else { self.films.len() };
        for influence in influences
            .iter()
            .skip(skipped)
            .filter(|influence| !influence.field.is_empty())
        {
            for &(row, per_kelvin) in &influence.per_unknown {
                let mut of_unknown = matrix.column_mut(row);
                of_unknown -= &influence.observed * per_kelvin;
            }
        }
        if !self.has_cavities() || !follow {
            return matrix;
        }

        // The coefficients also change the heat that the air takes at the same difference of temperature.
        let means = self.film_means(&field.temperatures);
        for (cavity, enclosure) in self.enclosures.iter().enumerate() {
            let row = self.air_row(cavity);
            let conductance =
                |film: usize| self.films[film].skin.area * field.films[film].coefficient;
            let all: f64 = enclosure.walls.iter().map(|&film| conductance(film)).sum();
            for &film in &enclosure.walls {
                let state = field.films[film];
                let difference = means[film] - field.facing.airs[cavity];
                let per_coefficient = self.films[film].skin.area * difference / all;
                matrix[(row, film)] -= per_coefficient * state.per_kelvin;
                matrix[(row, row)] -= per_coefficient * state.per_kelvin_of_ambient;
            }
        }
        matrix
    }

    /// Checks that the heat of each cavity reaches the room, in a state that has settled.
    ///
    /// The coefficients of the films are those of the state. How they change says nothing about the way of the heat.
    pub(crate) fn check_cooled(
        &self,
        field: &Field<'_>,
        influences: &[Influence],
    ) -> Result<(), FemError> {
        if !self.has_cavities() {
            return Ok(());
        }
        // The smallest singular value is about the part of the heat that leaves to the room instead of coming back to the walls.
        let parts = self.matrix(field, influences, false).svd(false, true);
        let worst = parts.singular_values.imin();
        let [smallest, largest] = [parts.singular_values[worst], parts.singular_values.amax()];
        if smallest > WORST_HELD * largest {
            return Ok(());
        }
        let airs = parts.v_t.as_ref().map(|v_t| {
            v_t.row(worst)
                .columns(self.films.len(), self.enclosures.len())
                .transpose()
        });
        let cavity = airs.map_or(0, |airs| airs.iamax());
        Err(FemError::CavityNotCooled {
            cavity: self.enclosures[cavity].id.clone(),
        })
    }

    /// Whether the coefficient of any film follows the temperatures.
    pub(crate) fn depends_on_temperature(&self) -> bool {
        self.films
            .iter()
            .any(|film| film.skin.depends_on_temperature())
    }

    pub(crate) fn has_cavities(&self) -> bool {
        !self.enclosures.is_empty()
    }

    pub(crate) fn film_means(&self, field: &[f64]) -> DVector<f64> {
        DVector::from_iterator(
            self.films.len(),
            self.films.iter().map(|film| film.mean.of(field)),
        )
    }
}

impl Field<'_> {
    fn respond(
        &self,
        meshed: &MeshedDevice<'_>,
        loads: &Loads,
        change: &ThermalLoads<'_>,
    ) -> Result<Vec<f64>, FemError> {
        let state = meshed.loads(
            |film| Value::Uniform(self.facing.air(film)),
            |film| Value::Uniform(self.facing.surroundings(film)),
            &loads.source_powers,
        );
        Ok(self
            .conduction
            .respond(&state, &self.temperatures, change)?
            .values)
    }
}

impl FilmState {
    /// How much less heat per area a surface gives if the air is a kelvin warmer, at this `difference` between them.
    pub(crate) fn per_kelvin_of_air(&self, difference: f64) -> f64 {
        self.coefficient - self.per_kelvin_of_ambient * difference
    }

    /// The same coefficient, which does not change.
    pub(crate) fn held(&self) -> Self {
        Self {
            coefficient: self.coefficient,
            per_kelvin: 0.0,
            per_kelvin_of_ambient: 0.0,
        }
    }
}

impl Skin<'_> {
    fn depends_on_temperature(&self) -> bool {
        matches!(self.law, Law::Film(Film::Natural { .. }))
    }

    pub(crate) fn state(&self, surface: f64, ambient: f64) -> FilmState {
        self.state_at(surface - ambient, 0.5 * (surface + ambient))
    }

    /// The same for the difference `surface − ambient` and the mean of both temperatures.
    pub(crate) fn state_at(&self, difference: f64, mean: f64) -> FilmState {
        let film = match self.law {
            Law::Constant(coefficient) => {
                return FilmState {
                    coefficient,
                    per_kelvin: 0.0,
                    per_kelvin_of_ambient: 0.0,
                };
            }
            Law::Film(film) => Coefficient::of_difference(film, difference, mean),
        };
        // The slopes of the heat flow contain the coefficient itself and its change times this difference. Without a difference, the
        // correlation has no slope: the coefficient grows with a root of the difference. For a surface of one temperature this has
        // no effect, because no heat flows. For others it is a limit of the response, see `MeshedModel`.
        let slope = |change: f64| {
            if difference == 0.0 {
                0.0
            } else {
                change / difference
            }
        };
        FilmState {
            coefficient: film.secant,
            per_kelvin: slope(film.tangent - film.secant),
            per_kelvin_of_ambient: slope(film.secant - film.ambient_tangent),
        }
    }
}

/// The values of a field on a surface at the points where the solver integrates loads.
///
/// The solver asks for a load by the position only. The points are sorted along a direction that is not special in any device, so few of them
/// share a place in this order.
struct Lookup {
    points: Vec<(f64, [f64; 3], f64)>,
    /// Two positions that are closer than this are the same point.
    tolerance: f64,
}

impl Lookup {
    const DIRECTION: [f64; 3] = [0.537_234_1, 0.716_893_3, 0.444_018_7];

    fn new(
        meshed: &MeshedDevice<'_>,
        place: &FilmPlace<'_>,
        field: &[f64],
    ) -> Result<Self, FemError> {
        let (element, id) = ("coupling", place.skin.coupling.id());
        let view = view(&meshed.mesh, element, id, &place.surface)?;
        let value = |sample: &SurfaceSample| {
            let value = view.value(field, sample.point);
            let value = value.map_err(|error| FemError::Surface {
                element,
                id: id.to_owned(),
                error,
            })?;
            Ok((Self::order(sample.position), sample.position, value))
        };
        let samples = view.samples();
        let points: Result<Vec<_>, FemError> = samples.iter().map(value).collect();
        let mut points = points?;
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        let sizes = points.iter().flat_map(|(_, at, _)| at.map(f64::abs));
        let tolerance = 1e-12 * sizes.fold(0.0, f64::max);
        Ok(Self { points, tolerance })
    }

    fn order(at: [f64; 3]) -> f64 {
        at.iter().zip(Self::DIRECTION).map(|(x, d)| x * d).sum()
    }

    /// The value at a point of the integration. Elsewhere not a number, which the solver refuses.
    fn at(&self, at: [f64; 3]) -> f64 {
        let order = Self::order(at);
        let first = self
            .points
            .partition_point(|point| point.0 < order - 2.0 * self.tolerance);
        let near = self.points[first..].iter();
        near.take_while(|point| point.0 <= order + 2.0 * self.tolerance)
            .find(|point| {
                point
                    .1
                    .iter()
                    .zip(at)
                    .all(|(a, b)| (a - b).abs() <= self.tolerance)
            })
            .map_or(f64::NAN, |point| point.2)
    }
}
