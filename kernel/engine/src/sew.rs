// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::arrange::{Arrangement, Piece, Run};
use crate::ask::Kept;
use crate::split::trace;
use brep::{Body, Edge, Made, Parts, Refusal, Use};
use geom::V3;
use numeric::Tol;
use shape::{Curve, Surface};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Joins the regions kept along the pieces they share.
pub fn sew(a: &Arrangement, kept: Vec<Kept>, tol: Tol) -> Made<Body> {
    let faces = dissolve(a, kept, tol)?;
    // Who runs each piece: the face, the loop and the place in it.
    let mut users: BTreeMap<usize, Vec<([usize; 3], bool)>> = BTreeMap::new();
    for (i, f) in faces.iter().enumerate() {
        for (j, l) in f.loops.iter().enumerate() {
            for (k, r) in l.iter().enumerate() {
                users.entry(r.piece).or_default().push(([i, j, k], r.along));
            }
        }
    }
    let mut parts = Parts { vertices: a.points.clone(), edges: Vec::new(), faces: Vec::new() };
    let mut edge: HashMap<[usize; 3], usize> = HashMap::new();
    for (p, users) in users {
        let piece = &a.pieces[p];
        let couples = couples(a, &faces, piece, users)?;
        for pair in couples {
            let e = parts.edge(piece.curve.clone(), piece.range, piece.ends);
            for u in pair {
                edge.insert(u, e);
            }
        }
    }
    for (i, f) in faces.iter().enumerate() {
        let uses = |j: usize, l: &Vec<Run>| -> Vec<Use> {
            l.iter().enumerate().map(|(k, r)| Use { edge: edge[&[i, j, k]], along: r.along }).collect()
        };
        let loops = f.loops.iter().enumerate().map(|(j, l)| uses(j, l)).collect();
        parts.face(a.faces[f.face].region.surface.clone(), f.flip, loops);
    }
    straighten(&mut parts, tol);
    Ok(parts.body()?)
}

/// The uses of a piece two by two, each two with the solid between them.
///
/// Where the solid touches itself along an edge, four or more faces meet there. Going round the piece, we come from a face
/// into the solid behind it and leave by the next one.
fn couples(a: &Arrangement, faces: &[Kept], p: &Piece, users: Vec<([usize; 3], bool)>) -> Made<Vec<[[usize; 3]; 2]>> {
    let ahead = users.iter().filter(|u| u.1).count();
    if 2 * ahead != users.len() {
        let p = p.mid();
        return Err(Refusal::Failed(format!("the faces kept do not close about ({}, {}, {})", p.x, p.y, p.z)));
    }
    if ahead == 1 {
        return Ok(vec![[users[0].0, users[1].0]]);
    }
    let t = 0.5 * (p.range[0] + p.range[1]);
    let (x, way) = (p.curve.point(t), p.curve.tangent(t));
    let e = way.across();
    let f = way.cross(e);
    let far = 0.5 * p.curve.length(p.range[0], p.range[1]);
    let mut round: Vec<(f64, [usize; 3], bool)> = users
        .iter()
        .map(|&(u, along)| {
            let face = &faces[u[0]];
            let s = &a.faces[face.face].region.surface;
            let q = s.invert(x, None);
            let n = s.normal(q);
            let side = n.cross(way) * if along == face.flip { -1.0 } else { 1.0 };
            // Faces that leave the edge the same way part as they bend.
            let bent = side - n * (0.5 * far * s.bend(q, side));
            (shape::wrap(bent.dot(f).atan2(bent.dot(e)), 0.0), u, along)
        })
        .collect();
    round.sort_by(|a, b| a.0.total_cmp(&b.0));
    let n = round.len();
    let mut out = Vec::new();
    for i in 0..n {
        // Turning right-handed about the piece from a face that runs it backward leads into the solid.
        if !round[i].2 {
            let next = round[(i + 1) % n];
            if !next.2 {
                return Err(Refusal::Failed("the faces about an edge do not take turns".to_string()));
            }
            out.push([round[i].1, next.1]);
        }
    }
    Ok(out)
}

