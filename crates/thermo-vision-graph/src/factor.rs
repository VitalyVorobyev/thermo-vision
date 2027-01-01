//! Solution of the equations of a network.

use nalgebra::{DMatrix, DVector};

/// The factors `L U` of a matrix, without exchanges of rows. `L` has ones on its diagonal.
///
/// The matrix of a network needs no exchanges. What leaves a node arrives in another one or in the surroundings, so in each
/// column the diagonal is at least the sum of the other numbers, which are negative. The factors keep this property and do not grow.
#[derive(Debug, Clone)]
pub(crate) struct Factor {
    lu: DMatrix<f64>,
}

impl Factor {
    /// Factorises a square matrix. Of a pivot below `least` times its diagonal, or one that is not a number, the position is returned.
    pub(crate) fn new(mut matrix: DMatrix<f64>, least: f64) -> Result<Self, usize> {
        let size = matrix.nrows();
        let diagonal = matrix.diagonal();
        for step in 0..size {
            let pivot = matrix[(step, step)];
            // False for NaN.
            let is_good = pivot > 0.0 && pivot >= least * diagonal[step];
            if !is_good {
                return Err(step);
            }
            for row in step + 1..size {
                matrix[(row, step)] /= pivot;
            }
            for column in step + 1..size {
                let above = matrix[(step, column)];
                for row in step + 1..size {
                    matrix[(row, column)] -= matrix[(row, step)] * above;
                }
            }
        }
        Ok(Self { lu: matrix })
    }

    /// The `x` with `matrix × x = right`.
    pub(crate) fn solve(&self, right: &DVector<f64>) -> DVector<f64> {
        let mut x = right.clone();
        self.solve_in_place(x.as_mut_slice());
        x
    }

    /// The same for every column of `right`.
    pub(crate) fn solve_columns(&self, right: &DMatrix<f64>) -> DMatrix<f64> {
        let mut x = right.clone();
        for column in x.as_mut_slice().chunks_mut(self.lu.nrows()) {
            self.solve_in_place(column);
        }
        x
    }

    fn solve_in_place(&self, x: &mut [f64]) {
        let size = self.lu.nrows();
        for step in 0..size {
            for row in step + 1..size {
                x[row] -= self.lu[(row, step)] * x[step];
            }
        }
        for step in (0..size).rev() {
            x[step] /= self.lu[(step, step)];
            for row in 0..step {
                x[row] -= self.lu[(row, step)] * x[step];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Evidence A: a matrix that is not symmetric, with its solution by hand.
    #[test]
    fn a_matrix_that_is_not_symmetric() {
        let matrix =
            DMatrix::from_row_slice(3, 3, &[4.0, -1.0, 0.0, -2.0, 5.0, -3.0, -1.0, -2.0, 6.0]);
        let x = DVector::from_vec(vec![1.0, 2.0, 3.0]);
        let right = DVector::from_vec(vec![2.0, -1.0, 13.0]);
        let factor = Factor::new(matrix, 1e-7).unwrap();
        assert!((factor.solve(&right) - &x).amax() < 1e-15);
        let both = DMatrix::from_columns(&[right.clone(), 2.0 * right]);
        let found = factor.solve_columns(&both);
        assert!((found.column(1) - 2.0 * x).amax() < 1e-15);
    }

    /// Two nodes that only see each other leave nothing for the second pivot.
    #[test]
    fn a_lost_pivot_has_a_position() {
        let pair = |way_out: f64| DMatrix::from_row_slice(2, 2, &[1.0, -1.0, -1.0, 1.0 + way_out]);
        for way_out in [0.0, 1e-9, f64::NAN] {
            assert_eq!(Factor::new(pair(way_out), 1e-7).err(), Some(1));
        }
        assert!(Factor::new(pair(1e-6), 1e-7).is_ok());
    }
}
