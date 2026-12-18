// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::trace::{End, Pair};
use crate::{flat, hits, levels, planes, Field, Search};
use brep::{Region, Side};
use geom::{v2, Bounds, V2, V3};
use numeric::cheb::{turns, Rect};
use shape::{Curve, Surface, TURN};

/// A stretch of a curve that two faces share, between two of their points.
#[derive(Clone, Debug)]
pub struct Arc {
    pub curve: Curve,
    pub range: [f64; 2],
    /// The points at its ends, by their places in the list.
    pub ends: [usize; 2],
}

/// The curves two faces share.
#[derive(Clone, Debug, Default)]
pub struct Sections {
    pub arcs: Vec<Arc>,
    /// Curves whose trace broke off. They are missing from the arcs.
    pub lost: usize,
}

/// Where the insides of two faces meet, if not along a surface they share.
///
/// `points` holds every point that an edge of one shares with the other face. An open curve ends at two of those. The
/// points where curves start that go round, or cross, are added to it.
pub fn sections(a: &Region, b: &Region, points: &mut Vec<V3>, s: &Search) -> Sections {
    // A spline is the one to walk on, as the distance from another kind costs little.
    if matches!(b.surface, Surface::Spline(_)) && !matches!(a.surface, Surface::Spline(_)) {
        return sections(b, a, points, s);
    }
    let within = overlap(&a.bounds().grow(s.tol.merge), &b.bounds().grow(s.tol.merge));
    let mut out = Sections::default();
    if within.is_empty() {
        return out;
    }
    let known = flat_pair(a, b, &within, s);
    if let Some(curves) = known {
        for (i, c) in curves.iter().enumerate() {
            for d in &curves[..i] {
                crossings(c, d, a, b, points, s);
            }
        }
        for c in curves {
            cut(&c, a, b, points, s, &mut out.arcs);
        }
        return out;
    }
    let pair = Pair::new(&a.surface, &b.surface, within, s);
    let wanted = |x: V3| inside(a, x, s) && inside(b, x, s);
    // A place where the curve crosses itself is an end of four arcs.
    let mut seeds = Vec::new();
    for x in starts(a, b, &within, s) {
        match pair.touching(x) {
            Some(c) => {
                if !pair.leaving(c.x).is_empty() && !points.iter().any(|&p| s.same(p, c.x)) && near_in(a, c.x, s) && near_in(b, c.x, s) {
                    points.push(c.x);
                }
            }
            None => {
                if let Some(x) = pair.onto(x) {
                    seeds.push(x);
                }
            }
        }
    }
    for cone in a.surface.apexes().into_iter().chain(b.surface.apexes()) {
        let x = cone.point(v2(0.0, 0.0));
        let on = a.surface.off(x, None).max(b.surface.off(x, None)) <= s.tol.merge;
        if on && near_in(a, x, s) && near_in(b, x, s) && !points.iter().any(|&p| s.same(p, x)) && !pair.leaving(x).is_empty() {
            points.push(x);
        }
    }
    // The ways in which an arc already found leaves each point.
    let mut done: Vec<(usize, V3)> = Vec::new();
    let mut seen: Vec<Arc> = Vec::new();
    for i in 0..points.len() {
        for j in pair.leaving(points[i]) {
            if done.iter().any(|(k, t)| *k == i && t.dot(j.t) > 1.0 - 1.0 / 64.0) {
                continue;
            }
            match pair.follow(&j, Some(i), points, &|x| near_in(a, x, s) && near_in(b, x, s)) {
                Some((at, jets, End::At(k))) => {
                    done.push((k, -jets[jets.len() - 1].t));
                    let (curve, range, along) = pair.curve(&at, &jets);
                    let arc = Arc { curve, range, ends: if along { [i, k] } else { [k, i] } };
                    if wanted(arc.curve.point(0.5 * (range[0] + range[1]))) {
                        out.arcs.push(arc.clone());
                    }
                    seen.push(arc);
                }
                Some(_) => {}
                None => out.lost += 1,
            }
        }
    }
    for x in seeds {
        let on = |r: &Arc| r.curve.point(r.curve.nearest(x, r.range[0], r.range[1])).dist(x) <= s.tol.merge;
        if !wanted(x) || seen.iter().any(on) {
            continue;
        }
        let i = points.len();
        points.push(x);
        let mut closed = false;
        if let Some(j) = pair.leaving(x).first() {
            match pair.follow(j, Some(i), points, &|_| true) {
                Some((at, jets, End::At(k))) if k == i => {
                    let (curve, range, _) = pair.curve(&at, &jets);
                    let arc = Arc { curve, range, ends: [i, i] };
                    out.arcs.push(arc.clone());
                    seen.push(arc);
                    closed = true;
                }
                Some(_) => {}
                None => out.lost += 1,
            }
        }
        if !closed {
            points.pop();
        }
    }
    out
}

