// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Diagonal tension resistance of new reinforced-concrete beam-column joints in SI units.

use crate::{AnalysisError, EntityKind, RcDuctilityClass, RcJointLocation};
use bimopen_structure_norm_api::{CapacityProtected, NormPlugin};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcJointTensionInput {
    pub stirrup_area: f64,
    pub stirrup_strength: f64,
    pub upper_beam_area: f64,
    pub lower_beam_area: f64,
    pub longitudinal_strength: f64,
    pub normalized_axial_force: f64,
    pub location: RcJointLocation,
    pub ductility_class: RcDuctilityClass,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcJointTensionCheck {
    pub capacity: f64,
    pub required: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_rc_joint_tension(input: &RcJointTensionInput, norm: &dyn NormPlugin) -> Result<RcJointTensionCheck, AnalysisError> {
    if !input.stirrup_area.is_finite()
        || input.stirrup_area <= 0.0
        || !input.stirrup_strength.is_finite()
        || input.stirrup_strength <= 0.0
        || !input.upper_beam_area.is_finite()
        || input.upper_beam_area < 0.0
        || !input.lower_beam_area.is_finite()
        || input.lower_beam_area < 0.0
        || !input.longitudinal_strength.is_finite()
        || input.longitudinal_strength <= 0.0
        || !input.normalized_axial_force.is_finite()
        || 1.0 - 0.8 * input.normalized_axial_force < 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let overstrength = norm.overstrength_factor(CapacityProtected::ConcreteJointShear, &input.ductility_class.id())?;
    let longitudinal_area = match input.location {
        RcJointLocation::Interior => input.upper_beam_area + input.lower_beam_area,
        RcJointLocation::Exterior => input.lower_beam_area,
    };
    if longitudinal_area <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let required = overstrength * longitudinal_area * input.longitudinal_strength * norm.joint_tie_share(input.normalized_axial_force)?;
    let capacity = input.stirrup_area * input.stirrup_strength;
    let utilization = required / capacity;

    Ok(RcJointTensionCheck { capacity, required, utilization, satisfied: capacity >= required })
}
