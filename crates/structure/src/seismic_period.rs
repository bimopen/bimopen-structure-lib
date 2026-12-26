// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Fundamental-period estimate from elastic roof displacement in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::NormPlugin;

pub fn seismic_period_from_displacement(displacement: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    if !displacement.is_finite() || displacement <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    Ok(norm.approximate_period(displacement)?)
}
