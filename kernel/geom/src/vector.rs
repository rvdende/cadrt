// SPDX-License-Identifier: MIT OR Apache-2.0
use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub};

/// A point or a vector in space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct V3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// A point or a vector in a plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct V2 {
    pub x: f64,
    pub y: f64,
}

pub const fn v3(x: f64, y: f64, z: f64) -> V3 {
    V3 { x, y, z }
}

pub const fn v2(x: f64, y: f64) -> V2 {
    V2 { x, y }
}

impl V3 {
    pub const ZERO: V3 = v3(0.0, 0.0, 0.0);
    pub const X: V3 = v3(1.0, 0.0, 0.0);
    pub const Y: V3 = v3(0.0, 1.0, 0.0);
    pub const Z: V3 = v3(0.0, 0.0, 1.0);

    pub fn dot(self, o: V3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub fn cross(self, o: V3) -> V3 {
        v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }

    pub fn norm2(self) -> f64 {
        self.dot(self)
    }

    pub fn norm(self) -> f64 {
        self.norm2().sqrt()
    }

    pub fn dist(self, o: V3) -> f64 {
        (self - o).norm()
    }

    /// The unit vector this way. A vector of no length has none, and gives nought.
    pub fn unit(self) -> V3 {
        // Scaled first, so that the squares neither vanish nor overflow.
        let m = self.largest();
        if m == 0.0 {
            return V3::ZERO;
        }
        let v = self / m;
        v / v.norm()
    }

    pub fn largest(self) -> f64 {
        self.x.abs().max(self.y.abs()).max(self.z.abs())
    }

    pub fn lerp(self, o: V3, t: f64) -> V3 {
        self * (1.0 - t) + o * t
    }

    /// A unit vector square to this one.
    pub fn across(self) -> V3 {
        let (x, y, z) = (self.x.abs(), self.y.abs(), self.z.abs());
        let axis = if x <= y && x <= z {
            V3::X
        } else if y <= z {
            V3::Y
        } else {
            V3::Z
        };
        self.cross(axis).unit()
    }

    /// The angle between two vectors, good near 0 and π, where an arc cosine is not.
    pub fn angle(self, o: V3) -> f64 {
        self.cross(o).norm().atan2(self.dot(o))
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn at(self, i: usize) -> f64 {
        [self.x, self.y, self.z][i]
    }

    pub fn array(self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }
}

impl V2 {
    /// The point of the plane z = 0 with these x and y.
    pub fn flat(self) -> V3 {
        v3(self.x, self.y, 0.0)
    }

    pub fn dot(self, o: V2) -> f64 {
        self.x * o.x + self.y * o.y
    }

    /// The z of the cross product: above nought where `o` lies to the left.
    pub fn cross(self, o: V2) -> f64 {
        self.x * o.y - self.y * o.x
    }

    pub fn norm(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub fn dist(self, o: V2) -> f64 {
        (self - o).norm()
    }

    /// A quarter turn to the left.
    pub fn left(self) -> V2 {
        v2(-self.y, self.x)
    }

    pub fn unit(self) -> V2 {
        let n = self.norm();
        if n == 0.0 { self } else { self / n }
    }

    pub fn lerp(self, o: V2, t: f64) -> V2 {
        self * (1.0 - t) + o * t
    }
}

impl From<[f64; 3]> for V3 {
    fn from(a: [f64; 3]) -> V3 {
        v3(a[0], a[1], a[2])
    }
}

impl From<[f64; 2]> for V2 {
    fn from(a: [f64; 2]) -> V2 {
        v2(a[0], a[1])
    }
}

impl From<(f64, f64)> for V2 {
    fn from(a: (f64, f64)) -> V2 {
        v2(a.0, a.1)
    }
}

impl Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl AddAssign for V3 {
    fn add_assign(&mut self, o: V3) {
        *self = *self + o;
    }
}

impl Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        v3(-self.x, -self.y, -self.z)
    }
}

impl Mul<f64> for V3 {
    type Output = V3;
    fn mul(self, k: f64) -> V3 {
        v3(self.x * k, self.y * k, self.z * k)
    }
}

impl Div<f64> for V3 {
    type Output = V3;
    fn div(self, k: f64) -> V3 {
        v3(self.x / k, self.y / k, self.z / k)
    }
}

impl Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        v2(self.x + o.x, self.y + o.y)
    }
}

impl Sub for V2 {
    type Output = V2;
    fn sub(self, o: V2) -> V2 {
        v2(self.x - o.x, self.y - o.y)
    }
}

impl Neg for V2 {
    type Output = V2;
    fn neg(self) -> V2 {
        v2(-self.x, -self.y)
    }
}

impl Mul<f64> for V2 {
    type Output = V2;
    fn mul(self, k: f64) -> V2 {
        v2(self.x * k, self.y * k)
    }
}

impl Div<f64> for V2 {
    type Output = V2;
    fn div(self, k: f64) -> V2 {
        v2(self.x / k, self.y / k)
    }
}
