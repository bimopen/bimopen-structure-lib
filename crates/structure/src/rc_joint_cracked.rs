// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cracked-condition shear-tension check for reinforced-concrete joints in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcJointCrackedInput {
    pub shear_demand: f64,
    pub effective_width: f64,
    pub reinforcement_depth: f64,
    pub joint_depth: f64,
    pub concrete_tensile_strength: f64,
    pub concrete_design_strength: f64,
    pub normalized_axial_force: f64,
    pub stirrup_area: f64,
    pub stirrup_strength: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcJointCrackedCheck {
    pub shear_stress: f64,
    pub required_stress: f64,
    pub available_stress: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_rc_joint_cracked(input: &RcJointCrackedInput, norm: &dyn NormPlugin) -> Result<RcJointCrackedCheck, AnalysisError> {
    if !input.shear_demand.is_finite()
        || input.shear_demand < 0.0
        || !input.effective_width.is_finite()
        || input.effective_width <= 0.0
        || !input.reinforcement_depth.is_finite()
        || input.reinforcement_depth <= 0.0
        || !input.joint_depth.is_finite()
        || input.joint_depth <= 0.0
        || !input.concrete_tensile_strength.is_finite()
        || input.concrete_tensile_strength <= 0.0
        || !input.concrete_design_strength.is_finite()
        || input.concrete_design_strength <= 0.0
        || !input.normalized_axial_force.is_finite()
        || !input.stirrup_area.is_finite()
        || input.stirrup_area < 0.0
        || !input.stirrup_strength.is_finite()
        || input.stirrup_strength <= 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let axial_stress = input.normalized_axial_force * input.concrete_design_strength;
    if input.concrete_tensile_strength + axial_stress <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let shear_stress = input.shear_demand / (input.effective_width * input.reinforcement_depth);
    let required_stress = norm.joint_confinement_stress(shear_stress, input.concrete_tensile_strength, axial_stress)?;
    let available_stress = input.stirrup_area * input.stirrup_strength / (input.effective_width * input.joint_depth);
    let utilization = if available_stress > 0.0 {
        required_stress / available_stress
    } else if required_stress == 0.0 {
        0.0
    } else {
        f64::INFINITY
    };

    Ok(RcJointCrackedCheck { shear_stress, required_stress, available_stress, utilization, satisfied: available_stress >= required_stress })
}
