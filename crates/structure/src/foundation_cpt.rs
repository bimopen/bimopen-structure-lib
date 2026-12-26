// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Empirical CPT bearing-pressure checks for shallow foundations in SI units.

use crate::{AnalysisError, EntityKind};
use serde::{Deserialize, Serialize};

const KGF_CM2_TO_PA: f64 = 98_066.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FoundationCptSoil {
    Cohesionless,
    Cohesive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FoundationCptShape {
    Strip,
    Rectangular,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoundationCptInput {
    pub tip_resistance: f64,
    pub demand_pressure: f64,
    pub soil: FoundationCptSoil,
    pub shape: FoundationCptShape,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoundationCptCheck {
    pub capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_foundation_cpt(input: &FoundationCptInput) -> Result<FoundationCptCheck, AnalysisError> {
    if !input.tip_resistance.is_finite() || input.tip_resistance <= 0.0 || !input.demand_pressure.is_finite() || input.demand_pressure < 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    // Schmertmann (1978) ultimate bearing pressure, empirical in kg/cm² with qc in kg/cm²:
    //   sand, strip:  q = 28 - 0.0052 (300 - qc)^1.5      sand, square: q = 48 - 0.009 (300 - qc)^1.5
    //   clay, strip:  q = 2 + 0.28 qc                     clay, square: q = 5 + 0.34 qc
    // The exponent 1.5 applies to (300 - qc); qc must be expressed in kg/cm² (not t/m², which is 10x larger).
    let tip_resistance = input.tip_resistance / KGF_CM2_TO_PA;
    let bracket = match (input.soil, input.shape) {
        (FoundationCptSoil::Cohesionless, shape) => {
            let residual = 300.0 - tip_resistance;
            if residual < 0.0 {
                return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
            }
            match shape {
                FoundationCptShape::Strip => 28.0 - 0.0052 * residual.powf(1.5),
                FoundationCptShape::Rectangular => 48.0 - 0.009 * residual.powf(1.5),
            }
        }
        (FoundationCptSoil::Cohesive, FoundationCptShape::Strip) => 2.0 + 0.28 * tip_resistance,
        (FoundationCptSoil::Cohesive, FoundationCptShape::Rectangular) => 5.0 + 0.34 * tip_resistance,
    };
    let capacity = KGF_CM2_TO_PA * bracket;
    if !capacity.is_finite() || capacity <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let utilization = input.demand_pressure / capacity;

    Ok(FoundationCptCheck { capacity, utilization, satisfied: utilization <= 1.0 })
}
