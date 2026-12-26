// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Serviceability curvature interpolation and deflection integration for RC bending in SI units.

use crate::{AnalysisError, EntityKind, RcServiceCombination, RcServiceMaterials, RectangularRcSection, check_rc_service};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};

/// Zero means not given: the check refuses it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcDeformationInput {
    pub span: f64,
    pub concrete_elastic_modulus: f64,
    pub cracking_moment: f64,
    pub tension_stiffening_coefficient: f64,
    pub initial_rotation: f64,
    pub moments: Vec<f64>,
}

impl Default for RcDeformationInput {
    fn default() -> Self {
        Self { span: 0.0, concrete_elastic_modulus: 0.0, cracking_moment: 0.0, tension_stiffening_coefficient: 1.0, initial_rotation: 0.0, moments: Vec::new() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcDeformationStation {
    pub position: f64,
    pub neutral_axis: f64,
    pub gross_curvature: f64,
    pub cracked_curvature: f64,
    pub interpolation_coefficient: f64,
    pub effective_curvature: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RcDeformationResult {
    pub gross_inertia: f64,
    pub stations: Vec<RcDeformationStation>,
    pub positions: Vec<f64>,
    pub deflections: Vec<f64>,
    pub maximum_absolute_deflection: f64,
}

pub fn check_rc_deformation(
    section: &RectangularRcSection,
    materials: &RcServiceMaterials,
    input: &RcDeformationInput,
    norm: &dyn NormPlugin,
) -> Result<RcDeformationResult, AnalysisError> {
    let valid = input.span.is_finite()
        && input.span > 0.0
        && input.concrete_elastic_modulus.is_finite()
        && input.concrete_elastic_modulus > 0.0
        && input.cracking_moment.is_finite()
        && input.cracking_moment > 0.0
        && input.tension_stiffening_coefficient.is_finite()
        && (0.0..=1.0).contains(&input.tension_stiffening_coefficient)
        && input.initial_rotation.is_finite()
        && !input.moments.is_empty()
        && input.moments.iter().all(|moment| moment.is_finite());
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }

    check_rc_service(section, materials, RcServiceCombination::Characteristic, 0.0, norm)?;
    let gross_inertia = section.width * section.height.powi(3) / 12.0;
    let segment_length = input.span / input.moments.len() as f64;
    let mut stations = Vec::with_capacity(input.moments.len());
    for (index, &moment) in input.moments.iter().enumerate() {
        let service = check_rc_service(section, materials, RcServiceCombination::Characteristic, moment, norm)?;
        let gross_curvature = moment / (input.concrete_elastic_modulus * gross_inertia);
        let cracked_curvature = moment.signum() * service.concrete_stress / (input.concrete_elastic_modulus * service.neutral_axis);
        let interpolation_coefficient = norm.concrete_cracked_share(input.tension_stiffening_coefficient, input.cracking_moment, moment)?;
        let effective_curvature = norm.concrete_effective_curvature(gross_curvature, cracked_curvature, interpolation_coefficient)?;
        stations.push(RcDeformationStation {
            position: (index as f64 + 0.5) * segment_length,
            neutral_axis: service.neutral_axis,
            gross_curvature,
            cracked_curvature,
            interpolation_coefficient,
            effective_curvature,
        });
    }

    let mut positions = Vec::with_capacity(stations.len() + 1);
    let mut deflections = Vec::with_capacity(stations.len() + 1);
    let mut rotation = input.initial_rotation;
    let mut deflection = 0.0;
    let mut maximum_absolute_deflection = 0.0_f64;
    positions.push(0.0);
    deflections.push(deflection);
    for (index, station) in stations.iter().enumerate() {
        let curvature_increment = station.effective_curvature * segment_length;
        deflection += (rotation - 0.5 * curvature_increment) * segment_length;
        rotation -= curvature_increment;
        maximum_absolute_deflection = maximum_absolute_deflection.max(deflection.abs());
        positions.push((index + 1) as f64 * segment_length);
        deflections.push(deflection);
    }

    Ok(RcDeformationResult { gross_inertia, stations, positions, deflections, maximum_absolute_deflection })
}
