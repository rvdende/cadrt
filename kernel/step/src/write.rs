// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::lumps;
use brep::{Body, Face};
use geom::{Frame, V3};
use nurbs::{BCurve, BSurface, H};
use shape::{Curve, Surface};
use std::fmt::Write;

/// The file's records, numbered as they are made.
struct File {
    text: String,
    last: usize,
}

/// The solid as a STEP file, in millimetres.
pub fn write(b: &Body, name: &str) -> String {
    let mut f = File { text: String::new(), last: 0 };
    let name = clean(name);
    let product = head(&mut f, &name);
    let units = f.add("( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) )");
    let angle = f.add("( NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.) )");
    let solid = f.add("( NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT() )");
    let near = f.add(&format!(
        "UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE({}),#{units},'distance_accuracy_value','')",
        real(b.tol().merge)
    ));
    let context = f.add(&format!(
        "( GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{near})) \
         GLOBAL_UNIT_ASSIGNED_CONTEXT((#{units},#{angle},#{solid})) REPRESENTATION_CONTEXT('','') )"
    ));
    let origin = f.placement(&Frame::WORLD);
    let mut items = vec![origin];
    let vertices: Vec<usize> = b
        .vertices()
        .iter()
        .map(|&p| {
            let p = f.point(p);
            f.add(&format!("VERTEX_POINT('',#{p})"))
        })
        .collect();
    let edges: Vec<usize> = b
        .edges()
        .iter()
        .map(|e| {
            let c = f.curve(&e.curve, e.range);
            f.add(&format!("EDGE_CURVE('',#{},#{},#{c},.T.)", vertices[e.ends[0]], vertices[e.ends[1]]))
        })
        .collect();
    let faces: Vec<usize> = (0..b.faces().len()).map(|i| f.face(b, i, &edges)).collect();
    let shell = |f: &mut File, list: &[usize]| {
        let list = refs(&list.iter().map(|&i| faces[i]).collect::<Vec<usize>>());
        f.add(&format!("CLOSED_SHELL('',{list})"))
    };
    for l in lumps(b) {
        let outer = shell(&mut f, &l.outer);
        let item = if l.voids.is_empty() {
            f.add(&format!("MANIFOLD_SOLID_BREP('{name}',#{outer})"))
        } else {
            let voids: Vec<usize> = l
                .voids
                .iter()
                .map(|v| {
                    let s = shell(&mut f, v);
                    f.add(&format!("ORIENTED_CLOSED_SHELL('',*,#{s},.T.)"))
                })
                .collect();
            f.add(&format!("BREP_WITH_VOIDS('{name}',#{outer},{})", refs(&voids)))
        };
        items.push(item);
    }
    let shape = f.add(&format!("ADVANCED_BREP_SHAPE_REPRESENTATION('{name}',{},#{context})", refs(&items)));
    f.add(&format!("SHAPE_DEFINITION_REPRESENTATION(#{product},#{shape})"));
    format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('{name}','',(''),(''),'cadrt','cadrt','');\n\
         FILE_SCHEMA(('AUTOMOTIVE_DESIGN {{ 1 0 10303 214 1 1 1 1 }}'));\nENDSEC;\nDATA;\n{}ENDSEC;\nEND-ISO-10303-21;\n",
        f.text
    )
}

/// The records that say what product the shape is of.
fn head(f: &mut File, name: &str) -> usize {
    let app = f.add("APPLICATION_CONTEXT('core data for automotive mechanical design processes')");
    f.add(&format!("APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#{app})"));
    let context = f.add(&format!("PRODUCT_CONTEXT('',#{app},'mechanical')"));
    let product = f.add(&format!("PRODUCT('{name}','{name}','',(#{context}))"));
    f.add(&format!("PRODUCT_RELATED_PRODUCT_CATEGORY('part',$,(#{product}))"));
    let formation = f.add(&format!("PRODUCT_DEFINITION_FORMATION('','',#{product})"));
    let stage = f.add(&format!("PRODUCT_DEFINITION_CONTEXT('part definition',#{app},'design')"));
    let definition = f.add(&format!("PRODUCT_DEFINITION('design','',#{formation},#{stage})"));
    f.add(&format!("PRODUCT_DEFINITION_SHAPE('','',#{definition})"))
}