/// Joins regions of one surface that meet along a piece that nothing else uses.
fn dissolve(a: &Arrangement, kept: Vec<Kept>, tol: Tol) -> Made<Vec<Kept>> {
    let mut users: BTreeMap<usize, Vec<(usize, bool)>> = BTreeMap::new();
    for (i, k) in kept.iter().enumerate() {
        for r in k.loops.iter().flatten() {
            users.entry(r.piece).or_default().push((i, r.along));
        }
    }
    let mut root: Vec<usize> = (0..kept.len()).collect();
    let mut gone: BTreeSet<usize> = BTreeSet::new();
    for (&p, u) in &users {
        let [(i, x), (j, y)] = u[..] else { continue };
        if x == y {
            continue;
        }
        let (s, t) = (&a.faces[kept[i].face].region.surface, &a.faces[kept[j].face].region.surface);
        let mid = a.pieces[p].mid();
        let size = a.pieces[p].curve.length(a.pieces[p].range[0], a.pieces[p].range[1]);
        let one = kept[i].face == kept[j].face || s.same(t, mid, size, tol.merge) == Some(kept[i].flip == kept[j].flip);
        if !one {
            continue;
        }
        let (c, d) = (find(&mut root, i), find(&mut root, j));
        root[c.max(d)] = c.min(d);
        gone.insert(p);
    }
    let mut sets: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..kept.len() {
        sets.entry(find(&mut root, i)).or_default().push(i);
    }
    let mut out = Vec::new();
    let mut old: Vec<Option<Kept>> = kept.into_iter().map(Some).collect();
    for set in sets.values() {
        let members: Vec<Kept> = set.iter().filter_map(|&i| old[i].take()).collect();
        let Some(first) = members.first() else { continue };
        if !members.iter().flat_map(|k| k.loops.iter().flatten()).any(|r| gone.contains(&r.piece)) {
            out.extend(members);
            continue;
        }
        let mut runs: Vec<Run> = Vec::new();
        for r in members.iter().flat_map(|k| k.loops.iter().flatten()) {
            if !gone.contains(&r.piece) {
                runs.push(*r);
            }
        }
        prune(&mut runs, &a.pieces);
        let surface = &a.faces[first.face].region.surface;
        let loops = trace(surface, first.flip, &runs, &a.pieces, &a.points)?;
        // A face of a surface that closes both ways has to have a loop that goes round it, or no chart holds it.
        if surface.periods().iter().all(|p| p.is_some()) && !loops.iter().any(|l| goes_round(surface, l, &a.pieces)) {
            out.extend(members);
            continue;
        }
        out.push(Kept { face: first.face, flip: first.flip, loops });
    }
    Ok(out)
}

fn goes_round(s: &Surface, l: &[Run], pieces: &[Piece]) -> bool {
    let mut points = Vec::new();
    for r in l {
        let p = &pieces[r.piece];
        // Steps of less than half round, which is what can be followed.
        let mut t = p.curve.sample(p.range[0], p.range[1], p.bounds().diagonal() / 16.0);
        if !r.along {
            t.reverse();
        }
        points.extend(t.into_iter().map(|t| p.curve.point(t)));
    }
    brep::winding(s, &points) != [0.0, 0.0]
}

/// Takes away pieces that stick out into a region and end there.
fn prune(runs: &mut Vec<Run>, pieces: &[Piece]) {
    loop {
        let mut leaving: HashMap<usize, usize> = HashMap::new();
        for r in runs.iter() {
            *leaving.entry(r.end(pieces, 0)).or_default() += 1;
        }
        let before = runs.len();
        let both: BTreeSet<Run> = runs.iter().copied().collect();
        runs.retain(|r| {
            let loose = leaving[&r.end(pieces, 0)] == 1 || leaving[&r.end(pieces, 1)] == 1;
            !(loose && both.contains(&r.back()) && pieces[r.piece].ends[0] != pieces[r.piece].ends[1])
        });
        if runs.len() == before {
            return;
        }
    }
}

