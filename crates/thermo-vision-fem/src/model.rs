use std::collections::BTreeMap;

use nalgebra::{DMatrix, DVector, Isometry3, Vector3, Vector6};
use thermo_fem::elastic::{ElasticLoads, ElasticModel, Elastostatics, Support};
use thermo_fem::surface::RigidFit;
use thermo_fem::thermal::{ConductionModel, ThermalLoads, Value};
use thermo_vision_device::AMBIENT;
use thermo_vision_graph::{Influence, Loads, MechanicalTree, Prediction, ThermalResponse, Warning};

use crate::cavity::Facing;
use crate::measured::MeasuredCholesky;
use crate::meshed::{FilmPlace, HOLDS, Mean, NodeIn, view};
use crate::one_thread::on_one_thread;
use crate::state::Field;
use crate::{FemError, MeshedDevice, Place};

/// Any temperature at which all parts fit together. Only differences from it deform the device.
pub(crate) const STRESS_FREE: f64 = 300.0;
/// The largest difference from it in the solution, in kelvin. Every change is scaled to it and the motion back.
pub(crate) const LARGEST_CHANGE: f64 = 100.0;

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
///   If a surface has warm and cold places with exactly the mean of the air, the coefficient has a kink and the response leaves out its change.
///   This takes a cooled and a heated side, or a wall of a cavity that neither radiates nor gets heat.
/// - **Cavities.** The air of each has one temperature, at which it takes as much heat from its walls as it gives to them. Radiation goes from wall to
///   wall as in the network, see [`cavity_exchange`](thermo_vision_graph::cavity_exchange), for the mean of `T⁴` over each wall. The same radiation
///   arrives everywhere on a wall, and each of its places emits by its own temperature. So the model is as good as that of the network for walls of
///   one temperature. It does not know that a warm part of a wall heats mostly what is near. The areas are those of the mesh. All walls of a cavity
///   need a place in it, or none: then the cavity is left out.
/// - **Deformation.** Linear elasticity. Parts that share a face are bonded there, also at joints for heat. Three nodes hold the
///   device without a force, so nothing outside deforms it.
/// - **Joints that give way**, where a coupling [says so](thermo_vision_device::Hold): a layer with a stiffness per area along the normal and along the faces, or faces that
///   stay together and slide. They pull as they push, so a gap does not open, and nothing holds or slips by friction. A sliding face has to be flat, because the
///   facets of a curved one would hold what can turn. A part that nothing holds is an error, and so are parts that share only an edge, where the mesh would hold them like a hinge.
/// - **Frames.** Each moves with the rigid motion that fits best to its face. The way between the centre of the face and the origin of
///   the frame is taken as rigid: it turns with the face but does not expand, see [`MeshedModel::distances`].
///
/// Each model computes on a thread of its own, and only on one, so the number of processors does not change a result. Several models can be
/// computed at the same time. Where there are no threads, as in a browser, there is no model.
pub struct MeshedModel<'m> {
    pub(crate) meshed: &'m MeshedDevice<'m>,
    elastic: Elastostatics<'m>,
    memory: usize,
    /// Position of the datum among the frames.
    pub(crate) datum: usize,
    /// `mesh_se3_frame` of each frame in the reference state.
    poses: Vec<Isometry3<f64>>,
    pub(crate) reference: Vec<f64>,
    /// The unknowns of the reference state, see [`Field`].
    reference_unknowns: DVector<f64>,
    /// Their change per unit change of each load, one column per load.
    unknowns: DMatrix<f64>,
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