impl File {
    fn add(&mut self, record: &str) -> usize {
        self.last += 1;
        let _ = writeln!(self.text, "#{}={record};", self.last);
        self.last
    }

    fn point(&mut self, p: V3) -> usize {
        self.add(&format!("CARTESIAN_POINT('',({},{},{}))", real(p.x), real(p.y), real(p.z)))
    }

    fn direction(&mut self, d: V3) -> usize {
        self.add(&format!("DIRECTION('',({},{},{}))", real(d.x), real(d.y), real(d.z)))
    }

    fn placement(&mut self, g: &Frame) -> usize {
        let (o, z, x) = (self.point(g.o), self.direction(g.z), self.direction(g.x));
        self.add(&format!("AXIS2_PLACEMENT_3D('',#{o},#{z},#{x})"))
    }

    fn curve(&mut self, c: &Curve, range: [f64; 2]) -> usize {
        match c {
            Curve::Line { o, d } => {
                let (o, d) = (self.point(*o), self.direction(*d));
                let v = self.add(&format!("VECTOR('',#{d},1.)"));
                self.add(&format!("LINE('',#{o},#{v})"))
            }
            Curve::Circle { f, r } => {
                let g = self.placement(f);
                self.add(&format!("CIRCLE('',#{g},{})", real(*r)))
            }
            Curve::Ellipse { f, a, b } => {
                let g = self.placement(f);
                self.add(&format!("ELLIPSE('',#{g},{},{})", real(*a), real(*b)))
            }
            // Only the edge's own stretch, so that a reader need not find where on the curve it lies.
            Curve::Spline(s) => {
                let s = if range == s.range() { s.clamp() } else { s.between(range[0], range[1]) };
                self.spline_curve(&s)
            }
        }
    }

    fn spline_curve(&mut self, c: &BCurve) -> usize {
        let points = self.net(&c.points);
        let (copies, knots) = knots(&c.knots, c.degree);
        let head = format!("{},{}", c.degree, refs(&points));
        if c.is_polynomial() {
            return self.add(&format!(
                "B_SPLINE_CURVE_WITH_KNOTS('',{head},.UNSPECIFIED.,.F.,.F.,{copies},{knots},.UNSPECIFIED.)"
            ));
        }
        self.add(&format!(
            "( BOUNDED_CURVE() B_SPLINE_CURVE({head},.UNSPECIFIED.,.F.,.F.) \
             B_SPLINE_CURVE_WITH_KNOTS({copies},{knots},.UNSPECIFIED.) CURVE() GEOMETRIC_REPRESENTATION_ITEM() \
             RATIONAL_B_SPLINE_CURVE({}) REPRESENTATION_ITEM('') )",
            reals(c.points.iter().map(|h| h[3]))
        ))
    }

    fn net(&mut self, points: &[H]) -> Vec<usize> {
        points.iter().map(|&h| self.point(nurbs::drop(h))).collect()
    }

    fn surface(&mut self, s: &Surface) -> usize {
        match s {
            Surface::Plane(f) => {
                let g = self.placement(f);
                self.add(&format!("PLANE('',#{g})"))
            }
            Surface::Cylinder { f, r } => {
                let g = self.placement(f);
                self.add(&format!("CYLINDRICAL_SURFACE('',#{g},{})", real(*r)))
            }
            // Placed at the apex, where its radius is nought.
            Surface::Cone { f, sin, cos } => {
                let g = self.placement(f);
                self.add(&format!("CONICAL_SURFACE('',#{g},0.,{})", real(sin.atan2(*cos))))
            }
            Surface::Sphere { f, r } => {
                let g = self.placement(f);
                self.add(&format!("SPHERICAL_SURFACE('',#{g},{})", real(*r)))
            }
            Surface::Torus { f, major, minor } => {
                let g = self.placement(f);
                if *major >= *minor {
                    return self.add(&format!("TOROIDAL_SURFACE('',#{g},{},{})", real(*major), real(*minor)));
                }
                // The tube crosses its axis: its part on the near side of it, or on the far side.
                let outer = if *major >= 0.0 { ".T." } else { ".F." };
                self.add(&format!(
                    "DEGENERATE_TOROIDAL_SURFACE('',#{g},{},{},{outer})",
                    real(major.abs()),
                    real(*minor)
                ))
            }
            Surface::Spline(sheet) => self.spline_surface(&sheet.s),
        }
    }

