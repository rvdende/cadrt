// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::basis::{basis, breaks, clamped, multiplicity, span, ANY, COMMON, DEGREE};
use crate::{drop, lift, mix, H};
use geom::{Affine, Bounds, V3};

/// A curve's point and its first three derivatives.
pub type Jet = [V3; 4];

#[derive(Clone, Debug)]
pub struct BCurve {
    pub degree: usize,
    pub knots: Vec<f64>,
    pub points: Vec<H>,
}

impl BCurve {
    /// `None` where the numbers make no clamped or unclamped spline: too few knots, knots that fall, a weight that is
    /// not above nought, or a degree too high.
    pub fn new(degree: usize, knots: Vec<f64>, points: Vec<H>) -> Option<BCurve> {
        let rising = knots.windows(2).all(|w| w[0] <= w[1]);
        let sized = degree >= 1 && degree <= DEGREE && points.len() > degree && knots.len() == points.len() + degree + 1;
        if !sized || !rising || !(knots[degree] < knots[points.len()]) {
            return None;
        }
        if points.iter().any(|h| !(h[3] > 0.0) || !h.iter().all(|x| x.is_finite())) {
            return None;
        }
        Some(BCurve { degree, knots, points })
    }

    /// One Bézier arc over [0, 1].
    pub fn bezier(points: Vec<H>) -> BCurve {
        let degree = points.len() - 1;
        BCurve { degree, knots: clamped(&[0.0, 1.0], degree, 0), points }
    }

    pub fn line(a: V3, b: V3) -> BCurve {
        BCurve::bezier(vec![lift(a, 1.0), lift(b, 1.0)])
    }

    pub fn range(&self) -> [f64; 2] {
        [self.knots[self.degree], self.knots[self.points.len()]]
    }

    pub fn breaks(&self) -> Vec<f64> {
        breaks(&self.knots, self.degree)
    }

    /// The homogeneous derivatives up to `order`, at most 3.
    pub fn homogeneous(&self, x: f64, order: usize) -> [H; 4] {
        if self.degree < COMMON { self.sums::<COMMON>(x, order) } else { self.sums::<ANY>(x, order) }
    }

    fn sums<const N: usize>(&self, x: f64, order: usize) -> [H; 4] {
        let s = span(&self.knots, self.degree, x);
        let n = basis::<N>(&self.knots, self.degree, s, x, order);
        let mut out = [[0.0; 4]; 4];
        for k in 0..order + 1 {
            for j in 0..self.degree + 1 {
                let c = &self.points[s - self.degree + j];
                let b = n[k][j];
                for d in 0..4 {
                    out[k][d] += b * c[d];
                }
            }
        }
        out
    }

    pub fn jet(&self, x: f64, order: usize) -> Jet {
        project(&self.homogeneous(x, order), order)
    }

    pub fn point(&self, x: f64) -> V3 {
        drop(self.homogeneous(x, 0)[0])
    }

    pub fn start(&self) -> V3 {
        self.point(self.range()[0])
    }

    pub fn end(&self) -> V3 {
        self.point(self.range()[1])
    }

    /// The box of the control points that bear on `[a, b]`, which holds that stretch, as the weights are positive.
    pub fn bounds(&self, a: f64, b: f64) -> Bounds {
        let first = span(&self.knots, self.degree, a) - self.degree;
        let last = span(&self.knots, self.degree, b);
        self.points[first..last + 1].iter().fold(Bounds::EMPTY, |r, &h| r.with(drop(h)))
    }

    pub fn moved(&self, m: &Affine) -> BCurve {
        let points = self.points.iter().map(|&h| lift(m.point(drop(h)), h[3])).collect();
        BCurve { points, ..self.clone() }
    }

    pub fn reversed(&self) -> BCurve {
        let [a, b] = self.range();
        let mut points = self.points.clone();
        points.reverse();
        let mut knots: Vec<f64> = self.knots.iter().map(|k| a + b - k).collect();
        knots.reverse();
        BCurve { degree: self.degree, knots, points }
    }

    /// The same curve over another range.
    pub fn over(&self, lo: f64, hi: f64) -> BCurve {
        let [a, b] = self.range();
        // Written so that the ends come out exact.
        let to = |k: f64| if k == b { hi } else { lo + (k - a) / (b - a) * (hi - lo) };
        BCurve { knots: self.knots.iter().map(|&k| to(k)).collect(), ..self.clone() }
    }

