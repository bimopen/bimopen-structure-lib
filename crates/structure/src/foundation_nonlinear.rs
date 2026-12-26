// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Duncan-Chang hyperbolic force-settlement response for foundations in SI units.

use crate::{AnalysisError, EntityKind};
use crate::{AnalysisModel, NodeLoad, Results, Settings, V3, solve};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NonlinearFoundationInput {
    pub ultimate_force: f64,
    pub initial_stiffness: f64,
    pub settlement: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NonlinearFoundationResponse {
    pub force: f64,
    pub tangent_stiffness: f64,
}

pub fn nonlinear_foundation_response(input: &NonlinearFoundationInput) -> Result<NonlinearFoundationResponse, AnalysisError> {
    if !input.ultimate_force.is_finite()
        || input.ultimate_force <= 0.0
        || !input.initial_stiffness.is_finite()
        || input.initial_stiffness <= 0.0
        || !input.settlement.is_finite()
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    // Duncan-Chang hyperbola F = s / (1/K + |s|/Qu): the asymptote |F| -> Qu must hold for both signs of s
    // (z axis upwards, so a compressive settlement is negative). Using the signed s made the spring stiffen and
    // diverge at s = -Qu/K in compression. dF/ds = (1/K) / (1/K + |s|/Qu)^2.
    let denominator = 1.0 / input.initial_stiffness + input.settlement.abs() / input.ultimate_force;
    if denominator == 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let force = input.settlement / denominator;
    let tangent_stiffness = 1.0 / input.initial_stiffness / (denominator * denominator);

    Ok(NonlinearFoundationResponse { force, tangent_stiffness })
}

pub fn nonlinear_foundation_settlement(force: f64, ultimate_force: f64, initial_stiffness: f64) -> Result<f64, AnalysisError> {
    if !force.is_finite()
        || !ultimate_force.is_finite()
        || ultimate_force <= 0.0
        || !initial_stiffness.is_finite()
        || initial_stiffness <= 0.0
        || force.abs() >= ultimate_force
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    // Inverse of F = s / (1/K + |s|/Qu): s = F / (K (1 - |F|/Qu)), odd in F.
    Ok(force / (initial_stiffness * (1.0 - force.abs() / ultimate_force)))
}

/// Zero means not given: the solver rejects it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NonlinearFoundationData {
    pub dof: usize,
    pub ultimate_force: f64,
    pub initial_stiffness: f64,
}

