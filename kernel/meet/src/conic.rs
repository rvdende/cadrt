// SPDX-License-Identifier: MIT OR Apache-2.0
use geom::{Frame, V3};
use shape::{Curve, Surface};

/// The curves in which a plane cuts a surface, where those are lines, circles and ellipses. `None` where they are not,
/// and have to be traced. A plane that only touches the surface has none.
///
/// `at` is a point near which the answer matters, out to `size` from it: two directions that keep within `tol` of each
/// other over that length are one.
pub fn flat(plane: &Frame, s: &Surface, at: V3, size: f64, tol: f64) -> Option<Vec<Curve>> {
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
            if h.abs() >= r - tol {
                return Some(Vec::new());
            }
            vec![Curve::Circle { f: plane.at(f.o - n * h), r: ((r - h) * (r + h)).sqrt() }]
        }
        Surface::Cylinder { f, r } => {
            if square(f.z) {
                let z = (f.z - n * f.z.dot(n)).unit();
                let o = f.o + f.z * (at - f.o).dot(f.z);
                let h = height(o);
                if h.abs() >= r - tol {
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
                return None;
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
                    let Some(curves) = flat(&p, s, f.o, 10.0, 1e-9) else { continue };
                    for c in curves {
                        found += 1;
                        for t in [0.1, 1.0, 3.0] {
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
}
