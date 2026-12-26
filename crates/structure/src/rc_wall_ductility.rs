// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Curvature ductility demand for reinforced-concrete walls in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcWallDuctilityInput {
    pub period: f64,
    pub characteristic_period: f64,
    pub behaviour_factor: f64,
    pub base_moment: f64,
    pub base_moment_capacity: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcWallDuctilityCheck {
    pub q0: f64,
    pub period_ratio: f64,
    pub curvature_demand: f64,
}

pub fn check_rc_wall_ductility(input: &RcWallDuctilityInput, norm: &dyn NormPlugin) -> Result<RcWallDuctilityCheck, AnalysisError> {
    if !input.period.is_finite()
        || input.period <= 0.0
        || !input.characteristic_period.is_finite()
        || input.characteristic_period <= 0.0
        || !input.behaviour_factor.is_finite()
        || input.behaviour_factor <= 0.0
        || !input.base_moment.is_finite()
        || !input.base_moment_capacity.is_finite()
        || input.base_moment_capacity <= 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    let q0 = input.behaviour_factor * input.base_moment.abs() / input.base_moment_capacity;
    let period_ratio = input.characteristic_period / input.period;
    let curvature_demand = norm.curvature_ductility(q0, input.period, input.characteristic_period)?;

    Ok(RcWallDuctilityCheck { q0, period_ratio, curvature_demand })
}
