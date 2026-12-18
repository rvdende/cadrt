// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::sheet::{revolved, Sheet};
use crate::{near, wrap, Curve, TURN};
use geom::{v2, Affine, Bounds, Frame, V2, V3};
use nurbs::{BSurface, Patch};
use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

/// A surface with two parameters. Its own normal is `S_u × S_v`, outward for the round ones.
#[derive(Clone, Debug)]
pub enum Surface {
    /// `o + u x + v y`.
    Plane(Frame),
    /// At the angle u about z, `v` up it.
    Cylinder { f: Frame, r: f64 },
    /// One nappe, from the apex at the frame's origin along z. `sin` and `cos` are of the angle between the axis and the
    /// side, u is the angle about the axis, and v the length along the side.
    Cone { f: Frame, sin: f64, cos: f64 },
    /// The longitude u and the latitude v.
    Sphere { f: Frame, r: f64 },
    /// The angle u about z and v about the tube, whose middle is `major` from the axis. `major` may be below nought:
    /// the tube is then the part of it beyond the axis, a lemon's skin.
    /// The turn's angle and the tube's. Where the tube reaches the axis, only what is on one side of it: for `major` above
    /// nought the outside of an apple, and for `major` below it a lemon.
    Torus { f: Frame, major: f64, minor: f64 },
    Spline(Arc<Sheet>),
}

/// The principal curvatures, with the larger first, and the first one's direction. Positive where the surface bends
/// away from its normal, as a ball does.
#[derive(Clone, Copy, Debug)]
pub struct Curvature {
    pub most: f64,
    pub least: f64,
    pub along: V3,
}

impl Surface {
    pub fn spline(s: BSurface) -> Surface {
        Surface::Spline(Arc::new(Sheet::new(s)))
    }

    /// The cone about z through the circles of radius `r0` at the origin and `r1` at height `h`, whichever is wider.
    pub fn cone(f: &Frame, r0: f64, r1: f64, h: f64) -> Surface {
        let slant = (r1 - r0).hypot(h);
        let z = if r1 > r0 { f.z } else { -f.z };
        let up = if r1 > r0 { *f } else { f.flipped() };
        let (sin, cos) = ((r1 - r0).abs() / slant, h.abs() / slant);
        Surface::Cone { f: up.at(f.o - z * (r0 * cos / sin)), sin, cos }
    }

    pub fn patch(&self, u: f64, v: f64, order: usize) -> Patch {
        let o = V3::ZERO;
        match self {
            Surface::Plane(f) => Patch { p: f.point(u, v, 0.0), u: f.x, v: f.y, uu: o, uv: o, vv: o },
            Surface::Cylinder { f, r } => {
                let (e, t) = spoke(f, u);
                Patch { p: f.o + e * *r + f.z * v, u: t * *r, v: f.z, uu: -e * *r, uv: o, vv: o }
            }
            Surface::Cone { f, sin, cos } => {
                let (e, t) = spoke(f, u);
                let side = e * *sin + f.z * *cos;
                let w = v * sin;
                Patch { p: f.o + side * v, u: t * w, v: side, uu: -e * w, uv: t * *sin, vv: o }
            }
            Surface::Sphere { f, r } => tube(f, 0.0, *r, u, v),
            Surface::Torus { f, major, minor } => tube(f, *major, *minor, u, v),
            Surface::Spline(s) => s.patch(u, v, order),
        }
    }

    pub fn point(&self, q: V2) -> V3 {
        self.patch(q.x, q.y, 0).p
    }

