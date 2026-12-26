// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Punching of a slab over an interior column in SI units.

use crate::{AnalysisError, EntityKind, RcMaterials};
use bimopen_structure_norm_api::{NormPlugin, RcPunchingBars, RcPunchingFaceResistance, RcPunchingSection};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcPunchingInput {
    pub column_width: f64,
    pub column_height: f64,
    pub effective_depth: f64,
    pub reinforcement_ratio_x: f64,
    pub reinforcement_ratio_y: f64,
    pub average_compression: f64,
    pub shear_force: f64,
}

impl RcPunchingInput {
    fn section(&self, materials: &RcMaterials, concrete_characteristic_strength: f64, concrete_safety_factor: f64) -> RcPunchingSection {
        RcPunchingSection {
            column: [self.column_width, self.column_height],
            effective_depth: self.effective_depth,
            reinforcement_ratios: [self.reinforcement_ratio_x, self.reinforcement_ratio_y],
            average_compression: self.average_compression,
            concrete_characteristic_strength,
            concrete_design_strength: materials.concrete_design_strength,
            concrete_safety_factor,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcPunchingCheck {
    pub critical_perimeter: f64,
    pub size_factor: f64,
    pub reinforcement_ratio: f64,
    pub demand_stress: f64,
    pub capacity: f64,
    pub minimum_capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_rc_punching_interior(
    input: &RcPunchingInput,
    materials: &RcMaterials,
    concrete_characteristic_strength: f64,
    concrete_safety_factor: f64,
    norm: &dyn NormPlugin,
) -> Result<RcPunchingCheck, AnalysisError> {
    if !input.column_width.is_finite()
        || input.column_width <= 0.0
        || !input.column_height.is_finite()
        || input.column_height <= 0.0
        || !input.effective_depth.is_finite()
        || input.effective_depth <= 0.0
        || !input.reinforcement_ratio_x.is_finite()
        || input.reinforcement_ratio_x <= 0.0
        || !input.reinforcement_ratio_y.is_finite()
        || input.reinforcement_ratio_y <= 0.0
        || !input.average_compression.is_finite()
        || input.average_compression < 0.0
        || !input.shear_force.is_finite()
        || !concrete_characteristic_strength.is_finite()
        || concrete_characteristic_strength <= 0.0
        || !concrete_safety_factor.is_finite()
        || concrete_safety_factor <= 0.0
        || !materials.concrete_design_strength.is_finite()
        || materials.concrete_design_strength <= 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    let resistance = norm.concrete_punching_interior(&input.section(materials, concrete_characteristic_strength, concrete_safety_factor))?;
    let demand_stress = resistance.eccentricity_factor * input.shear_force.abs() / (resistance.perimeter * input.effective_depth);
    let utilization = demand_stress / resistance.capacity;
    Ok(RcPunchingCheck {
        critical_perimeter: resistance.perimeter,
        size_factor: resistance.size_factor,
        reinforcement_ratio: resistance.reinforcement_ratio,
        demand_stress,
        capacity: resistance.capacity,
        minimum_capacity: resistance.minimum_capacity,
        utilization,
        satisfied: utilization <= 1.0,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcPunchingFaceCheck {
    pub column_perimeter: f64,
    pub demand_stress: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_rc_punching_column_face(
    input: &RcPunchingInput,
    materials: &RcMaterials,
    concrete_characteristic_strength: f64,
    norm: &dyn NormPlugin,
) -> Result<RcPunchingFaceCheck, AnalysisError> {
    if !input.column_width.is_finite()
        || input.column_width <= 0.0
        || !input.column_height.is_finite()
        || input.column_height <= 0.0
        || !input.effective_depth.is_finite()
        || input.effective_depth <= 0.0
        || !input.shear_force.is_finite()
        || !concrete_characteristic_strength.is_finite()
        || concrete_characteristic_strength <= 0.0
        || !materials.concrete_design_strength.is_finite()
        || materials.concrete_design_strength <= 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    // Of the safety of the concrete the face takes the design strength alone.
    let RcPunchingFaceResistance { perimeter: column_perimeter, capacity, eccentricity_factor } =
        norm.concrete_punching_face(&input.section(materials, concrete_characteristic_strength, 1.0))?;
    let demand_stress = eccentricity_factor * input.shear_force.abs() / (column_perimeter * input.effective_depth);
    let utilization = demand_stress / capacity;
    Ok(RcPunchingFaceCheck { column_perimeter, demand_stress, capacity, utilization, satisfied: utilization <= 1.0 })
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcPunchingReinforcement {
    pub area: f64,
    pub radial_spacing: f64,
    pub angle_degrees: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcPunchingReinforcedCheck {
    pub concrete_capacity: f64,
    pub steel_capacity: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_rc_punching_reinforced(
    input: &RcPunchingInput,
    reinforcement: &RcPunchingReinforcement,
    materials: &RcMaterials,
    concrete_characteristic_strength: f64,
    concrete_safety_factor: f64,
    norm: &dyn NormPlugin,
) -> Result<RcPunchingReinforcedCheck, AnalysisError> {
    if !reinforcement.area.is_finite()
        || reinforcement.area <= 0.0
        || !reinforcement.radial_spacing.is_finite()
        || reinforcement.radial_spacing <= 0.0
        || !reinforcement.angle_degrees.is_finite()
        || reinforcement.angle_degrees <= 0.0
        || reinforcement.angle_degrees > 90.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let base = check_rc_punching_interior(input, materials, concrete_characteristic_strength, concrete_safety_factor, norm)?;
    let RcPunchingBars { concrete_share, row_factor, steel_strength } = norm.concrete_punching_bars(input.effective_depth, materials.steel_design_strength)?;
    let angle = reinforcement.angle_degrees.to_radians();
    // The bars carry a force; over the perimeter and the depth it adds to the stress of the concrete.
    let steel_capacity = row_factor * input.effective_depth / reinforcement.radial_spacing * reinforcement.area * steel_strength * angle.sin()
        / (base.critical_perimeter * input.effective_depth);
    let capacity = concrete_share * base.capacity + steel_capacity;
    let demand_stress = base.demand_stress;
    let utilization = demand_stress / capacity;
    Ok(RcPunchingReinforcedCheck { concrete_capacity: base.capacity, steel_capacity, capacity, utilization, satisfied: utilization <= 1.0 })
}
