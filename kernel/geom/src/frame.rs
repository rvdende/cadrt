// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::{v3, V3};

/// An origin and three orthonormal axes, right-handed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub o: V3,
    pub x: V3,
    pub y: V3,
    pub z: V3,
}

impl Frame {
    pub const WORLD: Frame = Frame { o: V3::ZERO, x: V3::X, y: V3::Y, z: V3::Z };

    /// The level plane at a height, looking up.
    pub fn xy(z: f64) -> Frame {
        Frame { o: v3(0.0, 0.0, z), ..Frame::WORLD }
    }

    /// The upright plane at `y`, its axes the world's x and z. It looks along -y.
    pub fn xz(y: f64) -> Frame {
        Frame { o: v3(0.0, y, 0.0), x: V3::X, y: V3::Z, z: -V3::Y }
    }

    /// The upright plane at `x`, its axes the world's y and z. It looks along x.
    pub fn yz(x: f64) -> Frame {
        Frame { o: v3(x, 0.0, 0.0), x: V3::Y, y: V3::Z, z: V3::X }
    }

    /// A frame with this z, its x wherever it falls.
    pub fn on(o: V3, z: V3) -> Frame {
        let z = z.unit();
        let x = z.across();
        Frame { o, x, y: z.cross(x), z }
    }

    /// The frame with this z whose x leans toward `x`, or any x where that runs along z.
    pub fn toward(o: V3, z: V3, x: V3) -> Frame {
        let z = z.unit();
        let flat = x - z * x.dot(z);
        if numeric::tol::negligible(flat.norm(), x.norm()) {
            return Frame::on(o, z);
        }
        // Made square a second time: the first leaves what it rounded off, which counts where x ran near z.
        let x = flat.unit();
        let x = (x - z * x.dot(z)).unit();
        Frame { o, x, y: z.cross(x), z }
    }

    pub fn local(&self, p: V3) -> V3 {
        self.along(p - self.o)
    }

    /// A vector's parts along the axes.
    pub fn along(&self, d: V3) -> V3 {
        v3(d.dot(self.x), d.dot(self.y), d.dot(self.z))
    }

    pub fn point(&self, u: f64, v: f64, w: f64) -> V3 {
        self.o + self.vector(u, v, w)
    }

    pub fn vector(&self, u: f64, v: f64, w: f64) -> V3 {
        self.x * u + self.y * v + self.z * w
    }

    /// The same axes about another origin.
    pub fn at(&self, o: V3) -> Frame {
        Frame { o, ..*self }
    }

    /// Turned half round x: y and z are reversed.
    pub fn flipped(&self) -> Frame {
        Frame { o: self.o, x: self.x, y: -self.y, z: -self.z }
    }
}

/// `p ↦ x · p.x + y · p.y + z · p.z + t`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub x: V3,
    pub y: V3,
    pub z: V3,
    pub t: V3,
}

impl Affine {
    pub const IDENTITY: Affine = Affine { x: V3::X, y: V3::Y, z: V3::Z, t: V3::ZERO };

    pub fn shift(t: V3) -> Affine {
        Affine { t, ..Affine::IDENTITY }
    }

    /// The right-handed turn by `angle` about the line through `o` along `axis`.
    pub fn turn(o: V3, axis: V3, angle: f64) -> Affine {
        let k = axis.unit();
        let (s, c) = angle.sin_cos();
        let spin = |v: V3| v * c + k.cross(v) * s + k * (k.dot(v) * (1.0 - c));
        Affine::about(o, spin(V3::X), spin(V3::Y), spin(V3::Z))
    }

    pub fn scale(o: V3, k: f64) -> Affine {
        Affine::about(o, V3::X * k, V3::Y * k, V3::Z * k)
    }

    /// The mirror in the plane through `o` with this normal.
    pub fn mirror(o: V3, normal: V3) -> Affine {
        let n = normal.unit();
        let flip = |v: V3| v - n * (2.0 * n.dot(v));
        Affine::about(o, flip(V3::X), flip(V3::Y), flip(V3::Z))
    }

