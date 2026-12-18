// SPDX-License-Identifier: MIT OR Apache-2.0
//! Gauss–Legendre quadrature.

/// The nodes on (0, 1) and weights of the rule with `n` points, exact for polynomials of degree `2n - 1`.
pub fn gauss(n: usize) -> Vec<(f64, f64)> {
    let mut rule = Vec::with_capacity(n);
    for i in 0..n {
        // Tricomi's first term for the node, from which Newton's method on Pₙ settles at once.
        let mut x = (std::f64::consts::PI * (i as f64 + 0.75) / (n as f64 + 0.5)).cos();
        let mut slope = 1.0;
        loop {
            let (p, d) = legendre(n, x);
            slope = if d == 0.0 { slope } else { d };
            let step = p / slope;
            x -= step;
            // Newton's error squares, so a step of this size leaves none.
            if step.abs() <= f64::EPSILON.sqrt() {
                break;
            }
        }
        let (_, d) = legendre(n, x);
        rule.push((0.5 * (1.0 - x), 1.0 / ((1.0 - x * x) * d * d)));
    }
    rule
}

/// Pₙ and its derivative.
fn legendre(n: usize, x: f64) -> (f64, f64) {
    let (mut a, mut b) = (1.0, x);
    for k in 1..n {
        let k = k as f64;
        let c = ((2.0 * k + 1.0) * x * b - k * a) / (k + 1.0);
        a = b;
        b = c;
    }
    (b, n as f64 * (a - x * b) / (1.0 - x * x))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_for_polynomials() {
        for n in 1..20 {
            let rule = gauss(n);
            for k in 0..2 * n {
                let sum: f64 = rule.iter().map(|&(x, w)| w * x.powi(k as i32)).sum();
                assert!((sum * (k + 1) as f64 - 1.0).abs() < 1e-13, "{n} {k} {sum}");
            }
        }
    }
}
