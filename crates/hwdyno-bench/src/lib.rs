//! Memory bandwidth benchmark for hwdyno.
//!
//! [`MemBandwidth`] measures sustained RAM bandwidth with STREAM-style Read, Copy and Triad
//! kernels, single-threaded and on all cores. Run it from a release build; debug builds
//! add a warning note.

mod harness;
mod kernels;
mod stats;

use hwdyno_core::{BandwidthResult, Kernel, Note, NoteLevel};
use serde::Serialize;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

const MIB: u64 = 1024 * 1024;
/// Default working set per kernel.
const DEFAULT_WORKING_SET: u64 = 512 * MIB;
/// Smallest working set that still stresses RAM instead of caches.
const MIN_WORKING_SET: u64 = 64 * MIB;

/// Errors a benchmark can return.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BenchError {
    /// The working set would be too small to bypass caches.
    #[error("not enough free memory: need {needed} bytes, have {available}")]
    InsufficientMemory {
        /// Smallest working set accepted, in bytes.
        needed: u64,
        /// Working set that would have been used, in bytes.
        available: u64,
    },
    /// An array could not be allocated.
    #[error("allocation failed")]
    Allocation,
    /// The cancel flag in [`BenchContext`] was set.
    #[error("benchmark cancelled")]
    Cancelled,
}

/// Environment a benchmark runs in.
#[derive(Clone, Debug)]
pub struct BenchContext {
    /// Memory available to the benchmark, in bytes.
    pub available_bytes: u64,
    /// Set to `true` from any thread to stop the run; checked between passes.
    pub cancel: Arc<AtomicBool>,
}

impl BenchContext {
    /// Context with a fresh, unset cancel flag.
    #[must_use]
    pub fn new(available_bytes: u64) -> Self {
        Self {
            available_bytes,
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }
}

/// A benchmark: the extension point for compute benchmarks added later.
pub trait Benchmark {
    /// Configuration type.
    type Config;
    /// Result type.
    type Output: Serialize;
    /// Short stable name.
    fn name(&self) -> &'static str;
    /// Run the benchmark.
    ///
    /// # Errors
    /// Returns a [`BenchError`] if the run cannot start, fails, or is cancelled.
    fn run(&self, cfg: &Self::Config, ctx: &BenchContext) -> Result<Self::Output, BenchError>;
}

/// How many threads to measure with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadMode {
    /// One thread.
    Single,
    /// One thread per logical CPU.
    All,
    /// Both single and all (default).
    Both,
    /// Exactly this many threads (at least 1).
    Exact(u32),
}

/// Settings for [`MemBandwidth`].
#[derive(Clone, Debug)]
pub struct MemBandwidthConfig {
    /// Thread counts to measure.
    pub threads: ThreadMode,
    /// Total bytes of one kernel's arrays; `None` picks the default (512 MiB, capped at a
    /// quarter of available memory).
    pub working_set_bytes: Option<u64>,
    /// Total time budget, split evenly across kernel and thread-count runs.
    pub max_duration: Duration,
    /// Kernels to run.
    pub kernels: Vec<Kernel>,
}

impl Default for MemBandwidthConfig {
    fn default() -> Self {
        Self {
            threads: ThreadMode::Both,
            working_set_bytes: None,
            max_duration: Duration::from_secs(2),
            kernels: vec![Kernel::Read, Kernel::Copy, Kernel::Triad],
        }
    }
}

/// Result plus the notes produced while measuring.
///
/// `BandwidthResult` lives in `hwdyno-core` and has no room for notes, so the benchmark
/// returns them alongside; the CLI merges them into the profile's notes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MemBandwidthOutput {
    /// Measured bandwidth.
    pub result: BandwidthResult,
    /// Warnings such as debug builds or noisy runs.
    pub notes: Vec<Note>,
}

/// The memory bandwidth benchmark.
#[derive(Clone, Copy, Debug, Default)]
pub struct MemBandwidth;

/// Pick the working set: `requested` or 512 MiB, capped at `available / 4`.
///
/// # Errors
/// [`BenchError::InsufficientMemory`] if the result is under 64 MiB.
pub fn working_set_bytes(requested: Option<u64>, available: u64) -> Result<u64, BenchError> {
    let ws = requested.unwrap_or(DEFAULT_WORKING_SET).min(available / 4);
    if ws < MIN_WORKING_SET {
        return Err(BenchError::InsufficientMemory {
            needed: MIN_WORKING_SET,
            available: ws,
        });
    }
    Ok(ws)
}

