# hwdyno development spec v1

Version 1 · 2026-12-15 · Source of truth: the hwdyno development spec doc (exported to Markdown).

## Overview

hwdyno is a Rust library and CLI that answers two questions about a machine: what hardware it has, and how fast its memory really is. v1 ships a hardware inventory (OS, CPU, RAM, GPUs and VRAM) plus a measured memory-bandwidth benchmark, on Linux, macOS (Apple Silicon) and Windows.

Every value hwdyno reports carries its provenance: which API, file or tool produced it, or whether it was measured. Consumers can decide how far to trust each number.

### Goals

- One `HardwareProfile` value, serializable to versioned JSON, usable by other projects without the CLI.
- Detection that never panics and never aborts: a missing tool or API becomes a note, not an error.
- A memory-bandwidth figure that is repeatable within 10% across runs on an idle machine.
- Code that is testable on any OS through fixture-driven seams.

### Learning goals

- Cargo workspaces, feature flags and crate boundaries.
- Platform code with `cfg(target_os)`, FFI and `unsafe` with written safety arguments.
- Threads, atomics and `std::hint::black_box` for honest benchmarks.
- serde, error design with `thiserror`, snapshot and fixture testing.

### Non-goals for v1

- No LLM sizing, model recommendations or workload advice. Those belong to consumer projects.
- No live monitoring, sampling over time or a TUI.
- No CPU or GPU compute benchmarks (v2).
- No spec-sheet bandwidth database (open question).
- No root or administrator privileges required, ever.

## Decision log

These choices were locked on 2026-12-15 and change only through a new entry here.

| Topic | Decision | Why |
| --- | --- | --- |
| Project name | hwdyno | A dyno measures real output; the name says hardware plus measurement. Free on crates.io. |
| Crate names | `hwdyno-core`, `hwdyno-probe`, `hwdyno-bench`, `hwdyno-cli` (binary `hwdyno`) | All free on crates.io on 2026-12-15. |
| v1 scope | Hardware inventory plus a memory-bandwidth benchmark | Inventory is the base; one benchmark proves the design end to end. |
| Platforms | Linux x86\_64 and arm64, macOS Apple Silicon, Windows x86\_64 | Linux for servers and CI, macOS for unified memory, Windows for a gap most crates skip. |
| Workspace | Three libraries (core, probe, bench) plus a CLI | Consumers depend only on what they need. |
| System data | Built on `sysinfo` for OS, CPU and RAM | Fastest path to working code; GPUs are handled natively. |
| GPU detection | Native APIs first, CLI-tool output as fallback | Accurate VRAM; fallback keeps working where libraries are missing. |
| License | MIT OR Apache-2.0 | Rust ecosystem default. |
| Edition and MSRV | Edition 2024, minimum Rust 1.95 | 1.95 is the MSRV of `sysinfo` 0.40, the highest of the dependencies. |
| Relationship to llmcap | Independent project; may reuse llmcap's MIT test fixtures with attribution in `NOTICE` | Captured command outputs save effort; no code is ported. |
| Repository and publishing (D1, 2026-12-15) | Personal GitHub account; 0.1.0 published to crates.io | Single owner and free hosted runners; publishing reserves the crate names and lets later projects use version dependencies. |
| Native CPU readers (D2, 2026-12-16) | Cache sizes, NUMA node count and P/E core split read natively in v1 | sysinfo lacks them; hybrid CPUs and NUMA change how many threads a consumer should use. |
| Intel Arc VRAM (D3, 2026-12-16) | Not in v1: Intel GPUs report `vram_total_bytes: None` with an info note | xe/i915 sysfs layout varies by kernel and there is no test hardware. |
| Benchmark cancellation (D5, 2026-12-16) | `Arc<AtomicBool>` cancel flag in `BenchContext`, checked between passes; `BenchError::Cancelled` | std only; adding it later would break the `Benchmark` API. |
| Working-set meaning (2026-12-16) | `working_set_bytes` is the total of one kernel's arrays (Triad: three arrays share 512 MiB) | Matches the core doc comment; memory use is predictable per kernel. |
| Working set under 64 MiB (2026-12-16) | `hwdyno-bench` returns `BenchError::InsufficientMemory`; the CLI turns it into a warning note, sets `bandwidth: None`, exits 0 | Typed errors for library users; notes are presentation. |

