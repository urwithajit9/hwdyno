//! Short real measurement: `cargo run --release -p hwdyno-bench --example bench_smoke`.

use hwdyno_bench::{BenchContext, Benchmark, MemBandwidth, MemBandwidthConfig};

fn main() {
    // Assume 16 GiB free; the default working set is then 512 MiB.
    let ctx = BenchContext::new(16 << 30);
    match MemBandwidth.run(&MemBandwidthConfig::default(), &ctx) {
        Ok(out) => {
            println!("working set: {} bytes", out.result.working_set_bytes);
            for r in &out.result.runs {
                println!(
                    "{:?} threads={} passes={} best={:.1} median={:.1} GB/s cv={:.1}%",
                    r.kernel, r.threads, r.passes, r.best_gbps, r.median_gbps, r.cv_percent
                );
            }
            for n in &out.notes {
                eprintln!("note: {}", n.message);
            }
        }
        Err(e) => eprintln!("error: {e}"),
    }
}
