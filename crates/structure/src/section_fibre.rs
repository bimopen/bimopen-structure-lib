// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Monotone fibre-section response using polygonal cells and uniaxial stress–strain curves.

use crate::{AnalysisError, CustomSectionData, EntityKind, UniaxialMaterial, polygon_properties};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectionFibre {
    pub position: [f64; 2],
    pub area: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FibreResponse {
    pub axial_tension: f64,
    pub moment: f64,
    pub minimum_strain: f64,
    pub maximum_strain: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FibreResponsePoint {
    pub curvature: f64,
    pub axial_strain: f64,
    pub response: FibreResponse,
}

pub fn fibre_mesh(points: &[[f64; 2]], grid: usize) -> Result<Vec<SectionFibre>, AnalysisError> {
    let properties = polygon_properties(points, grid).map_err(|_| AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 })?;
    let section = CustomSectionData { points: points.to_vec(), grid };
    let grid = grid.clamp(16, 96);
    let minimum = [points.iter().map(|point| point[0]).fold(f64::INFINITY, f64::min), points.iter().map(|point| point[1]).fold(f64::INFINITY, f64::min)];
    let maximum =
        [points.iter().map(|point| point[0]).fold(f64::NEG_INFINITY, f64::max), points.iter().map(|point| point[1]).fold(f64::NEG_INFINITY, f64::max)];
    let dx = (maximum[0] - minimum[0]) / grid as f64;
    let dy = (maximum[1] - minimum[1]) / grid as f64;
    let area = dx * dy;
    let mut fibres = Vec::new();
    for row in 0..grid {
        for column in 0..grid {
            let point = [minimum[0] + (column as f64 + 0.5) * dx, minimum[1] + (row as f64 + 0.5) * dy];
            if section.contains_point(point[0], point[1]) {
                fibres.push(SectionFibre { position: [point[0] - properties.centroid[0], point[1] - properties.centroid[1]], area });
            }
        }
    }
    if fibres.is_empty() { Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 }) } else { Ok(fibres) }
}

pub fn fibre_response(fibres: &[SectionFibre], material: &UniaxialMaterial, axial_strain: f64, curvature: f64) -> Result<FibreResponse, AnalysisError> {
    if fibres.is_empty()
        || !fibres.iter().all(|fibre| fibre.position.iter().all(|value| value.is_finite()) && fibre.area.is_finite() && fibre.area > 0.0)
        || !axial_strain.is_finite()
        || !curvature.is_finite()
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let mut response = FibreResponse { axial_tension: 0.0, moment: 0.0, minimum_strain: f64::INFINITY, maximum_strain: f64::NEG_INFINITY };
    for fibre in fibres {
        let strain = axial_strain - curvature * fibre.position[1];
        let stress = material.response(strain).ok_or(AnalysisError::InvalidProperties { entity: EntityKind::Material, index: 0 })?;
        response.axial_tension += stress * fibre.area;
        response.moment -= stress * fibre.area * fibre.position[1];
        response.minimum_strain = response.minimum_strain.min(strain);
        response.maximum_strain = response.maximum_strain.max(strain);
    }
    if response.axial_tension.is_finite() && response.moment.is_finite() {
        Ok(response)
    } else {
        Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 })
    }
}

pub fn fibre_moment_curvature(
    fibres: &[SectionFibre],
    material: &UniaxialMaterial,
    target_axial_tension: f64,
    curvatures: &[f64],
) -> Result<Vec<FibreResponsePoint>, AnalysisError> {
    if !target_axial_tension.is_finite() || curvatures.is_empty() || !curvatures.iter().all(|value| value.is_finite()) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let mut output = Vec::with_capacity(curvatures.len());
    for &curvature in curvatures {
        let axial_strain = solve_axial_strain(fibres, material, target_axial_tension, curvature)?;
        output.push(FibreResponsePoint { curvature, axial_strain, response: fibre_response(fibres, material, axial_strain, curvature)? });
    }
    Ok(output)
}

fn solve_axial_strain(fibres: &[SectionFibre], material: &UniaxialMaterial, target: f64, curvature: f64) -> Result<f64, AnalysisError> {
    let mut range = material.yield_deformation.abs().max(material.end_deformation.abs()).max(0.01);
    let mut low = -range;
    let mut high = range;
    let mut low_residual = fibre_response(fibres, material, low, curvature)?.axial_tension - target;
    let mut high_residual = fibre_response(fibres, material, high, curvature)?.axial_tension - target;
    for _ in 0..20 {
        if low_residual <= 0.0 && high_residual >= 0.0 {
            break;
        }
        range *= 2.0;
        low = -range;
        high = range;
        low_residual = fibre_response(fibres, material, low, curvature)?.axial_tension - target;
        high_residual = fibre_response(fibres, material, high, curvature)?.axial_tension - target;
    }
    if low_residual > 0.0 || high_residual < 0.0 {
        return Err(AnalysisError::NotConverged { iterations: 100 });
    }
    for _ in 0..100 {
        let middle = (low + high) * 0.5;
        let residual = fibre_response(fibres, material, middle, curvature)?.axial_tension - target;
        if residual.abs() <= 1.0e-10 * target.abs().max(1.0) {
            return Ok(middle);
        }
        if residual < 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    Ok((low + high) * 0.5)
}
