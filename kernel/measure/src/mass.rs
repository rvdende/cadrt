// SPDX-License-Identifier: MIT OR Apache-2.0
use brep::{Body, Region};
use geom::{v2, v3, Affine, V2, V3};
use shape::{Curve, Surface, TURN};
use std::f64::consts::FRAC_PI_2;

/// A solid's volume, its boundary's area and its moments, of density 1.
#[derive(Clone, Copy, Debug)]
pub struct Mass {
    pub area: f64,
    pub volume: f64,
    pub centroid: V3,
    /// `∭ (|d|² I - d dᵀ)`, with `d` from the centroid, by rows.
    pub inertia: [[f64; 3]; 3],
}

/// The area, the volume, the three first moments and the second ones xx, yy, zz, xy, yz, zx.
const N: usize = 11;
type Sums = [f64; N];

/// The points of the rule used both ways. A quarter turn of a cosine is then exact to rounding, its error being
/// (π/2)^(2n+1) (n!)⁴ / ((2n+1) (2n)!³), below 2⁻⁵³ from n = 8 on; the moments have up to fourth powers of cosines, each
/// doubling the angle's reach, for which 16 suffice.
const POINTS: usize = 16;

/// Measures a solid by the theorems of Gauss, which turns the volume into an integral over each face, and Green, which
/// turns that into one along its loops.
pub fn mass(b: &Body) -> Mass {
    let o = b.bounds().middle();
    let o = if b.is_empty() { V3::ZERO } else { o };
    let here = b.moved(&Affine::shift(-o));
    let size = here.bounds().diagonal();
    let rule = numeric::quad::gauss(POINTS);
    let mut sum = [0.0; N];
    for i in 0..here.faces().len() {
        let s = face(&here.region(i), size, &rule);
        for k in 0..N {
            sum[k] += s[k];
        }
    }
    let [area, volume, x, y, z, xx, yy, zz, xy, yz, zx] = sum;
    if volume == 0.0 {
        return Mass { area, volume, centroid: o, inertia: [[0.0; 3]; 3] };
    }
    let c = v3(x, y, z) / volume;
    let (a, b, d) = (xx - volume * c.x * c.x, yy - volume * c.y * c.y, zz - volume * c.z * c.z);
    let (p, q, r) = (volume * c.x * c.y - xy, volume * c.y * c.z - yz, volume * c.z * c.x - zx);
    Mass { area, volume, centroid: o + c, inertia: [[b + d, p, r], [p, a + d, q], [r, q, a + b]] }
}

/// The area of one face.
pub fn area(r: &Region) -> f64 {
    face(r, r.bounds().diagonal(), &numeric::quad::gauss(POINTS))[0]
}

fn add(a: &mut Sums, b: &Sums, w: f64) {
    for k in 0..N {
        a[k] += b[k] * w;
    }
}

/// What is summed over the face's parameters: by the divergence theorem, `∭ x dV` is `∬ x² / 2 n_x dA`, and so on.
fn density(s: &Surface, q: V2) -> Sums {
    let j = s.patch(q.x, q.y, 1);
    let n = j.u.cross(j.v);
    let p = j.p;
    [
        n.norm(),
        p.dot(n) / 3.0,
        p.x * p.x * n.x / 2.0,
        p.y * p.y * n.y / 2.0,
        p.z * p.z * n.z / 2.0,
        p.x * p.x * p.x * n.x / 3.0,
        p.y * p.y * p.y * n.y / 3.0,
        p.z * p.z * p.z * n.z / 3.0,
        p.x * p.x * p.y * n.x / 2.0,
        p.y * p.y * p.z * n.y / 2.0,
        p.z * p.z * p.x * n.z / 2.0,
    ]
}

/// The rows that take the parameters to the pair (a, b) the face is summed in: a runs round it where it is a ring, and
/// the inner integral runs along b, from where b starts.
struct Rows {
    /// `a` and `b` by `u` and `v`, with determinant 1.
    a: [f64; 2],
    b: [f64; 2],
    low: f64,
    cyclic: bool,
    unit: [f64; 2],
}

impl Rows {
    /// The parameters for a pair: the rows' inverse, whose determinant is 1.
    fn at(&self, a: f64, b: f64) -> V2 {
        v2((a * self.b[1] - b * self.a[1]) * self.unit[0], (b * self.a[0] - a * self.b[0]) * self.unit[1])
    }
}

