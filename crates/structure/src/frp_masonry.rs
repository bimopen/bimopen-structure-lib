// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shear of masonry panels strengthened with FRP; bending is `StrengthenedWall`.

use crate::frp::{check_sheet, frp_rupture_strain, positive};
use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::{FrpPanelShear, FrpSheet, NormPlugin};

fn rules(norm: &dyn NormPlugin) -> Result<FrpPanelShear, AnalysisError> {
    Ok(norm.polymer_panel_shear()?)
}

/// VRd,f: strips along the shear on both faces, with vertical ones to close the truss. `depth` is d and `spacing` pf. Joints whose
/// friction angle is under 45° need a reduction besides.
pub fn frp_wall_shear(sheet: &FrpSheet, design_strain: f64, depth: f64, spacing: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    check_sheet(sheet)?;
    positive(&[design_strain, depth, spacing])?;
    if spacing < sheet.width * (1.0 - 1.0e-12) || design_strain > frp_rupture_strain(sheet, norm)? * (1.0 + 1.0e-12) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let rules = rules(norm)?;
    Ok(rules.lever_arm * depth * sheet.elastic_modulus * design_strain * 2.0 * sheet.thickness * sheet.width / spacing / rules.model_factor)
}

/// VRd: friction and composite, up to the crushing of the struts, with the strength of the masonry along the joints.
pub fn frp_wall_shear_resistance(
    masonry: f64,
    composite: f64,
    strength_along_joints: f64,
    thickness: f64,
    depth: f64,
    norm: &dyn NormPlugin,
) -> Result<f64, AnalysisError> {
    Ok((masonry + composite).min(rules(norm)?.crushing_share * strength_along_joints * thickness * depth))
}

/// VRd: a pair of strips along the diagonals of a panel, `area` that of the one in tension on both faces and `end_stress` that of its
/// debonding. The angle is to the horizontal. Masonry and strips resist by the same drift.
pub fn frp_diagonal_shear_resistance(
    masonry: f64,
    elastic_modulus: f64,
    area: f64,
    end_stress: f64,
    angle: f64,
    norm: &dyn NormPlugin,
) -> Result<f64, AnalysisError> {
    positive(&[elastic_modulus, area, end_stress, angle, std::f64::consts::FRAC_PI_2 - angle])?;
    if !(masonry.is_finite() && masonry >= 0.0) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let greatest = rules(norm)?.greatest_drift;
    let (sin, cos) = angle.sin_cos();
    let drift = (end_stress / (elastic_modulus * sin * cos)).min(greatest);
    Ok(drift * (masonry / greatest + sin * cos * cos * elastic_modulus * area))
}
