// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Diagonal compression resistance of reinforced-concrete beam-column joints in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::{JointStrut, JointStrutResistance, NormPlugin};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RcJointLocation {
    Interior,
    Exterior,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcJointCompressionInput {
    pub shear_demand: f64,
    pub concrete_design_strength: f64,
    pub concrete_characteristic_strength: f64,
    pub column_width: f64,
    pub beam_width: f64,
    pub column_depth: f64,
    pub reinforcement_depth: f64,
    pub normalized_axial_force: f64,
    pub location: RcJointLocation,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcJointCompressionCheck {
    pub eta: f64,
    pub effective_width: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_rc_joint_compression(input: &RcJointCompressionInput, norm: &dyn NormPlugin) -> Result<RcJointCompressionCheck, AnalysisError> {
    if !input.shear_demand.is_finite()
        || input.shear_demand < 0.0
        || !input.concrete_design_strength.is_finite()
        || input.concrete_design_strength <= 0.0
        || !input.concrete_characteristic_strength.is_finite()
        || input.concrete_characteristic_strength <= 0.0
        || !input.column_width.is_finite()
        || input.column_width <= 0.0
        || !input.beam_width.is_finite()
        || input.beam_width <= 0.0
        || !input.column_depth.is_finite()
        || input.column_depth <= 0.0
        || !input.reinforcement_depth.is_finite()
        || input.reinforcement_depth <= 0.0
        || !input.normalized_axial_force.is_finite()
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let JointStrutResistance { greatest_axial_ratio: eta, effective_width, capacity } = norm.joint_strut(&JointStrut {
        interior: input.location == RcJointLocation::Interior,
        characteristic_strength: input.concrete_characteristic_strength,
        design_strength: input.concrete_design_strength,
        column_width: input.column_width,
        beam_width: input.beam_width,
        column_depth: input.column_depth,
        reinforcement_depth: input.reinforcement_depth,
        axial_ratio: input.normalized_axial_force,
    })?;
    if eta <= 0.0 || input.normalized_axial_force > eta {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let utilization = input.shear_demand / capacity;

    Ok(RcJointCompressionCheck { eta, effective_width, capacity, utilization, satisfied: utilization <= 1.0 })
}
