//! Memory bandwidth benchmark results.

use serde::{Deserialize, Serialize};

/// Result of a memory bandwidth benchmark session.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct BandwidthResult {
    /// One entry per kernel and thread count.
    pub runs: Vec<KernelRun>,
    /// Total size of the arrays used, in bytes.
    pub working_set_bytes: u64,
}

/// Statistics for one kernel at one thread count.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct KernelRun {
    /// Kernel that was measured.
    pub kernel: Kernel,
    /// Number of threads used.
    pub threads: u32,
    /// Number of timed passes.
    pub passes: u32,
    /// Best pass, in decimal GB/s (10^9 bytes per second).
    pub best_gbps: f64,
    /// Median pass, in decimal GB/s.
    pub median_gbps: f64,
    /// Coefficient of variation across passes, in percent.
    pub cv_percent: f64,
}

/// Memory access pattern being measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
#[serde(rename_all = "snake_case")]
pub enum Kernel {
    /// Sum-reduce one array.
    Read,
    /// Copy one array to another.
    Copy,
    /// Scaled add of two arrays into a third.
    Triad,
}