    /// The unit normal. At a pole, where one derivative is nought, the limit that the mixed one gives.
    pub fn normal(&self, q: V2) -> V3 {
        match self {
            Surface::Plane(f) => f.z,
            Surface::Cylinder { f, .. } => spoke(f, q.x).0,
            Surface::Cone { f, sin, cos } => spoke(f, q.x).0 * *cos - f.z * *sin,
            Surface::Sphere { f, .. } | Surface::Torus { f, .. } => {
                let (s, c) = q.y.sin_cos();
                spoke(f, q.x).0 * c + f.z * s
            }
            Surface::Spline(s) => {
                let j = s.patch(q.x, q.y, 2);
                let [a, b] = s.range(0);
                let [c, d] = s.range(1);
                let size = s.bounds.diagonal();
                let flat = |x: V3, len: f64| x.norm() * len <= size * f64::EPSILON.sqrt();
                // Off an edge the mixed derivative points inward or outward, as the edge is the first or the last.
                if flat(j.u, b - a) {
                    let k = if q.y > 0.5 * (c + d) { -1.0 } else { 1.0 };
                    return (j.uv * k).cross(j.v).unit();
                }
                if flat(j.v, d - c) {
                    let k = if q.x > 0.5 * (a + b) { -1.0 } else { 1.0 };
                    return j.u.cross(j.uv * k).unit();
                }
                j.u.cross(j.v).unit()
            }
        }
    }

    /// The signed distance, positive on the normal's side, of the kinds that have a closed form.
    pub fn gap(&self, p: V3) -> Option<f64> {
        Some(match self {
            Surface::Plane(f) => (p - f.o).dot(f.z),
            Surface::Cylinder { f, r } => {
                let q = f.local(p);
                q.x.hypot(q.y) - r
            }
            Surface::Cone { f, sin, cos } => {
                let q = f.local(p);
                q.x.hypot(q.y) * cos - q.z * sin
            }
            Surface::Sphere { f, r } => p.dist(f.o) - r,
            Surface::Torus { f, major, minor } => {
                let q = f.local(p);
                (q.x.hypot(q.y) - major).hypot(q.z) - minor
            }
            Surface::Spline(_) => return None,
        })
    }

    /// The parameters of a point of the surface, or of the surface's point nearest to one off it. A guess tells a
    /// spline where to start, and the round ones which turn to count in.
    pub fn invert(&self, p: V3, guess: Option<V2>) -> V2 {
        let angle = |x: f64, g: Option<f64>| match g {
            Some(g) => near(x, g),
            None => x,
        };
        match self {
            Surface::Plane(f) => {
                let q = f.local(p);
                v2(q.x, q.y)
            }
            Surface::Cylinder { f, .. } => {
                let q = f.local(p);
                v2(angle(q.y.atan2(q.x), guess.map(|g| g.x)), q.z)
            }
            Surface::Cone { f, sin, cos } => {
                let q = f.local(p);
                let v = (q.x.hypot(q.y) * sin + q.z * cos).max(0.0);
                v2(angle(q.y.atan2(q.x), guess.map(|g| g.x)), v)
            }
            Surface::Sphere { f, .. } => {
                let q = f.local(p);
                v2(angle(q.y.atan2(q.x), guess.map(|g| g.x)), q.z.atan2(q.x.hypot(q.y)))
            }
            Surface::Torus { f, major, .. } => {
                let q = f.local(p);
                let v = q.z.atan2(q.x.hypot(q.y) - major);
                let v = self.tip().map_or_else(|| angle(v, guess.map(|g| g.y)), |a| v.max(-a).min(a));
                v2(angle(q.y.atan2(q.x), guess.map(|g| g.x)), v)
            }
            Surface::Spline(s) => s.invert(p, guess),
        }
    }

    /// The points where one of the round kinds comes to a point, each as the cone that it is like there.
    pub fn apexes(&self) -> Vec<Surface> {
        match (self, self.tip()) {
            (Surface::Cone { .. }, _) => vec![self.clone()],
            (Surface::Torus { f, minor, .. }, Some(a)) => {
                let (sin, cos) = a.sin_cos();
                // From the upper tip an apple's side rises, and a lemon's falls.
                let cone = |g: &Frame, h: f64| Surface::Cone {
                    f: if cos < 0.0 { g.at(f.o + g.z * h) } else { g.flipped().at(f.o + g.z * h) },
                    sin: sin.abs(),
                    cos: cos.abs(),
                };
                let h = minor * sin;
                if cos.abs() * minor <= f64::EPSILON * minor { Vec::new() } else { vec![cone(f, h), cone(&f.flipped(), h)] }
            }
            _ => Vec::new(),
        }
    }

