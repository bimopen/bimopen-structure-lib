// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Seismic-action redistribution for primary walls and coupling beams in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcWallRedistributionInput {
    pub original_action: f64,
    pub redistributed_action: f64,
    pub original_total_action: f64,
    pub redistributed_total_action: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcWallRedistributionCheck {
    pub variation: f64,
    /// Of the limit on the variation.
    pub utilization: f64,
    pub total_ratio: f64,
    pub satisfied: bool,
}

pub fn check_rc_wall_redistribution(input: &RcWallRedistributionInput, norm: &dyn NormPlugin) -> Result<RcWallRedistributionCheck, AnalysisError> {
    if !input.original_action.is_finite()
        || input.original_action == 0.0
        || !input.redistributed_action.is_finite()
        || !input.original_total_action.is_finite()
        || input.original_total_action <= 0.0
        || !input.redistributed_total_action.is_finite()
        || input.redistributed_total_action < 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let variation = (input.redistributed_action - input.original_action).abs() / input.original_action.abs();
    let total_ratio = input.redistributed_total_action / input.original_total_action;
    let limit = norm.concrete_redistribution_limits()?.walls;
    let satisfied = variation <= limit && total_ratio >= 1.0;
    Ok(RcWallRedistributionCheck { variation, utilization: variation / limit, total_ratio, satisfied })
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcCouplingBeamRedistributionInput {
    pub original_action: f64,
    pub redistributed_action: f64,
    pub original_base_axial: f64,
    pub redistributed_base_axial: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcCouplingBeamRedistributionCheck {
    pub variation: f64,
    /// Of the limit on the variation.
    pub utilization: f64,
    pub base_axial_unchanged: bool,
    pub satisfied: bool,
}

pub fn check_rc_coupling_beam_redistribution(
    input: &RcCouplingBeamRedistributionInput,
    norm: &dyn NormPlugin,
) -> Result<RcCouplingBeamRedistributionCheck, AnalysisError> {
    if !input.original_action.is_finite()
        || input.original_action == 0.0
        || !input.redistributed_action.is_finite()
        || !input.original_base_axial.is_finite()
        || !input.redistributed_base_axial.is_finite()
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let variation = (input.redistributed_action - input.original_action).abs() / input.original_action.abs();
    let base_axial_unchanged = input.redistributed_base_axial == input.original_base_axial;
    let limit = norm.concrete_redistribution_limits()?.coupling_beams;
    let satisfied = variation <= limit && base_axial_unchanged;
    Ok(RcCouplingBeamRedistributionCheck { variation, utilization: variation / limit, base_axial_unchanged, satisfied })
}
