// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Capacity-design shear amplification for reinforced-concrete walls in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::{NormPlugin, WallShearGrowth};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcWallShearDemandInput {
    pub analysis_shear: f64,
    pub behaviour_factor: f64,
    pub overstrength_factor: f64,
    pub moment_capacity: f64,
    pub moment_demand: f64,
    pub spectrum_at_t1: f64,
    pub spectrum_at_tc: f64,
    pub slender: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcWallShearDemand {
    pub amplification: f64,
    pub design_shear: f64,
}

pub fn rc_wall_shear_demand(input: &RcWallShearDemandInput, norm: &dyn NormPlugin) -> Result<RcWallShearDemand, AnalysisError> {
    if !input.analysis_shear.is_finite()
        || input.analysis_shear < 0.0
        || !input.behaviour_factor.is_finite()
        || input.behaviour_factor <= 0.0
        || !input.overstrength_factor.is_finite()
        || input.overstrength_factor <= 0.0
        || !input.moment_capacity.is_finite()
        || input.moment_capacity <= 0.0
        || !input.moment_demand.is_finite()
        || input.moment_demand <= 0.0
        || !input.spectrum_at_t1.is_finite()
        || input.spectrum_at_t1 <= 0.0
        || !input.spectrum_at_tc.is_finite()
        || input.spectrum_at_tc <= 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let amplification = norm.wall_shear_amplification(&WallShearGrowth {
        slender: input.slender,
        behaviour_factor: input.behaviour_factor,
        overstrength: input.overstrength_factor,
        moment_ratio: input.moment_capacity / input.moment_demand,
        spectrum_ratio: input.spectrum_at_tc / input.spectrum_at_t1,
    })?;
    Ok(RcWallShearDemand { amplification, design_shear: input.analysis_shear * amplification })
}

pub fn rc_weak_wall_shear_demand(analysis_shear: f64, behaviour_factor: f64, norm: &dyn NormPlugin) -> Result<RcWallShearDemand, AnalysisError> {
    if !analysis_shear.is_finite() || analysis_shear < 0.0 || !behaviour_factor.is_finite() || behaviour_factor < 1.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let amplification = norm.weak_wall_shear_amplification(behaviour_factor)?;
    Ok(RcWallShearDemand { amplification, design_shear: analysis_shear * amplification })
}
