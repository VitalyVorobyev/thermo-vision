//! What the mesh has to say about some fields: everything in the equations that does not depend on the values of a device.

use nalgebra::{DMatrix, DVector};

use super::forms::{Form, Forms};
use super::motion::Motions;
use super::numbers::Numbers;
use crate::meshed::NodeIn;
use crate::{FemError, MeshedModel};

/// The matrices between each two of some fields. The first field is 1 everywhere.
pub(super) struct Matrices {
    /// For each region, per conductivity.
    pub(super) conduction: Vec<DMatrix<f64>>,
    /// For each region, per heat capacity of a volume.
    pub(super) capacity: Vec<DMatrix<f64>>,
    /// For each joint, per conductance of an area.
    pub(super) joints: Vec<DMatrix<f64>>,
    pub(super) films: Vec<OnFilm>,
    /// Heat into each field from one watt of each source, one column per source.
    pub(super) sources: DMatrix<f64>,
    pub(super) nodes: Vec<NodeOf>,
    pub(super) motions: Motions,
}

/// No heat flows in a field that is the same everywhere. In a good conductor, what rounding leaves of it would be more than what the films take.
fn without_first(mut flows: DMatrix<f64>) -> DMatrix<f64> {
    flows.row_mut(0).fill(0.0);
    flows.column_mut(0).fill(0.0);
    flows
}

/// The integrals over the surface of a film.
pub(super) struct OnFilm {
    pub(super) products: DMatrix<f64>,
    /// Integral of each field. The first is the area.
    pub(super) sums: DVector<f64>,
}

/// Where the temperature of a node comes from.
pub(super) enum NodeOf {
    /// Its value for each field.
    Fields(DVector<f64>),
    /// The air of a cavity, by its position.
    Air(usize),
}

impl Matrices {
    /// For fields that are the columns of a matrix, with one row per node of the mesh. `devices` are those whose elastic states are solved, that of the mesh first.
    pub(super) fn new(
        model: &MeshedModel<'_>,
        forms: &Forms,
        devices: &[Numbers<'_>],
        fields: &DMatrix<f64>,
    ) -> Result<Self, FemError> {
        let by_node = fields.transpose();
        let flow = |form: &Form<10>| without_first(form.between(&by_node));
        let flow_across = |form: &Form<12>| without_first(form.between(&by_node));
        let sources: Vec<DVector<f64>> = forms.sources.iter().map(|heat| &by_node * heat).collect();
        let sources = if sources.is_empty() {
            DMatrix::zeros(fields.ncols(), 0)
        } else {
            DMatrix::from_columns(&sources)
        };
        let films = forms.films.iter().map(|form| {
            let products = form.between(&by_node);
            OnFilm {
                sums: products.column(0).into_owned(),
                products,
            }
        });
        let nodes = model.meshed.nodes.iter().map(|(_, node)| match node {
            NodeIn::Mesh(mean) => {
                let values = fields.column_iter().map(|field| mean.of(field.as_slice()));
                NodeOf::Fields(DVector::from_iterator(fields.ncols(), values))
            }
            NodeIn::Air(cavity) => NodeOf::Air(*cavity),
        });
        Ok(Self {
            conduction: forms.conduction.iter().map(flow).collect(),
            capacity: forms.capacity.iter().map(|f| f.between(&by_node)).collect(),
            joints: forms.joints.iter().map(flow_across).collect(),
            films: films.collect(),
            sources,
            nodes: nodes.collect(),
            motions: Motions::new(model, devices, fields)?,
        })
    }

    /// Number of fields.
    pub(super) fn count(&self) -> usize {
        self.sources.nrows()
    }

    /// The same for the first fields only, and for the elastic states of half of the devices.
    pub(super) fn first(&self, count: usize) -> Self {
        let cut = |matrix: &DMatrix<f64>| matrix.view((0, 0), (count, count)).into_owned();
        let all = |matrices: &[DMatrix<f64>]| matrices.iter().map(cut).collect();
        let films = self.films.iter().map(|film| OnFilm {
            products: cut(&film.products),
            sums: film.sums.rows(0, count).into_owned(),
        });
        let nodes = self.nodes.iter().map(|node| match node {
            NodeOf::Fields(values) => NodeOf::Fields(values.rows(0, count).into_owned()),
            NodeOf::Air(cavity) => NodeOf::Air(*cavity),
        });
        Self {
            conduction: all(&self.conduction),
            capacity: all(&self.capacity),
            joints: all(&self.joints),
            films: films.collect(),
            sources: self.sources.rows(0, count).into_owned(),
            nodes: nodes.collect(),
            motions: self.motions.first(count),
        }
    }
}
