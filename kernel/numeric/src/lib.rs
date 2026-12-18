// SPDX-License-Identifier: MIT OR Apache-2.0
//! Numbers: tolerances, intervals, roots, quadrature and linear systems.

pub mod cheb;
pub mod interval;
pub mod quad;
pub mod roots;
pub mod solve;
pub mod tol;

pub use interval::Interval;
pub use tol::Tol;
