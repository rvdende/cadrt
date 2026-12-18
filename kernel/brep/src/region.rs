// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::Chart;
use geom::{v2, Affine, Bounds, V2, V3};
use shape::{Curve, Surface};

/// A stretch of a curve, run one way.
#[derive(Clone, Debug)]
pub struct Path {
    pub curve: Curve,
    pub range: [f64; 2],
    pub along: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    In,
    Out,
    /// On an edge, as nearly as a double can say.
    Edge,
}

/// Part of a surface to the left of loops, made ready to be asked about.
#[derive(Clone, Debug)]
pub struct Region {
    pub surface: Surface,
    pub flip: bool,
    pub loops: Vec<Vec<Path>>,
    pub chart: Chart,
    /// The loops in the chart.
    lines: Vec<Step>,
    /// How often the loops go round a point of the surface that is far from them: 1 for a ball's skin with a hole.
    base: f64,
}

/// A short stretch of a loop in the chart, run from `a` to `b`.
#[derive(Clone, Copy, Debug)]
struct Step {
    /// The loop.
    ring: usize,
    /// The path in it. None for a jump along a pole.
    path: Option<usize>,
    /// The parameters at the ends.
    t: [f64; 2],
    a: V2,
    b: V2,
    /// How far the curve strays from the chord at most.
    stray: f64,
}

/// Edges are drawn with chords this near them, as a part of their size. Every decision that this could change looks
/// at the curve itself, so it only sets how much is kept ready.
const DRAWN: f64 = 1.0 / 256.0;

/// Where in a stretch we take a point: the golden section, of all ratios the one farthest from the simple ones. What
/// other faces do at a point of a symmetric solid is likely to be special halfway, or a third or a quarter of the way.
const GOLDEN: f64 = 0.381_966_011_250_105_1;

impl Path {
    pub fn from(&self) -> V3 {
        self.curve.point(self.range[if self.along { 0 } else { 1 }])
    }

    pub fn to(&self) -> V3 {
        self.curve.point(self.range[if self.along { 1 } else { 0 }])
    }

    /// Parameters along the run, in the order they are met.
    pub fn sample(&self, sag: f64) -> Vec<f64> {
        let mut t = self.curve.sample(self.range[0], self.range[1], sag);
        if !self.along {
            t.reverse();
        }
        t
    }

    /// The unit tangent the way it is run.
    pub fn heading(&self, t: f64) -> V3 {
        let d = self.curve.tangent(t);
        if self.along { d } else { -d }
    }

    pub fn bounds(&self) -> Bounds {
        self.curve.bounds(self.range[0], self.range[1])
    }

    pub fn moved(&self, m: &Affine) -> Path {
        let (curve, [k, shift]) = self.curve.moved(m);
        Path { curve, range: self.range.map(|t| t * k + shift), along: self.along }
    }

    /// The same stretch run the other way.
    pub fn reversed(&self) -> Path {
        Path { along: !self.along, ..self.clone() }
    }
}

impl Region {
    pub fn new(surface: &Surface, flip: bool, loops: Vec<Vec<Path>>) -> Region {
        Region::drawn(surface, flip, loops, &|l| Chart::new(surface, l))
    }

    /// Other loops on this region's surface, in this region's chart. Where that is free to be laid another way, as on a
    /// ball or on all of a torus, it is laid clear of them.
    pub fn with(&self, loops: Vec<Vec<Path>>) -> Region {
        let free = self.loops.is_empty() || matches!(self.surface, Surface::Sphere { .. });
        let chart = |l: &[Vec<V3>]| if free { Chart::whole(&self.surface, l) } else { self.chart.clone() };
        Region::drawn(&self.surface, self.flip, loops, &chart)
    }