## Prior art

No established crate combines detection, measurement and per-value provenance; that gap is hwdyno's position. Crates checked on crates.io on 2026-12-15:

| Crate | What it does | Downloads | Relation to hwdyno |
| --- | --- | --- | --- |
| [sysinfo](https://crates.io/crates/sysinfo) | OS, CPU, RAM, processes, disks | 274M | Dependency for OS, CPU and RAM |
| [nvml-wrapper](https://crates.io/crates/nvml-wrapper) | Safe NVIDIA NVML bindings | 9.4M | Dependency for NVIDIA GPUs |
| [hwlocality](https://crates.io/crates/hwlocality) | hwloc topology bindings (C library) | 1.5M | Reference for NUMA and caches |
| [raw-cpuid](https://crates.io/crates/raw-cpuid) | x86 CPUID parsing | 232M | Possible v2 source for caches |
| [hardware-query](https://crates.io/crates/hardware-query) | Broad detection and monitoring | 6.2K | Detection only, no provenance |
| [hwprobe](https://crates.io/crates/hwprobe) | RAM, GPUs, VRAM for local AI | 1.4K | Detection only, AI-focused |
| [gpu-probe](https://crates.io/crates/gpu-probe) | VRAM via NVML, DRM sysfs, sysctl | 3.1K | Same GPU idea; study its sources |
| [machine-info](https://crates.io/crates/machine-info) | CPU, GPU, memory monitor | 35K | Monitoring, not inventory |
| [benchset](https://crates.io/crates/benchset) | Sustained CPU and memory benchmarks | 141 | Benchmark only, early (0.0.x) |
| [stream-benchmark](https://crates.io/crates/stream-benchmark) | Port of the STREAM benchmark | 557 | Reference for bandwidth kernels |

hwdyno differs in three ways: every value is tagged with its source, the profile is a versioned JSON contract, and detection plus measurement live behind one API.

## Architecture

The workspace has three libraries and one binary. Dependencies point one way, toward `hwdyno-core`, so another project can take only the types, or the types plus detection, without pulling in the CLI.

Every crate meets at `hwdyno-core`; the CLI holds no logic.

```
hwdyno-cli (bin: hwdyno) ──► hwdyno-probe ──► hwdyno-core
          └────────────────► hwdyno-bench ──► hwdyno-core
any other project ─────────► hwdyno-core   (probe / bench optional)
```

Arrows point from a crate to what it depends on; the dashed box is any future project reusing hwdyno.

```
hwdyno/
├─ Cargo.toml              # [workspace], shared deps, lints, rust-version = "1.95"
├─ crates/
│  ├─ hwdyno-core/         # types only
│  ├─ hwdyno-probe/        # detection
│  │  └─ tests/fixtures/   # captured tool outputs, sysfs trees
│  ├─ hwdyno-bench/        # measurement
│  └─ hwdyno-cli/          # binary: hwdyno
├─ schema/hwdyno-profile.v1.json
├─ LICENSE-MIT, LICENSE-APACHE, NOTICE
└─ .github/workflows/ci.yml
```

## Data model (hwdyno-core)

`hwdyno-core` holds plain data types and nothing else: no I/O, no platform code, dependencies limited to `serde` and optional `schemars`. Any project can depend on it to read hwdyno JSON.

### Provenance wrapper

```rust
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sourced<T> {
    pub value: T,
    pub source: Source,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Source {
    Sysinfo,
    Nvml,
    Sysfs { path: String },
    Sysctl { name: String },
    Dxgi,
    Cli { tool: String },
    StdFeatureDetect,
    Measured { benchmark: String },
    Override,
}
```

### Profile

```rust
pub struct HardwareProfile {
    pub schema_version: u32,          // 1 for v1
    pub hwdyno_version: String,
    pub collected_at: String,         // RFC 3339, UTC
    pub os: OsInfo,
    pub cpu: CpuInfo,
    pub memory: MemoryInfo,
    pub gpus: Vec<GpuInfo>,
    pub notes: Vec<Note>,
}

pub struct OsInfo { pub family: OsFamily, pub name: String, pub version: String,
                    pub kernel: Option<String>, pub arch: Arch }

pub struct CpuInfo {
    pub brand: Sourced<String>,
    pub vendor: Sourced<String>,
    pub logical_cores: Sourced<u32>,
    pub physical_cores: Option<Sourced<u32>>,
    pub reported_frequency_mhz: Option<Sourced<u64>>,
    pub simd: Sourced<Vec<SimdFeature>>,  // avx2, avx512f, neon, sve...
}

pub struct MemoryInfo {
    pub total_bytes: Sourced<u64>,
    pub available_bytes: Sourced<u64>,
    pub swap_total_bytes: Option<Sourced<u64>>,
    pub bandwidth: Option<BandwidthResult>,   // filled by hwdyno-bench
}

pub struct GpuInfo {
    pub name: Sourced<String>,
    pub vendor: GpuVendor,            // Nvidia | Amd | Intel | Apple | Other(u16)
    pub pci_vendor_id: Option<u16>,
    pub kind: GpuKind,                // Discrete | Integrated | Unified
    pub vram_total_bytes: Option<Sourced<u64>>,
    pub vram_used_bytes: Option<Sourced<u64>>,
    pub usable_limit_bytes: Option<Sourced<u64>>, // e.g. Apple iogpu.wired_limit_mb
    pub driver_version: Option<Sourced<String>>,
}

pub struct Note { pub level: NoteLevel, pub component: String, pub message: String }
```

### Rules

- Units are bytes (u64) and MHz; no GiB floats in the data model. Formatting is the CLI's job.
- `Option` means "could not be determined", never zero. A zero value is a real zero.
- All enums are `#[non_exhaustive]` so new vendors and sources are not breaking changes.
- `schema_version` increments only on a breaking JSON change. Added optional fields do not bump it.
- With the `schemars` feature, `hwdyno schema` prints the JSON Schema; CI checks it into `schema/hwdyno-profile.v1.json` and fails on drift.

## Detection (hwdyno-probe)

`hwdyno-probe` builds a `HardwareProfile` from `sysinfo` for OS, CPU and RAM, and from native GPU APIs with CLI-tool fallbacks. Entry point:

```rust
let profile = hwdyno_probe::Probe::new().detect();   // never panics, never returns Err
```

### OS, CPU and memory

| Field | Source | Notes |
| --- | --- | --- |
| OS name, version, kernel | `sysinfo::System::name()`, `os_version()`, `kernel_version()` | Static functions; no refresh needed |
| Architecture | `std::env::consts::ARCH` | Compile-time target |
| CPU brand, vendor | `sysinfo` `Cpu::brand()`, `vendor_id()` | Refresh with a minimal `RefreshKind` for speed |
| Logical and physical cores | `cpus().len()`, `System::physical_core_count()` | Physical may be `None` in VMs |
| Frequency | `Cpu::frequency()` | Reported current frequency, not base clock |
| SIMD features | `is_x86_feature_detected!`, `is_aarch64_feature_detected!` | Runtime check; source `StdFeatureDetect` |
| RAM total, available, swap | `total_memory()`, `available_memory()`, `total_swap()` | Linux available = `MemAvailable` |

### GPU detection order

Each backend runs only where it applies. A native API that fails falls through to its CLI tool; both failing adds a note.

| GPU | OS | Native source | Fallback |
| --- | --- | --- | --- |
| NVIDIA | Linux, Windows | NVML via `nvml-wrapper` (loads `libnvidia-ml.so.1` or `nvml.dll` at runtime): name, VRAM total and used, driver | `nvidia-smi --query-gpu=name,memory.total,memory.used,driver_version --format=csv,noheader,nounits` |
| AMD | Linux | DRM sysfs: `/sys/class/drm/card*/device/vendor` = `0x1002`, `mem_info_vram_total`, `mem_info_vram_used` | `rocm-smi --showmeminfo vram --showproductname --json` |
| Intel | Linux | DRM sysfs, vendor `0x8086`; integrated GPUs report kind `Integrated` with no VRAM | None in v1 |
| Apple | macOS | `sysctl` `hw.memsize` (unified memory), `iogpu.wired_limit_mb` when set, chip from `machdep.cpu.brand_string` | `system_profiler SPDisplaysDataType -json` for GPU core count |
| Any | Windows | DXGI `EnumAdapters1`: description, vendor id, `DedicatedVideoMemory`; skips software adapters | `nvidia-smi` for NVIDIA |

### Merging rules

- On Windows, NVML wins for NVIDIA cards: drop DXGI adapters with vendor `0x10DE` when NVML succeeded.
- DXGI's `QueryVideoMemoryInfo` reports this process's usage, not the card's, so Windows `vram_used_bytes` comes only from NVML or `nvidia-smi`.
- Apple's default usable fraction of unified memory is policy, not fact. hwdyno reports `iogpu.wired_limit_mb` only when it is set and leaves defaults to consumers.
- GPUs are sorted by PCI bus order where known, else by detection order.

### Seams for testing

All I/O goes through four traits, each with a real and a fixture implementation:

```rust
pub trait SystemSource { fn snapshot(&self) -> SystemSnapshot; }          // sysinfo or fixture JSON
pub trait CommandRunner { fn run(&self, prog: &str, args: &[&str], timeout: Duration) -> io::Result<String>; }
pub trait FileReader { fn read_to_string(&self, path: &Path) -> io::Result<String>; fn read_dir(&self, path: &Path) -> io::Result<Vec<PathBuf>>; }
pub trait GpuApi { fn nvidia(&self) -> Result<Vec<RawGpu>, GpuError>; fn dxgi(&self) -> Result<Vec<RawGpu>, GpuError>; }
```

Parsers are pure functions from text to structs (`parse_nvidia_smi_csv`, `parse_rocm_smi_json`, `parse_sysctl`), so fixtures test them on any OS. External commands get a 5-second timeout by default.

### Feature flags

| Feature | Default | Pulls in |
| --- | --- | --- |
| `nvidia` | on | `nvml-wrapper` |
| `dxgi` | on (Windows only) | `windows` with DXGI features |
| `cli-fallback` | on | Nothing extra; enables tool parsing |
| `serde-fixtures` | off | Fixture loaders for tests and examples |

## Memory bandwidth benchmark (hwdyno-bench)

v1 measures sustained RAM bandwidth with three STREAM-style kernels, single-threaded and on all cores, in about 2 seconds by default. Results are in decimal GB/s with best, median and spread.

### Kernels

| Kernel | Operation | Bytes counted per element (u64) |
| --- | --- | --- |
| Read | `sum += a[i]` with 8 independent accumulators | 8 |
| Copy | `a[i] = b[i]` | 16 |
| Triad | `a[i] = b[i] + s * c[i]` | 24 |

Byte counts follow the STREAM convention and exclude write-allocate traffic; the CLI states this next to results.

### Method

1. Size the working set at 512 MiB per kernel, capped at a quarter of `available_bytes`. Below 64 MiB the run is skipped with a note, because caches would dominate.
2. Each thread allocates and first-touches its own chunk, so pages land on that thread's NUMA node.
3. Run one untimed warm-up pass, then timed passes until 10 passes or the duration budget, whichever comes first.
4. Time each pass with `std::time::Instant` around a barrier-synchronized start and join; pass results through `std::hint::black_box`.
5. Report best (peak sustained), median and coefficient of variation per kernel and thread mode.

### Accuracy rules

- A debug build adds a warning note: numbers from `cfg!(debug_assertions)` builds are not comparable.
- Coefficient of variation above 10% adds a "noisy machine" note.
- Threads are not pinned to cores in v1; pinning is a v2 option.
- Acceptance check: all-core Triad within 15% of the reference STREAM benchmark on two reference machines (one Linux x86\_64, one Apple Silicon).

### API

```rust
pub trait Benchmark {
    type Config;
    type Output: Serialize;
    fn name(&self) -> &'static str;
    fn run(&self, cfg: &Self::Config, ctx: &BenchContext) -> Result<Self::Output, BenchError>;
}

pub struct MemBandwidth;
pub struct MemBandwidthConfig {
    pub threads: ThreadMode,          // Single | All | Both (default) | Exact(u32)
    pub working_set_bytes: Option<u64>,
    pub max_duration: Duration,       // default 2 s
    pub kernels: Vec<Kernel>,         // default [Read, Copy, Triad]
}

// In hwdyno-core, so MemoryInfo can hold it:
pub struct BandwidthResult { pub runs: Vec<KernelRun>, pub working_set_bytes: u64 }
pub struct KernelRun { pub kernel: Kernel, pub threads: u32, pub passes: u32,
                       pub best_gbps: f64, pub median_gbps: f64, pub cv_percent: f64 }
```

The `Benchmark` trait is the extension point for v2 compute benchmarks; v1 has one implementation.

## CLI (hwdyno-cli)

The `hwdyno` binary is a thin layer over the three libraries: argument parsing with `clap`, human tables, and JSON. It contains no detection or benchmark logic.

### Commands

| Command | Does | Typical time |
| --- | --- | --- |
| `hwdyno probe` | Hardware inventory only | Under 1 s |
| `hwdyno bench mem` | Memory bandwidth benchmark | About 2 s |
| `hwdyno report` | Probe plus memory benchmark in one profile | About 3 s |
| `hwdyno schema` | Print the JSON Schema for the profile | Instant |

### Flags

| Flag | Applies to | Meaning |
| --- | --- | --- |
| `--json` | probe, bench, report | Print the `HardwareProfile` (or bench result) as JSON to stdout |
| `--sources` | probe, report | Show each value's source in human output |
| `--no-gpu` | probe, report | Skip GPU detection |
| `--no-fallback` | probe, report | Use native GPU APIs only, never CLI tools |
| `--threads single\|all\|both\|N` | bench mem, report | Thread mode; default `both` |
| `--duration 2s` | bench mem, report | Time budget per kernel and thread mode |
| `--size 512M` | bench mem, report | Working set per kernel |
| `--no-color` | all | Plain output; `NO_COLOR` is honoured too |
| `-v` | all | Print notes at info level, not just warnings |

### Output rules

- Human output shows sizes in GiB with one decimal and bandwidth in GB/s, and labels both units.
- Each value can show its source with `--sources`, for example `RAM 64.0 GiB (sysinfo)`.
- Notes print last, warnings first.
- JSON goes to stdout; notes and progress go to stderr, so `hwdyno report --json | jq` always works.

### Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success, possibly with notes |
| 1 | Usage error |
| 2 | Benchmark could not run (too little memory, interrupted) |

## Errors, notes and degradation

Detection degrades to notes; only benchmarks and the CLI return errors. A partial profile is always more useful than none.

| Situation | Behaviour | Note level |
| --- | --- | --- |
| NVML library not found | Try `nvidia-smi`; if absent, no NVIDIA GPUs | Info |
| `nvidia-smi` present but fails or times out | Skip NVIDIA, keep everything else | Warning |
| CLI output does not parse | Skip that backend; include the first 200 bytes of output in the note | Warning |
| sysfs file unreadable (permissions, container) | Leave the field `None` | Info |
| Physical core count unknown (VM) | `physical_cores: None` | Info |
| Working set under 64 MiB | Benchmark returns `BenchError::InsufficientMemory` | Error |
| Debug build running a benchmark | Run anyway | Warning |

### Error types

```rust
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum GpuError {
    #[error("library not available: {0}")] LibraryMissing(String),
    #[error("command failed: {tool}: {reason}")] Command { tool: String, reason: String },
    #[error("unexpected output from {tool}")] Parse { tool: String, snippet: String },
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BenchError {
    #[error("not enough free memory: need {needed} bytes, have {available}")] InsufficientMemory { needed: u64, available: u64 },
    #[error("allocation failed")] Allocation,
}
```

### Rules

- No `unwrap()` or `expect()` outside tests; Clippy enforces `unwrap_used` and `expect_used`.
- No panics across FFI boundaries; every `unsafe` block carries a `// SAFETY:` comment.
- Notes never contain secrets, usernames or full file paths under the home directory.

## Testing and CI

Parsers and merge logic are tested from fixtures on every OS; real detection runs as smoke tests on each CI runner. Line coverage of `hwdyno-core` and `hwdyno-probe` parsers must stay at or above 80%.

### Test layers

| Layer | What | Tooling |
| --- | --- | --- |
| Unit | Parsers: text in, struct out | `#[test]`, fixtures under `crates/hwdyno-probe/tests/fixtures/` |
| Snapshot | Full `HardwareProfile` built from fixture seams | `insta` JSON snapshots |
| Property | Byte-size parsing, unit formatting, merge never loses a GPU | `proptest` |
| Schema | Generated schema matches `schema/hwdyno-profile.v1.json` | `schemars`, a test that diffs |
| Smoke | `hwdyno report --json` on the real runner parses back into `HardwareProfile` | CI step |
| Benchmark sanity | Bandwidth is above 1 GB/s and below 2,000 GB/s on CI runners | Ignored by default; `cargo test -- --ignored` |

### Fixtures

- Reused from llmcap (MIT) with attribution in `NOTICE`: `nvidia_smi_single.txt`, `nvidia_smi_multi.txt`, `nvidia_smi_unified.txt`, `rocm_smi_meminfo.json`, `rocm_smi_productname.json`, `sysctl_m2pro.txt`, `sysctl_m3max_wired.txt`, `sysctl_intel.txt`.
- New, captured by contributors: a sysfs tree for AMD and Intel DRM, DXGI adapter dumps as JSON, a `system_profiler` JSON, and `sysinfo` snapshots for a VM and an Apple laptop.
- `hwdyno probe --dump-fixtures DIR` (hidden flag) writes the raw outputs it saw, so bug reports come with fixtures.

### CI matrix (GitHub Actions)

| Job | Runners |
| --- | --- |
| `fmt` and `clippy -D warnings` | ubuntu-latest |
| Tests and smoke run | ubuntu-latest, ubuntu-24.04-arm, macos-latest, windows-latest |
| MSRV build (Rust 1.95) | ubuntu-latest |
| `cargo deny check` (licenses, advisories) | ubuntu-latest |
| `cargo doc` with `-D warnings` | ubuntu-latest |

GPU paths cannot be tested on hosted runners, so they rely on fixtures; a manual checklist in `CONTRIBUTING.md` covers real NVIDIA, AMD and Apple machines before each release.

## Dependencies, toolchain and lints

Versions are the latest stable releases on crates.io as of 2026-12-15; the workspace pins them in `[workspace.dependencies]`.

| Crate | Version | Minimum Rust | Used by | Purpose |
| --- | --- | --- | --- | --- |
| `serde` | 1.0.230 | 1.71 | core, all | Serialization |
| `serde_json` | 1.0.157 | 1.71 | probe, cli | JSON |
| `schemars` | 1.2.3 | 1.74 | core (optional) | JSON Schema |
| `thiserror` | 2.0.21 | 1.77 | probe, bench | Error types |
| `sysinfo` | 0.40.5 | 1.95 | probe | OS, CPU, RAM |
| `nvml-wrapper` | 0.13.0 | 1.60 | probe (`nvidia`) | NVIDIA GPUs |
| `windows` | 0.101.0 | 1.85 | probe (`dxgi`, Windows only) | DXGI |
| `libc` | 0.2.191 | 1.65 | probe (macOS only) | `sysctlbyname` |
| `clap` | 4.6.10 | 1.85 | cli | Arguments |
| `insta` | 1.49.0 | 1.66 | dev | Snapshots |
| `proptest` | 1.12.0 | 1.88 | dev | Property tests |

### Toolchain

- Edition 2024; `rust-version = "1.95"` in `[workspace.package]`, set by `sysinfo`.
- `rust-toolchain.toml` pins stable for contributors; CI also builds on 1.95.
- Release profile: `lto = "thin"`, `codegen-units = 1`, `strip = true` for the CLI.

### Workspace lints

```toml
[workspace.lints.rust]
unsafe_code = "deny"          # allowed per-module in ffi/ with #[allow] and SAFETY comments
missing_docs = "warn"

[workspace.lints.clippy]
pedantic = { level = "warn", priority = -1 }
unwrap_used = "deny"
expect_used = "deny"
```

### Supply chain

- `cargo deny` with an allow-list of licenses: MIT, Apache-2.0, BSD-2/3-Clause, ISC, Unicode-3.0, Zlib.
- Any new dependency needs a one-line justification comment in its `Cargo.toml`.

## Milestones

Eight milestones lead to release 0.1.0; each ends with a merged PR and green CI on all four runners.

Each milestone is broken into tasks with dependencies, a suggested model and a check in `docs/PLAN.md`.

1. **M0 Workspace scaffold.** Four crates, workspace lints, `rust-toolchain.toml`, CI matrix, `cargo deny`, LICENSE-MIT, LICENSE-APACHE, NOTICE.
   - Done when: `cargo test --workspace` passes on all runners with placeholder tests.
   - Learn: workspaces, `[workspace.dependencies]`, lint tables, GitHub Actions.
2. **M1 Core types.** All `hwdyno-core` types, `Sourced<T>`, serde round-trips, JSON Schema generation.
   - Done when: schema file is checked in and a drift test guards it.
   - Learn: serde attributes, generics, `#[non_exhaustive]`.
3. **M2 OS, CPU and RAM.** `SystemSource` trait, `sysinfo` implementation, SIMD detection, fixture implementation.
   - Done when: `hwdyno probe` prints OS, CPU and RAM on Linux, macOS and Windows runners.
   - Learn: trait objects vs generics, `cfg(target_arch)`.
4. **M3 Linux GPUs.** NVML, DRM sysfs for AMD and Intel, `nvidia-smi` and `rocm-smi` fallbacks, `CommandRunner` with timeouts.
   - Done when: all Linux GPU fixtures produce the expected snapshots.
   - Learn: runtime library loading, process spawning, parsing.
5. **M4 macOS and Windows GPUs.** `sysctlbyname` FFI, `system_profiler` fallback, DXGI enumeration, NVIDIA merge rule.
   - Done when: fixture snapshots pass and a manual run on one Mac and one Windows PC matches the hardware.
   - Learn: `unsafe` FFI with SAFETY arguments, COM through the `windows` crate.
6. **M5 Memory benchmark.** Read, Copy, Triad; thread modes; first-touch allocation; statistics.
   - Done when: all-core Triad is within 15% of STREAM on both reference machines, with CV under 10%.
   - Learn: `std::thread::scope`, barriers, `black_box`, measurement error.
7. **M6 CLI.** `probe`, `bench mem`, `report`, `schema`; table and JSON output; exit codes.
   - Done when: `hwdyno report --json | jq .` works on all runners.
   - Learn: `clap` derive, stdout vs stderr discipline.
8. **M7 Release 0.1.0.** README with sample outputs, rustdoc for every public item, `CHANGELOG.md`, crates.io publish in dependency order (core, probe, bench, cli).
   - Done when: `cargo install hwdyno-cli` works on a clean machine.
   - Learn: semver, publishing a multi-crate workspace.

## Open questions and v2 roadmap

Six questions remain open; each must be settled before the milestone named and recorded in the decision log.

- [x] Where does the repository live (personal GitHub account or an organization), and is crates.io publishing a goal for 0.1.0? Before M0.
- [x] `sysinfo` has no cache sizes, NUMA node count or performance/efficiency core split. Add small native readers in v1, or defer to v2? Before M2.
- [x] Does Intel's `xe` driver expose discrete VRAM in sysfs reliably enough to support Arc GPUs in v1? Before M3.
- [ ] Should probe ship an optional `specdb` feature with spec-sheet bandwidth for known GPUs and Apple chips, tagged `Source::SpecSheet`? Before M4.
- [ ] Should a facade crate named `hwdyno` re-export the three libraries for one-line use? Before M7.
- [x] Should benchmarks expose a cancel token for embedding in GUIs and servers? Before M5.

### v2 candidates

| Area | Item |
| --- | --- |
| Memory | Latency by pointer chasing, per cache level |
| Memory | Thread pinning and per-NUMA-node results |
| CPU | GFLOPS per core and all cores, scalar vs SIMD |
| GPU | Compute and bandwidth benchmarks through `wgpu` |
| Detection | Cache hierarchy and topology |
| Platforms | Windows on ARM, Linux ARM boards such as Raspberry Pi |
| Storage | Sequential and random disk I/O |
