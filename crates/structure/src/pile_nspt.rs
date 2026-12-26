// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! NSPT-based Meyerhof base and shaft resistance of driven piles in SI units.

use crate::{AnalysisError, EntityKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PileNsptBaseInput {
    pub base_area: f64,
    pub blow_count: f64,
    /// Embedment in the bearing stratum over pile diameter, L/D.
    pub length_to_diameter: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PileNsptShaftLayer {
    pub lateral_area: f64,
    pub blow_count: f64,
}

pub fn pile_nspt_base_capacity(input: &PileNsptBaseInput) -> Result<f64, AnalysisError> {
    if !input.base_area.is_finite()
        || input.base_area <= 0.0
        || !input.blow_count.is_finite()
        || input.blow_count <= 0.0
        || !input.length_to_diameter.is_finite()
        || input.length_to_diameter <= 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    // Meyerhof (1976), driven piles in sand: qp = 40 N L/D <= 400 N [kPa].
    let unit_resistance = (40_000.0 * input.blow_count * input.length_to_diameter).min(400_000.0 * input.blow_count);
    let capacity = unit_resistance * input.base_area;
    if capacity.is_finite() { Ok(capacity) } else { Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 }) }
}

pub fn pile_nspt_shaft_capacity(layers: &[PileNsptShaftLayer]) -> Result<f64, AnalysisError> {
    if !layers.iter().all(|layer| layer.lateral_area.is_finite() && layer.lateral_area > 0.0 && layer.blow_count.is_finite() && layer.blow_count > 0.0) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    // Meyerhof (1976), driven displacement piles: fs = 2 N [kPa] (the former 0.2 N read t/m² as kPa).
    let capacity = layers.iter().map(|layer| 2_000.0 * layer.lateral_area * layer.blow_count).sum::<f64>();
    if capacity.is_finite() { Ok(capacity) } else { Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 }) }
}
