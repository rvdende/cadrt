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

/// The parameter in `[a, b]` of the curve's point nearest to `p`. Stretches whose control points' box is farther away
/// than the best found so far are passed over, and others halved until Newton's method is sure to hold.
pub fn nearest(c: &BCurve, p: V3, a: f64, b: f64) -> f64 {
    let mut best = a;
    let mut dist = c.point(a).dist(p);
    let end = c.point(b).dist(p);
    if end < dist {
        best = b;
        dist = end;
    }
    let mut todo: Vec<(f64, f64, f64)> = Vec::new();
    let mut from = a;
    for k in c.breaks() {
        if k > a && k < b {
            todo.push((c.bounds(from, k).dist2(p).sqrt(), from, k));
            from = k;
        }
    }
    todo.push((c.bounds(from, b).dist2(p).sqrt(), from, b));
    // The nearest boxes last, to be taken first.
    todo.sort_by(|x, y| y.0.total_cmp(&x.0));
    while let Some((gap, lo, hi)) = todo.pop() {
        if gap >= dist {
            continue;
        }
        let mid = 0.5 * (lo + hi);
        let t = foot(c, p, mid);
        if t >= a && t <= b {
            let d = c.point(t).dist(p);
            if d < dist {
                dist = d;
                best = t;
            }
        }
        // Where the direction to the curve turns less than the curve does, one foot is all there is: the derivative
        // of the distance, (C - p) · C′, rises over the whole stretch.
        let piece = c.between(lo, hi);
        if rises(&piece, p) || hi - lo <= f64::EPSILON.sqrt() * (b - a) {
            continue;
        }
        for (x, y) in [(lo, mid), (mid, hi)] {
            let near = c.between(x, y);
            let [r, s] = near.range();
            todo.push((near.bounds(r, s).dist2(p).sqrt(), x, y));
        }
        let n = todo.len();
        if todo[n - 2].0 < todo[n - 1].0 {
            todo.swap(n - 2, n - 1);
        }
    }
    best
}

/// Whether the curve's own control polygon shows that its distance from `p` has one valley at most: every leg of the
/// polygon makes an acute angle with every other, so that the curve's direction stays in a cone, and `p` is nearer
/// than the cone lets the curve bend back.
fn rises(c: &BCurve, p: V3) -> bool {
    let q: Vec<V3> = c.points.iter().map(|&h| nurbs::drop(h)).collect();
    let chord = q[q.len() - 1] - q[0];
    let axis = chord.unit();
    let mut widest: f64 = 0.0;
    for w in q.windows(2) {
        let leg = w[1] - w[0];
        if leg.norm() > 0.0 {
            widest = widest.max(leg.angle(axis));
        }
    }
    // The curve turns by 2 · widest over a length of at least the chord, so its radius is about chord / (2 widest).
    let far = q.iter().map(|x| x.dist(p)).fold(0.0, f64::max);
    widest < std::f64::consts::FRAC_PI_4 && 2.0 * widest * far < chord.norm()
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
