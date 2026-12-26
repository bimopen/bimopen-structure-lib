// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Service stresses and cracking for one-metre reinforced-concrete shell strips.

use crate::{
    AnalysisError, EntityKind, RcBondType, RcCrackCombination, RcCrackingCheck, RcCrackingInput, RcDeformationInput, RcDeformationResult, RcDemand,
    RcEnvironment, RcReinforcementSensitivity, RcServiceCheck, RcServiceCombination, RcServiceMaterials, RcStrainDistribution, RectangularRcSection,
    ShellBaseFlexureInput, ShellFace, SlabMoments, check_rc_cracking, check_rc_deformation, check_rc_pure_tension_cracking, check_rc_service_nm,
    check_shell_base_flexure,
    shell_reinforcement::{ShellFaceBars, hogs_without_top_bars},
};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShellServiceData {
    pub materials: RcServiceMaterials,
    pub combination: RcServiceCombination,
    pub cracking: RcCrackingInput,
    pub deformation: RcDeformationInput,
    pub bond: RcBondType,
    pub environment: RcEnvironment,
    pub sensitivity: RcReinforcementSensitivity,
    pub crack_combination: RcCrackCombination,
}

impl Default for ShellServiceData {
    fn default() -> Self {
        Self {
            materials: RcServiceMaterials::default(),
            combination: RcServiceCombination::Characteristic,
            cracking: RcCrackingInput::default(),
            deformation: RcDeformationInput::default(),
            bond: RcBondType::HighBond,
            environment: RcEnvironment::Ordinary,
            sensitivity: RcReinforcementSensitivity::Sensitive,
            crack_combination: RcCrackCombination::Frequent,
        }
    }
}

