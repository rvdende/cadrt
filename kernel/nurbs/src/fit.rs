// SPDX-License-Identifier: MIT OR Apache-2.0
//! Splines through given points and derivatives, and splines fitted to a function.

use crate::basis::{basis, clamped, greville, span, ANY};
use crate::{mix, BCurve, BSurface, H};

/// A curve that moves: its control points and their first two derivatives by the parameter it moves with.
pub type Section = [Vec<H>; 3];

/// The quintic with continuous second derivatives that has the value and the two derivatives `jets[i]` at `at[i]`.
///
/// A break `t` has three knots, so each control point is the blossom `f(t, t, t, a, b)` for neighbours `a` and `b`, and
/// for a quintic that is `C + (a - t + b - t) C′ / 5 + (a - t)(b - t) C″ / 20`: it needs the derivatives at `t` alone.
pub fn hermite(at: &[f64], jets: &[[H; 3]]) -> BCurve {
    let rows: Vec<Section> = jets.iter().map(|j| [vec![j[0]], vec![j[1]], vec![j[2]]]).collect();
    let points = blossoms(at, &rows).into_iter().map(|row| row[0]).collect();
    BCurve { degree: 5, knots: clamped(at, 5, 3), points }
}

/// The rows of control points of the quintic through the sections.
fn blossoms(at: &[f64], rows: &[Section]) -> Vec<Vec<H>> {
    let last = at.len() - 1;
    let mut out = Vec::with_capacity(3 * at.len());
    for i in 0..last + 1 {
        let before = if i == 0 { at[0] } else { at[i - 1] };
        let after = if i == last { at[last] } else { at[i + 1] };
        // At the ends the three windows of knots reach only one way.
        for (a, b) in [(before, before), (before, after), (after, after)] {
            let (a, b) = (a - at[i], b - at[i]);
            let row = (0..rows[i][0].len())
                .map(|k| {
                    let h = mix(rows[i][0][k], 1.0, rows[i][1][k], (a + b) / 5.0);
                    mix(h, 1.0, rows[i][2][k], a * b / 20.0)
                })
                .collect();
            out.push(row);
        }
    }
    out
}

/// The surface that passes through the sections: u runs along them, and v from one to the next.
pub fn skin(degree: usize, knots: &[f64], at: &[f64], rows: &[Section]) -> BSurface {
    let net = blossoms(at, rows);
    let (n, m) = (rows[0][0].len(), net.len());
    let mut points = Vec::with_capacity(n * m);
    for i in 0..n {
        for row in &net {
            points.push(row[i]);
        }
    }
    BSurface { degree: [degree, 5], knots: [knots.to_vec(), clamped(at, 5, 3)], size: [n, m], points }
}

/// Where a Hermite quintic is held against what it stands for. Its error runs as `t³ (1 - t)³`, so it is greatest in the
/// middle; the other two catch an error that is odd about it.
const PLACES: [f64; 3] = [0.25, 0.5, 0.75];

/// Places between `from` and the last of `breaks` at which to take jets, so that the quintic between two in a row
/// passes `close`. Halving stops where the parameter's rounding would show.
fn places<J: Clone>(breaks: &[f64], jet: &dyn Fn(f64) -> J, close: &dyn Fn(f64, &J, f64, &J) -> bool) -> (Vec<f64>, Vec<J>) {
    let whole = breaks[breaks.len() - 1] - breaks[0];
    let mut at = vec![breaks[0]];
    let mut jets = vec![jet(breaks[0])];
    for w in breaks.windows(2) {
        let mut ahead = vec![(w[1], jet(w[1]))];
        while let Some((b, jb)) = ahead.pop() {
            let a = at[at.len() - 1];
            if b - a <= whole * f64::EPSILON.sqrt() || close(a, &jets[jets.len() - 1], b, &jb) {
                at.push(b);
                jets.push(jb);
            } else {
                let mid = 0.5 * (a + b);
                ahead.push((b, jb));
                ahead.push((mid, jet(mid)));
            }
        }
    }
    (at, jets)
}

/// A quintic within `tol` of `f`, which gives a homogeneous point and its first two derivatives. `breaks` holds the ends
/// and any place where `f` is not smooth.
pub fn fit(breaks: &[f64], tol: f64, f: &dyn Fn(f64) -> [H; 3]) -> BCurve {
    let close = |a: f64, ja: &[H; 3], b: f64, jb: &[H; 3]| {
        let c = hermite(&[a, b], &[*ja, *jb]);
        PLACES.iter().all(|&t| {
            let x = a + (b - a) * t;
            crate::drop(c.homogeneous(x, 0)[0]).dist(crate::drop(f(x)[0])) <= tol
        })
    };
    let (at, jets) = places(breaks, f, &close);
    hermite(&at, &jets)
}

/// A surface within `tol` of the sweep of a curve whose control points move as `f` says.
pub fn skin_fit(degree: usize, knots: &[f64], breaks: &[f64], tol: f64, f: &dyn Fn(f64) -> Section) -> BSurface {
    let close = |a: f64, ja: &Section, b: f64, jb: &Section| {
        PLACES.iter().all(|&t| {
            let x = a + (b - a) * t;
            let is = f(x);
            (0..is[0].len()).all(|k| {
                let end = |j: &Section| [j[0][k], j[1][k], j[2][k]];
                let c = hermite(&[a, b], &[end(ja), end(jb)]);
                // The surface is a mean of its control points, so it is as close as they are.
                crate::drop(c.homogeneous(x, 0)[0]).dist(crate::drop(is[0][k])) <= tol
            })
        })
    };
    let (at, rows) = places(breaks, f, &close);
    skin(degree, knots, &at, &rows)
}

