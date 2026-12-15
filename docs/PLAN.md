# hwdyno task plan v1

Status as of 2026-12-16: M0 and M1 complete. D2, D3, D5 decided. Next: tracks M2 (T2.1), M3 (T3.1), M5 (T5.1) in parallel. Spec: `docs/SPEC.md`.

## How to use this plan

- Work one task per session, in ID order unless `Depends` says otherwise.
- Tick `[x]` when the task's "Done when" check passes, and add the date.
- `D` tasks are decisions for the user. Ask them interactively (options with pros and cons, recommended first), then record the answer under the task and in the spec's decision log.
- Model column follows the route-task workflow: **Haiku** for scaffolding, fixtures, running tests and mechanical cleanup; **Sonnet** to plan and implement; **Opus** only for a narrowly described hard problem, then back to Sonnet.
- For any task marked "plan first", produce a plan of at most 10 lines and the minimum file list, and wait for approval before editing.

## M0 Workspace scaffold

- [x] **D1** (2026-12-15) Decide: repository location (personal GitHub or an organization) and whether 0.1.0 is published to crates.io. Owner: user. Blocks T0.2.
- [x] **T0.2** (2026-12-15) Root `Cargo.toml`: members, `[workspace.package]` (edition 2024, `rust-version = "1.95"`, `license = "MIT OR Apache-2.0"`), `[workspace.dependencies]` pinned to spec versions, `[workspace.lints]` from the spec. Model: Haiku. Done when: `cargo metadata` succeeds.
- [x] **T0.3** (2026-12-15) Four crate skeletons (`hwdyno-core`, `hwdyno-probe`, `hwdyno-bench` libs; `hwdyno-cli` with `[[bin]] name = "hwdyno"`), each with `lints.workspace = true` and a placeholder test. Depends: T0.2. Model: Haiku. Done when: `cargo test --workspace` passes locally.
- [x] **T0.4** (2026-12-15) `rust-toolchain.toml` (stable), release profile (`lto = "thin"`, `codegen-units = 1`, `strip = true`), `.gitignore`. Model: Haiku. Done when: `cargo build --release` succeeds.
- [x] **T0.5** (2026-12-15) `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE` (attribution for fixtures reused from llmcap, MIT), README stub. Model: Haiku. Done when: files exist and README links the spec.
- [x] **T0.6** (2026-12-15) `.github/workflows/ci.yml`: fmt, clippy `-D warnings`, tests on ubuntu-latest, ubuntu-24.04-arm, macos-latest, windows-latest, MSRV 1.95 build, `cargo doc -D warnings`. Depends: T0.3. Model: Sonnet. Done when: all jobs green on the first PR.
- [x] **T0.7** (2026-12-15) `deny.toml` with the spec's license allow-list, plus a `cargo deny check` CI job. Model: Haiku. Done when: job green.

## M1 Core types (`hwdyno-core`)

- [x] **T1.1** (2026-12-15) `Source` enum (serde tag `kind`, snake_case, `#[non_exhaustive]`) and `Sourced<T>`. Model: Sonnet. Done when: round-trip test passes.
- [x] **T1.2** (2026-12-15) `OsInfo`, `OsFamily`, `Arch`, `CpuInfo`, `SimdFeature`, `MemoryInfo`, `GpuInfo`, `GpuVendor`, `GpuKind`, `Note`, `NoteLevel`. Depends: T1.1. Model: Sonnet. Done when: every type derives `Serialize`, `Deserialize`, `Debug`, `Clone`; rustdoc on every public item.
- [x] **T1.3** (2026-12-15) `BandwidthResult`, `KernelRun`, `Kernel`. Model: Sonnet. Done when: round-trip test passes.
- [x] **T1.4** (2026-12-15) `HardwareProfile` and `pub const SCHEMA_VERSION: u32 = 1`. Depends: T1.2, T1.3. Model: Sonnet. Done when: a hand-written JSON example deserializes.
- [x] **T1.5** (2026-12-15) Property tests: any `HardwareProfile` survives a JSON round trip. Model: Haiku. Done when: `cargo test -p hwdyno-core` passes.
- [x] **T1.6** (2026-12-16) `schemars` feature, checked-in `schema/hwdyno-profile.v1.json`, drift test that fails when the schema changes. Model: Sonnet. Done when: editing a field without regenerating the file fails the test.

## M2 OS, CPU and RAM (`hwdyno-probe`)

