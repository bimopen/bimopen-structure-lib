// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::{AnalysisError, EntityKind, MaterialData};
use bimopen_structure_norm_api::NormPlugin;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FibreCheck {
    pub design_elastic_modulus: f64,
    pub design_strength: f64,
    pub satisfied: bool,
}

/// Rupture of a polymer sheet: debonding is `frp_bond`.
pub fn check_fibre(data: &MaterialData, stress: f64, strain: f64, norm: &dyn NormPlugin) -> Result<FibreCheck, AnalysisError> {
    let limits = norm.composite_factor_limits()?;
    let values = [
        data.fibre_elastic_modulus,
        data.fibre_environment_factor,
        data.fibre_gamma,
        data.fibre_gamma_delamination,
        data.fibre_thickness,
        data.fibre_strength,
        data.fibre_strain,
        stress,
        strain,
    ];
    if !values.iter().all(|value| value.is_finite())
        || data.fibre_elastic_modulus <= 0.0
        || !(limits.environment[0]..=limits.environment[1]).contains(&data.fibre_environment_factor)
        || data.fibre_gamma < limits.least_partial
        || data.fibre_gamma_delamination <= 0.0
        || data.fibre_thickness <= 0.0
        || data.fibre_strength <= 0.0
        || data.fibre_strain <= 0.0
        || stress < 0.0
        || strain < 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Material, index: 0 });
    }
    let design = |value: f64| norm.composite_design_value(value, data.fibre_environment_factor, data.fibre_gamma);
    let design_strength = design(data.fibre_strength)?;
    let satisfied = stress <= design_strength && strain <= design(data.fibre_strain)?;
    Ok(FibreCheck { design_elastic_modulus: data.fibre_elastic_modulus, design_strength, satisfied })
}

/// Debonding of a reinforced mortar from its end.
pub fn check_frcm(data: &MaterialData, stress: f64, strain: f64, norm: &dyn NormPlugin) -> Result<FibreCheck, AnalysisError> {
    let limits = norm.composite_factor_limits()?;
    let values = [
        data.fibre_elastic_modulus,
        data.fibre_environment_factor,
        data.fibre_gamma,
        data.fibre_gamma_delamination,
        data.fibre_thickness,
        data.frcm_conventional_limit,
        data.frcm_ultimate_stress,
        data.fibre_strain,
        stress,
        strain,
    ];
    if !values.iter().all(|value| value.is_finite())
        || data.fibre_elastic_modulus <= 0.0
        || !(limits.environment[0]..=limits.environment[1]).contains(&data.fibre_environment_factor)
        || data.fibre_gamma < limits.least_partial
        || data.fibre_gamma_delamination <= 0.0
        || data.fibre_thickness <= 0.0
        || data.frcm_conventional_limit <= 0.0
        || data.frcm_ultimate_stress <= 0.0
        || data.fibre_strain <= 0.0
        || stress < 0.0
        || strain < 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Material, index: 0 });
    }
    let strain_limit = crate::frcm_debonding_strain(&crate::frcm::frcm_system(data), 1.0, norm)?;
    let design_strength = strain_limit * data.fibre_elastic_modulus;
    Ok(FibreCheck { design_elastic_modulus: data.fibre_elastic_modulus, design_strength, satisfied: stress <= design_strength && strain <= strain_limit })
}
