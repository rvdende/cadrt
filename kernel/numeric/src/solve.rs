// SPDX-License-Identifier: MIT OR Apache-2.0
//! Small dense linear systems and banded ones.

/// Solves `a · x = b` by elimination with partial pivots, for each column of `b`. `a` has `n` rows of `n`, and `b` has
/// `n` rows. `None` where the matrix is singular to rounding.
pub fn dense(mut a: Vec<f64>, mut b: Vec<f64>, n: usize) -> Option<Vec<f64>> {
    let m = if n == 0 { 0 } else { b.len() / n };
    for i in 0..n {
        let mut best = i;
        for r in i + 1..n {
            if a[r * n + i].abs() > a[best * n + i].abs() {
                best = r;
            }
        }
        let pivot = a[best * n + i];
        let scale = (0..n).map(|c| a[best * n + c].abs()).fold(0.0, f64::max);
        if pivot == 0.0 || crate::tol::negligible(pivot, scale) {
            return None;
        }
        if best != i {
            for c in 0..n {
                a.swap(i * n + c, best * n + c);
            }
            for c in 0..m {
                b.swap(i * m + c, best * m + c);
            }
        }
        for r in i + 1..n {
            let k = a[r * n + i] / pivot;
            if k != 0.0 {
                for c in i..n {
                    a[r * n + c] -= k * a[i * n + c];
                }
                for c in 0..m {
                    b[r * m + c] -= k * b[i * m + c];
                }
            }
        }
    }
    for i in (0..n).rev() {
        for c in 0..m {
            let mut x = b[i * m + c];
            for j in i + 1..n {
                x -= a[i * n + j] * b[j * m + c];
            }
            b[i * m + c] = x / a[i * n + i];
        }
    }
    Some(b)
}

/// `[a b; c d] · x = r`, or `None` where the determinant is nothing beside its terms.
pub fn two(a: f64, b: f64, c: f64, d: f64, r: [f64; 2]) -> Option<[f64; 2]> {
    let det = a * d - b * c;
    if det == 0.0 || crate::tol::negligible(det, a.abs() * d.abs() + b.abs() * c.abs()) {
        return None;
    }
    Some([(r[0] * d - b * r[1]) / det, (a * r[1] - r[0] * c) / det])
}

/// Solves a system whose row `i` holds entries in columns `i - band ..= i + band` only, totally positive as those of
/// B-spline interpolation are, so that elimination needs no pivots (de Boor, Pinkus 1977). `rows[i]` lists those
/// `2 band + 1` entries, and `b[i]` is a point.
pub fn banded(mut rows: Vec<Vec<f64>>, band: usize, mut b: Vec<[f64; 4]>) -> Vec<[f64; 4]> {
    let n = rows.len();
    for i in 0..n {
        let pivot = rows[i][band];
        for r in i + 1..(i + band + 1).min(n) {
            let shift = r - i;
            let k = rows[r][band - shift] / pivot;
            if k != 0.0 {
                for c in 0..band + 1 {
                    let x = rows[i][band + c];
                    if band + c >= shift && band + c - shift <= 2 * band {
                        rows[r][band + c - shift] -= k * x;
                    }
                }
                for d in 0..4 {
                    b[r][d] -= k * b[i][d];
                }
            }
        }
    }
    for i in (0..n).rev() {
        for d in 0..4 {
            let mut x = b[i][d];
            for c in 1..(band + 1).min(n - i) {
                x -= rows[i][band + c] * b[i + c][d];
            }
            b[i][d] = x / rows[i][band];
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solves() {
        let x = dense(vec![0.0, 2.0, 1.0, 3.0], vec![4.0, 7.0], 2).unwrap();
        assert_eq!(x, vec![1.0, 2.0]);
        assert!(dense(vec![1.0, 2.0, 2.0, 4.0], vec![1.0, 1.0], 2).is_none());
        let rows = vec![vec![0.0, 2.0, 1.0], vec![1.0, 3.0, 1.0], vec![1.0, 2.0, 0.0]];
        let x = banded(rows, 1, vec![[3.0; 4], [5.0; 4], [3.0; 4]]);
        for p in x {
            assert!((p[0] - 1.0).abs() < 1e-15);
        }
    }
}