- [x] **D2** (2026-12-16) Decide: add native readers for cache sizes, NUMA node count and performance/efficiency cores in v1, or defer to v2 (sysinfo lacks them). Owner: user. Blocks T2.1.
- [ ] **T2.7** Native readers chosen in D2: cache sizes, NUMA node count, performance/efficiency core split on Linux (sysfs), macOS (sysctl) and Windows (`GetLogicalProcessorInformationEx`), plus new optional `CpuInfo` fields in core (no `schema_version` bump). Plan first; spec data model updated before code. Depends: T2.1. Model: Sonnet; Opus narrow review of the Windows unsafe code. Done when: fixtures for all three OSes pass and a missing reader yields `None` plus an info note.
- [ ] **T2.1** `SystemSource` trait and `SystemSnapshot` struct. Plan first. Model: Sonnet. Done when: trait compiles with a stub impl.
- [ ] **T2.2** sysinfo implementation with a minimal `RefreshKind`. Depends: T2.1. Model: Sonnet. Done when: runs in under 300 ms on a laptop.
- [ ] **T2.3** SIMD detection with `is_x86_feature_detected!` and `is_aarch64_feature_detected!`, `cfg(target_arch)`-gated. Model: Sonnet. Done when: tests compile on x86_64 and arm64 runners.
- [ ] **T2.4** Fixture `SystemSource` loaded from JSON, plus two snapshots (Linux VM, Apple laptop). Model: Haiku. Done when: fixtures load in tests.
- [ ] **T2.5** `Probe::new().detect()` assembling OS, CPU, RAM and notes; never panics. Depends: T2.2 to T2.4. Model: Sonnet. Done when: insta snapshot from fixtures passes.
- [ ] **T2.6** Temporary `hwdyno probe` text output for CI smoke runs. Model: Sonnet. Done when: CI prints OS, CPU and RAM on all four runners.

## M3 Linux GPUs

- [x] **D3** (2026-12-16) Decide: support Intel Arc discrete VRAM via `xe` driver sysfs in v1? Owner: user. Blocks T3.7.
- [ ] **T3.1** `CommandRunner` trait plus std implementation with a 5-second timeout that kills the child. Plan first. Model: Sonnet. Done when: a test with a sleeping command times out cleanly.
- [ ] **T3.2** `FileReader` trait plus a fixture implementation rooted at a directory. Model: Sonnet. Done when: reads a fake `/sys` tree in tests.
- [x] **T3.3** (2026-12-16) Copy llmcap fixtures (`nvidia_smi_*.txt`, `rocm_smi_*.json`, `sysctl_*.txt`) into `crates/hwdyno-probe/tests/fixtures/`; update NOTICE. Model: Haiku. Done when: files present with attribution.
- [ ] **T3.4** `parse_nvidia_smi_csv` (name, memory total, used, driver). Depends: T3.3. Model: Sonnet. Done when: single, multi and unified fixtures parse.
- [ ] **T3.5** `GpuApi` trait and NVML backend via `nvml-wrapper` behind the `nvidia` feature. Model: Sonnet. Done when: missing library becomes an info note, not an error.
- [ ] **T3.6** AMD: DRM sysfs reader (`vendor`, `mem_info_vram_total`, `mem_info_vram_used`) and `rocm-smi` JSON fallback parser. Model: Sonnet. Done when: sysfs tree and rocm fixtures produce expected GPUs.
- [ ] **T3.7** Intel: DRM sysfs, integrated GPUs as kind `Integrated` with no VRAM. Depends: D3. Model: Sonnet. Done when: fixture passes.
- [ ] **T3.8** GPU orchestration: native first, CLI fallback, notes on failure, sort by PCI bus. Depends: T3.4 to T3.7. Model: Sonnet. Done when: `--no-fallback` path and fallback path both tested.
- [ ] **T3.9** insta snapshots for every Linux GPU fixture. Model: Haiku. Done when: `cargo test -p hwdyno-probe` passes.

## M4 macOS and Windows GPUs

- [ ] **D4** Decide: ship an optional `specdb` feature with spec-sheet bandwidth (`Source::SpecSheet`)? Owner: user. Before T4.2.
- [ ] **T4.1** Safe `sysctlbyname` wrapper over `libc`, `// SAFETY:` on every unsafe block. Model: Sonnet; then Opus for a narrow review of the unsafe code only. Done when: reads `hw.memsize` on macos-latest.
- [ ] **T4.2** Apple GPU: unified memory from `hw.memsize`, `iogpu.wired_limit_mb` when set, chip from `machdep.cpu.brand_string`; `parse_sysctl` tests on fixtures. Depends: T4.1. Model: Sonnet. Done when: M2 Pro and M3 Max fixtures pass.
- [ ] **T4.3** `system_profiler SPDisplaysDataType -json` fallback parser for GPU core count. Model: Sonnet. Done when: captured JSON fixture parses.
- [ ] **T4.4** DXGI enumeration via the `windows` crate (`EnumAdapters1`, skip software adapters). Plan first. Model: Sonnet; then Opus for a narrow COM and unsafe review. Done when: lists adapters on windows-latest.
- [ ] **T4.5** Windows merge rule: NVML wins for vendor `0x10DE`; `vram_used_bytes` only from NVML or `nvidia-smi`. Model: Sonnet. Done when: merge unit tests pass.
- [ ] **T4.6** DXGI adapter fixtures as JSON plus snapshots. Model: Haiku. Done when: snapshots pass on every OS.
- [ ] **T4.7** Manual check on one Mac and one Windows PC; record results in the `CONTRIBUTING.md` release checklist. Owner: user. Done when: reported values match the hardware.

