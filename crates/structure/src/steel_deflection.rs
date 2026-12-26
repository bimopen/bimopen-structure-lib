// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Total and final deflection checks for steel beams in SI units.

use crate::{AnalysisError, EntityKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SteelDeflectionInput {
    pub permanent_deflection: f64,
    pub variable_deflection: f64,
    pub camber: f64,
    pub total_limit: f64,
    pub final_limit: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelDeflectionCheck {
    pub total_deflection: f64,
    pub final_deflection: f64,
    pub total_utilization: f64,
    pub final_utilization: f64,
    pub satisfied: bool,
}

pub fn check_steel_deflection(input: &SteelDeflectionInput) -> Result<SteelDeflectionCheck, AnalysisError> {
    if !input.permanent_deflection.is_finite()
        || !input.variable_deflection.is_finite()
        || !input.camber.is_finite()
        || !input.total_limit.is_finite()
        || input.total_limit <= 0.0
        || !input.final_limit.is_finite()
        || input.final_limit <= 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let total_deflection = input.permanent_deflection + input.variable_deflection;
    let final_deflection = total_deflection - input.camber;
    let total_utilization = total_deflection.abs() / input.total_limit;
    let final_utilization = final_deflection.abs() / input.final_limit;

    Ok(SteelDeflectionCheck {
        total_deflection,
        final_deflection,
        total_utilization,
        final_utilization,
        satisfied: total_utilization <= 1.0 && final_utilization <= 1.0,
    })
}