impl Default for NonlinearFoundationData {
    fn default() -> Self {
        Self { dof: 2, ultimate_force: 0.0, initial_stiffness: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NonlinearFoundationSettings {
    pub solver: Settings,
    pub displacement_tolerance: f64,
    pub force_tolerance: f64,
    pub max_iterations: usize,
}

impl Default for NonlinearFoundationSettings {
    fn default() -> Self {
        Self { solver: Settings::default(), displacement_tolerance: 1.0e-6, force_tolerance: 1.0e-6, max_iterations: 50 }
    }
}

#[derive(Clone, Debug)]
pub struct NonlinearFoundationResult {
    pub results: Results,
    pub iterations: usize,
    pub displacement_increment: f64,
    pub force_residual: f64,
}

#[derive(Clone, Copy)]
struct FoundationLinearization {
    node: usize,
    dof: usize,
    deformation: f64,
    force: f64,
    tangent: f64,
    ultimate_force: f64,
    initial_stiffness: f64,
}

pub fn solve_nonlinear_foundations(model: &AnalysisModel, settings: &NonlinearFoundationSettings) -> Result<NonlinearFoundationResult, AnalysisError> {
    if !settings.displacement_tolerance.is_finite()
        || settings.displacement_tolerance <= 0.0
        || !settings.force_tolerance.is_finite()
        || settings.force_tolerance <= 0.0
        || settings.max_iterations == 0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let has_nonlinear = model.node_foundations.values().any(|assignment| assignment.nonlinear.is_some());
    let load_norm = model
        .node_loads
        .iter()
        .filter(|load| load.case == settings.solver.load_case)
        .flat_map(|load| [load.force.x, load.force.y, load.force.z, load.moment.x, load.moment.y, load.moment.z])
        .map(|value| value * value)
        .sum::<f64>()
        .sqrt()
        .max(1.0);
    let mut current: Option<Results> = None;
    for iteration in 0..=settings.max_iterations {
        let (working, linearizations) = linearized_foundations(model, current.as_ref(), settings.solver.load_case)?;
        let next = solve(&working, &settings.solver)?;
        if !has_nonlinear {
            return Ok(NonlinearFoundationResult { results: next, iterations: 0, displacement_increment: 0.0, force_residual: 0.0 });
        }
        if let Some(previous) = &current {
            let difference = next
                .displacements
                .iter()
                .zip(&previous.displacements)
                .flat_map(|(next, previous)| next.iter().zip(previous.iter()).map(|(next, previous)| next - previous))
                .collect::<Vec<_>>();
            let scale = next.displacements.iter().flatten().map(|value| value * value).sum::<f64>().sqrt().max(1.0e-12);
            let increment = difference.iter().map(|value| value * value).sum::<f64>().sqrt() / scale;
            let residual = foundation_residual(&next, &linearizations)? / load_norm;
            if increment <= settings.displacement_tolerance && residual <= settings.force_tolerance {
                return Ok(NonlinearFoundationResult { results: next, iterations: iteration, displacement_increment: increment, force_residual: residual });
            }
        }
        if iteration == settings.max_iterations {
            break;
        }
        current = Some(next);
    }
    Err(AnalysisError::NotConverged { iterations: settings.max_iterations })
}

fn linearized_foundations(
    model: &AnalysisModel,
    current: Option<&Results>,
    case: usize,
) -> Result<(AnalysisModel, Vec<FoundationLinearization>), AnalysisError> {
    let mut working = model.clone();
    let mut linearizations = Vec::new();
    for (&node, assignment) in &model.node_foundations {
        let Some(data) = assignment.nonlinear else { continue };
        if data.dof >= 6
            || !data.ultimate_force.is_finite()
            || data.ultimate_force <= 0.0
            || !data.initial_stiffness.is_finite()
            || data.initial_stiffness <= 0.0
        {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::Node, index: node });
        }
        let deformation = current.map_or(0.0, |results| results.displacements[node][data.dof]);
        let response = nonlinear_foundation_response(&NonlinearFoundationInput {
            ultimate_force: data.ultimate_force,
            initial_stiffness: data.initial_stiffness,
            settlement: deformation,
        })?;
        working.nodes[node].springs[data.dof] = response.tangent_stiffness;
        if current.is_some() {
            let equivalent = response.force - response.tangent_stiffness * deformation;
            let mut load = [0.0; 6];
            load[data.dof] = -equivalent;
            working.node_loads.push(NodeLoad { case, node, force: V3::new(load[0], load[1], load[2]), moment: V3::new(load[3], load[4], load[5]) });
        }
        linearizations.push(FoundationLinearization {
            node,
            dof: data.dof,
            deformation,
            force: response.force,
            tangent: response.tangent_stiffness,
            ultimate_force: data.ultimate_force,
            initial_stiffness: data.initial_stiffness,
        });
    }
    Ok((working, linearizations))
}

fn foundation_residual(results: &Results, linearizations: &[FoundationLinearization]) -> Result<f64, AnalysisError> {
    let mut squared = 0.0;
    for state in linearizations {
        let deformation = results.displacements[state.node][state.dof];
        let actual = nonlinear_foundation_response(&NonlinearFoundationInput {
            ultimate_force: state.ultimate_force,
            initial_stiffness: state.initial_stiffness,
            settlement: deformation,
        })?
        .force;
        let predicted = state.force + state.tangent * (deformation - state.deformation);
        squared += (actual - predicted).powi(2);
    }
    Ok(squared.sqrt())
}
