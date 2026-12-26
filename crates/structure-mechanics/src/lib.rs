// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Mechanics of sections: integrals over an outline and strain integration of reinforced concrete.
//!
//! Pure functions on plain data in SI units, without the model of the structure: the engine and the codes of practice both
//! stand on this crate.

pub mod outline;
pub mod rc;
pub mod rc_polygon;
pub mod strengthened;

/// The data describe no section, or are not finite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidSection;

impl std::fmt::Display for InvalidSection {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("invalid section data")
    }
}

impl std::error::Error for InvalidSection {}
