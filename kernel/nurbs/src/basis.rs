// SPDX-License-Identifier: MIT OR Apache-2.0
//! Knots and basis functions.

/// The highest degree that can be evaluated, the highest that exchange files are known to hold (25) and some more.
pub const DEGREE: usize = 31;
/// Room for the functions of the degrees in common use. What is tabled has to be cleared first, which for the highest
/// degree takes longer than the sums do.
pub const COMMON: usize = 8;
pub const ANY: usize = DEGREE + 1;

/// The last span that begins at or before `x`, among those of some length.
pub fn span(knots: &[f64], degree: usize, x: f64) -> usize {
    let (mut lo, mut hi) = (degree, knots.len() - degree - 1);
    if x >= knots[hi] {
        // The end of the last span belongs to it.
        while hi > degree + 1 && knots[hi - 1] >= knots[hi] {
            hi -= 1;
        }
        return hi - 1;
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if x < knots[mid] {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    lo
}

/// The `degree + 1` basis functions that are not nought in the span, and their derivatives up to `order`.
///
/// `N` is more than the degree.
pub fn basis<const N: usize>(knots: &[f64], degree: usize, span: usize, x: f64, order: usize) -> [[f64; N]; 4] {
    let mut out = [[0.0; N]; 4];
    let p = degree;
    // The functions of each degree up to p, the triangular table of The NURBS Book's A2.2.
    let mut n = [0.0; N];
    // Reaching back and on from x, by knots.
    let mut left = [0.0; N];
    let mut right = [0.0; N];
    n[0] = 1.0;
    let low = p.saturating_sub(order);
    if low == 0 {
        out[p.min(3)][0] = 1.0;
    }
    for j in 1..p + 1 {
        left[j] = x - knots[span + 1 - j];
        right[j] = knots[span + j] - x;
        let mut saved = 0.0;
        for r in 0..j {
            let t = n[r] / (right[r + 1] + left[j - r]);
            n[r] = saved + right[r + 1] * t;
            saved = left[j - r] * t;
        }
        n[j] = saved;
        // The k-th derivative of degree p is k differences of the functions of degree p - k.
        if j >= low && p - j <= order {
            for r in 0..j + 1 {
                out[p - j][r] = n[r];
            }
        }
    }
    for k in 1..order.min(p) + 1 {
        for q in p - k + 1..p + 1 {
            // From degree q - 1 to the derivative of the functions of degree q.
            let mut last = 0.0;
            for r in 0..q + 1 {
                let here = if r < q {
                    let width = knots[span + 1 + r] - knots[span + 1 + r - q];
                    out[k][r] / width
                } else {
                    0.0
                };
                out[k][r] = q as f64 * (last - here);
                last = here;
            }
        }
    }
    if order > p {
        for row in out.iter_mut().take(order + 1).skip(p + 1) {
            *row = [0.0; N];
        }
    }
    out
}

/// The knots' distinct values within the curve's range, rising.
pub fn breaks(knots: &[f64], degree: usize) -> Vec<f64> {
    let mut out = vec![knots[degree]];
    for &k in &knots[degree + 1..knots.len() - degree] {
        if k > out[out.len() - 1] {
            out.push(k);
        }
    }
    out
}

pub fn multiplicity(knots: &[f64], x: f64) -> usize {
    knots.iter().filter(|&&k| k == x).count()
}

/// The averages of `degree` knots in a row, where interpolation is best placed.
pub fn greville(knots: &[f64], degree: usize) -> Vec<f64> {
    let n = knots.len() - degree - 1;
    let (lo, hi) = (knots[degree], knots[n]);
    let mean = |i: usize| (knots[i + 1..i + degree + 1].iter().sum::<f64>() / degree as f64).max(lo).min(hi);
    (0..n).map(mean).collect()
}

/// Knots for `breaks` with `inner` copies of each one inside, clamped at the ends.
pub fn clamped(breaks: &[f64], degree: usize, inner: usize) -> Vec<f64> {
    let last = breaks.len() - 1;
    let mut out = Vec::new();
    for (i, &b) in breaks.iter().enumerate() {
        let copies = if i == 0 || i == last { degree + 1 } else { inner };
        for _ in 0..copies {
            out.push(b);
        }
    }
    out
}
