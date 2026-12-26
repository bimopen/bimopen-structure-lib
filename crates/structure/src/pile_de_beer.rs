// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! De Beer estimate of unit shaft resistance from CPT tip resistance in SI units.

use crate::{AnalysisError, EntityKind};

pub fn pile_de_beer_unit_resistance(tip_resistance: f64) -> Result<f64, AnalysisError> {
    if !tip_resistance.is_finite() || tip_resistance <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let divisor = if tip_resistance >= 20.0e6 { 200.0 } else { 150.0 };
    Ok(tip_resistance / divisor)
}
