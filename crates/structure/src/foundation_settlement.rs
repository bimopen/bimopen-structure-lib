// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Immediate and time-dependent settlement of shallow foundations in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};

const SECONDS_PER_YEAR: f64 = 31_557_600.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoundationSettlementLayer {
    pub thickness: f64,
    pub average_stress: f64,
    pub modulus: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoundationSettlementInput {
    pub instantaneous_settlement: f64,
    pub time: f64,
    pub layers: Vec<FoundationSettlementLayer>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoundationSettlementResult {
    /// Growth in time, as a share of the settlement of the layers.
    pub time_factor: f64,
    pub consolidation_settlement: f64,
    pub total_settlement: f64,
}

/// An infinite stress, the footing that overturns, settles without end.
pub fn check_foundation_settlement(input: &FoundationSettlementInput, norm: &dyn NormPlugin) -> Result<FoundationSettlementResult, AnalysisError> {
    if !input.instantaneous_settlement.is_finite()
        || !input.time.is_finite()
        || input.time <= 0.0
        || input.layers.is_empty()
        || !input.layers.iter().all(|layer| {
            layer.thickness.is_finite() && layer.thickness > 0.0 && layer.average_stress >= 0.0 && layer.modulus.is_finite() && layer.modulus > 0.0
        })
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    let time_factor = norm.foundation_settlement_growth(input.time / SECONDS_PER_YEAR)?;
    let compressibility = input.layers.iter().map(|layer| layer.thickness * layer.average_stress / layer.modulus).sum::<f64>();
    // Oedometric settlement, the sum of q·H/Eoed, and its growth in time.
    let consolidation_settlement = (1.0 + time_factor) * compressibility;
    let total_settlement = input.instantaneous_settlement + consolidation_settlement;
    Ok(FoundationSettlementResult { time_factor, consolidation_settlement, total_settlement })
}
