// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cyclic shear resistance with axial, concrete, transverse-steel and ductility terms in SI units.

use crate::{AnalysisError, EntityKind, RcMaterials};
use bimopen_structure_norm_api::{NormPlugin, RcCyclicShear, RcOtherReading};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RcElementImportance {
    #[default]
    Primary,
    Secondary,
}

/// Zero means not given: the check refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcCyclicSection {
    pub height: f64,
    pub area: f64,
    pub neutral_axis_depth: f64,
    pub shear_span: f64,
    pub longitudinal_ratio: f64,
}

impl Default for RcCyclicSection {
    fn default() -> Self {
        Self { height: 0.0, area: 0.0, neutral_axis_depth: 0.0, shear_span: 0.0, longitudinal_ratio: 0.0 }
    }
}

impl RcCyclicSection {
    #[cfg(test)]
    pub(crate) fn sample() -> Self {
        Self { height: 0.40, area: 0.12, neutral_axis_depth: 0.04, shear_span: 1.0, longitudinal_ratio: 0.01 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RcCyclicDemand {
    pub axial_compression: f64,
    pub plastic_ductility: f64,
    pub transverse_capacity: f64,
    pub shear: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RcCyclicCheck {
    pub axial_capacity: f64,
    pub concrete_capacity: f64,
    pub transverse_capacity: f64,
    pub ductility_factor: f64,
    pub capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
    pub other_reading: Option<RcOtherReading>,
}

/// What the code asks of the member.
pub(crate) fn cyclic_shear(section: &RcCyclicSection, materials: &RcMaterials, importance: RcElementImportance, demand: RcCyclicDemand) -> RcCyclicShear {
    RcCyclicShear {
        height: section.height,
        area: section.area,
        neutral_axis_depth: section.neutral_axis_depth,
        shear_span: section.shear_span,
        longitudinal_ratio: section.longitudinal_ratio,
        concrete_strength: materials.concrete_design_strength,
        axial_compression: demand.axial_compression,
        plastic_ductility: demand.plastic_ductility,
        transverse_capacity: demand.transverse_capacity,
        primary: importance == RcElementImportance::Primary,
    }
}

pub fn check_rc_cyclic_shear(
    section: &RcCyclicSection,
    materials: &RcMaterials,
    importance: RcElementImportance,
    demand: RcCyclicDemand,
    norm: &dyn NormPlugin,
) -> Result<RcCyclicCheck, AnalysisError> {
    let valid = [section.height, section.area, section.shear_span, materials.concrete_design_strength, materials.steel_design_strength]
        .into_iter()
        .all(|value| value.is_finite() && value > 0.0)
        && section.neutral_axis_depth.is_finite()
        && section.neutral_axis_depth >= 0.0
        && section.neutral_axis_depth <= section.height
        && section.longitudinal_ratio.is_finite()
        && section.longitudinal_ratio >= 0.0
        && [demand.axial_compression, demand.plastic_ductility, demand.transverse_capacity, demand.shear].into_iter().all(f64::is_finite)
        && demand.plastic_ductility >= 0.0
        && demand.transverse_capacity >= 0.0;
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let resistance = norm.concrete_cyclic_shear(&cyclic_shear(section, materials, importance, demand))?;
    let capacity = resistance.capacity;
    let utilization = demand.shear.abs() / capacity;
    Ok(RcCyclicCheck {
        axial_capacity: resistance.axial,
        concrete_capacity: resistance.concrete,
        transverse_capacity: demand.transverse_capacity,
        ductility_factor: resistance.ductility_factor,
        capacity,
        utilization,
        satisfied: utilization <= 1.0,
        other_reading: resistance.other_reading,
    })
}