    fn drawn(surface: &Surface, flip: bool, loops: Vec<Vec<Path>>, chart: &dyn Fn(&[Vec<V3>]) -> Chart) -> Region {
        let size = loops.iter().flatten().fold(Bounds::EMPTY, |b, p| b.join(&p.bounds())).diagonal();
        let drawn: Vec<Vec<Vec<(f64, V3)>>> = loops
            .iter()
            .map(|l| {
                let of = |p: &Path| p.sample(size * DRAWN).into_iter().map(|t| (t, p.curve.point(t))).collect();
                l.iter().map(of).collect()
            })
            .collect();
        // Seen from the surface's own side the region is to the left of each loop, or of each loop run back.
        let chained: Vec<Vec<V3>> = drawn
            .iter()
            .map(|l| {
                let mut points: Vec<V3> = l.iter().flatten().map(|x| x.1).collect();
                if flip {
                    points.reverse();
                }
                points
            })
            .collect();
        let chart = chart(&chained);
        let mut out = Region { surface: surface.clone(), flip, loops, chart, lines: Vec::new(), base: 0.0 };
        let mut lines = Vec::new();
        for (i, l) in drawn.iter().enumerate() {
            let first = lines.len();
            for (j, p) in l.iter().enumerate() {
                let curve = &out.loops[i][j].curve;
                let mut at: Vec<V2> = Vec::with_capacity(p.len());
                let mut guess = None;
                for &(t, x) in p {
                    let q = out.limit(&out.loops[i][j], t, x, guess);
                    guess = Some(q);
                    at.push(out.chart.of(q));
                }
                for k in 1..p.len() {
                    out.draw(curve, i, j, [p[k - 1].0, p[k].0], at[k - 1], at[k], &mut lines);
                }
            }
            // Where two runs meet at a pole of the surface, its image is a line, and the loop follows it.
            let n = lines.len();
            for k in first..n {
                let next = if k + 1 == n { first } else { k + 1 };
                let (a, b): (Step, Step) = (lines[k], lines[next]);
                if a.b != b.a {
                    out.jump(i, a.b, b.a, &mut lines);
                }
            }
        }
        out.lines = lines;
        if out.chart.rim().is_some() {
            out.base = out.settle();
        }
        out
    }

    /// The parameters of a path's point. At a pole those are the limit along the path. A step of √ε toward the path's
    /// middle is as near as that can be had: nearer the pole, rounding turns the point by more than the path does.
    fn limit(&self, p: &Path, t: f64, x: V3, guess: Option<V2>) -> V2 {
        let Surface::Spline(s) = &self.chart.surface else { return self.chart.surface.invert(x, guess) };
        if s.pole(x).is_none() {
            return s.invert(x, guess);
        }
        let mid = 0.5 * (p.range[0] + p.range[1]);
        let beside = s.invert(p.curve.point(t + (mid - t) * f64::EPSILON.sqrt()), guess);
        s.invert(x, Some(beside))
    }

    /// The way along a pole's image from one point of it to another. A pole on the chart's rim is an arc. Either way
    /// round will do, as they differ by a whole turn about every point, which `settle` makes up for.
    fn jump(&self, ring: usize, a: V2, b: V2, out: &mut Vec<Step>) {
        let straight = |a: V2, b: V2| Step { ring, path: None, t: [0.0; 2], a, b, stray: 0.0 };
        if !self.chart.closed() {
            out.push(straight(a, b));
            return;
        }
        // Chords of an arc that keep within the drawing's closeness to it: 1 - cos(h / 2) ≤ DRAWN.
        let turn = a.cross(b).atan2(a.dot(b));
        let n = (turn.abs() / (2.0 * (1.0 - DRAWN).acos())).ceil().max(1.0) as usize;
        let mut last = a;
        for i in 1..n + 1 {
            let (s, c) = (turn * i as f64 / n as f64).sin_cos();
            let next = if i == n { b } else { v2(a.x * c - a.y * s, a.x * s + a.y * c) };
            out.push(straight(last, next));
            last = next;
        }
    }

