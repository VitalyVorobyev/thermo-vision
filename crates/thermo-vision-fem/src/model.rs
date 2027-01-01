use std::collections::BTreeMap;

use nalgebra::{DMatrix, DVector, Isometry3, Vector3, Vector6};
use thermo_fem::elastic::{ElasticLoads, ElasticModel, Elastostatics, Support};
use thermo_fem::linsolve::SparseCholesky;
use thermo_fem::surface::{RigidFit, SurfaceSample};
use thermo_fem::thermal::{ConductionModel, SteadyConduction, ThermalLoads, Value};
use thermo_vision_device::{AMBIENT, Film};
use thermo_vision_graph::{
    Coefficient, Influence, Loads, MechanicalTree, Prediction, ThermalResponse, Warning,
};

use crate::measured::MeasuredCholesky;
use crate::meshed::{FilmPlace, HOLDS, Law, Mean, view};
use crate::one_thread::on_one_thread;
use crate::{FemError, MeshedDevice, Place};

/// Any temperature at which all parts fit together. Only differences from it deform the device.
const STRESS_FREE: f64 = 300.0;
/// The largest difference from it in the solution, in kelvin. Every change is scaled to it and the motion back.
const LARGEST_CHANGE: f64 = 100.0;

/// Largest difference in kelvin between the mean temperature that a film assumes and the one that follows. Each round squares it.
const SETTLED: f64 = 1e-9;
const MOST_ROUNDS: usize = 50;

/// Memory in bytes besides the factorized elastic problem and the half of it that is needed on the way: matrices, mesh and temperatures.
const MEMORY_PER_NODE: usize = 16_000;

/// A device computed with finite elements: heat conduction in the mesh, then the deformation that it causes.
///
/// It gives the same [`ThermalResponse`] as [`LinearModel`](thermo_vision_graph::LinearModel), for the nodes and frames that
/// have a place in the mesh.
///
/// - **Heat.** Conduction inside the parts, joints with their conductance, films and radiation on the surfaces. Natural convection belongs
///   to a whole wall: its coefficient follows from the mean temperature of the surface, and takes heat in proportion to the local
///   difference from the ambient temperature.
///   If a surface has warm and cold places with exactly the mean of the air, which takes a cooled and a heated side, the coefficient has
///   a kink and the response leaves out its change.
/// - **Deformation.** Linear elasticity. Parts that share a face are bonded there, also at joints for heat. Three nodes hold the
///   device without a force, so nothing outside deforms it.
/// - **Frames.** Each moves with the rigid motion that fits best to its face. The way between the centre of the face and the origin of
///   the frame is taken as rigid: it turns with the face but does not expand, see [`MeshedModel::distances`].
///
/// Each model computes on a thread of its own, and only on one, so the number of processors does not change a result. Several models can be
/// computed at the same time. Where there are no threads, as in a browser, there is no model.
pub struct MeshedModel<'m> {
    pub(crate) meshed: &'m MeshedDevice<'m>,
    elastic: Elastostatics<'m>,
    memory: usize,
    datum: usize,
    /// `mesh_se3_frame` of each frame in the reference state.
    poses: Vec<Isometry3<f64>>,
    pub(crate) reference: Vec<f64>,
    /// Mean temperature of the surface of each film in the reference state.
    reference_film_means: DVector<f64>,
    /// Its change per unit change of each load, one column per load.
    film_means: DMatrix<f64>,
    response: ThermalResponse,
    residuals: DMatrix<f64>,
    distances: Vec<f64>,
    face_radii: Vec<f64>,
}

/// A device that has settled.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct MeshedState {
    /// Temperatures and motions of the nodes and frames that have a place, in the order of [`MeshedModel::response`].
    pub prediction: Prediction,
    /// What the rigid motion of each frame leaves over of the displacement of its face: root mean square over the area, in metres.
    pub residuals: Vec<f64>,
}

