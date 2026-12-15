//! Statistics over timed passes and the notes derived from them.

use hwdyno_core::{Kernel, KernelRun, Note, NoteLevel};
use std::time::Duration;

/// Coefficient of variation (percent) above which a "noisy machine" note is added.
pub(crate) const NOISY_CV_PERCENT: f64 = 10.0;

/// Summarise per-pass durations of `bytes_per_pass` bytes each into a [`KernelRun`].
///
/// GB/s is decimal: `bytes / seconds / 1e9`. Passes with a zero duration are dropped, and
/// zero usable passes yield all-zero statistics, so every `f64` is finite (JSON cannot
/// store NaN or infinity).
pub(crate) fn summarize(
    kernel: Kernel,
    threads: u32,
    bytes_per_pass: u64,
    durations: &[Duration],
) -> KernelRun {
    #[allow(clippy::cast_precision_loss)] // byte counts far below 2^53
    let bytes = bytes_per_pass as f64;
    let mut g: Vec<f64> = durations
        .iter()
        .filter(|d| !d.is_zero())
        .map(|d| bytes / d.as_secs_f64() / 1e9)
        .filter(|x| x.is_finite())
        .collect();
    g.sort_by(f64::total_cmp);
    let n = g.len();
    let (best, median, cv) = if n == 0 {
        (0.0, 0.0, 0.0)
    } else {
        #[allow(clippy::cast_precision_loss)]
        let nf = n as f64;
        let mean = g.iter().sum::<f64>() / nf;
        let var = g.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / nf;
        let cv = if mean > 0.0 {
            var.sqrt() / mean * 100.0
        } else {
            0.0
        };
        let median = if n % 2 == 1 {
            g[n / 2]
        } else {
            f64::midpoint(g[n / 2 - 1], g[n / 2])
        };
        (g[n - 1], median, cv)
    };
    KernelRun {
        kernel,
        threads,
        #[allow(clippy::cast_possible_truncation)] // at most a handful of passes
        passes: n as u32,
        best_gbps: best,
        median_gbps: median,
        cv_percent: cv,
    }
}

/// Warnings for noisy results and for debug builds.
pub(crate) fn notes(runs: &[KernelRun]) -> Vec<Note> {
    let mut out = Vec::new();
    if cfg!(debug_assertions) {
        out.push(warn(
            "debug build: numbers are not comparable with release builds",
        ));
    }
    if runs.iter().any(|r| r.cv_percent > NOISY_CV_PERCENT) {
        out.push(warn(
            "noisy machine: coefficient of variation above 10% for at least one run",
        ));
    }
    out
}

fn warn(message: &str) -> Note {
    Note {
        level: NoteLevel::Warning,
        component: "bench".into(),
        message: message.into(),
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    fn ms(v: &[u64]) -> Vec<Duration> {
        v.iter().map(|m| Duration::from_millis(*m)).collect()
    }

    #[test]
    fn best_median_cv() {
        // 1e9 bytes in 1000/500/250 ms -> 1, 2, 4 GB/s.
        let r = summarize(Kernel::Read, 2, 1_000_000_000, &ms(&[1000, 500, 250]));
        assert_eq!(r.passes, 3);
        assert!((r.best_gbps - 4.0).abs() < 1e-9);
        assert!((r.median_gbps - 2.0).abs() < 1e-9);
        // mean 7/3, population sd sqrt(14/9)
        assert!((r.cv_percent - 53.4522).abs() < 1e-3, "{}", r.cv_percent);
    }

    #[test]
    fn even_count_median_and_zero_cv() {
        let r = summarize(Kernel::Copy, 1, 1_000_000_000, &ms(&[1000, 500, 1000, 500]));
        assert!((r.median_gbps - 1.5).abs() < 1e-9);
        let r = summarize(Kernel::Copy, 1, 1_000_000_000, &ms(&[500, 500]));
        assert_eq!(r.cv_percent, 0.0);
    }

    #[test]
    fn degenerate_inputs_are_finite() {
        for d in [ms(&[]), ms(&[0, 0])] {
            let r = summarize(Kernel::Triad, 1, 1000, &d);
            assert_eq!(r.passes, 0);
            assert!(
                [r.best_gbps, r.median_gbps, r.cv_percent]
                    .iter()
                    .all(|x| *x == 0.0)
            );
        }
    }

    #[test]
    fn notes_for_noise() {
        let mut r = summarize(Kernel::Read, 1, 1_000_000_000, &ms(&[1000, 250]));
        assert!(r.cv_percent > 10.0);
        let n = notes(std::slice::from_ref(&r));
        assert!(n.iter().any(|n| n.message.contains("noisy")));
        r.cv_percent = 1.0;
        let n = notes(&[r]);
        assert!(!n.iter().any(|n| n.message.contains("noisy")));
        assert_eq!(
            n.iter().any(|n| n.message.contains("debug")),
            cfg!(debug_assertions)
        );
    }
}
