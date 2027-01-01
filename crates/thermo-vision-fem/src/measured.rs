use std::sync::atomic::{AtomicUsize, Ordering};

use thermo_fem::assembly::SymmetricMatrix;
use thermo_fem::linsolve::{Analysis, LinearSolver, SolveError, SparseCholesky, Structure};

/// The direct solver, which remembers how large its factorization is.
#[derive(Default)]
pub(crate) struct MeasuredCholesky {
    bytes: AtomicUsize,
}

impl MeasuredCholesky {
    /// Memory in bytes of the factorization of the last problem.
    pub(crate) fn bytes(&self) -> usize {
        self.bytes.load(Ordering::Relaxed)
    }
}

impl LinearSolver for MeasuredCholesky {
    fn analyse(
        &self,
        matrix: &SymmetricMatrix,
        structure: &Structure<'_>,
    ) -> Result<Box<dyn Analysis>, SolveError> {
        let analysis = SparseCholesky.analyse(matrix, structure)?;
        self.bytes.store(analysis.factor_bytes(), Ordering::Relaxed);
        Ok(analysis)
    }
}
