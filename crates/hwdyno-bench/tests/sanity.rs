//! T5.7: a real run lands in a physically plausible range. Ignored by default because it
//! takes seconds and allocates 512 MiB; CI runs it with `--release -- --ignored`.

use hwdyno_bench::{BenchContext, Benchmark, MemBandwidth, MemBandwidthConfig};

/// Below 1 GB/s means a broken timer or harness; above 2,000 GB/s means work was optimised away.
const PLAUSIBLE_GBPS: std::ops::RangeInclusive<f64> = 1.0..=2000.0;

#[test]
#[ignore = "real 512 MiB benchmark; run with `cargo test --release -p hwdyno-bench -- --ignored`"]
fn bandwidth_is_physically_plausible() {
    // 4 GiB "available" makes the default 512 MiB working set fit under the 1/4 cap on any CI runner.
    let ctx = BenchContext::new(4 * 1024 * 1024 * 1024);
    let out = MemBandwidth
        .run(&MemBandwidthConfig::default(), &ctx)
        .expect("benchmark runs");
    assert_ne!(out.result.runs, vec![], "benchmark produced no runs");
    for run in &out.result.runs {
        assert!(
            PLAUSIBLE_GBPS.contains(&run.best_gbps) && PLAUSIBLE_GBPS.contains(&run.median_gbps),
            "implausible result: {run:?}"
        );
    }
}
