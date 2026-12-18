// SPDX-License-Identifier: MIT OR Apache-2.0
//! Searches on spline curves.

use geom::V3;
use nurbs::BCurve;

/// Newton's method for the foot of `p` on the curve, from `guess`, kept within the curve.
pub fn foot(c: &BCurve, p: V3, guess: f64) -> f64 {
    let [a, b] = c.range();
    let mut t = guess.max(a).min(b);
    let mut last = f64::INFINITY;
    loop {
        let j = c.jet(t, 2);
        let d = j[0] - p;
        let slope = d.dot(j[1]);
        let mut bend = j[1].norm2() + d.dot(j[2]);
        if !(bend > 0.0) {
            // Not a valley here: Gauss and Newton's step always goes down.
            bend = j[1].norm2();
        }
        if bend == 0.0 {
            return t;
        }
        let next = (t - slope / bend).max(a).min(b);
        let step = (next - t).abs();
        // Steps shrink as squares until only rounding moves them.
        if step >= last || step <= f64::EPSILON * (b - a) {
            return if step < last { next } else { t };
        }
        last = step;
        t = next;
    }
}

/// The parameter in `[a, b]` of the curve's point nearest to `p`.
///
/// Between two knots the distance from `p` is least at an end or where its square's derivative is nought. That is a
/// polynomial, all of whose roots we find. Pieces whose control points' box is farther away than the best so far are
/// passed over.
pub fn nearest(c: &BCurve, p: V3, a: f64, b: f64) -> f64 {
    let mut ends = vec![a];
    for k in c.breaks() {
        if k > a && k < b {
            ends.push(k);
        }
    }
    ends.push(b);
    let mut best = (a, f64::INFINITY);
    let better = |t: f64, best: &mut (f64, f64)| {
        let d = c.point(t).dist(p);
        if d < best.1 {
            *best = (t, d);
        }
    };
    let mut order: Vec<(f64, f64, f64)> = Vec::with_capacity(ends.len());
    for w in ends.windows(2) {
        order.push((c.bounds(w[0], w[1]).dist2(p).sqrt(), w[0], w[1]));
    }
    order.sort_by(|x, y| x.0.total_cmp(&y.0));
    better(b, &mut best);
    for (gap, lo, hi) in order {
        if gap >= best.1 {
            break;
        }
        better(lo, &mut best);
        for t in feet(&c.between(lo, hi), p) {
            let t = foot(c, p, lo + (hi - lo) * t);
            if t >= a && t <= b {
                better(t, &mut best);
            }
        }
    }
    best.0
}

/// Where in [0, 1] the distance from `p` to a curve with no inner knots may be least: with `D = P - p w` the square is
/// `D·D / w²`, and the sign of its derivative that of `D·D′ w - D·D w′`.
fn feet(c: &BCurve, p: V3) -> Vec<f64> {
    use numeric::roots::{bernstein, derivative, product};
    let w: Vec<f64> = c.points.iter().map(|h| h[3]).collect();
    let sides = [0, 1, 2].map(|k| c.points.iter().map(|h| h[k] - p.at(k) * h[3]).collect::<Vec<f64>>());
    let sum = |f: &dyn Fn(&[f64]) -> Vec<f64>| {
        let mut out = f(&sides[0]);
        for s in &sides[1..] {
            for (x, y) in out.iter_mut().zip(f(s)) {
                *x += y;
            }
        }
        out
    };
    let mut slope = sum(&|d| product(d, &derivative(d)));
    if !c.is_polynomial() {
        let (a, b) = (product(&slope, &w), product(&sum(&|d| product(d, d)), &derivative(&w)));
        slope = a.iter().zip(&b).map(|(x, y)| x - y).collect();
    }
    // About a point as far from all of the curve there is nothing but rounding.
    let heavy = w.iter().fold(0.0, |m: f64, x| m.max(*x));
    let far = c.points.iter().map(|h| nurbs::drop(*h).dist(p)).fold(0.0, f64::max);
    let long: f64 = c.points.windows(2).map(|q| nurbs::drop(q[0]).dist(nurbs::drop(q[1]))).sum();
    bernstein(&slope, numeric::tol::noise(far * long * heavy * heavy * heavy))
}

pub fn sample(c: &BCurve, a: f64, b: f64, sag: f64) -> Vec<f64> {
    let mut out = vec![a];
    let mut from = a;
    let mut ends: Vec<f64> = c.breaks().into_iter().filter(|&k| k > a && k < b).collect();
    ends.push(b);
    for e in ends {
        let mut ahead = vec![(e, c.point(e))];
        let mut p = c.point(from);
        while let Some((t, q)) = ahead.pop() {
            let mid = 0.5 * (from + t);
            let m = c.point(mid);
            let flat = |s: f64| {
                let x = c.point(from + (t - from) * s);
                off(x, p, q) <= sag
            };
            if t - from <= f64::EPSILON.sqrt() * (b - a) || off(m, p, q) <= sag && flat(0.25) && flat(0.75) {
                out.push(t);
                from = t;
                p = q;
            } else {
                ahead.push((t, q));
                ahead.push((mid, m));
            }
        }
    }
    out
}

/// The distance from `x` to the segment from `p` to `q`.
pub fn off(x: V3, p: V3, q: V3) -> f64 {
    let d = q - p;
    let l = d.norm2();
    if l == 0.0 {
        return x.dist(p);
    }
    let t = ((x - p).dot(d) / l).max(0.0).min(1.0);
    x.dist(p + d * t)
}

/// The integral of `f` from `a` to `b`, each stretch halved until the rule agrees with itself.
///
/// `size` is how large the terms that make up the integral are before any of them cancel. Rounding leaves half a unit of
/// that for each point of the rule, and no halving mends it: the integral may be nought, so it is no measure itself.
pub fn integral(rule: &[(f64, f64)], a: f64, b: f64, size: f64, f: &dyn Fn(f64) -> f64) -> f64 {
    let sum = |a: f64, b: f64| rule.iter().map(|&(x, w)| w * f(a + (b - a) * x)).sum::<f64>() * (b - a);
    let fine = size * rule.len() as f64 * 0.5 * f64::EPSILON;
    let mut total = 0.0;
    let mut todo = vec![(a, b, sum(a, b))];
    while let Some((a, b, whole)) = todo.pop() {
        let mid = 0.5 * (a + b);
        let (x, y) = (sum(a, mid), sum(mid, b));
        // The halves' error is far below their difference from the whole, the rule's order being 2 n.
        if (x + y - whole).abs() <= fine || mid <= a || mid >= b {
            total += x + y;
        } else {
            todo.push((a, mid, x));
            todo.push((mid, b, y));
        }
    }
    total
}