    /// The tube's angle at which a torus meets its axis, if it does: minus that is the other place.
    pub fn tip(&self) -> Option<f64> {
        match self {
            Surface::Torus { major, minor, .. } if major <= minor => Some((-major / minor).acos()),
            _ => None,
        }
    }

    /// The distance from a point to the whole surface.
    pub fn off(&self, p: V3, guess: Option<V2>) -> f64 {
        if let Some(a) = self.tip() {
            let v = self.invert(p, None).y;
            if v.abs() >= a {
                return p.dist(self.point(v2(0.0, a.copysign(v))));
            }
        }
        match (self.gap(p), self) {
            (Some(d), _) => d.abs(),
            (None, Surface::Spline(s)) => match guess {
                Some(g) => s.foot(p, g).1,
                None => s.nearest(p).1,
            },
            (None, _) => 0.0,
        }
    }

    /// The parameters' periods, where they have any.
    pub fn periods(&self) -> [Option<f64>; 2] {
        match self {
            Surface::Plane(_) => [None, None],
            Surface::Torus { .. } if self.tip().is_none() => [Some(TURN), Some(TURN)],
            Surface::Spline(s) => [0, 1].map(|k| if s.wraps[k] { Some(s.range(k)[1] - s.range(k)[0]) } else { None }),
            _ => [Some(TURN), None],
        }
    }

    /// For a surface that closes one way, where the other parameter ends in a pole, a point that all of the turn has in
    /// common: the first and the last value.
    pub fn poles(&self) -> [Option<f64>; 2] {
        match self {
            Surface::Sphere { .. } => [Some(-FRAC_PI_2), Some(FRAC_PI_2)],
            Surface::Cone { .. } => [Some(0.0), None],
            Surface::Torus { .. } => self.tip().map_or([None, None], |a| [Some(-a), Some(a)]),
            Surface::Spline(s) if s.wraps[0] != s.wraps[1] => {
                let across = if s.wraps[0] { 1 } else { 0 };
                let r = s.range(across);
                [0, 1].map(|end| s.poles[across][end].map(|_| r[end]))
            }
            _ => [None, None],
        }
    }

    /// The angle at which a point beside `at` lies about it, counted the way that turns about the surface's normal. Any
    /// orderly measure of it will do: this one is taken in the parameters, or about a pole from the turn itself.
    pub fn heading(&self, at: V3, beside: V3) -> f64 {
        let close = |x: V3, size: f64| numeric::tol::negligible(at.dist(x), size + at.largest());
        let pole = match self {
            Surface::Sphere { f, r } if close(f.o + f.z * *r, *r) => Some((0, 1.0)),
            Surface::Sphere { f, r } if close(f.o - f.z * *r, *r) => Some((0, -1.0)),
            Surface::Torus { minor, .. } if self.tip().is_some_and(|a| close(self.point(v2(0.0, a)), *minor)) => Some((0, 1.0)),
            Surface::Torus { minor, .. } if self.tip().is_some_and(|a| close(self.point(v2(0.0, -a)), *minor)) => Some((0, -1.0)),
            Surface::Cone { f, .. } if at.dist(f.o) <= f64::EPSILON.sqrt() * beside.dist(f.o) => Some((0, -1.0)),
            Surface::Spline(s) => s.pole(at).map(|(way, x)| {
                let last = x == s.range(way)[1];
                (1 - way, if last == (way == 1) { 1.0 } else { -1.0 })
            }),
            _ => None,
        };
        let units = self.periods().map(|p| p.map_or(1.0, |p| p / TURN));
        if let Some((turn, sign)) = pole {
            let q = self.invert(beside, None);
            return sign * if turn == 0 { q.x / units[0] } else { q.y / units[1] };
        }
        let q = self.invert(at, None);
        let r = self.invert(beside, Some(q));
        let j = self.patch(q.x, q.y, 1);
        let mut d = r - q;
        for (x, p) in [&mut d.x, &mut d.y].into_iter().zip(self.periods()) {
            if let Some(p) = p {
                *x -= (*x / p).round() * p;
            }
        }
        // In lengths along the two parameters, which keeps thin angles from closing up.
        (d.y * j.v.norm()).atan2(d.x * j.u.norm())
    }

