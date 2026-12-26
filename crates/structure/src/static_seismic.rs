// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Equivalent static seismic base shear and height-distributed nodal loads in SI units.

use crate::{AnalysisError, AnalysisModel, EntityKind, ModalMode, NodeLoad, ResponseSpectrum, Settings, V3, solve_modal};
use bimopen_structure_norm_api::NormPlugin;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeismicDirection {
    X,
    Y,
    Z,
}

impl SeismicDirection {
    fn axis(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }
}

#[derive(Clone, Debug)]
pub struct StaticSeismicInput {
    pub case: usize,
    pub weight_case: usize,
    pub direction: SeismicDirection,
    /// T1; without it, that of the mode with the greatest mass along the direction.
    pub period: Option<f64>,
    pub characteristic_period: Option<f64>,
    pub lambda: Option<f64>,
    /// Design spectrum: Sd already holds q.
    pub spectrum: ResponseSpectrum,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StaticSeismicResult {
    pub period: f64,
    pub total_weight: f64,
    pub base_shear: f64,
    /// λ: the one given, or that of the code.
    pub lambda: f64,
    pub nodal_loads: Vec<NodeLoad>,
}

pub fn solve_static_seismic(model: &AnalysisModel, input: &StaticSeismicInput, norm: &dyn NormPlugin) -> Result<StaticSeismicResult, AnalysisError> {
    if input.case >= model.load_cases.len() || input.weight_case >= model.load_cases.len() {
        return Err(AnalysisError::InvalidLoadCase { case: input.case.max(input.weight_case) });
    }
    let period = match input.period {
        Some(period) if period.is_finite() && period > 0.0 => period,
        Some(_) => return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 }),
        None => main_period(model, input.weight_case, input.direction)?,
    };
    if input.characteristic_period.is_some_and(|period| !period.is_finite() || period <= 0.0)
        || input.lambda.is_some_and(|lambda| !lambda.is_finite() || lambda <= 0.0)
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let (weights, total_weight) = nodal_weights(model, input.weight_case, input.direction);
    if total_weight <= 0.0 || !total_weight.is_finite() {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let levels = storey_count(model, &weights);
    // λ belongs to the horizontal components.
    let vertical = (input.direction == SeismicDirection::Z).then_some(1.0);
    let lambda = match input.lambda.or(vertical) {
        Some(lambda) => lambda,
        None => norm.static_seismic_lambda(period, input.characteristic_period, levels)?,
    };
    // Fh = Sd(T1)·W·λ/g.
    let base_shear = input.spectrum.evaluate(period)? * total_weight * lambda / 9.81;
    let base_z = model.nodes.iter().map(|node| node.position.z).fold(f64::INFINITY, f64::min);
    // The vertical action does not go with the height: it follows the weights.
    let shares = if input.direction == SeismicDirection::Z {
        vec![0.0; weights.len()]
    } else {
        let share = |(node, weight): (&crate::Node, &f64)| Ok(norm.lateral_force_shape(node.position.z - base_z)? * weight);
        model.nodes.iter().zip(&weights).map(share).collect::<Result<Vec<f64>, AnalysisError>>()?
    };
    let denominator = shares.iter().sum::<f64>();
    let nodal_loads = weights
        .into_iter()
        .zip(shares)
        .enumerate()
        .map(|(index, (weight, share))| {
            let ratio = if denominator > 0.0 { share / denominator } else { weight / total_weight * 9.81 };
            let force = match input.direction {
                SeismicDirection::X => V3::new(base_shear * ratio, 0.0, 0.0),
                SeismicDirection::Y => V3::new(0.0, base_shear * ratio, 0.0),
                SeismicDirection::Z => V3::new(0.0, 0.0, base_shear * ratio),
            };
            NodeLoad { case: input.case, node: index, force, moment: V3::ZERO }
        })
        .collect();
    Ok(StaticSeismicResult { period, total_weight, base_shear, lambda, nodal_loads })
}

/// The mode with the greatest mass along an axis.
pub(crate) fn main_mode(modes: &[ModalMode], axis: usize) -> Option<&ModalMode> {
    modes.iter().max_by(|a, b| a.participation[axis].total_cmp(&b.participation[axis]))
}

/// Period of the main mode along a direction. More modes are computed until those left out cannot carry more mass than it.
fn main_period(model: &AnalysisModel, weight_case: usize, direction: SeismicDirection) -> Result<f64, AnalysisError> {
    let axis = direction.axis();
    let (heavy, case) = crate::seismic_demand::with_masses(model, &[(weight_case, 1.0)]);
    let settings = Settings { load_case: case, ..Settings::default() };
    let mut modes = solve_modal(&heavy, 1, &settings)?.modes;
    let mut step = 1;
    loop {
        modes.iter().try_for_each(ModalMode::held)?;
        // None of the modes so far may move along the direction.
        let main = main_mode(&modes, axis).filter(|mode| mode.participation[axis] > 1.0e-9);
        let left_out = 1.0 - modes.iter().map(|mode| mode.participation[axis]).sum::<f64>();
        if let Some(mode) = main.filter(|mode| mode.participation[axis] >= left_out) {
            return Ok(mode.period);
        }
        match solve_modal(&heavy, modes.len() + step, &settings) {
            Ok(more) => {
                modes = more.modes;
                step *= 2;
            }
            Err(_) if step > 1 => step = 1,
            Err(error) => return Err(error),
        }
    }
}

