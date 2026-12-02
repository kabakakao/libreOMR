//! Bounded staff work with caller-thread callbacks and deterministic output order.
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    mpsc,
};

pub(crate) fn ordered_map<T: Send>(
    count: usize,
    workers: usize,
    work: impl Fn(usize) -> T + Sync,
    mut completed: impl FnMut(usize, &T),
) -> Vec<T> {
    let workers = workers.clamp(1, 2).min(count);
    if workers < 2 {
        return (0..count)
            .map(|index| {
                let result = work(index);
                completed(index, &result);
                result
            })
            .collect();
    }
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        // At most two finished results queue while the caller handles progress.
        // The large source image and staff geometry are borrowed, never cloned.
        let (sender, receiver) = mpsc::sync_channel(workers);
        for _ in 0..workers {
            let sender = sender.clone();
            let work = &work;
            let next = &next;
            scope.spawn(move || {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    if index >= count {
                        break;
                    }
                    let result = work(index);
                    if sender.send((index, result)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(sender);
        let mut results: Vec<_> = (0..count).map(|_| None).collect();
        for (index, result) in receiver {
            completed(index, &result);
            results[index] = Some(result);
        }
        results
            .into_iter()
            .map(|result| result.expect("staff worker result"))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::RefCell,
        rc::Rc,
        sync::{Barrier, Condvar, Mutex},
        time::Duration,
    };

    #[test]
    fn out_of_order_workers_keep_source_order_limit_and_caller_thread_callbacks() {
        let caller = std::thread::current().id();
        let barrier = Barrier::new(2);
        let released = (Mutex::new(false), Condvar::new());
        let active = AtomicUsize::new(0);
        let maximum = AtomicUsize::new(0);
        // An Rc also verifies that the callback does not need Send or Sync.
        let completions = Rc::new(RefCell::new(Vec::new()));
        let values = ordered_map(
            8,
            99,
            |index| {
                assert_ne!(std::thread::current().id(), caller);
                let current = active.fetch_add(1, Ordering::SeqCst) + 1;
                maximum.fetch_max(current, Ordering::SeqCst);
                if index < 2 {
                    barrier.wait();
                }
                if index == 0 {
                    let (ready, timeout) = released
                        .1
                        .wait_timeout_while(
                            released.0.lock().unwrap(),
                            Duration::from_secs(5),
                            |ready| !*ready,
                        )
                        .unwrap();
                    assert!(*ready && !timeout.timed_out());
                }
                active.fetch_sub(1, Ordering::SeqCst);
                index * 3
            },
            |index, value| {
                assert_eq!(std::thread::current().id(), caller);
                assert_eq!(*value, index * 3);
                completions.borrow_mut().push(index);
                if index == 1 {
                    *released.0.lock().unwrap() = true;
                    released.1.notify_one();
                }
            },
        );
        assert_eq!(values, (0..8).map(|index| index * 3).collect::<Vec<_>>());
        assert_eq!(maximum.load(Ordering::SeqCst), 2);
        assert_eq!(completions.borrow()[0], 1);
        let mut indices = completions.borrow().clone();
        indices.sort_unstable();
        assert_eq!(indices, (0..8).collect::<Vec<_>>());
    }

    #[test]
    fn empty_single_and_serial_work_stay_on_the_caller() {
        let caller = std::thread::current().id();
        for (count, workers) in [(0, 2), (1, 2), (4, 1), (3, 0)] {
            let mut completed = Vec::new();
            let values = ordered_map(
                count,
                workers,
                |index| {
                    assert_eq!(std::thread::current().id(), caller);
                    index
                },
                |index, _| completed.push(index),
            );
            assert_eq!(values, (0..count).collect::<Vec<_>>());
            assert_eq!(completed, values);
        }
    }

    #[test]
    fn a_failed_worker_cannot_return_a_partial_score() {
        let result = std::panic::catch_unwind(|| {
            ordered_map(
                8,
                2,
                |index| {
                    assert_ne!(index, 0, "simulated recognition failure");
                    index
                },
                |_, _| {},
            )
        });
        assert!(result.is_err());
    }
}
