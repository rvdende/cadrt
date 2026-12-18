// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::{near, spline, wrap, TURN};
use geom::{Affine, Bounds, Frame, V3};
use nurbs::{lift, BCurve, Jet, H};
use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

/// A curve in space with a parameter.
#[derive(Clone, Debug)]
pub enum Curve {
    /// By length from `o` along the unit vector `d`.
    Line { o: V3, d: V3 },
    /// By the angle from the frame's x toward its y.
    Circle { f: Frame, r: f64 },
    /// `(a cos t, b sin t)` in the frame.
    Ellipse { f: Frame, a: f64, b: f64 },
    Spline(Arc<BCurve>),
}

impl Curve {
    pub fn spline(c: BCurve) -> Curve {
        Curve::Spline(Arc::new(c))
    }

    /// The straight line from `a` to `b`, and its range.
    pub fn segment(a: V3, b: V3) -> (Curve, [f64; 2]) {
        (Curve::Line { o: a, d: (b - a).unit() }, [0.0, a.dist(b)])
    }

    pub fn jet(&self, t: f64, order: usize) -> Jet {
        match self {
            Curve::Line { o, d } => [*o + *d * t, *d, V3::ZERO, V3::ZERO],
            Curve::Circle { f, r } => round(f, *r, *r, t),
            Curve::Ellipse { f, a, b } => round(f, *a, *b, t),
            Curve::Spline(c) => c.jet(t, order),
        }
    }

    pub fn point(&self, t: f64) -> V3 {
        self.jet(t, 0)[0]
    }

    /// The unit tangent. Where the parameter stands still, as at a cusp, the direction in which the curve leaves.
    pub fn tangent(&self, t: f64) -> V3 {
        let j = self.jet(t, 3);
        for k in 1..4 {
            if j[k].norm() > f64::EPSILON * (1.0 + j[0].largest()) {
                return j[k].unit();
            }
        }
        V3::ZERO
    }

    /// The parameter's length if the curve closes on itself.
    pub fn period(&self) -> Option<f64> {
        match self {
            Curve::Circle { .. } | Curve::Ellipse { .. } => Some(TURN),
            _ => None,
        }
    }

    /// How far the curve runs, if it ends.
    pub fn range(&self) -> Option<[f64; 2]> {
        match self {
            Curve::Spline(c) => Some(c.range()),
            _ => None,
        }
    }

    pub fn is_line(&self) -> bool {
        matches!(self, Curve::Line { .. })
    }

    /// A box that holds the stretch from `a` to `b`.
    pub fn bounds(&self, a: f64, b: f64) -> Bounds {
        match self {
            Curve::Line { .. } => Bounds::of(&[self.point(a), self.point(b)]),
            Curve::Circle { f, r } => arc_bounds(f, *r, *r, a, b),
            Curve::Ellipse { f, a: p, b: q } => arc_bounds(f, *p, *q, a, b),
            Curve::Spline(c) => c.bounds(a, b),
        }
    }

    /// The parameter in `[a, b]` of the point nearest to `p`.
    pub fn nearest(&self, p: V3, a: f64, b: f64) -> f64 {
        match self {
            Curve::Line { o, d } => (p - *o).dot(*d).max(a).min(b),
            Curve::Circle { f, .. } => {
                let q = f.local(p);
                self.clip(q.y.atan2(q.x), p, a, b)
            }
            Curve::Ellipse { f, a: long, b: short } => {
                let q = f.local(p);
                self.clip(ellipse_foot(*long, *short, q.x, q.y), p, a, b)
            }
            Curve::Spline(c) => spline::nearest(c, p, a, b),
        }
    }

    /// The angle `t` if it is between `a` and `b`, else the nearer end.
    fn clip(&self, t: f64, p: V3, a: f64, b: f64) -> f64 {
        let t = wrap(t, a);
        if t <= b {
            t
        } else if self.point(a).dist(p) <= self.point(b).dist(p) {
            a
        } else {
            b
        }
    }

    /// The parameter of the point nearest to `p` on all of the curve.
    pub fn nearest_whole(&self, p: V3) -> f64 {
        let all = if self.period().is_some() { [0.0, TURN] } else { [-f64::INFINITY, f64::INFINITY] };
        let [a, b] = self.range().unwrap_or(all);
        self.nearest(p, a, b)
    }

    /// The plane of one of the round kinds, or of a spline's ends and middle.
    pub fn plane(&self) -> Option<Frame> {
        match self {
            Curve::Line { .. } => None,
            Curve::Circle { f, .. } | Curve::Ellipse { f, .. } => Some(*f),
            Curve::Spline(c) => {
                let [a, b] = c.range();
                let [p, q, r] = [a, 0.5 * (a + b), b].map(|t| self.point(t));
                Some(Frame::on(p, (q - p).cross(r - p)))
            }
        }
    }

