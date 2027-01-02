//! The matrices of heat conduction, one for each quantity of the device that multiplies it.
//!
//! The solver adds them up and gives only the sum. So they are integrated here again, with its elements and its points. A test compares the
//! sum with that of the solver, number by number.

use nalgebra::{DMatrix, DVector};
use thermo_fem::assembly::SymmetricMatrix;
use thermo_fem::element::quadrature::{TET_4, TET_14, TRI_7};
use thermo_fem::element::{ReferenceElement, Tet10, Tri6, map_surface, map_volume};
use thermo_fem::mesh::{Elements, Mesh};

use crate::{FemError, MeshedDevice, Place};

/// A quadratic form over some pieces of the mesh, each with `N` nodes.
pub(super) struct Form<const N: usize> {
    nodes: Vec<[usize; N]>,
    /// Symmetric.
    local: Vec<[[f64; N]; N]>,
}

/// All forms of a device in its mesh. The lists have the order of the device in the mesh.
pub(super) struct Forms {
    /// `∫ ∇φ·∇φ dV` of each region, to be multiplied with its conductivity.
    pub(super) conduction: Vec<Form<10>>,
    /// `∫ φ φ dV` of each region, to be multiplied with its heat capacity per volume.
    pub(super) capacity: Vec<Form<10>>,
    /// `∫ [φ] [φ] dA` of each joint with the jump `[φ]`, to be multiplied with its conductance per area.
    pub(super) joints: Vec<Form<12>>,
    /// `∫ φ φ dA` of each film.
    pub(super) films: Vec<Form<6>>,
    /// Heat into each node from one watt of each source.
    pub(super) sources: Vec<DVector<f64>>,
}

impl<const N: usize> Form<N> {
    fn new(
        mesh: &Mesh,
        nodes: Vec<[usize; N]>,
        integrate: impl Fn(&[[f64; 3]; N]) -> [[f64; N]; N],
    ) -> Self {
        let local = nodes
            .iter()
            .map(|nodes| integrate(&nodes.map(|node| mesh.nodes()[node])));
        Self {
            local: local.collect(),
            nodes,
        }
    }

    pub(super) fn groups(&self) -> impl Iterator<Item = &[usize]> {
        self.nodes.iter().map(|nodes| &nodes[..])
    }

    /// Adds `factor` times this form to a matrix whose pattern has its [`Self::groups`].
    pub(super) fn add_to(&self, matrix: &mut SymmetricMatrix, factor: f64) {
        let local = |piece: usize| {
            let scaled = self.local[piece].map(|row| row.map(|value| factor * value));
            Ok::<_, std::convert::Infallible>(scaled)
        };
        match matrix.add(&self.nodes, local) {
            Ok(()) => {}
            Err(never) => match never {},
        }
    }

    /// The form between each two of some fields, whose columns belong to nodes.
    pub(super) fn between(&self, fields: &DMatrix<f64>) -> DMatrix<f64> {
        let count = fields.nrows();
        let mut form = DMatrix::zeros(count, count);
        let (mut here, mut product) = (DMatrix::zeros(count, N), DMatrix::zeros(count, N));
        for (nodes, local) in self.nodes.iter().zip(&self.local) {
            product.fill(0.0);
            for (a, (&node, row)) in nodes.iter().zip(local).enumerate() {
                here.set_column(a, &fields.column(node));
                let mut product = product.column_mut(a);
                for (&from, value) in nodes.iter().zip(row) {
                    product.axpy(*value, &fields.column(from), 1.0);
                }
            }
            form.gemm(1.0, &here, &product.transpose(), 1.0);
        }
        form
    }

    /// The form between each node and a field that is 1 everywhere, for a mesh with so many `nodes`.
    pub(super) fn with_one(&self, nodes: usize) -> DVector<f64> {
        let mut sums = DVector::zeros(nodes);
        for (nodes, local) in self.nodes.iter().zip(&self.local) {
            for (&node, row) in nodes.iter().zip(local) {
                sums[node] += row.iter().sum::<f64>();
            }
        }
        sums
    }
}