fn face(r: &Region, size: f64, rule: &[(f64, f64)]) -> Sums {
    let s = &r.chart.surface;
    let unit = s.periods().map(|p| p.unwrap_or(1.0));
    let mut high = 0.0;
    let rows = match r.chart.ring() {
        // The chart turns the ring over to keep its orientation; here a has to rise with b to its left.
        Some((turn, out, [low, top])) => {
            high = top;
            let det = turn[0] * out[1] - turn[1] * out[0];
            let both = s.periods()[0].is_some() && s.periods()[1].is_some();
            Rows { a: turn.map(|x| x * det), b: out, low, cyclic: both, unit }
        }
        None => {
            let upright = Rows { a: [1.0, 0.0], b: [0.0, 1.0], low: 0.0, cyclic: false, unit };
            match s {
                // The inner integral goes the way that has fewer spans to cross.
                Surface::Spline(s) if s.s.breaks(0).len() < s.s.breaks(1).len() => {
                    Rows { a: [0.0, 1.0], b: [-1.0, 0.0], low: -s.range(0)[1] / unit[0], ..upright }
                }
                Surface::Spline(s) => Rows { low: s.range(1)[0] / unit[1], ..upright },
                _ => upright,
            }
        }
    };
    // What rounding leaves of each sum, for a surface of the solid's size: half a unit for each point of the rule.
    let mut fine = [0.0; N];
    let powers = [2, 3, 4, 4, 4, 5, 5, 5, 5, 5, 5];
    for k in 0..N {
        fine[k] = size.powi(powers[k]) * 0.5 * POINTS as f64 * f64::EPSILON;
    }
    let mut sum = [0.0; N];
    for p in r.loops.iter().flatten() {
        let mut breaks = vec![p.range[0]];
        match &p.curve {
            Curve::Spline(c) => {
                for k in c.breaks() {
                    if k > p.range[0] && k < p.range[1] {
                        breaks.push(k);
                    }
                }
            }
            Curve::Line { .. } => {}
            _ => {
                let n = ((p.range[1] - p.range[0]) / FRAC_PI_2).ceil().max(1.0);
                for i in 1..n as usize {
                    breaks.push(p.range[0] + (p.range[1] - p.range[0]) * i as f64 / n);
                }
            }
        }
        breaks.push(p.range[1]);
        let guess = std::cell::Cell::new(None);
        let f = |t: f64| -> Sums {
            let j = p.curve.jet(t, 1);
            let q = s.invert(j[0], guess.get());
            guess.set(Some(q));
            let d = s.patch(q.x, q.y, 1);
            // The parameters' rates: the tangent in terms of S_u and S_v.
            let (e, g, h) = (d.u.norm2(), d.u.dot(d.v), d.v.norm2());
            let rate = numeric::solve::two(e, g, g, h, [j[1].dot(d.u), j[1].dot(d.v)]).unwrap_or([0.0, 0.0]);
            let da = rows.a[0] * rate[0] / rows.unit[0] + rows.a[1] * rate[1] / rows.unit[1];
            inward(s, &rows, q, -da, rule)
        };
        let part = path(&f, &breaks, &fine, rule);
        add(&mut sum, &part, if p.along { 1.0 } else { -1.0 });
    }
    for [x, y] in r.jumps() {
        let f = |t: f64| {
            let q = x.lerp(y, t);
            let d = y - x;
            inward(s, &rows, q, -(rows.a[0] * d.x / rows.unit[0] + rows.a[1] * d.y / rows.unit[1]), rule)
        };
        add(&mut sum, &path(&f, &[0.0, 1.0], &fine, rule), 1.0);
    }
    // The loops were taken as the outside sees them: from the surface's own side they run the other way round.
    let turned = if r.flip { -1.0 } else { 1.0 };
    let mut out = sum.map(|x| x * turned);
    if r.base() != 0.0 {
        // The whole of a closed surface besides.
        let mut breaks = vec![0.0, 0.25, 0.5, 0.75, 1.0];
        if let Surface::Spline(sheet) = s {
            let way = if rows.b[1] != 0.0 { 0 } else { 1 };
            let [lo, hi] = sheet.range(way);
            breaks = sheet.s.breaks(way).iter().map(|k| (k - lo) / (hi - lo)).collect();
        }
        let start = match s {
            Surface::Spline(sheet) => {
                let q = v2(sheet.range(0)[0], sheet.range(1)[0]);
                rows.a[0] * q.x / unit[0] + rows.a[1] * q.y / unit[1]
            }
            _ => 0.0,
        };
        // Where a runs against the parameter, its start is the parameter's, and it runs back from there.
        let sign = if rows.a[0] + rows.a[1] > 0.0 { 1.0 } else { -1.0 };
        let f = |t: f64| column(s, &rows, start + sign * t, high, 1.0, rule);
        add(&mut out, &path(&f, &breaks, &fine, rule), r.base());
    }
    for k in 1..N {
        out[k] *= turned;
    }
    out
}

