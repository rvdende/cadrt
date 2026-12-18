// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::Fault;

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

impl From<Fault> for Refusal {
    fn from(f: Fault) -> Refusal {
        Refusal::Failed(format!("the boundary does not close: {f:?}"))
    }
}

pub type Made<T> = Result<T, Refusal>;
