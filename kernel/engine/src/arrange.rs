// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::points::Points;
use crate::sweep::pairs;
use brep::{Parts, Path, Region, Side};
use geom::{Bounds, V3};
use meet::{hits, sections, Field, Search};
use shape::Curve;
use std::collections::{BTreeSet, HashMap};

/// Candidate faces, edges of no face that the faces they lie in are to be cut along, and which of them are known not to cross each other: those of one group meet only in edges they share.
pub struct Candidates<'a> {
    pub parts: &'a Parts,
    pub group: &'a [usize],
}

/// A stretch of a curve that no other crosses.
#[derive(Clone, Debug)]
pub struct Piece {
    pub curve: Curve,
    pub range: [f64; 2],
    pub ends: [usize; 2],
}

/// A piece run one way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Run {
    pub piece: usize,
    pub along: bool,
}

/// What the candidates are cut into.
pub struct Arrangement {
    pub points: Vec<V3>,
    pub pieces: Vec<Piece>,
    pub faces: Vec<Cut>,
    /// The faces' boxes.
    pub boxes: Vec<Bounds>,
    /// Curves that could not be followed to their end.
    pub lost: usize,
}

/// A candidate face with everything drawn on it.
pub struct Cut {
    pub region: Region,
    pub loops: Vec<Vec<Run>>,
    /// The pieces that run inside it.
    pub inner: Vec<usize>,
}

impl Piece {
    pub fn mid(&self) -> V3 {
        self.curve.point(0.5 * (self.range[0] + self.range[1]))
    }

    pub fn bounds(&self) -> Bounds {
        self.curve.bounds(self.range[0], self.range[1])
    }

    pub fn path(&self, along: bool) -> Path {
        Path { curve: self.curve.clone(), range: self.range, along }
    }
}

impl Run {
    pub fn back(self) -> Run {
        Run { along: !self.along, ..self }
    }

    /// The vertex where it starts (0) or ends (1).
    pub fn end(self, pieces: &[Piece], which: usize) -> usize {
        pieces[self.piece].ends[if self.along { which } else { 1 - which }]
    }
}

/// A curve on some faces, before it is cut.
struct Line {
    curve: Curve,
    range: [f64; 2],
    ends: [usize; 2],
    bounds: Bounds,
    /// The faces whose boundary it is part of, and those it may run inside of.
    edge_of: Vec<usize>,
    inside: Vec<usize>,
}

