// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bearing-pressure check on the effective area of eccentric foundations in SI units.

use crate::{AnalysisError, EntityKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoundationEffectiveBearingInput {
    pub axial_force: f64,
    pub width: f64,
    pub length: f64,
    pub moment_width: f64,
    pub moment_length: f64,
    pub capacity_pressure: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoundationEffectiveBearingCheck {
    pub effective_width: f64,
    pub effective_length: f64,
    pub effective_area: f64,
    pub average_pressure: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_foundation_effective_bearing(input: &FoundationEffectiveBearingInput) -> Result<FoundationEffectiveBearingCheck, AnalysisError> {
    if !input.axial_force.is_finite()
        || input.axial_force <= 0.0
        || !input.width.is_finite()
        || input.width <= 0.0
        || !input.length.is_finite()
        || input.length <= 0.0
        || !input.moment_width.is_finite()
        || !input.moment_length.is_finite()
        || !input.capacity_pressure.is_finite()
        || input.capacity_pressure <= 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    let effective_width = input.width - 2.0 * (input.moment_width / input.axial_force).abs();
    let effective_length = input.length - 2.0 * (input.moment_length / input.axial_force).abs();
    if effective_width <= 0.0 || effective_length <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let effective_area = effective_width * effective_length;
    let average_pressure = input.axial_force / effective_area;
    let utilization = average_pressure / input.capacity_pressure;

    Ok(FoundationEffectiveBearingCheck { effective_width, effective_length, effective_area, average_pressure, utilization, satisfied: utilization <= 1.0 })
}