/// `w` times the integral of the density along b, from where b starts to a point of the parameters.
fn inward(s: &Surface, r: &Rows, q: V2, w: f64, rule: &[(f64, f64)]) -> Sums {
    let x = v2(q.x / r.unit[0], q.y / r.unit[1]);
    let a = r.a[0] * x.x + r.a[1] * x.y;
    let mut b = r.b[0] * x.x + r.b[1] * x.y;
    if r.cyclic {
        b -= (b - r.low).floor();
    }
    column(s, r, a, b, w, rule)
}

/// The same to the point of the pair (a, b).
fn column(s: &Surface, r: &Rows, a: f64, b: f64, w: f64, rule: &[(f64, f64)]) -> Sums {
    let mut out = [0.0; N];
    if w == 0.0 {
        return out;
    }
    let mut breaks = vec![r.low];
    match s {
        // The spline's own knots along the way that b runs.
        Surface::Spline(sheet) => {
            let way = if r.b[1] != 0.0 { 1 } else { 0 };
            for k in sheet.s.breaks(way) {
                for shift in [0.0, 1.0] {
                    let k = k / r.unit[way] * r.b[way] + if r.cyclic { shift } else { 0.0 };
                    if k > r.low && k < b {
                        breaks.push(k);
                    }
                }
            }
        }
        Surface::Sphere { .. } | Surface::Torus { .. } => {
            let angle = if r.cyclic { TURN } else { 1.0 };
            let n = ((b - r.low) * angle / FRAC_PI_2).ceil().max(1.0);
            for i in 1..n as usize {
                breaks.push(r.low + (b - r.low) * i as f64 / n);
            }
        }
        _ => {}
    }
    breaks.push(b);
    breaks.sort_by(|a, b| a.total_cmp(b));
    let area = r.unit[0] * r.unit[1];
    // A point below the start, as on a plane, is summed back.
    let (first, last) = (r.low, b);
    let turned = if last < first { -1.0 } else { 1.0 };
    for k in breaks.windows(2) {
        let h = k[1] - k[0];
        if h > 0.0 {
            for &(y, wy) in rule {
                add(&mut out, &density(s, r.at(a, k[0] + h * y)), wy * h * w * area * turned);
            }
        }
    }
    out
}

