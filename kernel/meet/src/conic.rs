// SPDX-License-Identifier: MIT OR Apache-2.0
use geom::{Frame, V3};
use nurbs::{lift, BCurve};
use shape::{Curve, Surface};

/// One of the second-degree kinds as `|p - o|² - k (d · (p - o))² = c`.
struct Quadric {
    o: V3,
    d: V3,
    k: f64,
    c: f64,
}

fn quadric(s: &Surface) -> Option<Quadric> {
    Some(match s {
        Surface::Sphere { f, r } => Quadric { o: f.o, d: f.z, k: 0.0, c: r * r },
        Surface::Cylinder { f, r } => Quadric { o: f.o, d: f.z, k: 1.0, c: r * r },
        Surface::Cone { f, cos, .. } => Quadric { o: f.o, d: f.z, k: 1.0 / (cos * cos), c: 0.0 },
        _ => return None,
    })
}

/// Planes that hold everything two round surfaces have in common, where there are such. `None` where there are not, or
/// where the surfaces only touch.
///
/// The difference of the two equations, whose squares cancel, then falls into one or two linear factors: for two balls,
/// for two cones with one apex, for any two with one axis, for equal cylinders that cross. Whether it does is settled by
/// the curves that the planes give, which have to lie on both.
pub fn planes(a: &Surface, b: &Surface, at: V3, size: f64, tol: f64) -> Option<Vec<Frame>> {
    let (p, q) = (quadric(a)?, quadric(b)?);
    // About p's origin the difference is q.k (q.d · x)² - p.k (p.d · x)² + g · x + e.
    let c = q.o - p.o;
    let g = (c - q.d * (q.k * q.d.dot(c))) * 2.0;
    let e = q.k * q.d.dot(c) * q.d.dot(c) - c.norm2() + q.c - p.c;
    let plane = |n: V3, h: f64| Frame::on(p.o + n * h, n);
    let same = q.d.cross(p.d).norm() * size <= tol;
    if p.k == 0.0 || q.k == 0.0 || same {
        // One square at most, along d.
        let (d, k) = if q.k == 0.0 { (p.d, -p.k) } else { (q.d, q.k - p.k) };
        if k * size * size <= tol * size && -k * size * size <= tol * size {
            let l = g.norm();
            return if l <= tol { None } else { Some(vec![plane(g / l, -e / l)]) };
        }
        let along = g.dot(d);
        // What is left across d moves the surfaces apart by about as much as it is long.
        if (g - d * along).norm() > tol {
            return None;
        }
        let heights = numeric::roots::quadratic(k, along, e);
        return match heights[..] {
            [x, y] => apart(a, b, [plane(d, x), plane(d, y)], plane(d, 0.5 * (x + y)), at, size, tol),
            _ => Some(Vec::new()),
        };
    }
    // (m · x + s)(n · x + t), with s n + t m = g.
    let (u, v) = (q.d * q.k.sqrt(), p.d * p.k.sqrt());
    let (m, n) = (u - v, u + v);
    let [s, t] = numeric::solve::two(n.norm2(), n.dot(m), n.dot(m), m.norm2(), [g.dot(n), g.dot(m)])?;
    if (s * t - e).abs() > tol * size || (n * s + m * t - g).norm() > tol {
        return None;
    }
    Some(vec![plane(m.unit(), -s / m.norm()), plane(n.unit(), -t / n.norm())])
}

/// The two planes, unless the surfaces are within the tolerance of each other halfway between them.
fn apart(a: &Surface, b: &Surface, both: [Frame; 2], mid: Frame, at: V3, size: f64, tol: f64) -> Option<Vec<Frame>> {
    let curves = flat(&mid, a, at, size, tol, tol)?;
    let touching = |c: &Curve| b.off(c.point(0.0), None) <= tol;
    if !curves.is_empty() && curves.iter().all(touching) { None } else { Some(both.to_vec()) }
}

