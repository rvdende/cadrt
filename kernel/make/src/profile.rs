// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::{invalid, Made};
use brep::Path;
use geom::{Frame, V2, V3};
use nurbs::BCurve;
use shape::{Curve, TURN};

/// A flat region in a frame's xy plane: to the left of each of its loops, seen from where z points.
#[derive(Clone, Debug)]
pub struct Wire {
    pub frame: Frame,
    pub loops: Vec<Vec<Path>>,
}

/// The straight line between two points of the frame's plane.
pub fn line(f: &Frame, a: V2, b: V2) -> Path {
    let (curve, range) = Curve::segment(f.point(a.x, a.y, 0.0), f.point(b.x, b.y, 0.0));
    Path { curve, range, along: true }
}

/// The arc about `c` from the angle `start` on through `sweep`, which is below nought for a clockwise one.
pub fn arc(f: &Frame, c: V2, r: f64, start: f64, sweep: f64) -> Path {
    let curve = Curve::Circle { f: f.at(f.point(c.x, c.y, 0.0)), r };
    if sweep >= 0.0 {
        Path { curve, range: [start, start + sweep], along: true }
    } else {
        Path { curve, range: [start + sweep, start], along: false }
    }
}

pub fn circle(f: &Frame, c: V2, r: f64) -> Vec<Path> {
    vec![arc(f, c, r, 0.0, TURN)]
}

pub fn polygon(f: &Frame, corners: &[V2]) -> Vec<Path> {
    (0..corners.len()).map(|i| line(f, corners[i], corners[(i + 1) % corners.len()])).collect()
}

/// A spline, cut where its direction jumps, so that each piece is smooth.
pub fn spline(c: &BCurve) -> Vec<Path> {
    let [a, b] = c.range();
    let mut ends = vec![a];
    for k in c.kinks() {
        ends.push(k);
    }
    ends.push(b);
    ends.windows(2).map(|w| Path { curve: Curve::spline(c.between(w[0], w[1])), range: [w[0], w[1]], along: true }).collect()
}

impl Wire {
    /// `None` for a loop that does not close.
    pub fn new(frame: &Frame, loops: Vec<Vec<Path>>) -> Made<Wire> {
        let w = Wire { frame: *frame, loops };
        let tol = w.tol().merge;
        for l in &w.loops {
            if l.is_empty() {
                return invalid("a loop of the profile is empty");
            }
            for (i, p) in l.iter().enumerate() {
                let next = &l[(i + 1) % l.len()];
                if p.to().dist(next.from()) > tol {
                    return invalid("a loop of the profile does not close");
                }
                if !(p.range[0] < p.range[1]) {
                    return invalid("a segment of the profile has no length");
                }
            }
        }
        Ok(w)
    }

    pub fn bounds(&self) -> geom::Bounds {
        self.loops.iter().flatten().fold(geom::Bounds::EMPTY, |b, p| b.join(&p.bounds()))
    }

    pub fn tol(&self) -> numeric::Tol {
        let b = self.bounds();
        numeric::Tol::of(b.diagonal(), b.reach())
    }

    /// The same loops run the other way.
    pub fn reversed(&self) -> Wire {
        let back = |l: &Vec<Path>| l.iter().rev().map(|p| Path { along: !p.along, ..p.clone() }).collect();
        Wire { frame: self.frame, loops: self.loops.iter().map(back).collect() }
    }

    pub fn moved(&self, m: &geom::Affine) -> Wire {
        let path = |p: &Path| {
            let (curve, [k, s]) = p.curve.moved(m);
            Path { curve, range: p.range.map(|t| t * k + s), along: p.along }
        };
        Wire { frame: m.frame(&self.frame), loops: self.loops.iter().map(|l| l.iter().map(path).collect()).collect() }
    }

    /// The region's area, below nought where the loops run clockwise: Green's theorem.
    pub fn area(&self) -> f64 {
        // Taken about the middle, the terms are no larger than the region's size times how far out its points are.
        let b = self.bounds();
        let o = b.middle();
        let size = b.diagonal() * (b.diagonal() + b.reach());
        let n = self.frame.z;
        let rule = numeric::quad::gauss(8);
        let mut sum = 0.0;
        for p in self.loops.iter().flatten() {
            let f = |t: f64| {
                let j = p.curve.jet(t, 1);
                0.5 * (j[0] - o).cross(j[1]).dot(n)
            };
            let mut breaks = vec![p.range[0]];
            if let Curve::Spline(c) = &p.curve {
                for k in c.breaks() {
                    if k > p.range[0] && k < p.range[1] {
                        breaks.push(k);
                    }
                }
            }
            breaks.push(p.range[1]);
            let part: f64 = breaks.windows(2).map(|w| shape::integral(&rule, w[0], w[1], size, &f)).sum();
            sum += if p.along { part } else { -part };
        }
        sum
    }

    /// Every path that closes on itself cut in two, for sweeps whose sides would otherwise close both ways.
    pub fn halved(&self) -> Wire {
        let cut = |p: &Path| -> Vec<Path> {
            let whole = p.curve.period().is_some_and(|t| p.range[1] - p.range[0] >= t * (1.0 - f64::EPSILON * 8.0));
            if !whole && p.from() != p.to() {
                return vec![p.clone()];
            }
            let mid = 0.5 * (p.range[0] + p.range[1]);
            let (a, b) = (Path { range: [p.range[0], mid], ..p.clone() }, Path { range: [mid, p.range[1]], ..p.clone() });
            if p.along { vec![a, b] } else { vec![b, a] }
        };
        Wire { frame: self.frame, loops: self.loops.iter().map(|l| l.iter().flat_map(cut).collect()).collect() }
    }

    pub fn points(&self) -> Vec<V3> {
        self.loops.iter().flatten().map(|p| p.from()).collect()
    }
}
