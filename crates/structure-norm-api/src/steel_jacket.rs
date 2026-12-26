// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Steel plates or bands round a rectangular member of concrete.

/// Welded to angles at the corners, or turned round them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelJacket {
    /// Of the section inside.
    pub sides: [f64; 2],
    pub thickness: f64,
    /// Along the member; equal to the spacing for a jacket without gaps.
    pub band_height: f64,
    pub spacing: f64,
    /// Of the corners without angles.
    pub corner_radius: f64,
    /// Leg and thickness of the angles; 0 without them.
    pub angle: [f64; 2],
    /// Design value.
    pub yield_strength: f64,
}

/// The concrete within a steel jacket, for the greatest curvature of its section.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JacketedConcrete {
    pub strength: f64,
    /// Where the stress stops growing.
    pub yield_strain: f64,
    pub ultimate_strain: f64,
    /// Of the bars of the member.
    pub rebar_ultimate_strain: f64,
}

/// What holds the lap of the bars at an end of a member with a steel jacket. Lengths are from the end section.
#[derive(Clone, Debug, PartialEq)]
pub struct SteelJacketLap {
    pub lap: f64,
    pub jacket_length: f64,
    /// Rows of high-strength bolts that press the jacket on the faces.
    pub bolt_rows: Vec<f64>,
    pub column_base: bool,
}
