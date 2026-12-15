//! Hardware profile types.

use serde::{Deserialize, Serialize};

use crate::{BandwidthResult, Sourced};

/// Complete description of the detected hardware.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct HardwareProfile {
    /// Version of this JSON schema (see `SCHEMA_VERSION`).
    pub schema_version: u32,
    /// Version of hwdyno that produced the profile.
    pub hwdyno_version: String,
    /// Collection time, RFC 3339 in UTC.
    pub collected_at: String,
    /// Operating system.
    pub os: OsInfo,
    /// Processor.
    pub cpu: CpuInfo,
    /// System memory.
    pub memory: MemoryInfo,
    /// Detected GPUs; empty if none were found.
    pub gpus: Vec<GpuInfo>,
    /// Diagnostics gathered during detection.
    pub notes: Vec<Note>,
}

/// Operating system description.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct OsInfo {
    /// OS family.
    pub family: OsFamily,
    /// OS name, for example `Ubuntu`.
    pub name: String,
    /// OS version string.
    pub version: String,
    /// Kernel version; `None` means it could not be determined.
    pub kernel: Option<String>,
    /// CPU architecture.
    pub arch: Arch,
}

/// Operating system family.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
#[serde(rename_all = "snake_case")]
pub enum OsFamily {
    /// Linux.
    Linux,
    /// macOS.
    Macos,
    /// Windows.
    Windows,
    /// Any other OS, by name.
    Other(String),
}

/// CPU architecture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
#[serde(rename_all = "snake_case")]
pub enum Arch {
    /// 64-bit x86.
    #[serde(rename = "x86_64")]
    X86_64,
    /// 64-bit ARM.
    Aarch64,
    /// Any other architecture, by name.
    Other(String),
}

/// Processor description.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct CpuInfo {
    /// Marketing name of the CPU.
    pub brand: Sourced<String>,
    /// Vendor string, for example `GenuineIntel`.
    pub vendor: Sourced<String>,
    /// Number of logical cores.
    pub logical_cores: Sourced<u32>,
    /// Number of physical cores; `None` means it could not be determined.
    pub physical_cores: Option<Sourced<u32>>,
    /// Frequency reported by the OS, in MHz; `None` means unknown, never zero.
    pub reported_frequency_mhz: Option<Sourced<u64>>,
    /// SIMD extensions available to this process.
    pub simd: Sourced<Vec<SimdFeature>>,
}

/// A SIMD instruction set extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
#[serde(rename_all = "snake_case")]
pub enum SimdFeature {
    /// SSE2.
    Sse2,
    /// SSE3.
    Sse3,
    /// SSSE3.
    Ssse3,
    /// SSE4.1.
    Sse4_1,
    /// SSE4.2.
    Sse4_2,
    /// AVX.
    Avx,
    /// AVX2.
    Avx2,
    /// Fused multiply-add.
    Fma,
    /// AVX-512 foundation.
    Avx512f,
    /// ARM NEON.
    Neon,
    /// ARM SVE.
    Sve,
    /// ARM SVE2.
    Sve2,
}

/// System memory description.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct MemoryInfo {
    /// Total RAM, in bytes.
    pub total_bytes: Sourced<u64>,
    /// RAM available for new allocations, in bytes.
    pub available_bytes: Sourced<u64>,
    /// Total swap, in bytes; `None` means unknown, never zero.
    pub swap_total_bytes: Option<Sourced<u64>>,
    /// Measured bandwidth; `None` means no benchmark was run.
    pub bandwidth: Option<BandwidthResult>,
}

/// GPU description.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct GpuInfo {
    /// Device name.
    pub name: Sourced<String>,
    /// GPU vendor.
    pub vendor: GpuVendor,
    /// PCI vendor id; `None` means it could not be determined.
    pub pci_vendor_id: Option<u16>,
    /// Discrete, integrated or unified memory.
    pub kind: GpuKind,
    /// Dedicated memory, in bytes; `None` means unknown, never zero.
    pub vram_total_bytes: Option<Sourced<u64>>,
    /// Dedicated memory in use, in bytes; `None` means unknown.
    pub vram_used_bytes: Option<Sourced<u64>>,
    /// Memory usable by the GPU, in bytes; `None` means unknown.
    pub usable_limit_bytes: Option<Sourced<u64>>,
    /// Driver version; `None` means it could not be determined.
    pub driver_version: Option<Sourced<String>>,
}

/// GPU vendor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
#[serde(rename_all = "snake_case")]
pub enum GpuVendor {
    /// NVIDIA.
    Nvidia,
    /// AMD.
    Amd,
    /// Intel.
    Intel,
    /// Apple.
    Apple,
    /// Any other vendor, by PCI vendor id.
    Other(u16),
}

/// How a GPU relates to system memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
#[serde(rename_all = "snake_case")]
pub enum GpuKind {
    /// Separate card with its own memory.
    Discrete,
    /// Integrated, shares system RAM.
    Integrated,
    /// Unified memory architecture (Apple Silicon).
    Unified,
}

/// A diagnostic message from detection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct Note {
    /// Severity.
    pub level: NoteLevel,
    /// Component that produced the note, for example `gpu`.
    pub component: String,
    /// Human-readable message.
    pub message: String,
}

/// Severity of a [`Note`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[non_exhaustive]
#[serde(rename_all = "snake_case")]
pub enum NoteLevel {
    /// Informational.
    Info,
    /// Something was skipped or degraded.
    Warning,
}
