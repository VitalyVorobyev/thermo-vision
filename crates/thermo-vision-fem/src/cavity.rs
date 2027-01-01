//! Cavities on a mesh: the temperatures that their walls face.
//!
//! The walls give heat to the air of the cavity and radiate to each other. At a point of the wall `f`, the heat per area is `h_f (T − T_air) + ε_f σ
//! (T⁴ − B_f)`. The radiation that arrives, `σ B_f`, is the same everywhere on the wall. It follows from the means `M` of `T⁴` over the walls and the
//! areas `G` of [`cavity_exchange`]: the net heat of the wall is `A_f ε_f σ (M_f − B_f) = σ Σ_j G_fj (M_f − M_j)`. So `B_f` is a mean of all `M` with
//! the weights `G_fj / (A_f ε_f)` and, for the wall itself, what they leave of 1. To the solver, the wall has surroundings of the temperature
//! `B_f^(1/4)`.

use nalgebra::DVector;
use thermo_vision_device::{Coupling, Device, NodeBody};
use thermo_vision_graph::{CavitySurface, air_capacity, cavity_exchange};

use crate::meshed::{FilmPlace, view};
use crate::{FemError, MeshedDevice};

/// A step in kelvin below which the balance of the air is found. The next one would be far smaller.
const BALANCED: f64 = 1e-11;

/// Radiation is counted in `T⁴` divided by this number in K³. Near 300 K, its change is that of the temperature in kelvin.
const SCALE: f64 = 4.0 * 300.0 * 300.0 * 300.0;

/// Radiation of a black surface of this temperature, in the unit of [`SCALE`].
pub(crate) fn radiation_at(temperature: f64) -> f64 {
    let square = temperature * temperature;
    square * square / SCALE
}

/// The temperature of a black surface with this radiation.
pub(crate) fn temperature_of(radiation: f64) -> f64 {
    (SCALE * radiation).sqrt().sqrt()
}

/// Change of the temperature in [`radiation_at`] per unit of its change.
pub(crate) fn per_radiation(temperature: f64) -> f64 {
    0.25 * SCALE / (temperature * temperature * temperature)
}

/// A cavity whose walls are in the mesh.
#[derive(Debug, Clone)]
pub(crate) struct Enclosure {
    /// Id of its node.
    pub(crate) id: String,
    /// Heat capacity of its air in J/K.
    pub(crate) capacity: f64,
    /// Positions of its walls among the films.
    pub(crate) walls: Vec<usize>,
}

/// A wall of a cavity that takes part in the radiation.
#[derive(Debug, Clone)]
pub(crate) struct Radiator {
    /// Position among the films.
    pub(crate) film: usize,
    /// Positions of radiators with their weights in the mean of `T⁴` that arrives here. The sum is 1.
    pub(crate) from: Vec<(usize, f64)>,
}

/// The temperatures in kelvin that the surfaces of a device face.
#[derive(Debug, Clone)]
pub(crate) struct Facing {
    pub(crate) room: f64,
    /// Air of each cavity.
    pub(crate) airs: Vec<f64>,
    /// Surroundings of each radiator.
    pub(crate) radiant: Vec<f64>,
}

impl Facing {
    /// The temperature of the air at a film.
    pub(crate) fn air(&self, film: &FilmPlace<'_>) -> f64 {
        film.cavity.map_or(self.room, |cavity| self.airs[cavity])
    }

    /// The temperature that a surface radiates to.
    pub(crate) fn surroundings(&self, film: &FilmPlace<'_>) -> f64 {
        film.radiator.map_or(self.room, |wall| self.radiant[wall])
    }
}

