// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Elastic cracked-section service stresses for rectangular RC bending in SI units.

use crate::{AnalysisError, EntityKind, RcDemand, RectangularRcSection};
use bimopen_structure_norm_api::{NormPlugin, RcServiceCombination};
use serde::{Deserialize, Serialize};

/// Zero means not given: the check refuses it. A modular ratio of zero is that of the code.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcServiceMaterials {
    pub concrete_characteristic_strength: f64,
    pub steel_characteristic_strength: f64,
    pub modular_ratio: f64,
}

impl Default for RcServiceMaterials {
    fn default() -> Self {
        Self { concrete_characteristic_strength: 0.0, steel_characteristic_strength: 0.0, modular_ratio: 0.0 }
    }
}

impl RcServiceMaterials {
    /// With the modular ratio of the code where it gives none.
    fn completed(mut self, norm: &dyn NormPlugin) -> Result<Self, AnalysisError> {
        if self.modular_ratio == 0.0 {
            self.modular_ratio = norm.concrete_modular_ratio()?;
        }
        Ok(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcServiceCheck {
    pub neutral_axis: f64,
    pub concrete_stress: f64,
    pub maximum_steel_stress: f64,
    pub maximum_tensile_steel_stress: f64,
    pub concrete_limit: f64,
    pub steel_limit: Option<f64>,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_rc_service(
    section: &RectangularRcSection,
    materials: &RcServiceMaterials,
    combination: RcServiceCombination,
    moment: f64,
    norm: &dyn NormPlugin,
) -> Result<RcServiceCheck, AnalysisError> {
    let materials = &materials.completed(norm)?;
    let valid = section.width.is_finite()
        && section.height.is_finite()
        && section.width > 0.0
        && section.height > 0.0
        && materials.concrete_characteristic_strength.is_finite()
        && materials.concrete_characteristic_strength > 0.0
        && materials.steel_characteristic_strength.is_finite()
        && materials.steel_characteristic_strength > 0.0
        && materials.modular_ratio.is_finite()
        && materials.modular_ratio > 0.0
        && moment.is_finite()
        && !section.reinforcement.is_empty()
        && section
            .reinforcement
            .iter()
            .all(|layer| layer.area.is_finite() && layer.area >= 0.0 && layer.depth.is_finite() && layer.depth >= 0.0 && layer.depth <= section.height)
        && section.reinforcement.iter().any(|layer| layer.area > 0.0);
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let sign = if moment < 0.0 { -1.0 } else { 1.0 };
    let layers: Vec<_> = section
        .reinforcement
        .iter()
        .map(|layer| {
            let depth = if sign > 0.0 { layer.depth } else { section.height - layer.depth };
            (layer.area, depth)
        })
        .collect();
    let total_area: f64 = layers.iter().map(|(area, _)| area).sum();
    let weighted_area: f64 = layers.iter().map(|(area, depth)| area * depth).sum();
    let a = 0.5 * section.width;
    let b = materials.modular_ratio * total_area;
    let c = -materials.modular_ratio * weighted_area;
    let neutral_axis = (-b + (b * b - 4.0 * a * c).sqrt()) / (2.0 * a);
    if !neutral_axis.is_finite() || neutral_axis <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let denominator = section.width * neutral_axis * neutral_axis / 3.0
        + materials.modular_ratio * layers.iter().map(|(area, depth)| area * (depth - neutral_axis).powi(2) / neutral_axis).sum::<f64>();
    let concrete_stress = moment.abs() / denominator;
    let maximum_steel_stress =
        layers.iter().map(|(_, depth)| materials.modular_ratio * concrete_stress * (depth - neutral_axis).abs() / neutral_axis).fold(0.0_f64, f64::max);
    service_check_from_stresses(materials, combination, neutral_axis, concrete_stress, maximum_steel_stress, maximum_steel_stress, norm)
}

pub fn check_rc_service_nm(
    section: &RectangularRcSection,
    materials: &RcServiceMaterials,
    combination: RcServiceCombination,
    demand: RcDemand,
    norm: &dyn NormPlugin,
) -> Result<RcServiceCheck, AnalysisError> {
    let materials = &materials.completed(norm)?;
    check_rc_service(section, materials, combination, 0.0, norm)?;
    if !demand.axial_compression.is_finite() || !demand.moment.is_finite() {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    if demand.axial_compression == 0.0 {
        return check_rc_service(section, materials, combination, demand.moment, norm);
    }
    let reinforcement_area = section.reinforcement.iter().map(|layer| layer.area).sum::<f64>();
    if demand.moment == 0.0 {
        if demand.axial_compression > 0.0 {
            let transformed_area = section.width * section.height + (materials.modular_ratio - 1.0) * reinforcement_area;
            let concrete_stress = demand.axial_compression / transformed_area;
            return service_check_from_stresses(materials, combination, section.height, concrete_stress, materials.modular_ratio * concrete_stress, 0.0, norm);
        }
        let steel_stress = -demand.axial_compression / reinforcement_area;
        return service_check_from_stresses(materials, combination, 0.0, 0.0, steel_stress, steel_stress, norm);
    }
    let sign = if demand.moment < 0.0 { -1.0 } else { 1.0 };
    let moment = demand.moment.abs();
    let layers: Vec<_> = section.reinforcement.iter().map(|layer| (layer.area, if sign > 0.0 { layer.depth } else { section.height - layer.depth })).collect();
    let coefficients = |x: f64| {
        let (concrete_force, concrete_moment) = if x <= 0.0 {
            (0.0, 0.0)
        } else if x < section.height {
            (section.width * x * x / 2.0, section.width * (x * x * section.height / 4.0 - x.powi(3) / 6.0))
        } else {
            (section.width * section.height * (x - section.height * 0.5), section.width * section.height.powi(3) / 12.0)
        };
        let steel_force = materials.modular_ratio * layers.iter().map(|(area, depth)| area * (x - depth)).sum::<f64>();
        let steel_moment = materials.modular_ratio * layers.iter().map(|(area, depth)| area * (x - depth) * (section.height * 0.5 - depth)).sum::<f64>();
        (concrete_force + steel_force, concrete_moment + steel_moment)
    };
    let ratio = moment / demand.axial_compression;
    let residual = |x: f64| {
        let (axial, moment) = coefficients(x);
        moment - ratio * axial
    };
    let evaluate = |x: f64| {
        let (axial_coefficient, moment_coefficient) = coefficients(x);
        if axial_coefficient.abs() <= 1.0e-14 {
            return None;
        }
        let scale = demand.axial_compression / axial_coefficient;
        let concrete_stress = if x > 0.0 { scale * x } else { 0.0 };
        if concrete_stress < 0.0 {
            return None;
        }
        let calculated_moment = scale * moment_coefficient;
        let tolerance = 1.0e-7 * (moment + demand.axial_compression.abs() * section.height + 1.0);
        if (calculated_moment - moment).abs() > tolerance {
            return None;
        }
        let maximum_steel_stress = layers.iter().map(|(_, depth)| (materials.modular_ratio * scale * (depth - x)).abs()).fold(0.0_f64, f64::max);
        let maximum_tensile_steel_stress =
            layers.iter().map(|(_, depth)| materials.modular_ratio * scale * (depth - x)).fold(0.0_f64, |maximum, stress| maximum.max(stress));
        Some(service_check_from_stresses(materials, combination, x, concrete_stress, maximum_steel_stress, maximum_tensile_steel_stress, norm))
    };
    const INTERVALS: usize = 2_048;
    for range_factor in [1.0, 10.0, 100.0, 1_000.0] {
        let range = section.height * range_factor;
        let mut previous_x = -range;
        let mut previous_residual = residual(previous_x);
        for step in 0..=INTERVALS {
            let x = -range + 2.0 * range * step as f64 / INTERVALS as f64;
            let value = residual(x);
            if value == 0.0
                && let Some(check) = evaluate(x)
            {
                return check;
            }
            if previous_residual.is_finite() && value.is_finite() && previous_residual.signum() != value.signum() {
                let mut low = previous_x;
                let mut high = x;
                let mut low_residual = previous_residual;
                for _ in 0..80 {
                    let middle = (low + high) * 0.5;
                    let middle_residual = residual(middle);
                    if low_residual.signum() == middle_residual.signum() {
                        low = middle;
                        low_residual = middle_residual;
                    } else {
                        high = middle;
                    }
                }
                if let Some(check) = evaluate((low + high) * 0.5) {
                    return check;
                }
            }
            previous_x = x;
            previous_residual = value;
        }
    }
    Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 })
}

fn service_check_from_stresses(
    materials: &RcServiceMaterials,
    combination: RcServiceCombination,
    neutral_axis: f64,
    concrete_stress: f64,
    maximum_steel_stress: f64,
    maximum_tensile_steel_stress: f64,
    norm: &dyn NormPlugin,
) -> Result<RcServiceCheck, AnalysisError> {
    let limits = norm.concrete_stress_limits(combination)?;
    let concrete_limit = limits.concrete * materials.concrete_characteristic_strength;
    let steel_limit = limits.steel.map(|share| share * materials.steel_characteristic_strength);
    let concrete_utilization = concrete_stress / concrete_limit;
    let steel_utilization = steel_limit.map_or(0.0, |limit| maximum_steel_stress / limit);
    let utilization = concrete_utilization.max(steel_utilization);
    Ok(RcServiceCheck {
        neutral_axis,
        concrete_stress,
        maximum_steel_stress,
        maximum_tensile_steel_stress,
        concrete_limit,
        steel_limit,
        utilization,
        satisfied: utilization <= 1.0,
    })
}
