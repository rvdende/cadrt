// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::change::{change, Change};
use brep::{Body, Made, Refusal};
use geom::{Frame, V3};
use shape::Surface;

/// The solid with each of those faces leaning by `angle` from the direction `pull`, about the curve where it crosses the
/// plane square to that through `neutral`. Above nought the outside of a face turns toward `pull`.
pub fn draft(body: &Body, faces: &[usize], angle: f64, pull: V3, neutral: V3) -> Made<Body> {
    let pull = pull.unit();
    let (sin, cos) = angle.sin_cos();
    if !pull.is_finite() || !(cos > 0.0) {
        return Err(Refusal::Invalid("a draft needs a direction and an angle below a right one".to_string()));
    }
    let tol = body.tol();
    let size = body.bounds().diagonal();
    let mut all = Vec::with_capacity(faces.len());
    for &i in faces {
        let Some(f) = body.faces().get(i) else { return Err(Refusal::Invalid("no such face".to_string())) };
        let side = if f.flip { -1.0 } else { 1.0 };
        let to = match &f.surface {
            Surface::Plane(g) => {
                let n = g.z * side;
                let level = (n - pull * n.dot(pull)).unit();
                // Down the face's slope from its own origin to the neutral plane.
                let down = (pull - n * n.dot(pull)).unit();
                if !level.is_finite() || !down.is_finite() {
                    return Err(Refusal::Invalid("a face square to the pull has no draft".to_string()));
                }
                let o = g.o + down * ((neutral - g.o).dot(pull) / down.dot(pull));
                Surface::Plane(Frame::toward(o, (level * cos + pull * sin) * side, g.x))
            }
            Surface::Cylinder { f: g, r } if g.z.cross(pull).norm() * size <= tol.merge => {
                round(g, *r, 0.0, side, pull, neutral, sin / cos)
            }
            Surface::Cone { f: g, sin: s, cos: c } if g.z.cross(pull).norm() * size <= tol.merge => {
                round(g, 0.0, s / c, side, pull, neutral, sin / cos)
            }
            _ => return Err(Refusal::Unsupported("the draft of a face that is neither flat nor round about the pull".to_string())),
        };
        all.push((i, Change::To(to)));
    }
    change(body, &all)
}

/// The drafted form of a round face, of radius `r` at its frame's origin and wider by `grows` for each step along its z.
fn round(g: &Frame, r: f64, grows: f64, side: f64, pull: V3, neutral: V3, tan: f64) -> Surface {
    let z = (neutral - g.o).dot(g.z);
    let r = r + grows * z;
    let f = Frame::toward(g.o + g.z * z, pull, g.x);
    // An outside that looks along the pull is the side of what narrows that way.
    let slope = -side * tan;
    if slope == 0.0 {
        return Surface::Cylinder { f, r };
    }
    let high = 0.5 * r / slope.abs();
    Surface::cone(&f, r, r + slope * high, high)
}
