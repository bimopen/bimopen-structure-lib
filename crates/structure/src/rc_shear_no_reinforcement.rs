// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Ultimate shear resistance of reinforced-concrete members without transverse reinforcement in SI units.

use crate::{AnalysisError, EntityKind, RcMaterials, RectangularRcSection};
use bimopen_structure_norm_api::{NormPlugin, RcShearWithoutBars, RcShearWithoutBarsResistance};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcShearNoReinforcementCheck {
    pub size_factor: f64,
    pub reinforcement_ratio: f64,
    pub compression_stress: f64,
    pub capacity: f64,
    pub minimum_capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_rc_shear_no_reinforcement(
    section: &RectangularRcSection,
    materials: &RcMaterials,
    concrete_characteristic_strength: f64,
    concrete_safety_factor: f64,
    axial_compression: f64,
    shear_demand: f64,
    norm: &dyn NormPlugin,
) -> Result<RcShearNoReinforcementCheck, AnalysisError> {
    let depth = section.reinforcement.iter().map(|layer| layer.depth).fold(0.0_f64, f64::max);
    // The tension reinforcement alone counts. With d
    // measured to the deepest layer, the tension side is the half of the section below mid-height.
    let reinforcement_area =
        section.reinforcement.iter().filter(|layer| layer.depth > 0.5 * section.height || layer.depth >= depth).map(|layer| layer.area).sum::<f64>();
    if !section.width.is_finite()
        || !section.height.is_finite()
        || section.width <= 0.0
        || section.height <= 0.0
        || !depth.is_finite()
        || depth <= 0.0
        || depth > section.height
        || !reinforcement_area.is_finite()
        || reinforcement_area <= 0.0
        || !concrete_characteristic_strength.is_finite()
        || concrete_characteristic_strength <= 0.0
        || !concrete_safety_factor.is_finite()
        || concrete_safety_factor <= 0.0
        || !materials.concrete_design_strength.is_finite()
        || materials.concrete_design_strength <= 0.0
        || !axial_compression.is_finite()
        || !shear_demand.is_finite()
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    let RcShearWithoutBarsResistance { size_factor, reinforcement_ratio, compression_stress, capacity, minimum_capacity } =
        norm.concrete_shear_without_bars(&RcShearWithoutBars {
            width: section.width,
            height: section.height,
            effective_depth: depth,
            reinforcement_area,
            concrete_characteristic_strength,
            concrete_design_strength: materials.concrete_design_strength,
            concrete_design_tensile_strength: norm.concrete_design(concrete_characteristic_strength)?.tensile_fractile
                * (norm.concrete_tensile_strength(concrete_characteristic_strength)? / 1.0e6)
                / concrete_safety_factor,
            concrete_safety_factor,
            axial_compression,
        })?;
    let utilization = match shear_demand.abs() {
        0.0 => 0.0,
        _ if capacity == 0.0 => f64::INFINITY,
        demand => demand / capacity,
    };
    Ok(RcShearNoReinforcementCheck {
        size_factor,
        reinforcement_ratio,
        compression_stress,
        capacity,
        minimum_capacity,
        utilization,
        satisfied: utilization <= 1.0,
    })
}