    /// Cuts a stretch until its chords are near it in the chart too.
    fn draw(&self, c: &Curve, ring: usize, path: usize, t: [f64; 2], a: V2, b: V2, out: &mut Vec<Step>) {
        let mid = 0.5 * (t[0] + t[1]);
        let m = self.place(c.point(mid));
        // A parabola's own middle is its farthest from the chord. Twice that allows for one that is no parabola.
        let stray = 2.0 * off(m, a, b);
        if stray > 0.25 * a.dist(b) && mid != t[0] && mid != t[1] && a.dist(b) + stray > f64::EPSILON {
            self.draw(c, ring, path, [t[0], mid], a, m, out);
            self.draw(c, ring, path, [mid, t[1]], m, b, out);
        } else {
            out.push(Step { ring, path: Some(path), t, a, b, stray });
        }
    }

    /// A point of space in the chart.
    pub fn place(&self, p: V3) -> V2 {
        self.chart.of(self.chart.surface.invert(p, None))
    }

    /// The surface's parameters for a point of the chart.
    pub fn params(&self, x: V2) -> V2 {
        let q = self.chart.back(x);
        match self.surface {
            // The chart's ball is turned.
            Surface::Sphere { .. } => self.surface.invert(self.chart.surface.point(q), None),
            _ => q,
        }
    }

    /// How often the loops go round a point of the chart, leftward, or `None` for a point on one.
    fn wind(&self, x: V2) -> Option<f64> {
        let mut sum = 0.0;
        for s in &self.lines {
            sum += self.swept(s, x)?;
        }
        let n = (sum / shape::TURN).round();
        Some(if self.flip { -n } else { n })
    }

    /// How often one of the loops goes round a point of the surface in the chart, leftward as the face is seen. `None` for
    /// a point on it.
    pub fn around(&self, ring: usize, p: V3) -> Option<f64> {
        let x = self.place(p);
        let mut sum = 0.0;
        for s in self.lines.iter().filter(|s| s.ring == ring) {
            sum += self.swept(s, x)?;
        }
        let n = (sum / shape::TURN).round();
        Some(if self.flip { -n } else { n })
    }

    /// Whether one of the loops goes round the middle of the chart.
    pub fn circles(&self, ring: usize) -> bool {
        let steps = self.lines.iter().filter(|s| s.ring == ring);
        steps.filter_map(|s| self.swept(s, v2(0.0, 0.0))).sum::<f64>().abs() > 0.5 * shape::TURN
    }

    /// The angle a stretch sweeps about a point. Where the point is so near that the chord may be on the wrong side of
    /// it, the stretch is halved.
    fn swept(&self, s: &Step, x: V2) -> Option<f64> {
        let (a, b) = (s.a - x, s.b - x);
        let angle = a.cross(b).atan2(a.dot(b));
        if s.stray == 0.0 && off(x, s.a, s.b) > 0.0 || off(x, s.a, s.b) > s.stray {
            return Some(angle);
        }
        let [first, last] = self.halves(s)?;
        Some(self.swept(&first, x)? + self.swept(&last, x)?)
    }

    /// The two halves of a stretch, if it is a curve's and not too short to have any.
    fn halves(&self, s: &Step) -> Option<[Step; 2]> {
        let mid = 0.5 * (s.t[0] + s.t[1]);
        let curve = &self.loops[s.ring][s.path?].curve;
        if mid == s.t[0] || mid == s.t[1] || s.stray == 0.0 {
            return None;
        }
        let m = self.place(curve.point(mid));
        let half = |t: [f64; 2], a: V2, b: V2| {
            let c = self.place(curve.point(0.5 * (t[0] + t[1])));
            Step { t, a, b, stray: 2.0 * off(c, a, b), ..*s }
        };
        Some([half([s.t[0], mid], s.a, m), half([mid, s.t[1]], m, s.b)])
    }

    /// The area that a loop goes round in the chart, above nought where it has its inside to the left as the face is seen:
    /// near enough to have the right sign.
    pub fn enclosed(&self, ring: usize) -> f64 {
        let mut steps: Vec<Step> = self.lines.iter().filter(|s| s.ring == ring).copied().collect();
        let Some(o) = steps.first().map(|s| s.a) else { return 0.0 };
        loop {
            let sum: f64 = steps.iter().map(|s| 0.5 * (s.a - o).cross(s.b - o)).sum();
            let miss: f64 = steps.iter().map(|s| s.stray * s.a.dist(s.b)).sum();
            let halves: Vec<Step> = steps.iter().flat_map(|s| self.halves(s).map_or(vec![*s], |h| h.to_vec())).collect();
            if sum.abs() > miss || halves.len() == steps.len() {
                return if self.flip { -sum } else { sum };
            }
            steps = halves;
        }
    }