    pub fn is_plane(&self) -> bool {
        matches!(self, Surface::Plane(_))
    }

    /// The box of the part over a rectangle of parameters.
    pub fn bounds(&self, u: [f64; 2], v: [f64; 2]) -> Bounds {
        let ring = |f: &Frame, r: f64, z: f64| Curve::Circle { f: f.at(f.o + f.z * z), r }.bounds(u[0], u[1]);
        match self {
            Surface::Plane(_) => {
                Bounds::of(&[v2(u[0], v[0]), v2(u[1], v[0]), v2(u[0], v[1]), v2(u[1], v[1])].map(|q| self.point(q)))
            }
            Surface::Cylinder { f, r } => ring(f, *r, v[0]).join(&ring(f, *r, v[1])),
            Surface::Cone { f, sin, cos } => {
                ring(f, v[0] * sin, v[0] * cos).join(&ring(f, v[1] * sin, v[1] * cos))
            }
            Surface::Sphere { f, r } => skin_bounds(f, 0.0, *r, u, v),
            Surface::Torus { f, major, minor } => skin_bounds(f, *major, *minor, u, v),
            Surface::Spline(s) => {
                let whole = |k: usize, r: [f64; 2]| {
                    let [a, b] = s.range(k);
                    // A stretch across the join is taken as the whole way round.
                    if r[0] < a || r[1] > b { [a, b] } else { r }
                };
                s.s.bounds(whole(0, u), whole(1, v))
            }
        }
    }

    /// The principal curvatures at a point, from the fundamental forms.
    pub fn curvature(&self, q: V2) -> Curvature {
        let q = self.off_pole(q);
        let j = self.patch(q.x, q.y, 2);
        let n = self.normal(q);
        // The shape operator in an orthonormal basis of the tangent plane.
        let a = if j.u.norm2() >= j.v.norm2() { j.u.unit() } else { j.v.unit() };
        let b = n.cross(a);
        let (ua, ub, va, vb) = (j.u.dot(a), j.u.dot(b), j.v.dot(a), j.v.dot(b));
        let det = ua * vb - ub * va;
        let (l, m, k) = (-j.uu.dot(n), -j.uv.dot(n), -j.vv.dot(n));
        // a = (vb S_u - ub S_v) / det and b = (-va S_u + ua S_v) / det.
        let aa = (l * vb * vb - 2.0 * m * vb * ub + k * ub * ub) / (det * det);
        let bb = (l * va * va - 2.0 * m * va * ua + k * ua * ua) / (det * det);
        let ab = (-l * vb * va + m * (vb * ua + ub * va) - k * ub * ua) / (det * det);
        let (mean, half) = (0.5 * (aa + bb), (0.5 * (aa - bb)).hypot(ab));
        let t = 0.5 * (2.0 * ab).atan2(aa - bb);
        Curvature { most: mean + half, least: mean - half, along: a * t.cos() + b * t.sin() }
    }