    fn spline_surface(&mut self, s: &BSurface) -> usize {
        let points = self.net(&s.points);
        let rows: Vec<String> = points.chunks(s.size[1]).map(refs).collect();
        let (cu, ku) = knots(&s.knots[0], s.degree[0]);
        let (cv, kv) = knots(&s.knots[1], s.degree[1]);
        let head = format!("{},{},({})", s.degree[0], s.degree[1], rows.join(","));
        if s.points.iter().all(|h| h[3] == s.points[0][3]) {
            return self.add(&format!(
                "B_SPLINE_SURFACE_WITH_KNOTS('',{head},.UNSPECIFIED.,.F.,.F.,.F.,{cu},{cv},{ku},{kv},.UNSPECIFIED.)"
            ));
        }
        let weights: Vec<String> = s.points.chunks(s.size[1]).map(|r| reals(r.iter().map(|h| h[3]))).collect();
        self.add(&format!(
            "( BOUNDED_SURFACE() B_SPLINE_SURFACE({head},.UNSPECIFIED.,.F.,.F.,.F.) \
             B_SPLINE_SURFACE_WITH_KNOTS({cu},{cv},{ku},{kv},.UNSPECIFIED.) GEOMETRIC_REPRESENTATION_ITEM() \
             RATIONAL_B_SPLINE_SURFACE(({})) REPRESENTATION_ITEM('') SURFACE() )",
            weights.join(",")
        ))
    }

    fn face(&mut self, b: &Body, i: usize, edges: &[usize]) -> usize {
        let Face { surface, flip, loops } = &b.faces()[i];
        // A ball is turned as its chart is, so that no edge passes a pole.
        let turned = if loops.is_empty() { None } else { Some(b.region(i).chart.surface) };
        let surface = match (surface, &turned) {
            (Surface::Sphere { .. }, Some(s)) => s,
            _ => surface,
        };
        let s = self.surface(surface);
        let mut bounds = Vec::new();
        for l in loops {
            let uses: Vec<usize> = l
                .iter()
                .map(|u| self.add(&format!("ORIENTED_EDGE('',*,*,#{},{})", edges[u.edge], truth(u.along))))
                .collect();
            let l = self.add(&format!("EDGE_LOOP('',{})", refs(&uses)));
            bounds.push(self.add(&format!("FACE_BOUND('',#{l},.T.)")));
        }
        if let (true, Surface::Torus { f, major, minor }, Some(tip)) = (loops.is_empty(), surface, surface.tip()) {
            // A tube that crosses its axis is bounded by its two points on it: an arc between them, run there and back.
            let c = Curve::Circle { f: Frame { o: f.o + f.x * *major, x: f.x, y: f.z, z: -f.y }, r: *minor };
            let ends = [-tip, tip].map(|t| {
                let p = self.point(c.point(t));
                self.add(&format!("VERTEX_POINT('',#{p})"))
            });
            let arc = self.curve(&c, [-tip, tip]);
            let e = self.add(&format!("EDGE_CURVE('',#{},#{},#{arc},.T.)", ends[0], ends[1]));
            let uses = [".T.", ".F."].map(|way| self.add(&format!("ORIENTED_EDGE('',*,*,#{e},{way})")));
            let l = self.add(&format!("EDGE_LOOP('',{})", refs(&uses)));
            bounds.push(self.add(&format!("FACE_BOUND('',#{l},.T.)")));
        } else if loops.is_empty() {
            // A face bounded by nothing has to be told so by a point of it.
            let r = b.region(i);
            let p = match surface {
                Surface::Sphere { f, r } => f.o + f.z * *r,
                _ => r.surface.point(r.inner()),
            };
            let p = self.point(p);
            let v = self.add(&format!("VERTEX_POINT('',#{p})"));
            let l = self.add(&format!("VERTEX_LOOP('',#{v})"));
            bounds.push(self.add(&format!("FACE_BOUND('',#{l},.T.)")));
        }
        // Past the axis a tube's circles run the other way round, and the format's normal there looks in.
        let inward = matches!(surface, Surface::Torus { major, .. } if *major < 0.0);
        self.add(&format!("ADVANCED_FACE('',{},#{s},{})", refs(&bounds), truth(*flip == inward)))
    }
}