fn find(root: &mut [usize], mut i: usize) -> usize {
    while root[i] != i {
        root[i] = root[root[i]];
        i = root[i];
    }
    i
}

/// Joins two edges that run on into each other at a vertex that has no others.
fn straighten(parts: &mut Parts, tol: Tol) {
    let mut at: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for f in &parts.faces {
        for u in f.loops.iter().flatten() {
            for v in parts.edges[u.edge].ends {
                at.entry(v).or_default().insert(u.edge);
            }
        }
    }
    let mut gone: BTreeSet<usize> = BTreeSet::new();
    let vertices: Vec<usize> = at.keys().copied().collect();
    for v in vertices {
        let here: Vec<usize> = at[&v].iter().copied().collect();
        let [i, j] = here[..] else { continue };
        let (a, b) = (&parts.edges[i], &parts.edges[j]);
        if a.ends[0] == a.ends[1] || b.ends[0] == b.ends[1] {
            continue;
        }
        let Some((joined, turned)) = run_on(a, b, v, tol) else { continue };
        let far = if b.ends[0] == v { b.ends[1] } else { b.ends[0] };
        parts.edges[i] = joined;
        gone.insert(j);
        if let Some(l) = at.get_mut(&far) {
            l.remove(&j);
            l.insert(i);
        }
        for l in parts.faces.iter_mut().flat_map(|f| f.loops.iter_mut()) {
            // The two are next to each other in every loop that has them, and one use stands for both.
            if !l.iter().any(|u| u.edge == i) {
                for u in l.iter_mut().filter(|u| u.edge == j) {
                    *u = Use { edge: i, along: u.along != turned };
                }
            }
            l.retain(|u| !gone.contains(&u.edge));
        }
    }
}

/// The one edge that two make that meet at `v`, if they are of one curve, with whether the second runs against it.
fn run_on(a: &Edge, b: &Edge, v: usize, tol: Tol) -> Option<(Edge, bool)> {
    let end = |e: &Edge| if e.ends[1] == v { 1 } else { 0 };
    let (p, q) = (end(a), end(b));
    let far = b.ends[1 - q];
    let x = b.at(b.range[1 - q]);
    let mid = b.at(b.mid());
    // Where the second edge's far end comes on the first's curve.
    let t = match (&a.curve, &b.curve) {
        (Curve::Spline(c), Curve::Spline(d)) => {
            if !std::sync::Arc::ptr_eq(c, d) || a.range[p] != b.range[q] || p == q {
                return None;
            }
            b.range[1 - q]
        }
        (Curve::Line { o, d }, Curve::Line { .. }) => {
            let t = (x - *o).dot(*d);
            if a.at(t).dist(x) > tol.merge || (p == 1) != (t > a.range[p]) {
                return None;
            }
            t
        }
        (Curve::Circle { .. }, Curve::Circle { .. }) | (Curve::Ellipse { .. }, Curve::Ellipse { .. }) => {
            let turn = shape::TURN;
            let on = |x: V3| {
                let s = a.curve.nearest(x, 0.0, turn);
                if a.curve.point(s).dist(x) > tol.merge {
                    return None;
                }
                Some(if p == 1 { shape::wrap(s, a.range[1]) } else { shape::wrap(s, a.range[0] - turn) })
            };
            let (m, mut t) = (on(mid)?, on(x)?);
            if far == a.ends[1 - p] {
                t = if p == 1 { a.range[0] + turn } else { a.range[1] - turn };
            }
            // The middle of the second edge has to come between, or it runs back over the first.
            let between = if p == 1 { m > a.range[1] && m < t } else { m < a.range[0] && m > t };
            if !between || (t - a.range[1 - p]).abs() > turn * (1.0 + f64::EPSILON * 8.0) {
                return None;
            }
            t
        }
        _ => return None,
    };
    let mut out = a.clone();
    out.range[p] = t;
    out.ends[p] = far;
    Some((out, p == q))
}