    /// The parameters, or if a spline's pole is there some just beside it. The curvature divides by the squares of the
    /// tangents, which are nought there. At a fourth root of a rounding away, what rounding does to it is as little as
    /// what the distance does.
    fn off_pole(&self, q: V2) -> V2 {
        let Surface::Spline(s) = self else { return q };
        let step = f64::EPSILON.sqrt().sqrt();
        let fix = |x: f64, way: usize| {
            let [a, b] = s.range(way);
            let lo = if s.poles[way][0].is_some() { a + (b - a) * step } else { x };
            let hi = if s.poles[way][1].is_some() { b - (b - a) * step } else { x };
            x.max(lo).min(hi)
        };
        v2(fix(q.x, 0), fix(q.y, 1))
    }

    /// The curvature of the surface along a unit tangent, positive where it bends away from the normal.
    pub fn bend(&self, q: V2, along: V3) -> f64 {
        let c = self.curvature(q);
        let x = along.dot(c.along);
        c.most * x * x + c.least * (1.0 - x * x).max(0.0)
    }

    /// Where the map takes the surface. One that is not a similarity makes a round surface a spline, over the rectangle
    /// of parameters given.
    pub fn moved(&self, m: &Affine, u: [f64; 2], v: [f64; 2]) -> Surface {
        if let Surface::Plane(f) = self {
            let z = m.normal(f.z).unit();
            return Surface::Plane(Frame::toward(m.point(f.o), z, m.vector(f.x)));
        }
        if let Surface::Spline(s) = self {
            return Surface::spline(s.s.moved(m));
        }
        let Some(k) = m.similarity() else {
            return Surface::spline(self.to_spline(u, v).moved(m));
        };
        let g = |f: &Frame| m.frame(f);
        match self {
            Surface::Cylinder { f, r } => Surface::Cylinder { f: g(f), r: r * k },
            Surface::Cone { f, sin, cos } => Surface::Cone { f: g(f), sin: *sin, cos: *cos },
            Surface::Sphere { f, r } => Surface::Sphere { f: g(f), r: r * k },
            Surface::Torus { f, major, minor } => Surface::Torus { f: g(f), major: major * k, minor: minor * k },
            _ => self.clone(),
        }
    }

    /// The part over a rectangle of parameters as a rational spline.
    pub fn to_spline(&self, u: [f64; 2], v: [f64; 2]) -> BSurface {
        let side = |f: &Frame, a: V3, b: V3| revolved(&nurbs::BCurve::line(a, b), f, u[0], u[1]);
        match self {
            Surface::Plane(f) => {
                let h = |a: f64, b: f64| nurbs::lift(f.point(a, b, 0.0), 1.0);
                let points = vec![h(u[0], v[0]), h(u[0], v[1]), h(u[1], v[0]), h(u[1], v[1])];
                let k = |r: [f64; 2]| vec![r[0], r[0], r[1], r[1]];
                BSurface { degree: [1, 1], knots: [k(u), k(v)], size: [2, 2], points }
            }
            Surface::Cylinder { f, r } => side(f, f.point(*r, 0.0, v[0]), f.point(*r, 0.0, v[1])),
            Surface::Cone { f, sin, cos } => {
                side(f, f.point(v[0] * sin, 0.0, v[0] * cos), f.point(v[1] * sin, 0.0, v[1] * cos))
            }
            Surface::Sphere { f, r } => revolved(&meridian(f, 0.0, *r).to_spline(v[0], v[1]), f, u[0], u[1]),
            Surface::Torus { f, major, minor } => {
                revolved(&meridian(f, *major, *minor).to_spline(v[0], v[1]), f, u[0], u[1])
            }
            Surface::Spline(s) => s.s.between(u, v),
        }
    }

    /// The surface `d` away along the normal, where it is one of the kinds with a closed form.
    pub fn offset(&self, d: f64) -> Option<Surface> {
        Some(match self {
            Surface::Plane(f) => Surface::Plane(f.at(f.o + f.z * d)),
            Surface::Cylinder { f, r } if r + d > 0.0 => Surface::Cylinder { f: *f, r: r + d },
            Surface::Cone { f, sin, cos } => Surface::Cone { f: f.at(f.o - f.z * (d / sin)), sin: *sin, cos: *cos },
            Surface::Sphere { f, r } if r + d > 0.0 => Surface::Sphere { f: *f, r: r + d },
            Surface::Torus { f, major, minor } if minor + d > 0.0 && (*major > *minor) == (*major > minor + d) => {
                Surface::Torus { f: *f, major: *major, minor: minor + d }
            }
            _ => return None,
        })
    }

