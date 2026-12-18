// SPDX-License-Identifier: MIT OR Apache-2.0
use geom::{v2, Frame, V2, V3};
use shape::{Surface, TURN};

/// A map of part of a surface into the plane, one to one, under which the surface's own orientation is kept.
#[derive(Clone, Debug)]
pub struct Chart {
    /// The face's surface, a ball's turned so that no edge passes its upper pole.
    pub surface: Surface,
    kind: Kind,
    /// Whether the plane's infinity stands for a point of the surface: its far pole.
    closed: bool,
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    /// By the surface's parameters.
    Flat,
    /// Round a ring. `turn` and `out` are the rows of a matrix that takes the parameters, each in units of its period
    /// where it has one, to whole turns and to the way out from the ring's middle.
    Ring { turn: [f64; 2], out: [f64; 2], lo: f64, hi: f64, core: f64, cyclic: bool },
}

/// The unit of each parameter: its period, or what it is measured in.
fn units(s: &Surface) -> [f64; 2] {
    s.periods().map(|p| p.unwrap_or(1.0))
}

impl Chart {
    /// A chart for all of a closed surface, to draw loops on that cut it up.
    pub fn whole(s: &Surface, loops: &[Vec<V3>]) -> Chart {
        let chart = Chart::new(s, loops);
        if !matches!(chart.kind, Kind::Ring { cyclic: true, .. }) {
            return chart;
        }
        let unit = units(s);
        let tracks: Vec<Vec<V2>> = loops.iter().map(|l| track(s, l, unit)).collect();
        Chart { kind: cut_up(&tracks), ..chart }
    }

    /// A chart for a region of `s` with these points on its edges, in loops run with the region to the left.
    pub fn new(s: &Surface, loops: &[Vec<V3>]) -> Chart {
        let periods = s.periods();
        let flat = Chart { surface: s.clone(), kind: Kind::Flat, closed: false };
        // Only a ball can be turned so that its edges keep clear of a pole.
        let turned = match s {
            Surface::Sphere { f, r } => Surface::Sphere { f: clear(f, loops), r: *r },
            _ => s.clone(),
        };
        let s = &turned;
        let unit = units(s);
        match (periods[0].is_some(), periods[1].is_some()) {
            (false, false) => flat,
            (true, false) | (false, true) => {
                let way = if periods[0].is_some() { 0 } else { 1 };
                let poles = s.poles().map(|p| p.map(|x| x / unit[1 - way]));
                let mut lo = f64::INFINITY;
                let mut hi = -f64::INFINITY;
                for &p in loops.iter().flatten() {
                    let q = s.invert(p, None);
                    let w = if way == 0 { q.y / unit[1] } else { q.x / unit[0] };
                    lo = lo.min(w);
                    hi = hi.max(w);
                }
                // The ring's middle is a pole where there is one. The way out runs from the first, or back from a last.
                let back = poles[0].is_none() && poles[1].is_some();
                let core = if poles == [None, None] { 1.0 } else { 0.0 };
                let (lo, hi) = (poles[0].unwrap_or(lo), poles[1].unwrap_or(hi));
                let (lo, hi, sign) = if back { (-hi, -lo, -1.0) } else { (lo, hi, 1.0) };
                // With u the angle and v outward the ring is run left-handed, as (u, v) → (v cos u, v sin u) is. The
                // angle is run backward to keep the orientation.
                let (turn, out) = if way == 0 { ([-sign, 0.0], [0.0, sign]) } else { ([0.0, sign], [sign, 0.0]) };
                let closed = poles[0].is_some() && poles[1].is_some();
                Chart { surface: turned.clone(), kind: ring(turn, out, lo, hi, core, false), closed }
            }
            (true, true) => {
                let tracks: Vec<Vec<V2>> = loops.iter().map(|l| track(s, l, unit)).collect();
                Chart { surface: turned.clone(), kind: torus(&tracks), closed: false }
            }
        }
    }

    /// The point of the plane for these parameters of the chart's surface.
    pub fn of(&self, q: V2) -> V2 {
        match self.kind {
            Kind::Flat => q,
            Kind::Ring { turn, out, lo, hi, core, cyclic } => {
                let unit = units(&self.surface);
                let (a, b) = (q.x / unit[0], q.y / unit[1]);
                let t = (turn[0] * a + turn[1] * b) * TURN;
                let mut w = out[0] * a + out[1] * b;
                if cyclic {
                    w = w - (w - lo).floor();
                }
                let r = if hi > lo { core + (w - lo) / (hi - lo) } else { core };
                v2(r * t.cos(), r * t.sin())
            }
        }
    }