/// Multiplicities and knots. The outer knots bear on nothing beyond what makes an end a point of the net.
fn knots(all: &[f64], degree: usize) -> (String, String) {
    let mut copies: Vec<usize> = Vec::new();
    let mut values: Vec<f64> = Vec::new();
    for &k in all {
        if values.last() == Some(&k) {
            if let Some(n) = copies.last_mut() {
                *n = (*n + 1).min(degree + 1);
            }
        } else {
            values.push(k);
            copies.push(1);
        }
    }
    let copies: Vec<String> = copies.iter().map(|n| n.to_string()).collect();
    (format!("({})", copies.join(",")), reals(values.into_iter()))
}

fn truth(x: bool) -> &'static str {
    if x { ".T." } else { ".F." }
}

fn refs(list: &[usize]) -> String {
    let all: Vec<String> = list.iter().map(|i| format!("#{i}")).collect();
    format!("({})", all.join(","))
}

fn reals(list: impl Iterator<Item = f64>) -> String {
    let all: Vec<String> = list.map(real).collect();
    format!("({})", all.join(","))
}

/// The shortest number that reads back as the same double, with the point that the format asks for.
pub fn real(x: f64) -> String {
    let s = format!("{x:?}");
    match s.split_once('e') {
        Some((m, e)) if m.contains('.') => format!("{m}E{e}"),
        Some((m, e)) => format!("{m}.E{e}"),
        None => match s.strip_suffix(".0") {
            Some(whole) => format!("{whole}."),
            None => s,
        },
    }
}

/// A name without what would end a string in the file.
fn clean(name: &str) -> String {
    name.chars().filter(|c| c.is_ascii() && !c.is_ascii_control() && *c != '\'' && *c != '\\').collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::v3;

    #[test]
    fn numbers() {
        for (x, s) in [(1.0, "1."), (0.1, "0.1"), (1e-7, "1.E-7"), (-2.5e-9, "-2.5E-9"), (1e22, "1.E22"), (0.0, "0.")] {
            assert_eq!(real(x), s);
        }
    }

    /// Files for the bench's own reader, in the folder that CADRT_OUT names: each called by its volume and area.
    #[test]
    fn files() {
        let Ok(dir) = std::env::var("CADRT_OUT") else { return };
        let f = Frame::toward(v3(1.0, 2.0, 3.0), v3(1.0, 2.0, 2.0), V3::X);
        let a = make::block(&f, [4.0, 4.0, 4.0]).unwrap();
        let drill = make::cylinder(&f.at(f.point(2.0, 2.0, -1.0)), 1.0, 6.0).unwrap();
        let g = Frame { o: f.point(-1.0, 2.0, 2.0), x: f.y, y: f.z, z: f.x };
        let across = make::cylinder(&g, 1.0, 6.0).unwrap();
        let ball = make::ball(&f, 2.0).unwrap();
        let torus = make::torus(&f, 3.0, 1.0).unwrap();
        let cone = make::cone(&f, 3.0, 0.0, 4.0).unwrap();
        let thin = make::cylinder(&f.at(f.point(0.0, 3.0, -2.0)), 0.5, 4.0).unwrap();
        let void = make::ball(&f.at(f.point(2.0, 2.0, 2.0)), 1.0).unwrap();
        let side = Frame { o: f.o, x: f.x, y: f.z, z: -f.y };
        let wire = make::Wire::on(&side, vec![make::circle(geom::v2(5.0, 0.0), 1.0)]).unwrap();
        let all = [
            ("block", a.clone()),
            ("ball", ball.clone()),
            ("torus", torus.clone()),
            ("cone", cone.clone()),
            ("drilled", engine::cut(&a, &[&drill]).unwrap()),
            ("cross", engine::join(&[&drill, &across]).unwrap()),
            ("octant", engine::common(&[&a, &ball]).unwrap()),
            ("threequarters", engine::cut(&ball, &[&a]).unwrap()),
            ("ring", engine::cut(&torus, &[&thin]).unwrap()),
            ("sharp", engine::cut(&cone, &[&a]).unwrap()),
            ("void", engine::cut(&a, &[&void]).unwrap()),
            ("spring", make::screw(&wire, &f, 0.5, 20.0).unwrap()),
        ];
        for (name, b) in all {
            let m = measure::mass(&b);
            std::fs::write(format!("{dir}/{name}.step"), write(&b, name)).unwrap();
            println!("{name} {} {}", m.volume, m.area);
        }
    }
}
