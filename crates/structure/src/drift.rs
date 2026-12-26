// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Inter-storey drift over the limit of the code, in SI units.

use crate::{AnalysisError, EntityKind};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriftInput {
    pub lower: [f64; 3],
    pub upper: [f64; 3],
    pub story_height: f64,
    /// `DriftLimit::ratio` of the code.
    pub limit: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriftCheck {
    pub drift: [f64; 3],
    pub ratio: [f64; 3],
    pub limit: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_drift(input: &DriftInput) -> Result<DriftCheck, AnalysisError> {
    let positive = [input.story_height, input.limit].into_iter().all(|value| value.is_finite() && value > 0.0);
    if !positive || !input.lower.iter().chain(&input.upper).all(|value| value.is_finite()) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let drift = std::array::from_fn(|axis| (input.upper[axis] - input.lower[axis]).abs());
    let ratio = std::array::from_fn(|axis| drift[axis] / input.story_height);
    let limit = input.limit;
    // The drift is horizontal; a vertical shortening is not one.
    let utilization = ratio[0].max(ratio[1]) / limit;
    Ok(DriftCheck { drift, ratio, limit, utilization, satisfied: utilization <= 1.0 })
}
