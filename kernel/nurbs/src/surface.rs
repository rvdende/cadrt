// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::basis::{basis, breaks, span, ANY, COMMON, DEGREE};
use crate::{drop, lift, BCurve, H};
use geom::{Affine, Bounds, V3};

/// A surface's point and its derivatives up to the second.
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub p: V3,
    pub u: V3,
    pub v: V3,
    pub uu: V3,
    pub uv: V3,
    pub vv: V3,
}

#[derive(Clone, Debug)]
pub struct BSurface {
    pub degree: [usize; 2],
    pub knots: [Vec<f64>; 2],
    /// The number of control points each way.
    pub size: [usize; 2],
    /// The point `(i, j)` is at `i * size[1] + j`.
    pub points: Vec<H>,
}

impl BSurface {
    pub fn new(degree: [usize; 2], knots: [Vec<f64>; 2], points: Vec<H>) -> Option<BSurface> {
        let mut size = [0, 0];
        for k in 0..2 {
            let (p, t) = (degree[k], &knots[k]);
            if p < 1 || p > DEGREE || t.len() < 2 * p + 2 || !t.windows(2).all(|w| w[0] <= w[1]) {
                return None;
            }
            size[k] = t.len() - p - 1;
            if !(t[p] < t[size[k]]) {
                return None;
            }
        }
        let sound = points.iter().all(|h| h[3] > 0.0 && h.iter().all(|x| x.is_finite()));
        if points.len() != size[0] * size[1] || !sound {
            return None;
        }
        Some(BSurface { degree, knots, size, points })
    }

    pub fn range(&self, way: usize) -> [f64; 2] {
        [self.knots[way][self.degree[way]], self.knots[way][self.size[way]]]
    }

    pub fn breaks(&self, way: usize) -> Vec<f64> {
        breaks(&self.knots[way], self.degree[way])
    }

    pub fn patch(&self, u: f64, v: f64, order: usize) -> Patch {
        let common = self.degree[0].max(self.degree[1]) < COMMON;
        if common { self.sums::<COMMON>(u, v, order) } else { self.sums::<ANY>(u, v, order) }
    }

    fn sums<const N: usize>(&self, u: f64, v: f64, order: usize) -> Patch {
        let [p, q] = self.degree;
        let su = span(&self.knots[0], p, u);
        let sv = span(&self.knots[1], q, v);
        let nu = basis::<N>(&self.knots[0], p, su, u, order);
        let nv = basis::<N>(&self.knots[1], q, sv, v, order);
        // h[k][l]: k derivatives by u and l by v.
        let mut h = [[[0.0f64; 4]; 3]; 3];
        for i in 0..p + 1 {
            let mut rows = [[0.0f64; 4]; 3];
            let at = (su - p + i) * self.size[1] + sv - q;
            for j in 0..q + 1 {
                let c = &self.points[at + j];
                for l in 0..order + 1 {
                    let b = nv[l][j];
                    for d in 0..4 {
                        rows[l][d] += b * c[d];
                    }
                }
            }
            for k in 0..order + 1 {
                for l in 0..order + 1 - k {
                    for d in 0..4 {
                        h[k][l][d] += nu[k][i] * rows[l][d];
                    }
                }
            }
        }
        let w = h[0][0][3];
        let part = |h: H| geom::v3(h[0], h[1], h[2]);
        let s = part(h[0][0]) / w;
        let su = (part(h[1][0]) - s * h[1][0][3]) / w;
        let sv = (part(h[0][1]) - s * h[0][1][3]) / w;
        let suu = (part(h[2][0]) - su * (2.0 * h[1][0][3]) - s * h[2][0][3]) / w;
        let svv = (part(h[0][2]) - sv * (2.0 * h[0][1][3]) - s * h[0][2][3]) / w;
        let suv = (part(h[1][1]) - sv * h[1][0][3] - su * h[0][1][3] - s * h[1][1][3]) / w;
        Patch { p: s, u: su, v: sv, uu: suu, uv: suv, vv: svv }
    }

    pub fn point(&self, u: f64, v: f64) -> V3 {
        self.patch(u, v, 0).p
    }