/// Temperatures at the nodes of the mesh, with what depends on them.
pub(crate) struct Field<'m> {
    conduction: SteadyConduction<'m>,
    pub(crate) temperatures: Vec<f64>,
    films: Vec<FilmState>,
    ambient: f64,
}

/// The coefficient of a film in W/(m² K) and its change with the mean temperature of the surface and with the ambient temperature.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FilmState {
    pub(crate) coefficient: f64,
    per_kelvin: f64,
    per_kelvin_of_ambient: f64,
}

/// Heat of the sources by region in W/m³ and by surface in W/m².
#[derive(Debug, Default)]
pub(crate) struct Densities {
    pub(crate) volumes: BTreeMap<String, f64>,
    pub(crate) areas: BTreeMap<String, f64>,
}

/// Rigid motions of the faces of all frames, and what they leave over.
pub(crate) struct Motions {
    pub(crate) relative: Vec<Vector6<f64>>,
    residuals: Vec<f64>,
}

impl<'m> MeshedModel<'m> {
    /// Computes the response of a device, with motions relative to the frame `datum`.
    ///
    /// # Errors
    ///
    /// [`FemError::DatumNotInMesh`], and everything that prevents the reference state or the deformation.
    pub fn new(meshed: &'m MeshedDevice<'m>, datum: &str) -> Result<Self, FemError> {
        on_one_thread(|| Self::compute(meshed, datum))
    }

    fn compute(meshed: &'m MeshedDevice<'m>, datum: &str) -> Result<Self, FemError> {
        let manifest = meshed.device.manifest();
        let datum_position = meshed.frames.iter().position(|(id, _)| id == datum);
        let datum_position = datum_position.ok_or_else(|| FemError::DatumNotInMesh {
            datum: datum.to_owned(),
        })?;
        let tree = MechanicalTree::new(meshed.device)?;
        let all = tree.poses(&meshed.mesh_frame)?;
        let frames = manifest.mechanics.iter().flat_map(|m| &m.frames);
        let poses: Vec<_> = frames
            .zip(all)
            .filter(|(frame, _)| meshed.frames.iter().any(|(id, _)| *id == frame.id))
            .map(|(_, pose)| pose)
            .collect();

        let at_rest = vec![[0.0; 3]; meshed.mesh.nodes().len()];
        let mut distances = Vec::with_capacity(poses.len());
        let mut face_radii = Vec::with_capacity(poses.len());
        for ((id, surface), pose) in meshed.frames.iter().zip(&poses) {
            let centre = meshed.rigid_fit(id, surface, &at_rest)?.centroid;
            let centre = Vector3::from(centre);
            distances.push((pose.translation.vector - centre).norm());
            let weights = view(&meshed.mesh, "frame", id, surface)?.nodal_weights();
            let nodes = weights.iter().map(|&(node, _)| meshed.mesh.nodes()[node]);
            let away = nodes.map(|at| (Vector3::from(at) - centre).norm());
            face_radii.push(away.fold(0.0, f64::max));
        }

        let reference_loads = Loads::reference(meshed.device);
        let at_ambient = meshed.all_at(reference_loads.ambient_temperature);
        let field = meshed.temperatures(&reference_loads, at_ambient)?;
        let node_ids: Vec<String> = meshed.nodes.iter().map(|(id, _)| id.clone()).collect();
        let sources = manifest
            .thermal
            .sources
            .iter()
            .map(|source| source.id.clone());
        let load_ids: Vec<String> = std::iter::once(AMBIENT.to_owned()).chain(sources).collect();

        let datum_se3_mesh = poses[datum_position].inverse();
        let solver = MeasuredCholesky::default();
        let mut model = Self {
            elastic: Elastostatics::new(&meshed.mesh, &meshed.elasticity()?, &solver)?,
            memory: solver.bytes() / 2 * 3 + meshed.mesh.nodes().len() * MEMORY_PER_NODE,
            datum: datum_position,
            response: ThermalResponse {
                reference_temperatures: meshed.means(&field.temperatures),
                reference_poses: poses.iter().map(|pose| datum_se3_mesh * pose).collect(),
                datum: datum.to_owned(),
                frame_ids: meshed.frames.iter().map(|(id, _)| id.clone()).collect(),
                // In the mesh, all faces that touch are bonded.
                released_joints: Vec::new(),
                steady: Influence {
                    temperatures: DMatrix::zeros(node_ids.len(), load_ids.len()),
                    motions: DMatrix::zeros(6 * poses.len(), load_ids.len()),
                },
                after: Vec::new(),
                warnings: meshed.warnings(&field.temperatures, field.ambient, false),
                node_ids,
                load_ids,
                reference_loads,
            },
            residuals: DMatrix::zeros(poses.len(), manifest.thermal.sources.len() + 1),
            reference: Vec::new(),
            film_means: DMatrix::zeros(meshed.films.len(), manifest.thermal.sources.len() + 1),
            reference_film_means: meshed.film_means(&field.temperatures),
            distances,
            face_radii,
            poses,
            meshed,
        };
        let columns = meshed.film_columns(&field, &model.response.reference_loads)?;
        for load in 0..model.response.load_ids.len() {
            let loads = &model.response.reference_loads;
            let (change, film_means) = meshed.respond(&field, &columns, loads, load)?;
            model.film_means.set_column(load, &film_means);
            let motions = model.motions(&change)?;
            let steady = &mut model.response.steady;
            for (row, mean) in meshed.means(&change).into_iter().enumerate() {
                steady.temperatures[(row, load)] = mean;
            }
            for (frame, motion) in motions.relative.iter().enumerate() {
                steady
                    .motions
                    .fixed_view_mut::<6, 1>(6 * frame, load)
                    .copy_from(motion);
                model.residuals[(frame, load)] = motions.residuals[frame];
            }
        }
        model.reference = field.temperatures;
        Ok(model)
    }

