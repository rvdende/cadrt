// SPDX-License-Identifier: MIT OR Apache-2.0
//! Smooth functions as polynomials: interpolated at Chebyshev's points, halved until that is close, and kept by their
//! Bernstein coefficients, between whose least and greatest the polynomial lies.

use crate::{roots, solve};

/// The degree of every piece. It decides only the cost: a piece that needs more is halved.
pub const DEGREE: usize = 8;
const N: usize = DEGREE + 1;

/// A piece this small a part of the whole is taken as it is. Halving goes so far only about a corner of the function, and
/// past the root of the rounding its parameter can no longer be told apart.
const LEAST: f64 = 1.0 / (1u64 << 26) as f64;

/// Interpolation on [0, 1].
#[derive(Clone, Debug)]
pub struct Rule {
    pub nodes: Vec<f64>,
    /// Rows that take values at the nodes to Bernstein coefficients.
    bernstein: Vec<Vec<f64>>,
    /// Rows that take them to the last two Chebyshev coefficients, whose size says how well the polynomial has settled.
    tail: [Vec<f64>; 2],
}

/// A polynomial over a stretch, by its Bernstein coefficients.
#[derive(Clone, Debug)]
pub struct Piece {
    pub range: [f64; 2],
    pub c: Vec<f64>,
}

/// A stretch on which a function is nought to within a tolerance.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub range: [f64; 2],
    /// Where it is nought, or if it nowhere is, where it is nearest.
    pub at: f64,
    /// Its sign just before and just after. Nought where the function ends there.
    pub signs: [f64; 2],
}

impl Rule {
    pub fn new() -> Rule {
        let angle = |i: usize| std::f64::consts::PI * (i as f64 + 0.5) / N as f64;
        let nodes: Vec<f64> = (0..N).map(|i| 0.5 - 0.5 * angle(i).cos()).collect();
        let mut bernstein = vec![vec![0.0; N]; N];
        for i in 0..N {
            // The coefficients of the polynomial that is 1 at this node and nought at the others.
            let mut a = Vec::with_capacity(N * N);
            for &x in &nodes {
                let mut c = 1.0;
                for j in 0..N {
                    a.push(c * x.powi(j as i32) * (1.0 - x).powi((DEGREE - j) as i32));
                    c = c * (DEGREE - j) as f64 / (j + 1) as f64;
                }
            }
            let mut b = vec![0.0; N];
            b[i] = 1.0;
            if let Some(x) = solve::dense(a, b, N) {
                for j in 0..N {
                    bernstein[j][i] = x[j];
                }
            }
        }
        let row = |k: usize| (0..N).map(|i| 2.0 / N as f64 * (k as f64 * angle(i)).cos()).collect();
        Rule { nodes, bernstein, tail: [row(DEGREE - 1), row(DEGREE)] }
    }

    fn coefficients(&self, values: &[f64]) -> Vec<f64> {
        self.bernstein.iter().map(|r| dot(r, values)).collect()
    }

    /// How much of the function the polynomial may miss. The coefficients of a smooth function fall off at least
    /// geometrically, so what is left out is of the size of the last ones kept.
    fn missed(&self, values: &[f64]) -> f64 {
        dot(&self.tail[0], values).abs() + dot(&self.tail[1], values).abs()
    }
}

impl Default for Rule {
    fn default() -> Rule {
        Rule::new()
    }
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

impl Piece {
    fn at(&self, t: f64) -> f64 {
        self.range[0] + (self.range[1] - self.range[0]) * t
    }

