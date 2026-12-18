// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::region::{Path, Region, Side};
use crate::Parts;
use geom::{Affine, Bounds, V3};
use numeric::Tol;
use shape::{Curve, Surface};

/// A stretch of a curve between two vertices, which are one where it closes on itself.
#[derive(Clone, Debug)]
pub struct Edge {
    pub curve: Curve,
    /// The parameters of its ends, rising.
    pub range: [f64; 2],
    /// The vertices at those.
    pub ends: [usize; 2],
}

/// An edge run one way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Use {
    pub edge: usize,
    /// Whether it is run the way its parameter rises.
    pub along: bool,
}

/// Part of a surface, to the left of each of its loops seen from outside the solid. A whole ball's skin has no loop.
#[derive(Clone, Debug)]
pub struct Face {
    pub surface: Surface,
    /// Whether the outside is against the surface's own normal.
    pub flip: bool,
    pub loops: Vec<Vec<Use>>,
}

/// A bounded solid, in any number of pieces and with any voids, by its boundary. No faces at all is the empty one.
///
/// [`Body::new`] is the only way to make one, so every value is closed: each loop runs end to end, and each edge is
/// used twice, once each way.
#[derive(Clone, Debug)]
pub struct Body {
    vertices: Vec<V3>,
    edges: Vec<Edge>,
    faces: Vec<Face>,
}

/// What keeps a list of parts from being a boundary.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    /// A face names an edge, or an edge a vertex, that is not there.
    Missing,
    /// This face has a loop that does not run end to end.
    Open { face: usize },
    /// This edge is not used once each way.
    Unpaired { edge: usize },
}

impl Edge {
    pub fn at(&self, t: f64) -> V3 {
        self.curve.point(t)
    }

    pub fn mid(&self) -> f64 {
        0.5 * (self.range[0] + self.range[1])
    }

    pub fn bounds(&self) -> Bounds {
        self.curve.bounds(self.range[0], self.range[1])
    }

    /// The vertex where a run of it begins (0) or ends (1).
    pub fn end(&self, along: bool, which: usize) -> usize {
        self.ends[if along { which } else { 1 - which }]
    }

    pub fn length(&self) -> f64 {
        self.curve.length(self.range[0], self.range[1])
    }
}

impl Face {
    /// The outward normal at a point of the face.
    pub fn normal(&self, p: V3) -> V3 {
        let n = self.surface.normal(self.surface.invert(p, None));
        if self.flip { -n } else { n }
    }
}

impl Body {
    pub fn empty() -> Body {
        Body { vertices: Vec::new(), edges: Vec::new(), faces: Vec::new() }
    }

    pub fn new(vertices: Vec<V3>, edges: Vec<Edge>, faces: Vec<Face>) -> Result<Body, Fault> {
        for e in &edges {
            if e.ends[0] >= vertices.len() || e.ends[1] >= vertices.len() {
                return Err(Fault::Missing);
            }
        }
        // How often each edge is run each way.
        let mut used = vec![[0usize; 2]; edges.len()];
        for (i, f) in faces.iter().enumerate() {
            for l in &f.loops {
                if l.is_empty() {
                    return Err(Fault::Open { face: i });
                }
                for k in 0..l.len() {
                    let (u, next) = (l[k], l[if k + 1 == l.len() { 0 } else { k + 1 }]);
                    if u.edge >= edges.len() || next.edge >= edges.len() {
                        return Err(Fault::Missing);
                    }
                    if edges[u.edge].end(u.along, 1) != edges[next.edge].end(next.along, 0) {
                        return Err(Fault::Open { face: i });
                    }
                    used[u.edge][u.along as usize] += 1;
                }
            }
        }
        for (i, n) in used.iter().enumerate() {
            if *n != [1, 1] {
                return Err(Fault::Unpaired { edge: i });
            }
        }
        Ok(Body { vertices, edges, faces })
    }

    pub fn vertices(&self) -> &[V3] {
        &self.vertices
    }

    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    pub fn faces(&self) -> &[Face] {
        &self.faces
    }

    pub fn is_empty(&self) -> bool {
        self.faces.is_empty()
    }

    /// A box round the solid. A face's box is its edges' and, where it bulges past them, its surface's.
    pub fn bounds(&self) -> Bounds {
        (0..self.faces.len()).fold(Bounds::EMPTY, |b, i| b.join(&self.region(i).bounds()))
    }

    /// A box good for the size of the solid: its vertices, its edges and what its round faces may reach.
    pub fn tol(&self) -> Tol {
        let b = self.bounds();
        Tol::of(b.diagonal(), b.reach())
    }

    /// The runs of edges that bound a face.
    pub fn paths(&self, face: usize) -> Vec<Vec<Path>> {
        let path = |u: &Use| {
            let e = &self.edges[u.edge];
            Path { curve: e.curve.clone(), range: e.range, along: u.along }
        };
        self.faces[face].loops.iter().map(|l| l.iter().map(path).collect()).collect()
    }

    pub fn region(&self, face: usize) -> Region {
        let f = &self.faces[face];
        Region::new(&f.surface, f.flip, self.paths(face))
    }

    /// For each edge, the face that runs it along its parameter and the one that runs it back.
    pub fn sides(&self) -> Vec<[usize; 2]> {
        let mut out = vec![[0, 0]; self.edges.len()];
        for (i, f) in self.faces.iter().enumerate() {
            for u in f.loops.iter().flatten() {
                out[u.edge][if u.along { 0 } else { 1 }] = i;
            }
        }
        out
    }

    /// The edge nearest to a point.
    pub fn edge_at(&self, p: V3) -> Option<usize> {
        let off = |e: &Edge| e.at(e.curve.nearest(p, e.range[0], e.range[1])).dist(p);
        (0..self.edges.len()).min_by(|&i, &j| off(&self.edges[i]).total_cmp(&off(&self.edges[j])))
    }