/// The circles that a torus shares with a surface turned about the same axis.
pub fn levels(a: &Surface, b: &Surface, size: f64, tol: f64) -> Option<Vec<Curve>> {
    let (f, major, minor, o) = match (a, b) {
        (Surface::Torus { f, major, minor }, o) | (o, Surface::Torus { f, major, minor }) => (f, major, minor, o),
        _ => return None,
    };
    let on_axis = |g: &Frame| {
        let d = g.o - f.o;
        g.z.cross(f.z).norm() * size <= tol && (d - f.z * d.dot(f.z)).norm() <= tol
    };
    // What of a tube past its axis is not on the torus.
    let ring = |points: [(f64, f64); 2]| -> Vec<Curve> {
        let circle = |(x, h): (f64, f64)| Curve::Circle { f: f.at(f.o + f.z * h), r: x };
        points.into_iter().filter(|p| p.0 > tol).map(circle).collect()
    };
    // Where a circle about (x, z) of radius r crosses the tube's.
    let round = |x: f64, z: f64, r: f64| {
        let (dx, d) = (x - major, (x - major).hypot(z));
        if d <= tol {
            return Vec::new();
        }
        let l = 0.5 * (d + (minor - r) * (minor + r) / d);
        let h = (minor - l) * (minor + l);
        if l.abs() >= minor - tol {
            return Vec::new();
        }
        let h = h.sqrt();
        ring([1.0, -1.0].map(|s| (major + (l * dx - s * h * z) / d, (l * z + s * h * dx) / d)))
    };
    match o {
        Surface::Sphere { f: g, r } if on_axis(&g.at(g.o)) || on_axis(&Frame { z: f.z, ..*g }) => {
            Some(round(0.0, (g.o - f.o).dot(f.z), *r))
        }
        Surface::Torus { f: g, major: x, minor: r } if on_axis(g) => Some(round(*x, (g.o - f.o).dot(f.z), *r)),
        Surface::Cylinder { f: g, r } if on_axis(g) => {
            let x = r - major;
            if x.abs() >= minor - tol {
                return Some(Vec::new());
            }
            let h = ((minor - x) * (minor + x)).sqrt();
            Some(ring([(*r, h), (*r, -h)]))
        }
        Surface::Cone { f: g, sin, cos } if on_axis(g) => {
            // The foot of the tube's middle on the cone's side, and as far along it each way as the tube's circle goes.
            let up = g.z.dot(f.z).signum();
            let z = (f.o - g.o).dot(g.z);
            let (along, off) = (major * sin + z * cos, major * cos - z * sin);
            if off.abs() >= minor - tol {
                return Some(Vec::new());
            }
            let h = ((minor - off) * (minor + off)).sqrt();
            Some(ring([along + h, along - h].map(|v| (v * sin, (v * cos - z) * up))))
        }
        _ => None,
    }
}

/// The part of a parabola or a hyperbola in which a plane cuts a cone that comes within `size` of `at`: a rational
/// quadratic, exactly.
fn open(plane: &Frame, f: &Frame, sin: f64, cos: f64, at: V3, size: f64) -> Option<Curve> {
    let n = plane.z;
    let c = f.z.dot(n);
    let h = (f.o - plane.o).dot(n);
    // The curve is even about the plane of the axis and the normal. Its middle is on the side of the cone there.
    let out = (n - f.z * c).unit() * -h.signum();
    let side = out * sin + f.z * cos;
    let v = f.o - side * (h / side.dot(n));
    // Its two points at a height past everything wanted.
    let top = (at - f.o).dot(f.z).max((v - f.o).dot(f.z)) + size;
    let r = top * sin / cos;
    let x = -(h + top * c) / out.dot(n);
    let y = ((r - x) * (r + x)).sqrt();
    let across = f.z.cross(out);
    let mid = f.o + f.z * top + out * x;
    // Their tangents meet on the line through the middles.
    let p = mid + across * y;
    let t = (out * (x / r) * cos + across * (y / r) * cos - f.z * sin).cross(n);
    let corner = p - t * (y / t.dot(across));
    let w = mid.dist(v) / v.dist(corner);
    if !(y > 0.0 && w.is_finite() && corner.is_finite()) {
        return None;
    }
    Some(Curve::spline(BCurve::bezier(vec![lift(p, 1.0), lift(corner, w), lift(mid - across * y, 1.0)])))
}