    pub fn value(&self, x: f64) -> f64 {
        roots::value(&self.c, (x - self.range[0]) / (self.range[1] - self.range[0]))
    }
}

/// Polynomials within `fit` of `f` between the breaks, at which it may have corners. Stretches for which `skip` holds
/// are left out. Where `f` is not a number the stretch is halved.
pub fn pieces(
    rule: &Rule,
    breaks: &[f64],
    fit: f64,
    skip: &dyn Fn(f64, f64) -> bool,
    f: &dyn Fn(f64) -> f64,
) -> Vec<Piece> {
    let mut out = Vec::new();
    let whole = breaks[breaks.len() - 1] - breaks[0];
    for w in breaks.windows(2) {
        let mut todo = vec![(w[0], w[1])];
        while let Some((a, b)) = todo.pop() {
            if !(b > a) || skip(a, b) {
                continue;
            }
            let values: Vec<f64> = rule.nodes.iter().map(|&t| f(a + (b - a) * t)).collect();
            let small = b - a <= whole * LEAST;
            if rule.missed(&values) <= fit || small && values.iter().all(|x| x.is_finite()) {
                out.push(Piece { range: [a, b], c: rule.coefficients(&values) });
            } else if !small {
                let mid = 0.5 * (a + b);
                todo.push((mid, b));
                todo.push((a, mid));
            }
        }
    }
    out
}

/// The stretches on which the function is within `tol` of nought, rising.
pub fn contacts(pieces: &[Piece], tol: f64) -> Vec<Contact> {
    let mut out: Vec<Contact> = Vec::new();
    // The sign of the stretch just before, and where it ended.
    let mut before: Option<(f64, f64)> = None;
    for p in pieces {
        let joined = before.is_some_and(|b| b.1 == p.range[0]);
        let mut last = if joined { before.map_or(0.0, |b| b.0) } else { 0.0 };
        let mut open = joined && last == 0.0;
        if p.c.iter().all(|&x| x > tol) || p.c.iter().all(|&x| x < -tol) {
            let sign = p.c[0].signum();
            if open {
                if let Some(k) = out.last_mut() {
                    k.signs[1] = sign;
                }
            }
            before = Some((sign, p.range[1]));
            continue;
        }
        let level = |y: f64| roots::bernstein(&p.c.iter().map(|x| x - y).collect::<Vec<f64>>(), 0.0);
        let mut cuts = vec![0.0];
        for y in [-tol, tol] {
            for t in level(y) {
                cuts.push(t);
            }
        }
        cuts.push(1.0);
        cuts.sort_by(|a, b| a.total_cmp(b));
        for w in cuts.windows(2) {
            if w[1] <= w[0] {
                continue;
            }
            let y = roots::value(&p.c, 0.5 * (w[0] + w[1]));
            let (a, b) = (p.at(w[0]), p.at(w[1]));
            if y.abs() > tol {
                if open {
                    if let Some(k) = out.last_mut() {
                        k.signs[1] = y.signum();
                    }
                }
                open = false;
                last = y.signum();
                continue;
            }
            let (at, gap) = least(p, w[0], w[1]);
            match out.last_mut() {
                Some(k) if open => {
                    k.range[1] = b;
                    let old = pieces.iter().find(|q| k.at >= q.range[0] && k.at <= q.range[1]).map_or(tol, |q| q.value(k.at));
                    if gap < old.abs() {
                        k.at = at;
                    }
                }
                _ => out.push(Contact { range: [a, b], at, signs: [last, 0.0] }),
            }
            open = true;
            last = 0.0;
        }
        before = Some((last, p.range[1]));
    }
    out
}

/// Where between two places of a piece the polynomial is nearest to nought, and how near.
fn least(p: &Piece, a: f64, b: f64) -> (f64, f64) {
    let slope = roots::derivative(&p.c);
    let mut best = (p.at(0.5 * (a + b)), f64::INFINITY);
    for t in roots::bernstein(&p.c, 0.0).into_iter().chain(roots::bernstein(&slope, 0.0)).chain([a, b]) {
        if t >= a && t <= b {
            let y = roots::value(&p.c, t).abs();
            if y < best.1 {
                best = (p.at(t), y);
            }
        }
    }
    best
}

/// A polynomial in two variables over a rectangle, by its Bernstein coefficients, those of the second variable together.
#[derive(Clone, Debug)]
struct Cell {
    u: [f64; 2],
    v: [f64; 2],
    n: usize,
    m: usize,
    c: Vec<f64>,
}

impl Cell {
    fn swapped(&self) -> Cell {
        let mut c = Vec::with_capacity(self.c.len());
        for j in 0..self.m {
            for i in 0..self.n {
                c.push(self.c[i * self.m + j]);
            }
        }
        Cell { u: self.v, v: self.u, n: self.m, m: self.n, c }
    }

    /// The derivative by the first variable, in units of the rectangle.
    fn slope(&self) -> Cell {
        let k = (self.n - 1) as f64;
        let mut c = Vec::with_capacity((self.n - 1) * self.m);
        for i in 0..self.n - 1 {
            for j in 0..self.m {
                c.push((self.c[(i + 1) * self.m + j] - self.c[i * self.m + j]) * k);
            }
        }
        Cell { n: self.n - 1, c, ..self.clone() }
    }