    /// Whether the two are one surface to within `tol` over a ball of radius `size` about `at`, a point of this one,
    /// and if so whether their normals agree.
    pub fn same(&self, other: &Surface, at: V3, size: f64, tol: f64) -> Option<bool> {
        let line = |f: &Frame, g: &Frame| {
            // Two axes that stay within tol of each other for that long.
            let d = at - g.o;
            let foot = g.o + g.z * d.dot(g.z);
            let off = foot - f.o;
            f.z.cross(g.z).norm() * size <= tol && (off - f.z * off.dot(f.z)).norm() <= tol
        };
        match (self, other) {
            (Surface::Plane(f), Surface::Plane(g)) => {
                let flat = f.z.cross(g.z).norm() * size <= tol && (at - g.o).dot(g.z).abs() <= tol;
                if flat { Some(f.z.dot(g.z) > 0.0) } else { None }
            }
            (Surface::Cylinder { f, r }, Surface::Cylinder { f: g, r: s }) => {
                if (r - s).abs() <= tol && line(f, g) { Some(true) } else { None }
            }
            (Surface::Sphere { f, r }, Surface::Sphere { f: g, r: s }) => {
                if (r - s).abs() <= tol && f.o.dist(g.o) <= tol { Some(true) } else { None }
            }
            (Surface::Cone { f, sin, cos }, Surface::Cone { f: g, sin: s, cos: c }) => {
                let long = size.max(at.dist(f.o));
                let alike = (sin * c - cos * s).abs() * long <= tol && f.o.dist(g.o) * sin.min(*s) <= tol;
                if alike && line(f, g) && f.z.dot(g.z) > 0.0 { Some(true) } else { None }
            }
            (Surface::Torus { f, major, minor }, Surface::Torus { f: g, major: a, minor: b }) => {
                let alike = (major - a).abs() <= tol && (minor - b).abs() <= tol && f.o.dist(g.o) <= tol;
                if alike && f.z.cross(g.z).norm() * (major.abs() + minor) <= tol { Some(true) } else { None }
            }
            (Surface::Spline(s), Surface::Spline(t)) if Arc::ptr_eq(s, t) => Some(true),
            _ => None,
        }
    }
}

/// The unit vector out from the axis at an angle, and the one along the turn.
fn spoke(f: &Frame, u: f64) -> (V3, V3) {
    let (s, c) = u.sin_cos();
    (f.x * c + f.y * s, f.y * c - f.x * s)
}

fn tube(f: &Frame, major: f64, minor: f64, u: f64, v: f64) -> Patch {
    let (e, t) = spoke(f, u);
    let (s, c) = v.sin_cos();
    let w = major + minor * c;
    let out = (e * c + f.z * s) * minor;
    Patch {
        p: f.o + e * major + out,
        u: t * w,
        v: (f.z * c - e * s) * minor,
        uu: -e * w,
        uv: t * (-minor * s),
        vv: -out,
    }
}

/// The tube's section at u = 0, by the angle v.
fn meridian(f: &Frame, major: f64, minor: f64) -> Curve {
    Curve::Circle { f: Frame { o: f.o + f.x * major, x: f.x, y: f.z, z: -f.y }, r: minor }
}

