//! Independent solids have no shared mutable geometry. Schedule large
//! batches by estimated work, then reduce in the original order, including
//! error precedence. A single solid always follows the sequential path.
use std::cell::Cell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

const MIN_TRIS: usize = 1536;
const DEFAULT_THREADS: usize = 16;
const MAX_THREADS: usize = 32;

// A world can parallelise across independent models. Its workers must
// not start a second pool for each model's parts. The flag is local to
// this thread and the guard resets it during unwinding as well.
thread_local! { static IN_BATCH: Cell<bool> = const {Cell::new(false)}; }
struct Active;
impl Drop for Active {
    fn drop(&mut self) {
        IN_BATCH.set(false);
    }
}

/// Worker cap shared by model batches and their optional texture jobs.
pub fn worker_budget() -> usize {
    let cpu = thread::available_parallelism().map_or(1, usize::from);
    let allowed = std::env::var("THEO_JOBS")
        .ok()
        .and_then(|n| n.parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(DEFAULT_THREADS);
    cpu.min(allowed).min(MAX_THREADS)
}
fn count(parts: usize, total: usize) -> usize {
    if parts < 2 || total < MIN_TRIS || IN_BATCH.get() {
        return 1;
    }
    worker_budget().min(parts).min(total.div_ceil(768))
}

/// Process a preflighted batch of independent parts. Each closure receives
/// the original index. No result or diagnostic is committed out of order.
/// The estimate affects scheduling only. The caller must enforce size limits.
pub fn try_parts<I: Send, O: Send, E: Send>(
    input: impl ExactSizeIterator<Item = I>,
    triangles: usize,
    weight: impl Fn(&I) -> usize,
    eval: impl Fn(usize, I) -> Result<O, E> + Sync,
) -> Result<Vec<O>, E> {
    let threads = count(input.len(), triangles);
    if threads <= 1 {
        return input.enumerate().map(|(i, x)| eval(i, x)).collect();
    }
    let mut tasks = input
        .enumerate()
        .map(|(i, x)| (weight(&x), i, x))
        .collect::<Vec<_>>();
    tasks.sort_unstable_by_key(|&(size, i, _)| (size, std::cmp::Reverse(i)));
    let stop = AtomicUsize::new(tasks.len());
    let queue = Mutex::new(tasks);
    let worker = || {
        IN_BATCH.set(true);
        let _active = Active;
        let mut results = vec![];
        loop {
            let task = queue.lock().unwrap().pop();
            let Some((_, i, x)) = task else {
                break;
            };
            if i >= stop.load(Ordering::Relaxed) {
                continue;
            }
            let out = eval(i, x);
            if out.is_err() {
                stop.fetch_min(i, Ordering::Relaxed);
            }
            results.push((i, out));
        }
        results
    };
    let mut rows = thread::scope(|scope| {
        let mut handles = Vec::new();
        for _ in 1..threads {
            match thread::Builder::new().spawn_scoped(scope, worker) {
                Ok(h) => handles.push(h),
                // The caller drains any remaining work even if worker creation fails.
                Err(_) => break,
            }
        }
        let mut rows = worker();
        for handle in handles {
            rows.extend(handle.join().expect("part evaluation panicked"));
        }
        rows
    });
    rows.sort_unstable_by_key(|(i, _)| *i);
    rows.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_work_obeys_the_outer_pool_and_restores_the_flag() {
        let outer = count(16, 200_000);
        let rows = try_parts(
            0usize..16,
            200_000,
            |_| 1,
            |i, _| {
                assert_eq!(count(16, 200_000), 1);
                Ok::<_, ()>(i)
            },
        )
        .unwrap();
        assert_eq!(rows, (0..16).collect::<Vec<_>>());
        assert_eq!(count(16, 200_000), outer);
    }
    #[test]
    fn stable_first_error_even_with_reversed_scheduling() {
        for n in [12, 131072] {
            let err = try_parts(
                0usize..32,
                n,
                |&i| i * 1024,
                |i, v| if i == 3 || i == 30 { Err(i) } else { Ok(v) },
            );
            assert_eq!(err, Err(3));
            let out = try_parts(0usize..32, n, |&i| i * 1024, |i, v| Ok::<_, ()>(i + v)).unwrap();
            assert!(out.into_iter().eq((0..32).map(|i| 2 * i)));
        }
        assert_eq!(count(1, 999999), 1);
        assert_eq!(count(200, 1500), 1);
    }
}
