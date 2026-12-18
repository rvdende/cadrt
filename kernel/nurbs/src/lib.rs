// SPDX-License-Identifier: MIT OR Apache-2.0
//! Rational B-spline curves and surfaces.
//!
//! Control points are homogeneous, `[w x, w y, w z, w]`, so that every algorithm is a polynomial's. The algorithms are
//! those of Piegl and Tiller, *The NURBS Book* (1997), and the fits use blossoms (Ramshaw, 1989).

pub mod basis;
mod curve;
mod fit;
mod surface;

pub use curve::{BCurve, Jet};
pub use fit::{fit, hermite, interpolate, interpolate_surface, skin, skin_fit, Section};
pub use surface::{BSurface, Patch};

/// A homogeneous point.
pub type H = [f64; 4];

pub fn lift(p: geom::V3, w: f64) -> H {
    [p.x * w, p.y * w, p.z * w, w]
}

pub fn drop(h: H) -> geom::V3 {
    geom::v3(h[0] / h[3], h[1] / h[3], h[2] / h[3])
}

pub fn mix(a: H, k: f64, b: H, l: f64) -> H {
    [a[0] * k + b[0] * l, a[1] * k + b[1] * l, a[2] * k + b[2] * l, a[3] * k + b[3] * l]
}
