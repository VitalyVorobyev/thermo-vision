//! How the temperature of each node of the mesh moves the frames, for any stiffness of the parts and of their joints.
//!
//! The motion of a frame is a linear function of the temperatures. To compute it field by field would take one elastic solution for each field
//! and each region. But the elastic matrix is symmetric, so the other direction gives the same numbers: loads on the faces of a frame and of the datum, which
//! do the work of the motion between them, strain the device by `ε`. Then the motion for the temperature changes `θ` is the work of this state on the
//! thermal strain, `∫ tr σ(ε) α θ dV`. This takes six solutions per frame, for any number of fields and regions.
//!
//! These states are different for other stiffnesses. The elastic matrix is a sum of fixed matrices: one for the bulk modulus and one for the shear modulus of
//! each region, one for each of the two stiffnesses of each joint that gives way. So the states for a few devices are a basis in which the equations of any
//! other device are small.
//!
//! What a basis of these states alone leaves out of the motion is a product: the error of the state times that part of the real displacement which is not in the
//! basis. So the basis also has the displacements that the most important fields of the temperature cause. They cost a few solutions more and make the error
//! 8 to 700 times smaller.

use std::collections::BTreeMap;

use nalgebra::{Cholesky, DMatrix, DVector, Dyn, Matrix3, Vector3};
use rayon::prelude::*;
use thermo_fem::elastic::{
    ElasticError, ElasticJoint, ElasticLoads, ElasticModel, Elastostatics, VectorValue,
};
use thermo_fem::element::quadrature::{TET_4, TRI_7};
use thermo_fem::element::{ReferenceElement, Tet10, Tri6, map_surface, map_volume};
use thermo_fem::linsolve::{SolveError, SparseCholesky};
use thermo_fem::mesh::Elements;

use super::forms::{NOT_FOLDED, both_sides};
use super::numbers::Numbers;
use crate::meshed::view;
use crate::model::{FaceMotion, LARGEST_CHANGE, STRESS_FREE};
use crate::one_thread::on_one_thread;
use crate::{FemError, MeshedModel};

/// Devices whose elastic equations are in memory at the same time. Each needs about as much as the model of the whole mesh.
const AT_ONCE: usize = 3;
/// Fields of the temperature whose displacements are in the basis too, the most important ones. The first is the same everywhere, so a device of one temperature and
/// one material is exact.
const WARM: usize = 8;
/// Elements whose strains are in memory at the same time, for each thread.
const ELEMENTS_AT_ONCE: usize = 256;
/// The smallest part of a displacement that is no rounding: the elastic solutions have ten digits.
const NEW: f64 = 1e-10;
/// What is left of the energy of a state after the part that the others before it have. Below this, it is rounding.
const LEFT: f64 = 1e-12;
/// The smallest pivot of the equations, each scaled to 1 on the diagonal. Below this, rounding could reach the fourth digit of a motion.
const SMALLEST_PIVOT: f64 = 1e-12;

/// A load per area in Pa that depends on the place.
type Pull = dyn Fn([f64; 3]) -> [f64; 3] + Sync;

/// The elastic equations in the basis of some states, and what the temperatures do there.
pub(super) struct Motions {
    /// Per bulk modulus and per shear modulus of each region.
    regions: Vec<[DMatrix<f64>; 2]>,
    /// Per normal and per tangential stiffness of each joint that gives way.
    joints: Vec<[DMatrix<f64>; 2]>,
    /// For each region, the work of each state on the thermal strain of each field, per kelvin, unit of its expansion and three times its bulk modulus.
    work: Vec<DMatrix<f64>>,
    /// Motions of the frames relative to the datum in each state: six rows per frame, and one column per state.
    frames: DMatrix<f64>,
    /// Number of states that come from the first half of the devices.
    of_half: usize,
}