    /// The response to each load, in the order of the device, for what has a place in the mesh.
    #[must_use]
    pub fn response(&self) -> &ThermalResponse {
        &self.response
    }

    /// What the rigid motion of each frame leaves over of the displacement of its face, per unit change of each load: root mean square over
    /// the area in metres. One row per frame and one column per load. A face that warps by much more than it moves has no pose worth
    /// the name.
    #[must_use]
    pub fn residuals(&self) -> &DMatrix<f64> {
        &self.residuals
    }

    /// Distance in metres from the centre of each frame's face to the origin of the frame. The device expands along this way too, which
    /// the motions do not contain: 2 mm of aluminium and 10 K make 0.5 µm. So a frame needs a face around its origin, or the
    /// distance must be harmless.
    #[must_use]
    pub fn distances(&self) -> &[f64] {
        &self.distances
    }

    /// Distance in metres from the centre of each frame's face to its farthest point, to compare with [`Self::distances`].
    pub(crate) fn face_radii(&self) -> &[f64] {
        &self.face_radii
    }

    /// Estimate of the most memory in bytes that this device takes while it is computed, to decide how many to compute at the same time.
    ///
    /// Half of it or more is the factorized elastic problem, whose size is known. It depends on the shape: a compact part needs more for
    /// the same number of nodes than one with thin walls. For a cube and a box with thin walls, with 9 000 to 123 000 nodes, the estimate is 5 to
    /// 22 % above the measured memory.
    #[must_use]
    pub fn memory(&self) -> usize {
        self.memory
    }

    /// The state after the device has settled under some loads, without the linear approximation of films and radiation.
    ///
    /// # Errors
    ///
    /// Loads that do not fit the device or are not possible, or for which the model has no solution.
    pub fn full(&self, loads: &Loads) -> Result<MeshedState, FemError> {
        on_one_thread(|| self.settle(loads))
    }

