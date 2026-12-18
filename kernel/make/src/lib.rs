// SPDX-License-Identifier: MIT OR Apache-2.0
//! Solids from numbers and profiles.

mod primitive;
mod profile;
mod sweep;
mod tube;

pub use primitive::{ball, block, cone, cylinder, torus};
pub use profile::{arc, circle, line, polygon, spline, Wire};
pub use sweep::{carried, extrude, loft, revolve, screw, spun, Motion};
pub use tube::Tube;

/// Why no solid was made.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    /// The kernel has no way to do this.
    Unsupported(String),
    /// What was asked for is no solid.
    Invalid(String),
    /// It could not be carried out.
    Failed(String),
}

impl From<brep::Fault> for Refusal {
    fn from(f: brep::Fault) -> Refusal {
        Refusal::Failed(format!("the boundary does not close: {f:?}"))
    }
}

pub type Made<T> = Result<T, Refusal>;

pub(crate) fn invalid<T>(why: &str) -> Made<T> {
    Err(Refusal::Invalid(why.to_string()))
}