    fn halves(&self) -> [Cell; 2] {
        let mut lo = self.c.clone();
        let mut hi = self.c.clone();
        for j in 0..self.m {
            let line: Vec<f64> = (0..self.n).map(|i| self.c[i * self.m + j]).collect();
            let (a, b) = roots::halve(&line);
            for i in 0..self.n {
                lo[i * self.m + j] = a[i];
                hi[i * self.m + j] = b[i];
            }
        }
        let mid = 0.5 * (self.u[0] + self.u[1]);
        [Cell { u: [self.u[0], mid], c: lo, ..self.clone() }, Cell { u: [mid, self.u[1]], c: hi, ..self.clone() }]
    }

    /// All coefficients are beyond `tol` on one side of nought.
    fn clear(&self, tol: f64) -> bool {
        self.c.iter().all(|&x| x > tol) || self.c.iter().all(|&x| x < -tol)
    }

    /// Where the polynomial is nought, to within `tol`, all along a line across at one place `r` of the second variable:
    /// that place, and the polynomial over `v - r`.
    fn without_line(&self, tol: f64) -> Option<(f64, Cell)> {
        let m = self.m - 1;
        if m == 0 {
            return None;
        }
        let r = roots::bernstein(&self.c[..self.m], 0.0).into_iter().find(|&r| self.across(r).iter().all(|x| x.abs() <= tol))?;
        let mut c = Vec::with_capacity(self.n * m);
        for line in self.c.chunks(self.m) {
            // v - r is (1 - r) v - r (1 - v), so the coefficients, each times its binomial, follow from one another. We
            // start from the end that divides by the greater.
            let mut q = vec![0.0; m];
            let mut binomials = vec![1.0; m + 1];
            for j in 1..m + 1 {
                binomials[j] = binomials[j - 1] * (m + 1 - j) as f64 / j as f64;
            }
            if r <= 0.5 {
                for j in (0..m).rev() {
                    let above = if j + 1 < m { q[j + 1] } else { 0.0 };
                    q[j] = (line[j + 1] * binomials[j + 1] + r * above) / (1.0 - r);
                }
            } else {
                for j in 0..m {
                    let below = if j > 0 { q[j - 1] } else { 0.0 };
                    q[j] = ((1.0 - r) * below - line[j] * binomials[j]) / r;
                }
            }
            for j in 0..m {
                c.push(q[j] * m as f64 / (binomials[j] * (m - j) as f64));
            }
        }
        Some((r, Cell { m, c, ..self.clone() }))
    }

    /// The polynomial in the first variable at a place of the second.
    fn across(&self, v: f64) -> Vec<f64> {
        (0..self.n).map(|i| roots::value(&self.c[i * self.m..(i + 1) * self.m], v)).collect()
    }
}

/// A rectangle of a pair of parameters.
pub type Rect = [[f64; 2]; 2];

/// Places where the curve `f = 0` turns back in `v`, that is where `f` and its derivative by `u` are both nought, over
/// rectangles at whose borders alone `f` may have corners. Every closed piece of the curve has two, and so does every
/// place where it crosses itself. Where `f` is nought to within `tol` with its derivative all along a line, the two
/// surfaces it stands for touch there without crossing, and nothing is given.
///
/// `skip` tells of a rectangle that holds none of the curve.
pub fn turns(
    rule: &Rule,
    rects: &[Rect],
    tol: f64,
    fit: f64,
    skip: &dyn Fn(Rect) -> bool,
    f: &dyn Fn(f64, f64) -> f64,
) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    for r in rects {
        let size = [r[0][1] - r[0][0], r[1][1] - r[1][0]];
        let mut todo = vec![*r];
        while let Some([u, v]) = todo.pop() {
            if skip([u, v]) {
                continue;
            }
            let mut rows = Vec::with_capacity(N);
            for &s in &rule.nodes {
                let x = u[0] + (u[1] - u[0]) * s;
                rows.push(rule.nodes.iter().map(|&t| f(x, v[0] + (v[1] - v[0]) * t)).collect::<Vec<f64>>());
            }
            let along = rows.iter().map(|r| rule.missed(r)).fold(0.0, worse);
            let column = |j: usize| rows.iter().map(|r| r[j]).collect::<Vec<f64>>();
            let across = (0..N).map(|j| rule.missed(&column(j))).fold(0.0, worse);
            let small = u[1] - u[0] <= size[0] * LEAST && v[1] - v[0] <= size[1] * LEAST;
            if along + across <= fit || small {
                if rows.iter().flatten().all(|x| x.is_finite()) {
                    let half: Vec<Vec<f64>> = rows.iter().map(|r| rule.coefficients(r)).collect();
                    let mut c = vec![0.0; N * N];
                    for j in 0..N {
                        let line = rule.coefficients(&half.iter().map(|r| r[j]).collect::<Vec<f64>>());
                        for i in 0..N {
                            c[i * N + j] = line[i];
                        }
                    }
                    folds(rule, Cell { u, v, n: N, m: N, c }, tol, fit, &mut out);
                }
                continue;
            }
            // Halved the way it is farther from a polynomial.
            if across >= along {
                let mid = 0.5 * (u[0] + u[1]);
                todo.push([[u[0], mid], v]);
                todo.push([[mid, u[1]], v]);
            } else {
                let mid = 0.5 * (v[0] + v[1]);
                todo.push([u, [v[0], mid]]);
                todo.push([u, [mid, v[1]]]);
            }
        }
    }
    out
}

