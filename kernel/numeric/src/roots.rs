// SPDX-License-Identifier: MIT OR Apache-2.0
//! Real roots.

/// The real roots of `a x² + b x + c`, rising. Two equal roots are given once.
pub fn quadratic(a: f64, b: f64, c: f64) -> Vec<f64> {
    if a == 0.0 {
        return if b == 0.0 { Vec::new() } else { vec![-c / b] };
    }
    let half = -0.5 * b;
    let disc = half * half - a * c;
    if crate::tol::negligible(disc, half * half + (a * c).abs()) {
        return vec![half / a];
    }
    if disc < 0.0 {
        return Vec::new();
    }
    // The sum whose terms agree in sign, so that nothing cancels, gives one root, and Vieta's product the other.
    let q = half + disc.sqrt().copysign(half);
    let (x, y) = (q / a, if q == 0.0 { 0.0 } else { c / q });
    if x < y { vec![x, y] } else { vec![y, x] }
}

/// The roots in [0, 1] of the polynomial with these Bernstein coefficients, rising, each found to rounding. A root
/// where the polynomial only touches nought, to within `flat` of it, is given once.
///
/// By the variation diminishing property a polynomial has no more roots than its coefficients change sign. So we halve
/// until there is at most one change, and then close in on it.
pub fn bernstein(c: &[f64], flat: f64) -> Vec<f64> {
    let mut found: Vec<f64> = Vec::new();
    if c.iter().all(|x| x.abs() <= flat) {
        return found;
    }
    let mut todo = vec![(c.to_vec(), 0.0, 1.0)];
    while let Some((c, lo, hi)) = todo.pop() {
        if c.iter().all(|&x| x > flat) || c.iter().all(|&x| x < -flat) {
            continue;
        }
        let (first, last) = (c[0], c[c.len() - 1]);
        let mid = 0.5 * (lo + hi);
        if changes(&c) == 1 && first * last < 0.0 {
            let t = between(&|t| value(&c, t), 0.0, 1.0);
            found.push(lo + (hi - lo) * t);
            continue;
        }
        if changes(&c) == 0 && first != 0.0 && last != 0.0 && c.iter().any(|x| x.abs() > flat) && !touches(&c, flat) {
            continue;
        }
        if hi - lo <= f64::EPSILON.sqrt() {
            // Roots closer than the root of the rounding cannot be told from a touch.
            found.push(mid);
            continue;
        }
        let (a, b) = halve(&c);
        todo.push((b, mid, hi));
        todo.push((a, lo, mid));
    }
    found.sort_by(|a, b| a.total_cmp(b));
    found.dedup_by(|b, a| *b - *a <= 2.0 * f64::EPSILON.sqrt());
    found
}

fn touches(c: &[f64], flat: f64) -> bool {
    c.iter().any(|x| x.abs() <= flat)
}

fn changes(c: &[f64]) -> usize {
    let mut n = 0;
    let mut last = 0.0;
    for &x in c {
        if x != 0.0 {
            if last * x < 0.0 {
                n += 1;
            }
            last = x;
        }
    }
    n
}

/// The product of two polynomials in Bernstein form.
pub fn product(a: &[f64], b: &[f64]) -> Vec<f64> {
    let (n, m) = (a.len() - 1, b.len() - 1);
    let (p, q, r) = (choose(n), choose(m), choose(n + m));
    let mut out = vec![0.0; n + m + 1];
    for i in 0..n + 1 {
        for j in 0..m + 1 {
            out[i + j] += a[i] * p[i] * b[j] * q[j];
        }
    }
    for k in 0..n + m + 1 {
        out[k] /= r[k];
    }
    out
}

/// The derivative of a polynomial in Bernstein form.
pub fn derivative(c: &[f64]) -> Vec<f64> {
    let n = c.len() - 1;
    (0..n).map(|i| (c[i + 1] - c[i]) * n as f64).collect()
}

