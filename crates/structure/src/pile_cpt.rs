// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! CPT-based Meyerhof base and shaft resistance of driven piles in SI units.

use crate::{AnalysisError, EntityKind, FoundationCptSoil};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PileCptBaseInput {
    pub base_area: f64,
    pub tip_resistance: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PileCptShaftLayer {
    pub lateral_area: f64,
    pub unit_resistance: f64,
    pub soil: FoundationCptSoil,
}

pub fn pile_cpt_base_capacity(input: &PileCptBaseInput) -> Result<f64, AnalysisError> {
    if !input.base_area.is_finite() || input.base_area <= 0.0 || !input.tip_resistance.is_finite() || input.tip_resistance < 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let capacity = input.base_area * input.tip_resistance;
    if capacity.is_finite() { Ok(capacity) } else { Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 }) }
}

pub fn pile_cpt_shaft_capacity(layers: &[PileCptShaftLayer]) -> Result<f64, AnalysisError> {
    if !layers
        .iter()
        .all(|layer| layer.lateral_area.is_finite() && layer.lateral_area > 0.0 && layer.unit_resistance.is_finite() && layer.unit_resistance >= 0.0)
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let capacity = layers
        .iter()
        .map(|layer| {
            let factor = match layer.soil {
                FoundationCptSoil::Cohesive => 1.0,
                FoundationCptSoil::Cohesionless => 2.0,
            };
            factor * layer.lateral_area * layer.unit_resistance
        })
        .sum::<f64>();
    if capacity.is_finite() { Ok(capacity) } else { Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 }) }
}
