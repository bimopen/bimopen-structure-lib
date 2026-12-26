// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Diagonal compression resistance of reinforced-concrete wall webs in SI units.

use crate::{AnalysisError, EntityKind, RcMaterials};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcWallCompressionInput {
    pub wall_length: f64,
    pub wall_thickness: f64,
    pub axial_compression: f64,
    pub shear_demand: f64,
    pub critical_region: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcWallCompressionCheck {
    pub axial_coefficient: f64,
    pub base_capacity: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_rc_wall_compression(
    input: &RcWallCompressionInput,
    materials: &RcMaterials,
    norm: &dyn NormPlugin,
) -> Result<RcWallCompressionCheck, AnalysisError> {
    if !input.wall_length.is_finite()
        || input.wall_length <= 0.0
        || !input.wall_thickness.is_finite()
        || input.wall_thickness <= 0.0
        || !input.axial_compression.is_finite()
        || !input.shear_demand.is_finite()
        || !materials.concrete_design_strength.is_finite()
        || materials.concrete_design_strength <= 0.0
        || input.axial_compression > input.wall_length * input.wall_thickness * materials.concrete_design_strength
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    let ratio = (input.axial_compression / (input.wall_length * input.wall_thickness * materials.concrete_design_strength)).max(0.0);
    let axial_coefficient = norm.concrete_strut_factor(ratio)?;
    let lever_arm = norm.wall_lever_ratio()? * input.wall_length;
    let base_capacity = 0.25 * lever_arm * input.wall_thickness * axial_coefficient * materials.concrete_design_strength;
    let capacity = base_capacity * if input.critical_region { norm.wall_strut_factor()? } else { 1.0 };
    let utilization = input.shear_demand.abs() / capacity;

    Ok(RcWallCompressionCheck { axial_coefficient, base_capacity, capacity, utilization, satisfied: utilization <= 1.0 })
}
