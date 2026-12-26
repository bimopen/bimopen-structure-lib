// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shear envelope along the height of reinforced-concrete walls in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcWallShearDiagramInput {
    pub wall_length: f64,
    pub wall_height: f64,
    pub storey_count: u32,
    pub storey_height: f64,
    pub base_shear: f64,
    /// Amplified shear at a third of the wall height (VB).
    pub top_shear: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcWallShearDiagramPoint {
    pub critical_height: f64,
    pub shear: f64,
}

pub fn rc_wall_critical_height(input: &RcWallShearDiagramInput, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    validate(input)?;
    Ok(norm.wall_dissipative_height(input.wall_height, input.wall_length, input.storey_count, input.storey_height)?)
}

pub fn rc_wall_shear_at(input: &RcWallShearDiagramInput, height: f64, norm: &dyn NormPlugin) -> Result<RcWallShearDiagramPoint, AnalysisError> {
    let critical_height = rc_wall_critical_height(input, norm)?;
    if !height.is_finite() || height < 0.0 || height > input.wall_height {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let shear = norm.wall_shear_envelope(input.wall_height, input.base_shear, input.top_shear, height)?;
    Ok(RcWallShearDiagramPoint { critical_height, shear })
}

fn validate(input: &RcWallShearDiagramInput) -> Result<(), AnalysisError> {
    if !input.wall_length.is_finite()
        || input.wall_length <= 0.0
        || !input.wall_height.is_finite()
        || input.wall_height <= 0.0
        || input.storey_count == 0
        || !input.storey_height.is_finite()
        || input.storey_height <= 0.0
        || !input.base_shear.is_finite()
        || input.base_shear < 0.0
        || !input.top_shear.is_finite()
        || input.top_shear < 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    Ok(())
}
