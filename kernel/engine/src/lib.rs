// SPDX-License-Identifier: MIT OR Apache-2.0
//! The one way solids are made from others: cut candidate faces along every curve in which they meet, keep the regions
//! that the wanted set has on one side only, and sew those.

mod arrange;
mod ask;
mod combine;
mod points;
mod sew;
mod solid;
mod split;
mod sweep;

pub use ask::{build, regions, Oracle};
pub use combine::{combine, common, cut, join};
pub use solid::{Place, Solid};