impl ShellServiceData {
    pub fn input(&self, base: ShellBaseFlexureInput) -> ShellBaseServiceInput {
        ShellBaseServiceInput {
            base,
            materials: self.materials,
            combination: self.combination,
            cracking: self.cracking,
            deformation: self.deformation.clone(),
            bond: self.bond,
            environment: self.environment,
            sensitivity: self.sensitivity,
            crack_combination: self.crack_combination,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShellBaseServiceInput {
    pub base: ShellBaseFlexureInput,
    pub materials: RcServiceMaterials,
    pub combination: RcServiceCombination,
    pub cracking: RcCrackingInput,
    pub deformation: RcDeformationInput,
    pub bond: RcBondType,
    pub environment: RcEnvironment,
    pub sensitivity: RcReinforcementSensitivity,
    pub crack_combination: RcCrackCombination,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellServiceFaceCheck {
    pub service: RcServiceCheck,
    pub cracking: Option<RcCrackingCheck>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellBaseServiceCheck {
    pub design_moments: SlabMoments,
    pub bottom_directions: [Option<ShellServiceFaceCheck>; 2],
    pub top_directions: [Option<ShellServiceFaceCheck>; 2],
}

pub fn check_shell_base_service(input: &ShellBaseServiceInput, norm: &dyn NormPlugin) -> Result<ShellBaseServiceCheck, AnalysisError> {
    let base = check_shell_base_flexure(&input.base, norm)?;
    let mut bottom_directions = [None, None];
    let mut top_directions = [None, None];
    for axis in 0..2 {
        let section = input.base.strip(axis);
        let compression = base.axial_compression[axis];
        if let Some(bars) = input.base.face_bars(ShellFace::Bottom, axis)
            && (base.design_moments.bottom[axis] > 0.0 || (base.design_moments.top[axis] == 0.0 && compression != 0.0))
        {
            bottom_directions[axis] = Some(check_face(input, &section, base.design_moments.bottom[axis], compression, bars, norm)?);
        }
        if let Some(bars) = input.base.face_bars(ShellFace::Top, axis)
            && base.design_moments.top[axis] < 0.0
        {
            top_directions[axis] = Some(check_face(input, &section, base.design_moments.top[axis], compression, bars, norm)?);
        } else if hogs_without_top_bars(&input.base, &base.design_moments, axis) {
            top_directions[axis] = Some(ShellServiceFaceCheck { service: no_tension_bars(), cracking: None });
        }
    }
    Ok(ShellBaseServiceCheck { design_moments: base.design_moments, bottom_directions, top_directions })
}

/// A cracked section with no bars in tension has no equilibrium in bending: no neutral axis, no finite stress.
fn no_tension_bars() -> RcServiceCheck {
    RcServiceCheck {
        neutral_axis: 0.0,
        concrete_stress: f64::INFINITY,
        maximum_steel_stress: f64::INFINITY,
        maximum_tensile_steel_stress: f64::INFINITY,
        concrete_limit: 0.0,
        steel_limit: None,
        utilization: f64::INFINITY,
        satisfied: false,
    }
}

/// The deflections have no limit here; hogging without top bars leaves `None` and fails the other two shell checks.
#[derive(Clone, Debug, PartialEq)]
pub struct ShellBaseDeformationCheck {
    pub design_moments: SlabMoments,
    pub bottom_directions: [Option<RcDeformationResult>; 2],
    pub top_directions: [Option<RcDeformationResult>; 2],
}

pub fn check_shell_base_deformation(input: &ShellBaseServiceInput, norm: &dyn NormPlugin) -> Result<ShellBaseDeformationCheck, AnalysisError> {
    let base = check_shell_base_flexure(&input.base, norm)?;
    if base.axial_compression.iter().any(|value| *value != 0.0) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: 0 });
    }
    let mut bottom_directions = [None, None];
    let mut top_directions = [None, None];
    for axis in 0..2 {
        let section = input.base.strip(axis);
        if base.design_moments.bottom[axis] > 0.0 {
            bottom_directions[axis] = Some(deformation_face(&section, input, base.design_moments.bottom[axis], norm)?);
        }
        if input.base.face_bars(ShellFace::Top, axis).is_some() && base.design_moments.top[axis] < 0.0 {
            top_directions[axis] = Some(deformation_face(&section, input, base.design_moments.top[axis], norm)?);
        }
    }
    Ok(ShellBaseDeformationCheck { design_moments: base.design_moments, bottom_directions, top_directions })
}

fn deformation_face(
    section: &RectangularRcSection,
    input: &ShellBaseServiceInput,
    moment: f64,
    norm: &dyn NormPlugin,
) -> Result<RcDeformationResult, AnalysisError> {
    let mut deformation = input.deformation.clone();
    deformation.moments.fill(moment);
    check_rc_deformation(section, &input.materials, &deformation, norm)
}

fn check_face(
    input: &ShellBaseServiceInput,
    section: &RectangularRcSection,
    moment: f64,
    axial_compression: f64,
    bars: ShellFaceBars,
    norm: &dyn NormPlugin,
) -> Result<ShellServiceFaceCheck, AnalysisError> {
    let service = check_rc_service_nm(section, &input.materials, input.combination, RcDemand { axial_compression, moment }, norm)?;
    let concrete_tensile_stress = 6.0 * moment.abs() / input.base.thickness.powi(2) - axial_compression / input.base.thickness;
    let cracking_input = RcCrackingInput {
        width: 1.0,
        height: input.base.thickness,
        effective_depth: bars.effective_depth,
        neutral_axis: service.neutral_axis,
        reinforcement_area: bars.area,
        cover: input.base.cover,
        bar_diameter: bars.diameter(norm)?,
        steel_stress: service.maximum_tensile_steel_stress,
        concrete_tensile_stress,
        ..input.cracking
    };
    let cracking = if service.neutral_axis > 0.0 && service.neutral_axis < input.base.thickness {
        Some(check_rc_cracking(
            &cracking_input,
            input.bond,
            RcStrainDistribution::Bending,
            input.environment,
            input.sensitivity,
            input.crack_combination,
            norm,
        )?)
    } else if service.neutral_axis <= 0.0 {
        Some(check_rc_pure_tension_cracking(&cracking_input, input.bond, input.environment, input.sensitivity, input.crack_combination, norm)?)
    } else {
        None
    };
    Ok(ShellServiceFaceCheck { service, cracking })
}
