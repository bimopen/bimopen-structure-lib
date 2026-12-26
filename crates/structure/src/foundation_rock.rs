// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! RQD reduction of shallow-foundation bearing capacity on rock in SI units.

use crate::{AnalysisError, EntityKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoundationRockInput {
    pub intact_capacity: f64,
    pub rqd: f64,
    pub demand_pressure: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoundationRockCheck {
    pub reduction_factor: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_foundation_rock(input: &FoundationRockInput) -> Result<FoundationRockCheck, AnalysisError> {
    if !input.intact_capacity.is_finite()
        || input.intact_capacity < 0.0
        || !input.rqd.is_finite()
        || !(0.0..=1.0).contains(&input.rqd)
        || !input.demand_pressure.is_finite()
        || input.demand_pressure < 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    let reduction_factor = input.rqd * input.rqd;
    let capacity = input.intact_capacity * reduction_factor;
    let utilization = if capacity > 0.0 {
        input.demand_pressure / capacity
    } else if input.demand_pressure == 0.0 {
        0.0
    } else {
        f64::INFINITY
    };

    Ok(FoundationRockCheck { reduction_factor, capacity, utilization, satisfied: input.demand_pressure <= capacity })
}