/// The spline of this degree on these knots that has `f`'s values at the Greville points.
pub fn interpolate(degree: usize, knots: &[f64], f: &dyn Fn(f64) -> H) -> BCurve {
    let at = greville(knots, degree);
    let points = solve(degree, knots, &at, at.iter().map(|&x| f(x)).collect());
    BCurve { degree, knots: knots.to_vec(), points }
}

fn solve(degree: usize, knots: &[f64], at: &[f64], values: Vec<H>) -> Vec<H> {
    let rows = at
        .iter()
        .enumerate()
        .map(|(i, &x)| {
            let s = span(knots, degree, x);
            let n = basis::<ANY>(knots, degree, s, x, 0);
            let mut row = vec![0.0; 2 * degree + 1];
            for j in 0..degree + 1 {
                // The function s - p + j, in the band about i.
                let c = s + j;
                if c >= i && c - i <= 2 * degree {
                    row[c - i] = n[0][j];
                }
            }
            row
        })
        .collect();
    numeric::solve::banded(rows, degree, values)
}

/// The tensor product of the same.
pub fn interpolate_surface(degree: [usize; 2], knots: [Vec<f64>; 2], f: &dyn Fn(f64, f64) -> H) -> BSurface {
    let (us, vs) = (greville(&knots[0], degree[0]), greville(&knots[1], degree[1]));
    let mut rows = Vec::with_capacity(us.len() * vs.len());
    for &u in &us {
        let row = solve(degree[1], &knots[1], &vs, vs.iter().map(|&v| f(u, v)).collect());
        for p in row {
            rows.push(p);
        }
    }
    let m = vs.len();
    let mut points = rows.clone();
    for j in 0..m {
        let column = solve(degree[0], &knots[0], &us, (0..us.len()).map(|i| rows[i * m + j]).collect());
        for (i, p) in column.into_iter().enumerate() {
            points[i * m + j] = p;
        }
    }
    BSurface { degree, knots, size: [us.len(), m], points }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{drop, lift};
    use geom::{v3, V3};

    fn wiggle() -> BCurve {
        let points: Vec<H> = [(0.0, 0.0, 1.0), (1.0, 2.0, 0.7), (3.0, -1.0, 2.0), (4.0, 1.0, 1.0), (6.0, 0.0, 1.5)]
            .iter()
            .map(|&(x, y, w)| lift(v3(x, y, x * y), w))
            .collect();
        BCurve::new(3, vec![0.0, 0.0, 0.0, 0.0, 0.4, 1.0, 1.0, 1.0, 1.0], points).unwrap()
    }

    #[test]
    fn derivatives() {
        let c = wiggle();
        let h = 1e-4;
        for x in [0.1, 0.39, 0.6, 0.95] {
            let j = c.jet(x, 3);
            for k in 0..3 {
                let d = (c.jet(x + h, k)[k] - c.jet(x - h, k)[k]) / (2.0 * h);
                assert!(d.dist(j[k + 1]) < 1e-4 * (1.0 + j[k + 1].norm()), "{x} {k} {:?} {:?}", d, j[k + 1]);
            }
        }
    }

    #[test]
    fn splits_and_rewrites() {
        let c = wiggle();
        let d = c.between(0.2, 0.7);
        let e = c.written(5, &c.knots_in(5));
        let r = c.reversed();
        for i in 0..11 {
            let x = 0.2 + 0.05 * i as f64;
            assert!(c.point(x).dist(d.point(x)) < 1e-14);
            assert!(c.point(x).dist(e.point(x)) < 1e-13, "{}", c.point(x).dist(e.point(x)));
            assert!(c.point(x).dist(r.point(1.0 - x)) < 1e-14);
        }
        assert!(c.kinks().is_empty());
    }

    #[test]
    fn fits_a_circle() {
        let tol = 1e-10;
        let f = |t: f64| {
            let (s, c) = t.sin_cos();
            [lift(v3(c, s, 0.0), 1.0), [-s, c, 0.0, 0.0], [-c, -s, 0.0, 0.0]]
        };
        let c = fit(&[0.0, 6.0], tol, &f);
        for i in 0..1000 {
            let x = 0.006 * i as f64;
            assert!((c.point(x).norm() - 1.0).abs() < 1.5 * tol);
        }
        // A piece of length h is off by h⁶ / 46080 at most, and halving leaves none shorter than half of what would do.
        let h = (46080.0 * tol).powf(1.0 / 6.0);
        assert!(c.breaks().len() as f64 <= 2.0 * 6.0 / h + 1.0, "{}", c.breaks().len());
        // Second derivatives run on across the breaks.
        for b in &c.breaks()[1..3] {
            assert!(c.jet(b - 1e-9, 2)[2].dist(c.jet(b + 1e-9, 2)[2]) < 1e-3);
        }
    }

    #[test]
    fn surface() {
        let f = |u: f64, v: f64| lift(v3(u, v, u * u * v - v * v * v), 1.0);
        let k = vec![0.0, 0.0, 0.0, 0.0, 0.3, 1.0, 1.0, 1.0, 1.0];
        let s = interpolate_surface([3, 3], [k.clone(), k], &f);
        let p = s.patch(0.4, 0.7, 2);
        assert!(p.p.dist(drop(f(0.4, 0.7))) < 1e-14);
        assert!(p.uv.dist(v3(0.0, 0.0, 0.8)) < 1e-12);
        assert!(p.vv.dist(v3(0.0, 0.0, -4.2)) < 1e-12);
        let t = s.between([0.1, 0.5], [0.2, 0.9]).swapped();
        assert!(t.point(0.7, 0.4).dist(p.p) < 1e-14);
        assert!(s.iso(0, 0.7).point(0.4).dist(p.p) < 1e-14);
        assert_eq!(V3::ZERO, v3(0.0, 0.0, 0.0));
    }
}
