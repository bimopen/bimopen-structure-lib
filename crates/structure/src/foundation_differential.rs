// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Differential settlement and rotation checks for foundations in SI units.

use crate::{AnalysisError, EntityKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoundationDifferentialInput {
    pub settlements: Vec<f64>,
    pub distance: f64,
    pub limit: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoundationDifferentialCheck {
    pub maximum: f64,
    pub minimum: f64,
    pub differential: f64,
    pub rotation: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_foundation_differential(input: &FoundationDifferentialInput) -> Result<FoundationDifferentialCheck, AnalysisError> {
    if input.settlements.is_empty()
        || input.settlements.iter().any(|value| value.is_nan())
        || !input.distance.is_finite()
        || input.distance <= 0.0
        || !input.limit.is_finite()
        || input.limit <= 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    let maximum = input.settlements.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let minimum = input.settlements.iter().copied().fold(f64::INFINITY, f64::min);
    let differential = if maximum.is_infinite() { f64::INFINITY } else { maximum - minimum };
    let rotation = differential / input.distance;
    let utilization = rotation / input.limit;

    Ok(FoundationDifferentialCheck { maximum, minimum, differential, rotation, utilization, satisfied: utilization <= 1.0 })
}
