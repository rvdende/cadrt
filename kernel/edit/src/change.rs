// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::cover::{cover, room};
use crate::fence::{moved, smooth, Fence};
use crate::rule::{solid, Counts, Place, Seen};
use brep::{Body, Made, Refusal};
use engine::Solid;
use geom::{Affine, V3};
use meet::Search;
use shape::Surface;

/// What becomes of a face.
#[derive(Clone, Debug)]
pub enum Change {
    Gone,
    /// It lies on this surface, whose normal points the same way out as that of the face's own.
    To(Surface),
}

/// The side of a surface that the solid is on beside some of its faces, before and after.
struct Half {
    flip: bool,
    old: Surface,
    new: Option<Surface>,
}

/// The solid whose faces are `body`'s with those changes made, the others running on or back until they meet.
///
/// What bounds the new solid near the changes are the surfaces of the faces changed and of those beside them. Every face
/// tells that there is solid on one side of it and none on the other, and so do the points next to it for every place
/// among those surfaces that looks the same. The places that the change leaves as they were are as they were.
pub fn change(body: &Body, changes: &[(usize, Change)]) -> Made<Body> {
    let tol = body.tol();
    let s = Search::new(tol);
    let within = room(&body.bounds());
    let count = body.faces().len();
    let mut what: Vec<Option<&Change>> = vec![None; count];
    for (i, c) in changes {
        *what.get_mut(*i).ok_or_else(|| Refusal::Invalid("no such face".to_string()))? = Some(c);
    }
    // The faces changed and all that touch them.
    let corners = |i: usize| {
        let uses = body.faces()[i].loops.iter().flatten();
        uses.flat_map(|u| body.edges()[u.edge].ends).collect::<std::collections::BTreeSet<usize>>()
    };
    let touched: std::collections::BTreeSet<usize> = (0..count).filter(|&i| what[i].is_some()).flat_map(corners).collect();
    let active: Vec<usize> = (0..count).filter(|&i| what[i].is_some() || !corners(i).is_disjoint(&touched)).collect();

    let mut halves: Vec<Half> = Vec::new();
    let mut of = vec![usize::MAX; count];
    for &i in &active {
        let f = &body.faces()[i];
        let at = f.surface.point(body.region(i).inner());
        let new = match what[i] {
            None => Some(f.surface.clone()),
            Some(Change::Gone) => None,
            Some(Change::To(t)) => Some(t.clone()),
        };
        let one = |a: &Surface, b: &Surface| a.same(b, at, within.diagonal(), tol.merge);
        let found = halves.iter().position(|h| {
            one(&f.surface, &h.old) == Some(f.flip == h.flip)
                && match (&new, &h.new) {
                    (Some(a), Some(b)) => one(a, b) == Some(f.flip == h.flip),
                    (None, None) => true,
                    _ => false,
                }
        });
        of[i] = found.unwrap_or(halves.len());
        if found.is_none() {
            halves.push(Half { flip: f.flip, old: f.surface.clone(), new });
        }
    }

    // Where one of these faces runs smoothly into another, before and after.
    let mut fences: Vec<(Fence, Option<Fence>)> = Vec::new();
    for (e, [f, g]) in body.edges().iter().zip(body.sides()) {
        if of[f] == usize::MAX || of[g] == usize::MAX || of[f] == of[g] {
            continue;
        }
        let (a, b) = (&halves[of[f]], &halves[of[g]]);
        let Some(old) = smooth(&a.old, &b.old, &e.curve, e.range, within, &s) else { continue };
        let new = match (what[f], what[g], &a.new, &b.new) {
            (None, None, ..) => Some(old.clone()),
            (_, _, Some(p), Some(q)) => moved(&old, p, q, within, &s),
            _ => None,
        };
        fences.push((old, new));
    }

    // What is beside each of the faces, in each of the parts that the others' surfaces cut it into.
    let mut own = body.parts(&active);
    let mut group = vec![0; active.len()];
    for h in &halves {
        cover(&mut own, &h.old, &within);
        group.resize(own.faces.len(), 1);
    }
    let before = |p: V3, n: V3, front: bool| Place {
        inner: halves.iter().map(|h| inner(&h.old, h.flip, p, n, front, tol.merge)).collect(),
        left: fences.iter().map(|f| f.0.left(p)).collect(),
    };
    let after = |p: V3, n: V3, front: bool| Place {
        inner: halves.iter().map(|h| h.new.as_ref().is_some_and(|t| inner(t, h.flip, p, n, front, tol.merge))).collect(),
        left: fences.iter().map(|f| f.1.as_ref().is_some_and(|f| f.left(p))).collect(),
    };
    let mut seen: Vec<Seen> = Vec::new();
    for (i, p, n) in engine::regions(&own, &group, tol)? {
        let Some(&face) = active.get(i) else { continue };
        let flip = body.faces()[face].flip;
        for front in [true, false] {
            seen.push(Seen { half: of[face], place: before(p, n, front), solid: front == flip });
        }
    }

    let rest: Vec<usize> = (0..count).filter(|&i| of[i] == usize::MAX).collect();
    let mut parts = body.parts(&rest);
    let mut group = vec![0; parts.faces.len()];
    for h in &halves {
        if let Some(t) = &h.new {
            cover(&mut parts, t, &within);
            group.resize(parts.faces.len(), group.len() + 1);
        }
    }
    for f in fences.iter().filter_map(|f| f.1.as_ref()) {
        let ends = f.range.map(|t| parts.vertex(f.curve.point(t)));
        let closed = f.curve.period().is_some();
        parts.edge(f.curve.clone(), f.range, if closed { [ends[0]; 2] } else { ends });
    }
    let all = Counts { halves: vec![true; halves.len()], fences: vec![true; fences.len()] };
    let left = Counts {
        halves: halves.iter().map(|h| h.new.is_some()).collect(),
        fences: fences.iter().map(|f| f.1.is_some()).collect(),
    };
    let old = Solid::new(body, tol);
    engine::build(&parts, &group, tol, &|p, n| {
        let was = old.sides(p, n);
        [0, 1].map(|k| {
            let now = solid(&seen, &left, &after(p, n, k == 0));
            if now == solid(&seen, &all, &before(p, n, k == 0)) { was[k] } else { now }
        })
    })
}