/// The greater, or infinity where one is no number.
fn worse(a: f64, b: f64) -> f64 {
    if b.is_nan() { f64::INFINITY } else { a.max(b) }
}

fn folds(rule: &Rule, whole: Cell, tol: f64, fit: f64, out: &mut Vec<[f64; 2]>) {
    if let Some((r, rest)) = whole.without_line(fit) {
        // A straight piece of the curve turns at each of its points. It crosses the rest where that meets it.
        for u in roots::bernstein(&rest.across(r), fit) {
            out.push([whole.u[0] + (whole.u[1] - whole.u[0]) * u, whole.v[0] + (whole.v[1] - whole.v[0]) * r]);
        }
        return folds(rule, rest, tol, fit, out);
    }
    let least = [(whole.u[1] - whole.u[0]) * LEAST, (whole.v[1] - whole.v[0]) * LEAST];
    let mut todo = vec![whole];
    while let Some(c) = todo.pop() {
        if c.clear(tol) {
            continue;
        }
        // A fold may lie on the border of two cells, as it does in anything symmetric, and rounding must not let each
        // leave it to the other: a slope counts as nought while it moves the value by less than the fit.
        let slope = c.slope();
        if slope.clear(fit) {
            continue;
        }
        if slope.slope().clear(0.0) {
            valley(rule, &c, &slope, tol, fit, out);
            continue;
        }
        // The value does not depend on u here: the curve runs straight across, and turns nowhere.
        if slope.c.iter().all(|x| x.abs() <= fit) {
            continue;
        }
        let part = [(c.u[1] - c.u[0]) / least[0], (c.v[1] - c.v[0]) / least[1]];
        if part[0] <= 1.0 && part[1] <= 1.0 {
            out.push([0.5 * (c.u[0] + c.u[1]), 0.5 * (c.v[0] + c.v[1])]);
            continue;
        }
        if part[0] >= part[1] {
            for h in c.halves() {
                todo.push(h);
            }
        } else {
            for h in c.swapped().halves() {
                todo.push(h.swapped());
            }
        }
    }
}

