// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Seismic axial limits and dynamic axial effects for RC walls and columns.

use crate::{AnalysisError, EntityKind, RcMaterials};
use bimopen_structure_norm_api::{ChoiceId, NormPlugin};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RcDuctilityClass {
    #[default]
    High,
    Medium,
}

impl RcDuctilityClass {
    /// As the module of the code takes it.
    pub fn id(self) -> ChoiceId {
        match self {
            Self::High => "High",
            Self::Medium => "Medium",
        }
        .into()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RcElementKind {
    Wall,
    #[default]
    Column,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcAxialCheck {
    pub coefficient: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_rc_seismic_axial(
    materials: &RcMaterials,
    gross_area: f64,
    ductility: RcDuctilityClass,
    element: RcElementKind,
    axial_compression: f64,
    norm: &dyn NormPlugin,
) -> Result<RcAxialCheck, AnalysisError> {
    if !gross_area.is_finite()
        || gross_area <= 0.0
        || !materials.concrete_design_strength.is_finite()
        || materials.concrete_design_strength <= 0.0
        || !axial_compression.is_finite()
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let coefficient = norm.seismic_axial_ratio(element == RcElementKind::Wall, &ductility.id())?;
    let capacity = coefficient * materials.concrete_design_strength * gross_area;
    let utilization = axial_compression.max(0.0) / capacity;
    Ok(RcAxialCheck { coefficient, capacity, utilization, satisfied: utilization <= 1.0 })
}

/// The moments [My, Mz] a compressed column is checked for with the least eccentricity e of the code: those of the
/// analysis when one of them is already N·e or more, otherwise N·e about one axis at a time, each with its own sign.
pub fn rc_minimum_eccentricity_moments(
    axial_compression: f64,
    moments: [f64; 2],
    effective_length: f64,
    norm: &dyn NormPlugin,
) -> Result<Vec<[f64; 2]>, AnalysisError> {
    if !axial_compression.is_finite() || !moments.iter().all(|moment| moment.is_finite()) || !effective_length.is_finite() || effective_length <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let least = axial_compression.max(0.0) * norm.concrete_least_eccentricity(effective_length)?;
    if moments.iter().any(|moment| moment.abs() >= least) {
        return Ok(vec![moments]);
    }
    let raised = |moment: f64| if moment < 0.0 { -least } else { least };
    Ok(vec![[raised(moments[0]), moments[1]], [moments[0], raised(moments[1])]])
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcWeakWallAxialRange {
    pub additional: f64,
    pub minimum: f64,
    pub maximum: f64,
}

pub fn rc_weak_wall_dynamic_axial_range(gravity_axial: f64, behaviour_factor: f64, norm: &dyn NormPlugin) -> Result<RcWeakWallAxialRange, AnalysisError> {
    if !gravity_axial.is_finite() || !behaviour_factor.is_finite() || behaviour_factor <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let additional = norm.weak_wall_axial_share(behaviour_factor)? * gravity_axial.abs();
    Ok(RcWeakWallAxialRange { additional, minimum: gravity_axial - additional, maximum: gravity_axial + additional })
}