    /// On a closed surface the loops alone do not say whether what is outside them all is in. The winding number is one
    /// more inside the region than outside it, so it is 1 just left of an edge exactly where that is out.
    fn settle(&self) -> f64 {
        let Some(longest) = self.lines.iter().filter(|s| s.path.is_some()).max_by(|p, q| p.a.dist(p.b).total_cmp(&q.a.dist(q.b))) else {
            return 1.0;
        };
        let mid = longest.a.lerp(longest.b, 0.5);
        let side = (longest.b - longest.a).left() * if self.flip { -1.0 } else { 1.0 };
        let mut step = 0.5;
        // As near as it takes for the point to be left of this edge and of no other: there the two sides differ by one.
        while step > f64::EPSILON {
            let (l, r) = (self.wind(mid + side * step), self.wind(mid - side * step));
            if let (Some(l), Some(r)) = (l, r) {
                let clear = side.norm() * step > longest.stray;
                if l == r + 1.0 && clear {
                    return 1.0 - l;
                }
            }
            step *= 0.5;
        }
        0.0
    }

    /// Which side of the region's edges a point of the chart is on.
    pub fn side(&self, x: V2) -> Side {
        match self.wind(x) {
            None => Side::Edge,
            Some(n) if n + self.base > 0.5 => Side::In,
            Some(_) => Side::Out,
        }
    }

    /// Whether the region holds a point of its surface.
    pub fn has(&self, p: V3) -> Side {
        self.side(self.place(p))
    }

    /// How often the whole surface has to be added to what the loops enclose by their winding.
    pub fn base(&self) -> f64 {
        self.base
    }

    /// The straight lines in the parameters along which loops pass a pole of a spline, whose image is a point.
    pub fn jumps(&self) -> Vec<[V2; 2]> {
        let periods = self.chart.surface.periods();
        let both = |s: &Step| {
            let (a, mut b) = (self.chart.back(s.a), self.chart.back(s.b));
            // Counted on from the first, as a jump goes less than half round.
            for ((x, y), p) in [(a.x, &mut b.x), (a.y, &mut b.y)].into_iter().zip(periods) {
                if let Some(p) = p {
                    *y -= ((*y - x) / p).round() * p;
                }
            }
            [a, b]
        };
        self.lines.iter().filter(|s| s.path.is_none()).map(both).collect()
    }

    /// The edges' points nearest to `p`: the distance, with the loop, the path in it and the parameter.
    pub fn nearest_edge(&self, p: V3) -> Option<(f64, [usize; 2], f64)> {
        let mut best: Option<(f64, [usize; 2], f64)> = None;
        for (i, l) in self.loops.iter().enumerate() {
            for (j, e) in l.iter().enumerate() {
                let limit = best.map_or(f64::INFINITY, |b| b.0);
                if e.bounds().dist2(p).sqrt() >= limit {
                    continue;
                }
                let t = e.curve.nearest(p, e.range[0], e.range[1]);
                let d = e.curve.point(t).dist(p);
                if d < limit {
                    best = Some((d, [i, j], t));
                }
            }
        }
        best
    }

    /// The parameters of a point of the region well clear of its edges.
    pub fn inner(&self) -> V2 {
        self.inners()[0]
    }

