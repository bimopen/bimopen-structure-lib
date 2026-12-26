// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Web shear and horizontal/vertical reinforcement checks for reinforced-concrete walls in SI units.

use crate::{AnalysisError, EntityKind, RcMaterials, RebarLayer, RectangularRcSection, check_rc_shear_no_reinforcement};
use bimopen_structure_norm_api::{NormPlugin, WallWeb};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcWallShearInput {
    pub wall_length: f64,
    pub wall_thickness: f64,
    pub vertical_area: f64,
    pub horizontal_ratio: f64,
    pub vertical_ratio: f64,
    pub moment: f64,
    pub axial_compression: f64,
    pub shear: f64,
    pub critical_region: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcWallShearCheck {
    pub shear_ratio: f64,
    pub eurocode_branch: bool,
    pub concrete_capacity: f64,
    pub horizontal_capacity: f64,
    pub vertical_capacity: f64,
    pub horizontal_utilization: f64,
    pub vertical_utilization: f64,
    pub satisfied: bool,
}

pub fn check_rc_wall_shear(
    input: &RcWallShearInput,
    materials: &RcMaterials,
    concrete_characteristic_strength: f64,
    concrete_safety_factor: f64,
    norm: &dyn NormPlugin,
) -> Result<RcWallShearCheck, AnalysisError> {
    if !input.wall_length.is_finite()
        || input.wall_length <= 0.0
        || !input.wall_thickness.is_finite()
        || input.wall_thickness <= 0.0
        || !input.vertical_area.is_finite()
        || input.vertical_area <= 0.0
        || !input.horizontal_ratio.is_finite()
        || input.horizontal_ratio < 0.0
        || !input.vertical_ratio.is_finite()
        || input.vertical_ratio < 0.0
        || !input.moment.is_finite()
        || !input.axial_compression.is_finite()
        || !input.shear.is_finite()
        || input.shear == 0.0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let shear_ratio = input.moment.abs() / (input.shear.abs() * input.wall_length);
    if !shear_ratio.is_finite() || shear_ratio <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    let section = RectangularRcSection {
        width: input.wall_thickness,
        height: input.wall_length,
        reinforcement: vec![RebarLayer { area: input.vertical_area, depth: norm.wall_lever_ratio()? * input.wall_length }],
    };
    let web = norm.wall_web(&WallWeb {
        shear_ratio,
        length: input.wall_length,
        thickness: input.wall_thickness,
        horizontal_ratio: input.horizontal_ratio,
        vertical_ratio: input.vertical_ratio,
        bar_strength: materials.steel_design_strength,
        axial_compression: input.axial_compression,
        dissipative: input.critical_region,
    })?;
    let concrete_capacity = if web.concrete_counts {
        check_rc_shear_no_reinforcement(
            &section,
            materials,
            concrete_characteristic_strength,
            concrete_safety_factor,
            input.axial_compression,
            input.shear,
            norm,
        )?
        .capacity
    } else {
        0.0
    };
    let horizontal_capacity = concrete_capacity + web.horizontal_bars;
    let horizontal_utilization = input.shear.abs() / horizontal_capacity;
    let vertical_utilization = if web.truss {
        0.0
    } else if web.vertical_capacity > 0.0 {
        web.vertical_demand / web.vertical_capacity
    } else {
        f64::INFINITY
    };
    Ok(RcWallShearCheck {
        shear_ratio,
        eurocode_branch: web.truss,
        concrete_capacity,
        horizontal_capacity,
        vertical_capacity: web.vertical_capacity,
        horizontal_utilization,
        vertical_utilization,
        satisfied: horizontal_utilization <= 1.0 && (web.truss || vertical_utilization <= 1.0),
    })
}
