// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Which coefficients of the wind each part of a roof takes. Metres, degrees.

use crate::{Answer, Refusal, WindInput};

/// How the tables of the code divide the roofs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindRoofRule {
    /// Up to this slope a roof is flat.
    pub flat_slope: f64,
    /// Beyond it a pitch has no coefficients.
    pub steepest_pitch: f64,
    /// The leeward and side pitches go by the slope of the windward one; else each by its own.
    pub by_windward_slope: bool,
    /// Depth of the windward strip of the flat roofs and of the pitches along the wind.
    pub windward_strip: f64,
    /// Steepest canopy of one pitch, of two about a ridge, of two about a valley.
    pub steepest_canopy: [f64; 3],
    /// With the wind along the ridge a canopy is a flat one; else it has no coefficients.
    pub canopy_along_as_flat: bool,
    /// The force on a canopy of one pitch is all on its windward half: the other one is bare, and not left out.
    pub canopy_leeward_half_bare: bool,
    /// Up to this rise over span a vault is a flat roof.
    pub flattest_vault: f64,
    /// Ends of the windward zone and of the middle one of a vault, as shares of its development.
    pub vault_zones: [f64; 2],
    /// With the wind along the generatrices a vault is a flat roof; else it has no coefficients.
    pub vault_along_as_flat: bool,
    /// Height, in diameters, of the lower zone of the walls on a circular plan.
    pub round_lower_zone: f64,
}

pub trait WindRoofRules {
    /// For the building of the input.
    fn wind_roof_rule(&self, input: &WindInput) -> Answer<WindRoofRule> {
        let _ = input;
        Err(Refusal::not_covered("wind on the parts of a roof"))
    }
}
