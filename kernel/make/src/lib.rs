// SPDX-License-Identifier: MIT OR Apache-2.0
//! Solids from numbers and profiles.

mod primitive;
mod profile;
mod sweep;
mod tube;

pub use primitive::{ball, block, cone, cylinder, torus};
pub use profile::{arc, area, circle, elliptic, line, polygon, rectangle, spline, Wire};
pub use sweep::{carried, extrude, loft, revolve, screw, spun, Known, Motion};
pub use tube::Tube;

pub use brep::{Made, Refusal};

pub(crate) fn invalid<T>(why: &str) -> Made<T> {
    Err(Refusal::Invalid(why.to_string()))
}
