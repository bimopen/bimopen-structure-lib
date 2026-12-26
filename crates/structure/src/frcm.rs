// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Fibre-reinforced mortar (FRCM) on masonry and concrete. Bending is `StrengthenedWall` and
//! `strengthened_bending_resistance`, with the strains given here.

use crate::frp::positive;
use crate::{AnalysisError, EntityKind, MaterialData};
use bimopen_structure_norm_api::{CompositeKind, FrcmConfinement, FrcmCore, FrcmShearJacket, FrcmSystem, FrcmWallRules, NormPlugin};

fn refused<T>() -> Result<T, AnalysisError> {
    Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 })
}

pub(crate) fn frcm_system(data: &MaterialData) -> FrcmSystem {
    FrcmSystem {
        elastic_modulus: data.fibre_elastic_modulus,
        thickness: data.fibre_thickness,
        conventional_stress: data.frcm_conventional_limit,
        ultimate_stress: data.frcm_ultimate_stress,
        fabric_strain: data.fibre_strain,
        environment_factor: data.fibre_environment_factor,
        partial_factor: data.fibre_gamma,
    }
}

fn check(system: &FrcmSystem) -> Result<(), AnalysisError> {
    positive(&[
        system.elastic_modulus,
        system.thickness,
        system.conventional_stress,
        system.ultimate_stress,
        system.fabric_strain,
        system.environment_factor,
        1.0 + f64::EPSILON - system.environment_factor,
        system.partial_factor,
    ])
}

/// εfd for debonding: along the member with the `amplification` of the system, from the end with 1. Where the fabric can break first,
/// `frcm_fabric_strain` holds too.
pub fn frcm_debonding_strain(system: &FrcmSystem, amplification: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    check(system)?;
    Ok(norm.mortar_debonding_strain(system, amplification)?)
}

/// εu,f of the fabric with its factors.
pub fn frcm_fabric_strain(system: &FrcmSystem, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    check(system)?;
    Ok(norm.composite_design_value(system.fabric_strain, system.environment_factor, system.partial_factor)?)
}

pub(crate) fn wall_rules(norm: &dyn NormPlugin) -> Result<FrcmWallRules, AnalysisError> {
    Ok(norm.mortar_wall()?)
}

/// Vt,f: layers with fibres along the shear, over a height of the wall measured across it and not above its length, at the strain of
/// `frcm_debonding_strain`. A mesh on one face alone needs connectors.
pub fn frcm_wall_shear(system: &FrcmSystem, layers: u32, height: f64, one_face: bool, amplification: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    let strain = frcm_debonding_strain(system, amplification, norm)?;
    positive(&[f64::from(layers), height])?;
    let rules = wall_rules(norm)?;
    let faces = if one_face { rules.one_face_share } else { 1.0 };
    Ok(faces * f64::from(layers) * system.thickness * height * rules.fibre_share * strain * system.elastic_modulus / rules.shear_factor)
}

/// Vt,c: the shear that crushes the wall along its diagonal.
pub fn frcm_wall_crushing(design_strength: f64, thickness: f64, depth: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    Ok(wall_rules(norm)?.crushing_share * design_strength * thickness * depth)
}

/// MRd across the wall: the bare moment, and what the composite adds over its factor.
pub fn frcm_out_of_plane_moment(bare: f64, strengthened: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    Ok(bare + (strengthened - bare) / wall_rules(norm)?.out_of_plane_factor)
}

/// VRd,f of a mesh in U.
pub fn frcm_beam_shear(system: &FrcmSystem, layers: u32, jacket: &FrcmShearJacket, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    let right = std::f64::consts::FRAC_PI_2 * (1.0 + 1.0e-12);
    positive(&[f64::from(layers), jacket.effective_depth, jacket.web_height, jacket.fibre_angle, jacket.strut_angle, jacket.covered])?;
    if jacket.fibre_angle > right || jacket.strut_angle > right || jacket.covered > 1.0 {
        return refused();
    }
    let share = norm.mortar_web_share(jacket)?;
    let stress = frcm_debonding_strain(system, 1.0, norm)? * system.elastic_modulus * share;
    let truss = norm.composite_truss(CompositeKind::Mortar)?;
    let inclination = 1.0 / jacket.strut_angle.tan() + 1.0 / jacket.fibre_angle.tan();
    let thickness = 2.0 * system.thickness * f64::from(layers);
    let across = truss.lever_arm * jacket.effective_depth * stress * thickness * inclination;
    Ok(across * jacket.fibre_angle.sin().powi(2) * jacket.covered / truss.model_factor)
}

/// fl,eff of a jacket without gaps round a column.
pub fn frcm_confining_pressure(jacket: &FrcmConfinement, system: &FrcmSystem, core: FrcmCore, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    check(system)?;
    crate::confinement::check_shape(jacket.shape)?;
    let (FrcmCore::Masonry(strength) | FrcmCore::Concrete(strength)) = core;
    positive(&[strength, f64::from(jacket.layers), jacket.mortar_thickness, jacket.mortar_strength])?;
    let pressure = norm.mortar_confinement(jacket)?;
    let strain = norm.mortar_confinement_strain(jacket, system, core)?;
    let force = pressure.efficiency * 2.0 * f64::from(jacket.layers) * system.thickness * system.elastic_modulus * strain;
    Ok(force / (2.0 * pressure.radius))
}