pub fn arrange(c: &Candidates, s: &Search) -> Arrangement {
    let parts = c.parts;
    let merge = s.tol.merge;
    let mut points = Points::new(merge);
    let place: Vec<usize> = parts.vertices.iter().map(|&p| points.add(p)).collect();
    let mut lines: Vec<Line> = parts
        .edges
        .iter()
        .map(|e| Line {
            curve: e.curve.clone(),
            range: e.range,
            ends: e.ends.map(|v| place[v]),
            bounds: e.bounds().grow(merge),
            edge_of: Vec::new(),
            inside: Vec::new(),
        })
        .collect();
    let mut regions = Vec::with_capacity(parts.faces.len());
    // The vertices on each face, edges included.
    let mut on: Vec<BTreeSet<usize>> = Vec::with_capacity(parts.faces.len());
    for (i, f) in parts.faces.iter().enumerate() {
        let path = |u: &brep::Use| {
            let e = &parts.edges[u.edge];
            Path { curve: e.curve.clone(), range: e.range, along: u.along }
        };
        regions.push(Region::new(&f.surface, f.flip, f.loops.iter().map(|l| l.iter().map(path).collect()).collect()));
        let mut here = BTreeSet::new();
        for u in f.loops.iter().flatten() {
            if !lines[u.edge].edge_of.contains(&i) {
                lines[u.edge].edge_of.push(i);
            }
            here.extend(lines[u.edge].ends);
        }
        on.push(here);
    }
    let boxes: Vec<Bounds> = regions.iter().map(|r| r.bounds().grow(merge)).collect();

    // Edges with faces.
    let edge_boxes: Vec<Bounds> = lines.iter().map(|l| l.bounds).collect();
    for (e, f) in pairs(&edge_boxes, &boxes) {
        if lines[e].edge_of.iter().any(|&g| g == f || c.group[g] == c.group[f]) {
            continue;
        }
        let (at, along) = strike(&lines[e], &regions[f], &boxes[f], s);
        for p in at {
            let v = points.add(p);
            on[f].insert(v);
            for &g in &lines[e].edge_of {
                on[g].insert(v);
            }
        }
        if along {
            lines[e].inside.push(f);
        }
    }
    // Edges that lie in a face, with its own edges and the others that lie in it.
    let drawn = lines.len();
    for e in 0..drawn {
        for f in lines[e].inside.clone() {
            for d in 0..drawn {
                if d == e || !(lines[d].edge_of.contains(&f) || lines[d].inside.contains(&f)) || !lines[d].bounds.meets(&lines[e].bounds) {
                    continue;
                }
                let wall = Field::Wall { curve: &lines[d].curve, range: lines[d].range, on: &regions[f].surface };
                let l = &lines[e];
                let mut found: Vec<V3> = hits(&l.curve, l.range, &wall, &lines[d].bounds, s)
                    .at
                    .into_iter()
                    .map(|t| l.curve.point(t))
                    .filter(|&x| wall.off(x) <= merge)
                    .collect();
                for &v in lines[d].ends.iter().chain(&l.ends) {
                    found.push(points.all[v]);
                }
                for x in found {
                    let near = |l: &Line| l.curve.point(l.curve.nearest(x, l.range[0], l.range[1])).dist(x) <= merge;
                    if near(&lines[e]) && near(&lines[d]) {
                        let v = points.add(x);
                        on[f].insert(v);
                        for g in lines[e].edge_of.iter().chain(&lines[d].edge_of) {
                            on[*g].insert(v);
                        }
                    }
                }
            }
        }
    }

    // Faces with faces.
    let mut lost = 0;
    for (f, g) in pairs(&boxes, &boxes) {
        if f >= g || c.group[f] == c.group[g] {
            continue;
        }
        let (a, b) = (&regions[f], &regions[g]);
        let at = a.surface.point(a.inner());
        if a.surface.same(&b.surface, at, boxes[f].diagonal(), merge).is_some() {
            continue;
        }
        let shared: Vec<usize> = on[f].intersection(&on[g]).copied().collect();
        let mut known: Vec<V3> = shared.iter().map(|&v| points.all[v]).collect();
        let found = sections(a, b, &mut known, s);
        lost += found.lost;
        let mut number = shared;
        for &p in &known[number.len()..] {
            number.push(points.add(p));
        }
        on[f].extend(&number);
        on[g].extend(&number);
        for x in found.arcs {
            let bounds = x.curve.bounds(x.range[0], x.range[1]).grow(merge);
            let ends = x.ends.map(|i| number[i]);
            lines.push(Line { curve: x.curve, range: x.range, ends, bounds, edge_of: Vec::new(), inside: vec![f, g] });
        }
    }
    // Those curves with the faces of third groups.
    let new_boxes: Vec<Bounds> = lines[drawn..].iter().map(|l| l.bounds).collect();
    for (e, f) in pairs(&new_boxes, &boxes) {
        let e = e + drawn;
        if lines[e].inside.iter().any(|&g| g == f || c.group[g] == c.group[f]) {
            continue;
        }
        for p in strike(&lines[e], &regions[f], &boxes[f], s).0 {
            let v = points.add(p);
            on[f].insert(v);
            for &g in &lines[e].inside {
                on[g].insert(v);
            }
        }
    }

    // Each line is cut at every vertex of its faces that it passes.
    let mut pieces: Vec<Piece> = Vec::new();
    let mut known: HashMap<[usize; 2], Vec<usize>> = HashMap::new();
    let mut runs: Vec<Vec<Run>> = Vec::with_capacity(lines.len());
    for l in &lines {
        let mut cuts = vec![(l.range[0], l.ends[0]), (l.range[1], l.ends[1])];
        let near: BTreeSet<usize> = l.edge_of.iter().chain(&l.inside).flat_map(|&f| on[f].iter().copied()).collect();
        for v in near {
            let p = points.all[v];
            if l.ends.contains(&v) || !l.bounds.has(p) {
                continue;
            }
            let t = l.curve.nearest(p, l.range[0], l.range[1]);
            if l.curve.point(t).dist(p) <= merge {
                cuts.push((t, v));
            }
        }
        cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut own = Vec::with_capacity(cuts.len() - 1);
        for w in cuts.windows(2) {
            let piece = Piece { curve: l.curve.clone(), range: [w[0].0, w[1].0], ends: [w[0].1, w[1].1] };
            if !(piece.range[0] < piece.range[1]) {
                continue;
            }
            own.push(number(piece, &mut pieces, &mut known, merge));
        }
        runs.push(own);
    }

    let mut faces = Vec::with_capacity(regions.len());
    for (i, region) in regions.into_iter().enumerate() {
        let mut loops = Vec::new();
        for l in &parts.faces[i].loops {
            let mut out: Vec<Run> = Vec::new();
            for u in l {
                let own = &runs[u.edge];
                if u.along {
                    out.extend(own.iter().copied());
                } else {
                    out.extend(own.iter().rev().map(|r| r.back()));
                }
            }
            loops.push(out);
        }
        let bound: BTreeSet<usize> = loops.iter().flatten().map(|r| r.piece).collect();
        faces.push((Cut { region, loops, inner: Vec::new() }, bound));
    }
    for (l, own) in lines.iter().zip(&runs) {
        for &f in &l.inside {
            for r in own {
                let (cut, bound) = &mut faces[f];
                if bound.contains(&r.piece) {
                    continue;
                }
                let x = pieces[r.piece].mid();
                let here = cut.region.surface.off(x, None) <= merge && cut.region.has(x) == Side::In;
                if here && cut.region.nearest_edge(x).map_or(true, |e| e.0 > merge) {
                    bound.insert(r.piece);
                    cut.inner.push(r.piece);
                }
            }
        }
    }
    Arrangement { points: points.all, pieces, faces: faces.into_iter().map(|f| f.0).collect(), boxes, lost }
}

