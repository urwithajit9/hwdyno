# hwdyno

Cross-platform hardware capability detection (OS, CPU, RAM, GPUs and VRAM) and a measured memory-bandwidth benchmark, for Linux, macOS (Apple Silicon) and Windows.

Status: early development (milestone M0, workspace scaffold). Nothing is usable yet.

- Specification: [docs/SPEC.md](docs/SPEC.md)
- Task plan: [docs/PLAN.md](docs/PLAN.md)

## Workspace

| Crate | Purpose |
| --- | --- |
| `hwdyno-core` | Plain serde types, no I/O |
| `hwdyno-probe` | Hardware detection |
| `hwdyno-bench` | Memory bandwidth benchmark |
| `hwdyno-cli` | The `hwdyno` binary |

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