    /// The parameters of points of the region, those farthest from its edges first, and at least one.
    ///
    /// We run lines across the chart and take a point of each stretch inside, by the edges' chords. Each is then checked
    /// against the edges themselves. Where a region is too thin for its chords, the lines are put closer.
    pub fn inners(&self) -> Vec<V2> {
        if self.lines.is_empty() {
            // All of a closed surface.
            return (1..5).map(|k| self.params(v2(0.5, 0.0).lerp(v2(0.0, 0.5), k as f64 / 5.0))).collect();
        }
        let mut low = f64::INFINITY;
        let mut high = -f64::INFINITY;
        for s in &self.lines {
            low = low.min(s.a.y);
            high = high.max(s.a.y);
        }
        let mut found: Vec<(f64, V2)> = Vec::new();
        let mut rows = 4;
        while rows <= 1 << 12 {
            for i in 0..rows {
                let y = low + (high - low) * (i as f64 + GOLDEN) / rows as f64;
                let mut cuts: Vec<f64> = Vec::new();
                for s in &self.lines {
                    if (s.a.y <= y) != (s.b.y <= y) {
                        cuts.push(s.a.x + (s.b.x - s.a.x) * (y - s.a.y) / (s.b.y - s.a.y));
                    }
                }
                if let (Some(rim), false) = (self.chart.rim(), cuts.is_empty()) {
                    // The region may run on past the last edge, to the ring's rim.
                    cuts.push(-rim);
                    cuts.push(rim);
                }
                cuts.sort_by(|a, b| a.total_cmp(b));
                for w in cuts.windows(2) {
                    let x = v2(w[0] + (w[1] - w[0]) * GOLDEN, y);
                    if w[1] > w[0] && self.chart.holds(x) && self.side(x) == Side::In {
                        let q = self.params(x);
                        let d = self.nearest_edge(self.surface.point(q)).map_or(f64::INFINITY, |e| e.0);
                        found.push((d, q));
                    }
                }
            }
            if !found.is_empty() {
                found.sort_by(|a, b| b.0.total_cmp(&a.0));
                return found.into_iter().map(|f| f.1).collect();
            }
            rows *= 4;
        }
        // Nothing inside at any scale: a region of no width. Its first edge's own middle is as good as any.
        vec![self.params(self.lines[0].a.lerp(self.lines[0].b, 0.5))]
    }

    /// Ranges of the surface's parameters that hold the region: a whole turn where it goes round.
    pub fn window(&self) -> ([f64; 2], [f64; 2]) {
        let ends = self.surface.poles();
        let whole = |s: &Surface| match s {
            Surface::Spline(s) => [s.range(0), s.range(1)],
            _ => [[0.0, shape::TURN], [ends[0].unwrap_or(0.0), ends[1].unwrap_or(shape::TURN)]],
        };
        let all = whole(&self.surface);
        if self.loops.is_empty() || matches!(self.surface, Surface::Spline(_)) {
            return (all[0], all[1]);
        }
        let periods = self.surface.periods();
        let mut out = [[f64::INFINITY, -f64::INFINITY]; 2];
        let mut round = [false, false];
        let inner = self.inner();
        for l in &self.loops {
            let mut last: Option<V2> = None;
            let mut start = None;
            for p in l {
                for t in p.sample(self.size() * DRAWN) {
                    // Counted on from the last point, or from the region's inside.
                    let guess = last.unwrap_or(inner);
                    let q = self.surface.invert(p.curve.point(t), Some(guess));
                    for (k, x) in [q.x, q.y].into_iter().enumerate() {
                        out[k] = [out[k][0].min(x), out[k][1].max(x)];
                    }
                    start = start.or(Some(q));
                    last = Some(q);
                }
            }
            if let (Some(a), Some(b)) = (start, last) {
                for (k, d) in [b.x - a.x, b.y - a.y].into_iter().enumerate() {
                    if let Some(p) = periods[k] {
                        round[k] = round[k] || d.abs() > 0.5 * p;
                    }
                }
            }
        }
        for k in 0..2 {
            let Some(p) = periods[k] else { continue };
            let from = out[k][0];
            // It goes round if a loop does, if the loops reach that far, or if it holds a pole.
            if round[k] || out[k][1] - from >= p || k == 0 && self.poles() != [false, false] {
                out[k] = [from, from + p];
            }
        }
        let held = self.poles();
        for k in 0..2 {
            if let (Some(x), true) = (ends[k], held[k]) {
                out[1][k] = x;
            }
        }
        // A region that goes round both ends of a torus's cut is the larger part between its loops.
        if matches!(self.surface, Surface::Torus { .. }) && ends == [None, None] {
            if !round[0] || !round[1] {
                for k in 0..2 {
                    let x = [inner.x, inner.y][k];
                    if !round[k] && !(x >= out[k][0] && x <= out[k][1]) {
                        out[k] = [out[k][1], out[k][0] + shape::TURN];
                    }
                }
            }
        }
        (out[0], out[1])
    }

