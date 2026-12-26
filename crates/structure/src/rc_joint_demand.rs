// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Seismic shear demand of reinforced-concrete beam-column joints in SI units.

use crate::{AnalysisError, EntityKind, RcDuctilityClass, RcJointLocation};
use bimopen_structure_norm_api::{CapacityProtected, NormPlugin};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcJointDemandInput {
    pub upper_beam_area: f64,
    pub lower_beam_area: f64,
    pub longitudinal_strength: f64,
    pub column_shear: f64,
    pub location: RcJointLocation,
    pub ductility_class: RcDuctilityClass,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcJointDemand {
    pub signed_shear: f64,
    pub shear: f64,
}

pub fn rc_joint_shear_demand(input: &RcJointDemandInput, norm: &dyn NormPlugin) -> Result<RcJointDemand, AnalysisError> {
    if !input.upper_beam_area.is_finite()
        || input.upper_beam_area < 0.0
        || !input.lower_beam_area.is_finite()
        || input.lower_beam_area < 0.0
        || !input.longitudinal_strength.is_finite()
        || input.longitudinal_strength <= 0.0
        || !input.column_shear.is_finite()
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let overstrength = norm.overstrength_factor(CapacityProtected::ConcreteJointShear, &input.ductility_class.id())?;
    let area = match input.location {
        RcJointLocation::Interior => input.upper_beam_area + input.lower_beam_area,
        RcJointLocation::Exterior => input.upper_beam_area,
    };
    if area <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let signed_shear = overstrength * area * input.longitudinal_strength - input.column_shear;

    Ok(RcJointDemand { signed_shear, shear: signed_shear.abs() })
}