/// The rigid motion of the face of a frame in the axes of the mesh, in radians and metres. The rotation is about the centre.
pub(crate) struct FaceMotion {
    pub(crate) centre: Vector3<f64>,
    pub(crate) rotation: Vector3<f64>,
    pub(crate) translation: Vector3<f64>,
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
            elastic: Elastostatics::new(&meshed.mesh, &meshed.elasticity()?, &solver)
                .map_err(|error| meshed.loose(error))?,
            memory: solver.bytes() / 2 * 3 + meshed.mesh.nodes().len() * MEMORY_PER_NODE,
            datum: datum_position,
            response: ThermalResponse {
                reference_temperatures: meshed.means(&field.temperatures, &field.facing.airs),
                reference_poses: poses.iter().map(|pose| datum_se3_mesh * pose).collect(),
                datum: datum.to_owned(),
                frame_ids: meshed.frames.iter().map(|(id, _)| id.clone()).collect(),
                // Joints of the tree of links. The mesh has joints of its own.
                released_joints: Vec::new(),
                steady: Influence {
                    temperatures: DMatrix::zeros(node_ids.len(), load_ids.len()),
                    motions: DMatrix::zeros(6 * poses.len(), load_ids.len()),
                },
                after: Vec::new(),
                warnings: meshed.warnings(&field.temperatures, &field.facing, false),
                node_ids,
                load_ids,
                reference_loads,
            },
            residuals: DMatrix::zeros(poses.len(), manifest.thermal.sources.len() + 1),
            reference: Vec::new(),
            unknowns: DMatrix::zeros(meshed.unknowns(), manifest.thermal.sources.len() + 1),
            reference_unknowns: meshed.unknowns_of(&field)?,
            distances,
            face_radii,
            poses,
            meshed,
        };
        let influences = meshed.influences(&field, &model.response.reference_loads)?;
        meshed.check_cooled(&field, &influences)?;
        for load in 0..model.response.load_ids.len() {
            let loads = &model.response.reference_loads;
            let (change, unknowns) = meshed.respond(&field, &influences, loads, load)?;
            model.unknowns.set_column(load, &unknowns);
            let motions = model.motions(&change)?;
            let airs = meshed.airs(&unknowns);
            let means = meshed.means(&change, airs);
            let steady = &mut model.response.steady;
            for (row, mean) in means.into_iter().enumerate() {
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
        let temperatures = self.meshed.means(&field.temperatures, &field.facing.airs);
        let warnings = self
            .meshed
            .warnings(&field.temperatures, &field.facing, false);
        Ok(MeshedState {
            prediction: Prediction::new(temperatures, motions.relative, warnings),
            residuals: motions.residuals,
        })
    }

    pub(crate) fn settled(&self, loads: &Loads) -> Result<Field<'_>, FemError> {
        // The linear response is a good start. Far away from the reference state it may be a bad one, or not possible at all.
        let predicted = self.predicted_unknowns(loads);
        self.meshed.temperatures(loads, predicted)
    }

    fn predicted_unknowns(&self, loads: &Loads) -> DVector<f64> {
        let reference = &self.response.reference_loads;
        let ambient = loads.ambient_temperature - reference.ambient_temperature;
        let powers = loads.source_powers.iter().zip(&reference.source_powers);
        let changes = std::iter::once(ambient).chain(powers.map(|(new, old)| new - old));
        let columns = self.unknowns.column_iter().zip(changes);
        columns.fold(
            self.reference_unknowns.clone(),
            |unknowns, (column, change)| unknowns + column * change,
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
        let mut faces = Vec::with_capacity(self.poses.len());
        let mut residuals = Vec::with_capacity(self.poses.len());
        for (id, surface) in &self.meshed.frames {
            let fit = self.meshed.rigid_fit(id, surface, &displacement.values)?;
            faces.push(FaceMotion {
                centre: fit.centroid.into(),
                rotation: Vector3::from(fit.rotation) / scale,
                translation: Vector3::from(fit.translation) / scale,
            });
            residuals.push(fit.residual / scale);
        }
        Ok(Motions {
            relative: self.relative(&faces),
            residuals,
        })
    }

    /// Motions of the frames relative to the datum that follow from those of their faces.
    pub(crate) fn relative(&self, faces: &[FaceMotion]) -> Vec<Vector6<f64>> {
        let frames = faces.iter().zip(&self.poses);
        let absolute: Vec<_> = frames
            .map(|(face, pose)| {
                let from_centre = pose.translation.vector - face.centre;
                let translation = face.translation + face.rotation.cross(&from_centre);
                // From the axes of the mesh into those of the frame.
                let to_frame = pose.rotation.inverse();
                (to_frame * face.rotation, to_frame * translation)
            })
            .collect();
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
        relative.collect()
    }
}

