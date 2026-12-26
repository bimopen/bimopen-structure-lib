// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! User-defined polygon sections with geometric properties and a numerical torsion mesh.

use crate::i18n::tr;
use crate::{AnalysisModel, Section};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CustomSectionData {
    pub points: Vec<[f64; 2]>,
    pub grid: usize,
}

impl CustomSectionData {
    pub fn contains_point(&self, x: f64, y: f64) -> bool {
        point_inside([x, y], &self.points)
    }
}

/// Properties of an outline drawn with x along the member's y axis and y upwards along its z axis:
/// `iy` is ∫y²dA, as for `Section::rectangular(width, height)`, and `ixy` keeps its sign.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PolygonProperties {
    pub area: f64,
    pub centroid: [f64; 2],
    pub iy: f64,
    pub iz: f64,
    pub ixy: f64,
    pub torsion: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CustomSectionError {
    NotEnoughPoints,
    NonFinite,
    Degenerate,
    SelfIntersection,
    MeshFailed,
}

impl CustomSectionError {
    pub fn message(self) -> String {
        match self {
            Self::NotEnoughPoints => tr("Servono almeno tre punti per la sezione poligonale").to_string(),
            Self::NonFinite => tr("Le coordinate della sezione devono essere finite").to_string(),
            Self::Degenerate => tr("Il poligono della sezione è degenere").to_string(),
            Self::SelfIntersection => tr("Il poligono della sezione si interseca").to_string(),
            Self::MeshFailed => tr("La mesh torsionale non converge").to_string(),
        }
    }
}

pub fn custom_section(model: &mut AnalysisModel, name: &str, points: &[[f64; 2]], grid: usize) -> Result<usize, CustomSectionError> {
    let properties = polygon_properties(points, grid)?;
    let index = model.sections.len();
    model.sections.push(Section {
        name: name.into(),
        area: properties.area,
        iy: properties.iy,
        iz: properties.iz,
        it: properties.torsion,
        ..Default::default()
    });
    model.project.custom_sections.insert(index, CustomSectionData { points: points.to_vec(), grid });
    Ok(index)
}

pub fn polygon_properties(points: &[[f64; 2]], grid: usize) -> Result<PolygonProperties, CustomSectionError> {
    if points.len() < 3 {
        return Err(CustomSectionError::NotEnoughPoints);
    }
    if !points.iter().flatten().all(|value| value.is_finite()) {
        return Err(CustomSectionError::NonFinite);
    }
    if self_intersects(points) {
        return Err(CustomSectionError::SelfIntersection);
    }
    let whole = crate::section_shape::Moments::of(points);
    if whole.area.abs() <= 1.0e-16 {
        return Err(CustomSectionError::Degenerate);
    }
    let area = whole.area.abs();
    let centroid = [whole.first[0] / whole.area, whole.first[1] / whole.area];
    let sign = whole.area.signum();
    let iy = sign * whole.second[1] - area * centroid[1].powi(2);
    let iz = sign * whole.second[0] - area * centroid[0].powi(2);
    let ixy = sign * whole.product - area * centroid[0] * centroid[1];
    let torsion = torsion_constant(points, grid)?;
    Ok(PolygonProperties { area, centroid, iy, iz, ixy, torsion })
}

fn self_intersects(points: &[[f64; 2]]) -> bool {
    for first in 0..points.len() {
        let a = points[first];
        let b = points[(first + 1) % points.len()];
        for second in first + 2..points.len() {
            if second + 1 >= points.len() && first == 0 {
                continue;
            }
            let c = points[second];
            let d = points[(second + 1) % points.len()];
            if segments_intersect(a, b, c, d) {
                return true;
            }
        }
    }
    false
}

fn segments_intersect(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let ab_c = orientation(a, b, c);
    let ab_d = orientation(a, b, d);
    let cd_a = orientation(c, d, a);
    let cd_b = orientation(c, d, b);
    (ab_c > 0.0 && ab_d < 0.0 || ab_c < 0.0 && ab_d > 0.0) && (cd_a > 0.0 && cd_b < 0.0 || cd_a < 0.0 && cd_b > 0.0)
}

