# Every number has a source: provenance, seams and fixtures

> **Status: early development.** The data model (`hwdyno-core`) exists and is what the code excerpts below come from. Detection (`hwdyno-probe`), the benchmark and the CLI are designed in [docs/SPEC.md](../SPEC.md) but not implemented. Everything about detection order, the testing seams and `Probe::detect` is therefore **the design**, not shipped behaviour. hwdyno is not on crates.io yet; a 0.1.0 publish is planned.

Two machines can both report "16 GiB of VRAM" and mean very different things. One number came from the driver's own library. The other was scraped from the output of a command-line tool, and a third was typed in by a user. A consumer deciding whether a model fits deserves to know which is which.

hwdyno's answer is to attach provenance to every value. This post explains how that is modelled, what the rules around it are, how detection is designed to degrade gracefully, and how four small traits make all of it testable on any OS.

## `Sourced<T>`: a value and where it came from

The wrapper is two fields:

```rust
pub struct Sourced<T> {
    pub value: T,
    pub source: Source,
}
```

And `Source` is a closed-for-now list of mechanisms:

```rust
#[non_exhaustive]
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

(Derives and doc comments omitted; the real definitions are in `crates/hwdyno-core/src/source.rs`.)

Some variants carry detail. `Sysfs` records which file was read, `Cli` records which tool, and `Measured` records which benchmark. `Override` is for values a user supplied to replace detection.

The serde attributes give a readable JSON shape. Here is an excerpt from the example profile in the test fixtures, a hand-written file rather than output from a real machine:

```json
"gpus": [
  {
    "name": { "value": "NVIDIA GeForce RTX 3080", "source": { "kind": "nvml" } },
    "vendor": "nvidia",
    "pci_vendor_id": 4318,
    "kind": "discrete",
    "vram_total_bytes": { "value": 10737418240, "source": { "kind": "nvml" } },
    "usable_limit_bytes": null,
    "driver_version": { "value": "550.54.14", "source": { "kind": "cli", "tool": "nvidia-smi" } }
  }
]
```

Two things stand out. First, the same GPU has values from two different sources: the name and VRAM came from NVML, and the driver version from `nvidia-smi`. Provenance is per value, not per device. Second, `usable_limit_bytes` is `null`. That field exists for cases like Apple's `iogpu.wired_limit_mb` and is simply unknown here.

Why tag with `kind`? An internally tagged enum keeps variants with and without payloads in the same flat shape: `{ "kind": "dxgi" }` and `{ "kind": "sysfs", "path": "..." }`. Consumers in any language can read it without special cases.

## The rules of the data model

The spec locks a handful of rules, and each one exists to prevent a specific class of bug.

**`Option` means unknown. Zero is a real zero.** If hwdyno cannot determine a value, the field is `None` and serializes as `null`. A swap size of `0` means the machine has no swap. A VM that cannot report physical cores gives `physical_cores: None`, not `0`. Mixing the two would make "unknown" look like a measurement, and a consumer dividing by it or comparing against it would draw the wrong conclusion.

**Units are bytes and MHz.** All sizes are `u64` bytes, all frequencies are MHz, bandwidth is decimal GB/s. There are no GiB floats in the data model. Formatting is the CLI's job, so the data never carries rounding error and never forces a consumer to guess whether "16" means GB or GiB.

**All enums are `#[non_exhaustive]`.** `Source`, `GpuVendor`, `GpuKind`, `OsFamily`, `Arch`, `SimdFeature`, `NoteLevel` and `Kernel` can all grow. Downstream `match` expressions must include a wildcard arm, so adding a new vendor or source later is not a breaking change.

**`schema_version` only increments on a breaking JSON change.** The profile carries `schema_version` (currently `1`), and adding an optional field does not bump it. The design also includes an optional `schemars` feature that generates a JSON Schema, with CI checking it into `schema/hwdyno-profile.v1.json` and failing on drift. That drift check is still an open task in the plan.

Taken together, a profile is a versioned contract. A consumer can check `schema_version`, ignore fields it does not know, and treat `null` honestly.

## Never panic: failures become notes

The profile ends with a list of notes:

```rust
pub struct Note { pub level: NoteLevel, pub component: String, pub message: String }
```

The design's most important behavioural invariant is that the entry point never fails:

```rust
let profile = hwdyno_probe::Probe::new().detect();   // never panics, never returns Err
```

This is the planned API, not working code today. Detection degrades through notes instead of errors. From the spec's degradation table:

| Situation | Behaviour | Note level |
| --- | --- | --- |
| NVML library not found | Try `nvidia-smi`; if absent, no NVIDIA GPUs | Info |
| `nvidia-smi` present but fails or times out | Skip NVIDIA, keep everything else | Warning |
| CLI output does not parse | Skip that backend; include the first 200 bytes of output in the note | Warning |
| sysfs file unreadable | Leave the field `None` | Info |

A partial profile is always more useful than none. The scheduler that only needed RAM should not fail because a GPU tool timed out.

## Detection order: native first, CLI as fallback

GPU detection follows one policy: use a native API first because it gives accurate VRAM, and fall back to a CLI tool where libraries are missing. Each backend runs only where it applies.

```mermaid
flowchart TD
    START["Detect GPUs"] --> OS{"Which OS?"}

    OS -- Linux --> LN["NVML via nvml-wrapper"]
    LN -- ok --> LNOK["NVIDIA GPUs found"]
    LN -- fails --> LS["nvidia-smi CSV"]
    LS -- ok --> LNOK
    LS -- fails --> LNOTE["Add note"]
    OS -- Linux --> LD["DRM sysfs: AMD vendor 0x1002, Intel 0x8086"]
    LD -- AMD unreadable --> LR["rocm-smi JSON"]
    LD -- ok --> LDOK["AMD and Intel GPUs found"]
    LR -- fails --> LNOTE

    OS -- macOS --> MS["sysctl: hw.memsize, iogpu.wired_limit_mb"]
    MS --> MP["system_profiler JSON for GPU core count"]

    OS -- Windows --> WD["DXGI EnumAdapters1, skip software adapters"]
    OS -- Windows --> WN["NVML for NVIDIA"]
    WN -- ok --> WM["Merge: drop DXGI adapters with vendor 0x10DE"]
    WN -- fails --> WS["nvidia-smi"]
    WD --> WM
    WS --> WM
```

A few merging rules from the spec are worth spelling out:

- On Windows, NVML wins for NVIDIA cards. DXGI adapters with vendor `0x10DE` are dropped when NVML succeeded, so the same card is not listed twice.
- DXGI's `QueryVideoMemoryInfo` reports this process's usage, not the card's. So on Windows, `vram_used_bytes` comes only from NVML or `nvidia-smi`.
- Intel integrated GPUs report kind `Integrated` with no VRAM, which is why the example fixture has `null` there.
- GPUs are sorted by PCI bus order where known, else by detection order.

## Testing seams: all I/O behind four traits

How do you test Windows DXGI logic on a Linux CI runner, or AMD sysfs parsing on a laptop with no AMD card? By never letting detection logic touch the real world directly. The design routes all I/O through four traits, each with a real and a fixture implementation:

```rust
pub trait SystemSource { fn snapshot(&self) -> SystemSnapshot; }
pub trait CommandRunner { fn run(&self, prog: &str, args: &[&str], timeout: Duration) -> io::Result<String>; }
pub trait FileReader { fn read_to_string(&self, path: &Path) -> io::Result<String>; fn read_dir(&self, path: &Path) -> io::Result<Vec<PathBuf>>; }
pub trait GpuApi { fn nvidia(&self) -> Result<Vec<RawGpu>, GpuError>; fn dxgi(&self) -> Result<Vec<RawGpu>, GpuError>; }
```