    /// The parameters for a point of the plane.
    pub fn back(&self, x: V2) -> V2 {
        match self.kind {
            Kind::Flat => x,
            Kind::Ring { turn, out, lo, hi, core, .. } => {
                let unit = units(&self.surface);
                let t = x.y.atan2(x.x) / TURN;
                let w = lo + (x.norm() - core) * (hi - lo);
                let det = turn[0] * out[1] - turn[1] * out[0];
                let a = (t * out[1] - w * turn[1]) / det;
                let b = (w * turn[0] - t * out[0]) / det;
                v2(a * unit[0], b * unit[1])
            }
        }
    }

    /// For a ring, the rows that take the parameters, in units of their periods, to the turn and to the way out, and
    /// between what values the way out runs. Where it closes too, those are its cut.
    pub fn ring(&self) -> Option<([f64; 2], [f64; 2], [f64; 2])> {
        match self.kind {
            Kind::Ring { turn, out, lo, hi, .. } => Some((turn, out, [lo, hi])),
            Kind::Flat => None,
        }
    }

    /// Whether a point of the plane is the image of one of the surface.
    pub fn holds(&self, x: V2) -> bool {
        match (&self.kind, &self.surface) {
            (Kind::Flat, Surface::Spline(s)) => {
                let (u, v) = (s.range(0), s.range(1));
                x.x >= u[0] && x.x <= u[1] && x.y >= v[0] && x.y <= v[1]
            }
            (Kind::Flat, _) => true,
            (Kind::Ring { core, .. }, _) => {
                let r = x.norm();
                r >= *core && r <= core + 1.0
            }
        }
    }

    /// For a chart of a whole closed surface, how far it reaches from its middle.
    pub fn rim(&self) -> Option<f64> {
        match self.kind {
            Kind::Ring { core, cyclic, .. } if cyclic || self.closed => Some(core + 1.0),
            _ => None,
        }
    }

    /// Whether the region has a way out to infinity in the plane that is a point of the surface: a ball's other pole.
    pub fn closed(&self) -> bool {
        self.closed
    }
}

fn ring(turn: [f64; 2], out: [f64; 2], lo: f64, hi: f64, core: f64, cyclic: bool) -> Kind {
    Kind::Ring { turn, out, lo, hi, core, cyclic }
}

/// The ring for all of a torus that these loops cut up: it is cut midway between two of those that go round, the two that
/// are farthest apart.
fn cut_up(tracks: &[Vec<V2>]) -> Kind {
    let kind = torus(tracks);
    let Kind::Ring { turn, out, .. } = kind else { return kind };
    // Where each lies along the way out, from its lowest to its highest place.
    let mut spans: Vec<[f64; 2]> = Vec::new();
    for t in tracks.iter().filter(|t| t.len() > 1) {
        let d = t[t.len() - 1] - t[0];
        if [d.x.round(), d.y.round()] == [0.0, 0.0] {
            continue;
        }
        let at: Vec<f64> = t.iter().map(|q| out[0] * q.x + out[1] * q.y).collect();
        let (lo, hi) = at.iter().fold((f64::INFINITY, -f64::INFINITY), |(l, h), &x| (l.min(x), h.max(x)));
        spans.push([lo - lo.floor(), hi - lo.floor()]);
    }
    spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut best = (0.0, 0.0);
    let mut high = -f64::INFINITY;
    for (i, s) in spans.iter().enumerate() {
        high = high.max(s[1]);
        let next = if i + 1 < spans.len() { spans[i + 1][0] } else { spans[0][0] + 1.0 };
        if next - high > best.0 {
            best = (next - high, 0.5 * (next + high));
        }
    }
    ring(turn, out, best.1, best.1 + 1.0, 1.0, true)
}

/// A frame about the ball's middle whose z is as far from every edge as any of the 26 directions to the corners, the
/// edges' middles and the faces' middles of a cube.
fn clear(f: &Frame, loops: &[Vec<V3>]) -> Frame {
    let mut best = (f64::INFINITY, *f);
    let steps = [0.0, 1.0, -1.0];
    for x in steps {
        for y in steps {
            for z in steps {
                let d = f.vector(x, y, z);
                if d.norm() == 0.0 {
                    continue;
                }
                let d = d.unit();
                // The cosine of the angle to the nearest edge point.
                let close = loops.iter().flatten().map(|&p| (p - f.o).unit().dot(d)).fold(-1.0, f64::max);
                if close < best.0 {
                    best = (close, Frame::toward(f.o, d, f.x));
                }
            }
        }
    }
    best.1
}

/// How often a closed run of points goes round a surface in each of its parameters.
pub fn winding(s: &Surface, points: &[V3]) -> [f64; 2] {
    let t = track(s, points, units(s));
    match (t.first(), t.last()) {
        (Some(&a), Some(&b)) => {
            let turns = |d: f64, way: usize| if s.periods()[way].is_some() { d.round() } else { 0.0 };
            [turns(b.x - a.x, 0), turns(b.y - a.y, 1)]
        }
        _ => [0.0, 0.0],
    }
}

