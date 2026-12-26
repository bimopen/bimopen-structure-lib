// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Kerisel-Caquot base and shaft resistance of piles in SI units.

use crate::{AnalysisError, EntityKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PileKeriselBaseInput {
    pub tip_pressure: f64,
    pub bearing_factor: f64,
    pub cohesion: f64,
    pub cohesion_factor: f64,
    pub base_area: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PileKeriselShaftLayer {
    pub lateral_area: f64,
    pub cohesion: f64,
    pub vertical_stress: f64,
    pub horizontal_coefficient: f64,
    pub friction_angle: f64,
}

pub fn pile_kerisel_base_capacity(input: &PileKeriselBaseInput) -> Result<f64, AnalysisError> {
    if !input.tip_pressure.is_finite()
        || input.tip_pressure < 0.0
        || !input.bearing_factor.is_finite()
        || input.bearing_factor < 0.0
        || !input.cohesion.is_finite()
        || input.cohesion < 0.0
        || !input.cohesion_factor.is_finite()
        || !(7.0..=9.0).contains(&input.cohesion_factor)
        || !input.base_area.is_finite()
        || input.base_area <= 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let capacity = (input.tip_pressure * input.bearing_factor + input.cohesion * input.cohesion_factor) * input.base_area;
    if capacity.is_finite() { Ok(capacity) } else { Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 }) }
}

pub fn pile_kerisel_shaft_capacity(layers: &[PileKeriselShaftLayer]) -> Result<f64, AnalysisError> {
    if !layers.iter().all(|layer| {
        layer.lateral_area.is_finite()
            && layer.lateral_area > 0.0
            && layer.cohesion.is_finite()
            && layer.cohesion >= 0.0
            && layer.vertical_stress.is_finite()
            && layer.vertical_stress >= 0.0
            && layer.horizontal_coefficient.is_finite()
            && layer.horizontal_coefficient >= 0.0
            && layer.friction_angle.is_finite()
            && (0.0..std::f64::consts::FRAC_PI_2).contains(&layer.friction_angle)
    }) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let capacity = layers
        .iter()
        .map(|layer| layer.lateral_area * (layer.cohesion + layer.vertical_stress * layer.horizontal_coefficient * layer.friction_angle.tan()))
        .sum::<f64>();
    if capacity.is_finite() { Ok(capacity) } else { Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 }) }
}
