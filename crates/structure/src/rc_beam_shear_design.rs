// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Capacity-design shear of reinforced-concrete beams in SI units.

use crate::{AnalysisError, EntityKind, RcDuctilityClass};
use bimopen_structure_norm_api::{CapacityProtected, NormPlugin};

pub fn rc_beam_design_shear(
    permanent_line_load: f64,
    variable_line_load: f64,
    psi2: f64,
    length: f64,
    left_moment: f64,
    right_moment: f64,
    ductility_class: RcDuctilityClass,
    norm: &dyn NormPlugin,
) -> Result<f64, AnalysisError> {
    if !permanent_line_load.is_finite()
        || permanent_line_load < 0.0
        || !variable_line_load.is_finite()
        || variable_line_load < 0.0
        || !psi2.is_finite()
        || psi2 < 0.0
        || !length.is_finite()
        || length <= 0.0
        || !left_moment.is_finite()
        || left_moment < 0.0
        || !right_moment.is_finite()
        || right_moment < 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let overstrength = norm.overstrength_factor(CapacityProtected::ConcreteBeamShear, &ductility_class.id())?;
    let gravity_shear = (permanent_line_load + psi2 * variable_line_load) * length / 2.0;
    let plastic_shear = overstrength * (left_moment + right_moment) / length;
    Ok(gravity_shear + plastic_shear)
}
