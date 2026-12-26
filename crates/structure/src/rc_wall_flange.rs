// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Effective flange width of composite reinforced-concrete walls in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::NormPlugin;

pub fn rc_wall_effective_flange_width(
    actual_flange_width: f64,
    wall_height_above: f64,
    adjacent_web_distance: f64,
    norm: &dyn NormPlugin,
) -> Result<f64, AnalysisError> {
    if !actual_flange_width.is_finite()
        || actual_flange_width < 0.0
        || !wall_height_above.is_finite()
        || wall_height_above <= 0.0
        || !adjacent_web_distance.is_finite()
        || adjacent_web_distance <= 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    Ok(norm.wall_flange_width(actual_flange_width, wall_height_above, adjacent_web_distance)?)
}