/// The parameters along a loop, in units of their periods, running on past a whole turn.
fn track(s: &Surface, points: &[V3], unit: [f64; 2]) -> Vec<V2> {
    let mut out: Vec<V2> = Vec::with_capacity(points.len());
    let cyclic = s.periods().map(|p| p.is_some());
    for &p in points {
        let q = s.invert(p, None);
        let mut x = v2(q.x / unit[0], q.y / unit[1]);
        if let Some(&last) = out.last() {
            if cyclic[0] {
                x.x -= (x.x - last.x).round();
            }
            if cyclic[1] {
                x.y -= (x.y - last.y).round();
            }
        }
        out.push(x);
    }
    out
}

/// The ring that a region of a torus makes. Its loops that go round the torus all go round it alike, `a` times one way
/// and `b` the other, and the ring's angle has to follow them: any whole numbers with `a c + b d = 1` give one. The
/// way out then closes on itself too, and is cut where the region is not.
fn torus(tracks: &[Vec<V2>]) -> Kind {
    let wind = |t: &Vec<V2>| {
        let d = t[t.len() - 1] - t[0];
        [d.x.round(), d.y.round()]
    };
    let round = tracks.iter().filter(|t| t.len() > 1).map(wind).find(|w| *w != [0.0, 0.0]);
    let [a, b] = round.unwrap_or([1.0, 0.0]);
    let (c, d) = bezout(a as i64, b as i64);
    // (turn, out) has determinant a c + b d = 1, and is then turned over, as above.
    let turn = [-(c as f64), -(d as f64)];
    let out = [-b, a];
    let way = |q: &V2| out[0] * q.x + out[1] * q.y;
    let cut = match round {
        Some(w) => {
            // Going up, the region runs from the loops that follow w to those that go against it.
            let mut low = f64::INFINITY;
            let mut high = -f64::INFINITY;
            for t in tracks.iter().filter(|t| t.len() > 1) {
                let x = wind(t);
                if x == w {
                    low = low.min(t.iter().map(way).fold(f64::INFINITY, f64::min));
                } else if x != [0.0, 0.0] {
                    high = high.max(t.iter().map(way).fold(-f64::INFINITY, f64::max));
                }
            }
            // The gap runs from `high` on up to `low`.
            let gap = (low - high) - (low - high).floor();
            low - 0.5 * gap
        }
        None => {
            // A region with no way round: cut in the middle of what its loops leave free.
            let mut lo = f64::INFINITY;
            let mut hi = -f64::INFINITY;
            for q in tracks.iter().flatten() {
                lo = lo.min(way(q));
                hi = hi.max(way(q));
            }
            if lo <= hi { 0.5 * (hi + lo + 1.0) } else { 0.0 }
        }
    };
    ring(turn, out, cut, cut + 1.0, 1.0, true)
}

/// Whole numbers with `a c + b d = 1`, for `a` and `b` with no common factor.
fn bezout(a: i64, b: i64) -> (i64, i64) {
    let (mut r, mut s) = ((a, 1, 0), (b, 0, 1));
    while s.0 != 0 {
        let q = r.0.div_euclid(s.0);
        let next = (r.0 - q * s.0, r.1 - q * s.1, r.2 - q * s.2);
        r = s;
        s = next;
    }
    if r.0 < 0 { (-r.1, -r.2) } else { (r.1, r.2) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::v3;

    #[test]
    fn charts_go_both_ways() {
        let f = Frame::toward(v3(1.0, 2.0, 3.0), v3(1.0, 2.0, 2.0), V3::X);
        let ring = |s: &Surface, v: f64| -> Vec<V3> {
            (0..33).map(|i| s.point(v2(i as f64 / 32.0 * TURN, v))).collect()
        };
        let all = [
            Surface::Cylinder { f, r: 2.0 },
            Surface::cone(&f, 1.0, 3.0, 4.0),
            Surface::Sphere { f, r: 3.0 },
            Surface::Torus { f, major: 5.0, minor: 2.0 },
        ];
        for s in &all {
            let mut high = ring(s, 1.2);
            high.reverse();
            let c = Chart::new(s, &[ring(s, 0.2), high]);
            for q in [v2(0.3, 0.4), v2(3.0, 0.8), v2(5.0, 1.1)] {
                let p = s.point(q);
                let at = |p: V3| c.of(c.surface.invert(p, None));
                let x = at(p);
                assert!(c.holds(x));
                assert!(c.surface.point(c.back(x)).dist(p) < 1e-12, "{s:?}");
                // The orientation is kept.
                let j = s.patch(q.x, q.y, 1);
                let (du, dv) = (at(p + j.u * 1e-4) - x, at(p + j.v * 1e-4) - x);
                assert!(du.cross(dv) > 0.0, "{s:?}");
            }
        }
    }
}
