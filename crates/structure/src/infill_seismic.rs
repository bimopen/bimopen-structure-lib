// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Out-of-plane seismic demand for non-structural infill panels in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::{ComponentInput, NormPlugin};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct InfillSeismicActionInput {
    pub ground_acceleration_ratio: f64,
    /// Those of the code for the subsoil and the relief of the site.
    pub soil_factor: f64,
    pub topographic_factor: f64,
    pub element_period: f64,
    pub building_period: f64,
    pub centre_height: f64,
    pub building_height: f64,
    pub weight: f64,
    pub behaviour_factor: f64,
    pub isolated_structure: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InfillSeismicActionResult {
    pub soil_factor: f64,
    pub topographic_factor: f64,
    pub acceleration_ratio: f64,
    pub force: f64,
}

pub fn check_infill_seismic_action(input: &InfillSeismicActionInput, norm: &dyn NormPlugin) -> Result<InfillSeismicActionResult, AnalysisError> {
    let positive = [input.ground_acceleration_ratio, input.soil_factor, input.topographic_factor, input.weight, input.behaviour_factor];
    if positive.into_iter().any(|value| !value.is_finite() || value <= 0.0) || !(0.0..=input.building_height).contains(&input.centre_height) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: 0 });
    }
    let site_factor = input.soil_factor * input.topographic_factor;
    let acceleration_ratio = norm.component_acceleration(&ComponentInput {
        ground_acceleration_ratio: input.ground_acceleration_ratio * site_factor,
        element_period: input.element_period,
        building_period: input.building_period,
        centre_height: if input.isolated_structure { 0.0 } else { input.centre_height },
        building_height: input.building_height,
    })?;
    let force = acceleration_ratio * input.weight / input.behaviour_factor;

    Ok(InfillSeismicActionResult { soil_factor: input.soil_factor, topographic_factor: input.topographic_factor, acceleration_ratio, force })
}