/// The curves in which a plane cuts a surface, where those have a closed form. `None` where they have not, and have to
/// be traced. A plane that only touches the surface, or reaches into a ball or a cylinder by no more than `touch`, has
/// none.
///
/// `at` is a point near which the answer matters, out to `size` from it: two directions that keep within `tol` of each
/// other over that length are one.
pub fn flat(plane: &Frame, s: &Surface, at: V3, size: f64, tol: f64, touch: f64) -> Option<Vec<Curve>> {
    let n = plane.z;
    let along = |d: V3| d.unit().cross(n).norm() * size <= tol;
    let square = |d: V3| d.dot(n).abs() * size <= tol;
    let height = |p: V3| (p - plane.o).dot(n);
    Some(match s {
        Surface::Plane(g) => {
            if along(g.z) {
                return Some(Vec::new());
            }
            let d = n.cross(g.z);
            // The point of the line nearest to `at`.
            let (a, b) = (height(at), (at - g.o).dot(g.z));
            let o = at + (g.z.cross(d) * a + d.cross(n) * b) / d.norm2() * -1.0;
            vec![Curve::Line { o, d: d.unit() }]
        }
        Surface::Sphere { f, r } => {
            let h = height(f.o);
            if h.abs() >= r - touch {
                return Some(Vec::new());
            }
            vec![Curve::Circle { f: plane.at(f.o - n * h), r: ((r - h) * (r + h)).sqrt() }]
        }
        Surface::Cylinder { f, r } => {
            if square(f.z) {
                let z = (f.z - n * f.z.dot(n)).unit();
                let o = f.o + f.z * (at - f.o).dot(f.z);
                let h = height(o);
                if h.abs() >= r - touch {
                    return Some(Vec::new());
                }
                let side = n.cross(z) * ((r - h) * (r + h)).sqrt();
                let o = o - n * h;
                return Some(vec![Curve::Line { o: o + side, d: z }, Curve::Line { o: o - side, d: z }]);
            }
            let c = f.z.dot(n);
            let o = f.o - f.z * (height(f.o) / c);
            if along(f.z) {
                vec![Curve::Circle { f: plane.at(o), r: *r }]
            } else {
                let x = (f.z * c.signum() - n * c.abs()).unit();
                vec![Curve::Ellipse { f: Frame { o, x, y: n.cross(x), z: n }, a: r / c.abs(), b: *r }]
            }
        }
        Surface::Cone { f, sin, cos } => {
            let h = height(f.o);
            // The cosine of the axis to the plane's normal against the half angle's sine: above it, the plane cuts every
            // side of the cone.
            let c = f.z.dot(n);
            if h.abs() <= tol {
                // Through the apex: the sides square to the normal.
                let t = (f.z - n * c).unit();
                let m = (1.0 - c * c).max(0.0).sqrt();
                // A side in the plane at the angle w from t has cos w · m = cos.
                if m * size <= cos * size + tol {
                    return Some(Vec::new());
                }
                let w = cos / m;
                let up = n.cross(t) * ((1.0 - w) * (1.0 + w)).sqrt();
                return Some(vec![Curve::Line { o: f.o, d: t * w + up }, Curve::Line { o: f.o, d: t * w - up }]);
            }
            if along(f.z) {
                let v = -h / c;
                return Some(if v > 0.0 {
                    vec![Curve::Circle { f: plane.at(f.o + f.z * v), r: v * sin / cos }]
                } else {
                    Vec::new()
                });
            }
            if (c.abs() - sin) * size <= tol {
                return open(plane, f, *sin, *cos, at, size).map(|c| vec![c]);
            }
            if h * c > 0.0 {
                return Some(Vec::new());
            }
            // The two sides in the plane of the axis and the normal, in which the ellipse's long axis lies.
            let x = (f.z * c.signum() - n * c.abs()).unit();
            let out = (n * c.signum() - f.z * c.abs()).unit();
            let reach = |k: f64| {
                let d = f.z * *cos + out * (k * sin);
                f.o - d * (h / d.dot(n))
            };
            let (p, q) = (reach(1.0), reach(-1.0));
            let a = 0.5 * p.dist(q);
            let o = p.lerp(q, 0.5);
            // At the middle of it the cone is as wide as the point's height allows, less how far that is from the axis.
            let l = f.local(o);
            let wide = l.z * sin / cos;
            let far = l.x.hypot(l.y);
            let b = ((wide - far) * (wide + far)).sqrt();
            vec![Curve::Ellipse { f: Frame { o, x, y: n.cross(x), z: n }, a, b }]
        }
        Surface::Torus { f, major, minor } => {
            if !along(f.z) {
                return None;
            }
            let h = (plane.o - f.o).dot(f.z) + (at - plane.o).dot(f.z) - (at - plane.o).dot(n) * f.z.dot(n);
            if h.abs() >= minor - tol {
                return Some(Vec::new());
            }
            let w = ((minor - h) * (minor + h)).sqrt();
            let ring = |r: f64| Curve::Circle { f: plane.at(f.o + f.z * h), r };
            [major + w, major - w].into_iter().filter(|r| *r > tol).map(ring).collect()
        }
        Surface::Spline(_) => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::v3;

    #[test]
    fn lie_on_both() {
        let f = Frame::toward(v3(0.3, 0.2, 0.1), v3(1.0, 2.0, 2.0), V3::X);
        let all = [
            Surface::Plane(f),
            Surface::Cylinder { f, r: 2.0 },
            Surface::cone(&f, 2.0, 1.0, 4.0),
            Surface::Sphere { f, r: 2.0 },
            Surface::Torus { f, major: 2.0, minor: 1.0 },
        ];
        let mut found = 0;
        for s in &all {
            for n in [f.z, f.z + f.x * 0.2, f.x, f.y + f.x * 0.1, f.z + f.y * 2.0] {
                for o in [f.o, f.o + n * 0.3] {
                    let p = Frame::on(o, n);
                    let Some(curves) = flat(&p, s, f.o, 10.0, 1e-9, 1e-9) else { continue };
                    for c in curves {
                        found += 1;
                        for t in if c.range().is_some() { [0.1, 0.5, 0.9] } else { [0.1, 1.0, 3.0] } {
                            let x = c.point(t);
                            assert!((x - o).dot(p.z).abs() < 1e-13, "{s:?}");
                            assert!(s.gap(x).unwrap().abs() < 1e-13, "{s:?} {c:?} {}", s.gap(x).unwrap());
                        }
                    }
                }
            }
        }
        assert!(found > 30, "{found}");
    }

    #[test]
    fn planes_hold_them() {
        let f = Frame::toward(v3(0.3, 0.2, 0.1), v3(1.0, 2.0, 2.0), V3::X);
        let up = |h: f64| f.at(f.point(0.0, 0.0, h));
        let ball = |f: Frame, r: f64| Surface::Sphere { f, r };
        let tube = |f: Frame, r: f64| Surface::Cylinder { f, r };
        let across = Frame::toward(f.o, f.x, f.y);
        let lean = Frame::toward(f.o, f.z + f.x * 0.5, f.x);
        let cone = |f: &Frame| Surface::cone(f, 0.0, 2.0, 3.0);
        let ring = Surface::Torus { f, major: 2.0, minor: 1.0 };
        let all = [
            (ball(f, 2.0), ball(f.at(v3(1.0, 1.0, 1.0)), 1.5), 1),
            (tube(f, 2.0), tube(f.at(f.point(1.0, 1.0, 5.0)), 1.5), 2),
            (tube(f, 2.0), tube(across, 2.0), 2),
            (tube(f, 1.0), ball(up(1.0), 2.0), 2),
            (cone(&f), cone(&lean), 2),
            (cone(&f), cone(&up(1.0).flipped()), 1),
            (cone(&f), Surface::cone(&up(-1.0), 0.0, 1.0, 3.0), 1),
            (cone(&f), cone(&f.at(f.point(0.5, 0.0, 0.2))), 1),
            (cone(&f), ball(up(1.0), 1.0), 1),
            (cone(&f), tube(f, 1.0), 1),
            (ring.clone(), ball(up(1.0), 2.0), 2),
            (ring.clone(), tube(f, 2.5), 2),
            (ring.clone(), cone(&up(-3.0)), 2),
            (ring.clone(), cone(&up(3.0).flipped()), 2),
            (ring, Surface::Torus { f: up(0.5), major: 2.5, minor: 1.0 }, 2),
        ];
        for (a, b, want) in &all {
            for (a, b) in [(a, b), (b, a)] {
                let mut found = 0;
                let curves = levels(a, b, 10.0, 1e-9).map(|c| vec![c]).unwrap_or_else(|| {
                    let cut = |p: &Frame| flat(p, a, f.o, 10.0, 1e-9, 1e-9).unwrap();
                    planes(a, b, f.o, 10.0, 1e-9).unwrap().iter().map(cut).collect()
                });
                for curves in curves {
                    for c in curves {
                        let r = c.range().unwrap_or(if c.is_line() { [0.0, 1.0] } else { [0.0, 6.0] });
                        let off = |k: f64| b.off(c.point(r[0] + (r[1] - r[0]) * k), None);
                        let most = [0.1, 0.3, 0.6, 0.9].map(off).iter().fold(0.0, |m: f64, &x| m.max(x));
                        // A line may be on the cone's other half.
                        if most < 1e-13 {
                            found += 1;
                        } else {
                            assert!(off(0.5) > 0.01, "{a:?} {b:?} {c:?} {most}");
                        }
                    }
                }
                assert!(found >= *want, "{a:?} {b:?} {found}");
            }
        }
    }
}
