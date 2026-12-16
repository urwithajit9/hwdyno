//! Threaded measurement harness.
//!
//! Timing method: one coordinating thread plus `threads` workers share two barriers per
//! pass. The coordinator takes its `Instant` just before it releases the start barrier and
//! stops it right after the end barrier, i.e. when every worker has finished its chunk.
//! Workers do only kernel work between the barriers, and the durations vector is
//! pre-sized, so nothing allocates in the timed region. Cancellation is checked by the
//! coordinator between passes; workers observe it through the `stop` flag.

use crate::{BenchError, kernels};
use hwdyno_core::Kernel;
use std::hint::black_box;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Barrier, Mutex};
use std::time::{Duration, Instant};

/// Timed passes at most.
pub(crate) const MAX_PASSES: usize = 10;

struct Arrays {
    a: Vec<f64>,
    b: Vec<f64>,
    c: Vec<f64>,
}

/// Allocate and first-touch (explicit non-calloc fill) this thread's chunk.
fn alloc(arrays: usize, n: usize) -> Option<Arrays> {
    let mk = |used: bool, v: f64| -> Option<Vec<f64>> {
        let mut x = Vec::new();
        if used {
            x.try_reserve_exact(n).ok()?;
            x.resize(n, v);
        }
        Some(x)
    };
    Some(Arrays {
        a: mk(arrays >= 1, 1.0)?,
        b: mk(arrays >= 2, 2.0)?,
        c: mk(arrays >= 3, 0.5)?,
    })
}

fn run_pass(kernel: Kernel, m: &mut Arrays) {
    match kernel {
        Kernel::Read => {
            black_box(kernels::read(black_box(&m.a)));
        }
        Kernel::Copy => kernels::copy(black_box(&mut m.a), black_box(&m.b)),
        Kernel::Triad => {
            kernels::triad(
                black_box(&mut m.a),
                black_box(&m.b),
                black_box(&m.c),
                kernels::SCALAR,
            );
        }
        _ => {}
    }
    black_box(&m.a);
}

struct Sync {
    ready: Barrier,
    start: Barrier,
    end: Barrier,
    stop: AtomicBool,
    failed: AtomicBool,
}

/// Measure one kernel with `threads` workers, each owning `elems` elements per array.
///
/// Runs one untimed warm-up pass then up to [`MAX_PASSES`] timed passes or until `budget`
/// elapses. Returns the duration of each timed pass.
pub(crate) fn measure(
    kernel: Kernel,
    threads: usize,
    elems: usize,
    budget: Duration,
    cancel: &AtomicBool,
) -> Result<Vec<Duration>, BenchError> {
    let Some((arrays, _)) = kernels::spec(kernel) else {
        return Ok(Vec::new());
    };
    let sync = Sync {
        ready: Barrier::new(threads + 1),
        start: Barrier::new(threads + 1),
        end: Barrier::new(threads + 1),
        stop: AtomicBool::new(false),
        failed: AtomicBool::new(false),
    };
    let result = Mutex::new(Ok(Vec::with_capacity(MAX_PASSES)));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                let mut m = alloc(arrays, elems);
                if m.is_none() {
                    sync.failed.store(true, Ordering::Release);
                }
                sync.ready.wait();
                loop {
                    sync.start.wait();
                    if sync.stop.load(Ordering::Acquire) {
                        break;
                    }
                    if let Some(m) = m.as_mut() {
                        run_pass(kernel, m);
                    }
                    sync.end.wait();
                }
            });
        }
        let r = coordinate(&sync, budget, cancel);
        if let Ok(mut g) = result.lock() {
            *g = r;
        }
    });
    result.into_inner().unwrap_or(Err(BenchError::Allocation))
}

fn coordinate(
    sync: &Sync,
    budget: Duration,
    cancel: &AtomicBool,
) -> Result<Vec<Duration>, BenchError> {
    sync.ready.wait();
    let mut out = Vec::with_capacity(MAX_PASSES);
    let mut status = if sync.failed.load(Ordering::Acquire) {
        Err(BenchError::Allocation)
    } else {
        Ok(())
    };
    let began = Instant::now();
    let mut warmed = false;
    while status.is_ok() {
        if cancel.load(Ordering::Relaxed) {
            status = Err(BenchError::Cancelled);
        } else if warmed && (out.len() >= MAX_PASSES || began.elapsed() >= budget) {
            break;
        } else {
            // Stamp before releasing the workers: if the OS runs them first and the
            // coordinator late, the pass can only look longer, never impossibly short.
            let t = Instant::now();
            sync.start.wait();
            sync.end.wait();
            let d = t.elapsed();
            if warmed {
                out.push(d);
            }
            warmed = true;
        }
    }
    sync.stop.store(true, Ordering::Release);
    sync.start.wait(); // release workers so they see `stop`
    status.map(|()| out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_and_multi_thread_run() {
        let cancel = AtomicBool::new(false);
        for threads in [1, 3] {
            for k in [Kernel::Read, Kernel::Copy, Kernel::Triad] {
                let d = measure(k, threads, 1024, Duration::from_millis(50), &cancel).unwrap();
                assert!(!d.is_empty() && d.len() <= MAX_PASSES);
            }
        }
    }

    #[test]
    fn cancel_is_honoured() {
        let cancel = AtomicBool::new(true);
        let r = measure(Kernel::Read, 2, 1024, Duration::from_secs(1), &cancel);
        assert!(matches!(r, Err(BenchError::Cancelled)));
    }
}
