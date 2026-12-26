// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Jackets of reinforced concrete round an existing column.

/// How the capacities of the whole jacketed section, as if cast in one, become those of the column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConcreteJacketRule {
    /// Factors of the capacities of the whole section.
    pub shear: f64,
    pub bending: f64,
    pub yield_rotation: f64,
    pub ultimate_rotation: f64,
    /// The strength of the old bars has its partial factor in bending too, and not in shear alone.
    pub old_bars_factored_in_bending: bool,
    /// The permanent loads there when the jacket is made stay on the old part, the others go to the whole section.
    pub permanent_on_existing: bool,
}