fn overlap(a: &Bounds, b: &Bounds) -> Bounds {
    let lo = |p: f64, q: f64| p.max(q);
    let hi = |p: f64, q: f64| p.min(q);
    Bounds {
        lo: geom::v3(lo(a.lo.x, b.lo.x), lo(a.lo.y, b.lo.y), lo(a.lo.z, b.lo.z)),
        hi: geom::v3(hi(a.hi.x, b.hi.x), hi(a.hi.y, b.hi.y), hi(a.hi.z, b.hi.z)),
    }
}

/// The curves' closed forms, where they are in planes and have one.
fn flat_pair(a: &Region, b: &Region, within: &Bounds, s: &Search) -> Option<Vec<Curve>> {
    let (at, size) = (within.middle(), within.diagonal());
    let (a, b) = match (&a.surface, &b.surface) {
        (Surface::Plane(f), o) | (o, Surface::Plane(f)) => return flat(f, o, at, size, s.tol.merge, s.tol.merge),
        (a, b) => (a, b),
    };
    if let Some(circles) = levels(a, b, size, s.tol.merge) {
        return Some(circles);
    }
    let other = match b {
        Surface::Cone { f, sin, cos } => Surface::Cone { f: f.flipped(), sin: *sin, cos: *cos },
        _ => b.clone(),
    };
    let mut out = Vec::new();
    let all = planes(a, b, at, size, s.tol.merge)?;
    for p in &all {
        let curves = flat(p, a, at, size, s.tol.merge, 0.0)?;
        // Half of how wide what they enclose is, from which the surfaces' angle there tells how far they overlap.
        let half = match &curves[..] {
            [Curve::Circle { r, .. }] | [Curve::Ellipse { b: r, .. }] => *r,
            [Curve::Line { o, d }, Curve::Line { o: q, .. }] => 0.5 * (*q - *o).cross(*d).norm(),
            _ => f64::INFINITY,
        };
        for c in curves {
            let [lo, hi] = c.range().unwrap_or_else(|| {
                let near = c.nearest_whole(at);
                if c.is_line() { [near - size, near + size] } else { [0.0, TURN] }
            });
            // Where it is on the first surface at all, as a side of a cone is on one half of its line, it has to be on the
            // second or on the other half of that. Two conics in a plane that share five points are one: we look at more.
            let mut on = 0;
            for k in 0..2 * PLACES {
                let x = c.point(lo + (hi - lo) * (k as f64 + 0.5) / (2 * PLACES) as f64);
                if a.off(x, None) <= s.tol.fit {
                    if b.off(x, None) <= s.tol.fit {
                        on += 1;
                    } else if other.off(x, None) > s.tol.fit {
                        return None;
                    }
                }
            }
            let x = c.point(lo);
            let angle = a.normal(a.invert(x, None)).cross(b.normal(b.invert(x, None))).norm();
            let touching = all.len() == 1 && 0.5 * half * angle <= s.tol.merge;
            if on > 0 && !touching {
                out.push(c);
            }
        }
    }
    Some(out)
}

/// Points enough to tell one conic from another: they share four at most.
const PLACES: usize = 5;

/// Adds the points where two of the curves cross each other.
fn crossings(c: &Curve, d: &Curve, a: &Region, b: &Region, points: &mut Vec<V3>, s: &Search) {
    let Some(f) = d.plane() else { return };
    let p = Surface::Plane(f);
    let r = c.range().unwrap_or([0.0, TURN]);
    if c.is_line() {
        return;
    }
    for t in hits(c, r, &Field::of(&p), &c.bounds(r[0], r[1]), s).at {
        let x = c.point(t);
        let on = d.point(d.nearest_whole(x)).dist(x) <= s.tol.merge;
        if on && near_in(a, x, s) && near_in(b, x, s) && !points.iter().any(|&p| s.same(p, x)) {
            points.push(x);
        }
    }
}

/// The face holds the point, clear of its edges.
fn inside(r: &Region, x: V3, s: &Search) -> bool {
    r.has(x) == Side::In && r.nearest_edge(x).map_or(true, |e| e.0 > s.tol.merge)
}

