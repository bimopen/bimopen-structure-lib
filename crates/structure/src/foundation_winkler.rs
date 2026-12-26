// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Chiarugi-Maia horizontal soil-reaction modulus for long piles in SI units.

use crate::{AnalysisError, EntityKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoundationWinklerInput {
    pub soil_modulus: f64,
    pub poisson_ratio: f64,
    pub diameter: f64,
    pub pile_modulus: f64,
    pub pile_inertia: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoundationWinklerCheck {
    pub stiffness_ratio: f64,
    pub horizontal_modulus: f64,
}

pub fn foundation_winkler_modulus(input: &FoundationWinklerInput) -> Result<FoundationWinklerCheck, AnalysisError> {
    if !input.soil_modulus.is_finite()
        || input.soil_modulus <= 0.0
        || !input.poisson_ratio.is_finite()
        || !(0.0..1.0).contains(&input.poisson_ratio)
        || !input.diameter.is_finite()
        || input.diameter <= 0.0
        || !input.pile_modulus.is_finite()
        || input.pile_modulus <= 0.0
        || !input.pile_inertia.is_finite()
        || input.pile_inertia <= 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let stiffness_ratio = input.soil_modulus * input.diameter.powi(4) / (input.pile_modulus * input.pile_inertia);
    let horizontal_modulus = input.soil_modulus / (input.diameter * (1.0 - input.poisson_ratio * input.poisson_ratio)) * stiffness_ratio.powf(1.0 / 12.0);

    Ok(FoundationWinklerCheck { stiffness_ratio, horizontal_modulus })
}
