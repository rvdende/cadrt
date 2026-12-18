// SPDX-License-Identifier: MIT OR Apache-2.0
use brep::{Parts, Use};
use geom::{v3, Bounds, Frame, V3};
use shape::{Curve, Surface, TURN};

/// Adds as much of a surface as a box can hold, as a face whose edges are not inside the box.
pub fn cover(parts: &mut Parts, s: &Surface, within: &Bounds) {
    let loops = match s {
        Surface::Plane(f) => {
            let b = seen(f, within);
            let corners = [(b.lo.x, b.lo.y), (b.hi.x, b.lo.y), (b.hi.x, b.hi.y), (b.lo.x, b.hi.y)];
            let at: Vec<V3> = corners.iter().map(|&(x, y)| f.point(x, y, 0.0)).collect();
            let ends: Vec<usize> = at.iter().map(|&p| parts.vertex(p)).collect();
            let side = |i: usize| {
                let j = (i + 1) % 4;
                let (curve, range) = Curve::segment(at[i], at[j]);
                Use { edge: parts.edge(curve, range, [ends[i], ends[j]]), along: true }
            };
            vec![(0..4).map(side).collect()]
        }
        Surface::Cylinder { f, r } => {
            let b = seen(f, within);
            vec![ring(parts, f, b.lo.z, *r, true), ring(parts, f, b.hi.z, *r, false)]
        }
        Surface::Cone { f, sin, cos } => {
            let high = seen(f, within).hi.z;
            if high <= 0.0 {
                return;
            }
            vec![ring(parts, f, high, high * sin / cos, false)]
        }
        Surface::Sphere { .. } | Surface::Torus { .. } => Vec::new(),
        Surface::Spline(sheet) => {
            // The rectangle's sides in the order that keeps its inside to the left: the parameter that runs, the end of
            // the other one, and whether it rises.
            let sides = [(0, 0, true), (1, 1, true), (0, 1, false), (1, 0, false)];
            let mut runs = Vec::new();
            for (way, end, along) in sides {
                // What closes on itself has no sides there, and a side that is one point is none.
                if sheet.wraps[1 - way] || sheet.poles[1 - way][end].is_some() {
                    continue;
                }
                let c = sheet.s.iso(way, sheet.range(1 - way)[end]);
                let range = c.range();
                let from = parts.vertex(c.start());
                let to = if sheet.wraps[way] { from } else { parts.vertex(c.end()) };
                runs.push(Use { edge: parts.edge(Curve::spline(c), range, [from, to]), along });
            }
            if sheet.wraps[0] || sheet.wraps[1] {
                runs.into_iter().map(|u| vec![u]).collect()
            } else {
                vec![runs]
            }
        }
    };
    parts.face(s.clone(), false, loops);
}

/// The box's extent along a frame's axes.
fn seen(f: &Frame, b: &Bounds) -> Bounds {
    Bounds::of(&b.corners().map(|p| f.local(p)))
}

fn ring(parts: &mut Parts, f: &Frame, z: f64, r: f64, along: bool) -> Vec<Use> {
    let g = f.at(f.point(0.0, 0.0, z));
    let v = parts.vertex(g.point(r, 0.0, 0.0));
    vec![Use { edge: parts.edge(Curve::Circle { f: g, r }, [0.0, TURN], [v, v]), along }]
}

/// A box with room for what grows out of a solid: as large again on every side.
pub fn room(b: &Bounds) -> Bounds {
    let d = b.diagonal();
    Bounds { lo: b.lo - v3(d, d, d), hi: b.hi + v3(d, d, d) }
}
