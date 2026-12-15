//! Plain serde types for hwdyno hardware profiles and benchmark results.
//!
//! This crate performs no I/O and contains no platform code.

pub mod bandwidth;
pub mod profile;
pub mod source;

pub use bandwidth::{BandwidthResult, Kernel, KernelRun};
pub use profile::{
    Arch, CpuInfo, GpuInfo, GpuKind, GpuVendor, HardwareProfile, MemoryInfo, Note, NoteLevel,
    OsFamily, OsInfo, SimdFeature,
};
pub use source::{Source, Sourced};

/// Version of the JSON schema of [`HardwareProfile`].
pub const SCHEMA_VERSION: u32 = 1;