/// Whether the points just before `p` along `n`, or just behind it, are on the inner side of a surface.
fn inner(s: &Surface, flip: bool, p: V3, n: V3, front: bool, merge: f64) -> bool {
    // A free-form surface has a side as far as its own tangent planes tell one: run on past its edges, its polynomials
    // turn anywhere.
    let q = s.invert(p, None);
    let m = s.normal(q);
    let gap = s.gap(p).unwrap_or_else(|| (p - s.point(q)).dot(m));
    if gap.abs() > merge {
        return (gap < 0.0) != flip;
    }
    let out = m.dot(n) > 0.0;
    (out != front) != flip
}

/// The solid without those faces.
pub fn delete(body: &Body, faces: &[usize]) -> Made<Body> {
    change(body, &faces.iter().map(|&i| (i, Change::Gone)).collect::<Vec<_>>())
}

/// The solid with those faces moved.
pub fn move_faces(body: &Body, faces: &[usize], m: &Affine) -> Made<Body> {
    let to = |&i: &usize| {
        let r = body.region(i);
        let (u, v) = r.window();
        (i, Change::To(r.surface.moved(m, u, v)))
    };
    change(body, &faces.iter().map(to).collect::<Vec<_>>())
}

/// The solid with those faces on other surfaces, whichever way those look.
pub fn replace(body: &Body, faces: &[(usize, Surface)]) -> Made<Body> {
    let mut all = Vec::with_capacity(faces.len());
    let mut body = body.clone();
    for (i, t) in faces {
        let Some(f) = body.faces().get(*i) else { return Err(Refusal::Invalid("no such face".to_string())) };
        let r = body.region(*i);
        let q = r.inner();
        let p = f.surface.point(q);
        if f.surface.normal(q).dot(t.normal(t.invert(p, None))) < 0.0 {
            body = turned(&body, *i)?;
        }
        all.push((*i, Change::To(t.clone())));
    }
    change(&body, &all)
}

/// The same solid with a face's surface turned over.
fn turned(body: &Body, face: usize) -> Made<Body> {
    let mut faces = body.faces().to_vec();
    let Surface::Plane(f) = &faces[face].surface else {
        return Err(Refusal::Unsupported("a face that is not flat on a surface that looks the other way".to_string()));
    };
    faces[face].surface = Surface::Plane(f.flipped());
    faces[face].flip = !faces[face].flip;
    Ok(Body::new(body.vertices().to_vec(), body.edges().to_vec(), faces)?)
}

/// The solid with each of those faces moved out of it by a distance, or where that is below nought into it, and the
/// faces extended until they meet. A round face moved by more than its radius is gone.
pub fn push(body: &Body, faces: &[(usize, f64)]) -> Made<Body> {
    let mut all = Vec::with_capacity(faces.len());
    for &(i, d) in faces {
        let Some(f) = body.faces().get(i) else { return Err(Refusal::Invalid("no such face".to_string())) };
        let d = if f.flip { -d } else { d };
        let to = match (f.surface.offset(d), &f.surface) {
            (Some(t), _) => Change::To(t),
            (None, Surface::Cylinder { .. } | Surface::Sphere { .. }) => Change::Gone,
            (None, Surface::Torus { minor, .. }) if minor + d <= 0.0 => Change::Gone,
            _ => return Err(Refusal::Unsupported("a free-form face moved along its normals".to_string())),
        };
        all.push((i, to));
    }
    change(body, &all)
}