## M5 Memory benchmark (`hwdyno-bench`)

- [x] **D5** (2026-12-16) Decide: should benchmarks accept a cancel token? Owner: user. Blocks T5.1.
- [x] **T5.1** (2026-12-16) `Benchmark` trait, `BenchContext`, `BenchError`. Model: Sonnet. Done when: compiles with a dummy benchmark.
- [x] **T5.2** (2026-12-16) Working-set sizing: 512 MiB per kernel, capped at a quarter of available RAM, refuse under 64 MiB. Model: Sonnet. Done when: unit tests cover all three branches.
- [x] **T5.3** (2026-12-16) Harness: per-thread first-touch allocation, barrier start, `std::thread::scope`, `Instant` timing. Plan first. Model: Sonnet. Done when: single and all-thread modes run.
- [x] **T5.4** (2026-12-16) Read, Copy and Triad kernels with `std::hint::black_box`; confirm vectorized code with `cargo asm` or `objdump`. Model: Sonnet. Done when: release build shows SIMD loads in the hot loop.
- [x] **T5.5** (2026-12-16) Statistics (best, median, coefficient of variation) and notes for CV above 10% and debug builds. Model: Sonnet. Done when: unit tests on synthetic timings pass.
- [ ] **T5.6** Validate against STREAM on two reference machines (Linux x86_64, Apple Silicon): all-core Triad within 15%, CV under 10%. Model: Sonnet; Opus only if it misses ("explain why Triad is N% below STREAM; three hypotheses, minimum files"). Done when: results recorded in `docs/validation.md`.
- [x] **T5.7** (2026-12-16) `#[ignore]` sanity test: bandwidth between 1 and 2,000 GB/s. Model: Haiku. Done when: `cargo test -- --ignored` passes on CI.

## M6 CLI (`hwdyno-cli`)

- [ ] **T6.1** clap derive: `probe`, `bench mem`, `report`, `schema` and all flags from the spec. Model: Sonnet. Done when: `hwdyno --help` matches the spec table.
- [ ] **T6.2** Human output: GiB with one decimal, GB/s, `--sources`, `--no-color` and `NO_COLOR`. Model: Sonnet. Done when: insta snapshots of rendered output pass.
- [ ] **T6.3** JSON to stdout, notes and progress to stderr, exit codes 0, 1 and 2. Model: Sonnet. Done when: `hwdyno report --json | jq .` works.
- [ ] **T6.4** Hidden `--dump-fixtures DIR` that writes raw tool outputs. Model: Sonnet. Done when: dumped files reload as fixtures.
- [ ] **T6.5** CI smoke step: `hwdyno report --json` parses back into `HardwareProfile` on all runners. Model: Haiku. Done when: CI green.

## M7 Release 0.1.0

- [ ] **D6** Decide: publish a facade crate `hwdyno` that re-exports the libraries? Owner: user. Before T7.4.
- [ ] **T7.1** Rustdoc for every public item; `cargo doc -D warnings` clean. Model: Sonnet. Done when: CI doc job green.
- [ ] **T7.2** README with sample outputs from Linux, macOS and Windows. Model: Sonnet. Done when: README reviewed by the user.
- [ ] **T7.3** `CHANGELOG.md` and version 0.1.0 across crates. Model: Haiku. Done when: versions consistent.
- [ ] **T7.4** `cargo publish --dry-run` in order core, probe, bench, cli; the user runs the real publish. Owner: user. Done when: all four on crates.io (if D1 says publish).
- [ ] **T7.5** `cargo install hwdyno-cli` on a clean machine. Model: Haiku. Done when: `hwdyno report` runs.

## Decisions recorded

(Add each D-task answer here with its date.)

- **D1** (2026-12-15): repository on the user's personal GitHub account; 0.1.0 is published to crates.io (T7.4 runs the real publish).
- **D2** (2026-12-16): add native readers for cache sizes, NUMA node count and the performance/efficiency core split in v1; tracked as T2.7.
- **D3** (2026-12-16): no Intel Arc VRAM in v1; Intel GPUs are listed with `vram_total_bytes: None` and an info note.
- **D5** (2026-12-16): benchmarks take a cancel token, an `Arc<AtomicBool>` in `BenchContext`, checked between passes; cancellation returns `BenchError::Cancelled`.
- **Spec clarification** (2026-12-16): `working_set_bytes` is the total of one kernel's arrays. Under 64 MiB the library returns `BenchError::InsufficientMemory` and the CLI reports a warning note.
