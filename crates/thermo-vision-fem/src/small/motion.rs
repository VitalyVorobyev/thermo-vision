//! How the temperature of each node of the mesh moves the frames.
//!
//! The motion of a frame is a linear function of the temperatures. To compute it field by field would take one elastic solution for each field
//! and each region. But the elastic matrix is symmetric, so the other direction gives the same numbers: a unit load on the face of a frame, which
//! does the work of its motion, strains the device by `ε`. Then the motion for the temperature changes `θ` is the work of this state on the
//! thermal strain, `∫ tr σ(ε) α θ dV`. This takes six solutions per frame, for any number of fields and regions.

use std::collections::BTreeMap;

use nalgebra::{DMatrix, DVector, Matrix3, Vector3};
use rayon::prelude::*;
use thermo_fem::elastic::{ElasticLoads, Elastostatics, VectorValue};
use thermo_fem::element::quadrature::TET_4;
use thermo_fem::element::{ReferenceElement, Tet10, map_volume};
use thermo_fem::linsolve::SparseCholesky;
use thermo_fem::material::Elasticity;
use thermo_fem::mesh::Elements;
use thermo_vision_device::{Device, Material};

use super::Grade;
use super::forms::NOT_FOLDED;
use super::numbers::material;
use crate::meshed::view;
use crate::model::FaceMotion;
use crate::one_thread::on_one_thread;
use crate::{FemError, MeshedModel};

/// Step of a modulus for the derivative: as a part of Young's modulus, and of Poisson's ratio itself. The error of the derivative is about half of the step times the
/// second derivative, and rounding is a millionth of it.
const STEP: f64 = 1e-3;
/// Moduli whose elastic equations are in memory at the same time. Each needs about as much as the model of the whole mesh.
const AT_ONCE: usize = 3;

/// Motions of all frames per kelvin of each field and per expansion of each region, for given elastic moduli. Each matrix has six rows per
/// frame and one column per field.
pub(super) struct Motions {
    /// For the moduli of the device of the mesh, one per region.
    pub(super) regions: Vec<DMatrix<f64>>,
    /// Their change per unit of each modulus.
    pub(super) slopes: Vec<(Modulus, Vec<DMatrix<f64>>)>,
}

/// An uncertain elastic modulus.
#[derive(Clone)]
pub(super) struct Modulus {
    /// Id of the material.
    material: String,
    kind: Kind,
    /// Its value in the device of the mesh.
    at: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Young,
    Poisson,
}

impl Modulus {
    fn all(device: &Device, materials: &[&str]) -> Result<Vec<Self>, FemError> {
        let mut all = Vec::new();
        for id in materials {
            let material = material(device, id)?;
            for (kind, quantity) in [
                (Kind::Young, &material.elastic_modulus),
                (Kind::Poisson, &material.poisson_ratio),
            ] {
                if quantity
                    .as_ref()
                    .is_some_and(|quantity| quantity.range[0] < quantity.range[1])
                {
                    all.push(Self {
                        material: (*id).to_owned(),
                        kind,
                        at: kind.of(material),
                    });
                }
            }
        }
        Ok(all)
    }

    /// How far the modulus of another device is from that of the device of the mesh: for Young's modulus as a part of it.
    ///
    /// A line in the logarithm is the better one, because only the ratios of the moduli of a device matter and stresses grow with `E / (1 − ν)`. The rougher model has
    /// a line in the value itself. Both have the same derivative, so their difference has the size of what a line leaves out.
    fn change(&self, device: &Device, grade: Grade) -> Result<f64, FemError> {
        let now = self.kind.of(material(device, &self.material)?);
        Ok(match (self.kind, grade) {
            (Kind::Young, Grade::Best) => libm::log(now / self.at),
            (Kind::Young, Grade::Rough) => now / self.at - 1.0,
            (Kind::Poisson, Grade::Best) => {
                (self.at - 1.0) * libm::log((1.0 - now) / (1.0 - self.at))
            }
            (Kind::Poisson, Grade::Rough) => now - self.at,
        })
    }
}

impl Kind {
    fn of(self, material: &Material) -> f64 {
        let [young, poisson] = moduli(material);
        match self {
            Self::Young => young,
            Self::Poisson => poisson,
        }
    }
}

/// Young's modulus in Pa and Poisson's ratio.
fn moduli(material: &Material) -> [f64; 2] {
    let value = |quantity: &Option<thermo_vision_device::Quantity>| {
        let quantity = quantity.as_ref();
        quantity.expect("a material in the mesh is complete").value
    };
    [
        value(&material.elastic_modulus),
        value(&material.poisson_ratio),
    ]
}

impl Motions {
    /// Of a device for some fields, one per column.
    pub(super) fn new(
        model: &MeshedModel<'_>,
        materials: &[&str],
        fields: &DMatrix<f64>,
    ) -> Result<Self, FemError> {
        let device = model.meshed.device;
        let regions = on_one_thread(|| per_field(model, None, fields))?;
        let slope = |modulus: Modulus| -> Result<_, FemError> {
            let [young, poisson] = moduli(material(device, &modulus.material)?);
            // Towards zero, where a ratio is always possible.
            let (changed, step) = match modulus.kind {
                Kind::Young => ([young * (1.0 + STEP), poisson], STEP),
                Kind::Poisson => {
                    let step = -STEP.copysign(poisson);
                    ([young, poisson + step], step)
                }
            };
            let changed =
                on_one_thread(|| per_field(model, Some((&modulus.material, changed)), fields))?;
            let of_regions = changed.into_iter().zip(&regions);
            let slope = of_regions.map(|(there, here)| (there - here) / step);
            Ok((modulus, slope.collect()))
        };
        let mut slopes = Vec::new();
        let moduli = Modulus::all(device, materials)?;
        for some in moduli.chunks(AT_ONCE) {
            let found: Result<Vec<_>, _> = some.par_iter().cloned().map(slope).collect();
            slopes.extend(found?);
        }
        Ok(Self { regions, slopes })
    }