/// The folds of a cell in which the second derivative by `u` has one sign. For each `v` there is at most one `u` where
/// the first is nought, and the value there is a function of `v` alone, whose roots we take.
fn valley(rule: &Rule, c: &Cell, slope: &Cell, tol: f64, fit: f64, out: &mut Vec<[f64; 2]>) {
    let side = |i: usize| slope.c[i * slope.m..(i + 1) * slope.m].to_vec();
    let mut cuts = vec![0.0];
    for line in [side(0), side(slope.n - 1)] {
        for t in roots::bernstein(&line, 0.0) {
            cuts.push(t);
        }
    }
    cuts.push(1.0);
    cuts.sort_by(|a, b| a.total_cmp(b));
    let foot = |v: f64| {
        let line = slope.across(v);
        // At an end of the stretch the foot is on the cell's side, give or take a rounding.
        if line[0] * line[line.len() - 1] >= 0.0 {
            return if line[0].abs() <= line[line.len() - 1].abs() { 0.0 } else { 1.0 };
        }
        roots::between(&|u| roots::value(&line, u), 0.0, 1.0)
    };
    for w in cuts.windows(2) {
        if w[1] <= w[0] {
            continue;
        }
        let line = slope.across(0.5 * (w[0] + w[1]));
        let (a, b) = (line[0], line[line.len() - 1]);
        if a * b > 0.0 && a.abs().min(b.abs()) > fit {
            continue;
        }
        let low = |v: f64| roots::value(&c.across(v), foot(v));
        let found = pieces(rule, &[w[0], w[1]], fit, &|_, _| false, &low);
        for k in contacts(&found, tol) {
            if k.signs == [0.0, 0.0] {
                continue;
            }
            out.push([c.u[0] + (c.u[1] - c.u[0]) * foot(k.at), c.v[0] + (c.v[1] - c.v[0]) * k.at]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossings_and_touches() {
        let r = Rule::new();
        let f = |x: f64| x.sin();
        let p = pieces(&r, &[-1.0, 7.0], 1e-13, &|_, _| false, &f);
        let k = contacts(&p, 1e-12);
        let pi = std::f64::consts::PI;
        assert_eq!(k.len(), 3);
        for (c, x) in k.iter().zip([0.0, pi, 2.0 * pi]) {
            assert!((c.at - x).abs() < 1e-12 && c.signs[0] * c.signs[1] == -1.0, "{c:?}");
        }
        // A touch, and a stretch of nought.
        let g = |x: f64| if x < 2.0 { (x - 1.0).powi(2) } else { 1.0 - (x - 2.0) };
        let k = contacts(&pieces(&r, &[0.0, 2.0, 4.0], 1e-13, &|_, _| false, &g), 1e-12);
        assert_eq!(k.len(), 2, "{k:?}");
        assert!((k[0].at - 1.0).abs() < 1e-8 && k[0].signs == [1.0, 1.0]);
        let k = contacts(&pieces(&r, &[0.0, 1.0], 1e-13, &|_, _| false, &|_| 1e-14), 1e-12);
        assert!(k.len() == 1 && k[0].range == [0.0, 1.0] && k[0].signs == [0.0, 0.0]);
    }

    #[test]
    fn lines_that_cross() {
        let r = Rule::new();
        let on = |f: &dyn Fn(f64, f64) -> f64| turns(&r, &[[[-2.0, 2.1], [-2.0, 2.3]]], 1e-10, 1e-11, &|_| false, f);
        for f in [(|u: f64, v: f64| u * v) as fn(f64, f64) -> f64, |u, v| (v - 1.3) * (u * u + v * v - 2.5)] {
            let got = on(&f);
            assert!(got.len() < 8, "{got:?}");
            let node = |p: &&[f64; 2]| (f(p[0] + 1e-3, p[1]) - f(p[0], p[1])).abs() < 1e-11;
            assert!(got.iter().any(|p| f(p[0], p[1]).abs() < 1e-10 && node(&p)), "{got:?}");
        }
        assert!(on(&|u, v| u * v).iter().any(|p| p[0].hypot(p[1]) < 1e-10));
    }

    #[test]
    fn loops_and_nodes() {
        let r = Rule::new();
        let on = |f: &dyn Fn(f64, f64) -> f64| turns(&r, &[[[-2.0, 2.1], [-2.0, 2.3]]], 1e-10, 1e-11, &|_| false, f);
        // A tiny circle.
        let t = on(&|x, y| (x - 0.3).powi(2) + (y - 0.4).powi(2) - 1e-8);
        assert_eq!(t.len(), 2, "{t:?}");
        assert!(t.iter().all(|q| (q[0] - 0.3).abs() < 1e-8 && ((q[1] - 0.4).abs() - 1e-4).abs() < 1e-8), "{t:?}");
        // A lemniscate's node and its two turns in y either side.
        let t = on(&|x, y| (x * x + y * y).powi(2) - 2.0 * (x * x - y * y));
        assert!(t.iter().any(|q| q[0].abs() < 1e-5 && q[1].abs() < 1e-5), "{t:?}");
        assert!(t.iter().filter(|q| q[1].abs() > 0.4).count() >= 4);
        // Touching along a line.
        assert!(on(&|x, y| (x - 0.1 * y).powi(2)).is_empty());
        // Nothing.
        assert!(on(&|x, y| 1.0 + x * x + y * y).is_empty());
    }
}