/// The face holds the point, or it is at an edge. A trace can be on what its surface runs on as beyond its edges.
fn near_in(r: &Region, x: V3, s: &Search) -> bool {
    (r.has(x) != Side::Out && r.surface.off(x, None) <= s.tol.merge) || r.nearest_edge(x).is_some_and(|e| e.0 <= s.tol.merge)
}

/// The arcs of a whole curve that lie in both faces: between two of the points next to each other on it, all of an arc is
/// in a face or none is.
fn cut(c: &Curve, a: &Region, b: &Region, points: &mut Vec<V3>, s: &Search, out: &mut Vec<Arc>) {
    let mut on: Vec<(f64, usize)> = Vec::new();
    // Two sides of a cone meet at its apex.
    if let (Curve::Line { .. }, Some(apex)) = (c, apex(a, b)) {
        if c.point(c.nearest_whole(apex)).dist(apex) <= s.tol.merge
            && !points.iter().any(|&p| s.same(p, apex))
            && near_in(a, apex, s)
            && near_in(b, apex, s)
        {
            points.push(apex);
        }
    }
    let round = c.period().is_some();
    for (i, &p) in points.iter().enumerate() {
        let t = c.nearest_whole(p);
        if c.point(t).dist(p) <= s.tol.merge {
            on.push((t, i));
        }
    }
    on.sort_by(|a, b| a.0.total_cmp(&b.0));
    if round {
        match on.first() {
            // A point may have been found at either end of the turn.
            Some(&(t, i)) => on.push((t + TURN, i)),
            None => {
                let x = c.point(0.0);
                if inside(a, x, s) && inside(b, x, s) {
                    points.push(x);
                    out.push(Arc { curve: c.clone(), range: [0.0, TURN], ends: [points.len() - 1; 2] });
                }
                return;
            }
        }
    }
    for w in on.windows(2) {
        let ([t, u], [i, j]) = ([w[0].0, w[1].0], [w[0].1, w[1].1]);
        if c.length(t, u) <= s.tol.merge {
            continue;
        }
        let mid = c.point(0.5 * (t + u));
        if inside(a, mid, s) && inside(b, mid, s) {
            out.push(Arc { curve: c.clone(), range: [t, u], ends: [i, j] });
        }
    }
}

fn apex(a: &Region, b: &Region) -> Option<V3> {
    for r in [a, b] {
        if let Surface::Cone { f, .. } = &r.surface {
            return Some(f.o);
        }
    }
    None
}

