// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Ultimate torsion check for solid rectangular RC sections using an equivalent closed thin-walled truss.

use crate::rc_shear::struts;
use crate::{AnalysisError, EntityKind, RcMaterials, RectangularRcSection};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};

/// Zero means not given: the check refuses it, and takes the struts from the code.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcTorsionReinforcement {
    pub stirrup_area: f64,
    pub spacing: f64,
    pub longitudinal_area: f64,
    pub cover_to_bar_center: f64,
    pub cot_theta: f64,
    pub strut_strength_factor: f64,
}

impl Default for RcTorsionReinforcement {
    fn default() -> Self {
        Self { stirrup_area: 0.0, spacing: 0.0, longitudinal_area: 0.0, cover_to_bar_center: 0.0, cot_theta: 0.0, strut_strength_factor: 0.0 }
    }
}

impl RcTorsionReinforcement {
    #[cfg(test)]
    pub(crate) fn sample() -> Self {
        Self { stirrup_area: 0.000157, spacing: 0.10, longitudinal_area: 0.0012, cover_to_bar_center: 0.04, cot_theta: 1.0, strut_strength_factor: 0.5 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcTorsionCheck {
    pub wall_thickness: f64,
    pub core_area: f64,
    pub core_perimeter: f64,
    pub concrete_capacity: f64,
    pub stirrup_capacity: f64,
    pub longitudinal_capacity: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub required_stirrup_area_per_length: f64,
    pub required_longitudinal_area: f64,
    pub satisfied: bool,
}

pub fn check_rc_torsion(
    section: &RectangularRcSection,
    materials: &RcMaterials,
    reinforcement: &RcTorsionReinforcement,
    torsion_demand: f64,
    norm: &dyn NormPlugin,
) -> Result<RcTorsionCheck, AnalysisError> {
    let width = section.width;
    let height = section.height;
    let area = width * height;
    let perimeter = 2.0 * (width + height);
    let thickness = norm.concrete_torsion_wall_thickness(area, perimeter, reinforcement.cover_to_bar_center)?;
    let truss = norm.concrete_truss()?;
    let [least_cot, greatest_cot] = truss.cot_theta;
    let [cot, strength_factor] = struts(reinforcement.cot_theta, reinforcement.strut_strength_factor, &truss);
    let valid = width.is_finite()
        && height.is_finite()
        && width > 0.0
        && height > 0.0
        && materials.concrete_design_strength.is_finite()
        && materials.concrete_design_strength > 0.0
        && materials.steel_design_strength.is_finite()
        && materials.steel_design_strength > 0.0
        && reinforcement.stirrup_area.is_finite()
        && reinforcement.stirrup_area > 0.0
        && reinforcement.spacing.is_finite()
        && reinforcement.spacing > 0.0
        && reinforcement.longitudinal_area.is_finite()
        && reinforcement.longitudinal_area > 0.0
        && reinforcement.cover_to_bar_center.is_finite()
        && reinforcement.cover_to_bar_center >= 0.0
        && cot.is_finite()
        && (least_cot..=greatest_cot).contains(&cot)
        && strength_factor.is_finite()
        && strength_factor > 0.0
        && strength_factor <= 1.0
        && torsion_demand.is_finite()
        && 2.0 * thickness < width.min(height);
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let core_area = (width - thickness) * (height - thickness);
    let core_perimeter = 2.0 * (width + height - 2.0 * thickness);
    let concrete = 2.0 * core_area * thickness * strength_factor * materials.concrete_design_strength * cot / (1.0 + cot * cot);
    let stirrup = 2.0 * core_area * reinforcement.stirrup_area / reinforcement.spacing * materials.steel_design_strength * cot;
    let longitudinal = 2.0 * core_area * reinforcement.longitudinal_area / core_perimeter * materials.steel_design_strength / cot;
    let capacity = concrete.min(stirrup).min(longitudinal);
    let demand = torsion_demand.abs();
    Ok(RcTorsionCheck {
        wall_thickness: thickness,
        core_area,
        core_perimeter,
        concrete_capacity: concrete,
        stirrup_capacity: stirrup,
        longitudinal_capacity: longitudinal,
        capacity,
        utilization: demand / capacity,
        required_stirrup_area_per_length: demand / (2.0 * core_area * materials.steel_design_strength * cot),
        required_longitudinal_area: demand * core_perimeter * cot / (2.0 * core_area * materials.steel_design_strength),
        satisfied: demand <= capacity,
    })
}
