// SPDX-License-Identifier: MIT OR Apache-2.0
use geom::{v2, Bounds, Frame, V2, V3};
use nurbs::{BCurve, BSurface, Patch};

/// A spline surface made ready for searches.
#[derive(Debug)]
pub struct Sheet {
    pub s: BSurface,
    /// Whether the surface closes on itself smoothly, each way.
    pub wraps: [bool; 2],
    /// The points that whole edges of the parameters' rectangle shrink to: `poles[k]` at the first and the last value of
    /// parameter `k`.
    pub poles: [[Option<V3>; 2]; 2],
    pub bounds: Bounds,
    close: f64,
    cells: Vec<Cell>,
}

/// A rectangle of parameters over which the surface turns little, and a box round it.
#[derive(Debug)]
pub struct Cell {
    pub u: [f64; 2],
    pub v: [f64; 2],
    pub bounds: Bounds,
}

/// How far the control polygons of a cell may turn. Newton's method from its middle then finds the one foot it has of
/// any point nearer than the surface's radius. The answer does not rest on it: cells are only where searches start.
const TURNING: f64 = std::f64::consts::FRAC_PI_8;

/// The smallest cell, as a part of the surface. About a pole the direction turns at every scale.
const SMALLEST: f64 = 1.0 / 64.0;

impl Sheet {
    pub fn new(s: BSurface) -> Sheet {
        let whole = [s.range(0), s.range(1)];
        let bounds = s.bounds(whole[0], whole[1]);
        let size = bounds.diagonal();
        let close = numeric::Tol::of(size, bounds.reach()).merge;
        let wraps = [s.wraps(0, close), s.wraps(1, close)];
        let poles = [0, 1].map(|way| [0, 1].map(|end| pole(&s, way, end, close)));
        let mut cells = Vec::new();
        for u in s.breaks(0).windows(2) {
            for v in s.breaks(1).windows(2) {
                let piece = s.between([u[0], u[1]], [v[0], v[1]]);
                divide(&piece, size * SMALLEST, close, &mut cells);
            }
        }
        Sheet { s, wraps, poles, bounds, close, cells }
    }

