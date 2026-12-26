// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Diagonal tension and compression resistance of existing reinforced-concrete joints without stirrups in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::{NormPlugin, RcExistingJoint};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcJointExistingInput {
    pub effective_width: f64,
    pub reinforcement_depth: f64,
    pub joint_depth: f64,
    pub concrete_tensile_strength: f64,
    pub concrete_design_strength: f64,
    pub normalized_axial_force: f64,
    pub normal_reinforcement_force: f64,
    pub shear_demand: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcJointExistingCheck {
    pub normal_stress: f64,
    /// The lower of the two, as a joint shear.
    pub capacity: f64,
    pub tension_capacity: f64,
    pub compression_capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_rc_joint_existing(input: &RcJointExistingInput, norm: &dyn NormPlugin) -> Result<RcJointExistingCheck, AnalysisError> {
    if !input.effective_width.is_finite()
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
        || !input.normal_reinforcement_force.is_finite()
        || input.normal_reinforcement_force < 0.0
        || !input.shear_demand.is_finite()
        || input.shear_demand < 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let normal_stress = input.normal_reinforcement_force / (input.effective_width * input.joint_depth);
    let [cracking, crushing] = norm.concrete_existing_joint_strengths(&RcExistingJoint {
        concrete_tensile_strength: input.concrete_tensile_strength,
        concrete_strength: input.concrete_design_strength,
        normalized_axial: input.normalized_axial_force,
        normal_stress,
    })?;
    let tension_capacity = input.effective_width * input.reinforcement_depth * cracking;
    let compression_capacity = input.effective_width * input.reinforcement_depth * crushing;
    let capacity = tension_capacity.min(compression_capacity);
    let utilization = if capacity > 0.0 {
        input.shear_demand / capacity
    } else if input.shear_demand == 0.0 {
        0.0
    } else {
        f64::INFINITY
    };

    Ok(RcJointExistingCheck { normal_stress, capacity, tension_capacity, compression_capacity, utilization, satisfied: input.shear_demand <= capacity })
}