/// The integral over the breaks, each stretch halved until the rule agrees with itself to what rounding leaves.
fn path(f: &dyn Fn(f64) -> Sums, breaks: &[f64], fine: &Sums, rule: &[(f64, f64)]) -> Sums {
    let sum = |a: f64, b: f64| {
        let mut out = [0.0; N];
        for &(x, w) in rule {
            add(&mut out, &f(a + (b - a) * x), w * (b - a));
        }
        out
    };
    let mut total = [0.0; N];
    let least = (breaks[breaks.len() - 1] - breaks[0]).abs() * f64::EPSILON.sqrt();
    for w in breaks.windows(2) {
        let mut todo = vec![(w[0], w[1], sum(w[0], w[1]))];
        while let Some((a, b, whole)) = todo.pop() {
            let mid = 0.5 * (a + b);
            let (x, y) = (sum(a, mid), sum(mid, b));
            let good = (0..N).all(|k| (x[k] + y[k] - whole[k]).abs() <= fine[k]);
            if good || (b - a).abs() <= least {
                add(&mut total, &x, 1.0);
                add(&mut total, &y, 1.0);
            } else {
                todo.push((a, mid, x));
                todo.push((mid, b, y));
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::Frame;
    use make::{ball, block, cone, cylinder, extrude, line, loft, polygon, revolve, screw, spline, torus, Made, Wire};
    use std::f64::consts::PI;

    fn check(b: Made<Body>, volume: f64, area: f64, centre: V3) {
        let m = mass(&b.unwrap());
        assert!((m.volume / volume - 1.0).abs() < 1e-12, "{} for {volume}", m.volume);
        assert!((m.area / area - 1.0).abs() < 1e-12, "{} for {area}", m.area);
        assert!(m.centroid.dist(centre) < 1e-11, "{:?} for {centre:?}", m.centroid);
    }

    #[test]
    fn primitives() {
        let f = Frame::toward(v3(1.0, 2.0, 3.0), v3(1.0, 2.0, 2.0), V3::X);
        check(block(&f, [1.0, 2.0, 3.0]), 6.0, 22.0, f.point(0.5, 1.0, 1.5));
        check(cylinder(&f, 2.0, 3.0), 12.0 * PI, 20.0 * PI, f.point(0.0, 0.0, 1.5));
        check(cone(&f, 3.0, 0.0, 4.0), 12.0 * PI, 24.0 * PI, f.point(0.0, 0.0, 1.0));
        check(ball(&f, 2.0), 32.0 / 3.0 * PI, 16.0 * PI, f.o);
        check(torus(&f, 5.0, 2.0), 40.0 * PI * PI, 40.0 * PI * PI, f.o);
        let b = mass(&ball(&f, 2.0).unwrap());
        for i in 0..3 {
            for j in 0..3 {
                let want = if i == j { 0.4 * b.volume * 4.0 } else { 0.0 };
                assert!((b.inertia[i][j] - want).abs() < 1e-11);
            }
        }
    }

    #[test]
    fn sweeps() {
        let f = Frame::toward(v3(1.0, 2.0, 3.0), v3(1.0, 2.0, 2.0), V3::X);
        let m = Frame { o: f.o, x: f.x, y: f.z, z: -f.y };
        let w = Wire::on(&m, vec![polygon(&[v2(5.0, 0.0), v2(6.0, 0.0), v2(6.0, 1.0), v2(5.0, 1.0)])]).unwrap();
        assert!((make::area(&w.loops, w.frame.z) - 1.0).abs() < 1e-14);
        // Pappus.
        let q = mass(&revolve(&w, &f, PI / 2.0).unwrap());
        assert!((q.volume - 5.5 * PI / 2.0).abs() < 1e-12);
        assert!((q.area - (2.0 + PI / 2.0 * 22.0)).abs() < 1e-12);
        let s = mass(&screw(&w, &f, 0.5, 4.0 * PI).unwrap());
        assert!((s.volume / (5.5 * 4.0 * PI) - 1.0).abs() < 1e-9, "{}", s.volume / (5.5 * 4.0 * PI));
        // A spline's whole turn and a quarter, with a pole: z = x - x²/2, ∫ 2π x z dx = 2π (8/3 - 2).
        let c = nurbs::BCurve::bezier([v2(0.0, 0.0), v2(1.0, 1.0), v2(2.0, 0.0)].map(|p| nurbs::lift(p.flat(), 1.0)).to_vec());
        let mut l = spline(&c);
        l.push(line(v2(2.0, 0.0), v2(0.0, 0.0)));
        let cap = Wire::on(&m, vec![l]).unwrap();
        for part in [1.0, 0.25] {
            let d = mass(&revolve(&cap, &f, 2.0 * PI * part).unwrap());
            let want = 2.0 * PI * (8.0 / 3.0 - 2.0) * part;
            assert!((d.volume / want - 1.0).abs() < 1e-12, "{part}: {} for {want}", d.volume);
        }
        // A ball as one spline, with a pole at each end and no edges.
        let half = make::arc(v2(0.0, 0.0), 2.0, -PI / 2.0, PI);
        let (arc, _) = half.curve.moved(&Affine::onto(&m));
        let skin = shape::revolved(&arc.to_spline(half.range[0], half.range[1]), &f, 0.0, TURN);
        let face = brep::Face { surface: Surface::spline(skin), flip: false, loops: vec![] };
        let b = mass(&Body::new(vec![], vec![], vec![face]).unwrap());
        assert!((b.volume / (32.0 / 3.0 * PI) - 1.0).abs() < 1e-12, "{}", b.volume);
        assert!((b.area / (16.0 * PI) - 1.0).abs() < 1e-12, "{}", b.area);
        // Ruled: a square to a smaller one.
        let sq = |k: f64, z: f64| {
            let g = f.at(f.point(0.0, 0.0, z));
            Wire::on(&g, vec![polygon(&[v2(-k, -k), v2(k, -k), v2(k, k), v2(-k, k)])]).unwrap()
        };
        let l = mass(&loft(&sq(1.0, 0.0), &sq(0.5, 3.0)).unwrap());
        assert!((l.volume - 4.0 * (1.0 + 0.5 + 0.25)).abs() < 1e-12);
        // A lemon and an apple: the tube's circle past the axis.
        let t = mass(&torus(&f, 1.0, 2.0).unwrap());
        let (u, a) = (3.0f64.sqrt(), 2.0 * PI / 3.0);
        let want = 2.0 * PI * (2.0 * u * u * u / 3.0 + a * 4.0 + u);
        assert!((t.volume - want).abs() < 1e-12 * want, "{} for {want}", t.volume);
        // A plate with a hole, an island in the hole, and another plate beside them, drawn either way round.
        let disc = |x: f64, r: f64| make::circle(v2(x, 0.0), r);
        let turned = vec![make::arc(v2(0.0, 0.0), 2.0, 1.0, -TURN)];
        let w = Wire::on(&m, vec![disc(0.0, 1.0), turned, disc(0.0, 3.0), disc(7.0, 1.0)]).unwrap();
        assert_eq!(w.outer, [0, 2, 2, 3]);
        let e = mass(&extrude(&w, m.vector(1.0, 0.0, -2.0)).unwrap());
        assert!((e.volume - 14.0 * PI).abs() < 1e-12 * e.volume, "{}", e.volume);
    }
}
