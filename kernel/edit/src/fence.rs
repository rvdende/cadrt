// SPDX-License-Identifier: MIT OR Apache-2.0
use geom::{Bounds, Frame, V3};
use meet::{Pair, Search};
use shape::{Curve, Surface};

/// What parts the faces on either side of an edge where one runs smoothly into the other: the lines square to them
/// through the edge. It bounds nothing, but tells which of the two a point belongs to.
#[derive(Clone, Debug)]
pub struct Fence {
    pub curve: Curve,
    pub range: [f64; 2],
    on: Surface,
}

impl Fence {
    /// Whether a point lies to the left of the edge as it runs, seen from above the surface.
    pub fn left(&self, p: V3) -> bool {
        let t = match &self.curve {
            Curve::Spline(_) => self.curve.nearest(p, self.range[0], self.range[1]),
            c => c.nearest_whole(p),
        };
        let x = self.curve.point(t);
        let n = self.on.normal(self.on.invert(x, None));
        n.cross(self.curve.tangent(t)).dot(p - x) > 0.0
    }
}

/// The fence along an edge of two surfaces, if one runs smoothly into the other there.
pub fn smooth(a: &Surface, b: &Surface, curve: &Curve, range: [f64; 2], within: Bounds, s: &Search) -> Option<Fence> {
    let mid = curve.point(0.5 * (range[0] + range[1]));
    let one = a.same(b, mid, within.diagonal(), s.tol.merge).is_some();
    if one || Pair::new(a, b, within, s).touching(mid).is_some() {
        Some(whole(curve.clone(), range, a, mid, &within))
    } else {
        None
    }
}

/// The fence between the two surfaces that take the places of those along `old`: where they touch, or failing that cross.
/// `None` if they do neither near it, or not in a line or a circle.
pub fn moved(old: &Fence, a: &Surface, b: &Surface, within: Bounds, s: &Search) -> Option<Fence> {
    let pair = Pair::new(a, b, within, s);
    let [lo, hi] = old.range;
    let mut at = [V3::ZERO; PLACES];
    for (k, x) in at.iter_mut().enumerate() {
        let p = old.curve.point(lo + (hi - lo) * k as f64 / PLACES as f64);
        *x = match pair.contact(p) {
            Some(c) => c.x,
            None => pair.onto(p)?,
        };
    }
    let way = at[1] - at[0];
    let curve = if old.curve.is_line() {
        Curve::Line { o: at[0], d: way.unit() }
    } else {
        // The middle of the circle through three points.
        let (u, v) = (way, at[2] - at[0]);
        let n = u.cross(v);
        let o = at[0] + (v * u.norm2() - u * v.norm2()).cross(n) * (-0.5 / n.norm2());
        Curve::Circle { f: Frame::toward(o, n, at[0] - o), r: at[0].dist(o) }
    };
    if !at.iter().all(|&x| curve.point(curve.nearest_whole(x)).dist(x) <= s.tol.merge) {
        return None;
    }
    // Run the way the old one ran.
    let t = curve.nearest_whole(at[0]);
    let curve = if curve.tangent(t).dot(old.curve.tangent(lo)) < 0.0 { back(curve) } else { curve };
    Some(whole(curve, old.range, a, at[0], &within))
}

/// Points enough to tell that a curve is the line or the circle through the first of them.
const PLACES: usize = 5;

fn back(c: Curve) -> Curve {
    match c {
        Curve::Line { o, d } => Curve::Line { o, d: -d },
        Curve::Circle { f, r } => Curve::Circle { f: f.flipped(), r },
        c => c,
    }
}

/// The fence along all of a curve that the box can hold.
fn whole(curve: Curve, range: [f64; 2], on: &Surface, at: V3, within: &Bounds) -> Fence {
    let range = match curve.period() {
        Some(p) => [0.0, p],
        None if curve.is_line() => {
            let (t, d) = (curve.nearest_whole(at), within.diagonal());
            [t - d, t + d]
        }
        None => range,
    };
    Fence { curve, range, on: on.clone() }
}
