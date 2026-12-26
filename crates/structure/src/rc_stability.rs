// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Stability checks for isolated rectangular RC columns in SI units.

use crate::{AnalysisError, EntityKind, RcDemand, RcMaterials, RcSectionCheck, RectangularRcSection, check_rectangular_rc};
use bimopen_structure_norm_api::{NormPlugin, RcSlenderColumn};
use serde::{Deserialize, Serialize};

/// Zero means not given: the check refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcStabilityInput {
    pub effective_length: f64,
    pub column_height: f64,
    pub axial_compression: f64,
    pub end_moment_1: f64,
    pub end_moment_2: f64,
    pub concrete_characteristic_strength: f64,
    pub effective_creep_ratio: f64,
}

impl Default for RcStabilityInput {
    fn default() -> Self {
        Self {
            effective_length: 0.0,
            column_height: 0.0,
            axial_compression: 0.0,
            end_moment_1: 0.0,
            end_moment_2: 0.0,
            concrete_characteristic_strength: 0.0,
            effective_creep_ratio: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcStabilityCheck {
    pub slenderness: f64,
    pub slenderness_limit: f64,
    pub second_order_required: bool,
    pub normalized_axial: f64,
    pub mechanical_reinforcement_ratio: f64,
    pub kr: f64,
    pub kphi: f64,
    pub curvature: f64,
    pub equivalent_first_order_moment: f64,
    pub imperfection_moment: f64,
    pub second_order_moment: f64,
    pub design_moment: f64,
    pub section_check: RcSectionCheck,
}

pub fn check_rc_stability(
    section: &RectangularRcSection,
    materials: &RcMaterials,
    input: &RcStabilityInput,
    norm: &dyn NormPlugin,
) -> Result<RcStabilityCheck, AnalysisError> {
    let valid = input.effective_length.is_finite()
        && input.effective_length > 0.0
        && input.column_height.is_finite()
        && input.column_height > 0.0
        && input.axial_compression.is_finite()
        && input.axial_compression > 0.0
        && input.end_moment_1.is_finite()
        && input.end_moment_2.is_finite()
        && input.concrete_characteristic_strength.is_finite()
        && input.concrete_characteristic_strength > 0.0
        && input.effective_creep_ratio.is_finite()
        && input.effective_creep_ratio >= 0.0;
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    check_rectangular_rc(section, materials, RcDemand { axial_compression: input.axial_compression, moment: 0.0 })?;

    let area = section.width * section.height;
    let reinforcement_area = section.reinforcement.iter().map(|layer| layer.area).sum::<f64>();
    let effective_depth = section.reinforcement.iter().map(|layer| layer.depth).fold(0.0_f64, f64::max);
    let radius_of_gyration = section.height / 12.0_f64.sqrt();
    let slenderness = input.effective_length / radius_of_gyration;
    let normalized_axial = input.axial_compression / (area * materials.concrete_design_strength);
    let mechanical_reinforcement_ratio = reinforcement_area * materials.steel_design_strength / (area * materials.concrete_design_strength);
    let second = norm.concrete_second_order(&RcSlenderColumn {
        effective_length: input.effective_length,
        slenderness,
        height: input.column_height,
        effective_depth,
        axial_compression: input.axial_compression,
        normalized_axial,
        mechanical_ratio: mechanical_reinforcement_ratio,
        steel_yield_strain: materials.steel_design_strength / materials.steel_elastic_modulus,
        concrete_characteristic_strength: input.concrete_characteristic_strength,
        effective_creep_ratio: input.effective_creep_ratio,
        end_moments: [input.end_moment_1, input.end_moment_2],
    })?;
    let section_check = check_rectangular_rc(section, materials, RcDemand { axial_compression: input.axial_compression, moment: second.design_moment })?;

    Ok(RcStabilityCheck {
        slenderness,
        slenderness_limit: second.slenderness_limit,
        second_order_required: second.required,
        normalized_axial,
        mechanical_reinforcement_ratio,
        kr: second.axial_factor,
        kphi: second.creep_factor,
        curvature: second.curvature,
        equivalent_first_order_moment: second.equivalent_first_order_moment,
        imperfection_moment: second.imperfection_moment,
        second_order_moment: second.second_order_moment,
        design_moment: second.design_moment,
        section_check,
    })
}
