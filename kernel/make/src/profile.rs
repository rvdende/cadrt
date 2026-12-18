// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::{invalid, Made};
use brep::{Path, Region, Side};
use geom::{v2, Affine, Bounds, Frame, V2, V3};
use nurbs::BCurve;
use shape::{Curve, Surface, TURN};

/// A flat region in a frame's xy plane: to the left of each of its loops, seen from where z points.
#[derive(Clone, Debug)]
pub struct Wire {
    pub frame: Frame,
    pub loops: Vec<Vec<Path>>,
    /// For each loop, the outer loop of the piece that it bounds: itself, or the loop in which it is a hole.
    pub outer: Vec<usize>,
}

// Profiles are drawn in the plane z = 0 of the world, with its x and y, and then put on a frame.

pub fn line(a: V2, b: V2) -> Path {
    let (curve, range) = Curve::segment(a.flat(), b.flat());
    Path { curve, range, along: true }
}

/// The arc about `c` from the angle `start` on through `sweep`, which is below nought for a clockwise one.
pub fn arc(c: V2, r: f64, start: f64, sweep: f64) -> Path {
    round(Curve::Circle { f: Frame::WORLD.at(c.flat()), r }, start, sweep)
}

/// An arc of the ellipse about `c` that reaches `a` along x and `b` along y, its angles those of the circle that it is
/// stretched from.
pub fn elliptic(c: V2, a: f64, b: f64, start: f64, sweep: f64) -> Path {
    round(Curve::Ellipse { f: Frame::WORLD.at(c.flat()), a, b }, start, sweep)
}

fn round(curve: Curve, start: f64, sweep: f64) -> Path {
    let range = if sweep >= 0.0 { [start, start + sweep] } else { [start + sweep, start] };
    Path { curve, range, along: sweep >= 0.0 }
}

pub fn circle(c: V2, r: f64) -> Vec<Path> {
    vec![arc(c, r, 0.0, TURN)]
}

pub fn polygon(corners: &[V2]) -> Vec<Path> {
    (0..corners.len()).map(|i| line(corners[i], corners[(i + 1) % corners.len()])).collect()
}

pub fn rectangle(a: V2, b: V2) -> Vec<Path> {
    polygon(&[a, v2(b.x, a.y), b, v2(a.x, b.y)])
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
    /// What closed loops enclose on a frame's plane: the points with an odd number of them around. The loops may run
    /// either way.
    pub fn on(frame: &Frame, loops: Vec<Vec<Path>>) -> Made<Wire> {
        let n = loops.len();
        let mut w = Wire { frame: Frame::WORLD, loops, outer: (0..n).collect() };
        w.check()?;
        for l in &mut w.loops {
            if area(std::slice::from_ref(l), V3::Z) < 0.0 {
                *l = back(l);
            }
        }
        let alone: Vec<Region> =
            w.loops.iter().map(|l| Region::new(&Surface::Plane(Frame::WORLD), false, vec![l.clone()])).collect();
        let sizes: Vec<f64> = w.loops.iter().map(|l| area(std::slice::from_ref(l), V3::Z)).collect();
        let points: Vec<V3> = alone.iter().map(|r| r.surface.point(r.inner())).collect();
        let holds = |i: usize, j: usize| sizes[i] > sizes[j] && alone[i].has(points[j]) == Side::In;
        let around: Vec<Vec<usize>> = (0..n).map(|j| (0..n).filter(|&i| holds(i, j)).collect()).collect();
        for j in 0..n {
            if around[j].len() % 2 == 1 {
                w.loops[j] = back(&w.loops[j]);
                // The innermost of the loops around it is in all the others.
                w.outer[j] = around[j].iter().copied().max_by_key(|&i| around[i].len()).unwrap_or(j);
            }
        }
        Ok(w.moved(&Affine::onto(frame)))
    }

    fn check(&self) -> Made<()> {
        let w = self;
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
        Ok(())
    }

    pub fn bounds(&self) -> Bounds {
        self.loops.iter().flatten().fold(Bounds::EMPTY, |b, p| b.join(&p.bounds()))
    }

    pub fn tol(&self) -> numeric::Tol {
        let b = self.bounds();
        numeric::Tol::of(b.diagonal(), b.reach())
    }

    /// The same region seen from behind.
    pub fn turned(&self) -> Wire {
        Wire { frame: self.frame.flipped(), ..self.reversed() }
    }

    /// The same loops run the other way.
    pub fn reversed(&self) -> Wire {
        Wire { loops: self.loops.iter().map(|l| back(l)).collect(), ..self.clone() }
    }

    pub fn moved(&self, m: &Affine) -> Wire {
        let path = |p: &Path| {
            let (curve, [k, s]) = p.curve.moved(m);
            Path { curve, range: p.range.map(|t| t * k + s), along: p.along }
        };
        let loops = self.loops.iter().map(|l| l.iter().map(path).collect()).collect();
        Wire { frame: m.frame(&self.frame), loops, outer: self.outer.clone() }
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
        Wire { loops: self.loops.iter().map(|l| l.iter().flat_map(cut).collect()).collect(), ..self.clone() }
    }

}

/// The same loop run the other way.
fn back(l: &[Path]) -> Vec<Path> {
    l.iter().rev().map(|p| Path { along: !p.along, ..p.clone() }).collect()
}

/// The area that flat loops go round leftward, seen from where `n` points: Green's theorem.
pub fn area(loops: &[Vec<Path>], n: V3) -> f64 {
    // Taken about the middle, the terms are no larger than the region's size times how far out its points are.
    let b = loops.iter().flatten().fold(Bounds::EMPTY, |b, p| b.join(&p.bounds()));
    let o = b.middle();
    let size = b.diagonal() * (b.diagonal() + b.reach());
    let rule = numeric::quad::gauss(8);
    let mut sum = 0.0;
    for p in loops.iter().flatten() {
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