/// The binomial coefficients of `n`.
fn choose(n: usize) -> Vec<f64> {
    let mut out = vec![1.0];
    for i in 0..n {
        out.push(out[i] * (n - i) as f64 / (i + 1) as f64);
    }
    out
}

/// The polynomial with these Bernstein coefficients at `t`.
pub fn value(c: &[f64], t: f64) -> f64 {
    let mut b = c.to_vec();
    for k in 1..b.len() {
        for i in 0..b.len() - k {
            b[i] = (1.0 - t) * b[i] + t * b[i + 1];
        }
    }
    b[0]
}

/// The coefficients of the same polynomial over each half.
pub fn halve(c: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let n = c.len();
    let mut b = c.to_vec();
    let mut left = vec![b[0]];
    let mut right = vec![b[n - 1]];
    for k in 1..n {
        for i in 0..n - k {
            b[i] = 0.5 * (b[i] + b[i + 1]);
        }
        left.push(b[0]);
        right.push(b[n - 1 - k]);
    }
    right.reverse();
    (left, right)
}

/// A root of `f` between `lo` and `hi`, where its signs differ, to the last bit that `f` can tell: Brent's method in
/// Chandrupatla's form (1997), which never does worse than a bisection in every third step.
pub fn between(f: &dyn Fn(f64) -> f64, lo: f64, hi: f64) -> f64 {
    let (mut a, mut b) = (lo, hi);
    let (mut fa, mut fb) = (f(a), f(b));
    if fa == 0.0 {
        return a;
    }
    if fb == 0.0 {
        return b;
    }
    let (mut c, mut fc);
    let mut t = 0.5;
    loop {
        let x = a + t * (b - a);
        let fx = f(x);
        if (fx > 0.0) == (fa > 0.0) {
            c = a;
            fc = fa;
        } else {
            c = b;
            fc = fb;
            b = a;
            fb = fa;
        }
        a = x;
        fa = fx;
        let (m, fm) = if fa.abs() < fb.abs() { (a, fa) } else { (b, fb) };
        let least = f64::EPSILON * m.abs().max(f64::MIN_POSITIVE);
        let part = least / (b - a).abs();
        if part > 0.5 || fm == 0.0 || !part.is_finite() {
            return m;
        }
        let xi = (a - b) / (c - b);
        let phi = (fa - fb) / (fc - fb);
        t = if phi * phi < xi && (1.0 - phi) * (1.0 - phi) < 1.0 - xi {
            fa / (fb - fa) * fc / (fb - fc) + (c - a) / (b - a) * fa / (fc - fa) * fb / (fc - fb)
        } else {
            0.5
        };
        t = t.max(part).min(1.0 - part);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quadratics() {
        assert_eq!(quadratic(1.0, -3.0, 2.0), vec![1.0, 2.0]);
        let r = quadratic(1.0, 1e9, 1.0);
        assert!((r[1] + 1e-9).abs() < 1e-24);
        assert_eq!(quadratic(1.0, 2.0, 1.0), vec![-1.0]);
    }

    #[test]
    fn polynomials() {
        // (t - 0.1)(t - 0.5)(t - 0.9): power to Bernstein by hand.
        let c = [-0.045, 0.59, -1.5, 1.0];
        let b = [c[0], c[0] + c[1] / 3.0, c[0] + 2.0 * c[1] / 3.0 + c[2] / 3.0, c.iter().sum()];
        let r = bernstein(&b, 0.0);
        assert_eq!(r.len(), 3);
        for (x, y) in r.iter().zip([0.1, 0.5, 0.9]) {
            assert!((x - y).abs() < 1e-14);
        }
        // (t - ½)² touches.
        assert_eq!(bernstein(&[0.25, -0.25, 0.25], 1e-16).len(), 1);
        let r = between(&|x| x * x - 2.0, 0.0, 2.0);
        assert!((r - 2f64.sqrt()).abs() < 1e-15);
    }
}
