// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Empirical NSPT bearing-pressure check for shallow foundations in SI units.

use crate::{AnalysisError, EntityKind};
use serde::{Deserialize, Serialize};

const KGF_CM2_TO_PA: f64 = 98_066.5;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoundationNsptInput {
    pub width: f64,
    pub depth: f64,
    pub blow_count: f64,
    pub demand_pressure: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoundationNsptCheck {
    pub depth_factor: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_foundation_nspt(input: &FoundationNsptInput) -> Result<FoundationNsptCheck, AnalysisError> {
    if !input.width.is_finite()
        || input.width <= 0.0
        || !input.depth.is_finite()
        || input.depth < 0.0
        || !input.blow_count.is_finite()
        || input.blow_count <= 0.0
        || !input.demand_pressure.is_finite()
        || input.demand_pressure < 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    let depth_factor = (1.0 + 0.33 * input.depth / input.width).min(1.33);
    // Meyerhof (1956/1965) allowable pressure: q = N/F1 * Kd for B <= 1.2 m and q = N/F2 * ((B + 0.3)/B)^2 * Kd
    // for B > 1.2 m (F1 < F2), so the width term belongs to the wide branch and the pressure decreases with B.
    let shape_and_blows = if input.width <= 1.2 { input.blow_count / 0.4 } else { ((input.width + 0.3) / input.width).powi(2) * input.blow_count / 0.6 };
    let capacity = 0.020394 * KGF_CM2_TO_PA * shape_and_blows * depth_factor;
    let utilization = input.demand_pressure / capacity;

    Ok(FoundationNsptCheck { depth_factor, capacity, utilization, satisfied: utilization <= 1.0 })
}