```mermaid
classDiagram
    class SystemSource {
        <<trait>>
        snapshot() SystemSnapshot
    }
    class CommandRunner {
        <<trait>>
        run(prog, args, timeout) io_Result
    }
    class FileReader {
        <<trait>>
        read_to_string(path)
        read_dir(path)
    }
    class GpuApi {
        <<trait>>
        nvidia() Vec_RawGpu
        dxgi() Vec_RawGpu
    }
    class SysinfoSource
    class FixtureSystemSource
    class StdCommandRunner
    class FixtureCommandRunner
    class StdFileReader
    class FixtureFileReader
    class NativeGpuApi
    class FixtureGpuApi

    SystemSource <|.. SysinfoSource : real
    SystemSource <|.. FixtureSystemSource : fixture JSON
    CommandRunner <|.. StdCommandRunner : real, 5 s timeout
    CommandRunner <|.. FixtureCommandRunner : captured output
    FileReader <|.. StdFileReader : real
    FileReader <|.. FixtureFileReader : fake sys tree
    GpuApi <|.. NativeGpuApi : NVML and DXGI
    GpuApi <|.. FixtureGpuApi : JSON dumps
```

The class names for the implementations are illustrative. The spec fixes the four trait names and says each has a real and a fixture implementation, and the plan mentions a fixture `FileReader` rooted at a directory. Treat the exact type names as not final.

The second half of the strategy is that parsers are pure functions from text to structs, for example `parse_nvidia_smi_csv`, `parse_rocm_smi_json` and `parse_sysctl`. A captured `nvidia-smi` output in a fixture file tests the parser on any OS. External commands get a 5-second default timeout, so a hung tool becomes a warning instead of a hung program.

Here is how a single `detect` call is designed to use the seams:

```mermaid
sequenceDiagram
    participant C as Caller
    participant P as Probe
    participant S as SystemSource
    participant G as GpuApi
    participant R as CommandRunner
    participant F as FileReader

    C->>P: detect
    P->>S: snapshot
    S-->>P: OS, CPU, RAM
    P->>G: nvidia
    alt NVML available
        G-->>P: Vec of RawGpu
    else library missing
        G-->>P: Err LibraryMissing
        P->>R: run nvidia-smi, 5 s timeout
        R-->>P: CSV text or io error
        Note over P: parse, or add a note
    end
    P->>F: read_dir and read_to_string for DRM sysfs
    F-->>P: file contents
    P->>P: merge, sort, collect notes
    P-->>C: HardwareProfile, never Err
```

The profile that comes back can then be compared with an `insta` snapshot. A test builds a `Probe` from fixture seams, calls `detect`, and snapshots the JSON. Real detection is exercised separately as a smoke test on each CI runner. GPU paths cannot run on hosted runners, which is exactly why fixtures matter.

## Tutorial: how you would add a new GPU vendor

This is how a new vendor would go in, following the spec's structure. It is a recipe for the design; none of the probe code exists yet.

1. **Add the enum variant.** `GpuVendor` is `#[non_exhaustive]`, so a new variant, or `GpuVendor::Other(u16)` with the PCI vendor id, is not a breaking change in `hwdyno-core`. Add a `Source` variant only if the mechanism is new.
2. **Capture fixtures first.** Collect the raw output: a sysfs tree, a tool's stdout, or a DXGI dump as JSON. The planned `hwdyno probe --dump-fixtures DIR` flag exists to make bug reports arrive with these.
3. **Write a pure parser.** Text in, `Vec<RawGpu>` out, with a unit test per fixture. Failure returns `GpuError::Parse` with a snippet.
4. **Read through the seams.** Use `FileReader` for sysfs or `CommandRunner` for a tool. Never call `std::fs` or `std::process` directly.
5. **Place it in the order.** Decide the native source, then the fallback, and add it to the GPU orchestration. Decide any merge rule so the card is not listed twice.
6. **Turn failure into notes.** Missing library is `Info`; failing tool or unparseable output is `Warning`. Do not return an error from detection.
7. **Snapshot it.** Add an `insta` snapshot built from fixture seams, and a property test that the merge never loses a GPU.
8. **Respect the lints.** No `unwrap()` or `expect()` outside tests, and a `// SAFETY:` comment on any `unsafe` block.

The common thread is that the real world appears only at the edges, and everything between is plain text and plain structs.

## What's next

With the model and seams in place, the last post, [Measuring memory bandwidth honestly in Rust](03-measuring-memory-bandwidth.md), looks at the other half of hwdyno: the STREAM-style benchmark, how the working set is sized, how threads are synchronized, and what makes a bandwidth number trustworthy.