impl MeshedDevice<'_> {
    /// The rigid motion of the face of a frame.
    pub(crate) fn rigid_fit(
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

    /// Mean temperature of each node, or its change. `airs` has that of the air in each cavity.
    pub(crate) fn means(&self, field: &[f64], airs: &[f64]) -> Vec<f64> {
        let nodes = self.nodes.iter().map(|(_, node)| match node {
            NodeIn::Mesh(mean) => mean.of(field),
            NodeIn::Air(cavity) => airs[*cavity],
        });
        nodes.collect()
    }

    /// The elastic bodies, held at three nodes in six directions.
    pub(crate) fn elasticity(&self) -> Result<ElasticModel, FemError> {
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
                .map(|(name, s)| (name.clone(), s.elasticity.clone()))
                .collect(),
            expansions: solids()
                .map(|(name, s)| (name.clone(), s.expansion.clone()))
                .collect(),
            stress_free_temperatures: solids()
                .map(|(name, _)| (name.clone(), STRESS_FREE))
                .collect(),
            supports: HOLDS.map(str::to_owned).into_iter().zip(supports).collect(),
            joints: self
                .joints
                .iter()
                .filter_map(|joint| Some((joint.surface.clone(), joint.gives()?)))
                .collect(),
            ..Default::default()
        })
    }

    /// What is doubtful about the couplings and the materials at these temperatures. Heat capacities matter only for changes over time.
    pub(crate) fn warnings(&self, field: &[f64], facing: &Facing, over_time: bool) -> Vec<Warning> {
        let of = |mean: &Mean| mean.of(field);
        let films = self.films.iter().flat_map(|film| {
            Warning::of_coupling(film.skin.coupling, &[of(&film.mean)], facing.air(film))
        });
        let joints = self.joints.iter().flat_map(|joint| {
            let [one, other] = &joint.sides;
            Warning::of_coupling(joint.coupling, &[of(one), of(other)], facing.room)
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
        let radiating = places.clone().filter(|film| film.skin.emissivity > 0.0);
        ConductionModel {
            conductivities: self
                .solids
                .iter()
                .map(|(name, solid)| (name.clone(), solid.conductivity.clone()))
                .collect(),
            film_coefficients: places
                .zip(films)
                .map(|(place, film)| (place.surface.clone(), film))
                .collect(),
            emissivities: radiating
                .map(|film| (film.surface.clone(), film.skin.emissivity))
                .collect(),
            conductances: self
                .joints
                .iter()
                .map(|joint| (joint.surface.clone(), joint.conductance))
                .collect(),
            ..Default::default()
        }
    }

    /// Loads with the temperature of the air and of the surroundings for each film.
    pub(crate) fn loads<'v>(
        &self,
        air: impl Fn(&FilmPlace<'_>) -> Value<'v>,
        surroundings: impl Fn(&FilmPlace<'_>) -> Value<'v>,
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
            ..self.surroundings(air, surroundings)
        }
    }

    /// Temperatures outside of the device, without heat sources.
    pub(crate) fn surroundings<'v>(
        &self,
        air: impl Fn(&FilmPlace<'_>) -> Value<'v>,
        surroundings: impl Fn(&FilmPlace<'_>) -> Value<'v>,
    ) -> ThermalLoads<'v> {
        let places = self.films.iter();
        let radiating = places.clone().filter(|film| film.skin.emissivity > 0.0);
        ThermalLoads {
            ambient: places
                .map(|film| (film.surface.clone(), air(film)))
                .collect(),
            surroundings: radiating
                .map(|film| (film.surface.clone(), surroundings(film)))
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
