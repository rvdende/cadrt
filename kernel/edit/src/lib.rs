// SPDX-License-Identifier: MIT OR Apache-2.0
//! Solids made by giving some of a solid's faces other surfaces, or taking faces away. The faces beside them run on, or
//! back, until they meet.

mod change;
mod cover;
mod draft;
mod fence;
mod rule;

pub use change::{change, delete, move_faces, push, replace, Change};
pub use cover::cover;
pub use draft::draft;

#[cfg(test)]
mod tests;
