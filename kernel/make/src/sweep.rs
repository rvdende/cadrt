// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::{invalid, Made, Tube, Wire};
use brep::{Body, Path};
use geom::{Affine, Frame, V3};
use nurbs::{lift, skin_fit, BSurface, Section, H};
use shape::{revolved, Curve, Surface, TURN};

/// A motion: where an affine map has got to at `t`, and its first two derivatives.
pub type Motion<'a> = dyn Fn(f64) -> [Affine; 3] + 'a;

/// What a path sweeps, where that is known to be one of the round kinds.
pub type Known<'a> = dyn Fn(&Path) -> Option<Surface> + 'a;

/// The region slid along a vector.
pub fn extrude(w: &Wire, by: V3) -> Made<Body> {
    let rise = by.dot(w.frame.z);
    if rise.abs() <= w.tol().merge {
        return invalid("the region does not leave its plane");
    }
    let w = if rise < 0.0 { w.turned() } else { w.clone() };
    ruled(&w, &w.moved(&Affine::shift(by)))
}

/// The straight lines between a region and an image of it, path for path.
pub fn loft(first: &Wire, last: &Wire) -> Made<Body> {
    let matched = first.loops.len() == last.loops.len()
        && first.loops.iter().zip(&last.loops).all(|(a, b)| a.len() == b.len());
    if !matched {
        return invalid("the two sections do not have the same parts");
    }
    ruled(first, last)
}

fn ruled(w: &Wire, top: &Wire) -> Made<Body> {
    let tol = w.tol().merge;
    let each = |f: &dyn Fn(&Path, &Path) -> Option<Surface>| -> Vec<Vec<Option<Surface>>> {
        w.loops.iter().zip(&top.loops).map(|(a, b)| a.iter().zip(b).map(|(p, q)| f(p, q)).collect()).collect()
    };
    let rail = |p: &Path, q: &Path| Some(Curve::segment(p.from(), q.from()));
    let rails = w.loops.iter().zip(&top.loops).map(|(a, b)| a.iter().zip(b).map(|(p, q)| rail(p, q)).collect()).collect();
    Tube {
        first: w.loops.clone(),
        last: Some(top.loops.clone()),
        rails,
        sides: each(&|p, q| Some(between(p, q, tol))),
        caps: [Surface::Plane(w.frame), Surface::Plane(top.frame)],
        outer: w.outer.clone(),
    }
    .body()
}

/// The surface of the lines between two curves, at like parts of their ranges.
fn between(p: &Path, q: &Path, tol: f64) -> Surface {
    let (a, b) = (p.from(), p.to());
    let (c, d) = (q.from(), q.to());
    match (&p.curve, &q.curve) {
        (Curve::Line { .. }, Curve::Line { .. }) => {
            // Flat where the four corners are.
            let n = (b - a).cross(c - a).unit();
            if (d - a).dot(n).abs() <= tol {
                return Surface::Plane(Frame::toward(a, n, b - a));
            }
        }
        (Curve::Circle { f, r }, Curve::Circle { f: g, r: s }) => {
            let up = g.o - f.o;
            if up.cross(f.z).norm() <= tol && f.z.cross(g.z).norm() * r.max(*s) <= tol {
                let z = if up.dot(f.z) >= 0.0 { *f } else { f.flipped() };
                return if (r - s).abs() <= tol {
                    Surface::Cylinder { f: z, r: *r }
                } else {
                    Surface::cone(&z, *r, *s, up.norm())
                };
            }
        }
        _ => {}
    }
    let (x, y) = (p.curve.to_spline(p.range[0], p.range[1]), q.curve.to_spline(q.range[0], q.range[1]));
    let x = x.over(0.0, 1.0);
    // An image of a path under an affine map has the same degree and knots, whatever its points.
    let y = if y.degree == x.degree && y.points.len() == x.points.len() { y.over(0.0, 1.0) } else { alike(&x, &y) };
    let mut points = Vec::with_capacity(2 * x.points.len());
    for (h, k) in x.points.iter().zip(&y.points) {
        points.push(*h);
        points.push(*k);
    }
    Surface::spline(BSurface {
        degree: [x.degree, 1],
        size: [x.points.len(), 2],
        knots: [x.knots, vec![0.0, 0.0, 1.0, 1.0]],
        points,
    })
}

