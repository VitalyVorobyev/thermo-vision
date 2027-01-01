use crate::FemError;

/// Runs `compute` with one thread for the solvers.
///
/// Several threads add the same numbers in another order, so the last digits would depend on the number of processors. For a single device this
/// costs time: a compact part of 30 000 nodes or more would be up to twice as fast with several threads, one with thin walls hardly. Whoever has several
/// devices to compute can give a thread to each.
pub(crate) fn on_one_thread<T: Send>(
    compute: impl FnOnce() -> Result<T, FemError> + Send,
) -> Result<T, FemError> {
    let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build();
    let pool = pool.map_err(|error| FemError::NoThread {
        what: error.to_string(),
    })?;
    pool.install(compute)
}