/// Points near every closed curve the surfaces share over the first face, and near every place where one crosses itself.
///
/// A closed curve in the parameters turns back somewhere, unless it goes all the way round: then it passes the line where
/// the parameter starts.
fn starts(a: &Region, b: &Region, within: &Bounds, s: &Search) -> Vec<V3> {
    let (u, v) = a.window();
    let field = Field::of(&b.surface);
    let breaks = |way: usize, r: [f64; 2]| {
        let mut out = vec![r[0]];
        if let Surface::Spline(sheet) = &a.surface {
            for k in sheet.s.breaks(way) {
                if k > r[0] && k < r[1] {
                    out.push(k);
                }
            }
        }
        out.push(r[1]);
        out
    };
    let (us, vs) = (breaks(0, u), breaks(1, v));
    let mut rects: Vec<Rect> = Vec::new();
    for p in us.windows(2) {
        for q in vs.windows(2) {
            rects.push([[p[0], p[1]], [q[0], q[1]]]);
        }
    }
    let skip = |r: Rect| {
        let part = a.surface.bounds(r[0], r[1]);
        if !part.meets(within) {
            return true;
        }
        field.off(part.middle()) > 0.5 * part.diagonal() + s.tol.merge
    };
    let point = |q: V2| a.surface.point(q);
    let gap = |u: f64, v: f64| field.gap(point(v2(u, v)));
    let mut out: Vec<V3> =
        turns(&s.rule, &rects, s.tol.merge, s.tol.fit, &skip, &gap).into_iter().map(|q| point(v2(q[0], q[1]))).collect();
    let periods = a.surface.periods();
    for way in 0..2 {
        let range = [u, v][way];
        if !periods[way].is_some_and(|p| range[1] - range[0] >= p * (1.0 - f64::EPSILON.sqrt())) {
            continue;
        }
        let other = [v, u][way];
        let patch = match way {
            0 => a.surface.to_spline([u[0], u[0] + 0.25 * (u[1] - u[0])], other).iso(1, u[0]),
            _ => a.surface.to_spline(other, [v[0], v[0] + 0.25 * (v[1] - v[0])]).iso(0, v[0]),
        };
        let line = Curve::spline(patch);
        let Some(r) = line.range() else { continue };
        let h = hits(&line, r, &field, within, s);
        for t in h.at.into_iter().chain(h.along.iter().map(|r| 0.5 * (r[0] + r[1]))) {
            out.push(line.point(t));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::{v3, Frame};
    use numeric::Tol;

    fn run(a: &brep::Body, i: usize, b: &brep::Body, j: usize) -> (Sections, Vec<V3>) {
        let s = Search::new(Tol::of(10.0, 10.0));
        let (p, q) = (a.region(i), b.region(j));
        let mut points = Vec::new();
        for (x, y) in [(a, &q), (b, &p)] {
            for e in x.edges() {
                for t in hits(&e.curve, e.range, &Field::of(&y.surface), &y.bounds(), &s).at {
                    let x = e.at(t);
                    if near_in(y, x, &s) && !points.iter().any(|&p| s.same(p, x)) {
                        points.push(x);
                    }
                }
            }
        }
        let out = sections(&p, &q, &mut points, &s);
        for c in &out.arcs {
            for k in 0..33 {
                let x = c.curve.point(c.range[0] + (c.range[1] - c.range[0]) * k as f64 / 32.0);
                for r in [&p, &q] {
                    assert!(r.surface.off(x, None) <= s.tol.fit, "{:?} {}", c.curve, r.surface.off(x, None));
                }
            }
            for k in 0..2 {
                assert!(c.curve.point(c.range[k]).dist(points[c.ends[k]]) <= s.tol.merge);
            }
        }
        assert_eq!(out.lost, 0);
        (out, points)
    }

    fn side(b: &brep::Body) -> usize {
        b.faces().iter().position(|f| !f.surface.is_plane()).unwrap()
    }

    #[test]
    fn cylinders() {
        let z = Frame::WORLD.at(v3(0.0, 0.0, -4.0));
        let x = Frame::toward(v3(-4.0, 0.0, 0.0), V3::X, V3::Y);
        let a = make::cylinder(&z, 1.0, 8.0).unwrap();
        // A thinner one through it: two loops. One as thick: four half ellipses between two points.
        let b = make::cylinder(&x, 0.5, 8.0).unwrap();
        let (s, p) = run(&a, side(&a), &b, side(&b));
        assert_eq!((s.arcs.len(), p.len()), (2, 2), "{:?}", s.arcs);
        let b = make::cylinder(&x, 1.0, 8.0).unwrap();
        let (s, p) = run(&a, side(&a), &b, side(&b));
        assert_eq!((s.arcs.len(), p.len()), (4, 2), "{:?} {p:?}", s.arcs);
        assert!(s.arcs.iter().all(|c| matches!(c.curve, Curve::Ellipse { .. })), "{:?}", s.arcs);
    }

    #[test]
    fn balls_and_rings() {
        let f = Frame::toward(v3(0.1, 0.2, 0.3), v3(1.0, 2.0, 2.0), V3::X);
        let a = make::ball(&f, 2.0).unwrap();
        let b = make::ball(&f.at(v3(2.0, 1.0, 0.0)), 1.5).unwrap();
        let (s, _) = run(&a, 0, &b, 0);
        assert!(s.arcs.len() == 1 && matches!(s.arcs[0].curve, Curve::Circle { .. }), "{:?}", s.arcs);
        // A ball that only just reaches into another: a ring a ten-thousandth wide.
        let b = make::ball(&f.at(f.o + V3::X * (3.5 - 1e-8)), 1.5).unwrap();
        let (s, _) = run(&a, 0, &b, 0);
        assert!(s.arcs.len() == 1, "{:?}", s.arcs);
        // The plane that touches a ring twice cuts it in two circles that cross there.
        let t = make::torus(&Frame::WORLD, 3.0, 1.0).unwrap();
        let p2 = make::cylinder(&Frame::on(V3::ZERO, v3(1.0, 0.0, 8f64.sqrt())), 6.0, 1.0).unwrap();
        let cap = (0..3).find(|&i| p2.faces()[i].surface.is_plane() && p2.faces()[i].flip).unwrap();
        let mut circles = 0;
        for i in 0..2 {
            let (s, _) = run(&t, i, &p2, cap);
            circles += s.arcs.len();
            assert!(s.arcs.iter().all(|c| matches!(c.curve, Curve::Circle { r, .. } if (r - 3.0).abs() < 1e-9)), "{:?}", s.arcs);
        }
        assert!(circles >= 4, "{circles}");
    }
}
