// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sliding shear resistance of reinforced-concrete walls on construction joints in SI units.

use crate::i18n::tr;
use crate::verification::value;
use crate::{AnalysisError, EntityKind, RcMaterials, UnverifiedReason, VerificationValue};
use bimopen_structure_norm_api::{NormPlugin, WallSliding};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcSlidingInput {
    pub vertical_area: f64,
    pub inclined_area: f64,
    pub inclined_angle_degrees: f64,
    pub wall_length: f64,
    pub wall_thickness: f64,
    pub neutral_axis_ratio: f64,
    pub axial_compression: f64,
    pub moment: f64,
    pub shear: f64,
    /// hw of the whole wall, which says whether it is squat; the report and the redesign read it from the model.
    pub wall_height: Option<f64>,
}

/// Beyond it a size given with the check is another one than that of the model, m.
const SIZE_TOLERANCE: f64 = 1.0e-3;

impl RcSlidingInput {
    /// The same plane on the wall of the model: its height hw, thickness and length lw.
    pub(crate) fn on_wall(self, height: f64, [thickness, length]: [f64; 2]) -> Self {
        Self { wall_height: Some(height), wall_thickness: thickness, wall_length: length, ..self }
    }

    /// The length and the thickness given with the check that are not those of the model, which are used instead.
    pub(crate) fn replaced_sizes(&self, [thickness, length]: [f64; 2]) -> Vec<VerificationValue> {
        [
            ("lw data, sostituita da quella del modello [m]", self.wall_length, length),
            ("bw dato, sostituito da quello del modello [m]", self.wall_thickness, thickness),
        ]
        .into_iter()
        .filter(|(_, given, model)| (given - model).abs() > SIZE_TOLERANCE)
        .map(|(label, given, _)| value(label, given))
        .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcSlidingCheck {
    pub shear_ratio: f64,
    pub dowel_capacity: f64,
    pub inclined_capacity: f64,
    pub friction_capacity: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub inclined_satisfied: bool,
    /// Whether the code asks the inclined bars alone for a share of the shear; `None` without the height of the wall.
    pub inclined_due: Option<bool>,
    /// Of the conditions that could be checked: see `unverified`.
    pub satisfied: bool,
}

impl RcSlidingCheck {
    /// The condition on the inclined bars, when the height of the wall that decides it is missing.
    pub fn unverified(&self) -> Option<UnverifiedReason> {
        let message = || tr("Scorrimento, quota delle barre inclinate: manca l'altezza della parete").to_string();
        self.inclined_due.is_none().then(|| UnverifiedReason::Refused { message: message() })
    }
}

pub fn check_rc_sliding(
    input: &RcSlidingInput,
    materials: &RcMaterials,
    concrete_characteristic_strength: f64,
    norm: &dyn NormPlugin,
) -> Result<RcSlidingCheck, AnalysisError> {
    if !input.vertical_area.is_finite()
        || input.vertical_area < 0.0
        || !input.inclined_area.is_finite()
        || input.inclined_area < 0.0
        || input.vertical_area + input.inclined_area <= 0.0
        || !input.inclined_angle_degrees.is_finite()
        || input.inclined_angle_degrees <= 0.0
        || input.inclined_angle_degrees > 90.0
        || !input.wall_length.is_finite()
        || input.wall_length <= 0.0
        || !input.wall_thickness.is_finite()
        || input.wall_thickness <= 0.0
        || !input.neutral_axis_ratio.is_finite()
        || input.neutral_axis_ratio <= 0.0
        || input.neutral_axis_ratio > 1.0
        || !input.axial_compression.is_finite()
        || !input.moment.is_finite()
        || !input.shear.is_finite()
        || input.shear == 0.0
        || input.wall_height.is_some_and(|height| !height.is_finite() || height <= 0.0)
        || !concrete_characteristic_strength.is_finite()
        || concrete_characteristic_strength <= 0.0
        || !materials.concrete_design_strength.is_finite()
        || materials.concrete_design_strength <= 0.0
        || !materials.steel_design_strength.is_finite()
        || materials.steel_design_strength <= 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    let shear_ratio = input.moment / (input.shear * input.wall_length);
    if !shear_ratio.is_finite() || shear_ratio <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let plane = norm.wall_sliding(&WallSliding {
        height: input.wall_height,
        vertical_area: input.vertical_area,
        inclined_area: input.inclined_area,
        inclined_angle: input.inclined_angle_degrees.to_radians(),
        length: input.wall_length,
        thickness: input.wall_thickness,
        neutral_axis_ratio: input.neutral_axis_ratio,
        axial_compression: input.axial_compression,
        moment: input.moment,
        characteristic_strength: concrete_characteristic_strength,
        design_strength: materials.concrete_design_strength,
        bar_strength: materials.steel_design_strength,
    })?;
    let (dowel_capacity, inclined_capacity, friction_capacity) = (plane.dowels, plane.inclined, plane.friction);
    let capacity = dowel_capacity + inclined_capacity + friction_capacity;
    if !capacity.is_finite() || capacity <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let utilization = input.shear.abs() / capacity;
    let inclined_satisfied = inclined_capacity > plane.inclined_share * input.shear.abs();
    let satisfied = utilization <= 1.0 && (plane.inclined_due != Some(true) || inclined_satisfied);
    Ok(RcSlidingCheck {
        shear_ratio,
        dowel_capacity,
        inclined_capacity,
        friction_capacity,
        capacity,
        utilization,
        inclined_satisfied,
        inclined_due: plane.inclined_due,
        satisfied,
    })
}
