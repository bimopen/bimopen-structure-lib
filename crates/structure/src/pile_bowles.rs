// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bowles base resistance of circular piles in SI units.

use crate::{AnalysisError, EntityKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PileBowlesBaseInput {
    pub tip_pressure: f64,
    pub cohesion: f64,
    pub cohesion_factor: f64,
    pub base_area: f64,
    pub friction_angle: f64,
    pub length_to_diameter: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PileBowlesBaseCheck {
    pub bearing_factor: f64,
    pub shape_factor: f64,
    pub depth_factor: f64,
    pub capacity: f64,
}

pub fn pile_bowles_base_capacity(input: &PileBowlesBaseInput) -> Result<PileBowlesBaseCheck, AnalysisError> {
    if !input.tip_pressure.is_finite()
        || input.tip_pressure < 0.0
        || !input.cohesion.is_finite()
        || input.cohesion < 0.0
        || !input.cohesion_factor.is_finite()
        || !(7.0..=9.0).contains(&input.cohesion_factor)
        || !input.base_area.is_finite()
        || input.base_area <= 0.0
        || !input.friction_angle.is_finite()
        || !(0.0..std::f64::consts::FRAC_PI_2).contains(&input.friction_angle)
        || !input.length_to_diameter.is_finite()
        || input.length_to_diameter <= 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let (sin, cos) = input.friction_angle.sin_cos();
    let tan = sin / cos;
    let bearing_factor = (std::f64::consts::PI * tan).exp() * (std::f64::consts::FRAC_PI_4 + input.friction_angle / 2.0).tan().powi(2);
    let shape_factor = 1.0 + tan;
    let depth_factor = 1.0 + 2.0 * tan * (1.0 - sin).powi(2) * input.length_to_diameter.atan();
    let capacity = (input.tip_pressure * bearing_factor * shape_factor * depth_factor + input.cohesion * input.cohesion_factor) * input.base_area;
    if !capacity.is_finite() {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    Ok(PileBowlesBaseCheck { bearing_factor, shape_factor, depth_factor, capacity })
}
