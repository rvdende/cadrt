// SPDX-License-Identifier: MIT OR Apache-2.0
//! Intervals with outward rounding: the result holds every real result of the operands' members.

use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub lo: f64,
    pub hi: f64,
}

/// The next double below. An operation rounds to nearest, so its exact result is no lower.
fn down(x: f64) -> f64 {
    x.next_down()
}

fn up(x: f64) -> f64 {
    x.next_up()
}

impl Interval {
    pub fn new(a: f64, b: f64) -> Interval {
        Interval { lo: a.min(b), hi: a.max(b) }
    }

    pub fn point(x: f64) -> Interval {
        Interval { lo: x, hi: x }
    }

    pub fn has(&self, x: f64) -> bool {
        self.lo <= x && x <= self.hi
    }

    pub fn has_zero(&self) -> bool {
        self.has(0.0)
    }

    pub fn width(&self) -> f64 {
        self.hi - self.lo
    }

    pub fn mid(&self) -> f64 {
        0.5 * (self.lo + self.hi)
    }

    pub fn join(self, other: Interval) -> Interval {
        Interval { lo: self.lo.min(other.lo), hi: self.hi.max(other.hi) }
    }

    /// The members' squares. Tighter than `self * self`, which forgets that the factors are one number.
    pub fn square(self) -> Interval {
        let (a, b) = (self.lo * self.lo, self.hi * self.hi);
        let lo = if self.has_zero() { 0.0 } else { down(a.min(b)).max(0.0) };
        Interval { lo, hi: up(a.max(b)) }
    }

    /// The roots of the members that have one.
    pub fn sqrt(self) -> Interval {
        Interval { lo: down(self.lo.max(0.0).sqrt()).max(0.0), hi: up(self.hi.max(0.0).sqrt()) }
    }

    pub fn scale(self, k: f64) -> Interval {
        self * Interval::point(k)
    }
}

impl Add for Interval {
    type Output = Interval;
    fn add(self, other: Interval) -> Interval {
        Interval { lo: down(self.lo + other.lo), hi: up(self.hi + other.hi) }
    }
}

impl Sub for Interval {
    type Output = Interval;
    fn sub(self, other: Interval) -> Interval {
        Interval { lo: down(self.lo - other.hi), hi: up(self.hi - other.lo) }
    }
}

impl Neg for Interval {
    type Output = Interval;
    fn neg(self) -> Interval {
        Interval { lo: -self.hi, hi: -self.lo }
    }
}

impl Mul for Interval {
    type Output = Interval;
    fn mul(self, other: Interval) -> Interval {
        let a = self.lo * other.lo;
        let b = self.lo * other.hi;
        let c = self.hi * other.lo;
        let d = self.hi * other.hi;
        Interval { lo: down(a.min(b).min(c.min(d))), hi: up(a.max(b).max(c.max(d))) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encloses() {
        let a = Interval::new(-1.0, 0.1);
        let b = Interval::new(0.2, 0.3);
        assert!((a * b).lo <= -0.3 && (a * b).hi >= 0.03);
        assert!((a + b).lo < -0.8 && (a + b).hi > 0.4);
        assert_eq!(a.square().lo, 0.0);
        assert!(b.sqrt().lo * b.sqrt().lo <= 0.2);
    }
}
