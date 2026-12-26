// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Combined shear and torsion concrete-strut check for rectangular RC members.

use crate::rc_shear::struts;
use crate::{
    AnalysisError, EntityKind, RcMaterials, RcShearCheck, RcShearReinforcement, RcTorsionCheck, RcTorsionReinforcement, RectangularRcSection, check_rc_shear,
    check_rc_torsion,
};
use bimopen_structure_norm_api::NormPlugin;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcShearTorsionCheck {
    pub shear: RcShearCheck,
    pub torsion: RcTorsionCheck,
    pub interaction: f64,
    pub satisfied: bool,
}

pub fn check_rc_shear_torsion(
    section: &RectangularRcSection,
    materials: &RcMaterials,
    shear_reinforcement: &RcShearReinforcement,
    torsion_reinforcement: &RcTorsionReinforcement,
    axial_compression: f64,
    shear_demand: f64,
    torsion_demand: f64,
    norm: &dyn NormPlugin,
) -> Result<RcShearTorsionCheck, AnalysisError> {
    let truss = norm.concrete_truss()?;
    let of = |cot_theta: f64, strength_factor: f64| struts(cot_theta, strength_factor, &truss)[0];
    let shear_cot = of(shear_reinforcement.cot_theta, shear_reinforcement.strut_strength_factor);
    if (shear_cot - of(torsion_reinforcement.cot_theta, torsion_reinforcement.strut_strength_factor)).abs() > 1.0e-9 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let shear = check_rc_shear(section, materials, shear_reinforcement, axial_compression, shear_demand, norm)?;
    let torsion = check_rc_torsion(section, materials, torsion_reinforcement, torsion_demand, norm)?;
    let interaction = norm.concrete_strut_interaction(shear_demand.abs() / shear.concrete_capacity, torsion_demand.abs() / torsion.concrete_capacity)?;
    let satisfied = interaction <= 1.0 && shear.satisfied && torsion.satisfied;
    Ok(RcShearTorsionCheck { shear, torsion, interaction, satisfied })
}
