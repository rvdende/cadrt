// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::arrange::{Cut, Piece, Run};
use brep::{Made, Path, Refusal, Region, Side};
use geom::V3;
use shape::Surface;
use std::collections::HashMap;

/// The loops that runs make on a surface, each turning at every vertex as far to the left as it can, so that nothing is
/// to the left of a loop but one region. `flip` says that left is as seen from below the surface.
pub fn trace(surface: &Surface, flip: bool, runs: &[Run], pieces: &[Piece], points: &[V3]) -> Made<Vec<Vec<Run>>> {
    // The ways out of each vertex: the runs that start there, and how they and those that end there lie about it.
    let mut out: HashMap<usize, Vec<(f64, usize)>> = HashMap::new();
    let reach = reach(runs, pieces);
    let heading = |r: Run, end: usize| {
        let v = r.end(pieces, end);
        let p = &pieces[r.piece];
        let from = if r.along == (end == 0) { 0 } else { 1 };
        let a = surface.heading(points[v], beside(p, from, reach[&v]));
        if flip { -a } else { a }
    };
    for (i, &r) in runs.iter().enumerate() {
        out.entry(r.end(pieces, 0)).or_default().push((heading(r, 0), i));
    }
    let mut used = vec![false; runs.len()];
    let mut loops = Vec::new();
    for start in 0..runs.len() {
        if used[start] {
            continue;
        }
        let mut ring = Vec::new();
        let mut i = start;
        loop {
            if used[i] {
                return Err(Refusal::Failed("the curves on a face do not close".to_string()));
            }
            used[i] = true;
            ring.push(runs[i]);
            let v = runs[i].end(pieces, 1);
            let back = heading(runs[i], 1);
            // The first way out going clockwise from the way back. The way back itself comes last.
            let turn = |a: f64, j: usize| {
                let t = shape::wrap(back - a, 0.0);
                if runs[j] == runs[i].back() { shape::TURN } else { t }
            };
            let next = out.get(&v).and_then(|l| {
                l.iter().filter(|w| !used[w.1] || w.1 == start).min_by(|a, b| turn(a.0, a.1).total_cmp(&turn(b.0, b.1)))
            });
            match next {
                Some(&(_, j)) if j == start => break,
                Some(&(_, j)) => i = j,
                None => return Err(Refusal::Failed("the curves on a face do not close".to_string())),
            }
        }
        loops.push(ring);
    }
    Ok(loops)
}

/// How far from each vertex to look at the order of the curves about it. No two cross before their next vertex, so the
/// order is the same at any distance that each of them reaches while it still runs outward.
fn reach(runs: &[Run], pieces: &[Piece]) -> HashMap<usize, f64> {
    let mut out: HashMap<usize, f64> = HashMap::new();
    for r in runs {
        let p = &pieces[r.piece];
        let mut far = 0.5 * p.curve.length(p.range[0], p.range[1]);
        for end in 0..2 {
            let from = p.curve.tangent(p.range[end]);
            // Straight to within a half of a right angle, a curve goes on outward.
            while !(0..4).all(|k| {
                let t = at(p, end, far * (k + 1) as f64 / 4.0);
                p.curve.tangent(t).dot(from) >= std::f64::consts::FRAC_1_SQRT_2
            }) {
                far *= 0.5;
            }
        }
        for v in p.ends {
            let x = out.entry(v).or_insert(far);
            *x = x.min(far);
        }
    }
    out
}

/// The parameter about this far along a piece from one of its ends.
fn at(p: &Piece, end: usize, far: f64) -> f64 {
    let [a, b] = p.range;
    let speed = p.curve.jet(p.range[end], 1)[1].norm();
    let part = (far / speed).min(0.5 * (b - a));
    if end == 0 { a + part } else { b - part }
}

/// The piece's point at this distance from one of its ends.
fn beside(p: &Piece, end: usize, far: f64) -> V3 {
    let o = p.curve.point(p.range[end]);
    let (a, b) = (p.range[end], 0.5 * (p.range[0] + p.range[1]));
    let f = |s: f64| p.curve.point(a + (b - a) * s).dist(o) - far;
    if f(1.0) <= 0.0 {
        return p.curve.point(b);
    }
    p.curve.point(a + (b - a) * numeric::roots::between(&f, 0.0, 1.0))
}

