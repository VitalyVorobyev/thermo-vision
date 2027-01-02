use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

/// Computes something for each item, up to `at_once` of them at the same time, and returns the results in the order of the items.
pub(crate) fn for_each<T: Sync, R: Send>(
    items: &[T],
    at_once: NonZeroUsize,
    compute: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let work = || {
        // Also if `compute` panics: the others need not go on.
        let _end = AtEnd(|| {
            next.fetch_max(items.len(), Ordering::Relaxed);
        });
        let mut found = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(index) else {
                return found;
            };
            found.push((index, compute(item)));
        }
    };
    let others = at_once.get().min(items.len()).saturating_sub(1);
    let mut results = thread::scope(|scope| {
        // If the system gives fewer threads, or none, this takes longer.
        let workers =
            (0..others).map_while(|_| thread::Builder::new().spawn_scoped(scope, work).ok());
        let workers: Vec<_> = workers.collect();
        let mut results = work();
        for worker in workers {
            match worker.join() {
                Ok(found) => results.extend(found),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        results
    });
    results.sort_unstable_by_key(|(index, _)| *index);
    results.into_iter().map(|(_, result)| result).collect()
}

/// Runs a function when it goes out of scope.
struct AtEnd<F: Fn()>(F);

impl<F: Fn()> Drop for AtEnd<F> {
    fn drop(&mut self) {
        (self.0)();
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_order_is_that_of_the_items() {
        let items: Vec<u64> = (0..40).collect();
        for at_once in [1, 3, 100] {
            let at_once = NonZeroUsize::new(at_once).unwrap();
            // The first ones take longest.
            let slow = |item: &u64| {
                thread::sleep(Duration::from_micros(50 * (40 - item)));
                item * item
            };
            let squares = for_each(&items, at_once, slow);
            let expected: Vec<u64> = items.iter().map(|item| item * item).collect();
            assert_eq!(squares, expected);
        }
        let none: Vec<u64> = for_each(&[], NonZeroUsize::MIN, |item: &u64| *item);
        assert!(none.is_empty());
    }

    #[test]
    fn a_panic_ends_all_and_is_passed_on() {
        for at_once in [1, 4] {
            let computed = AtomicUsize::new(0);
            let items: Vec<usize> = (0..1000).collect();
            let compute = |item: &usize| {
                assert!(*item != 0, "the first one fails");
                thread::sleep(Duration::from_millis(20));
                computed.fetch_add(1, Ordering::Relaxed)
            };
            let at_once = NonZeroUsize::new(at_once).unwrap();
            let all = || for_each(&items, at_once, compute);
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(all));
            let panic = result.unwrap_err();
            assert_eq!(panic.downcast_ref(), Some(&"the first one fails"));
            assert!(computed.load(Ordering::Relaxed) < 500);
        }
    }
}