    /// The parameter near `p` found from a guess, by Newton's method alone.
    pub fn refine(&self, p: V3, guess: f64) -> f64 {
        match self {
            Curve::Spline(c) => spline::foot(c, p, guess),
            Curve::Line { .. } => self.nearest(p, -f64::INFINITY, f64::INFINITY),
            _ => near(self.nearest(p, 0.0, TURN), guess),
        }
    }

    /// Where the map takes the curve, and the factor and the shift that take its parameter to the image's.
    pub fn moved(&self, m: &Affine) -> (Curve, [f64; 2]) {
        match self {
            Curve::Line { o, d } => {
                let e = m.vector(*d);
                (Curve::Line { o: m.point(*o), d: e.unit() }, [e.norm(), 0.0])
            }
            Curve::Circle { f, r } => conic(m, f, *r, *r),
            Curve::Ellipse { f, a, b } => conic(m, f, *a, *b),
            Curve::Spline(c) => (Curve::spline(c.moved(m)), [1.0, 0.0]),
        }
    }

    /// Parameters from `a` to `b`, both included, whose chords lie within `sag` of the curve.
    pub fn sample(&self, a: f64, b: f64, sag: f64) -> Vec<f64> {
        let even = |n: f64| {
            let n = n.ceil().max(1.0) as usize;
            (0..n + 1).map(|i| if i == n { b } else { a + (b - a) * i as f64 / n as f64 }).collect()
        };
        match self {
            Curve::Line { .. } => vec![a, b],
            Curve::Circle { r, .. } => even((b - a) / chord_angle(*r, sag)),
            Curve::Ellipse { a: p, b: q, .. } => even((b - a) / chord_angle(p.max(*q), sag)),
            Curve::Spline(c) => spline::sample(c, a, b, sag),
        }
    }

    /// The stretch from `a` to `b` as a rational spline over some range of its own.
    pub fn to_spline(&self, a: f64, b: f64) -> BCurve {
        match self {
            Curve::Line { .. } => BCurve::line(self.point(a), self.point(b)),
            Curve::Circle { f, r } => arc(f, *r, *r, a, b),
            Curve::Ellipse { f, a: p, b: q } => arc(f, *p, *q, a, b),
            Curve::Spline(c) => c.between(a, b),
        }
    }

    /// The length of the stretch from `a` to `b`.
    pub fn length(&self, a: f64, b: f64) -> f64 {
        match self {
            Curve::Line { .. } => b - a,
            Curve::Circle { r, .. } => r * (b - a),
            _ => {
                let mut breaks = vec![a];
                if let Curve::Spline(c) = self {
                    for k in c.breaks() {
                        if k > a && k < b {
                            breaks.push(k);
                        }
                    }
                }
                breaks.push(b);
                let rule = numeric::quad::gauss(8);
                // The derivative is made of differences of points, which are as rough as the points are far out.
                let size = self.bounds(a, b).reach();
                breaks.windows(2).map(|w| spline::integral(&rule, w[0], w[1], size, &|t| self.jet(t, 1)[1].norm())).sum()
            }
        }
    }
}

fn round(f: &Frame, a: f64, b: f64, t: f64) -> Jet {
    let (s, c) = t.sin_cos();
    let p = f.x * (a * c) + f.y * (b * s);
    let d = f.y * (b * c) - f.x * (a * s);
    [f.o + p, d, -p, -d]
}

/// The angle whose chord on a circle of radius `r` is `sag` high, at most a third of a turn.
fn chord_angle(r: f64, sag: f64) -> f64 {
    if sag >= 0.5 * r { TURN / 3.0 } else { 2.0 * (1.0 - sag / r).acos() }
}

/// The extremes of each coordinate are at the ends or where its derivative is nought.
fn arc_bounds(f: &Frame, a: f64, b: f64, lo: f64, hi: f64) -> Bounds {
    let mut out = Bounds::of(&[round(f, a, b, lo)[0], round(f, a, b, hi)[0]]);
    for i in 0..3 {
        let t = (b * f.y.at(i)).atan2(a * f.x.at(i));
        for s in [t, t + PI] {
            let s = wrap(s, lo);
            if s <= hi {
                out = out.with(round(f, a, b, s)[0]);
            }
        }
    }
    out
}

