// SPDX-License-Identifier: MIT OR Apache-2.0
use geom::{V2, V3};
use shape::{Curve, Surface};
use std::cell::Cell;

/// What a curve or a patch may cross: a function of space, nought on the thing, and near it the signed distance.
pub enum Field<'a> {
    /// A surface. The last foot found is kept as a guess for the next, which is near it.
    Surface(&'a Surface, Cell<Option<V2>>),
    /// A curve on a surface, as the wall that stands on it square to the surface.
    Wall { curve: &'a Curve, range: [f64; 2], on: &'a Surface },
}

impl Field<'_> {
    pub fn of(s: &Surface) -> Field<'_> {
        Field::Surface(s, Cell::new(None))
    }

    /// The signed distance, with the foot's parameters and the normal there. Beyond its edges a spline runs on by its own
    /// polynomials. `None` where that fails.
    pub fn foot(&self, p: V3) -> Option<(f64, V2, V3)> {
        match self {
            Field::Surface(s @ Surface::Spline(sheet), guess) => {
                let height = |q: V2| {
                    let n = s.normal(q);
                    ((p - s.point(q)).dot(n), q, n)
                };
                let again = || {
                    let (q, gap) = sheet.nearest(p);
                    // At a pole there is nothing for Newton's method to solve.
                    sheet.beyond(p, q).or(if gap <= sheet.close() { Some(q) } else { None })
                };
                let q = guess.get().and_then(|q| sheet.beyond(p, q)).or_else(again)?;
                let mut out = height(q);
                // Newton's method keeps to one sheet of the surface. Where another comes nearer, that one counts.
                let (other, d) = sheet.nearer(p, (q, out.0.abs()));
                if out.0.abs() - d > sheet.close() {
                    out = height(sheet.beyond(p, other)?);
                }
                guess.set(Some(out.1));
                Some(out)
            }
            Field::Surface(s, _) => {
                let q = s.invert(p, None);
                Some((s.gap(p)?, q, s.normal(q)))
            }
            Field::Wall { curve, range, on } => {
                let t = curve.nearest(p, range[0], range[1]);
                let x = curve.point(t);
                let q = on.invert(x, None);
                let n = on.normal(q).cross(curve.tangent(t));
                Some(((p - x).dot(n), q, n))
            }
        }
    }

    /// The signed distance, not a number where there is no foot.
    pub fn gap(&self, p: V3) -> f64 {
        if let Field::Surface(s, _) = self {
            if let Some(d) = s.gap(p) {
                return d;
            }
        }
        self.foot(p).map_or(f64::NAN, |f| f.0)
    }

    /// The rate at which the distance grows along `d`.
    pub fn slope(&self, p: V3, d: V3) -> f64 {
        self.foot(p).map_or(f64::NAN, |f| f.2.dot(d))
    }

    /// The distance to the thing itself, or a lower bound of it. The next guess is found afresh.
    pub fn off(&self, p: V3) -> f64 {
        match self {
            Field::Surface(Surface::Spline(sheet), guess) => {
                let (q, d) = sheet.nearest(p);
                guess.set(Some(q));
                d
            }
            Field::Surface(s, _) => s.off(p, None),
            Field::Wall { curve, range, .. } => curve.point(curve.nearest(p, range[0], range[1])).dist(p),
        }
    }
}
