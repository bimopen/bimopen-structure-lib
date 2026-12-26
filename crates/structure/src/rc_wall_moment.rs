// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Critical-height shift of linear moment envelopes for reinforced-concrete walls in SI units.

use crate::{AnalysisError, EntityKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcWallMomentDiagramInput {
    pub wall_height: f64,
    pub critical_height: f64,
    pub base_moment: f64,
    pub top_moment: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcWallMomentDiagramPoint {
    pub source_height: f64,
    pub moment: f64,
}

pub fn rc_wall_shifted_moment_at(input: &RcWallMomentDiagramInput, height: f64) -> Result<RcWallMomentDiagramPoint, AnalysisError> {
    if !input.wall_height.is_finite()
        || input.wall_height <= 0.0
        || !input.critical_height.is_finite()
        || input.critical_height < 0.0
        || !input.base_moment.is_finite()
        || !input.top_moment.is_finite()
        || !height.is_finite()
        || height < 0.0
        || height > input.wall_height
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let source_height = (height - input.critical_height).max(0.0);
    let moment = input.base_moment + (input.top_moment - input.base_moment) * source_height / input.wall_height;
    Ok(RcWallMomentDiagramPoint { source_height, moment })
}
