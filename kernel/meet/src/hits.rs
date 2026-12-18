// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::{Field, Search};
use geom::Bounds;
use numeric::cheb::{self, Contact};
use shape::Curve;

/// Where a stretch of a curve meets a field's thing.
#[derive(Clone, Debug, Default)]
pub struct Hits {
    /// The parameters of the points where it crosses or touches, or where it joins or leaves.
    pub at: Vec<f64>,
    /// The stretches that lie in the thing.
    pub along: Vec<[f64; 2]>,
}

/// The meetings within `within`. Points closer than the model's tolerance are one.
///
/// A curve's pieces between its knots and a surface are analytic, so where one stays in the other for any length it does
/// so for the whole piece. A contact that is shorter is a point, however long the two take to part to the tolerance.
pub fn hits(c: &Curve, range: [f64; 2], to: &Field, within: &Bounds, s: &Search) -> Hits {
    let within = within.grow(s.tol.merge);
    let mut breaks = vec![range[0]];
    if let Curve::Spline(b) = c {
        for k in b.breaks() {
            if k > range[0] && k < range[1] {
                breaks.push(k);
            }
        }
    }
    breaks.push(range[1]);
    let skip = |a: f64, b: f64| {
        let part = c.bounds(a, b);
        if !part.meets(&within) {
            return true;
        }
        let m = part.middle();
        to.off(m) > 0.5 * part.diagonal() + s.tol.merge
    };
    let pieces = cheb::pieces(&s.rule, &breaks, s.tol.fit, &skip, &|t| to.gap(c.point(t)));
    let mut out = Hits::default();
    for k in cheb::contacts(&pieces, s.tol.merge) {
        // An end whose far side was not looked at, for being out of reach, is as good as a break.
        let lo = if k.signs[0] == 0.0 { Some(k.range[0]) } else { breaks.iter().copied().find(|&x| x >= k.range[0]) };
        let hi = if k.signs[1] == 0.0 {
            Some(k.range[1])
        } else {
            breaks.iter().rev().copied().find(|&x| x <= k.range[1])
        };
        match (lo, hi) {
            (Some(a), Some(b)) if a < b && c.length(a, b) > 2.0 * s.tol.merge => {
                out.along.push([a, b]);
                if k.signs[0] != 0.0 {
                    out.at.push(a);
                }
                if k.signs[1] != 0.0 {
                    out.at.push(b);
                }
            }
            _ => out.at.push(settle(c, to, &k)),
        }
    }
    out
}

/// The place of a short contact, found from the distance itself: the polynomials only told it from others. It is where
/// the distance changes its sign, or where its slope does.
fn settle(c: &Curve, to: &Field, k: &Contact) -> f64 {
    let gap = |t: f64| to.gap(c.point(t));
    let slope = |t: f64| to.slope(c.point(t), c.jet(t, 1)[1]);
    let [lo, hi] = k.range;
    for f in [&gap as &dyn Fn(f64) -> f64, &slope] {
        if f(lo) * f(hi) < 0.0 {
            return numeric::roots::between(f, lo, hi);
        }
    }
    k.at
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::{v3, Frame, V3};
    use numeric::Tol;
    use shape::{Surface, TURN};

    #[test]
    fn lines_and_rings() {
        let s = Search::new(Tol::of(10.0, 10.0));
        let all = Bounds::of(&[v3(-9.0, -9.0, -9.0), v3(9.0, 9.0, 9.0)]);
        let torus = Surface::Torus { f: Frame::WORLD, major: 3.0, minor: 1.0 };
        let (l, r) = Curve::segment(v3(-5.0, 0.0, 0.0), v3(5.0, 0.0, 0.0));
        let spline = Surface::spline(torus.to_spline([0.0, TURN], [0.0, TURN]));
        for t in [&torus, &spline] {
            let h = hits(&l, r, &Field::of(t), &all, &s);
            assert_eq!(h.at.len(), 4, "{h:?}");
            for (t, x) in h.at.iter().zip([1.0, 3.0, 7.0, 9.0]) {
                assert!((t - x).abs() < 1e-12, "{h:?}");
            }
            // Touching the top, and lying in it.
            let (l, r) = Curve::segment(v3(-5.0, 3.0, 1.0), v3(5.0, 3.0, 1.0));
            let h = hits(&l, r, &Field::of(t), &all, &s);
            // The distance there grows as the fourth power, its slope as the third: the place is good to a third of the digits.
            assert!(h.at.len() == 1 && (h.at[0] - 5.0).abs() < 1e-4 && h.along.is_empty(), "{h:?}");
            let top = Curve::Circle { f: Frame::WORLD.at(V3::Z), r: 3.0 };
            let h = hits(&top, [1.0, 2.0], &Field::of(t), &all, &s);
            assert!(h.at.is_empty() && h.along == [[1.0, 2.0]], "{h:?}");
            let wall = Field::Wall { curve: &top, range: [0.0, TURN], on: t };
            let (l, r) = Curve::segment(v3(0.0, 0.0, 1.0), v3(5.0, 0.0, 1.0));
            assert!((hits(&l, r, &wall, &all, &s).at[0] - 3.0).abs() < 1e-12);
        }
    }
}
