// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Columns wrapped with composites: concrete, and masonry without inner bars.

use crate::frp::{check_sheet, positive};
use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::{ConfinedShape, FrpConfinement, FrpSheet, NormPlugin, StrengthenedMaterial};

pub(crate) fn check_shape(shape: ConfinedShape) -> Result<(), AnalysisError> {
    match shape {
        ConfinedShape::Round { diameter } => positive(&[diameter]),
        ConfinedShape::Rectangular { sides, .. } => positive(&sides),
    }
}

/// fl,eff at a strain of the sheet: the hoop over the radius, for the share that the code lets count.
pub fn frp_confining_pressure(
    wrap: &FrpConfinement,
    sheet: &FrpSheet,
    strain: f64,
    material: StrengthenedMaterial,
    norm: &dyn NormPlugin,
) -> Result<f64, AnalysisError> {
    check_sheet(sheet)?;
    check_shape(wrap.shape)?;
    positive(&[wrap.spacing, strain])?;
    if wrap.spacing < sheet.width * (1.0 - 1.0e-12) || !(0.0..std::f64::consts::FRAC_PI_2).contains(&wrap.fibre_angle) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let pressure = norm.polymer_confinement(wrap, sheet, material)?;
    Ok(pressure.efficiency * sheet.area() / wrap.spacing * sheet.elastic_modulus * strain / pressure.radius)
}
