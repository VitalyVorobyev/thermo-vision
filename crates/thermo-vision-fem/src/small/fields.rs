//! The temperature fields that a small model is made of.
//!
//! Heat enters a device at its sources and at its films, and spreads from there. With constant coefficients, a change of the temperatures with
//! the time constant `1/s` solves `(K + H + s C) x = b`, where `b` is the heat of one source or of one film. So these solutions for some `s`
//! and for some devices with other values have the shapes that a real field is made of. Their main components are the fields.

use nalgebra::{DMatrix, DVector, DVectorView};
use rayon::prelude::*;
use thermo_fem::assembly::SymmetricMatrix;
use thermo_fem::linsolve::{Analysis, LinearSolver, SparseCholesky, Structure, Unknown};
use thermo_fem::thermal::{STEFAN_BOLTZMANN, ThermalError};
use thermo_vision_device::Device;
use thermo_vision_graph::Loads;

use super::forms::Forms;
use super::numbers::{Numbers, Places};
use crate::one_thread::on_one_thread;
use crate::{FemError, MeshedDevice};

/// Rates of change in 1/s: settled, and time constants from an hour to some seconds.
const RATES: [f64; 6] = [
    0.0,
    1.0 / 3000.0,
    1.0 / 600.0,
    1.0 / 120.0,
    1.0 / 25.0,
    1.0 / 5.0,
];
/// Difference in kelvin between a surface and its air for a typical coefficient of natural convection.
const TYPICAL_DIFFERENCE: f64 = 10.0;
/// The least power of a source in watts that its fields are counted with, next to those of the others.
const LEAST_POWER: f64 = 0.5;
/// Time in seconds that weighs heat capacity against conduction in the size of a field. With the capacity alone, the fields of thin parts would
/// come last, which hold hardly any heat but conduct all of it.
const WEIGHT_TIME: f64 = 600.0;
/// Fields whose square is smaller than this part of the largest one are rounding.
const ROUNDING: f64 = 1e-12;
/// The same for what is left of the solutions while they are made orthogonal. Hundreds of them add up, so it is smaller.
const LEFT: f64 = 1e-15;
/// Stands in for the heat capacity of a material without one, in J/(m³ K), about that of aluminium. A settled state does not depend on it.
pub(super) const STAND_IN: f64 = 2.4e6;