impl Benchmark for MemBandwidth {
    type Config = MemBandwidthConfig;
    type Output = MemBandwidthOutput;

    fn name(&self) -> &'static str {
        "mem_bandwidth"
    }

    fn run(&self, cfg: &Self::Config, ctx: &BenchContext) -> Result<Self::Output, BenchError> {
        let ws = working_set_bytes(cfg.working_set_bytes, ctx.available_bytes)?;
        run_with(cfg, ctx, ws)
    }
}

fn thread_counts(mode: ThreadMode) -> Vec<usize> {
    let all = std::thread::available_parallelism().map_or(1, usize::from);
    match mode {
        ThreadMode::Single => vec![1],
        ThreadMode::All => vec![all],
        ThreadMode::Both if all == 1 => vec![1],
        ThreadMode::Both => vec![1, all],
        ThreadMode::Exact(n) => vec![(n as usize).max(1)],
    }
}

/// Core of `run`, without the 64 MiB floor so tests can use tiny working sets.
pub(crate) fn run_with(
    cfg: &MemBandwidthConfig,
    ctx: &BenchContext,
    ws: u64,
) -> Result<MemBandwidthOutput, BenchError> {
    let counts = thread_counts(cfg.threads);
    let total = u32::try_from(counts.len() * cfg.kernels.len())
        .unwrap_or(u32::MAX)
        .max(1);
    let budget = cfg.max_duration / total;
    let mut runs = Vec::new();
    let mut notes = Vec::new();
    for &kernel in &cfg.kernels {
        let Some((arrays, bytes_per_elem)) = kernels::spec(kernel) else {
            notes.push(Note {
                level: NoteLevel::Warning,
                component: "bench".into(),
                message: format!("kernel {kernel:?} is not supported by this version; skipped"),
            });
            continue;
        };
        for &threads in &counts {
            // 8-byte elements, rounded down to whole 8-element chunks, at least one.
            let per_thread = ws / arrays as u64 / 8 / threads as u64;
            let elems = usize::try_from(per_thread / 8 * 8)
                .map_err(|_| BenchError::Allocation)?
                .max(8);
            let d = harness::measure(kernel, threads, elems, budget, &ctx.cancel)?;
            let bytes = elems as u64 * threads as u64 * bytes_per_elem;
            runs.push(stats::summarize(
                kernel,
                u32::try_from(threads).unwrap_or(u32::MAX),
                bytes,
                &d,
            ));
        }
    }
    notes.extend(stats::notes(&runs));
    Ok(MemBandwidthOutput {
        result: BandwidthResult {
            runs,
            working_set_bytes: ws,
        },
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;

    const GIB: u64 = 1024 * MIB;

    #[test]
    fn working_set_default_cap_and_floor() {
        assert_eq!(working_set_bytes(None, 64 * GIB).unwrap(), 512 * MIB); // default
        assert_eq!(working_set_bytes(None, GIB).unwrap(), 256 * MIB); // capped at available/4
        assert!(matches!(
            working_set_bytes(None, 128 * MIB),
            Err(BenchError::InsufficientMemory { needed, available }) if needed == 64 * MIB && available == 32 * MIB
        ));
        assert_eq!(
            working_set_bytes(Some(64 * MIB), 64 * GIB).unwrap(),
            64 * MIB
        ); // explicit at floor
        assert_eq!(working_set_bytes(Some(8 * GIB), 4 * GIB).unwrap(), GIB); // explicit is capped too
        assert!(working_set_bytes(Some(MIB), 64 * GIB).is_err()); // explicit below floor
    }

    #[test]
    fn tiny_run_produces_finite_results() {
        let cfg = MemBandwidthConfig {
            threads: ThreadMode::Exact(2),
            max_duration: Duration::from_millis(60),
            ..Default::default()
        };
        let out = run_with(&cfg, &BenchContext::new(u64::MAX), 1 << 20).unwrap();
        assert_eq!(out.result.runs.len(), 3);
        for r in &out.result.runs {
            assert!(
                r.passes > 0 && r.best_gbps.is_finite() && r.best_gbps > 0.0,
                "{r:?}"
            );
        }
    }

    #[test]
    fn cancelled_before_run() {
        let ctx = BenchContext::new(64 * GIB);
        ctx.cancel.store(true, Ordering::Relaxed);
        let r = MemBandwidth.run(&MemBandwidthConfig::default(), &ctx);
        assert!(matches!(r, Err(BenchError::Cancelled)));
    }
}