/// The cavities of a device and their radiating walls, which are noted in `films`. A cavity without any wall in the mesh is left out like them.
pub(crate) fn enclosures(
    device: &Device,
    films: &mut [FilmPlace<'_>],
) -> Result<(Vec<Enclosure>, Vec<Radiator>), FemError> {
    let thermal = &device.manifest().thermal;
    let air = air_capacity(thermal.ambient.reference_temperature.value);
    let mut enclosures = Vec::new();
    let mut radiators: Vec<Radiator> = Vec::new();
    for node in &thermal.nodes {
        let NodeBody::Cavity { volume } = node.body else {
            continue;
        };
        let described = thermal.couplings.iter().filter(
            |coupling| matches!(coupling, Coupling::Surface { to: Some(to), .. } if *to == node.id),
        );
        let place = |coupling: &Coupling| {
            let mut places = films.iter();
            places.position(|film| film.coupling.id() == coupling.id())
        };
        let places: Vec<(&str, Option<usize>)> = described
            .map(|coupling| (coupling.id(), place(coupling)))
            .collect();
        let walls: Vec<usize> = places.iter().filter_map(|(_, place)| *place).collect();
        if walls.is_empty() {
            continue;
        }
        if let Some((missing, _)) = places.iter().find(|(_, place)| place.is_none()) {
            return Err(FemError::CavityWallLeftOut {
                cavity: node.id.clone(),
                coupling: (*missing).to_owned(),
            });
        }

        let surfaces: Vec<CavitySurface<'_>> = walls
            .iter()
            .map(|&film| CavitySurface {
                area: films[film].area,
                emissivity: films[film].emissivity,
                wall: match films[film].coupling {
                    Coupling::Surface { wall, .. } => wall.as_deref(),
                    _ => None,
                },
            })
            .collect();
        let mut weights = vec![vec![0.0; walls.len()]; walls.len()];
        for ([one, other], exchange) in cavity_exchange(&surfaces) {
            weights[one][other] = exchange / (surfaces[one].area * surfaces[one].emissivity);
            weights[other][one] = exchange / (surfaces[other].area * surfaces[other].emissivity);
        }
        // A mirror has no radiation.
        let radiating: Vec<usize> = (0..walls.len())
            .filter(|&wall| surfaces[wall].emissivity > 0.0)
            .collect();
        let first = radiators.len();
        for (position, &wall) in radiating.iter().enumerate() {
            let others: f64 = weights[wall].iter().sum();
            weights[wall][wall] = 1.0 - others;
            let from = radiating.iter().enumerate();
            radiators.push(Radiator {
                film: walls[wall],
                from: from
                    .map(|(other, &from)| (first + other, weights[wall][from]))
                    .collect(),
            });
            films[walls[wall]].radiator = Some(first + position);
        }
        for &wall in &walls {
            films[wall].cavity = Some(enclosures.len());
        }
        enclosures.push(Enclosure {
            id: node.id.clone(),
            capacity: air * volume,
            walls,
        });
    }
    Ok((enclosures, radiators))
}

impl MeshedDevice<'_> {
    /// The mean of [`radiation_at`] over each radiator, and its change with a change of the field for each of `changes`. The points and areas are
    /// those with which the solver integrates radiation, so no heat is lost between the walls.
    pub(crate) fn emitted(
        &self,
        field: &[f64],
        changes: &[&[f64]],
    ) -> Result<(DVector<f64>, Vec<DVector<f64>>), FemError> {
        let count = self.radiators.len();
        let mut means = DVector::zeros(count);
        let mut slopes = vec![DVector::zeros(count); changes.len()];
        for (row, radiator) in self.radiators.iter().enumerate() {
            let film = &self.films[radiator.film];
            let id = film.coupling.id();
            let view = view(&self.mesh, "coupling", id, &film.surface)?;
            let value = |field: &[f64], point| {
                view.value(field, point).map_err(|error| FemError::Surface {
                    element: "coupling",
                    id: id.to_owned(),
                    error,
                })
            };
            let (mut area, mut mean) = (0.0, 0.0);
            let mut sums = vec![0.0; changes.len()];
            for sample in view.samples() {
                let here = value(field, sample.point)?;
                area += sample.area;
                mean += sample.area * radiation_at(here);
                for (sum, change) in sums.iter_mut().zip(changes) {
                    *sum += sample.area * value(change, sample.point)? / per_radiation(here);
                }
            }
            means[row] = mean / area;
            for (slope, sum) in slopes.iter_mut().zip(sums) {
                slope[row] = sum / area;
            }
        }
        Ok((means, slopes))
    }

    /// The radiation that arrives at each radiator, if they emit this on average.
    pub(crate) fn arriving(&self, emitted: &[f64]) -> impl Iterator<Item = f64> {
        self.radiators.iter().map(|radiator| {
            let from = radiator.from.iter();
            from.map(|&(wall, weight)| weight * emitted[wall]).sum()
        })
    }

    /// The temperature at which the air of each cavity takes as much heat from its walls as it gives to them, for the mean temperatures of all films.
    ///
    /// The second number is by how much less heat in W it takes per kelvin that it is warmer.
    ///
    /// The balance falls with the temperature of the air, and is zero between the coldest and the warmest wall. Newton's method finds it, and half
    /// the range where that leaves it.
    pub(crate) fn balanced_airs(&self, means: &DVector<f64>) -> Vec<[f64; 2]> {
        let balanced = |enclosure: &Enclosure| {
            let walls = || enclosure.walls.iter().map(|&film| means[film]);
            let (mut low, mut high) = (
                walls().fold(f64::INFINITY, f64::min),
                walls().fold(f64::NEG_INFINITY, f64::max),
            );
            let mut air = 0.5 * (low + high);
            loop {
                let (mut heat, mut slope) = (0.0, 0.0);
                for &film in &enclosure.walls {
                    let place = &self.films[film];
                    let state = place.state(means[film], air);
                    heat += place.area * state.coefficient * (means[film] - air);
                    slope += place.area * state.per_kelvin_of_air(means[film] - air);
                }
                if heat > 0.0 {
                    low = air;
                } else {
                    high = air;
                }
                let newton = air + heat / slope;
                let next = if newton > low && newton < high {
                    newton
                } else {
                    0.5 * (low + high)
                };
                if (next - air).abs() <= BALANCED || next <= low || next >= high {
                    return [next, slope];
                }
                air = next;
            }
        };
        self.enclosures.iter().map(balanced).collect()
    }
}
