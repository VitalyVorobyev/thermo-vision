use nalgebra::{DMatrix, DVector, Point3, Vector3};
use thermo_vision_optics::CameraDrift;

use crate::StudyError;
use crate::stereo::{PairDrift, StereoPair};

/// The numbers of a [`PairDrift`] that move a point.
const NUMBERS: usize = 22;

/// The mean square of the error over some points, to first order in the drift.
///
/// The errors of all points along one axis are `J · d`, with the drift `d` of the pair. A triangle `R` with `RᵀR = JᵀJ` gives the same sum of
/// squares from at most 22 rows, whatever the number of points is. Unlike with `JᵀJ` itself, rounding cannot make it negative.
pub(crate) struct MeanSquare<'a> {
    pair: &'a StereoPair<'a, 'a>,
    /// For x, y and z.
    triangles: [DMatrix<f64>; 3],
}

impl<'a> MeanSquare<'a> {
    /// For at least one point.
    pub(crate) fn new(
        pair: &'a StereoPair<'a, 'a>,
        points: &[Point3<f64>],
    ) -> Result<Self, StudyError> {
        let of_unit = |number: usize| {
            let mut numbers = [0.0; NUMBERS];
            numbers[number] = 1.0;
            pair.derivative(&from_numbers(&numbers), points)
        };
        let columns: Vec<_> = (0..NUMBERS).map(of_unit).collect::<Result<_, _>>()?;
        let weight = 1.0 / (points.len() as f64).sqrt();
        let triangles = [0, 1, 2].map(|axis| {
            DMatrix::from_fn(points.len(), NUMBERS, |point, number| {
                columns[number][point].position[axis] * weight
            })
            .qr()
            .r()
        });
        Ok(Self { pair, triangles })
    }

    /// Along x, y and z, when the cameras have `drifted` and the calibration is that for the drift `assumed`.
    pub(crate) fn of(
        &self,
        drifted: &[CameraDrift],
        assumed: Option<&[CameraDrift]>,
    ) -> Result<Vector3<f64>, StudyError> {
        let mut drift = self.numbers(drifted)?;
        if let Some(assumed) = assumed {
            drift -= self.numbers(assumed)?;
        }
        let along = |axis: usize| (&self.triangles[axis] * &drift).norm_squared();
        Ok(Vector3::new(along(0), along(1), along(2)))
    }

    /// All that counts of a drift of the cameras. They are linear in it.
    pub(crate) fn numbers(&self, drifts: &[CameraDrift]) -> Result<DVector<f64>, StudyError> {
        Ok(to_numbers(&self.pair.of_the_pair(drifts)?))
    }
}

/// For each camera its motion, then focal length, principal point and tilt.
fn to_numbers(drift: &PairDrift) -> DVector<f64> {
    let cameras = drift.motions.iter().zip(&drift.drifts);
    let numbers = cameras.flat_map(|(motion, drift)| {
        let image = [
            drift.focal_length,
            drift.principal_point.x,
            drift.principal_point.y,
            drift.tilt.x,
            drift.tilt.y,
        ];
        motion.iter().copied().chain(image)
    });
    DVector::from_iterator(NUMBERS, numbers)
}

fn from_numbers(numbers: &[f64; NUMBERS]) -> PairDrift {
    let [first, second] = [0, 1].map(|camera| {
        let numbers = &numbers[camera * NUMBERS / 2..][..NUMBERS / 2];
        let mut drift = CameraDrift::default();
        drift.motion.copy_from_slice(&numbers[..6]);
        drift.focal_length = numbers[6];
        drift.principal_point.copy_from_slice(&numbers[7..9]);
        drift.tilt.copy_from_slice(&numbers[9..]);
        drift
    });
    PairDrift {
        motions: [first.motion, second.motion],
        drifts: [first, second],
    }
}