    fn settle(&self, loads: &Loads) -> Result<MeshedState, FemError> {
        let field = self.settled(loads)?;
        let pairs = field.temperatures.iter().zip(&self.reference);
        let change: Vec<f64> = pairs.map(|(now, then)| now - then).collect();
        let motions = self.motions(&change)?;
        let temperatures = self.meshed.means(&field.temperatures);
        let warnings = self
            .meshed
            .warnings(&field.temperatures, field.ambient, false);
        Ok(MeshedState {
            prediction: Prediction::new(temperatures, motions.relative, warnings),
            residuals: motions.residuals,
        })
    }

    pub(crate) fn settled(&self, loads: &Loads) -> Result<Field<'_>, FemError> {
        // The linear response is a good start. Far away from the reference state it may be a bad one, or not possible at all.
        let predicted = self.predicted_film_means(loads);
        self.meshed.temperatures(loads, predicted).or_else(|_| {
            let at_ambient = self.meshed.all_at(loads.ambient_temperature);
            self.meshed.temperatures(loads, at_ambient)
        })
    }

    fn predicted_film_means(&self, loads: &Loads) -> DVector<f64> {
        let reference = &self.response.reference_loads;
        let ambient = loads.ambient_temperature - reference.ambient_temperature;
        let powers = loads.source_powers.iter().zip(&reference.source_powers);
        let changes = std::iter::once(ambient).chain(powers.map(|(new, old)| new - old));
        let columns = self.film_means.column_iter().zip(changes);
        columns.fold(
            self.reference_film_means.clone(),
            |means, (column, change)| means + column * change,
        )
    }

    /// Motions of the frames relative to the datum that follow from temperature changes at the nodes of the mesh.
    pub(crate) fn motions(&self, change: &[f64]) -> Result<Motions, FemError> {
        // The deformation is proportional to the change, which may be any number: a response is per watt. The solver wants possible temperatures.
        let largest = change
            .iter()
            .fold(0.0, |largest: f64, change| largest.max(change.abs()));
        let scale = if largest > 0.0 {
            LARGEST_CHANGE / largest
        } else {
            1.0
        };
        let temperature: Vec<f64> = change
            .iter()
            .map(|change| STRESS_FREE + scale * change)
            .collect();
        let displacement = self.elastic.solve(&ElasticLoads {
            temperature: Some(&temperature),
            ..Default::default()
        })?;
        let mut absolute = Vec::with_capacity(self.poses.len());
        let mut residuals = Vec::with_capacity(self.poses.len());
        for ((id, surface), pose) in self.meshed.frames.iter().zip(&self.poses) {
            let fit = self.meshed.rigid_fit(id, surface, &displacement.values)?;
            let rotation = Vector3::from(fit.rotation) / scale;
            let from_centre = pose.translation.vector - Vector3::from(fit.centroid);
            let translation = Vector3::from(fit.translation) / scale + rotation.cross(&from_centre);
            // From the axes of the mesh into those of the frame.
            let to_frame = pose.rotation.inverse();
            absolute.push((to_frame * rotation, to_frame * translation));
            residuals.push(fit.residual / scale);
        }
        let (datum_rotation, datum_translation) = absolute[self.datum];
        let relative = absolute
            .iter()
            .zip(&self.poses)
            .map(|((rotation, translation), pose)| {
                // The motion that the frame would have if it were fixed to the datum.
                let frame_se3_datum = pose.inv_mul(&self.poses[self.datum]);
                let carried = frame_se3_datum.rotation * datum_rotation;
                let shifted = frame_se3_datum.rotation * datum_translation
                    + frame_se3_datum.translation.vector.cross(&carried);
                let (rotation, translation) = (rotation - carried, translation - shifted);
                Vector6::new(
                    rotation.x,
                    rotation.y,
                    rotation.z,
                    translation.x,
                    translation.y,
                    translation.z,
                )
            });
        Ok(Motions {
            relative: relative.collect(),
            residuals,
        })
    }
}

