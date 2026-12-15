# CLAUDE.md: working on hwdyno

hwdyno is a Rust workspace for hardware capability detection (OS, CPU, RAM, GPUs) and a measured memory-bandwidth benchmark, on Linux, macOS (Apple Silicon) and Windows. It is a learning project that will be reused by later projects, so clarity and tests matter more than speed.

## Source of truth

- `docs/SPEC.md`: what to build. Its **Decision log** is locked; change it only through a new decision the user makes.
- `docs/PLAN.md`: what to do next. Tasks `T*` are work, tasks `D*` are user decisions.
- If the spec and the code disagree, stop and ask. Do not silently change either.

## Workspace map

- `crates/hwdyno-core`: plain serde types only (`HardwareProfile`, `Sourced<T>`, `Source`, `BandwidthResult`). No I/O, no platform code.
- `crates/hwdyno-probe`: detection. sysinfo for OS, CPU and RAM; NVML, DRM sysfs, sysctl and DXGI for GPUs; CLI tools (`nvidia-smi`, `rocm-smi`, `system_profiler`) as fallback.
- `crates/hwdyno-bench`: memory bandwidth (Read, Copy, Triad), single-thread and all-core.
- `crates/hwdyno-cli`: binary `hwdyno`; clap, formatting, JSON. No detection or benchmark logic.
- Dependencies point toward `hwdyno-core` only. Never make core depend on another crate.

## Commands

- Crate-scoped first: `cargo check -p <crate>`, `cargo test -p <crate>`, `cargo clippy -p <crate> -- -D warnings`.
- Workspace-wide only before finishing a task: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`.
- Snapshots: `cargo insta review` (never accept snapshots blindly; show the diff to the user).
- Benchmarks always in release: `cargo run --release -p hwdyno-cli -- bench mem`.

## Invariants (do not break without a recorded decision)

1. Detection never panics and never returns `Err`; failures become `Note`s.
2. Every reported value is `Sourced<T>` with an honest `Source`.
3. `Option` means unknown; zero is a real zero. Units are bytes and MHz in data; GiB and GB/s only in CLI output.
4. All I/O goes through `SystemSource`, `CommandRunner`, `FileReader` and `GpuApi`, so parsers are tested from fixtures on any OS.
5. No `unwrap()` or `expect()` outside tests. Every `unsafe` block has a `// SAFETY:` comment.
6. JSON to stdout, notes and progress to stderr.
7. New runtime dependencies need a one-line justification comment in `Cargo.toml` and must pass `cargo deny`.
8. Minimum Rust 1.95, edition 2024. Do not use features newer than the MSRV.

## How to work

- Read `docs/PLAN.md` first, then only the spec sections the current task needs.
- One task per session. For tasks marked "plan first": plan of at most 10 lines plus the minimum file list, then wait for approval.
- Never read a whole directory unless asked; search before exploring.
- Use the model suggested in the plan: Haiku subagents for scaffolding, fixtures and test runs; Sonnet to implement; Opus only for a narrowly described hard problem.
- When a task needs a decision, ask interactively: options with benefits and drawbacks, recommended first, last option "write your own". Record the answer in `docs/PLAN.md` under "Decisions recorded" and in the spec's decision log.
- When a task finishes, tick it in `docs/PLAN.md` with the date.

## Git

- Do not run git commands. When changes are ready, print the exact commands: `git checkout -b <branch>` from `main`, `git add`, `git commit -m "<conventional commit>"`, `git push -u origin <branch>`, then the PR title and body (summary, rationale, how to verify), then cleanup commands for after the merge.
- The GitHub CLI (`gh`) is not used in this project. Repositories, PRs and merges are handled in the GitHub web interface, so never suggest `gh` commands; give the PR title and body as text to paste into the web form.
- No Claude attribution anywhere: no `Co-Authored-By`, no session trailers, no "Generated with" lines in commits or PRs.

## Ending a session

Finish with a compact handoff: current goal, tasks completed, files changed, failing tests or open issues, next task ID.
