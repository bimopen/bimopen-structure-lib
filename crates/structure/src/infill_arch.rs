// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Out-of-plane arch-mechanism resistance of rigidly connected masonry infills in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct InfillArchInput {
    pub height: f64,
    pub length: f64,
    pub connected_thickness: f64,
    pub weight: f64,
    pub masonry_strength: f64,
    pub seismic_force: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InfillArchCheck {
    pub base_stress: f64,
    pub middle_stress: f64,
    pub base_moment: f64,
    pub middle_moment: f64,
    pub distributed_capacity: f64,
    pub force_capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_infill_arch_mechanism(input: &InfillArchInput, norm: &dyn NormPlugin) -> Result<InfillArchCheck, AnalysisError> {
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
        || !input.seismic_force.is_finite()
        || input.seismic_force < 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: 0 });
    }

    let area = input.length * input.connected_thickness;
    let base_stress = input.weight / area;
    let middle_stress = input.weight / (2.0 * area);
    let stress_block = norm.masonry_stress_block()?;
    if base_stress > stress_block * input.masonry_strength {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: 0 });
    }
    let base_moment = section_moment(input.connected_thickness, input.length, base_stress, stress_block * input.masonry_strength);
    let middle_moment = section_moment(input.connected_thickness, input.length, middle_stress, stress_block * input.masonry_strength);
    let distributed_capacity = 4.0 * (base_moment + 2.0 * middle_moment) / (input.height * input.height);
    let force_capacity = distributed_capacity * input.height;
    let utilization = if force_capacity > 0.0 {
        input.seismic_force / force_capacity
    } else if input.seismic_force == 0.0 {
        0.0
    } else {
        f64::INFINITY
    };

    Ok(InfillArchCheck {
        base_stress,
        middle_stress,
        base_moment,
        middle_moment,
        distributed_capacity,
        force_capacity,
        utilization,
        satisfied: input.seismic_force <= force_capacity,
    })
}

/// `strength` is that of the uniform stress on the compressed zone.
pub(crate) fn section_moment(thickness: f64, length: f64, stress: f64, strength: f64) -> f64 {
    thickness * thickness * length * stress / 2.0 * (1.0 - stress / strength)
}
