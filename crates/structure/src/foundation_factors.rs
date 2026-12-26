// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bearing-capacity factors from soil friction angle in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::{FoundationBearingFactors, NormPlugin};

pub fn foundation_bearing_factors(friction_angle: f64, norm: &dyn NormPlugin) -> Result<FoundationBearingFactors, AnalysisError> {
    if !friction_angle.is_finite() || !(0.0..std::f64::consts::FRAC_PI_2).contains(&friction_angle) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    Ok(norm.foundation_bearing_factors(friction_angle)?)
}
