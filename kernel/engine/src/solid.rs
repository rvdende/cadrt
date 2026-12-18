// SPDX-License-Identifier: MIT OR Apache-2.0
use brep::{Body, Region, Side};
use geom::{Bounds, V3};
use meet::{hits, Field, Search};
use numeric::Tol;
use shape::Curve;

/// A body made ready to be asked about points.
pub struct Solid {
    pub regions: Vec<Region>,
    pub boxes: Vec<Bounds>,
    pub bounds: Bounds,
    /// A point inside each face.
    inner: Vec<V3>,
    search: Search,
}

/// Where a point is to a solid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    In,
    Out,
    /// On this face, or an edge of it.
    On(usize),
}

impl Solid {
    /// With the tolerance of the model that the questions come from.
    pub fn new(b: &Body, tol: Tol) -> Solid {
        let regions: Vec<Region> = (0..b.faces().len()).map(|i| b.region(i)).collect();
        let boxes: Vec<Bounds> = regions.iter().map(|r| r.bounds().grow(tol.merge)).collect();
        let bounds = boxes.iter().fold(Bounds::EMPTY, |a, b| a.join(b));
        let inner = regions.iter().map(|r| r.surface.point(r.inner())).collect();
        Solid { regions, boxes, bounds, inner, search: Search::new(tol) }
    }

    /// The outward normal at a point of a face.
    pub fn normal(&self, face: usize, p: V3) -> V3 {
        let r = &self.regions[face];
        let n = r.surface.normal(r.surface.invert(p, None));
        if r.flip { -n } else { n }
    }

    /// The faces that a point is on.
    pub fn touching(&self, p: V3) -> Vec<usize> {
        let merge = self.search.tol.merge;
        (0..self.regions.len())
            .filter(|&i| {
                let r = &self.regions[i];
                self.boxes[i].has(p)
                    && r.surface.off(p, None) <= merge
                    && (r.has(p) == Side::In || r.nearest_edge(p).is_some_and(|e| e.0 <= merge))
            })
            .collect()
    }

    pub fn place(&self, p: V3) -> Place {
        if !self.bounds.has(p) {
            return Place::Out;
        }
        match self.touching(p).first() {
            Some(&i) => Place::On(i),
            None => if self.holds(p) { Place::In } else { Place::Out },
        }
    }

    /// Whether a point that is on no face is inside.
    ///
    /// We go from it toward the inside of a face. The first face met on the way tells: we are inside if we leave through
    /// it. Where it is met at an edge or at a slant too slight to judge, another face is tried.
    pub fn holds(&self, p: V3) -> bool {
        if !self.bounds.has(p) {
            return false;
        }
        for &q in &self.inner {
            if let Some(inside) = self.look(p, q) {
                return inside;
            }
        }
        // No way to the middle of a face is clear of every edge. The ways to the corners of the faces' boxes are others.
        for b in &self.boxes {
            for q in b.corners() {
                if let Some(inside) = self.look(p, q) {
                    return inside;
                }
            }
        }
        false
    }

    /// What the first face between `p` and `q`, and on to the edge of the solid's box, says of `p`.
    fn look(&self, p: V3, q: V3) -> Option<bool> {
        let merge = self.search.tol.merge;
        let d = (q - p).unit();
        if !d.is_finite() {
            return None;
        }
        let far = self.bounds.diagonal();
        let line = Curve::Line { o: p, d };
        let inv = geom::v3(1.0 / d.x, 1.0 / d.y, 1.0 / d.z);
        let mut first: Option<(f64, Option<bool>)> = None;
        for (i, r) in self.regions.iter().enumerate() {
            if !self.boxes[i].hit(p, inv) {
                continue;
            }
            let h = hits(&line, [0.0, far], &Field::of(&r.surface), &self.boxes[i], &self.search);
            if !h.along.is_empty() {
                return None;
            }
            for t in h.at {
                if first.is_some_and(|f| f.0 < t) {
                    continue;
                }
                let x = line.point(t);
                let edge = r.nearest_edge(x).is_some_and(|e| e.0 <= merge);
                if !edge && r.has(x) != Side::In {
                    continue;
                }
                let slope = self.normal(i, x).dot(d);
                let clear = !edge && slope.abs() * far > merge;
                first = Some((t, if clear { Some(slope > 0.0) } else { None }));
            }
        }
        match first {
            Some((_, says)) => says,
            None => Some(false),
        }
    }

    /// Whether the solid is in front of a surface at `p`, whose normal there is `n`, and whether it is behind it.
    pub fn sides(&self, p: V3, n: V3) -> [bool; 2] {
        let mut out = [false, false];
        let on = self.touching(p);
        if on.is_empty() {
            let inside = self.holds(p);
            return [inside, inside];
        }
        for i in on {
            // Behind a face there is the solid.
            let along = self.normal(i, p).dot(n) > 0.0;
            out[if along { 1 } else { 0 }] = true;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::{v3, Frame};

    #[test]
    fn places() {
        let f = Frame::toward(v3(1.0, 2.0, 3.0), v3(1.0, 2.0, 2.0), V3::X);
        let tol = Tol::of(10.0, 10.0);
        let t = Solid::new(&make::torus(&f, 3.0, 1.0).unwrap(), tol);
        let c = Solid::new(&make::cone(&f, 3.0, 0.0, 4.0).unwrap(), tol);
        let mut seen = [0, 0];
        for i in 0..1000 {
            let g = |k: f64| ((i as f64 * k).fract() - 0.5) * 9.0;
            let p = v3(g(0.754_877_666), g(0.569_840_291), g(0.437_016_024));
            let x = f.point(p.x, p.y, p.z);
            let r = p.x.hypot(p.y);
            let want = [(r - 3.0).hypot(p.z) < 1.0, p.z > 0.0 && r < 3.0 * (1.0 - p.z / 4.0)];
            for (k, s) in [&t, &c].iter().enumerate() {
                assert_eq!(s.place(x) == Place::In, want[k], "{k} {p:?}");
                seen[k] += want[k] as usize;
            }
        }
        assert!(seen[0] > 20 && seen[1] > 20);
        assert!(matches!(t.place(f.point(4.0, 0.0, 0.0)), Place::On(_)));
    }
}