impl Forms {
    pub(super) fn new(meshed: &MeshedDevice<'_>) -> Result<Self, FemError> {
        let mesh = &meshed.mesh;
        let Elements::Tet10(elements) = mesh.elements() else {
            return Err(FemError::LinearElements);
        };
        let of_region = |name: &str| -> Vec<[usize; 10]> {
            let region = mesh.region(name).into_iter();
            region
                .flat_map(|region| region.elements())
                .map(|&element| elements[element])
                .collect()
        };
        let film = |name: &str| Form::new(mesh, faces(mesh, name), film);
        let regions = || meshed.solids.keys();
        let count = mesh.nodes().len();
        let sources = meshed.sources.iter().map(|source| {
            let heat = match &source.place {
                Place::Region { name } => {
                    Form::new(mesh, of_region(name), capacity).with_one(count)
                }
                Place::Surface { name } => film(name).with_one(count),
            };
            heat / source.size
        });
        Ok(Self {
            conduction: regions()
                .map(|name| Form::new(mesh, of_region(name), conduction))
                .collect(),
            capacity: regions()
                .map(|name| Form::new(mesh, of_region(name), capacity))
                .collect(),
            joints: meshed
                .joints
                .iter()
                .map(|place| Form::new(mesh, both_sides(mesh, &place.surface), joint))
                .collect(),
            films: meshed
                .films
                .iter()
                .map(|place| film(&place.surface))
                .collect(),
            sources: sources.collect(),
        })
    }

    /// The nodes of all pieces that make the matrix of heat conduction.
    pub(super) fn groups(&self) -> impl Iterator<Item = &[usize]> {
        let volumes = self.conduction.iter().flat_map(Form::groups);
        volumes.chain(self.joints.iter().flat_map(Form::groups))
    }
}

fn faces(mesh: &Mesh, name: &str) -> Vec<[usize; 6]> {
    let facets = mesh.surface(name).into_iter();
    facets
        .flat_map(|surface| surface.facets())
        .map(|facet| six(mesh.face_nodes(facet.face)))
        .collect()
}

/// The nodes of each face of a joint on its first side, then those of the other side at the same places.
pub(super) fn both_sides(mesh: &Mesh, name: &str) -> Vec<[usize; 12]> {
    let tag = |node: usize| mesh.node_tags()[node];
    let facets = mesh.surface(name).into_iter();
    facets
        .flat_map(|surface| surface.facets())
        .filter_map(|facet| {
            let first = six(mesh.face_nodes(facet.face));
            let other = six(mesh.face_nodes(facet.opposite?));
            Some(std::array::from_fn(|i| match i.checked_sub(6) {
                None => first[i],
                // Nodes of a divided mesh keep the tag that they shared.
                Some(i) => other
                    .into_iter()
                    .find(|&node| tag(node) == tag(first[i]))
                    .unwrap_or(first[i]),
            }))
        })
        .collect()
}

/// A mesh with quadratic elements has six nodes on each face.
fn six(nodes: impl Iterator<Item = usize>) -> [usize; 6] {
    let mut all = [0; 6];
    all.iter_mut()
        .zip(nodes)
        .for_each(|(slot, node)| *slot = node);
    all
}

pub(super) const NOT_FOLDED: &str = "a mesh has no folded element";

fn conduction(corners: &[[f64; 3]; 10]) -> [[f64; 10]; 10] {
    let mut form = [[0.0; 10]; 10];
    for point in TET_4.points {
        let map = map_volume::<Tet10, 10>(corners, point.xi).expect(NOT_FOLDED);
        let volume = map.determinant * point.weight;
        for (row, a) in form.iter_mut().zip(map.gradients) {
            for (value, b) in row.iter_mut().zip(map.gradients) {
                *value += volume * (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]);
            }
        }
    }
    form
}

fn capacity(corners: &[[f64; 3]; 10]) -> [[f64; 10]; 10] {
    let mut form = [[0.0; 10]; 10];
    for point in TET_14.points {
        let map = map_volume::<Tet10, 10>(corners, point.xi).expect(NOT_FOLDED);
        add_squares(
            &mut form,
            map.determinant * point.weight,
            Tet10::values(point.xi),
        );
    }
    form
}

fn film(corners: &[[f64; 3]; 6]) -> [[f64; 6]; 6] {
    let mut form = [[0.0; 6]; 6];
    for point in TRI_7.points {
        let [x, y, z] = map_surface::<Tri6, 6>(corners, point.xi).area_vector;
        let area = (x * x + y * y + z * z).sqrt() * point.weight;
        add_squares(&mut form, area, Tri6::values(point.xi));
    }
    form
}

/// The film between both sides: their difference counts.
fn joint(corners: &[[f64; 3]; 12]) -> [[f64; 12]; 12] {
    let one = film(&std::array::from_fn(|i| corners[i]));
    std::array::from_fn(|a| {
        std::array::from_fn(|b| {
            let value = one[a % 6][b % 6];
            if (a < 6) == (b < 6) { value } else { -value }
        })
    })
}

fn add_squares<const N: usize>(form: &mut [[f64; N]; N], measure: f64, shapes: [f64; N]) {
    for (row, a) in form.iter_mut().zip(shapes) {
        for (value, b) in row.iter_mut().zip(shapes) {
            *value += measure * (a * b);
        }
    }
}