/// A box round part of a sphere or a torus: the circles at the ends of `v` and where the tube is widest or highest
/// between them along each axis.
fn skin_bounds(f: &Frame, major: f64, minor: f64, u: [f64; 2], v: [f64; 2]) -> Bounds {
    let ring = |t: f64| {
        let (s, c) = t.sin_cos();
        Curve::Circle { f: f.at(f.o + f.z * (minor * s)), r: (major + minor * c).max(0.0) }.bounds(u[0], u[1])
    };
    let mut out = ring(v[0]).join(&ring(v[1]));
    let steps = [0.0, FRAC_PI_2, PI, -FRAC_PI_2];
    for t in steps {
        let t = wrap(t, v[0]);
        if t <= v[1] {
            out = out.join(&ring(t));
        }
    }
    // Between those circles a slanted axis can reach farther, by at most what the arcs bulge over their chords: the
    // box of the circles at the corners of each quarter holds all but that. We find the reach along each axis.
    for i in 0..3 {
        let (x, y, z) = (f.x.at(i), f.y.at(i), f.z.at(i));
        for a in [y.atan2(x), y.atan2(x) + PI] {
            let a = wrap(a, u[0]);
            for a in [if a <= u[1] { a } else { u[0] }, u[0], u[1]] {
                let out_ = x * a.cos() + y * a.sin();
                for b in [z.atan2(out_), z.atan2(out_) + PI] {
                    let b = wrap(b, v[0]);
                    if b <= v[1] {
                        out = out.with(tube(f, major, minor, a, b).p);
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::v3;

    fn all() -> Vec<Surface> {
        let f = Frame::toward(v3(1.0, 2.0, 3.0), v3(1.0, 2.0, 2.0), V3::X);
        let t = Surface::Torus { f, major: 5.0, minor: 2.0 };
        vec![
            Surface::Plane(f),
            Surface::Cylinder { f, r: 2.0 },
            Surface::cone(&f, 3.0, 1.0, 4.0),
            Surface::Sphere { f, r: 3.0 },
            Surface::spline(t.to_spline([0.0, TURN], [0.0, TURN])),
            t,
        ]
    }

    #[test]
    fn inverts_and_differentiates() {
        for s in all() {
            for k in 0..40 {
                let q = v2(0.05 + 0.02 * k as f64, 0.9 - 0.02 * k as f64);
                let j = s.patch(q.x, q.y, 2);
                let r = s.invert(j.p, None);
                assert!(s.point(r).dist(j.p) < 1e-12, "{s:?}");
                let h = 1e-5;
                let du = (s.point(v2(q.x + h, q.y)) - s.point(v2(q.x - h, q.y))) / (2.0 * h);
                assert!(du.dist(j.u) < 1e-7);
                let dv = (s.patch(q.x, q.y + h, 1).u - s.patch(q.x, q.y - h, 1).u) / (2.0 * h);
                assert!(dv.dist(j.uv) < 1e-7);
                assert!(s.normal(q).dot(j.u.cross(j.v).unit()) > 1.0 - 1e-12);
                if let Some(d) = s.gap(j.p + s.normal(q) * 0.3) {
                    assert!((d - 0.3).abs() < 1e-12);
                }
                let b = s.bounds([0.0, 1.0], [0.0, 1.0]).grow(1e-12);
                assert!(b.has(j.p), "{s:?} {b:?}");
            }
        }
        if let Surface::Spline(s) = &all()[4] {
            assert_eq!(s.wraps, [true, true]);
        }
    }

    #[test]
    fn curvatures() {
        let t = Surface::Torus { f: Frame::WORLD, major: 5.0, minor: 2.0 };
        let c = t.curvature(v2(0.3, 1.0));
        assert!((c.most - 0.5).abs() < 1e-14);
        assert!((c.least - 1f64.cos() / (5.0 + 2.0 * 1f64.cos())).abs() < 1e-14);
        let s = Surface::spline(t.to_spline([0.0, TURN], [0.0, TURN]));
        let d = s.curvature(s.invert(t.point(v2(0.3, 1.0)), None));
        assert!((c.least - d.least).abs() < 1e-12 && (c.most - d.most).abs() < 1e-12);
    }
}