/// The points where a line meets a face, and whether some of it lies in the face's surface.
fn strike(l: &Line, r: &Region, within: &Bounds, s: &Search) -> (Vec<V3>, bool) {
    let h = hits(&l.curve, l.range, &Field::of(&r.surface), within, s);
    let near = |x: &V3| r.has(*x) != Side::Out || r.nearest_edge(*x).is_some_and(|e| e.0 <= s.tol.merge);
    (h.at.iter().map(|&t| l.curve.point(t)).filter(near).collect(), !h.along.is_empty())
}

/// The piece's number, that of one already there if it runs the same way between the same ends.
fn number(p: Piece, pieces: &mut Vec<Piece>, known: &mut HashMap<[usize; 2], Vec<usize>>, merge: f64) -> Run {
    let key = [p.ends[0].min(p.ends[1]), p.ends[0].max(p.ends[1])];
    let mid = p.mid();
    let way = p.curve.tangent(0.5 * (p.range[0] + p.range[1]));
    let same = known.entry(key).or_default();
    for &i in same.iter() {
        let q = &pieces[i];
        let t = q.curve.nearest(mid, q.range[0], q.range[1]);
        if q.curve.point(t).dist(mid) <= merge {
            return Run { piece: i, along: q.curve.tangent(t).dot(way) > 0.0 };
        }
    }
    same.push(pieces.len());
    pieces.push(p);
    Run { piece: pieces.len() - 1, along: true }
}