    /// Whether the poles of one of the round kinds are in the region or on its edge.
    fn poles(&self) -> [bool; 2] {
        let holds = |x: f64| self.has(self.surface.point(v2(0.0, x))) != Side::Out;
        self.surface.poles().map(|p| p.is_some_and(holds))
    }

    fn size(&self) -> f64 {
        self.loops.iter().flatten().fold(Bounds::EMPTY, |b, p| b.join(&p.bounds())).diagonal()
    }

    /// A box round the region.
    pub fn bounds(&self) -> Bounds {
        let edges = self.loops.iter().flatten().fold(Bounds::EMPTY, |b, p| b.join(&p.bounds()));
        match &self.surface {
            Surface::Plane(_) => edges,
            // Straight one way: every point is between two of the edges', on a line whose ends are both on edges.
            Surface::Cylinder { .. } | Surface::Cone { .. } => {
                let (u, v) = self.window();
                self.surface.bounds(u, v)
            }
            _ => {
                let (u, v) = self.window();
                edges.join(&self.surface.bounds(u, v))
            }
        }
    }
}

/// The distance from `x` to the segment from `a` to `b`.
fn off(x: V2, a: V2, b: V2) -> f64 {
    let d = b - a;
    let l = d.dot(d);
    if l == 0.0 {
        return x.dist(a);
    }
    let t = ((x - a).dot(d) / l).max(0.0).min(1.0);
    x.dist(a + d * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::{v3, Frame};
    use shape::TURN;

    fn circle(f: &Frame, r: f64, z: f64, along: bool) -> Path {
        Path { curve: Curve::Circle { f: f.at(f.point(0.0, 0.0, z)), r }, range: [0.0, TURN], along }
    }

    #[test]
    fn caps_and_bands() {
        let f = Frame::toward(v3(1.0, 2.0, 3.0), v3(1.0, 2.0, 2.0), V3::X);
        let s = Surface::Sphere { f, r: 5.0 };
        // Above the circle at z = 3, and below it.
        for (along, sign) in [(true, 1.0), (false, -1.0)] {
            let r = Region::new(&s, false, vec![vec![circle(&f, 4.0, 3.0, along)]]);
            assert_eq!(r.has(f.point(0.0, 0.0, 5.0 * sign)), Side::In);
            assert_eq!(r.has(f.point(0.0, 0.0, -5.0 * sign)), Side::Out);
            assert_eq!(r.has(s.point(r.inner())), Side::In);
            let near = s.point(v2(1.0, 0.6f64.asin() + 1e-9 * sign));
            assert_eq!(r.has(near), Side::In);
            let near = s.point(v2(1.0, 0.6f64.asin() - 1e-9 * sign));
            assert_eq!(r.has(near), Side::Out);
        }
        let whole = Region::new(&s, false, vec![]);
        assert_eq!(whole.has(f.point(5.0, 0.0, 0.0)), Side::In);
        let t = Surface::Torus { f, major: 5.0, minor: 2.0 };
        // The outer half, and the inner.
        for (along, x) in [(true, 7.0), (false, 3.0)] {
            let r = Region::new(&t, false, vec![vec![circle(&f, 5.0, -2.0, along)], vec![circle(&f, 5.0, 2.0, !along)]]);
            assert_eq!(r.has(f.point(x, 0.0, 0.0)), Side::In);
            assert_eq!(r.has(f.point(10.0 - x, 0.0, 0.0)), Side::Out);
            let (_, v) = r.window();
            assert!((v[1] - v[0] - 0.5 * TURN).abs() < 1e-12, "{v:?}");
            assert!((r.bounds().diagonal() - t.bounds([0.0, TURN], [0.0, TURN]).diagonal()).abs() < 5.0);
        }
    }
}
