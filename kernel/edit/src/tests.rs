// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::{delete, draft, move_faces, push};
use geom::{v3, Affine, Frame, V3};
use measure::mass;

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-12 * b.abs(), "{a} {b}");
}

#[test]
fn blocks() {
    let f = Frame::toward(v3(1.0, 2.0, 3.0), v3(1.0, 2.0, 2.0), V3::X);
    let b = make::block(&f, [4.0, 3.0, 2.0]).unwrap();
    let top = b.face_at(f.point(2.0, 1.5, 2.0)).unwrap();
    near(mass(&move_faces(&b, &[top], &Affine::shift(f.z)).unwrap()).volume, 36.0);
    near(mass(&push(&b, &[(top, -1.0)]).unwrap()).volume, 12.0);
    let all: Vec<(usize, f64)> = (0..6).map(|i| (i, 0.5)).collect();
    near(mass(&push(&b, &all).unwrap()).volume, 60.0);
    // Four sides that meet before they reach the top: a hipped roof.
    let sides: Vec<usize> = (0..6).filter(|&i| i != top && b.faces()[i].surface.normal(geom::v2(0.0, 0.0)).dot(f.z).abs() < 0.5).collect();
    let roof = draft(&b, &sides, 45f64.to_radians(), f.z, f.o).unwrap();
    assert_eq!(roof.faces().len(), 5);
    near(mass(&roof).volume, 1.5 * 1.5 * 1.0 + 4.0 / 3.0 * 1.5 * 1.5 * 1.5);
}

#[test]
fn drilled() {
    let b = make::block(&Frame::WORLD, [4.0, 4.0, 2.0]).unwrap();
    let hole = make::cylinder(&Frame::WORLD.at(v3(2.0, 2.0, -1.0)), 1.0, 4.0).unwrap();
    let d = engine::cut(&b, &[&hole]).unwrap();
    let wall = d.face_at(v3(3.0, 2.0, 1.0)).unwrap();
    near(mass(&delete(&d, &[wall]).unwrap()).volume, 32.0);
    near(mass(&push(&d, &[(wall, -0.5)]).unwrap()).volume, 32.0 - 4.5 * std::f64::consts::PI);
    // An end moved back across the hole.
    let end = d.face_at(v3(4.0, 0.5, 1.0)).unwrap();
    near(mass(&move_faces(&d, &[end], &Affine::shift(v3(-2.0, 0.0, 0.0))).unwrap()).volume, 16.0 - std::f64::consts::PI);
}