/// The number of storeys (orizzontamenti) above the base used for λ: the distinct elevations above the lowest node that carry a horizontal
/// member or a horizontal shell. A model without horizontal elements (a stick model) counts the
/// distinct elevations above the base that carry weight. The base itself and the intermediate
/// nodes of the columns are not storeys.
fn storey_count(model: &AnalysisModel, weights: &[f64]) -> usize {
    let levels = storey_elevations(model);
    if !levels.is_empty() {
        return levels.len();
    }
    let base_z = model.nodes.iter().map(|node| node.position.z).fold(f64::INFINITY, f64::min);
    let loaded = model.nodes.iter().zip(weights).filter(|(node, weight)| **weight > 0.0 && node.position.z > base_z + TOLERANCE);
    distinct(loaded.map(|(node, _)| node.position.z).collect()).len()
}

const TOLERANCE: f64 = 1.0e-6;

fn distinct(mut levels: Vec<f64>) -> Vec<f64> {
    levels.sort_by(f64::total_cmp);
    levels.dedup_by(|a, b| (*a - *b).abs() <= TOLERANCE);
    levels
}

/// Elevations above the lowest node that carry a horizontal member or shell, in increasing order.
pub(crate) fn storey_elevations(model: &AnalysisModel) -> Vec<f64> {
    let base_z = model.nodes.iter().map(|node| node.position.z).fold(f64::INFINITY, f64::min);
    let levels: Vec<f64> = model
        .members
        .iter()
        .map(|member| (model.nodes[member.start].position.z, model.nodes[member.end].position.z))
        .filter(|(start, end)| (start - end).abs() <= TOLERANCE)
        .map(|(start, _)| start)
        .chain(model.shells.iter().filter_map(|shell| {
            let first = model.nodes[*shell.nodes.first()?].position.z;
            shell.nodes.iter().all(|node| (model.nodes[*node].position.z - first).abs() <= TOLERANCE).then_some(first)
        }))
        .filter(|z| *z > base_z + TOLERANCE)
        .collect();
    distinct(levels)
}

pub fn seismic_mass(model: &AnalysisModel, case: usize, direction: SeismicDirection) -> f64 {
    nodal_weights(model, case, direction).1 / 9.81
}

/// Mass of every node, and the total weight.
pub(crate) fn nodal_weights(model: &AnalysisModel, case: usize, direction: SeismicDirection) -> (Vec<f64>, f64) {
    let mut weights = vec![0.0; model.nodes.len()];
    let factor = model.load_cases[case].self_weight_factor;
    for member in &model.members {
        let a = model.nodes[member.start].position;
        let b = model.nodes[member.end].position;
        let length = (b - a).len();
        let mass = model.materials[member.material].density * model.sections[member.section].area * length * factor;
        weights[member.start] += mass / 2.0;
        weights[member.end] += mass / 2.0;
    }
    for shell in &model.shells {
        let shares = shell_areas(model, shell);
        let mass = model.materials[shell.material].density * shell.thickness * factor;
        for (index, node) in shell.nodes.iter().enumerate() {
            weights[*node] += mass * shares[index];
        }
    }
    for (weight, mass) in weights.iter_mut().zip(crate::load_masses(model, &[(case, 1.0)])) {
        *weight += mass;
    }
    for (index, node) in model.nodes.iter().enumerate() {
        weights[index] += node.mass[direction.axis()];
    }
    let total = weights.iter().sum::<f64>() * 9.81;
    (weights, total)
}

/// The unit normal of a shell (Newell's method).
pub(crate) fn shell_normal(model: &AnalysisModel, shell: &crate::Shell) -> V3 {
    let points: Vec<V3> = shell.nodes.iter().map(|node| model.nodes[*node].position).collect();
    let mut normal = V3::ZERO;
    for index in 1..points.len().saturating_sub(1) {
        normal = normal + (points[index] - points[0]).cross(points[index + 1] - points[0]);
    }
    normal.normalized()
}

/// The area of a shell of three or four nodes that goes to each of them, in the plane of the shell.
pub(crate) fn shell_areas(model: &AnalysisModel, shell: &crate::Shell) -> Vec<f64> {
    let positions: Vec<V3> = shell.nodes.iter().map(|node| model.nodes[*node].position).collect();
    let x = (positions[1] - positions[0]).normalized();
    let y = shell_normal(model, shell).cross(x);
    let coordinates: Vec<[f64; 2]> = positions
        .iter()
        .map(|point| {
            let relative = *point - positions[0];
            [relative.dot(x), relative.dot(y)]
        })
        .collect();
    if positions.len() == 3 {
        let area = (positions[1] - positions[0]).cross(positions[2] - positions[0]).len() / 2.0;
        return vec![area / 3.0; 3];
    }
    let mut shares = vec![0.0; 4];
    let weight = 1.0 / 3.0_f64.sqrt();
    for (xi, eta) in [(-weight, -weight), (weight, -weight), (weight, weight), (-weight, weight)] {
        let shape = [(1.0 - xi) * (1.0 - eta) / 4.0, (1.0 + xi) * (1.0 - eta) / 4.0, (1.0 + xi) * (1.0 + eta) / 4.0, (1.0 - xi) * (1.0 + eta) / 4.0];
        let d_xi = [-(1.0 - eta) / 4.0, (1.0 - eta) / 4.0, (1.0 + eta) / 4.0, -(1.0 + eta) / 4.0];
        let d_eta = [-(1.0 - xi) / 4.0, -(1.0 + xi) / 4.0, (1.0 + xi) / 4.0, (1.0 - xi) / 4.0];
        let mut j = [[0.0; 2]; 2];
        for node in 0..4 {
            j[0][0] += coordinates[node][0] * d_xi[node];
            j[0][1] += coordinates[node][1] * d_xi[node];
            j[1][0] += coordinates[node][0] * d_eta[node];
            j[1][1] += coordinates[node][1] * d_eta[node];
        }
        let determinant = j[0][0] * j[1][1] - j[0][1] * j[1][0];
        for node in 0..4 {
            shares[node] += shape[node] * determinant;
        }
    }
    shares
}
