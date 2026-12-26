// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Service horizontal-load resistance of rigidly connected masonry infills in SI units.

use crate::{AnalysisError, EntityKind, infill_arch::section_moment};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct InfillHorizontalInput {
    pub height: f64,
    pub length: f64,
    pub connected_thickness: f64,
    pub weight: f64,
    pub masonry_strength: f64,
    pub horizontal_line_load: f64,
    pub load_height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InfillHorizontalCheck {
    pub base_stress: f64,
    pub middle_stress: f64,
    pub base_moment: f64,
    pub middle_moment: f64,
    pub horizontal_demand: f64,
    pub force_capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_infill_horizontal_load(input: &InfillHorizontalInput, norm: &dyn NormPlugin) -> Result<InfillHorizontalCheck, AnalysisError> {
    if !input.height.is_finite()
        || input.height <= 0.0
        || !input.length.is_finite()
        || input.length <= 0.0
        || !input.connected_thickness.is_finite()
        || input.connected_thickness <= 0.0
        || !input.weight.is_finite()
        || input.weight < 0.0
        || !input.masonry_strength.is_finite()
        || input.masonry_strength <= 0.0
        || !input.horizontal_line_load.is_finite()
        || input.horizontal_line_load < 0.0
        || !input.load_height.is_finite()
        || input.load_height <= 0.0
        || input.load_height >= input.height
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: 0 });
    }

    let area = input.length * input.connected_thickness;
    let base_stress = input.weight / area;
    let middle_weight = input.weight * (input.height - input.load_height) / input.height;
    let middle_stress = middle_weight / area;
    let stress_block = norm.masonry_stress_block()?;
    if base_stress > stress_block * input.masonry_strength {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: 0 });
    }
    let base_moment = section_moment(input.connected_thickness, input.length, base_stress, stress_block * input.masonry_strength);
    let middle_moment = section_moment(input.connected_thickness, input.length, middle_stress, stress_block * input.masonry_strength);
    let force_capacity = (base_moment + middle_moment * input.height / (input.height - input.load_height)) / input.load_height;
    let horizontal_demand = input.horizontal_line_load * input.length;
    let utilization = if force_capacity > 0.0 {
        horizontal_demand / force_capacity
    } else if horizontal_demand == 0.0 {
        0.0
    } else {
        f64::INFINITY
    };

    Ok(InfillHorizontalCheck {
        base_stress,
        middle_stress,
        base_moment,
        middle_moment,
        horizontal_demand,
        force_capacity,
        utilization,
        satisfied: horizontal_demand <= force_capacity,
    })
}
