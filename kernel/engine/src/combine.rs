// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::{build, Solid};
use brep::{Body, Made, Parts};
use geom::Bounds;
use numeric::Tol;

/// The points for which `rule` holds of what solids they are in.
pub fn combine(bodies: &[&Body], rule: &dyn Fn(&[bool]) -> bool) -> Made<Body> {
    let all = Body::together(bodies);
    let bounds = bodies.iter().fold(Bounds::EMPTY, |b, x| b.join(&x.bounds()));
    let tol = Tol::of(bounds.diagonal(), bounds.reach());
    let parts = Parts { vertices: all.vertices().to_vec(), edges: all.edges().to_vec(), faces: all.faces().to_vec() };
    let group: Vec<usize> = bodies.iter().enumerate().flat_map(|(i, b)| vec![i; b.faces().len()]).collect();
    let solids: Vec<Solid> = bodies.iter().map(|b| Solid::new(b, tol)).collect();
    build(&parts, &group, tol, &|p, n| {
        let sides: Vec<[bool; 2]> = solids.iter().map(|s| s.sides(p, n)).collect();
        [0, 1].map(|k| rule(&sides.iter().map(|s| s[k]).collect::<Vec<bool>>()))
    })
}

/// The points of any of them.
pub fn join(bodies: &[&Body]) -> Made<Body> {
    combine(bodies, &|i| i.iter().any(|&x| x))
}

/// The points of all of them.
pub fn common(bodies: &[&Body]) -> Made<Body> {
    combine(bodies, &|i| i.iter().all(|&x| x))
}

/// The first without the others.
pub fn cut(body: &Body, tools: &[&Body]) -> Made<Body> {
    let mut all = vec![body];
    for t in tools {
        all.push(t);
    }
    combine(&all, &|i| i[0] && !i[1..].iter().any(|&x| x))
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::{v3, Frame, V3};
    use make::*;
    use measure::mass;
    use std::f64::consts::PI;

    fn shape(b: &Body) -> (usize, usize, usize) {
        (b.faces().len(), b.edges().len(), b.vertices().len())
    }

    fn near(b: &Made<Body>, volume: f64) {
        let v = mass(b.as_ref().unwrap()).volume;
        assert!((v / volume - 1.0).abs() < 1e-9, "{v} for {volume}");
    }

    #[test]
    fn boxes() {
        let f = Frame::toward(v3(1.0, 2.0, 3.0), v3(1.0, 2.0, 2.0), V3::X);
        let a = block(&f, [2.0, 2.0, 2.0]).unwrap();
        // Corners that overlap.
        let b = block(&f.at(f.point(1.0, 1.0, 1.0)), [2.0, 2.0, 2.0]).unwrap();
        near(&join(&[&a, &b]), 15.0);
        near(&common(&[&a, &b]), 1.0);
        near(&cut(&a, &[&b]), 7.0);
        assert_eq!(shape(&cut(&a, &[&b]).unwrap()), (9, 21, 14));
        assert_eq!(shape(&common(&[&a, &b]).unwrap()), (6, 12, 8));
        // Side by side, sharing a whole face: one box.
        let c = block(&f.at(f.point(2.0, 0.0, 0.0)), [2.0, 2.0, 2.0]).unwrap();
        let u = join(&[&a, &c]);
        near(&u, 16.0);
        assert_eq!(shape(&u.unwrap()), (6, 12, 8));
        assert!(common(&[&a, &c]).unwrap().is_empty());
        near(&cut(&a, &[&c]), 8.0);
        // Touching along an edge only, and equal.
        let d = block(&f.at(f.point(2.0, 2.0, 0.0)), [2.0, 2.0, 2.0]).unwrap();
        near(&join(&[&a, &d]), 16.0);
        near(&join(&[&a, &a]), 8.0);
        near(&common(&[&a, &a]), 8.0);
        assert!(cut(&a, &[&a]).unwrap().is_empty());
        // A slot through, a void, a notch flush with two faces.
        let slot = block(&f.at(f.point(0.5, 0.5, -1.0)), [1.0, 1.0, 4.0]).unwrap();
        near(&cut(&a, &[&slot]), 6.0);
        let void = block(&f.at(f.point(0.5, 0.5, 0.5)), [1.0, 1.0, 1.0]).unwrap();
        near(&cut(&a, &[&void]), 7.0);
        assert_eq!(cut(&a, &[&void]).unwrap().shells().len(), 2);
        let notch = block(&f.at(f.point(1.0, 1.0, 0.0)), [1.0, 1.0, 2.0]).unwrap();
        near(&cut(&a, &[&notch]), 6.0);
        assert_eq!(shape(&cut(&a, &[&notch]).unwrap()), (8, 18, 12));
    }

    #[test]
    fn round_ones() {
        let f = Frame::toward(v3(1.0, 2.0, 3.0), v3(1.0, 2.0, 2.0), V3::X);
        let a = block(&f, [4.0, 4.0, 4.0]).unwrap();
        let hole = cylinder(&f.at(f.point(2.0, 2.0, -1.0)), 1.0, 6.0).unwrap();
        near(&cut(&a, &[&hole]), 64.0 - 4.0 * PI);
        assert_eq!(shape(&cut(&a, &[&hole]).unwrap()).0, 7);
        near(&common(&[&a, &hole]), 4.0 * PI);
        // Two equal cylinders square to each other: Steinmetz's solid.
        let g = Frame { o: f.point(-1.0, 2.0, 2.0), x: f.y, y: f.z, z: f.x };
        let across = cylinder(&g, 1.0, 6.0).unwrap();
        near(&common(&[&hole, &across]), 16.0 / 3.0);
        near(&join(&[&hole, &across]), 12.0 * PI - 16.0 / 3.0);
        // Half a ball, and a quarter ring.
        let b = ball(&f, 1.0).unwrap();
        near(&common(&[&a, &b]), PI / 6.0);
        let t = torus(&f, 2.0, 0.5).unwrap();
        near(&common(&[&a, &t]), 2.0 * PI * PI * 2.0 * 0.25 / 8.0);
        // Two balls, and a ball with a hole drilled through.
        let c = ball(&f.at(f.point(1.0, 0.0, 0.0)), 1.0).unwrap();
        near(&common(&[&b, &c]), PI * 5.0 / 12.0);
        let drill = cylinder(&f.at(f.point(0.0, 0.0, -2.0)), 0.6, 4.0).unwrap();
        near(&cut(&b, &[&drill]), 4.0 / 3.0 * PI * 0.8f64.powi(3));
        // A cylinder that touches the box's side from within.
        let touch = cylinder(&f.at(f.point(1.0, 2.0, -1.0)), 1.0, 6.0).unwrap();
        near(&cut(&a, &[&touch]), 64.0 - 4.0 * PI);
        near(&join(&[&a, &touch]), 64.0 + 2.0 * PI);
    }
}
