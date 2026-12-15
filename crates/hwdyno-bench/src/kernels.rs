//! STREAM-style kernels. Each is `#[inline(never)]` so its symbol can be inspected with
//! `objdump` to confirm vectorisation.

use hwdyno_core::Kernel;

/// Triad scalar.
pub(crate) const SCALAR: f64 = 3.0;

/// Number of arrays a kernel needs and bytes counted per element (STREAM convention,
/// write-allocate traffic excluded). `None` for kernels this version does not know.
pub(crate) fn spec(kernel: Kernel) -> Option<(usize, u64)> {
    match kernel {
        Kernel::Read => Some((1, 8)),
        Kernel::Copy => Some((2, 16)),
        Kernel::Triad => Some((3, 24)),
        _ => None,
    }
}

/// Sum with 8 independent accumulators so the adds do not form one dependency chain.
#[inline(never)]
pub(crate) fn read(a: &[f64]) -> f64 {
    let mut acc = [0.0f64; 8];
    let (chunks, rest) = a.as_chunks::<8>();
    for c in chunks {
        for (s, x) in acc.iter_mut().zip(c) {
            *s += *x;
        }
    }
    let tail: f64 = rest.iter().sum();
    acc.iter().sum::<f64>() + tail
}

/// `a[i] = b[i]`.
#[inline(never)]
pub(crate) fn copy(a: &mut [f64], b: &[f64]) {
    for (x, y) in a.iter_mut().zip(b) {
        *x = *y;
    }
}

/// `a[i] = b[i] + s * c[i]`.
#[inline(never)]
pub(crate) fn triad(a: &mut [f64], b: &[f64], c: &[f64], s: f64) {
    for ((x, y), z) in a.iter_mut().zip(b).zip(c) {
        *x = *y + s * *z;
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn kernels_compute_expected_values() {
        let b: Vec<f64> = (0..19).map(f64::from).collect();
        assert_eq!(read(&b), 171.0); // 19 elements: exercises the remainder path
        let mut a = vec![0.0; 19];
        copy(&mut a, &b);
        assert_eq!(a, b);
        let c = vec![2.0; 19];
        triad(&mut a, &b, &c, SCALAR);
        assert_eq!(a[4], 4.0 + 6.0);
    }

    #[test]
    fn byte_counts_follow_stream() {
        assert_eq!(spec(Kernel::Read), Some((1, 8)));
        assert_eq!(spec(Kernel::Copy), Some((2, 16)));
        assert_eq!(spec(Kernel::Triad), Some((3, 24)));
    }
}