impl MeshedDevice<'_> {
    /// The rigid motion of the face of a frame.
    fn rigid_fit(
        &self,
        frame: &str,
        surface: &str,
        displacement: &[[f64; 3]],
    ) -> Result<RigidFit, FemError> {
        let fit = view(&self.mesh, "frame", frame, surface)?.rigid_fit(displacement);
        fit.map_err(|error| FemError::Surface {
            element: "frame",
            id: frame.to_owned(),
            error,
        })
    }

    /// Mean temperature of each node.
    pub(crate) fn means(&self, field: &[f64]) -> Vec<f64> {
        self.nodes.iter().map(|(_, mean)| mean.of(field)).collect()
    }

    /// The elastic bodies, held at three nodes in six directions.
    fn elasticity(&self) -> Result<ElasticModel, FemError> {
        let at = |name: &str| {
            let set = self.mesh.node_set(name);
            let node = set.expect("the nodes were named before").nodes()[0];
            Vector3::from(self.mesh.nodes()[node])
        };
        let [first, second, third] = HOLDS.map(at);
        let edge = second - first;
        let out = edge.cross(&(third - first)).normalize();
        let across = out.cross(&edge.normalize());
        let supports = [
            Support::fixed(),
            Support::along(&[across.into(), out.into()])?,
            Support::along(&[out.into()])?,
        ];
        let solids = || self.solids.iter();
        Ok(ElasticModel {
            elasticities: solids()
                .map(|(name, s)| (name.clone(), s.elasticity))
                .collect(),
            expansions: solids()
                .map(|(name, s)| (name.clone(), s.expansion))
                .collect(),
            stress_free_temperatures: solids()
                .map(|(name, _)| (name.clone(), STRESS_FREE))
                .collect(),
            supports: HOLDS.map(str::to_owned).into_iter().zip(supports).collect(),
            ..Default::default()
        })
    }

    /// The temperatures that the device reaches when the loads stay constant.
    ///
    /// The coefficient of a film belongs to the mean temperature of its surface. Newton's method finds the means that agree with the field
    /// they lead to.
    ///
    /// `start` has the means to begin with. They only decide how many rounds it takes.
    fn temperatures(&self, loads: &Loads, start: DVector<f64>) -> Result<Field<'_>, FemError> {
        loads.check_for(self.device)?;
        let ambient = loads.ambient_temperature;
        let mut means = start;
        let mut change = f64::INFINITY;
        for _ in 0..MOST_ROUNDS {
            let films = self.films.iter().zip(&means);
            let films: Vec<FilmState> = films
                .map(|(film, &mean)| film.state(mean, ambient))
                .collect();
            let conduction = SteadyConduction::new(
                &self.mesh,
                &self.conduction(films.iter().map(|film| film.coefficient)),
                &SparseCholesky,
            )?;
            let given = self.loads(|_| Value::Uniform(ambient), ambient, &loads.source_powers);
            let temperatures = conduction.solve(&given)?.values;
            let difference = self.film_means(&temperatures) - &means;
            let field = Field {
                conduction,
                temperatures,
                films,
                ambient,
            };
            change = difference.amax();
            if change <= SETTLED || !self.films.iter().any(FilmPlace::depends_on_temperature) {
                return Ok(field);
            }
            let columns = self.film_columns(&field, loads)?;
            means += self.with_films(&field, &columns, &difference, 0.0)?;
        }
        Err(FemError::FilmsDoNotSettle { change })
    }

    /// Change of the temperatures in a state per unit change of one load: the ambient temperature, or a heat source.
    ///
    /// `columns` are those of [`Self::film_columns`]. The second result has the change of the mean temperature of each film.
    fn respond(
        &self,
        field: &Field<'_>,
        columns: &[Vec<f64>],
        loads: &Loads,
        load: usize,
    ) -> Result<(Vec<f64>, DVector<f64>), FemError> {
        let ambient = if load == 0 { 1.0 } else { 0.0 };
        let mut powers = vec![0.0; self.sources.len()];
        if load > 0 {
            powers[load - 1] = 1.0;
        }
        // With constant coefficients of the films.
        let change = self.loads(|_| Value::Uniform(ambient), ambient, &powers);
        let mut change = field.respond(self, loads, &change)?;
        let means = self.with_films(field, columns, &self.film_means(&change), ambient)?;
        for ((column, film), mean) in columns.iter().zip(&field.films).zip(&means) {
            let coefficient = film.per_kelvin * mean + film.per_kelvin_of_ambient * ambient;
            for (change, column) in change.iter_mut().zip(column) {
                *change += coefficient * column;
            }
        }
        Ok((change, means))
    }

    /// Change of all temperatures per unit of the coefficient of each film. Empty for a film whose coefficient cannot change.
    fn film_columns(&self, field: &Field<'_>, loads: &Loads) -> Result<Vec<Vec<f64>>, FemError> {
        let mut columns = Vec::with_capacity(self.films.len());
        for (index, (place, film)) in self.films.iter().zip(&field.films).enumerate() {
            if film.per_kelvin == 0.0 && film.per_kelvin_of_ambient == 0.0 {
                columns.push(Vec::new());
                continue;
            }
            // A larger coefficient takes heat in proportion to the local difference from the ambient temperature.
            let lookup = Lookup::new(self, place, &field.temperatures)?;
            let less = |at: [f64; 3]| (field.ambient - lookup.at(at)) / film.coefficient;
            let change = self.loads(
                |other| {
                    if other == index {
                        Value::Function(&less)
                    } else {
                        Value::Uniform(0.0)
                    }
                },
                0.0,
                &vec![0.0; self.sources.len()],
            );
            columns.push(field.respond(self, loads, &change)?);
        }
        Ok(columns)
    }

    /// The change of the mean temperature of each film, with the effect of the changing coefficients.
    ///
    /// `constant` is the same for constant coefficients. The coefficient of one film is one number, so as many unknowns are left as there are
    /// films.
    fn with_films(
        &self,
        field: &Field<'_>,
        columns: &[Vec<f64>],
        constant: &DVector<f64>,
        ambient: f64,
    ) -> Result<DVector<f64>, FemError> {
        let mut matrix = DMatrix::identity(self.films.len(), self.films.len());
        let mut right = constant.clone();
        for (index, (column, film)) in columns.iter().zip(&field.films).enumerate() {
            if !column.is_empty() {
                let means = self.film_means(column);
                right += &means * (film.per_kelvin_of_ambient * ambient);
                let mut of_film = matrix.column_mut(index);
                of_film -= means * film.per_kelvin;
            }
        }
        let means = matrix.lu().solve(&right);
        means.ok_or(FemError::FilmsDoNotSettle {
            change: f64::INFINITY,
        })
    }

    fn all_at(&self, temperature: f64) -> DVector<f64> {
        DVector::from_element(self.films.len(), temperature)
    }

    pub(crate) fn film_means(&self, field: &[f64]) -> DVector<f64> {
        DVector::from_iterator(
            self.films.len(),
            self.films.iter().map(|film| film.mean.of(field)),
        )
    }

    /// What is doubtful about the couplings and the materials at these temperatures. Heat capacities matter only for changes over time.
    pub(crate) fn warnings(&self, field: &[f64], ambient: f64, over_time: bool) -> Vec<Warning> {
        let of = |mean: &Mean| mean.of(field);
        let films = self
            .films
            .iter()
            .flat_map(|film| Warning::of_coupling(film.coupling, &[of(&film.mean)], ambient));
        let joints = self.joints.iter().flat_map(|joint| {
            let [one, other] = &joint.sides;
            Warning::of_coupling(joint.coupling, &[of(one), of(other)], ambient)
        });
        let parts = self.parts.iter().flat_map(|(part, material, nodes)| {
            let temperatures = nodes.iter().map(|&node| field[node]);
            let coldest = temperatures.clone().fold(f64::INFINITY, f64::min);
            let warmest = temperatures.fold(f64::NEG_INFINITY, f64::max);
            Warning::of_part(part, material, [coldest, warmest], over_time)
        });
        Warning::worst(films.chain(joints).chain(parts))
    }

    /// The thermal model for given coefficients of the films.
    pub(crate) fn conduction(&self, films: impl Iterator<Item = f64>) -> ConductionModel {
        let places = self.films.iter();
        let radiating = places.clone().filter(|film| film.emissivity > 0.0);
        ConductionModel {
            conductivities: self
                .solids
                .iter()
                .map(|(name, solid)| (name.clone(), solid.conductivity))
                .collect(),
            film_coefficients: places
                .zip(films)
                .map(|(place, film)| (place.surface.clone(), film))
                .collect(),
            emissivities: radiating
                .map(|film| (film.surface.clone(), film.emissivity))
                .collect(),
            conductances: self
                .joints
                .iter()
                .map(|joint| (joint.surface.clone(), joint.conductance))
                .collect(),
            ..Default::default()
        }
    }

    /// Loads with an ambient temperature for each film by its position.
    fn loads<'v>(
        &self,
        films: impl Fn(usize) -> Value<'v>,
        surroundings: f64,
        powers: &[f64],
    ) -> ThermalLoads<'v> {
        let Densities { volumes, areas } = self.densities(powers);
        let uniform = |values: BTreeMap<String, f64>| {
            values
                .into_iter()
                .map(|(name, value)| (name, Value::Uniform(value)))
                .collect()
        };
        ThermalLoads {
            fluxes: uniform(areas),
            sources: uniform(volumes),
            ..self.surroundings(films, Value::Uniform(surroundings))
        }
    }

    /// Temperatures outside of the device, without heat sources.
    pub(crate) fn surroundings<'v>(
        &self,
        films: impl Fn(usize) -> Value<'v>,
        surroundings: Value<'v>,
    ) -> ThermalLoads<'v> {
        let places = self.films.iter();
        let radiating = places.clone().filter(|film| film.emissivity > 0.0);
        ThermalLoads {
            ambient: places
                .enumerate()
                .map(|(index, place)| (place.surface.clone(), films(index)))
                .collect(),
            surroundings: radiating
                .map(|film| (film.surface.clone(), surroundings))
                .collect(),
            ..Default::default()
        }
    }

    /// The heat of the sources at their places. Powers on the same place add up.
    pub(crate) fn densities(&self, powers: &[f64]) -> Densities {
        let mut all = Densities::default();
        for (source, power) in self.sources.iter().zip(powers) {
            let (densities, name) = match &source.place {
                Place::Region { name } => (&mut all.volumes, name),
                Place::Surface { name } => (&mut all.areas, name),
            };
            *densities.entry(name.clone()).or_default() += power / source.size;
        }
        all
    }
}