    /// The control points that bear on a rectangle of parameters, as ranges of their indices.
    fn bearing(&self, u: [f64; 2], v: [f64; 2]) -> [[usize; 2]; 2] {
        let of = |k: usize, r: [f64; 2]| {
            let p = self.degree[k];
            [span(&self.knots[k], p, r[0]) - p, span(&self.knots[k], p, r[1]) + 1]
        };
        [of(0, u), of(1, v)]
    }

    pub fn bounds(&self, u: [f64; 2], v: [f64; 2]) -> Bounds {
        let [[a, b], [c, d]] = self.bearing(u, v);
        let mut out = Bounds::EMPTY;
        for i in a..b {
            for j in c..d {
                out = out.with(drop(self.points[i * self.size[1] + j]));
            }
        }
        out
    }

    pub fn moved(&self, m: &Affine) -> BSurface {
        let points = self.points.iter().map(|&h| lift(m.point(drop(h)), h[3])).collect();
        BSurface { points, ..self.clone() }
    }

    /// The surface with its two parameters exchanged.
    pub fn swapped(&self) -> BSurface {
        let [n, m] = self.size;
        let mut points = Vec::with_capacity(n * m);
        for j in 0..m {
            for i in 0..n {
                points.push(self.points[i * m + j]);
            }
        }
        BSurface {
            degree: [self.degree[1], self.degree[0]],
            knots: [self.knots[1].clone(), self.knots[0].clone()],
            size: [m, n],
            points,
        }
    }

    /// Applies an operation on curves to every line of control points that runs along `way`.
    pub fn each(&self, way: usize, f: &dyn Fn(BCurve) -> BCurve) -> BSurface {
        if way == 1 {
            let m = self.size[1];
            let mut points = Vec::new();
            let mut last = None;
            for i in 0..self.size[0] {
                let row = self.points[i * m..(i + 1) * m].to_vec();
                let c = f(BCurve { degree: self.degree[1], knots: self.knots[1].clone(), points: row });
                for &p in &c.points {
                    points.push(p);
                }
                last = Some(c);
            }
            match last {
                Some(c) => BSurface {
                    degree: [self.degree[0], c.degree],
                    size: [self.size[0], c.points.len()],
                    knots: [self.knots[0].clone(), c.knots],
                    points,
                },
                None => self.clone(),
            }
        } else {
            self.swapped().each(1, f).swapped()
        }
    }

    pub fn between(&self, u: [f64; 2], v: [f64; 2]) -> BSurface {
        self.each(0, &|c| c.between(u[0], u[1])).each(1, &|c| c.between(v[0], v[1]))
    }

    /// The curve where one parameter keeps its value: `way` is the one that runs.
    pub fn iso(&self, way: usize, x: f64) -> BCurve {
        let other = 1 - way;
        let s = span(&self.knots[other], self.degree[other], x);
        let n = basis::<ANY>(&self.knots[other], self.degree[other], s, x, 0);
        let mut points = Vec::with_capacity(self.size[way]);
        for i in 0..self.size[way] {
            let mut h = [0.0; 4];
            for j in 0..self.degree[other] + 1 {
                let k = s - self.degree[other] + j;
                let c = if way == 0 { &self.points[i * self.size[1] + k] } else { &self.points[k * self.size[1] + i] };
                for d in 0..4 {
                    h[d] += n[0][j] * c[d];
                }
            }
            points.push(h);
        }
        BCurve { degree: self.degree[way], knots: self.knots[way].clone(), points }
    }

    /// Whether the surface comes back on itself this way with no crease, to within `tol` of its size.
    pub fn wraps(&self, way: usize, tol: f64) -> bool {
        let [a, b] = self.range(way);
        let (first, last) = (self.iso(1 - way, a), self.iso(1 - way, b));
        if !first.points.iter().zip(&last.points).all(|(&p, &q)| drop(p).dist(drop(q)) <= tol) {
            return false;
        }
        let [c, d] = self.range(1 - way);
        // The tangent across the join, at as many places as it has coefficients.
        let n = self.size[1 - way];
        (0..n).all(|i| {
            let t = c + (d - c) * (i as f64 + 0.5) / n as f64;
            let at = |x: f64| if way == 0 { self.patch(x, t, 1).u } else { self.patch(t, x, 1).v };
            let (p, q) = (at(a), at(b));
            let long = p.norm().max(q.norm()) * (b - a);
            long <= tol || p.unit().cross(q.unit()).norm() * long <= tol && p.dot(q) > 0.0
        })
    }
}
