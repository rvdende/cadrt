// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::Made;
use brep::{Body, Parts, Path, Use};
use geom::V3;
use shape::{Curve, Surface};

/// What a flat region sweeps as it moves to another place: the region's two images and a side for each of its paths.
///
/// The loops run with the region to the left, seen from where it is going.
pub struct Tube {
    pub first: Vec<Vec<Path>>,
    /// Where each path ends up. `None` where the region comes back to its start.
    pub last: Option<Vec<Vec<Path>>>,
    /// What each path's first point runs along, from the first image to the last. `None` for a point that stays.
    pub rails: Vec<Vec<Option<(Curve, [f64; 2])>>>,
    /// What each path sweeps. `None` for a path that stays in itself, as one on the axis of a turn.
    pub sides: Vec<Vec<Option<Surface>>>,
    /// The surfaces of the two images.
    pub caps: [Surface; 2],
    /// For each loop, the outer loop of the piece that it bounds.
    pub outer: Vec<usize>,
}

impl Tube {
    pub fn body(self) -> Made<Body> {
        let mut b = Parts::new();
        let round = self.last.is_none();
        let mut cap: [Vec<Vec<Vec<Use>>>; 2] = [vec![Vec::new(); self.first.len()], vec![Vec::new(); self.first.len()]];
        for (i, l) in self.first.iter().enumerate() {
            let n = l.len();
            let low: Vec<usize> = l.iter().map(|p| b.vertex(p.from())).collect();
            let high: Vec<usize> = match &self.last {
                None => low.clone(),
                Some(last) => {
                    let place = |j: usize| if self.rails[i][j].is_none() { None } else { Some(last[i][j].from()) };
                    (0..n).map(|j| place(j).map_or(low[j], |p| b.vertex(p))).collect()
                }
            };
            // A path that closes by itself into a smooth ring needs no rail.
            let ring = n == 1 && self.sides[i][0].as_ref().is_some_and(|s| s.periods().iter().any(|p| p.is_some()));
            let rails: Vec<Option<usize>> = (0..n)
                .map(|j| match &self.rails[i][j] {
                    Some((c, r)) if !(ring && !round) => Some(b.edge(c.clone(), *r, [low[j], high[j]])),
                    _ => None,
                })
                .collect();
            let mut bottoms = Vec::new();
            let mut tops = Vec::new();
            for (j, p) in l.iter().enumerate() {
                let k = (j + 1) % n;
                if round {
                    // The paths bound nothing: only the rings that their ends run round do.
                    if let Some(s) = &self.sides[i][j] {
                        let mut loops = Vec::new();
                        if let Some(e) = rails[k] {
                            loops.push(vec![Use { edge: e, along: true }]);
                        }
                        if let Some(e) = rails[j] {
                            loops.push(vec![Use { edge: e, along: false }]);
                        }
                        b.face(s.clone(), outward(p, &self.rails[i], j, s), loops);
                    }
                    continue;
                }
                let bottom = b.path(p, low[j], low[k]);
                let still = self.sides[i][j].is_none();
                let top = match &self.last {
                    Some(last) if !still => b.path(&last[i][j], high[j], high[k]),
                    _ => bottom,
                };
                bottoms.push(bottom);
                tops.push(top);
                if let Some(s) = &self.sides[i][j] {
                    let back = Use { along: !top.along, ..top };
                    let mut loops = vec![vec![bottom]];
                    if ring {
                        loops.push(vec![back]);
                    } else {
                        if let Some(e) = rails[k] {
                            loops[0].push(Use { edge: e, along: true });
                        }
                        loops[0].push(back);
                        if let Some(e) = rails[j] {
                            loops[0].push(Use { edge: e, along: false });
                        }
                    }
                    b.face(s.clone(), outward(p, &self.rails[i], j, s), loops);
                }
            }
            if !round {
                let back: Vec<Use> = bottoms.iter().rev().map(|u| Use { edge: u.edge, along: !u.along }).collect();
                cap[0][self.outer[i]].push(back);
                cap[1][self.outer[i]].push(tops);
            }
        }
        if !round {
            let [low, high] = self.caps;
            let [first, last] = cap;
            // The caps' surfaces both face where the region is going.
            for (f, l) in first.into_iter().zip(last).filter(|x| !x.0.is_empty()) {
                b.face(low.clone(), true, f);
                b.face(high.clone(), false, l);
            }
        }
        Ok(b.body()?)
    }
}

/// Whether the side's own normal points into the tube. The outside is to the right of the path, seen from where it goes.
fn outward(p: &Path, rails: &[Option<(Curve, [f64; 2])>], j: usize, s: &Surface) -> bool {
    let t = p.range[0] + 0.5 * (p.range[1] - p.range[0]);
    let x = p.curve.point(t);
    // The way the region goes at a path is near enough that of either of its ends that moves.
    let k = (j + 1) % rails.len();
    let go = |r: &Option<(Curve, [f64; 2])>| r.as_ref().map(|(c, r)| c.tangent(r[0]));
    let on = go(&rails[j]).or(go(&rails[k])).unwrap_or(V3::ZERO);
    let n = s.normal(s.invert(x, None));
    n.dot(p.heading(t).cross(on)) < 0.0
}
