// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::{v3, Affine, V3};

/// A box along the axes. The empty one has its corners the wrong way round.
#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub lo: V3,
    pub hi: V3,
}

impl Bounds {
    pub const EMPTY: Bounds =
        Bounds { lo: v3(f64::INFINITY, f64::INFINITY, f64::INFINITY), hi: v3(-f64::INFINITY, -f64::INFINITY, -f64::INFINITY) };

    pub fn of(points: &[V3]) -> Bounds {
        points.iter().fold(Bounds::EMPTY, |b, &p| b.with(p))
    }

    pub fn is_empty(&self) -> bool {
        !(self.lo.x <= self.hi.x)
    }

    pub fn with(&self, p: V3) -> Bounds {
        Bounds {
            lo: v3(self.lo.x.min(p.x), self.lo.y.min(p.y), self.lo.z.min(p.z)),
            hi: v3(self.hi.x.max(p.x), self.hi.y.max(p.y), self.hi.z.max(p.z)),
        }
    }

    pub fn join(&self, o: &Bounds) -> Bounds {
        if o.is_empty() { *self } else { self.with(o.lo).with(o.hi) }
    }

    pub fn grow(&self, d: f64) -> Bounds {
        Bounds { lo: self.lo - v3(d, d, d), hi: self.hi + v3(d, d, d) }
    }

    pub fn meets(&self, o: &Bounds) -> bool {
        self.lo.x <= o.hi.x
            && o.lo.x <= self.hi.x
            && self.lo.y <= o.hi.y
            && o.lo.y <= self.hi.y
            && self.lo.z <= o.hi.z
            && o.lo.z <= self.hi.z
    }

    pub fn has(&self, p: V3) -> bool {
        self.meets(&Bounds { lo: p, hi: p })
    }

    pub fn size(&self) -> V3 {
        if self.is_empty() { V3::ZERO } else { self.hi - self.lo }
    }

    pub fn diagonal(&self) -> f64 {
        self.size().norm()
    }

    pub fn middle(&self) -> V3 {
        (self.lo + self.hi) * 0.5
    }

    /// The size of its largest coordinate.
    pub fn reach(&self) -> f64 {
        if self.is_empty() { 0.0 } else { self.lo.largest().max(self.hi.largest()) }
    }

    pub fn corners(&self) -> [V3; 8] {
        let (a, b) = (self.lo, self.hi);
        [
            v3(a.x, a.y, a.z),
            v3(b.x, a.y, a.z),
            v3(a.x, b.y, a.z),
            v3(b.x, b.y, a.z),
            v3(a.x, a.y, b.z),
            v3(b.x, a.y, b.z),
            v3(a.x, b.y, b.z),
            v3(b.x, b.y, b.z),
        ]
    }

    /// A box round where the map takes this one.
    pub fn moved(&self, m: &Affine) -> Bounds {
        if self.is_empty() {
            return *self;
        }
        Bounds::of(&self.corners().map(|p| m.point(p)))
    }

    /// The distance from a point to the box, squared.
    pub fn dist2(&self, p: V3) -> f64 {
        let gap = |x: f64, lo: f64, hi: f64| (lo - x).max(x - hi).max(0.0);
        let d = v3(gap(p.x, self.lo.x, self.hi.x), gap(p.y, self.lo.y, self.hi.y), gap(p.z, self.lo.z, self.hi.z));
        d.norm2()
    }

    /// Whether the ray from `o` along `d` passes through the box, `inv` holding the reciprocals of `d`'s parts.
    pub fn hit(&self, o: V3, inv: V3) -> bool {
        let (mut near, mut far) = (0.0f64, f64::INFINITY);
        for i in 0..3 {
            let a = (self.lo.at(i) - o.at(i)) * inv.at(i);
            let b = (self.hi.at(i) - o.at(i)) * inv.at(i);
            // A NaN is a ray that runs in the side's own plane, which `min` and `max` then leave out.
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        near <= far
    }
}
