// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Curvature ductility capacity of reinforced-concrete walls in SI units.

use crate::{AnalysisError, EntityKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcWallCurvatureInput {
    pub ultimate_curvature: f64,
    pub yield_curvature: f64,
    pub demand: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcWallCurvatureCheck {
    pub capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_rc_wall_curvature(input: &RcWallCurvatureInput) -> Result<RcWallCurvatureCheck, AnalysisError> {
    if !input.ultimate_curvature.is_finite()
        || input.ultimate_curvature <= 0.0
        || input.ultimate_curvature < input.yield_curvature
        || !input.yield_curvature.is_finite()
        || input.yield_curvature <= 0.0
        || !input.demand.is_finite()
        || input.demand <= 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    let capacity = input.ultimate_curvature / input.yield_curvature;
    let utilization = input.demand / capacity;
    Ok(RcWallCurvatureCheck { capacity, utilization, satisfied: utilization <= 1.0 })
}
