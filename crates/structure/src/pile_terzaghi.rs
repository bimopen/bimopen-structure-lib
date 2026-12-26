// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Terzaghi base resistance of circular piles in SI units.

use crate::{AnalysisError, EntityKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PileTerzaghiBaseInput {
    pub tip_pressure: f64,
    pub bearing_factor: f64,
    pub cohesion: f64,
    pub unit_weight: f64,
    pub diameter: f64,
    pub gamma_factor: f64,
    pub base_area: f64,
}

pub fn pile_terzaghi_base_capacity(input: &PileTerzaghiBaseInput) -> Result<f64, AnalysisError> {
    if !input.tip_pressure.is_finite()
        || input.tip_pressure < 0.0
        || !input.bearing_factor.is_finite()
        || input.bearing_factor < 0.0
        || !input.cohesion.is_finite()
        || input.cohesion < 0.0
        || !input.unit_weight.is_finite()
        || input.unit_weight < 0.0
        || !input.diameter.is_finite()
        || input.diameter <= 0.0
        || !input.gamma_factor.is_finite()
        || input.gamma_factor < 0.0
        || !input.base_area.is_finite()
        || input.base_area <= 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    // Terzaghi circular footing: q = 1.3 c Nc + q Nq + 0.3 gamma B Ngamma with B = diameter
    // (0.3 B = 0.6 R; using 0.6 B doubled the weight term).
    let capacity = (input.tip_pressure * input.bearing_factor + 1.3 * input.cohesion * 9.0 + 0.3 * input.diameter * input.unit_weight * input.gamma_factor)
        * input.base_area;
    if capacity.is_finite() { Ok(capacity) } else { Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 }) }
}