pub fn paths(loops: &[Vec<Run>], pieces: &[Piece]) -> Vec<Vec<Path>> {
    loops.iter().map(|l| l.iter().map(|r| pieces[r.piece].path(r.along)).collect()).collect()
}

/// The regions that a face is cut into, each by its loops.
pub fn split(f: &Cut, pieces: &[Piece], points: &[V3]) -> Made<Vec<Vec<Vec<Run>>>> {
    if f.inner.is_empty() {
        return Ok(vec![f.loops.clone()]);
    }
    let mut runs: Vec<Run> = f.loops.iter().flatten().copied().collect();
    for &p in &f.inner {
        runs.push(Run { piece: p, along: true });
        runs.push(Run { piece: p, along: false });
    }
    let loops = trace(&f.region.surface, f.region.flip, &runs, pieces, points)?;
    let all = f.region.with(paths(&loops, pieces));
    let area: Vec<f64> = loops.iter().map(|l| area(&all, l, pieces)).collect();
    // A loop with its region on the inner side starts one. The others are holes of the smallest of those round them, or
    // on a ball bound what holds the chart's infinity.
    let mut regions: Vec<(f64, Vec<usize>)> = Vec::new();
    for (i, &a) in area.iter().enumerate() {
        if a > 0.0 {
            regions.push((a, vec![i]));
        }
    }
    let mut rest: Vec<usize> = Vec::new();
    for (i, &a) in area.iter().enumerate() {
        if a > 0.0 {
            continue;
        }
        let holds = |r: &(f64, Vec<usize>)| {
            let outer = &loops[r.1[0]];
            loops[i]
                .iter()
                .find(|r| !outer.contains(r) && !outer.contains(&r.back()))
                .is_some_and(|r| all.around(outer_of(&loops, outer), pieces[r.piece].mid()) == Some(1.0))
        };
        let home = regions.iter_mut().filter(|r| holds(r)).min_by(|a, b| a.0.total_cmp(&b.0));
        match home {
            Some(r) => r.1.push(i),
            None => rest.push(i),
        }
    }
    if !rest.is_empty() {
        if !f.region.chart.closed() {
            return Err(Refusal::Failed("a hole on a face is in none of its regions".to_string()));
        }
        regions.push((f64::INFINITY, rest));
    }
    Ok(regions.into_iter().map(|r| r.1.into_iter().map(|i| loops[i].clone()).collect()).collect())
}

fn outer_of(loops: &[Vec<Run>], l: &[Run]) -> usize {
    loops.iter().position(|x| x == l).unwrap_or(0)
}

/// The signed area that a loop goes round in the region's chart, or one of the same sign: polygons with more and more
/// corners, until the last doubling changed it by less than it is.
fn area(r: &Region, l: &[Run], pieces: &[Piece]) -> f64 {
    let polygon = |n: usize| {
        let mut corners = Vec::with_capacity(l.len() * n);
        for run in l {
            let p = &pieces[run.piece];
            for k in 0..n {
                let s = k as f64 / n as f64;
                let s = if run.along { s } else { 1.0 - s };
                corners.push(r.place(p.curve.point(p.range[0] + (p.range[1] - p.range[0]) * s)));
            }
        }
        let o = corners[0];
        let sum: f64 = corners.windows(2).map(|w| (w[0] - o).cross(w[1] - o)).sum();
        0.5 * sum
    };
    let mut n = 4;
    let mut last = polygon(n);
    loop {
        n *= 2;
        let next = polygon(n);
        // A chord's miss falls by four with each doubling, so all that is to come is a third of the last change.
        if next.abs() > (next - last).abs() || n >= 1 << 16 {
            return if r.flip { -next } else { next };
        }
        last = next;
    }
}

/// Whether two regions with the same edges are one.
pub fn alike(a: &Region, b: &Region, inner: V3, merge: f64) -> bool {
    b.surface.off(inner, None) <= merge && b.has(inner) == Side::In && a.loops.len() == b.loops.len()
}
