// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Capacity-design shear of reinforced-concrete columns in SI units.

use crate::{AnalysisError, EntityKind, RcDuctilityClass};
use bimopen_structure_norm_api::{CapacityProtected, NormPlugin};

pub fn rc_column_design_shear(
    upper_moment: f64,
    lower_moment: f64,
    length: f64,
    ductility_class: RcDuctilityClass,
    norm: &dyn NormPlugin,
) -> Result<f64, AnalysisError> {
    if !upper_moment.is_finite() || upper_moment < 0.0 || !lower_moment.is_finite() || lower_moment < 0.0 || !length.is_finite() || length <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let overstrength = norm.overstrength_factor(CapacityProtected::ConcreteColumnShear, &ductility_class.id())?;
    Ok(overstrength * (upper_moment + lower_moment) / length)
}
