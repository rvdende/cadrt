// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::{arc, circle, extrude, invalid, line, polygon, rectangle, revolve, Made, Wire};
use brep::Body;
use geom::{v2, Frame};
use std::f64::consts::{FRAC_PI_2, PI};

/// The box from the frame's origin to `size` along its axes.
pub fn block(f: &Frame, size: [f64; 3]) -> Made<Body> {
    if size.iter().any(|s| !(*s > 0.0)) {
        return invalid("a side is not above nought");
    }
    let [a, b, c] = size;
    extrude(&Wire::on(f, vec![rectangle(v2(0.0, 0.0), v2(a, b))])?, f.z * c)
}

/// The cylinder that stands on the frame's xy plane about its z.
pub fn cylinder(f: &Frame, radius: f64, height: f64) -> Made<Body> {
    if !(radius > 0.0 && height > 0.0) {
        return invalid("the cylinder has no inside");
    }
    extrude(&Wire::on(f, vec![circle(v2(0.0, 0.0), radius)])?, f.z * height)
}

/// The plane through the frame's z and x, whose y is the frame's z.
fn meridian(f: &Frame) -> Frame {
    Frame { o: f.o, x: f.x, y: f.z, z: -f.y }
}

/// The frustum with these radii at the frame's xy plane and `height` above it.
pub fn cone(f: &Frame, bottom: f64, top: f64, height: f64) -> Made<Body> {
    if !(bottom >= 0.0 && top >= 0.0 && bottom + top > 0.0 && height > 0.0) {
        return invalid("the cone has no inside");
    }
    let m = meridian(f);
    let mut corners = vec![v2(0.0, 0.0)];
    for (r, z) in [(bottom, 0.0), (top, height)] {
        if r > 0.0 {
            corners.push(v2(r, z));
        }
    }
    corners.push(v2(0.0, height));
    revolve(&Wire::on(&m, vec![polygon(&corners)])?, f, 2.0 * PI)
}

pub fn ball(f: &Frame, radius: f64) -> Made<Body> {
    if !(radius > 0.0) {
        return invalid("the radius is not above nought");
    }
    let m = meridian(f);
    let half = vec![
        arc(v2(0.0, 0.0), radius, -FRAC_PI_2, PI),
        line(v2(0.0, radius), v2(0.0, -radius)),
    ];
    revolve(&Wire::on(&m, vec![half])?, f, 2.0 * PI)
}

/// The ring whose tube of radius `minor` runs round the frame's z at `major` from it. A tube that reaches the axis or
/// past it fills what it goes round.
pub fn torus(f: &Frame, major: f64, minor: f64) -> Made<Body> {
    if !(minor > 0.0 && major > 0.0) {
        return invalid("a radius of the torus is not above nought");
    }
    let m = meridian(f);
    let tube = v2(major, 0.0);
    if major > minor {
        return revolve(&Wire::on(&m, vec![circle(tube, minor)])?, f, 2.0 * PI);
    }
    // The part of the tube's circle on the near side of the axis, closed by the axis.
    let up = ((minor - major) * (minor + major)).sqrt();
    let turn = up.atan2(-major);
    let mut half = vec![arc(tube, minor, -turn, 2.0 * turn)];
    if up > 0.0 {
        half.push(line(v2(0.0, up), v2(0.0, -up)));
    }
    revolve(&Wire::on(&m, vec![half])?, f, 2.0 * PI)
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::{v3, V3};

    #[test]
    fn close() {
        let f = Frame::toward(v3(1.0, 2.0, 3.0), v3(1.0, 2.0, 2.0), V3::X);
        let faces = |b: Made<Body>| {
            let b = b.unwrap();
            // Each face's inside point looks out.
            (b.faces().len(), b.edges().len(), b.vertices().len())
        };
        assert_eq!(faces(block(&f, [1.0, 2.0, 3.0])), (6, 12, 8));
        assert_eq!(faces(cylinder(&f, 1.0, 3.0)), (3, 2, 2));
        assert_eq!(faces(cone(&f, 2.0, 1.0, 3.0)), (3, 2, 2));
        assert_eq!(faces(cone(&f, 2.0, 0.0, 3.0)), (2, 1, 1));
        assert_eq!(faces(ball(&f, 2.0)), (1, 0, 0));
        assert_eq!(faces(torus(&f, 3.0, 1.0)), (2, 2, 2));
        assert_eq!(faces(torus(&f, 1.0, 2.0)), (1, 0, 0));
        assert!(torus(&f, 1.0, -2.0).is_err());
    }
}
