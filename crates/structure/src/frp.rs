// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Fibre-reinforced polymer sheets glued on concrete and masonry. What they can carry is a rule of the code.

use crate::i18n::trf;
use crate::{AnalysisError, EntityKind, MaterialData};
use bimopen_structure_norm_api::{FibreSystem, FrpBond, FrpSheet, FrpSupport, NormPlugin};

pub(crate) fn positive(values: &[f64]) -> Result<(), AnalysisError> {
    if values.iter().all(|value| value.is_finite() && *value > 0.0) {
        Ok(())
    } else {
        Err(AnalysisError::InvalidProperties { entity: EntityKind::Material, index: 0 })
    }
}

pub(crate) fn frp_sheet(data: &MaterialData, layers: u32, width: f64) -> FrpSheet {
    FrpSheet {
        elastic_modulus: data.fibre_elastic_modulus,
        thickness: data.fibre_thickness * f64::from(layers),
        width,
        ultimate_strain: data.fibre_strain,
        environment_factor: data.fibre_environment_factor,
        rupture_factor: data.fibre_gamma,
        debonding_factor: data.fibre_gamma_delamination,
    }
}

pub(crate) fn check_sheet(sheet: &FrpSheet) -> Result<(), AnalysisError> {
    positive(&[
        sheet.elastic_modulus,
        sheet.thickness,
        sheet.width,
        sheet.ultimate_strain,
        sheet.environment_factor,
        sheet.rupture_factor,
        sheet.debonding_factor,
        1.0 + f64::EPSILON - sheet.environment_factor,
    ])
}

pub fn frp_rupture_strain(sheet: &FrpSheet, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    Ok(norm.composite_design_value(sheet.ultimate_strain, sheet.environment_factor, sheet.rupture_factor)?)
}

/// Debonding of a sheet on concrete or masonry; `load_factor` is the one of the code for the debonding from a crack.
pub fn frp_bond(sheet: &FrpSheet, support: &FrpSupport, system: FibreSystem, load_factor: f64, norm: &dyn NormPlugin) -> Result<FrpBond, AnalysisError> {
    check_sheet(sheet)?;
    positive(&[support.compression_strength, support.tension_strength, support.confidence_factor, support.width])?;
    positive(support.joint_spacing.as_slice())?;
    if sheet.width / support.width > 1.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Material, index: 0 });
    }
    Ok(norm.polymer_bond(sheet, support, system, load_factor)?)
}

/// What is to be said beside the stresses of a bond.
pub fn frp_bond_note(bond: &FrpBond) -> Option<String> {
    let percent = format!("{:.0}", 100.0 * bond.joint_factor);
    bond.joints_assumed.then(|| trf("Passo dei giunti della muratura non dato: tensione di distacco ridotta al {percent} %", &[("percent", &percent)]))
}
