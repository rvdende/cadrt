// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::{Field, Search};
use geom::{Bounds, Frame, V3};
use nurbs::{hermite, lift, BCurve};
use shape::{near, Curve, Surface};

/// Two surfaces whose common curves are looked for.
pub struct Pair<'a> {
    pub a: &'a Surface,
    pub b: &'a Surface,
    fa: Field<'a>,
    fb: Field<'a>,
    /// The box that the answers matter in, and its diagonal.
    pub within: Bounds,
    size: f64,
    s: &'a Search,
}

/// A curve at a point of it: its unit tangent and its curvature vector.
#[derive(Clone, Copy, Debug)]
pub struct Jet {
    pub x: V3,
    pub t: V3,
    pub k: V3,
}

/// What two surfaces do at a point where they face the same way.
pub struct Contact {
    pub x: V3,
    /// The second derivatives of their distance along its two main directions, and those.
    bend: [f64; 2],
    axes: [V3; 2],
}

/// Where a trace ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    /// At one of the stops.
    At(usize),
    /// Outside of the box, or of the part that was asked for.
    Out,
}

/// The places of a piece where it is held against the surfaces, as in `nurbs::fit`.
const PLACES: [f64; 3] = [0.5, 0.25, 0.75];

impl<'a> Pair<'a> {
    pub fn new(a: &'a Surface, b: &'a Surface, within: Bounds, s: &'a Search) -> Pair<'a> {
        Pair { a, b, fa: Field::of(a), fb: Field::of(b), within, size: within.diagonal(), s }
    }

    /// The point of both surfaces nearest to `p`, by Newton's method.
    pub fn onto(&self, p: V3) -> Option<V3> {
        let mut x = p;
        let mut last = f64::INFINITY;
        loop {
            let (g, _, n) = self.fa.foot(x)?;
            let (h, _, m) = self.fb.foot(x)?;
            let c = n.dot(m);
            let [r, s] = numeric::solve::two(1.0, c, c, 1.0, [g, h])?;
            let step = n * r + m * s;
            let moved = step.norm();
            if !(moved <= self.size) {
                return None;
            }
            x = x - step;
            if moved >= last || moved <= f64::EPSILON * self.size {
                return Some(x);
            }
            last = moved;
        }
    }

    /// The curve at a point of both, run the way of `way`. Both surfaces bend away from their normals by their second
    /// forms, and the curve's own second derivative has to follow both.
    pub fn jet(&self, x: V3, way: V3) -> Option<Jet> {
        let (_, p, n) = self.fa.foot(x)?;
        let (_, q, m) = self.fb.foot(x)?;
        let t = n.cross(m);
        let t = if t.dot(way) < 0.0 { -t } else { t }.unit();
        let c = n.dot(m);
        let [r, s] = numeric::solve::two(1.0, c, c, 1.0, [-self.a.bend(p, t), -self.b.bend(q, t)])?;
        let k = n * r + m * s;
        if t.is_finite() && k.is_finite() { Some(Jet { x, t, k }) } else { None }
    }

    /// Where the surfaces' distance, along the first of them, has no slope: the place near `p` where they face the same
    /// way. `None` if they touch at none.
    pub fn contact(&self, p: V3) -> Option<Contact> {
        let mut x = self.a.point(self.fa.foot(p)?.1);
        let mut last = f64::INFINITY;
        loop {
            let (_, u, n) = self.fa.foot(x)?;
            let (h, v, m) = self.fb.foot(x)?;
            let side = if n.dot(m) < 0.0 { -1.0 } else { 1.0 };
            let (f, g) = (self.a.curvature(u), self.b.curvature(v));
            // The second derivatives of the distance in the tangent plane, by e and f.
            let e = f.along;
            let o = n.cross(e);
            let c = g.along;
            let d = m.cross(c);
            let second = |p: V3, q: V3| {
                let one = f.most * p.dot(e) * q.dot(e) + f.least * p.dot(o) * q.dot(o);
                g.most * p.dot(c) * q.dot(c) + g.least * p.dot(d) * q.dot(d) - side * one
            };
            let (ee, eo, oo) = (second(e, e), second(e, o), second(o, o));
            let turn = 0.5 * (2.0 * eo).atan2(ee - oo);
            let (sin, cos) = turn.sin_cos();
            let axes = [e * cos + o * sin, o * cos - e * sin];
            let bend = axes.map(|a| second(a, a));
            // Along a way in which they do not part over the whole box, they touch everywhere.
            let mut step = V3::ZERO;
            let mut level = true;
            for k in 0..2 {
                let slope = m.dot(axes[k]);
                if self.straight(bend[k]) {
                    level = level && slope.abs() * self.size <= self.s.tol.merge;
                } else {
                    step = step - axes[k] * (slope / bend[k]);
                }
            }
            let moved = step.norm();
            if !(moved <= self.size) {
                return None;
            }
            if moved >= last || moved <= f64::EPSILON * self.size {
                return if level && h.abs() <= self.s.tol.merge { Some(Contact { x, bend, axes }) } else { None };
            }
            x = self.a.point(self.fa.foot(x + step)?.1);
            last = moved;
        }
    }

    fn straight(&self, bend: f64) -> bool {
        0.5 * bend.abs() * self.size * self.size <= self.s.tol.merge
    }

    /// The contact that `p`, a point of both, is at, to within the tolerance.
    pub fn touching(&self, p: V3) -> Option<Contact> {
        let c = self.contact(p)?;
        // Within this far of a contact, the surfaces are within the tolerance of each other.
        let least = c.bend.iter().filter(|b| !self.straight(**b)).fold(f64::INFINITY, |m, b| m.min(b.abs()));
        let reach = if least.is_finite() { (2.0 * self.s.tol.merge / least).sqrt() } else { 0.0 };
        if c.x.dist(p) <= reach + self.s.tol.merge { Some(c) } else { None }
    }

    /// The ways the curve leaves from a point where one of the surfaces comes to a point: those of that cone's sides that
    /// are in the other one's tangent plane.
    fn pointed(&self, p: V3) -> Option<Vec<V3>> {
        for (s, other) in [(self.a, &self.fb), (self.b, &self.fa)] {
            for cone in s.apexes() {
                let Surface::Cone { f, .. } = &cone else { continue };
                if f.o.dist(p) > self.s.tol.merge {
                    continue;
                }
                let plane = Frame::on(f.o, other.foot(p)?.2);
                let sides = crate::flat(&plane, &cone, f.o, self.size, self.s.tol.merge, 0.0)?;
                return Some(sides.iter().map(|c| c.tangent(0.0)).collect());
            }
        }
        None
    }

    /// The curve at a point of it, in each of the ways it leaves from there: two at most points, four where it crosses
    /// itself, and none where the surfaces only touch.
    pub fn leaving(&self, p: V3) -> Vec<Jet> {
        if let Some(ways) = self.pointed(p) {
            return ways.into_iter().filter_map(|d| self.limit(p, d)).collect();
        }
        let Some(c) = self.touching(p) else {
            return [V3::X, V3::Y, V3::Z]
                .iter()
                .filter_map(|&w| self.jet(p, w))
                .max_by(|a, b| a.t.dot(a.t).total_cmp(&b.t.dot(b.t)))
                .map_or(Vec::new(), |j| vec![j, Jet { t: -j.t, ..j }]);
        };
        if self.straight(c.bend[0]) || self.straight(c.bend[1]) || c.bend[0] * c.bend[1] > 0.0 {
            return Vec::new();
        }
        // The ways in which the distance has no second derivative either.
        let tan = (-c.bend[0] / c.bend[1]).sqrt();
        let (d, e) = ((c.axes[0] + c.axes[1] * tan).unit(), (c.axes[0] - c.axes[1] * tan).unit());
        [d, -d, e, -e].into_iter().filter_map(|d| self.limit(c.x, d)).collect()
    }

    /// The curve at a crossing, the way of `d`. The normals tell nothing there, so its curvature is taken from a point
    /// beside it: a third of the digits away, where what rounding does to it and what the distance does are alike.
    fn limit(&self, x: V3, d: V3) -> Option<Jet> {
        let beside = self.onto(x + d * (self.size * f64::EPSILON.cbrt()))?;
        let j = self.jet(beside, d)?;
        Some(Jet { x, t: d, k: j.k - d * j.k.dot(d) })
    }

    /// The quintic from one jet to another, by its length.
    fn piece(&self, a: &Jet, b: &Jet) -> (BCurve, f64) {
        let rule = numeric::quad::gauss(numeric::cheb::DEGREE);
        let mut long = a.x.dist(b.x);
        let mut last = f64::INFINITY;
        loop {
            let c = join(&[0.0, long], &[*a, *b]);
            let next: f64 = rule.iter().map(|&(x, w)| w * long * c.jet(long * x, 1)[1].norm()).sum();
            let moved = (next - long).abs();
            if moved >= last || moved <= f64::EPSILON * long {
                return (c, long);
            }
            last = moved;
            long = next;
        }
    }

    /// How far a piece strays from the surfaces.
    fn strays(&self, c: &BCurve, long: f64) -> f64 {
        let mut worst: f64 = 0.0;
        for t in PLACES {
            let x = c.point(long * t);
            let off = self.fa.gap(x).abs().max(self.fb.gap(x).abs());
            if !(off <= self.s.tol.fit) {
                return f64::INFINITY;
            }
            worst = worst.max(off);
        }
        worst
    }

    /// Follows the curve from a jet until it comes to one of the stops or leaves the box. `stops[from]` is the start, if it
    /// is one of them. After the first piece `keep` is asked whether the curve is wanted.
    ///
    /// A step is as long as lets its quintic keep to both surfaces. A step onto another branch does not: the two quintics
    /// at whose ends it would be a jump have nothing of either surface between them.
    pub fn follow(
        &self,
        start: &Jet,
        from: Option<usize>,
        stops: &[V3],
        keep: &dyn Fn(V3) -> bool,
    ) -> Option<(Vec<f64>, Vec<Jet>, End)> {
        let merge = self.s.tol.merge;
        let room = self.within.grow(merge);
        let mut at = vec![0.0];
        let mut jets = vec![*start];
        let mut step = 0.5 * self.size;
        loop {
            let here = jets[jets.len() - 1];
            // Found by halving: the next point and the piece to it.
            let (next, c, long, off) = loop {
                if step <= self.size * f64::EPSILON.sqrt() {
                    return None;
                }
                let ahead = here.x + here.t * step + here.k * (0.5 * step * step);
                let next = self.onto(ahead).and_then(|x| self.jet(x, here.t));
                if let Some(next) = next {
                    let (c, long) = self.piece(&here, &next);
                    let off = if long > merge { self.strays(&c, long) } else { f64::INFINITY };
                    if off.is_finite() {
                        break (next, c, long, off);
                    }
                }
                step *= 0.5;
            };
            let first = jets.len() == 1;
            let path = Curve::spline(c);
            let reach = path.bounds(0.0, long).grow(merge);
            let mut stop: Option<(f64, usize)> = None;
            for (i, &p) in stops.iter().enumerate() {
                if first && from == Some(i) || !reach.has(p) {
                    continue;
                }
                let t = path.nearest(p, 0.0, long);
                // A stop at the very start of a piece ended the one before.
                if path.point(t).dist(p) <= merge && t > merge && stop.map_or(true, |s| t < s.0) {
                    stop = Some((t, i));
                }
            }
            if first {
                let mid = path.point(0.5 * stop.map_or(long, |s| s.0));
                if !keep(mid) {
                    return Some((at, jets, End::Out));
                }
            }
            let so_far = at[at.len() - 1];
            if let Some((t, i)) = stop {
                let way = path.tangent(t);
                let end = self.arriving(stops[i], way)?;
                let (_, long) = self.piece(&here, &end);
                at.push(so_far + long);
                jets.push(end);
                return Some((at, jets, End::At(i)));
            }
            at.push(so_far + long);
            jets.push(next);
            if !room.has(next.x) {
                return Some((at, jets, End::Out));
            }
            // A quintic's miss grows as the sixth power of its length.
            if off <= self.s.tol.fit / 64.0 {
                step *= 2.0;
            }
        }
    }

    /// The curve where it comes in to `p` the way of `way`.
    fn arriving(&self, p: V3, way: V3) -> Option<Jet> {
        match self.pointed(p).is_some() || self.touching(p).is_some() {
            true => {
                let out = self.leaving(p).into_iter().max_by(|a, b| (-a.t.dot(way)).total_cmp(&-b.t.dot(way)))?;
                Some(Jet { x: p, t: -out.t, k: out.k })
            }
            false => self.jet(p, way),
        }
    }

    /// The curve through the jets, as a line, a circle or an ellipse where it is one, with its range and whether it is run
    /// along its parameter.
    pub fn curve(&self, at: &[f64], jets: &[Jet]) -> (Curve, [f64; 2], bool) {
        let fit = self.s.tol.fit;
        let (a, z) = (jets[0], jets[jets.len() - 1]);
        let long = at[at.len() - 1];
        if jets.iter().all(|j| shape::off_chord(j.x, a.x, z.x) <= fit && j.k.norm() * long * long <= fit) {
            let (c, r) = Curve::segment(a.x, z.x);
            return (c, r, true);
        }
        let mid = jets[jets.len() / 2];
        let r = 1.0 / mid.k.norm();
        let flat = Frame::toward(mid.x + mid.k * (r * r), mid.t.cross(mid.k).unit(), a.x - mid.x);
        if jets.iter().all(|j| flat.local(j.x).z.abs() <= fit) {
            let round = Curve::Circle { f: flat, r };
            let mut all = vec![round];
            for s in [self.a, self.b] {
                for c in crate::flat(&flat.at(mid.x), s, mid.x, self.size, self.s.tol.merge, 0.0).unwrap_or_default() {
                    if !c.is_line() {
                        all.push(c);
                    }
                }
            }
            for c in all {
                if let Some((range, along)) = self.matches(&c, jets) {
                    return (c, range, along);
                }
            }
        }
        (Curve::spline(join(at, jets)), [0.0, long], true)
    }

    /// The range of a round curve that the jets run over, if they all lie on it.
    fn matches(&self, c: &Curve, jets: &[Jet]) -> Option<([f64; 2], bool)> {
        let first = c.refine(jets[0].x, c.nearest(jets[0].x, 0.0, shape::TURN));
        let along = c.tangent(first).dot(jets[0].t) > 0.0;
        let mut t = first;
        for (i, j) in jets.iter().enumerate() {
            if i > 0 {
                // Each step of the trace turns by less than half round, the way it is run.
                let next = near(c.nearest(j.x, 0.0, shape::TURN), t);
                t = if along && next <= t { next + shape::TURN } else if !along && next >= t { next - shape::TURN } else { next };
            }
            let on = c.point(t).dist(j.x) <= self.s.tol.fit;
            if !on || c.tangent(t).cross(j.t).norm() * self.size > self.s.tol.merge {
                return None;
            }
        }
        Some((if along { [first, t] } else { [t, first] }, along))
    }
}

/// The curve through jets, each a length along it.
fn join(at: &[f64], jets: &[Jet]) -> BCurve {
    let flat = |v: V3| [v.x, v.y, v.z, 0.0];
    let rows: Vec<[nurbs::H; 3]> = jets.iter().map(|j| [lift(j.x, 1.0), flat(j.t), flat(j.k)]).collect();
    hermite(at, &rows)
}