    /// Some of the faces, with the edges and vertices that those use.
    pub fn parts(&self, faces: &[usize]) -> Parts {
        let mut out = Parts::new();
        let mut vertex = vec![usize::MAX; self.vertices.len()];
        let mut edge = vec![usize::MAX; self.edges.len()];
        for &i in faces {
            let f = &self.faces[i];
            let loops = f.loops.iter().map(|l| l.iter().map(|u| {
                if edge[u.edge] == usize::MAX {
                    let e = &self.edges[u.edge];
                    let ends = e.ends.map(|v| {
                        if vertex[v] == usize::MAX {
                            vertex[v] = out.vertex(self.vertices[v]);
                        }
                        vertex[v]
                    });
                    edge[u.edge] = out.edge(e.curve.clone(), e.range, ends);
                }
                Use { edge: edge[u.edge], along: u.along }
            }).collect()).collect();
            out.face(f.surface.clone(), f.flip, loops);
        }
        out
    }

    /// The face that holds a point, or on which the point's neighbour on the boundary lies: of those whose own inside
    /// holds it one before one whose edge does.
    pub fn face_at(&self, p: V3) -> Option<usize> {
        let tol = self.tol().merge;
        let rank = |i: usize| {
            let r = self.region(i);
            let q = r.surface.point(r.surface.invert(p, None));
            let edge = r.nearest_edge(p).map_or(f64::INFINITY, |e| e.0);
            let inside = r.has(q) == Side::In;
            let d = if inside { r.surface.off(p, None) } else { edge };
            (d, if edge > tol { 0 } else { 1 })
        };
        let ranks: Vec<(f64, i32)> = (0..self.faces.len()).map(rank).collect();
        (0..ranks.len()).min_by(|&i, &j| {
            let (a, b) = (ranks[i], ranks[j]);
            if (a.0 - b.0).abs() <= tol { a.1.cmp(&b.1) } else { a.0.total_cmp(&b.0) }
        })
    }

    /// The solid turned inside out: the same boundary of what is not in it.
    pub fn reversed(&self) -> Body {
        let back = |l: &Vec<Use>| l.iter().rev().map(|u| Use { edge: u.edge, along: !u.along }).collect();
        let face = |f: &Face| Face {
            surface: f.surface.clone(),
            flip: !f.flip,
            loops: f.loops.iter().map(back).collect(),
        };
        Body { faces: self.faces.iter().map(face).collect(), ..self.clone() }
    }

    /// The parts of several solids side by side, whether or not they touch.
    pub fn together(bodies: &[&Body]) -> Body {
        let mut out = Body::empty();
        for b in bodies {
            let (nv, ne) = (out.vertices.len(), out.edges.len());
            for &v in &b.vertices {
                out.vertices.push(v);
            }
            for e in &b.edges {
                out.edges.push(Edge { ends: e.ends.map(|v| v + nv), ..e.clone() });
            }
            for f in &b.faces {
                let shift = |l: &Vec<Use>| l.iter().map(|u| Use { edge: u.edge + ne, ..*u }).collect();
                out.faces.push(Face { loops: f.loops.iter().map(shift).collect(), ..f.clone() });
            }
        }
        out
    }

    /// Where an affine map takes the solid. A mirror turns every face's loops about.
    pub fn moved(&self, m: &Affine) -> Body {
        let mirrored = m.det() < 0.0;
        let edges = self
            .edges
            .iter()
            .map(|e| {
                let (curve, [k, shift]) = e.curve.moved(m);
                Edge { curve, range: e.range.map(|t| t * k + shift), ends: e.ends }
            })
            .collect();
        let faces = (0..self.faces.len())
            .map(|i| {
                let f = &self.faces[i];
                let (u, v) = if m.similarity().is_some() || f.surface.is_plane() {
                    ([0.0, 1.0], [0.0, 1.0])
                } else {
                    self.region(i).window()
                };
                let surface = f.surface.moved(m, u, v);
                // The map's own turning over of the surface's normal, seen at a point of the face.
                let region = self.region(i);
                let q = region.inner();
                let p = f.surface.point(q);
                let before = f.surface.normal(q);
                let after = surface.normal(surface.invert(m.point(p), None));
                let turned = m.normal(before).dot(after) < 0.0;
                let back = |l: &Vec<Use>| -> Vec<Use> {
                    if mirrored { l.iter().rev().map(|u| Use { edge: u.edge, along: !u.along }).collect() } else { l.clone() }
                };
                Face { surface, flip: f.flip != turned, loops: f.loops.iter().map(back).collect() }
            })
            .collect();
        Body { vertices: self.vertices.iter().map(|&p| m.point(p)).collect(), edges, faces }
    }

    /// The faces in connected sets, two that share an edge being connected.
    pub fn shells(&self) -> Vec<Vec<usize>> {
        let mut root: Vec<usize> = (0..self.faces.len()).collect();
        fn find(root: &mut Vec<usize>, mut i: usize) -> usize {
            while root[i] != i {
                root[i] = root[root[i]];
                i = root[i];
            }
            i
        }
        for [a, b] in self.sides() {
            let (x, y) = (find(&mut root, a), find(&mut root, b));
            root[x.max(y)] = x.min(y);
        }
        let mut out: Vec<Vec<usize>> = Vec::new();
        let mut place = vec![usize::MAX; self.faces.len()];
        for i in 0..self.faces.len() {
            let r = find(&mut root, i);
            if place[r] == usize::MAX {
                place[r] = out.len();
                out.push(Vec::new());
            }
            out[place[r]].push(i);
        }
        out
    }
}