    /// From the world's axes to a frame's.
    pub fn onto(f: &Frame) -> Affine {
        Affine { x: f.x, y: f.y, z: f.z, t: f.o }
    }

    /// From a frame's axes to the world's.
    pub fn from(f: &Frame) -> Affine {
        Affine {
            x: v3(f.x.x, f.y.x, f.z.x),
            y: v3(f.x.y, f.y.y, f.z.y),
            z: v3(f.x.z, f.y.z, f.z.z),
            t: -f.along(f.o),
        }
    }

    fn about(o: V3, x: V3, y: V3, z: V3) -> Affine {
        let m = Affine { x, y, z, t: V3::ZERO };
        Affine { t: o - m.vector(o), ..m }
    }

    pub fn point(&self, p: V3) -> V3 {
        self.vector(p) + self.t
    }

    pub fn vector(&self, p: V3) -> V3 {
        self.x * p.x + self.y * p.y + self.z * p.z
    }

    /// Where a normal goes, not made unit: the cofactor matrix, which points the same way out of a solid that the
    /// map turns inside out.
    pub fn normal(&self, n: V3) -> V3 {
        let m = self.y.cross(self.z) * n.x + self.z.cross(self.x) * n.y + self.x.cross(self.y) * n.z;
        if self.det() < 0.0 { -m } else { m }
    }

    pub fn det(&self) -> f64 {
        self.x.cross(self.y).dot(self.z)
    }

    /// This map after `first`.
    pub fn after(&self, first: &Affine) -> Affine {
        Affine {
            x: self.vector(first.x),
            y: self.vector(first.y),
            z: self.vector(first.z),
            t: self.point(first.t),
        }
    }

    pub fn inverse(&self) -> Affine {
        let d = self.det();
        let (a, b, c) = (self.y.cross(self.z) / d, self.z.cross(self.x) / d, self.x.cross(self.y) / d);
        let m = Affine { x: v3(a.x, b.x, c.x), y: v3(a.y, b.y, c.y), z: v3(a.z, b.z, c.z), t: V3::ZERO };
        Affine { t: -m.vector(self.t), ..m }
    }

    /// The factor by which it scales every length, or `None` where it stretches some more than others.
    pub fn similarity(&self) -> Option<f64> {
        let k = self.x.norm();
        let square = |a: V3, b: V3| a.dot(b).abs() <= k * k * Self::SHAPE;
        let alike = |a: V3| (a.norm() - k).abs() <= k * Self::SHAPE;
        let same = alike(self.y) && alike(self.z);
        let right = square(self.x, self.y) && square(self.y, self.z) && square(self.z, self.x);
        if k > 0.0 && same && right { Some(k) } else { None }
    }

    /// A matrix that a caller computed as a rotation is one to a few dozen roundings. Anything farther off is meant.
    const SHAPE: f64 = 64.0 * f64::EPSILON;

    /// Where a similarity takes a frame. A mirror's image is made right-handed by reversing its y.
    pub fn frame(&self, f: &Frame) -> Frame {
        let z = self.vector(f.z).unit();
        let x = self.vector(f.x).unit();
        Frame::toward(self.point(f.o), z, x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps() {
        let m = Affine::turn(v3(1.0, 0.0, 0.0), V3::Z, std::f64::consts::FRAC_PI_2);
        assert!(m.point(v3(2.0, 0.0, 5.0)).dist(v3(1.0, 1.0, 5.0)) < 1e-15);
        let back = m.inverse().after(&m);
        assert!(back.point(v3(3.0, 4.0, 5.0)).dist(v3(3.0, 4.0, 5.0)) < 1e-14);
        let f = Frame::toward(v3(1.0, 2.0, 3.0), v3(1.0, 1.0, 1.0), V3::X);
        let p = v3(0.3, -2.0, 7.0);
        assert!(Affine::onto(&f).point(f.local(p)).dist(p) < 1e-14);
        assert!(Affine::from(&f).point(p).dist(f.local(p)) < 1e-14);
        assert_eq!(Affine::mirror(V3::ZERO, V3::Z).similarity(), Some(1.0));
    }
}
