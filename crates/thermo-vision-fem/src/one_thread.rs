use std::thread;

use crate::FemError;

/// Runs `compute` with one thread for the solvers.
///
/// Several threads add the same numbers in another order, so the last digits would depend on the number of processors. For a single device this
/// costs time: a compact part of 30 000 nodes or more would be up to twice as fast with several threads, one with thin walls hardly. Whoever has several
/// devices to compute can give a thread to each.
///
/// The caller sleeps until the end. It must not wait inside `rayon`: a thread of a pool that waits for another pool begins the next task of its own one, which
/// may be another device. Then all devices would be in memory at the same time, with about a gigabyte each.
pub(crate) fn on_one_thread<T: Send>(
    compute: impl FnOnce() -> Result<T, FemError> + Send,
) -> Result<T, FemError> {
    let no_thread = |what: String| FemError::NoThread { what };
    let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build();
    let pool = pool.map_err(|error| no_thread(error.to_string()))?;
    thread::scope(|scope| {
        let caller = thread::Builder::new().spawn_scoped(scope, || pool.install(compute));
        let caller = caller.map_err(|error| no_thread(error.to_string()))?;
        caller
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use rayon::prelude::*;

    use super::*;

    /// Each thread of a pool has one computation in memory, however many wait.
    #[test]
    fn one_computation_for_each_thread() {
        let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let pool = rayon::ThreadPoolBuilder::new().num_threads(2).build();
        let compute = || {
            most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            thread::sleep(Duration::from_millis(5));
            now.fetch_sub(1, Ordering::SeqCst);
            Ok(rayon::current_num_threads())
        };
        let threads: Vec<usize> = pool.unwrap().install(|| {
            let tasks = (0..32).into_par_iter();
            tasks.map(|_| on_one_thread(compute).unwrap()).collect()
        });
        assert_eq!(threads, [1; 32]);
        assert!(
            most.load(Ordering::SeqCst) <= 2,
            "{most:?} at the same time"
        );
    }
}
