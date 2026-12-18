// SPDX-License-Identifier: MIT OR Apache-2.0
//! The curves and surfaces of a boundary.

mod curve;
mod sheet;
mod spline;
mod surface;

pub use curve::Curve;
pub use nurbs::{BCurve, BSurface, Jet, Patch};
pub use sheet::{revolved, Sheet};
pub use spline::{integral, off as off_chord};
pub use surface::{Curvature, Surface};

use std::f64::consts::PI;

/// A whole turn.
pub const TURN: f64 = 2.0 * PI;

/// The angle in `[from, from + 2π)` that is `x` but for whole turns.
pub fn wrap(x: f64, from: f64) -> f64 {
    let y = x - ((x - from) / TURN).floor() * TURN;
    // The floor's argument is rounded, so a value a hair below `from` can come out a turn up.
    if y >= from + TURN { from } else { y }
}

/// `x` but for whole turns, as near to `to` as can be.
pub fn near(x: f64, to: f64) -> f64 {
    x - ((x - to) / TURN).round() * TURN
}