    /// The same curve with `x` a knot `copies` times (Boehm's algorithm).
    pub fn with_knot(&self, x: f64, copies: usize) -> BCurve {
        let p = self.degree;
        let mut c = self.clone();
        loop {
            let there = multiplicity(&c.knots, x);
            if there >= copies {
                break;
            }
            let s = last_at_most(&c.knots, p, x);
            let mut points = Vec::with_capacity(c.points.len() + 1);
            for i in 0..c.points.len() + 1 {
                points.push(if i + p <= s {
                    c.points[i]
                } else if i + there > s {
                    c.points[i - 1]
                } else {
                    let a = (x - c.knots[i]) / (c.knots[i + p] - c.knots[i]);
                    mix(c.points[i - 1], 1.0 - a, c.points[i], a)
                });
            }
            c.knots.insert(s + 1, x);
            c.points = points;
        }
        c
    }

    /// The stretch from `a` to `b`, clamped.
    pub fn between(&self, a: f64, b: f64) -> BCurve {
        let p = self.degree;
        // The points and knots that bear on the stretch are all that is needed.
        let (i, j) = (span(&self.knots, p, a), span(&self.knots, p, b));
        let near = BCurve { degree: p, knots: self.knots[i - p..j + p + 2].to_vec(), points: self.points[i - p..j + 1].to_vec() };
        let c = near.with_knot(a, p).with_knot(b, p);
        let first = last_at_most(&c.knots, p, a);
        let end = c.knots.iter().position(|&k| k >= b).unwrap_or(c.points.len());
        let mut knots = vec![a; p + 1];
        for &k in &c.knots[first + 1..end] {
            knots.push(k);
        }
        for _ in 0..p + 1 {
            knots.push(b);
        }
        let points = c.points[first - p..end].to_vec();
        BCurve { degree: p, knots, points }
    }

    /// The same curve written with another degree and other knots, whose splines have to include it.
    pub fn written(&self, degree: usize, knots: &[f64]) -> BCurve {
        crate::interpolate(degree, knots, &|x| self.homogeneous(x, 0)[0])
    }

    /// The knots the curve needs in degree `degree`, at least its own: each break keeps its smoothness.
    pub fn knots_in(&self, degree: usize) -> Vec<f64> {
        let up = degree - self.degree;
        let c = self.clamp();
        let last = c.breaks().len() - 1;
        let mut out = Vec::new();
        for (i, b) in c.breaks().into_iter().enumerate() {
            let copies = if i == 0 || i == last { degree + 1 } else { multiplicity(&c.knots, b) + up };
            for _ in 0..copies {
                out.push(b);
            }
        }
        out
    }

    /// The same curve, its ends full knots.
    pub fn clamp(&self) -> BCurve {
        let [a, b] = self.range();
        let full = |x| multiplicity(&self.knots, x) > self.degree;
        if full(a) && full(b) { self.clone() } else { self.between(a, b) }
    }

    /// Whether every weight is the same, so that the curve is a polynomial's.
    pub fn is_polynomial(&self) -> bool {
        self.points.iter().all(|h| h[3] == self.points[0][3])
    }

    /// The parameters where the curve's direction may jump: breaks with at least `degree` knots.
    pub fn kinks(&self) -> Vec<f64> {
        let b = self.breaks();
        let inner = &b[1..b.len() - 1];
        let jumps = |x: f64| {
            let before = self.between(b[0], x).jet(x, 1)[1].unit();
            let after = self.between(x, b[b.len() - 1]).jet(x, 1)[1].unit();
            before.cross(after).norm() > f64::EPSILON.sqrt() || before.dot(after) < 0.0
        };
        inner.iter().copied().filter(|&x| multiplicity(&self.knots, x) >= self.degree && jumps(x)).collect()
    }
}

/// The index of the last knot that is at most `x`, within the curve's range.
fn last_at_most(knots: &[f64], degree: usize, x: f64) -> usize {
    let mut s = degree;
    while s + 1 < knots.len() - degree && knots[s + 1] <= x {
        s += 1;
    }
    while s + 1 < knots.len() && knots[s + 1] <= x {
        s += 1;
    }
    s
}

/// The derivatives of the point from those of its homogeneous form: Leibniz's rule on `w · C`.
pub fn project(h: &[H; 4], order: usize) -> Jet {
    const CHOOSE: [[f64; 4]; 4] = [[1.0, 0.0, 0.0, 0.0], [1.0, 1.0, 0.0, 0.0], [1.0, 2.0, 1.0, 0.0], [1.0, 3.0, 3.0, 1.0]];
    let mut out = [V3::ZERO; 4];
    let w = h[0][3];
    for k in 0..order + 1 {
        let mut v = geom::v3(h[k][0], h[k][1], h[k][2]);
        for i in 1..k + 1 {
            v = v - out[k - i] * (CHOOSE[k][i] * h[i][3]);
        }
        out[k] = v / w;
    }
    out
}