fn alike(x: &nurbs::BCurve, y: &nurbs::BCurve) -> nurbs::BCurve {
    let y = y.over(0.0, 1.0);
    y.written(x.degree.max(y.degree), &x.knots)
}

/// The region turned right-handed about the line through `axis`'s origin along its z.
///
/// The region lies in a plane that holds the axis, and does not cross it.
pub fn revolve(w: &Wire, axis: &Frame, angle: f64) -> Made<Body> {
    if !(angle > 0.0 && angle <= TURN * (1.0 + 4.0 * f64::EPSILON)) {
        return invalid("the angle is not between nought and a whole turn");
    }
    let tol = w.tol().merge;
    let size = w.bounds().diagonal();
    let flat = w.frame.z.dot(axis.z).abs() * size <= tol && (axis.o - w.frame.o).dot(w.frame.z).abs() <= tol;
    if !flat {
        return invalid("the axis is not in the profile's plane");
    }
    // Out from the axis toward the region.
    let middle = w.bounds().middle() - axis.o;
    let x = (middle - axis.z * middle.dot(axis.z)).unit();
    let f = Frame::toward(axis.o, axis.z, x);
    let out = |p: V3| f.local(p).x;
    for p in w.loops.iter().flatten() {
        let b = p.curve.sample(p.range[0], p.range[1], size / 64.0);
        if b.iter().any(|&t| out(p.curve.point(t)) < -tol) {
            return invalid("the profile crosses the axis");
        }
    }
    let round = angle >= TURN * (1.0 - 4.0 * f64::EPSILON);
    let w = w.halved();
    // The region starts out along y.
    let w = if w.frame.z.dot(f.y) < 0.0 { w.reversed() } else { w };
    let turn = Affine::turn(f.o, f.z, angle);
    let rail = |p: &Path| {
        let a = p.from();
        let q = f.local(a);
        if q.x <= tol { None } else { Some((Curve::Circle { f: f.at(f.point(0.0, 0.0, q.z)), r: q.x }, [0.0, angle])) }
    };
    let rails: Vec<Vec<_>> = w.loops.iter().map(|l| l.iter().map(rail).collect()).collect();
    let sides = w.loops.iter().map(|l| l.iter().map(|p| spun(p, &f, angle, tol)).collect()).collect();
    let end = w.moved(&turn);
    let cap = Surface::Plane(Frame::toward(w.frame.o, f.y, f.x));
    let capped = Surface::Plane(Frame::toward(end.frame.o, turn.vector(f.y), turn.vector(f.x)));
    let last = if round { None } else { Some(end.loops) };
    Tube { first: w.loops, last, rails, sides, caps: [cap, capped], outer: w.outer }.body()
}

/// What a curve in the frame's xz plane sweeps as it turns about z: one of the round kinds where it is one.
pub fn spun(p: &Path, f: &Frame, angle: f64, tol: f64) -> Option<Surface> {
    let (a, b) = (f.local(p.from()), f.local(p.to()));
    match &p.curve {
        Curve::Line { .. } => {
            if a.x <= tol && b.x <= tol {
                return None;
            }
            if (a.z - b.z).abs() <= tol {
                return Some(Surface::Plane(f.at(f.point(0.0, 0.0, a.z))));
            }
            if (a.x - b.x).abs() <= tol {
                return Some(Surface::Cylinder { f: *f, r: a.x });
            }
            let (low, high) = if a.z < b.z { (a, b) } else { (b, a) };
            Some(Surface::cone(&f.at(f.point(0.0, 0.0, low.z)), low.x.max(0.0), high.x.max(0.0), high.z - low.z))
        }
        Curve::Circle { f: g, r } => {
            let c = f.local(g.o);
            let at = f.at(f.point(0.0, 0.0, c.z));
            Some(if c.x.abs() <= tol { Surface::Sphere { f: at, r: *r } } else { Surface::Torus { f: at, major: c.x, minor: *r } })
        }
        _ => Some(Surface::spline(revolved(&p.curve.to_spline(p.range[0], p.range[1]), f, 0.0, angle))),
    }
}