/// Changes of the temperatures at each node of the mesh, one column per solution.
pub(super) fn solutions(
    meshed: &MeshedDevice<'_>,
    forms: &Forms,
    places: &Places,
    devices: &[&Device],
) -> Result<DMatrix<f64>, FemError> {
    let nodes = meshed.mesh.nodes();
    let empty = SymmetricMatrix::with_pattern(nodes.len(), forms.groups());
    let unknowns: Vec<Unknown> = (0..nodes.len())
        .map(|entity| Unknown {
            entity,
            component: 0,
        })
        .collect();
    let structure = Structure::new(&unknowns, nodes);
    let analysis = on_one_thread(|| {
        let analysis = SparseCholesky.analyse(&empty, &structure);
        analysis.map_err(|error| ThermalError::from(error).into())
    })?;
    let numbers: Result<Vec<_>, _> = devices
        .iter()
        .map(|device| Numbers::new(places, device))
        .collect();
    let cases: Vec<(Numbers<'_>, Loads)> = numbers?
        .into_iter()
        .zip(devices.iter().map(|device| Loads::reference(device)))
        .collect();
    let runs: Vec<_> = cases
        .iter()
        .flat_map(|case| RATES.iter().map(move |&rate| (case, rate)))
        .collect();
    let found: Result<Vec<_>, FemError> = runs
        .par_iter()
        .map(|((numbers, loads), rate)| {
            on_one_thread(|| solve(forms, &empty, analysis.as_ref(), numbers, loads, *rate))
        })
        .collect();
    let columns = found?.concat();
    Ok(DMatrix::from_vec(
        nodes.len(),
        columns.len() / nodes.len(),
        columns,
    ))
}

/// The solutions for each source and each film of a device, one after the other.
fn solve(
    forms: &Forms,
    empty: &SymmetricMatrix,
    analysis: &dyn Analysis,
    numbers: &Numbers<'_>,
    loads: &Loads,
    rate: f64,
) -> Result<Vec<f64>, FemError> {
    let mut matrix = empty.clone();
    add_conduction(&mut matrix, forms, numbers);
    add_capacity(&mut matrix, forms, numbers, rate);
    let room = loads.ambient_temperature;
    let mut heats = Vec::new();
    for (heat, power) in forms.sources.iter().zip(&loads.source_powers) {
        heats.push(heat * power.max(LEAST_POWER));
    }
    for (form, film) in forms.films.iter().zip(&numbers.films) {
        let convection = film.state_at(TYPICAL_DIFFERENCE, room).coefficient;
        let radiation = 4.0 * film.emissivity * STEFAN_BOLTZMANN * room.powi(3);
        form.add_to(&mut matrix, convection + radiation);
        heats.push(form.with_one(empty.size()) * ((convection + radiation) * TYPICAL_DIFFERENCE));
    }
    let factors = analysis.factorize(matrix).map_err(ThermalError::from)?;
    let mut all = Vec::with_capacity(heats.len() * empty.size());
    for heat in &heats {
        let solution = factors.solve(heat.as_slice()).map_err(ThermalError::from)?;
        all.extend(solution.values);
    }
    Ok(all)
}

pub(super) fn add_conduction(matrix: &mut SymmetricMatrix, forms: &Forms, numbers: &Numbers<'_>) {
    for (form, conductivity) in forms.conduction.iter().zip(&numbers.conductivities) {
        form.add_to(matrix, *conductivity);
    }
    for (form, conductance) in forms.joints.iter().zip(&numbers.joints) {
        form.add_to(matrix, *conductance);
    }
}

fn add_capacity(matrix: &mut SymmetricMatrix, forms: &Forms, numbers: &Numbers<'_>, rate: f64) {
    if rate > 0.0 {
        for (form, capacity) in forms.capacity.iter().zip(&numbers.capacities) {
            form.add_to(matrix, rate * capacity.unwrap_or(STAND_IN));
        }
    }
}

/// At most `most` fields, one per column, the most important ones first. The first is 1 everywhere, so a device of one temperature is exact.
pub(super) fn main_components(
    forms: &Forms,
    numbers: &Numbers<'_>,
    mut solutions: DMatrix<f64>,
    most: usize,
) -> Result<DMatrix<f64>, FemError> {
    let nodes = solutions.nrows();
    let mut weights = SymmetricMatrix::with_pattern(nodes, forms.groups());
    add_capacity(&mut weights, forms, numbers, 1.0 / WEIGHT_TIME);
    let one = DVector::from_element(nodes, 1.0);
    // Conduction does not see a constant.
    let of_one = DVector::from_vec(weights.multiply(one.as_slice()));
    let total = of_one.sum();
    for mut column in solutions.column_iter_mut() {
        let mean = column.dot(&of_one) / total;
        column.add_scalar_mut(-mean);
    }
    add_conduction(&mut weights, forms, numbers);

    let (directions, shares) = orthogonal(&weights, total, &solutions);
    let squares = (&shares * shares.transpose()).symmetric_eigen();
    let mut order: Vec<usize> = (0..squares.eigenvalues.len()).collect();
    order.sort_by(|&a, &b| squares.eigenvalues[b].total_cmp(&squares.eigenvalues[a]));
    let largest = order.first().map_or(0.0, |&at| squares.eigenvalues[at]);
    let kept = order
        .iter()
        .take_while(|&&at| squares.eigenvalues[at] > ROUNDING * largest);
    let mut fields = vec![one];
    fields.extend(
        kept.take(most - 1)
            .map(|&at| &directions * squares.eigenvectors.column(at)),
    );
    Ok(DMatrix::from_columns(&fields))
}

/// Directions at right angles to each other, with the length 1, and the share of each solution in each of them. The square of the length is the
/// product with the `weights`, divided by `total`.
///
/// This is the way of Gram and Schmidt. The solution of which most is left gives the next direction, until hardly anything is left of any.
fn orthogonal(
    weights: &SymmetricMatrix,
    total: f64,
    solutions: &DMatrix<f64>,
) -> (DMatrix<f64>, DMatrix<f64>) {
    let nodes = solutions.nrows();
    let weighted =
        |field: &DVector<f64>| DVector::from_vec(weights.multiply(field.as_slice())) / total;
    // Each thread has whole columns, so their number changes no digit.
    let columns = || solutions.as_slice().par_chunks(nodes);
    let mut squares: Vec<f64> = columns()
        .map(|column| {
            let column = DVector::from_column_slice(column);
            column.dot(&weighted(&column))
        })
        .collect();
    let (mut directions, mut weighted_ones) = (Vec::<DVector<f64>>::new(), Vec::new());
    let mut shares: Vec<DVector<f64>> = Vec::new();
    let largest = squares.iter().copied().fold(0.0, f64::max);
    while directions.len() < solutions.ncols().min(nodes) {
        let mut next = 0;
        for (at, square) in squares.iter().enumerate() {
            if *square > squares[next] {
                next = at;
            }
        }
        if squares[next] <= LEFT * largest {
            break;
        }
        let mut direction = solutions.column(next).into_owned();
        for (other, share) in directions.iter().zip(&shares) {
            direction.axpy(-share[next], other, 1.0);
        }
        // Once more, because rounding has left something of the others.
        for (other, weighted) in directions.iter().zip(&weighted_ones) {
            let share = direction.dot(weighted);
            direction.axpy(-share, other, 1.0);
        }
        let mut product = weighted(&direction);
        let square = direction.dot(&product);
        if square <= LEFT * largest {
            // What seemed to be left was rounding.
            squares[next] = 0.0;
            continue;
        }
        let length = square.sqrt();
        direction /= length;
        product /= length;
        let share: Vec<f64> = columns()
            .map(|column| DVectorView::from_slice(column, nodes).dot(&product))
            .collect();
        let mut share = DVector::from_vec(share);
        // The others are at right angles to the direction only up to rounding, so a part of this share is theirs.
        for (other, of_other) in directions.iter().zip(&shares) {
            share.axpy(-other.dot(&product), of_other, 1.0);
        }
        for (square, share) in squares.iter_mut().zip(&share) {
            *square -= share * share;
        }
        directions.push(direction);
        weighted_ones.push(product);
        shares.push(share);
    }
    if directions.is_empty() {
        return (DMatrix::zeros(nodes, 0), DMatrix::zeros(0, 0));
    }
    let shares = DMatrix::from_columns(&shares).transpose();
    (DMatrix::from_columns(&directions), shares)
}
