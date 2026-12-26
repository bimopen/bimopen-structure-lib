// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Meyerhof base resistance of circular piles in SI units.

use crate::{AnalysisError, EntityKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PileMeyerhofBaseInput {
    pub tip_pressure: f64,
    pub cohesion: f64,
    pub base_area: f64,
    pub friction_angle: f64,
    pub length_to_diameter: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PileMeyerhofBaseCheck {
    pub bearing_factor: f64,
    pub cohesion_factor: f64,
    pub bearing_shape_factor: f64,
    pub bearing_depth_factor: f64,
    pub cohesion_shape_factor: f64,
    pub cohesion_depth_factor: f64,
    pub capacity: f64,
}

pub fn pile_meyerhof_base_capacity(input: &PileMeyerhofBaseInput) -> Result<PileMeyerhofBaseCheck, AnalysisError> {
    if !input.tip_pressure.is_finite()
        || input.tip_pressure < 0.0
        || !input.cohesion.is_finite()
        || input.cohesion < 0.0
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
    let angle_factor = (std::f64::consts::FRAC_PI_4 + input.friction_angle / 2.0).tan();
    let passive_factor = angle_factor * angle_factor;
    let bearing_factor = (std::f64::consts::PI * tan).exp() * passive_factor;
    let cohesion_factor = if input.friction_angle == 0.0 { std::f64::consts::PI + 2.0 } else { (bearing_factor - 1.0) / tan };
    // Meyerhof (1963), circular base (B/L = 1), Kp = tan²(45° + phi/2):
    //   sc = 1 + 0.2 Kp, dc = 1 + 0.2 sqrt(Kp) D/B for every phi;
    //   sq = 1 + 0.1 Kp, dq = 1 + 0.1 sqrt(Kp) D/B, both equal to 1 for phi = 0.
    let undrained = input.friction_angle == 0.0;
    let bearing_shape_factor = if undrained { 1.0 } else { 1.0 + 0.1 * passive_factor };
    let bearing_depth_factor = if undrained { 1.0 } else { 1.0 + 0.1 * input.length_to_diameter * angle_factor.abs() };
    let cohesion_shape_factor = 1.0 + 0.2 * passive_factor;
    let cohesion_depth_factor = 1.0 + 0.2 * input.length_to_diameter * angle_factor.abs();
    let capacity = (input.tip_pressure * bearing_factor * bearing_shape_factor * bearing_depth_factor
        + input.cohesion * cohesion_factor * cohesion_shape_factor * cohesion_depth_factor)
        * input.base_area;
    if !capacity.is_finite() {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    Ok(PileMeyerhofBaseCheck {
        bearing_factor,
        cohesion_factor,
        bearing_shape_factor,
        bearing_depth_factor,
        cohesion_shape_factor,
        cohesion_depth_factor,
        capacity,
    })
}