    /// The same for the first fields only.
    pub(super) fn first(&self, count: usize) -> Self {
        let cut = |all: &[DMatrix<f64>]| -> Vec<DMatrix<f64>> {
            let columns = all.iter().map(|one| one.columns(0, count).into_owned());
            columns.collect()
        };
        let slopes = self.slopes.iter();
        Self {
            regions: cut(&self.regions),
            slopes: slopes
                .map(|(modulus, slope)| (modulus.clone(), cut(slope)))
                .collect(),
        }
    }

    /// Motions per kelvin of each field, for a device with these expansions of its regions.
    pub(super) fn of(
        &self,
        device: &Device,
        expansions: &[f64],
        grade: Grade,
    ) -> Result<DMatrix<f64>, FemError> {
        let (rows, columns) = self.regions.first().map_or((0, 0), DMatrix::shape);
        let mut all = DMatrix::zeros(rows, columns);
        for (region, expansion) in self.regions.iter().zip(expansions) {
            all += region * *expansion;
        }
        for (modulus, slope) in &self.slopes {
            let change = modulus.change(device, grade)?;
            for (region, expansion) in slope.iter().zip(expansions) {
                all += region * (change * expansion);
            }
        }
        Ok(all)
    }
}

/// For each region, the motions per kelvin of each field and per unit of its expansion. One material may have other moduli.
fn per_field(
    model: &MeshedModel<'_>,
    changed: Option<(&str, [f64; 2])>,
    fields: &DMatrix<f64>,
) -> Result<Vec<DMatrix<f64>>, FemError> {
    let meshed = model.meshed;
    let mesh = &meshed.mesh;
    let mut bodies = meshed.elasticity()?;
    if let Some((id, [young, poisson])) = changed {
        for (region, solid) in &meshed.solids {
            if solid.material == id {
                let elasticity = Elasticity::isotropic(young, poisson);
                let elasticity = elasticity.map_err(|error| FemError::Material {
                    region: region.clone(),
                    error,
                })?;
                bodies.elasticities.insert(region.clone(), elasticity);
            }
        }
    }
    let elastic = Elastostatics::new(mesh, &bodies, &SparseCholesky)?;
    let Elements::Tet10(elements) = mesh.elements() else {
        return Err(FemError::LinearElements);
    };
    let count = meshed.frames.len();
    let mut of_faces = vec![DMatrix::<f64>::zeros(6 * count, fields.ncols()); meshed.solids.len()];
    let mut centres = Vec::with_capacity(count);
    let at_rest = vec![[0.0; 3]; mesh.nodes().len()];
    for (frame, (id, surface)) in meshed.frames.iter().enumerate() {
        let centre = Vector3::from(meshed.rigid_fit(id, surface, &at_rest)?.centroid);
        centres.push(centre);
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
        for row in 0..6 {
            // The fitted translation is the mean of the displacement `u`, the rotation the inverse of the inertia times the sum of `r × u`.
            let pull = |at: [f64; 3]| -> [f64; 3] {
                if row < 3 {
                    let about = inverse.column(row).into_owned();
                    about.cross(&(Vector3::from(at) - centre)).into()
                } else {
                    (Vector3::ith(row - 3, 1.0 / area)).into()
                }
            };
            let state = elastic.solve(&ElasticLoads {
                tractions: BTreeMap::from([(surface.clone(), VectorValue::Function(&pull))]),
                ..Default::default()
            })?;
            let stresses = elastic.stresses(&state, None)?;
            for (region, of_faces) in meshed.solids.keys().zip(&mut of_faces) {
                let mut work = DVector::zeros(mesh.nodes().len());
                let region = mesh.region(region).into_iter();
                for &element in region.flat_map(|region| region.elements()) {
                    let nodes = elements[element];
                    let corners = nodes.map(|node| mesh.nodes()[node]);
                    for (point, stress) in TET_4.points.iter().zip(&stresses[element]) {
                        let map = map_volume::<Tet10, 10>(&corners, point.xi).expect(NOT_FOLDED);
                        let trace = stress[0] + stress[1] + stress[2];
                        let work_here = trace * map.determinant * point.weight;
                        for (node, shape) in nodes.iter().zip(Tet10::values(point.xi)) {
                            work[*node] += work_here * shape;
                        }
                    }
                }
                of_faces.set_row(6 * frame + row, &fields.tr_mul(&work).transpose());
            }
        }
    }
    let to_frames = relative_to_datum(model, &centres);
    Ok(of_faces.iter().map(|faces| &to_frames * faces).collect())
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
        let motions = model.relative(&faces);
        DVector::from_iterator(
            size,
            motions.iter().flat_map(|motion| motion.iter().copied()),
        )
    });
    DMatrix::from_columns(&columns.collect::<Vec<_>>())
}
