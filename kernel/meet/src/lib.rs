// SPDX-License-Identifier: MIT OR Apache-2.0
//! Where curves and surfaces meet.

mod conic;
mod field;
mod hits;
mod section;
mod trace;

pub use conic::{flat, levels, planes};
pub use field::Field;
pub use hits::{hits, Hits};
pub use section::{sections, Arc, Sections};
pub use trace::Pair;

use geom::V3;
use numeric::{cheb::Rule, Tol};

/// What every search needs: the model's tolerances and a rule of interpolation.
pub struct Search {
    pub tol: Tol,
    pub rule: Rule,
}

impl Search {
    pub fn new(tol: Tol) -> Search {
        Search { tol, rule: Rule::new() }
    }

    pub fn same(&self, p: V3, q: V3) -> bool {
        p.dist(q) <= self.tol.merge
    }
}
