// SPDX-License-Identifier: MIT OR Apache-2.0
//! Solids as boundaries.

mod body;
mod chart;
mod parts;
mod region;

pub use body::{Body, Edge, Face, Fault, Use};
pub use chart::Chart;
pub use parts::Parts;
pub use region::{Path, Region, Side};
