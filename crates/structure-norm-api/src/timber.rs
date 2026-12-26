// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the core asks of a code for the resistance and stability of timber members.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimberSectionShape {
    #[default]
    Rectangular,
    Circular,
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimberColumnType {
    Solid,
    #[default]
    Glulam,
}

/// Stress over design strength.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TimberStressRatios {
    /// Positive in tension.
    pub axial: f64,
    /// About y and about z, without sign.
    pub bending: [f64; 2],
}

/// The section holds when both expressions are at most 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimberInteraction {
    /// Of the lesser of the two bending ratios in each expression.
    pub bending_factor: f64,
    /// The axial ratio as it enters the expressions.
    pub axial_term: f64,
    pub expressions: [f64; 2],
}

/// Of a strength, for buckling at a relative slenderness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimberReduction {
    pub factor: f64,
    /// False below the slenderness at which the code neglects buckling.
    pub required: bool,
}
