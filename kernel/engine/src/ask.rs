// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::arrange::{arrange, Arrangement, Candidates, Run};
use crate::sew::sew;
use crate::split::{alike, paths, split};
use brep::{Body, Made, Parts, Refusal, Region, Side};
use geom::{V2, V3};
use meet::Search;
use numeric::Tol;
use std::collections::HashMap;

/// The set that is wanted, asked at a point of a surface with the normal there: is it in front, and is it behind?
pub type Oracle<'a> = dyn Fn(V3, V3) -> [bool; 2] + 'a;

/// A region of a candidate face that bounds the wanted set.
pub struct Kept {
    pub face: usize,
    /// Whether the outside is against the surface's normal.
    pub flip: bool,
    /// With the region to the left, seen from outside.
    pub loops: Vec<Vec<Run>>,
}

/// A point of a region that stands for all of it. Other faces may touch the region along a curve without crossing it, and
/// on such a curve the sides tell nothing. Those curves have no area, so we take a point that the fewest faces touch: one
/// that none does, or the first of two that agree.
fn fair(a: &Arrangement, face: usize, r: &Region, merge: f64) -> (V2, V3) {
    let mut best: Option<(usize, V2, V3)> = None;
    for q in r.inners() {
        let p = r.surface.point(q);
        let touching = (0..a.faces.len())
            .filter(|&i| {
                let o = &a.faces[i].region;
                i != face
                    && a.boxes[i].has(p)
                    && o.surface.off(p, None) <= merge
                    && (o.has(p) == Side::In || o.nearest_edge(p).is_some_and(|e| e.0 <= merge))
            })
            .count();
        match best {
            Some(b) if b.0 == touching => break,
            Some(b) if b.0 < touching => {}
            _ => best = Some((touching, q, p)),
        }
        if touching == 0 {
            break;
        }
    }
    best.map_or((V2 { x: 0.0, y: 0.0 }, V3::ZERO), |b| (b.1, b.2))
}

/// A point in each of the regions that the faces cut each other into, with the region's face and its surface's normal.
pub fn regions(parts: &Parts, group: &[usize], tol: Tol) -> Made<Vec<(usize, V3, V3)>> {
    let a = arranged(parts, group, tol)?;
    let mut out = Vec::new();
    for (i, f) in a.faces.iter().enumerate() {
        for loops in split(f, &a.pieces, &a.points)? {
            let region = Region::new(&f.region.surface, f.region.flip, paths(&loops, &a.pieces));
            let (q, p) = fair(&a, i, &region, tol.merge);
            out.push((i, p, region.surface.normal(q)));
        }
    }
    Ok(out)
}

fn arranged(parts: &Parts, group: &[usize], tol: Tol) -> Made<Arrangement> {
    let a = arrange(&Candidates { parts, group }, &Search::new(tol));
    if a.lost > 0 {
        return Err(Refusal::Failed(format!("{} curves where faces meet could not be followed", a.lost)));
    }
    Ok(a)
}

/// The solid whose set of points the oracle tells, if the faces cover its boundary.
pub fn build(parts: &Parts, group: &[usize], tol: Tol, oracle: &Oracle) -> Made<Body> {
    let a = arranged(parts, group, tol)?;
    let mut kept: Vec<Kept> = Vec::new();
    let mut seen: HashMap<Vec<usize>, Vec<Region>> = HashMap::new();
    for (i, f) in a.faces.iter().enumerate() {
        for loops in split(f, &a.pieces, &a.points)? {
            let region = Region::new(&f.region.surface, f.region.flip, paths(&loops, &a.pieces));
            let (q, p) = fair(&a, i, &region, tol.merge);
            // Two candidates that cover each other give the region twice.
            let mut key: Vec<usize> = loops.iter().flatten().map(|r| r.piece).collect();
            key.sort_unstable();
            let same = seen.entry(key).or_default();
            if same.iter().any(|r| alike(&region, r, p, tol.merge)) {
                continue;
            }
            let [front, back] = oracle(p, region.surface.normal(q));
            same.push(region);
            if front == back {
                continue;
            }
            // Loops run for the candidate's own outside, and are turned about if the wanted set's is the other.
            let loops = if front == f.region.flip {
                loops
            } else {
                loops.iter().map(|l| l.iter().rev().map(|r| r.back()).collect()).collect()
            };
            kept.push(Kept { face: i, flip: front, loops });
        }
    }
    sew(&a, kept, tol)
}
