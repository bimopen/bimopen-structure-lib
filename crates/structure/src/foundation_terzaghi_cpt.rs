// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! CPT-based Terzaghi bearing-pressure checks for shallow foundations in SI units.

use crate::{AnalysisError, EntityKind, FoundationCptSoil};
use serde::{Deserialize, Serialize};

const TF_M2_TO_PA: f64 = 9_806.65;
const KGF_CM2_TO_PA: f64 = 98_066.5;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoundationTerzaghiCptInput {
    pub tip_resistance: f64,
    pub width: f64,
    pub length: f64,
    pub depth: f64,
    pub above_unit_weight: f64,
    pub below_unit_weight: f64,
    pub soil: FoundationCptSoil,
    pub demand_pressure: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoundationTerzaghiCptCheck {
    pub bearing_factor: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_foundation_terzaghi_cpt(input: &FoundationTerzaghiCptInput) -> Result<FoundationTerzaghiCptCheck, AnalysisError> {
    if !input.tip_resistance.is_finite()
        || input.tip_resistance <= 0.0
        || !input.width.is_finite()
        || input.width <= 0.0
        || !input.length.is_finite()
        || input.length <= 0.0
        || !input.depth.is_finite()
        || input.depth < 0.0
        || !input.above_unit_weight.is_finite()
        || input.above_unit_weight < 0.0
        || !input.below_unit_weight.is_finite()
        || input.below_unit_weight < 0.0
        || !input.demand_pressure.is_finite()
        || input.demand_pressure < 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    let tip_resistance = input.tip_resistance / TF_M2_TO_PA;
    let (bearing_factor, capacity) = match input.soil {
        FoundationCptSoil::Cohesionless => {
            // Nq = Ngamma ~ qc / 0.8 is an empirical correlation with qc in kg/cm² (not t/m², 10x larger).
            let factor = input.tip_resistance / KGF_CM2_TO_PA / 0.8;
            let above = input.above_unit_weight / TF_M2_TO_PA;
            let below = input.below_unit_weight / TF_M2_TO_PA;
            let pressure = above * input.depth * factor + 0.5 * input.width * below * factor;
            (factor, pressure * TF_M2_TO_PA)
        }
        FoundationCptSoil::Cohesive => {
            let factor = tip_resistance / 15.0;
            let pressure = 2.0 * factor * (1.0 + 0.3 * input.width / input.length);
            (factor, pressure * TF_M2_TO_PA)
        }
    };
    if !capacity.is_finite() || capacity < 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let utilization = if capacity > 0.0 {
        input.demand_pressure / capacity
    } else if input.demand_pressure == 0.0 {
        0.0
    } else {
        f64::INFINITY
    };

    Ok(FoundationTerzaghiCptCheck { bearing_factor, capacity, utilization, satisfied: input.demand_pressure <= capacity })
}
