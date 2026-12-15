# Measuring memory bandwidth honestly in Rust

> **Status: early development.** The data model (`hwdyno-core`) exists, including the result types `BandwidthResult`, `KernelRun` and `Kernel`. The benchmark itself (`hwdyno-bench`), detection and the CLI are designed in [docs/SPEC.md](../SPEC.md) but **not implemented**. Everything below about the method is the design. The Rust code is a sketch of the planned design, not the final code, and no benchmark number in this post comes from a real run. hwdyno is not on crates.io yet; a 0.1.0 publish is planned.

Memory bandwidth is the number that explains why some programs are slow no matter how fast the CPU is. This post walks through how hwdyno plans to measure it, and, more importantly, why each step of the method exists. A benchmark is easy to write and hard to trust. Most of the work is in avoiding the ways it can quietly lie.

## Why bandwidth matters

A workload is memory-bound when it spends its time waiting for data instead of computing on it. Summing a huge array, copying buffers, and streaming weights through a processor all fit that description.

The headline example is LLM decoding on a CPU. Producing each token requires reading roughly all of the model's weights once. If the model is 4 GB and memory delivers 40 GB/s, the best you can do is about 10 tokens per second, whatever the clock speed. (That arithmetic is illustrative, not a measurement.) So a consumer sizing a model wants measured bandwidth next to measured capacity, which is the gap hwdyno aims to fill.

## The kernels

hwdyno will use three STREAM-style kernels over arrays of `u64`:

| Kernel | Operation | Bytes counted per element |
| --- | --- | --- |
| Read | `sum += a[i]`, with 8 independent accumulators | 8 |
| Copy | `a[i] = b[i]` | 16 |
| Triad | `a[i] = b[i] + s * c[i]` | 24 |

The Read kernel uses 8 independent accumulators so that the loop is limited by memory, not by the latency of a single dependent add chain.

### How bytes are counted

Byte counts follow the STREAM convention: count the bytes the kernel logically reads and writes. Triad reads `b` and `c` and writes `a`, three 8-byte values, so 24 bytes per element.

There is a caveat. On most CPUs, writing to a cache line that is not in cache first reads it in. This is write-allocate traffic. The hardware moves more bytes than STREAM counts, so the reported figure is a floor on real bus traffic. hwdyno excludes that traffic on purpose, to stay comparable with STREAM, and the CLI will state this next to results. A number is only honest if its counting rule is written down.

Results are reported in decimal GB/s (10^9 bytes per second), the same unit as `KernelRun::best_gbps` in `hwdyno-core`.

## Method

The spec lays out five steps. Here is each step with the reason behind it.

### 1. Size the working set so caches cannot help

The default working set is 512 MiB per kernel, capped at a quarter of available RAM. If the result is below 64 MiB, the run is not performed.

Why so large? Modern CPUs have caches of tens of megabytes. If the arrays fit in cache, you measure cache bandwidth, which can be several times higher than DRAM. The working set must be much larger than the last-level cache so nearly every access goes to memory. The one-quarter cap keeps the benchmark from pushing a small machine into swap, which would make the number meaningless.

```mermaid
flowchart TD
    A["Start: wanted = 512 MiB, or the user size"] --> B["cap = available_bytes / 4"]
    B --> C{"wanted greater than cap?"}
    C -- yes --> D["size = cap"]
    C -- no --> E["size = wanted"]
    D --> F{"size below 64 MiB?"}
    E --> F
    F -- yes --> G["Do not run: InsufficientMemory"]
    F -- no --> H["Run with this size"]
```

`available_bytes` comes from the profile's `MemoryInfo`, so the benchmark depends on detection having run. The working-set rule is a planned unit-tested piece, with tests for all three branches.

### 2. First touch, per thread

Each thread allocates and first-touches its own chunk. This matters on machines with more than one NUMA node, where memory is physically attached to a particular CPU socket. The operating system usually places a page on the node of the thread that first writes to it. If one thread initialized everything, all pages would land on one node and the other threads would reach across the interconnect, depressing the result.

There is a subtle Rust detail. `vec![0u64; n]` often asks the allocator for zeroed memory, which the OS can satisfy lazily without touching any page. Writing every element in the owning thread is what actually commits the pages. The sketch below does this explicitly.