/// The region carried by a motion over `breaks`, at which the motion may be less than smooth. The sides are fitted to
/// within the model's tolerance, but for those that `known` has.
pub fn carried(w: &Wire, breaks: &[f64], motion: &Motion, known: &Known, tol: f64) -> Made<Body> {
    let (start, end) = (breaks[0], breaks[breaks.len() - 1]);
    let first = motion(start)[0];
    let w = if ahead(w, &motion(start)) < 0.0 { w.reversed() } else { w.clone() };
    let mut rails = Vec::new();
    let mut sides = Vec::new();
    for l in &w.loops {
        let mut r = Vec::new();
        let mut s = Vec::new();
        for p in l {
            let a = p.from();
            let at = |t: f64| carry(&motion(t), lift(a, 1.0));
            r.push(Some((Curve::spline(nurbs::fit(breaks, tol, &at)), [start, end])));
            if let Some(x) = known(p) {
                s.push(Some(x));
                continue;
            }
            let c = p.curve.to_spline(p.range[0], p.range[1]);
            let net = |t: f64| -> Section {
                let m = motion(t);
                let mut rows: Section = [Vec::new(), Vec::new(), Vec::new()];
                for &h in &c.points {
                    let j = carry(&m, h);
                    for k in 0..3 {
                        rows[k].push(j[k]);
                    }
                }
                rows
            };
            s.push(Some(Surface::spline(skin_fit(c.degree, &c.knots, breaks, tol, &net))));
        }
        rails.push(r);
        sides.push(s);
    }
    let (low, high) = (w.moved(&first), w.moved(&motion(end)[0]));
    let face = |x: &Wire, m: &[Affine; 3]| {
        Surface::Plane(if ahead(&w, m) < 0.0 { x.frame.flipped() } else { x.frame })
    };
    let caps = [face(&low, &motion(start)), face(&high, &motion(end))];
    Tube { first: low.loops, last: Some(high.loops), rails, sides, caps, outer: w.outer }.body()
}

/// How fast a region in motion goes the way its frame looks, at the corner where that is most.
fn ahead(w: &Wire, m: &[Affine; 3]) -> f64 {
    let z = m[0].normal(w.frame.z);
    let speed = |p: V3| (m[1].vector(p) + m[1].t).dot(z);
    w.loops.iter().flatten().map(|p| speed(p.from())).fold(0.0, |a, b| if b.abs() > a.abs() { b } else { a })
}

/// A homogeneous point's path under a motion, with its first two derivatives.
fn carry(m: &[Affine; 3], h: H) -> [H; 3] {
    let p = geom::v3(h[0], h[1], h[2]);
    let at = |k: usize| {
        let q = m[k].vector(p) + m[k].t * h[3];
        [q.x, q.y, q.z, if k == 0 { h[3] } else { 0.0 }]
    };
    [at(0), at(1), at(2)]
}

/// The region turned about the axis while it rises `rise` for each radian.
pub fn screw(w: &Wire, axis: &Frame, rise: f64, angle: f64) -> Made<Body> {
    if !(angle > 0.0) {
        return invalid("the angle is not above nought");
    }
    let motion = |t: f64| {
        let turn = Affine::turn(axis.o, axis.z, t);
        let spin = |v: V3| axis.z.cross(v);
        let rate = |m: &Affine| Affine { x: spin(m.x), y: spin(m.y), z: spin(m.z), t: spin(m.t - axis.o) };
        let about = Affine { t: turn.t, ..turn };
        let d = rate(&about);
        // The turn's own centre moves with it, so its shift turns about the axis's origin.
        let d2 = Affine { x: spin(d.x), y: spin(d.y), z: spin(d.z), t: spin(d.t) };
        [
            Affine { t: about.t + axis.z * (rise * t), ..about },
            Affine { t: d.t + axis.z * rise, ..d },
            d2,
        ]
    };
    let b = w.bounds();
    let far = b.corners().iter().map(|&p| axis.local(p)).map(|q| q.x.hypot(q.y)).fold(0.0, f64::max);
    let size = (2.0 * far).hypot(rise.abs() * angle + b.diagonal());
    let tol = numeric::Tol::of(size, b.reach() + size).fit;
    // A line along the axis stays on a cylinder.
    let known = |p: &Path| {
        let (a, b) = (axis.local(p.from()), axis.local(p.to()));
        let along = p.curve.is_line() && (a.x - b.x).hypot(a.y - b.y) <= tol;
        if along { Some(Surface::Cylinder { f: *axis, r: a.x.hypot(a.y) }) } else { None }
    };
    carried(w, &[0.0, angle], &motion, &known, tol)
}
