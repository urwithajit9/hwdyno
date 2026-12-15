//! Provenance of reported values.

use serde::{Deserialize, Serialize};

/// A value plus where it came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct Sourced<T> {
    /// The reported value.
    pub value: T,
    /// How the value was obtained.
    pub source: Source,
}

/// The API or mechanism that produced a value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Source {
    /// The `sysinfo` crate.
    Sysinfo,
    /// NVIDIA Management Library.
    Nvml,
    /// A file under sysfs (for example DRM).
    Sysfs {
        /// Path that was read.
        path: String,
    },
    /// A sysctl key (macOS).
    Sysctl {
        /// Sysctl name that was queried.
        name: String,
    },
    /// DXGI adapter enumeration (Windows).
    Dxgi,
    /// Output of an external command-line tool.
    Cli {
        /// Tool that was run, for example `nvidia-smi`.
        tool: String,
    },
    /// Runtime CPU feature detection in the standard library.
    StdFeatureDetect,
    /// Measured by a hwdyno benchmark.
    Measured {
        /// Name of the benchmark.
        benchmark: String,
    },
    /// Supplied by the user, overriding detection.
    Override,
}