impl Field<'_> {
    fn respond(
        &self,
        meshed: &MeshedDevice<'_>,
        loads: &Loads,
        change: &ThermalLoads<'_>,
    ) -> Result<Vec<f64>, FemError> {
        let ambient = loads.ambient_temperature;
        let state = meshed.loads(|_| Value::Uniform(ambient), ambient, &loads.source_powers);
        Ok(self
            .conduction
            .respond(&state, &self.temperatures, change)?
            .values)
    }
}

impl FilmPlace<'_> {
    pub(crate) fn depends_on_temperature(&self) -> bool {
        matches!(self.law, Law::Film(Film::Natural { .. }))
    }

    pub(crate) fn state(&self, surface: f64, ambient: f64) -> FilmState {
        let film = match self.law {
            Law::Constant(coefficient) => {
                return FilmState {
                    coefficient,
                    per_kelvin: 0.0,
                    per_kelvin_of_ambient: 0.0,
                };
            }
            Law::Film(film) => Coefficient::of_film(film, surface, ambient),
        };
        // The slopes of the heat flow contain the coefficient itself and its change times this difference. Without a difference, the
        // correlation has no slope: the coefficient grows with a root of the difference. For a surface of one temperature this has
        // no effect, because no heat flows. For others it is a limit of the response, see `MeshedModel`.
        let difference = surface - ambient;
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
        let (element, id) = ("coupling", place.coupling.id());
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