fn orientation(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn torsion_constant(points: &[[f64; 2]], grid: usize) -> Result<f64, CustomSectionError> {
    let grid = grid.clamp(16, 96);
    let (minimum_x, maximum_x) =
        points.iter().map(|point| point[0]).fold((f64::INFINITY, f64::NEG_INFINITY), |(minimum, maximum), value| (minimum.min(value), maximum.max(value)));
    let (minimum_y, maximum_y) =
        points.iter().map(|point| point[1]).fold((f64::INFINITY, f64::NEG_INFINITY), |(minimum, maximum), value| (minimum.min(value), maximum.max(value)));
    let width = maximum_x - minimum_x;
    let height = maximum_y - minimum_y;
    if width <= 0.0 || height <= 0.0 {
        return Err(CustomSectionError::Degenerate);
    }
    let dx = width / grid as f64;
    let dy = height / grid as f64;
    let count = (grid + 1) * (grid + 1);
    let mut inside = vec![false; count];
    for row in 0..=grid {
        for column in 0..=grid {
            let point = [minimum_x + column as f64 * dx, minimum_y + row as f64 * dy];
            inside[row * (grid + 1) + column] = point_inside(point, points);
        }
    }
    let mut phi = vec![0.0; count];
    let mut converged = false;
    for _ in 0..20_000 {
        let mut maximum_delta = 0.0_f64;
        for row in 1..grid {
            for column in 1..grid {
                let index = row * (grid + 1) + column;
                if !inside[index] {
                    continue;
                }
                let x = (phi[index - 1] + phi[index + 1]) / (dx * dx);
                let y = (phi[index - grid - 1] + phi[index + grid + 1]) / (dy * dy);
                let value = (x + y + 2.0) / (2.0 / (dx * dx) + 2.0 / (dy * dy));
                let update = 1.7 * (value - phi[index]);
                phi[index] += update;
                maximum_delta = maximum_delta.max(update.abs());
            }
        }
        if maximum_delta < 1.0e-10 {
            converged = true;
            break;
        }
    }
    if !converged {
        return Err(CustomSectionError::MeshFailed);
    }
    Ok(2.0 * phi.iter().sum::<f64>() * dx * dy)
}

fn point_inside(point: [f64; 2], polygon: &[[f64; 2]]) -> bool {
    let mut inside = false;
    for index in 0..polygon.len() {
        let a = polygon[index];
        let b = polygon[(index + 1) % polygon.len()];
        if (a[1] > point[1]) != (b[1] > point[1]) && point[0] < (b[0] - a[0]) * (point[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangle_matches_analytic_geometry_and_torsion_within_mesh_tolerance() {
        let points = [[0.0, 0.0], [0.30, 0.0], [0.30, 0.50], [0.0, 0.50]];
        let properties = polygon_properties(&points, 64).expect("properties");
        assert!((properties.area - 0.15).abs() < 1.0e-12);
        assert!((properties.iy - 0.30 * 0.50_f64.powi(3) / 12.0).abs() < 1.0e-10);
        assert!((properties.iz - 0.50 * 0.30_f64.powi(3) / 12.0).abs() < 1.0e-10);
        let expected = crate::Section::rectangular("", 0.30, 0.50).it;
        assert!((properties.torsion - expected).abs() / expected < 0.15, "actual={}, expected={expected}", properties.torsion);
    }

    #[test]
    fn circle_torsion_matches_analytic_value_within_mesh_tolerance() {
        let points = (0..64)
            .map(|index| {
                let angle = std::f64::consts::TAU * f64::from(index) / 64.0;
                [0.15 * angle.cos(), 0.15 * angle.sin()]
            })
            .collect::<Vec<_>>();
        let properties = polygon_properties(&points, 72).expect("properties");
        let expected = std::f64::consts::PI * 0.15_f64.powi(4) / 2.0;
        assert!((properties.torsion - expected).abs() / expected < 0.15, "actual={}, expected={expected}", properties.torsion);
    }

    #[test]
    fn invalid_polygons_are_rejected_before_model_changes() {
        let mut model = AnalysisModel::demo();
        let before = model.clone();
        assert_eq!(custom_section(&mut model, "Bow", &[[0.0, 0.0], [1.0, 1.0], [0.0, 1.0], [1.0, 0.0]], 32), Err(CustomSectionError::SelfIntersection));
        assert_eq!(custom_section(&mut model, "Line", &[[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]], 32), Err(CustomSectionError::Degenerate));
        assert_eq!(model, before);
    }
}
