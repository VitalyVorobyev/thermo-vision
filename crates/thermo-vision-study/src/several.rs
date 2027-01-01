use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

/// Computes something for each item, up to `at_once` of them at the same time, and returns the results in the order of the items.
///
/// After a result for which `is_last` holds, nothing new is started. All items before it have a result, and those after it are left out, so
/// neither the order nor the number of threads shows in what is returned.
pub(crate) fn for_each<T: Sync, R: Send>(
    items: &[T],
    at_once: NonZeroUsize,
    compute: impl Fn(&T) -> R + Sync,
    is_last: impl Fn(&R) -> bool + Sync,
) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut found = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(index) else {
                return found;
            };
            let result = compute(item);
            if is_last(&result) {
                next.fetch_max(items.len(), Ordering::Relaxed);
            }
            found.push((index, result));
        }
    };
    let threads = at_once.get().min(items.len());
    let mut results = if threads <= 1 {
        work()
    } else {
        thread::scope(|scope| {
            let workers: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
            let results = workers.into_iter().map(|worker| match worker.join() {
                Ok(found) => found,
                Err(panic) => std::panic::resume_unwind(panic),
            });
            results.flatten().collect()
        })
    };
    results.sort_unstable_by_key(|(index, _)| *index);
    let end = results.iter().position(|(_, result)| is_last(result));
    results.truncate(end.map_or(results.len(), |end| end + 1));
    results.into_iter().map(|(_, result)| result).collect()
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
            let squares = for_each(&items, at_once, slow, |_| false);
            let expected: Vec<u64> = items.iter().map(|item| item * item).collect();
            assert_eq!(squares, expected);
            // Three items are the last one. The first of them counts, although the others are faster.
            let some = for_each(&items, at_once, slow, |square| {
                [25, 36, 49].contains(square)
            });
            assert_eq!(some, expected[..=5]);
        }
        let none: Vec<u64> = for_each(&[], NonZeroUsize::MIN, |item: &u64| *item, |_| false);
        assert!(none.is_empty());
    }

    #[test]
    fn nothing_new_starts_after_the_last_one() {
        let started = AtomicUsize::new(0);
        let items = [0; 1000];
        let compute = |_: &i32| {
            thread::sleep(Duration::from_millis(1));
            started.fetch_add(1, Ordering::Relaxed)
        };
        let at_once = NonZeroUsize::new(4).unwrap();
        for_each(&items, at_once, compute, |_| true);
        assert!(started.load(Ordering::Relaxed) <= 4);
    }
}