### 3. Warm up, then time

One untimed warm-up pass runs first. It brings pages into the page tables, warms the TLB and lets the CPU ramp up its clocks. Then timed passes run until 10 passes or the duration budget (default 2 seconds), whichever comes first.

### 4. Synchronized start, honest timing

Each pass is timed with `std::time::Instant` around a barrier-synchronized start and join. A `std::sync::Barrier` releases all threads together, so none gets a head start, and the pass lasts until the slowest thread finishes. The result of the kernel goes through `std::hint::black_box` so the optimizer cannot decide the work is unused and delete it.

```mermaid
sequenceDiagram
    participant M as Main thread
    participant W1 as Worker 1
    participant WN as Worker N

    M->>W1: spawn in thread scope
    M->>WN: spawn in thread scope
    par allocate and first touch
        W1->>W1: allocate and write own arrays
    and
        WN->>WN: allocate and write own arrays
    end
    W1->>M: barrier wait
    WN->>M: barrier wait
    Note over W1,WN: warm-up pass, untimed
    loop each timed pass
        W1->>M: barrier wait
        WN->>M: barrier wait
        Note over W1,WN: start Instant, run kernel, black_box, stop
    end
    W1-->>M: join with per-pass durations
    WN-->>M: join with per-pass durations
    M->>M: pass time is max across workers, then statistics
```

### 5. Report best, median and spread

For each kernel and thread mode hwdyno will report:

- **best**, the peak sustained figure;
- **median**, which is robust to a slow pass;
- **coefficient of variation** (CV), the standard deviation divided by the mean as a percentage, which tells you how noisy the run was.

These map directly to `KernelRun { kernel, threads, passes, best_gbps, median_gbps, cv_percent }`. Reporting only the best would flatter the machine; reporting the spread lets a reader judge repeatability.

## Accuracy rules

The design includes explicit guardrails:

- **Debug builds.** A build with `debug_assertions` adds a warning note. Numbers from unoptimized code are not comparable, which is why the project's instructions say benchmarks are always run in release mode.
- **Noisy machines.** A CV above 10% adds a "noisy machine" note. The v1 goal is a figure repeatable within 10% on an idle machine.
- **No pinning in v1.** Threads are not pinned to cores. Pinning and per-NUMA-node results are v2 candidates.
- **Insufficient memory.** A working set under 64 MiB yields `BenchError::InsufficientMemory`, and the CLI exits with code 2.

## A sketch of the planned design

The code below is **a sketch of the planned design, not the final code**. It is written to be valid Rust 2024 and was checked to compile with a plain `rustc --edition 2024`, but it has not been validated as a benchmark. The real harness will live in `hwdyno-bench`, be built around the `Benchmark` trait, and take its configuration from `MemBandwidthConfig`.

First, the kernel and the allocation helpers.

```rust
use std::hint::black_box;
use std::sync::Barrier;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug)]
pub enum SketchError {
    Allocation,
    WorkerPanicked,
}

/// a[i] = b[i] + s * c[i]; counted as 24 bytes per element (STREAM convention).
fn triad(a: &mut [u64], b: &[u64], c: &[u64], s: u64) {
    for ((x, y), z) in a.iter_mut().zip(b).zip(c) {
        *x = y.wrapping_add(s.wrapping_mul(*z));
    }
}

/// Allocate and write every element on the calling thread so the OS
/// places the pages near this thread (first touch).
fn alloc_touched(n: usize, seed: u64) -> Result<Vec<u64>, SketchError> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).map_err(|_| SketchError::Allocation)?;
    v.extend((0..n as u64).map(|i| seed.wrapping_add(i)));
    Ok(v)
}

type Arrays = (Vec<u64>, Vec<u64>, Vec<u64>);

fn alloc_arrays(n: usize) -> Result<Arrays, SketchError> {
    Ok((alloc_touched(n, 1)?, alloc_touched(n, 2)?, alloc_touched(n, 3)?))
}
```

Notes on the choices: `wrapping_*` avoids overflow checks (and panics) in debug builds, `try_reserve_exact` turns an allocation failure into an error value instead of an abort, and there is no `unwrap()` or `expect()` anywhere, matching the project's invariants.

