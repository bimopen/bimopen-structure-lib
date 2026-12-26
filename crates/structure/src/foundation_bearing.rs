// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! General trinomial bearing-pressure check for shallow foundations in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::{InclinedFootingLoad, NormPlugin};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoundationBearingInput {
    pub width: f64,
    pub depth: f64,
    pub above_unit_weight: f64,
    pub below_unit_weight: f64,
    pub cohesion: f64,
    pub surcharge: f64,
    pub cohesion_factor: f64,
    pub overburden_factor: f64,
    pub weight_factor: f64,
    pub cohesion_shape_factor: f64,
    pub overburden_shape_factor: f64,
    pub weight_shape_factor: f64,
    pub demand_pressure: f64,
    /// Partial factor on the bearing resistance.
    pub resistance_factor: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoundationBearingCheck {
    pub cohesion_capacity: f64,
    pub overburden_capacity: f64,
    pub weight_capacity: f64,
    pub capacity: f64,
    pub design_capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_foundation_bearing(input: &FoundationBearingInput) -> Result<FoundationBearingCheck, AnalysisError> {
    if !input.width.is_finite()
        || input.width <= 0.0
        || !input.depth.is_finite()
        || input.depth < 0.0
        || !input.above_unit_weight.is_finite()
        || input.above_unit_weight < 0.0
        || !input.below_unit_weight.is_finite()
        || input.below_unit_weight < 0.0
        || !input.cohesion.is_finite()
        || input.cohesion < 0.0
        || !input.surcharge.is_finite()
        || input.surcharge < 0.0
        || !input.cohesion_factor.is_finite()
        || input.cohesion_factor <= 0.0
        || !input.overburden_factor.is_finite()
        || input.overburden_factor <= 0.0
        || !input.weight_factor.is_finite()
        || input.weight_factor <= 0.0
        || !input.cohesion_shape_factor.is_finite()
        || input.cohesion_shape_factor < 0.0
        || !input.overburden_shape_factor.is_finite()
        || input.overburden_shape_factor < 0.0
        || !input.weight_shape_factor.is_finite()
        || input.weight_shape_factor < 0.0
        || !input.demand_pressure.is_finite()
        || input.demand_pressure < 0.0
        || !input.resistance_factor.is_finite()
        || input.resistance_factor < 1.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    let cohesion_capacity = input.cohesion * input.cohesion_factor * input.cohesion_shape_factor;
    let overburden_capacity = (input.surcharge + input.above_unit_weight * input.depth) * input.overburden_factor * input.overburden_shape_factor;
    let weight_capacity = 0.5 * input.width * input.below_unit_weight * input.weight_factor * input.weight_shape_factor;
    let capacity = cohesion_capacity + overburden_capacity + weight_capacity;
    if !capacity.is_finite() || capacity < 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let design_capacity = capacity / input.resistance_factor;
    let utilization = if design_capacity > 0.0 {
        input.demand_pressure / design_capacity
    } else if input.demand_pressure == 0.0 {
        0.0
    } else {
        f64::INFINITY
    };

    Ok(FoundationBearingCheck {
        cohesion_capacity,
        overburden_capacity,
        weight_capacity,
        capacity,
        design_capacity,
        utilization,
        satisfied: utilization <= 1.0,
    })
}

/// Load-inclination factors [i_c, i_q, i_gamma] of the bearing-capacity equation, undrained for a zero friction angle.
/// `horizontal_width` / `horizontal_length` are the horizontal load components parallel to the effective width B' and length L'.
#[allow(clippy::too_many_arguments)]
pub fn foundation_inclination_factors(
    vertical: f64,
    horizontal_width: f64,
    horizontal_length: f64,
    effective_width: f64,
    effective_length: f64,
    cohesion: f64,
    friction_angle: f64,
    cohesion_factor: f64,
    norm: &dyn NormPlugin,
) -> Result<[f64; 3], AnalysisError> {
    if [vertical, horizontal_width, horizontal_length, effective_width, effective_length, cohesion, friction_angle, cohesion_factor]
        .iter()
        .any(|value| !value.is_finite())
        || vertical < 0.0
        || effective_width <= 0.0
        || effective_length <= 0.0
        || cohesion < 0.0
        || !(0.0..std::f64::consts::FRAC_PI_2).contains(&friction_angle)
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    if horizontal_width == 0.0 && horizontal_length == 0.0 {
        return Ok([1.0; 3]);
    }
    Ok(norm.foundation_inclination_factors(&InclinedFootingLoad {
        vertical,
        horizontal: [horizontal_width, horizontal_length],
        sides: [effective_width, effective_length],
        cohesion,
        friction_angle,
        cohesion_factor,
    })?)
}
