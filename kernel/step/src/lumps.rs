// SPDX-License-Identifier: MIT OR Apache-2.0
use brep::{Body, Parts};
use engine::Solid;

/// A connected piece of a solid: the faces of its outer shell, and of each void in it.
pub struct Lump {
    pub outer: Vec<usize>,
    pub voids: Vec<Vec<usize>>,
}

/// The pieces of a solid. A shell whose volume is below nought bounds a void, which belongs to the smallest outer shell
/// that holds a point of it.
pub fn lumps(b: &Body) -> Vec<Lump> {
    let shells = b.shells();
    if shells.len() == 1 {
        return vec![Lump { outer: shells[0].clone(), voids: Vec::new() }];
    }
    let tol = b.tol();
    let mut outer: Vec<(f64, Option<Solid>, Lump)> = Vec::new();
    let mut voids = Vec::new();
    for s in shells {
        let alone = only(b, &s);
        let volume = alone.as_ref().map_or(0.0, |x| measure::mass(x).volume);
        if volume < 0.0 {
            voids.push(s);
        } else {
            outer.push((volume, alone.map(|x| Solid::new(&x, tol)), Lump { outer: s, voids: Vec::new() }));
        }
    }
    outer.sort_by(|a, b| a.0.total_cmp(&b.0));
    for v in voids {
        let r = b.region(v[0]);
        let p = r.surface.point(r.inner());
        let home = outer.iter().position(|o| o.1.as_ref().is_some_and(|s| s.holds(p))).unwrap_or(0);
        if let Some(o) = outer.get_mut(home) {
            o.2.voids.push(v);
        }
    }
    outer.into_iter().map(|o| o.2).collect()
}

/// The solid that some of a body's shells bound alone.
fn only(b: &Body, faces: &[usize]) -> Option<Body> {
    let mut parts = Parts { vertices: b.vertices().to_vec(), edges: b.edges().to_vec(), faces: Vec::new() };
    for &f in faces {
        parts.faces.push(b.faces()[f].clone());
    }
    parts.body().ok()
}