Now the worker and the scoped-thread harness.

```rust
/// One worker: allocate, then take part in every barrier even if
/// allocation failed, so the other threads never deadlock.
fn worker(n: usize, passes: usize, barrier: &Barrier) -> Result<Vec<Duration>, SketchError> {
    let mut arrays = alloc_arrays(n);
    let mut times = Vec::with_capacity(passes);
    for pass in 0..=passes {
        barrier.wait();
        if let Ok((a, b, c)) = arrays.as_mut() {
            let start = Instant::now();
            triad(a, b, c, 3);
            black_box(&*a);
            if pass > 0 {
                times.push(start.elapsed());
            }
        }
    }
    arrays.map(|_| times)
}

/// Run `threads` workers; a pass is as slow as its slowest worker.
pub fn run_triad(
    threads: usize,
    elems_per_thread: usize,
    passes: usize,
) -> Result<Vec<Duration>, SketchError> {
    let barrier = Barrier::new(threads);
    let results = thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| scope.spawn(|| worker(elems_per_thread, passes, &barrier)))
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().map_err(|_| SketchError::WorkerPanicked)?)
            .collect::<Result<Vec<_>, _>>()
    })?;
    Ok((0..passes)
        .map(|p| results.iter().map(|t| t[p]).max().unwrap_or_default())
        .collect())
}

/// Decimal GB/s for one pass.
pub fn gbps(bytes_per_element: u64, elems: u64, d: Duration) -> f64 {
    (bytes_per_element * elems) as f64 / d.as_secs_f64() / 1e9
}
```

Three details deserve attention.

**The barrier deadlock trap.** If a worker failed to allocate and simply returned early, every other thread would wait forever at the next `barrier.wait()`. The sketch keeps a failed worker in the barrier loop, doing no work, and reports its error at the end. Any real harness needs an equivalent plan.

**Scoped threads.** `std::thread::scope` lets workers borrow `barrier` from the stack without `Arc`, because the scope guarantees all threads are joined before it returns.

**Indexing.** `t[p]` is safe here only because every successful worker pushes exactly `passes` timings. A production version should make that invariant structural or check it.

For a total of `threads * elems_per_thread` elements, you would convert a pass duration with `gbps(24, total_elems, duration)`, and the per-pass figures feed best, median and CV. All-core bandwidth counts the elements of every thread, because all threads move data during the same pass.

## Validating against STREAM

A benchmark that nobody has checked against a reference is a number generator. The spec's acceptance check is that all-core Triad lands within 15% of the reference STREAM benchmark on two reference machines, one Linux x86_64 and one Apple Silicon, with CV under 10%. Results are to be recorded in `docs/validation.md`. Those runs have not happened, so the project has no validated figures to quote.

If Triad misses, the plan is to investigate rather than adjust the tolerance. Likely suspects are the compiler not vectorizing the hot loop (the plan includes confirming SIMD loads in the release build), thread placement, and the working-set size.

## Where this stands

The result types are done. The repository's example profile contains a hand-written Triad entry (16 threads, best 41.5 GB/s, CV 1.5%, working set 268435456 bytes). These are fixture values chosen to exercise the schema, not a measurement.

## Open points in the design

While writing this post a few things in the spec were worth flagging:

- It says "512 MiB per kernel" for the working set, while `BandwidthResult::working_set_bytes` is documented as the total size of the arrays used. It is not explicit whether 512 MiB is per array, per thread or the total across Triad's three arrays.
- A working set under 64 MiB is described both as "skipped with a note" and as `BenchError::InsufficientMemory` at error level, and `NoteLevel` in `hwdyno-core` currently has only `Info` and `Warning`.
- The Read kernel's byte count is 8 per element, but the sketch above only covers Triad.

These will need settling when the benchmark milestone starts.

## What's next

That completes the tour of the design. To follow progress, read [docs/PLAN.md](../PLAN.md) for the task list and [docs/SPEC.md](../SPEC.md) for the full specification. The next steps are the `SystemSource` trait and the `sysinfo` implementation for OS, CPU and RAM. If you want to start from the beginning, return to [Know your machine: why hwdyno measures instead of guessing](01-why-hwdyno.md).