impl Motions {
    /// For fields of the temperature, one per column. The states are those of `devices`, of which the first is the one of the mesh.
    pub(super) fn new(
        model: &MeshedModel<'_>,
        devices: &[Numbers<'_>],
        fields: &DMatrix<f64>,
    ) -> Result<Self, FemError> {
        let mut states = Basis::default();
        let mut of_half = 0;
        for (group, some) in devices.chunks(AT_ONCE).enumerate() {
            let found: Result<Vec<_>, _> = some
                .par_iter()
                .map(|numbers| on_one_thread(|| states_of(model, numbers, fields)))
                .collect();
            for (at, found) in found?.into_iter().enumerate() {
                found.into_iter().for_each(|state| states.add(state));
                if group * AT_ONCE + at < devices.len().div_ceil(2) {
                    of_half = states.directions.len();
                }
            }
        }
        let states = beside(3 * model.meshed.mesh.nodes().len(), &states.directions);
        let raw = Self::between(model, &states, fields, of_half)?;
        let nominal = &devices[0];
        let (change, of_half) = orthogonal(&raw.stiffness(nominal), of_half);
        let in_basis = |matrix: &DMatrix<f64>| change.tr_mul(&(matrix * &change));
        let both = |all: &[[DMatrix<f64>; 2]]| -> Vec<[DMatrix<f64>; 2]> {
            all.iter()
                .map(|[one, other]| [in_basis(one), in_basis(other)])
                .collect()
        };
        Ok(Self {
            regions: both(&raw.regions),
            joints: both(&raw.joints),
            work: raw.work.iter().map(|work| change.tr_mul(work)).collect(),
            frames: &raw.frames * &change,
            of_half,
        })
    }

    /// All matrices for displacements as they are, one per column with three rows per node.
    fn between(
        model: &MeshedModel<'_>,
        states: &DMatrix<f64>,
        fields: &DMatrix<f64>,
        of_half: usize,
    ) -> Result<Self, FemError> {
        let meshed = model.meshed;
        let mesh = &meshed.mesh;
        let Elements::Tet10(elements) = mesh.elements() else {
            return Err(FemError::LinearElements);
        };
        let (by_way, by_node) = (states.transpose(), fields.transpose());
        let mut regions = Vec::new();
        let mut work = Vec::new();
        for name in meshed.solids.keys() {
            let region = mesh.region(name).into_iter();
            let region: Vec<[usize; 10]> = region
                .flat_map(|region| region.elements())
                .map(|&element| elements[element])
                .collect();
            // The pieces are added in their order, so the number of threads changes no digit.
            let pieces: Vec<_> = region
                .par_chunks(ELEMENTS_AT_ONCE)
                .map(|some| in_elements(mesh.nodes(), some, &by_way, &by_node))
                .collect();
            let size = states.ncols();
            let mut sum = [DMatrix::zeros(size, size), DMatrix::zeros(size, size)];
            let mut of_fields = DMatrix::zeros(size, fields.ncols());
            for ([bulk, shear], of_piece) in pieces {
                sum[0] += bulk;
                sum[1] += shear;
                of_fields += of_piece;
            }
            regions.push(sum);
            work.push(of_fields);
        }
        let giving = meshed.joints.iter().filter(|joint| joint.gives().is_some());
        let joints =
            giving.map(|joint| in_joint(mesh.nodes(), &both_sides(mesh, &joint.surface), &by_way));
        let joints = joints.collect();
        let mut frames = DMatrix::zeros(6 * meshed.frames.len(), states.ncols());
        for (state, mut motions) in states.column_iter().zip(frames.column_iter_mut()) {
            let (displacement, _) = state.as_slice().as_chunks::<3>();
            motions.copy_from(&moved(model, displacement)?);
        }
        Ok(Self {
            regions,
            joints,
            work,
            frames,
            of_half,
        })
    }

    /// The same for the first fields only, and for the states of half of the devices.
    pub(super) fn first(&self, fields: usize) -> Self {
        let states = self.of_half;
        let cut = |all: &[[DMatrix<f64>; 2]]| -> Vec<[DMatrix<f64>; 2]> {
            let cut = |matrix: &DMatrix<f64>| matrix.view((0, 0), (states, states)).into_owned();
            all.iter()
                .map(|[one, other]| [cut(one), cut(other)])
                .collect()
        };
        Self {
            regions: cut(&self.regions),
            joints: cut(&self.joints),
            work: self
                .work
                .iter()
                .map(|work| work.view((0, 0), (states, fields)).into_owned())
                .collect(),
            frames: self.frames.columns(0, states).into_owned(),
            of_half: states,
        }
    }

    /// Number of states in the basis.
    fn states(&self) -> usize {
        self.frames.ncols()
    }

    fn stiffness(&self, numbers: &Numbers<'_>) -> DMatrix<f64> {
        let states = self.states();
        let mut all = DMatrix::zeros(states, states);
        let of_joints = self.joints.iter().zip(&numbers.gives);
        for (matrices, values) in self.regions.iter().zip(&numbers.moduli).chain(of_joints) {
            for (matrix, value) in matrices.iter().zip(values) {
                all += matrix * *value;
            }
        }
        all
    }

    /// Motions per kelvin of each field, for a device with these numbers.
    ///
    /// The basis has the energy 1 in each direction for the device of the mesh, so the equations are as good as the stiffnesses are near to those. An error says that
    /// they are so far away that rounding matters.
    pub(super) fn of(&self, numbers: &Numbers<'_>) -> Result<DMatrix<f64>, FemError> {
        let (equations, scales) = solvable(self.stiffness(numbers))?;
        let scaled = |mut matrix: DMatrix<f64>| {
            for (mut row, scale) in matrix.row_iter_mut().zip(&scales) {
                row *= *scale;
            }
            matrix
        };
        let adjoint = scaled(equations.solve(&scaled(self.frames.transpose())));
        let fields = self.work.first().map_or(0, DMatrix::ncols);
        let mut work = DMatrix::zeros(self.states(), fields);
        let expansions = numbers.expansions.iter().zip(&numbers.moduli);
        for (of_region, (expansion, [bulk, _])) in self.work.iter().zip(expansions) {
            work += of_region * (3.0 * bulk * expansion);
        }
        Ok(adjoint.tr_mul(&work))
    }
}

/// The factors of a stiffness that is scaled to 1 on its diagonal, and these scales. An error if rounding matters.
pub(super) fn solvable(
    mut stiffness: DMatrix<f64>,
) -> Result<(Cholesky<f64, Dyn>, DVector<f64>), ElasticError> {
    let scales = stiffness.diagonal().map(|value| 1.0 / value.sqrt());
    for (row, one) in scales.iter().enumerate() {
        for (column, other) in scales.iter().enumerate() {
            stiffness[(row, column)] *= one * other;
        }
    }
    let equations = stiffness.cholesky().filter(|equations| {
        let pivots = equations.l_dirty().diagonal();
        pivots.iter().all(|pivot| pivot * pivot > SMALLEST_PIVOT)
    });
    let equations = equations.ok_or(ElasticError::Solve(SolveError::IllConditioned))?;
    Ok((equations, scales))
}

/// Displacements at right angles to each other as numbers, each with the length 1. Without this step, the few digits that are different between the states of two
/// devices would be lost in the products of their strains.
#[derive(Default)]
struct Basis {
    directions: Vec<DVector<f64>>,
}

impl Basis {
    /// Adds what is new in a displacement.
    fn add(&mut self, mut state: DVector<f64>) {
        let mut length = state.norm();
        let least = NEW * length;
        // Twice, because rounding leaves something the first time.
        for _ in 0..2 {
            for known in &self.directions {
                state.axpy(-known.dot(&state), known, 1.0);
            }
            length = state.norm();
        }
        if length > least {
            self.directions.push(state / length);
        }
    }
}

/// The elastic equations of a device with other numbers in the same mesh.
fn bodies(model: &MeshedModel<'_>, numbers: &Numbers<'_>) -> Result<ElasticModel, FemError> {
    let meshed = model.meshed;
    let mut bodies = meshed.elasticity()?;
    for (region, solid) in meshed.solids.keys().zip(&numbers.solids) {
        let (elasticity, expansion) = (solid.elasticity.clone(), solid.expansion.clone());
        bodies.elasticities.insert(region.clone(), elasticity);
        bodies.expansions.insert(region.clone(), expansion);
    }
    let giving = meshed.joints.iter().filter(|joint| joint.gives().is_some());
    for (joint, &[normal, tangential]) in giving.zip(&numbers.gives) {
        bodies
            .joints
            .insert(joint.surface.clone(), ElasticJoint { normal, tangential });
    }
    Ok(bodies)
}

/// The states of a device under the loads that do the work of each motion between a frame and the datum, and its displacements for the most important fields. Each
/// is in equilibrium, so the nodes that hold the device bear no force.
fn states_of(
    model: &MeshedModel<'_>,
    numbers: &Numbers<'_>,
    fields: &DMatrix<f64>,
) -> Result<Vec<DVector<f64>>, FemError> {
    let meshed = model.meshed;
    let mesh = &meshed.mesh;
    let elastic = Elastostatics::new(mesh, &bodies(model, numbers)?, &SparseCholesky)
        .map_err(|error| meshed.loose(error))?;
    let at_rest = vec![[0.0; 3]; mesh.nodes().len()];
    let mut faces = Vec::with_capacity(meshed.frames.len());
    for (id, surface) in &meshed.frames {
        let centre = Vector3::from(meshed.rigid_fit(id, surface, &at_rest)?.centroid);
        let samples = view(mesh, "frame", id, surface)?.samples();
        let area: f64 = samples.iter().map(|sample| sample.area).sum();
        let mut inertia = Matrix3::zeros();
        for sample in &samples {
            let from = Vector3::from(sample.position) - centre;
            inertia += (Matrix3::from_diagonal_element(from.norm_squared())
                - from * from.transpose())
                * sample.area;
        }
        let inverse = inertia
            .try_inverse()
            .expect("a surface has an area, so it is not a line");
        faces.push((surface, centre, area, inverse));
    }
    let centres: Vec<_> = faces.iter().map(|(_, centre, ..)| *centre).collect();
    let to_frames = relative_to_datum(model, &centres);
    let mut states = Vec::new();
    for (at, row) in to_frames.row_iter().enumerate() {
        if at / 6 == model.datum {
            continue;
        }
        // The fitted translation is the mean of the displacement `u`, the rotation the inverse of the inertia times the sum of `r × u`.
        let mut pulls: BTreeMap<&String, Vec<[Vector3<f64>; 3]>> = BTreeMap::new();
        for (face, (surface, centre, area, inverse)) in faces.iter().enumerate() {
            let part = |from: usize| Vector3::from_fn(|i, _| row[6 * face + from + i]);
            let (about, along) = (inverse * part(0), part(3) / *area);
            pulls
                .entry(surface)
                .or_default()
                .push([*centre, about, along]);
        }
        let pulls: Vec<(&String, Box<Pull>)> = pulls
            .into_iter()
            .map(|(surface, parts)| -> (&String, Box<Pull>) {
                let pull = move |at: [f64; 3]| -> [f64; 3] {
                    let parts = parts.iter().map(|[centre, about, along]| {
                        about.cross(&(Vector3::from(at) - centre)) + along
                    });
                    parts.sum::<Vector3<f64>>().into()
                };
                (surface, Box::new(pull))
            })
            .collect();
        let state = elastic.solve(&ElasticLoads {
            tractions: pulls
                .iter()
                .map(|(surface, pull)| ((*surface).clone(), VectorValue::Function(&**pull)))
                .collect(),
            ..Default::default()
        })?;
        states.push(DVector::from_vec(state.values.concat()));
    }
    for field in fields.column_iter().take(WARM) {
        let largest = field.amax();
        let temperature: Vec<f64> = field
            .iter()
            .map(|change| STRESS_FREE + LARGEST_CHANGE * change / largest)
            .collect();
        let state = elastic.solve(&ElasticLoads {
            temperature: Some(&temperature),
            ..Default::default()
        })?;
        states.push(DVector::from_vec(state.values.concat()));
    }
    Ok(states)
}

/// The change of a basis with these products into one of states at right angles to each other, each with the length 1. Every new state is made of the old ones up to
/// its own place, so the first ones are also a basis of the first old ones, whose number is changed too. States that add nothing are left out.
fn orthogonal(products: &DMatrix<f64>, first: usize) -> (DMatrix<f64>, usize) {
    let size = products.nrows();
    let mut found: Vec<DVector<f64>> = Vec::new();
    let mut of_first = 0;
    for state in 0..size {
        if state == first {
            of_first = found.len();
        }
        let square = products[(state, state)];
        if square <= 0.0 {
            continue;
        }
        let mut next = DVector::zeros(size);
        next[state] = 1.0 / square.sqrt();
        // Twice, because rounding leaves something the first time.
        for _ in 0..2 {
            let product = products * &next;
            for known in &found {
                next.axpy(-known.dot(&product), known, 1.0);
            }
        }
        let left = next.dot(&(products * &next));
        if left > LEFT {
            found.push(next / left.sqrt());
        }
    }
    if first >= size {
        of_first = found.len();
    }
    (beside(size, &found), of_first)
}

/// A matrix of these columns. There are none if nothing in the device expands and it has a single frame.
fn beside(rows: usize, columns: &[DVector<f64>]) -> DMatrix<f64> {
    if columns.is_empty() {
        DMatrix::zeros(rows, 0)
    } else {
        DMatrix::from_columns(columns)
    }
}

/// Products of states in some elements: of the changes of volume, and of the changes of shape as the shear modulus weighs them. And the changes of volume times each field.
fn in_elements(
    nodes: &[[f64; 3]],
    elements: &[[usize; 10]],
    by_way: &DMatrix<f64>,
    by_node: &DMatrix<f64>,
) -> ([DMatrix<f64>; 2], DMatrix<f64>) {
    let (states, fields) = (by_way.nrows(), by_node.nrows());
    let points = TET_4.points.len() * elements.len();
    let mut volume = DMatrix::zeros(states, points);
    let mut shape = DMatrix::zeros(states, 6 * points);
    let mut warmth = DMatrix::zeros(fields, points);
    let mut column = 0;
    for element in elements {
        let corners = element.map(|node| nodes[node]);
        for point in TET_4.points {
            let map = map_volume::<Tet10, 10>(&corners, point.xi).expect(NOT_FOLDED);
            let root = (map.determinant * point.weight).sqrt();
            // Derivative `slope[i][j]` of the displacement along `i` in the direction `j`, for all states.
            let mut slope: [[DVector<f64>; 3]; 3] =
                std::array::from_fn(|_| std::array::from_fn(|_| DVector::zeros(states)));
            for ((&node, gradient), value) in element
                .iter()
                .zip(map.gradients)
                .zip(Tet10::values(point.xi))
            {
                for (way, slope) in slope.iter_mut().enumerate() {
                    let displacement = by_way.column(3 * node + way);
                    for (slope, gradient) in slope.iter_mut().zip(gradient) {
                        slope.axpy(root * gradient, &displacement, 1.0);
                    }
                }
                warmth
                    .column_mut(column)
                    .axpy(root * value, &by_node.column(node), 1.0);
            }
            let trace = &slope[0][0] + &slope[1][1] + &slope[2][2];
            for (way, next) in [(0, 1), (1, 2), (2, 0)] {
                // Twice the square of the deviatoric strain.
                let mut along = shape.column_mut(6 * column + way);
                along.copy_from(&slope[way][way]);
                along.axpy(-1.0 / 3.0, &trace, 1.0);
                along *= std::f64::consts::SQRT_2;
                let mut across = shape.column_mut(6 * column + 3 + way);
                across.copy_from(&slope[way][next]);
                across += &slope[next][way];
            }
            volume.set_column(column, &trace);
            column += 1;
        }
    }
    let products = [&volume * volume.transpose(), &shape * shape.transpose()];
    (products, &volume * warmth.transpose())
}

/// Products of the jumps of states at a joint, along its normal and along its faces.
fn in_joint(nodes: &[[f64; 3]], faces: &[[usize; 12]], by_way: &DMatrix<f64>) -> [DMatrix<f64>; 2] {
    let states = by_way.nrows();
    let mut sum = [
        DMatrix::zeros(states, states),
        DMatrix::zeros(states, states),
    ];
    for some in faces.chunks(ELEMENTS_AT_ONCE) {
        let points = TRI_7.points.len() * some.len();
        let mut across = DMatrix::zeros(states, points);
        let mut along = DMatrix::zeros(states, 3 * points);
        let mut column = 0;
        for face in some {
            let corners = std::array::from_fn(|i| nodes[face[i]]);
            for point in TRI_7.points {
                let area = map_surface::<Tri6, 6>(&corners, point.xi).area_vector;
                let area = Vector3::from(area);
                let normal = area.normalize();
                let root = (area.norm() * point.weight).sqrt();
                let values = Tri6::values(point.xi);
                let jump: [DVector<f64>; 3] = std::array::from_fn(|way| {
                    let mut jump = DVector::zeros(states);
                    for (i, value) in values.iter().enumerate() {
                        for (node, sign) in [(face[i], root), (face[i + 6], -root)] {
                            jump.axpy(sign * value, &by_way.column(3 * node + way), 1.0);
                        }
                    }
                    jump
                });
                let mut opens = across.column_mut(column);
                for (jump, normal) in jump.iter().zip(&normal) {
                    opens.axpy(*normal, jump, 1.0);
                }
                for (way, jump) in jump.iter().enumerate() {
                    let mut along = along.column_mut(3 * column + way);
                    along.copy_from(jump);
                    along.axpy(-normal[way], &across.column(column), 1.0);
                }
                column += 1;
            }
        }
        sum[0] += &across * across.transpose();
        sum[1] += &along * along.transpose();
    }
    sum
}

/// Motions of the frames relative to the datum for a displacement of the mesh.
fn moved(model: &MeshedModel<'_>, displacement: &[[f64; 3]]) -> Result<DVector<f64>, FemError> {
    let meshed = model.meshed;
    let mut faces = Vec::with_capacity(meshed.frames.len());
    for (id, surface) in &meshed.frames {
        let fit = meshed.rigid_fit(id, surface, displacement)?;
        faces.push(FaceMotion {
            centre: fit.centroid.into(),
            rotation: fit.rotation.into(),
            translation: fit.translation.into(),
        });
    }
    Ok(in_one(&model.relative(&faces)))
}

fn in_one(motions: &[nalgebra::Vector6<f64>]) -> DVector<f64> {
    let numbers = motions.iter().flat_map(|motion| motion.iter().copied());
    DVector::from_iterator(6 * motions.len(), numbers)
}

/// The matrix from the motions of the faces to those of the frames relative to the datum.
fn relative_to_datum(model: &MeshedModel<'_>, centres: &[Vector3<f64>]) -> DMatrix<f64> {
    let size = 6 * centres.len();
    let columns = (0..size).map(|one| {
        let mut unit = DVector::zeros(size);
        unit[one] = 1.0;
        let faces: Vec<FaceMotion> = centres
            .iter()
            .enumerate()
            .map(|(frame, &centre)| FaceMotion {
                centre,
                rotation: unit.fixed_rows::<3>(6 * frame).into_owned(),
                translation: unit.fixed_rows::<3>(6 * frame + 3).into_owned(),
            })
            .collect();
        in_one(&model.relative(&faces))
    });
    DMatrix::from_columns(&columns.collect::<Vec<_>>())
}
