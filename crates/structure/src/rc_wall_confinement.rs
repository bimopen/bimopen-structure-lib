// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Alternative confinement check for boundary elements of reinforced-concrete walls in SI units.

use crate::{AnalysisError, EntityKind, RcDuctilityClass};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcWallConfinementInput {
    pub curvature_demand: f64,
    pub normalized_axial_force: f64,
    pub vertical_ratio: f64,
    pub vertical_strength: f64,
    pub transverse_strength: f64,
    pub concrete_design_strength: f64,
    pub gross_width: f64,
    pub core_width: f64,
    pub yield_strain: f64,
    pub confinement_effectiveness: f64,
    pub mechanical_ratio: f64,
    pub ductility_class: RcDuctilityClass,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcWallConfinementCheck {
    pub vertical_mechanical_ratio: f64,
    pub required_ratio: f64,
    pub governing_required_ratio: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_rc_wall_confinement(input: &RcWallConfinementInput, norm: &dyn NormPlugin) -> Result<RcWallConfinementCheck, AnalysisError> {
    if !input.curvature_demand.is_finite()
        || input.curvature_demand <= 0.0
        || !input.normalized_axial_force.is_finite()
        || !input.vertical_ratio.is_finite()
        || input.vertical_ratio < 0.0
        || !input.vertical_strength.is_finite()
        || input.vertical_strength <= 0.0
        || !input.transverse_strength.is_finite()
        || input.transverse_strength <= 0.0
        || !input.concrete_design_strength.is_finite()
        || input.concrete_design_strength <= 0.0
        || !input.gross_width.is_finite()
        || input.gross_width <= 0.0
        || !input.core_width.is_finite()
        || input.core_width <= 0.0
        || input.core_width > input.gross_width
        || !input.yield_strain.is_finite()
        || input.yield_strain <= 0.0
        || !input.confinement_effectiveness.is_finite()
        || input.confinement_effectiveness <= 0.0
        || !input.mechanical_ratio.is_finite()
        || input.mechanical_ratio < 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    let vertical_mechanical_ratio = input.vertical_ratio * input.vertical_strength / input.concrete_design_strength;
    let axial = input.normalized_axial_force + vertical_mechanical_ratio;
    let required_ratio = norm.confinement_requirement(true, input.curvature_demand, axial, input.yield_strain, input.gross_width / input.core_width)?.value;
    // The minimum bounds ωwd itself, so against capacity α·ωwd it is expressed as α·ωwd,min.
    let minimum_mechanical_ratio = norm.least_confinement_ratio(&input.ductility_class.id())?;
    let governing_required_ratio = required_ratio.max(input.confinement_effectiveness * minimum_mechanical_ratio);
    let capacity = input.confinement_effectiveness * input.mechanical_ratio;
    let utilization = if governing_required_ratio > 0.0 { if capacity > 0.0 { governing_required_ratio / capacity } else { f64::INFINITY } } else { 0.0 };

    Ok(RcWallConfinementCheck {
        vertical_mechanical_ratio,
        required_ratio,
        governing_required_ratio,
        capacity,
        utilization,
        satisfied: capacity >= governing_required_ratio,
    })
}