    /// The length below which two of the surface's points are one.
    pub fn close(&self) -> f64 {
        self.close
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    pub fn range(&self, way: usize) -> [f64; 2] {
        self.s.range(way)
    }

    /// The parameters brought into the surface's range: round it where it closes, and to its edge where it does not.
    pub fn into_range(&self, q: V2) -> V2 {
        let fix = |x: f64, way: usize| {
            let [a, b] = self.s.range(way);
            if self.wraps[way] {
                let y = x - ((x - a) / (b - a)).floor() * (b - a);
                if y >= b { a } else { y }
            } else {
                x.max(a).min(b)
            }
        };
        v2(fix(q.x, 0), fix(q.y, 1))
    }

    pub fn patch(&self, u: f64, v: f64, order: usize) -> Patch {
        let q = self.into_range(v2(u, v));
        self.s.patch(q.x, q.y, order)
    }

    /// Newton's method for the foot of `p`, from `guess`, and its distance.
    pub fn foot(&self, p: V3, guess: V2) -> (V2, f64) {
        let mut q = self.into_range(guess);
        let mut last = f64::INFINITY;
        let size = [self.s.range(0), self.s.range(1)].map(|r| r[1] - r[0]);
        let mut gap = self.s.point(q.x, q.y).dist(p);
        loop {
            let j = self.s.patch(q.x, q.y, 2);
            let d = j.p - p;
            let g = [d.dot(j.u), d.dot(j.v)];
            let (e, f, h) = (j.u.norm2(), j.u.dot(j.v), j.v.norm2());
            let full = [e + d.dot(j.uu), f + d.dot(j.uv), h + d.dot(j.vv)];
            let valley = full[0] > 0.0 && full[0] * full[2] - full[1] * full[1] > 0.0;
            let [a, b, c] = if valley { full } else { [e, f, h] };
            let mut step = match numeric::solve::two(a, b, b, c, g) {
                Some([x, y]) => v2(-x, -y),
                // Degenerate one way, as at a pole: go along the way that moves.
                None if e >= h && e > 0.0 => v2(-g[0] / e, 0.0),
                None if h > 0.0 => v2(0.0, -g[1] / h),
                None => return (q, gap),
            };
            // At an edge of the surface a step across it is no step, and the other way is solved by itself.
            for way in 0..2 {
                let [lo, hi] = self.s.range(way);
                let (x, dx) = if way == 0 { (q.x, step.x) } else { (q.y, step.y) };
                if !self.wraps[way] && (x <= lo && dx < 0.0 || x >= hi && dx > 0.0) {
                    step = if way == 0 {
                        v2(0.0, if c > 0.0 { -g[1] / c } else { 0.0 })
                    } else {
                        v2(if a > 0.0 { -g[0] / a } else { 0.0 }, 0.0)
                    };
                }
            }
            let mut next = self.into_range(q + step);
            let mut there = self.s.point(next.x, next.y).dist(p);
            // A step that goes up is halved until it does not.
            while there > gap && step.norm() > f64::EPSILON * size[0].max(size[1]) {
                step = step * 0.5;
                next = self.into_range(q + step);
                there = self.s.point(next.x, next.y).dist(p);
            }
            let moved = (step.x / size[0]).abs().max((step.y / size[1]).abs());
            if there > gap || moved >= last && there >= gap {
                return (q, gap);
            }
            q = next;
            gap = there;
            if moved <= f64::EPSILON {
                return (q, gap);
            }
            last = moved;
        }
    }

    /// The foot of `p` on the surface run on past its edges by the same polynomials, by Newton's method from `guess`.
    /// `None` where that leads away, or to a point that others near it are nearer than, as it can at a pole.
    pub fn beyond(&self, p: V3, guess: V2) -> Option<V2> {
        let size = [self.s.range(0), self.s.range(1)].map(|r| r[1] - r[0]);
        let mut q = guess;
        let mut last = f64::INFINITY;
        loop {
            let j = self.s.patch(q.x, q.y, 2);
            let d = j.p - p;
            let (a, b, c) = (j.u.norm2() + d.dot(j.uu), j.u.dot(j.v) + d.dot(j.uv), j.v.norm2() + d.dot(j.vv));
            let [x, y] = numeric::solve::two(a, b, b, c, [d.dot(j.u), d.dot(j.v)])?;
            q = v2(q.x - x, q.y - y);
            for way in 0..2 {
                let [lo, hi] = self.s.range(way);
                let x = if way == 0 { &mut q.x } else { &mut q.y };
                if self.wraps[way] {
                    *x -= ((*x - lo) / (hi - lo)).floor() * (hi - lo);
                } else if *x < lo - size[way] || *x > hi + size[way] {
                    return None;
                }
            }
            let moved = (x / size[0]).abs().max((y / size[1]).abs());
            // Near the foot each step squares the last. When steps stop falling, rounding is all that is left of them.
            if moved <= f64::EPSILON || moved >= last {
                let least = a > 0.0 && a * c - b * b > 0.0;
                return if least && moved.min(last) <= f64::EPSILON.sqrt() { Some(q) } else { None };
            }
            last = moved;
        }
    }

    /// The parameters of the surface's point nearest to `p`, and its distance.
    pub fn nearest(&self, p: V3) -> (V2, f64) {
        self.nearer(p, (v2(0.0, 0.0), f64::INFINITY))
    }

    /// The nearest point, given one and its distance: only cells that come nearer are searched.
    pub fn nearer(&self, p: V3, known: (V2, f64)) -> (V2, f64) {
        let mut best = known;
        let mut order: Vec<(f64, usize)> = Vec::new();
        for (i, c) in self.cells.iter().enumerate() {
            let gap = c.bounds.dist2(p);
            if gap < best.1 * best.1 {
                order.push((gap, i));
            }
        }
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (gap, i) in order {
            if gap >= best.1 * best.1 {
                break;
            }
            let c = &self.cells[i];
            let found = self.foot(p, v2(0.5 * (c.u[0] + c.u[1]), 0.5 * (c.v[0] + c.v[1])));
            if found.1 < best.1 {
                best = found;
            }
        }
        best
    }

    /// Which edge of the parameters' rectangle shrinks to this point: the parameter it is an edge of, and its value.
    pub fn pole(&self, p: V3) -> Option<(usize, f64)> {
        for way in 0..2 {
            for end in 0..2 {
                if self.poles[way][end].is_some_and(|x| x.dist(p) <= self.close) {
                    return Some((way, self.s.range(way)[end]));
                }
            }
        }
        None
    }

    /// The parameters of a point of the surface, tried first from a guess. At a pole any value of the other parameter
    /// gives the point, and the guess's is kept.
    pub fn invert(&self, p: V3, guess: Option<V2>) -> V2 {
        if let Some(g) = guess {
            if let Some((way, x)) = self.pole(p) {
                return if way == 0 { v2(x, g.y) } else { v2(g.x, x) };
            }
            let (q, gap) = self.foot(p, g);
            if gap <= self.close {
                return q;
            }
        }
        self.nearest(p).0
    }
}

/// The point that an edge of the rectangle shrinks to, if its control points are all within `close` of one.
fn pole(s: &BSurface, way: usize, end: usize, close: f64) -> Option<V3> {
    let [n, m] = s.size;
    let i = if end == 0 { 0 } else { s.size[way] - 1 };
    let at = |j: usize| nurbs::drop(if way == 0 { s.points[i * m + j] } else { s.points[j * m + i] });
    let first = at(0);
    let count = if way == 0 { m } else { n };
    if (1..count).all(|j| at(j).dist(first) <= close) { Some(first) } else { None }
}

fn divide(s: &BSurface, smallest: f64, close: f64, out: &mut Vec<Cell>) {
    let (u, v) = (s.range(0), s.range(1));
    let bounds = s.bounds(u, v);
    let turn = [0, 1].map(|way| turning(s, way, close));
    if bounds.diagonal() > smallest && (turn[0] > TURNING || turn[1] > TURNING) {
        // Halved along the lines that turn the most.
        if turn[0] >= turn[1] {
            let mid = 0.5 * (u[0] + u[1]);
            divide(&s.between([u[0], mid], v), smallest, close, out);
            divide(&s.between([mid, u[1]], v), smallest, close, out);
        } else {
            let mid = 0.5 * (v[0] + v[1]);
            divide(&s.between(u, [v[0], mid]), smallest, close, out);
            divide(&s.between(u, [mid, v[1]]), smallest, close, out);
        }
        return;
    }
    out.push(Cell { u, v, bounds });
}

/// The widest angle between a leg of the control net along `way` and the chord of its line. Legs no longer than `close`,
/// as at a pole, are points and have no direction.
fn turning(s: &BSurface, way: usize, close: f64) -> f64 {
    let [n, m] = s.size;
    let at = |i: usize, j: usize| nurbs::drop(if way == 0 { s.points[j * m + i] } else { s.points[i * m + j] });
    let (lines, count) = if way == 0 { (m, n) } else { (n, m) };
    let mut widest: f64 = 0.0;
    for i in 0..lines {
        let chord = at(i, count - 1) - at(i, 0);
        for j in 1..count {
            let leg = at(i, j) - at(i, j - 1);
            if leg.norm() > close {
                widest = widest.max(leg.angle(chord));
            }
        }
    }
    widest
}

/// The surface that a curve sweeps as it turns about a frame's z, from the angle `lo` to `hi`: u is the turn and v runs
/// along the curve. Each control point turns through a rational arc.
pub fn revolved(c: &BCurve, f: &Frame, lo: f64, hi: f64) -> BSurface {
    let unit = crate::Curve::Circle { f: Frame::WORLD, r: 1.0 }.to_spline(lo, hi);
    let mut points = Vec::with_capacity(unit.points.len() * c.points.len());
    for a in &unit.points {
        // The arc's point over its weight: (cos, sin) stretched to the corner between two ends.
        let (cos, sin, w) = (a[0] / a[3], a[1] / a[3], a[3]);
        for h in &c.points {
            let p = f.local(nurbs::drop(*h));
            let q = f.point(p.x * cos - p.y * sin, p.x * sin + p.y * cos, p.z);
            points.push(nurbs::lift(q, w * h[3]));
        }
    }
    BSurface {
        degree: [2, c.degree],
        size: [unit.points.len(), c.points.len()],
        knots: [unit.knots, c.knots.clone()],
        points,
    }
}
