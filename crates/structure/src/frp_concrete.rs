// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Concrete members strengthened with FRP: shear and torsion of the truss that the sheets close; bending is
//! `strengthened_bending_resistance`.

use crate::frp::{check_sheet, positive};
use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::{CompositeKind, CompositeTruss, FrpBond, FrpShearStrips, FrpSheet, FrpWrap, NormPlugin};
use std::f64::consts::FRAC_PI_2;

fn refused<T>() -> Result<T, AnalysisError> {
    Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 })
}

fn truss(norm: &dyn NormPlugin) -> Result<CompositeTruss, AnalysisError> {
    Ok(norm.composite_truss(CompositeKind::Polymer)?)
}

/// The width that a sheet spreads over: the spacing of strips, or what a continuous sheet has across its fibres.
pub fn frp_bond_width(strips: &FrpShearStrips, sheet: &FrpSheet, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    if strips.spacing > sheet.width {
        return Ok(strips.spacing);
    }
    let arm = (truss(norm)?.lever_arm * strips.effective_depth).min(strips.web_height);
    Ok(arm * (strips.strut_angle + strips.fibre_angle).sin() / strips.strut_angle.sin())
}

/// The mean stress of the strips that a crack crosses.
pub fn frp_effective_stress(strips: &FrpShearStrips, sheet: &FrpSheet, bond: &FrpBond, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    check_sheet(sheet)?;
    positive(&[strips.spacing, strips.fibre_angle, strips.strut_angle, strips.web_width, strips.web_height, strips.effective_depth])?;
    let right = FRAC_PI_2 * (1.0 + 1.0e-12);
    let round = !matches!(strips.wrap, FrpWrap::Closed { corner_radius } if !(corner_radius.is_finite() && corner_radius >= 0.0));
    if strips.spacing < sheet.width * (1.0 - 1.0e-12) || strips.fibre_angle > right || strips.strut_angle > right || !round {
        return refused();
    }
    Ok(norm.polymer_web_stress(strips, sheet, bond)?)
}

/// VRd,f; the resistance is min(VRd,s + VRd,f; VRd,c).
pub fn frp_shear_resistance(strips: &FrpShearStrips, sheet: &FrpSheet, bond: &FrpBond, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    let stress = frp_effective_stress(strips, sheet, bond, norm)?;
    let truss = truss(norm)?;
    let inclination = 1.0 / strips.strut_angle.tan() + 1.0 / strips.fibre_angle.tan();
    Ok(truss.lever_arm * strips.effective_depth * stress * 2.0 * sheet.thickness * inclination * sheet.width / strips.spacing / truss.model_factor)
}

/// TRd,f of a section all wrapped with fibres across the axis.
pub fn frp_torsion_resistance(
    strips: &FrpShearStrips,
    sheet: &FrpSheet,
    bond: &FrpBond,
    section_height: f64,
    norm: &dyn NormPlugin,
) -> Result<f64, AnalysisError> {
    let stress = frp_effective_stress(strips, sheet, bond, norm)?;
    positive(&[section_height])?;
    let across = (strips.fibre_angle - FRAC_PI_2).abs() < 1.0e-9;
    let [least, greatest] = norm.polymer_torsion_struts()?;
    if strips.wrap == FrpWrap::U || !across || !(least..=greatest * (1.0 + 1.0e-12)).contains(&strips.strut_angle) {
        return refused();
    }
    let flow = 2.0 * stress * sheet.thickness * strips.web_width * section_height * sheet.width / strips.spacing;
    Ok(flow / strips.strut_angle.tan() / truss(norm)?.model_factor)
}

/// VRd,f of a round section wrapped without gaps with fibres across the axis.
pub fn frp_round_shear_resistance(diameter: f64, sheet: &FrpSheet, strut_angle: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    check_sheet(sheet)?;
    positive(&[diameter, strut_angle, FRAC_PI_2 * (1.0 + 1.0e-12) - strut_angle])?;
    let stress = sheet.elastic_modulus * norm.polymer_round_strain(sheet)?;
    Ok(diameter * stress * FRAC_PI_2 * sheet.thickness / strut_angle.tan() / truss(norm)?.model_factor)
}
