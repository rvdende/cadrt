// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::{Body, Edge, Face, Fault, Path, Use};
use geom::V3;
use shape::{Curve, Surface};

/// A boundary in the making.
#[derive(Clone, Debug)]
pub struct Parts {
    pub vertices: Vec<V3>,
    pub edges: Vec<Edge>,
    pub faces: Vec<Face>,
}

impl Parts {
    pub fn new() -> Parts {
        Parts { vertices: Vec::new(), edges: Vec::new(), faces: Vec::new() }
    }

    pub fn vertex(&mut self, p: V3) -> usize {
        self.vertices.push(p);
        self.vertices.len() - 1
    }

    pub fn edge(&mut self, curve: Curve, range: [f64; 2], ends: [usize; 2]) -> usize {
        self.edges.push(Edge { curve, range, ends });
        self.edges.len() - 1
    }

    /// A new edge for a path, and its run.
    pub fn path(&mut self, p: &Path, from: usize, to: usize) -> Use {
        let ends = if p.along { [from, to] } else { [to, from] };
        Use { edge: self.edge(p.curve.clone(), p.range, ends), along: p.along }
    }

    pub fn face(&mut self, surface: Surface, flip: bool, loops: Vec<Vec<Use>>) {
        self.faces.push(Face { surface, flip, loops });
    }

    /// The solid these bound, less the edges and vertices that nothing uses.
    pub fn body(self) -> Result<Body, Fault> {
        let mut edge = vec![usize::MAX; self.edges.len()];
        let mut vertex = vec![usize::MAX; self.vertices.len()];
        let mut out = Parts::new();
        for f in self.faces {
            let mut loops = Vec::with_capacity(f.loops.len());
            for l in f.loops {
                let mut run = Vec::with_capacity(l.len());
                for u in l {
                    let Some(e) = self.edges.get(u.edge) else { return Err(Fault::Missing) };
                    if edge[u.edge] == usize::MAX {
                        let mut ends = [0, 0];
                        for k in 0..2 {
                            let Some(&p) = self.vertices.get(e.ends[k]) else { return Err(Fault::Missing) };
                            if vertex[e.ends[k]] == usize::MAX {
                                vertex[e.ends[k]] = out.vertex(p);
                            }
                            ends[k] = vertex[e.ends[k]];
                        }
                        edge[u.edge] = out.edge(e.curve.clone(), e.range, ends);
                    }
                    run.push(Use { edge: edge[u.edge], along: u.along });
                }
                loops.push(run);
            }
            out.face(f.surface, f.flip, loops);
        }
        Body::new(out.vertices, out.edges, out.faces)
    }
}
