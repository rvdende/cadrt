// SPDX-License-Identifier: MIT OR Apache-2.0
//! The one place where the kernel's tolerances are made.

/// Half the distance from 1 to the next number: the relative error of one rounding.
pub const ROUND: f64 = f64::EPSILON / 2.0;

/// The length below which two points are one, as a part of the model's size.
///
/// Where two surfaces touch, a rounding of `2⁻⁵²` in their distance moves their crossing by its root, `2⁻²⁶`, and a
/// Newton step on points so placed leaves the square of a relative error of that size, far below. What limits us is
/// what comes in: positions computed by others in double precision through a few motions, good to some 2⁻⁴⁰ of the
/// model's size, and fitted curves. `2⁻³⁰` stands as far above those as below the finest detail that anyone means,
/// the geometric mean of `2⁻⁴⁰` and `2⁻²⁰` (a micron in a metre).
const MERGE: f64 = 1.0 / (1u64 << 30) as f64;

/// The roundings a coordinate goes through from its input to a comparison: three products and three sums for each of
/// two motions (12), an inversion and an evaluation of a surface (about as many each), and one to compare.
const ROUNDINGS: f64 = 37.0;

/// A model's tolerances, all from its size and its distance from the origin.
#[derive(Clone, Copy, Debug)]
pub struct Tol {
    /// Points closer than this are one point.
    pub merge: f64,
    /// Fitted curves and surfaces lie this near what they stand for. A crossing of two fitted surfaces and the
    /// curve fitted to it sum a few such errors, which have to stay below `merge`.
    pub fit: f64,
}

impl Tol {
    /// The tolerances of a model whose box has this diagonal, and no coordinate above `reach` in size.
    pub fn of(diagonal: f64, reach: f64) -> Tol {
        let merge = (diagonal * MERGE).max(reach * ROUNDINGS * 2.0 * ROUND);
        Tol { merge, fit: merge / 10.0 }
    }
}

/// What rounding can leave of a sum of a few dozen terms as large as `scale`.
pub fn noise(scale: f64) -> f64 {
    scale.abs() * ROUNDINGS * ROUND
}

/// `x` is nothing beside `scale`: it can come from rounding alone, in a sum of a few dozen terms of that size.
pub fn negligible(x: f64, scale: f64) -> bool {
    x.abs() <= noise(scale)
}