/// Where the point of the ellipse `(a cos t, b sin t)` nearest to `(x, y)` is. It lies in the point's own quadrant, and
/// the derivative of the distance has one root there (Eberly).
fn ellipse_foot(a: f64, b: f64, x: f64, y: f64) -> f64 {
    let (px, py) = (x.abs(), y.abs());
    let slope = |t: f64| {
        let (s, c) = t.sin_cos();
        (a * a - b * b) * s * c - px * a * s + py * b * c
    };
    let t = if slope(0.0) * slope(FRAC_PI_2) < 0.0 {
        numeric::roots::between(&slope, 0.0, FRAC_PI_2)
    } else {
        let d = |t: f64| (a * t.cos() - px).hypot(b * t.sin() - py);
        if d(0.0) <= d(FRAC_PI_2) { 0.0 } else { FRAC_PI_2 }
    };
    let t = if x < 0.0 { PI - t } else { t };
    if y < 0.0 { -t } else { t }
}

/// The image of an ellipse, `u cos t + v sin t` with `u` and `v` the images of its axes. Its own axes are that point
/// and the one a quarter turn on from it at the angle `s` where the two are square, `tan 2s = 2 u·v / (u² - v²)`.
fn conic(m: &Affine, f: &Frame, a: f64, b: f64) -> (Curve, [f64; 2]) {
    let (u, v) = (m.vector(f.x * a), m.vector(f.y * b));
    let o = m.point(f.o);
    let size = u.norm() * v.norm();
    let square = numeric::tol::negligible(u.dot(v), size);
    let s = if square { 0.0 } else { 0.5 * (2.0 * u.dot(v)).atan2(u.norm2() - v.norm2()) };
    let (sin, cos) = s.sin_cos();
    let (p, q) = (u * cos + v * sin, v * cos - u * sin);
    let (long, short) = (p.norm(), q.norm());
    let g = Frame { o, x: p / long, y: q / short, z: p.cross(q).unit() };
    let c = if numeric::tol::negligible(long - short, long) {
        Curve::Circle { f: g, r: long }
    } else {
        Curve::Ellipse { f: g, a: long, b: short }
    };
    (c, [1.0, -s])
}

/// An elliptic arc as rational quadratics, each at most a quarter turn.
fn arc(f: &Frame, a: f64, b: f64, lo: f64, hi: f64) -> BCurve {
    let n = ((hi - lo) / FRAC_PI_2 - f64::EPSILON * 8.0).ceil().max(1.0) as usize;
    let h = (hi - lo) / n as f64;
    let w = (0.5 * h).cos();
    let at = |t: f64, k: f64| f.point(a * t.cos() * k, b * t.sin() * k, 0.0);
    let mut points: Vec<H> = vec![lift(at(lo, 1.0), 1.0)];
    let mut knots = vec![lo; 3];
    for i in 0..n {
        let t = lo + h * i as f64;
        points.push(lift(at(t + 0.5 * h, 1.0 / w), w));
        let end = if i + 1 == n { hi } else { t + h };
        points.push(lift(at(end, 1.0), 1.0));
        knots.push(end);
        knots.push(end);
    }
    knots.push(hi);
    BCurve { degree: 2, knots, points }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::v3;

    #[test]
    fn conics() {
        let f = Frame::toward(v3(1.0, 2.0, 3.0), v3(1.0, 2.0, 2.0), V3::X);
        let e = Curve::Ellipse { f, a: 3.0, b: 1.0 };
        for i in 0..20 {
            let t = 0.1 + 0.3 * i as f64;
            let j = e.jet(t, 2);
            let n = j[1].cross(f.z).unit();
            let q = j[0] + n * 0.2;
            assert!((e.nearest(q, 0.0, TURN) - wrap(t, 0.0)).abs() < 1e-12, "{t}");
            assert!(e.bounds(0.0, TURN).grow(1e-12).has(j[0]));
            let s = e.to_spline(0.0, 5.0);
            assert!(e.nearest(s.point(0.25 * i as f64), 0.0, 5.0) <= 5.0);
            let p = s.point(0.25 * i as f64);
            assert!(e.point(e.nearest(p, 0.0, 5.0)).dist(p) < 1e-13);
        }
        assert!((e.length(0.0, TURN) - 13.364893220555258).abs() < 1e-5);
    }

    #[test]
    fn maps() {
        let m = Affine { x: v3(2.0, 0.0, 0.0), y: v3(0.5, 1.0, 0.0), z: v3(0.0, 0.3, 1.0), t: v3(1.0, 1.0, 1.0) };
        let c = Curve::Circle { f: Frame::WORLD, r: 2.0 };
        let (d, [k, shift]) = c.moved(&m);
        assert!(d.point(1.0 * k + shift).dist(m.point(c.point(1.0))) < 1e-14);
    }
}
