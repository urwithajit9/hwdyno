# Know your machine: why hwdyno measures instead of guessing

> **Status: early development.** The data model (`hwdyno-core`) exists. Detection (`hwdyno-probe`), the memory benchmark (`hwdyno-bench`) and the CLI (`hwdyno-cli`) are designed in [docs/SPEC.md](../SPEC.md) but not implemented yet. This post describes the design, so planned parts are written in the future tense. Nothing here is published on crates.io yet; a 0.1.0 publish is planned.

Software that sizes its own work needs to know what machine it is on. A local LLM runtime has to pick a model size and quantization. A job scheduler has to decide whether a task fits. A CI pipeline has to skip a test that needs 24 GiB of VRAM. A game has to choose texture settings.

Every one of these projects asks the same few questions: how much RAM is free, how much GPU memory exists, and how fast can memory actually move data? Today each project answers them with its own fragile detection code. hwdyno is an attempt to write that code once, test it properly, and make it honest about what it knows.

## The problem: three numbers that are harder than they look

### RAM is the easy one

Total and available RAM come from the operating system, and a crate like `sysinfo` already wraps them. The only trap is the word "available". On Linux the right field is `MemAvailable`, not "free", because the kernel keeps caches it can drop on demand. hwdyno's design uses `sysinfo` for this and records that it did.

### GPU memory depends on the platform

"How much VRAM do I have?" has a different answer path on every OS:

- **NVIDIA** cards report name, total and used VRAM and driver through NVML, a library that is loaded at runtime. If it is missing, `nvidia-smi` is the fallback.
- **AMD and Intel on Linux** expose memory through DRM files in sysfs, such as `mem_info_vram_total`. AMD also has `rocm-smi`.
- **Windows** needs DXGI to see adapters at all, and DXGI's `DedicatedVideoMemory` is the usual VRAM figure. DXGI will happily list NVIDIA cards too, so the design says NVML wins for those and the DXGI duplicates are dropped.
- **Apple Silicon** has no VRAM. The GPU shares one pool of unified memory with the CPU, so "VRAM" is really `hw.memsize`, and what the GPU may use is capped by policy. That cap can be changed with the `iogpu.wired_limit_mb` sysctl.

That last point matters. hwdyno's spec is deliberate about it: Apple's default usable fraction of unified memory is policy, not fact. hwdyno will report `iogpu.wired_limit_mb` only when it is set, and leave defaults to the consumer.

### Memory bandwidth is rarely measured

Capacity says whether a model fits. Bandwidth says how fast it will run. During LLM decoding on a CPU, each generated token needs the model's weights streamed through the processor, so tokens per second is roughly bounded by bandwidth divided by model size.

Here is a worked example, clearly **illustrative**. The example profile in the repository's test fixtures lists an all-core Triad figure of 41.5 GB/s. That fixture is hand-written, not a measurement of a real machine. Suppose a quantized model occupies 4 GiB, about 4.3 GB. Then the ceiling is around 41.5 / 4.3, roughly 9 to 10 tokens per second, before any compute or cache effects. Real runtimes land below that bound, but the bound is the useful part: it tells a consumer whether a model is even in the right ballpark.

Spec-sheet bandwidth is not a good substitute. It ignores how many memory channels are populated, what the BIOS configured, and what the OS lets a process reach. So the design measures.

## What hwdyno is for

From the spec, the v1 goals are:

- One `HardwareProfile` value, serializable to versioned JSON, usable by other projects without the CLI.
- Detection that never panics and never aborts. A missing tool or API becomes a note, not an error.
- A memory-bandwidth figure repeatable within 10% across runs on an idle machine.
- Code that is testable on any OS through fixture-driven seams.

It is also a learning project, so it sets itself learning goals: Cargo workspaces and feature flags, platform code with `cfg(target_os)` and FFI, threads and `black_box` for honest benchmarks, and serde and error design.

### Non-goals

Equally important is what v1 will not do:

- No LLM sizing, model recommendations or workload advice. Those belong to consumer projects.
- No live monitoring or TUI.
- No CPU or GPU compute benchmarks (that is v2).
- No spec-sheet bandwidth database; this is an open question.
- No root or administrator privileges, ever.

The first non-goal is the one that keeps the project small. hwdyno reports facts and measurements. Deciding "this model fits" is somebody else's policy.

## How the pieces fit

The workspace has three libraries and one binary. Dependencies point one way, toward `hwdyno-core`, so a project can take just the types, or the types plus detection, without pulling in the CLI.

```mermaid
graph LR
    CLI["hwdyno-cli (bin: hwdyno)"] --> PROBE["hwdyno-probe"]
    CLI --> BENCH["hwdyno-bench"]
    PROBE --> CORE["hwdyno-core"]
    BENCH --> CORE
    OTHER["any other project"] --> CORE
    OTHER -.->|optional| PROBE
    OTHER -.->|optional| BENCH
```

`hwdyno-core` holds plain serde types and nothing else: no I/O, no platform code. `hwdyno-probe` will detect hardware, `hwdyno-bench` will measure bandwidth, and `hwdyno-cli` will be a thin layer of argument parsing and formatting with no logic of its own.

Why split it this way? A scheduler that only needs to read a profile produced elsewhere can depend on `hwdyno-core` alone. It gets the types and the JSON contract, and it avoids dependencies like `sysinfo` and NVML bindings.

## A consumer deciding what fits

Here is how a downstream project might use hwdyno. The decision logic lives in the consumer, not in hwdyno.

```mermaid
flowchart TD
    A["Get a HardwareProfile"] --> B{"GPU with vram_total_bytes?"}
    B -- yes --> C{"Model fits in VRAM?"}
    B -- no --> D{"Unified memory GPU?"}
    D -- yes --> E["Use usable_limit_bytes if set, else apply own policy"]
    D -- no --> F["Use available_bytes of RAM"]
    C -- yes --> G["Run on GPU"]
    C -- no --> F
    E --> H{"Model fits?"}
    F --> H
    H -- yes --> I["Estimate speed from bandwidth"]
    H -- no --> J["Pick smaller model or quantization"]
```

Notice that every branch asks "is this value known?" first. In hwdyno's model, an `Option` that is `None` means "could not be determined", which is different from zero. We cover that in the next post.

## Reading a profile with hwdyno-core today

The one part that exists now is the data model. Any project can already deserialize a profile produced by anyone else, since `HardwareProfile` derives `Deserialize`.

```rust
use hwdyno_core::HardwareProfile;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let json = std::fs::read_to_string("profile.json")?;
    let profile: HardwareProfile = serde_json::from_str(&json)?;

    // Sourced<u64>: the number and where it came from.
    let ram = &profile.memory.available_bytes;
    println!("available RAM: {} bytes (source: {:?})", ram.value, ram.source);

    // vram_total_bytes is Option: None means unknown, not zero.
    let best_vram = profile
        .gpus
        .iter()
        .filter_map(|gpu| gpu.vram_total_bytes.as_ref())
        .map(|v| v.value)
        .max();

    match best_vram {
        Some(bytes) => println!("largest VRAM: {bytes} bytes"),
        None => println!("no GPU reported VRAM"),
    }
    Ok(())
}
```

The `filter_map` is doing real work. An integrated Intel GPU in the repository's example profile has `"vram_total_bytes": null`. A consumer that treated that as zero would conclude "this GPU has no memory", which is a different claim from "we do not know". Keeping those separate is the core idea of the project.

For the same fixture, the output would look like this (**illustrative**, derived from `crates/hwdyno-core/tests/fixtures/profile_example.json`, not from a real run):

```text
available RAM: 25769803776 bytes (source: Sysinfo)
largest VRAM: 10737418240 bytes
```

That is 24 GiB of available RAM and 10 GiB of VRAM on the fixture's RTX 3080.

## Where the project is now

According to `docs/PLAN.md`, milestone M0 (workspace scaffold, CI, licenses) is done, and the core types of milestone M1 are done, including property tests for JSON round trips. Checking in a generated JSON Schema with a drift test (task T1.6) is still open. Everything from M2 onward, meaning probing, GPU backends, the benchmark and the CLI, is not started.

The roadmap is eight milestones, ending with a 0.1.0 release whose crates.io publish is planned but has not happened. If you read this before that, there is nothing to `cargo install` yet.

## What's next

The next post, [Every number has a source: provenance, seams and fixtures](02-design-provenance-and-seams.md), digs into the data model: why every value is wrapped in `Sourced<T>`, why `Option` and zero are kept apart, and how four small traits let the detection code be tested on any operating system.
