// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Modal Newmark time-history with committed hysteretic link state.

use crate::{
    AnalysisError, AnalysisModel, CyclicResponsePoint, EntityKind, LinkElementKind, ModalNewmarkState, Settings, TimeHistoryInput, TimeHistoryResult,
    TimeHistorySample, UniaxialKind, UniaxialMaterial, solve_modal,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const DOFS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NonlinearTimeHistorySettings {
    pub displacement_tolerance: f64,
    pub force_tolerance: f64,
    pub max_iterations: usize,
}

impl Default for NonlinearTimeHistorySettings {
    fn default() -> Self {
        Self { displacement_tolerance: 1.0e-8, force_tolerance: 1.0e-8, max_iterations: 50 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NonlinearTimeHistoryResult {
    pub history: TimeHistoryResult,
    pub link_responses: Vec<[Vec<CyclicResponsePoint>; 3]>,
    pub iterations: Vec<usize>,
}

struct StepContext<'a> {
    model: &'a AnalysisModel,
    input: &'a TimeHistoryInput,
    damping_ratio: f64,
    settings: &'a NonlinearTimeHistorySettings,
    step: usize,
}

/// Modal load of the three simultaneous ground-acceleration components at `step`: -sum_a Gamma_a ag_a(t).
fn modal_load(mode: &crate::ModalMode, input: &TimeHistoryInput, step: usize) -> f64 {
    -(0..3).map(|axis| mode.participation_factor[axis] * input.acceleration[axis][step]).sum::<f64>()
}

/// Nonlinear modal time history: step-by-step integration of the equations of motion. In the nonlinear range
/// superposition does not hold, so the three accelerogram components are applied together, with a single
/// modal state and a single committed hysteretic state per link. The per-axis decomposition of the response
/// is not defined: every axis slot of `history` and of `link_responses` holds the same combined response.
pub fn solve_nonlinear_time_history(
    model: &AnalysisModel,
    input: &TimeHistoryInput,
    settings: &NonlinearTimeHistorySettings,
    solver: &Settings,
) -> Result<NonlinearTimeHistoryResult, AnalysisError> {
    let damping_ratio = input.damping()?;
    let sample_count = input.acceleration[0].len();
    if input.time_step.is_finite()
        && input.time_step > 0.0
        && damping_ratio.is_finite()
        && damping_ratio >= 0.0
        && input.mode_count > 0
        && sample_count >= 2
        && input.acceleration.iter().all(|axis| axis.len() == sample_count && axis.iter().all(|value| value.is_finite()))
        && settings.displacement_tolerance.is_finite()
        && settings.displacement_tolerance > 0.0
        && settings.force_tolerance.is_finite()
        && settings.force_tolerance > 0.0
        && settings.max_iterations > 0
    {
    } else {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let linear_model = linear_modal_model(model)?;
    let modal = solve_modal(&linear_model, input.mode_count, solver)?;
    let mut states = modal.modes.iter().map(|mode| ModalNewmarkState { acceleration: modal_load(mode, input, 0), ..Default::default() }).collect::<Vec<_>>();
    let zero = vec![[0.0; DOFS]; model.nodes.len()];
    let initial_displacements = std::array::from_fn(|_| zero.clone());
    let (initial_members, initial_shells) = crate::time_history::recover_forces(model, &initial_displacements)?;
    let initial_links = evaluate_links(model, &modal.modes, &[0.0; 0], &BTreeMap::new())?.2;
    let mut samples = vec![TimeHistorySample { time: 0.0, displacements: initial_displacements, members: initial_members, shells: initial_shells }];
    let mut peak = zero.clone();
    let mut member_peak: Vec<[f64; DOFS * 2]> = vec![[0.0; DOFS * 2]; model.members.len()];
    let mut committed = BTreeMap::new();
    let mut link_responses = vec![std::array::from_fn(|_| initial_links.clone())];
    let mut iterations = vec![0];
    for step in 1..sample_count {
        let context = StepContext { model, input, damping_ratio, settings, step };
        let (updated, combined, step_iterations) = nonlinear_modal_step(&context, &modal.modes, &states, &committed)?;
        states = updated;
        commit_links(model, &combined, &mut committed)?;
        for (node, output) in combined.iter().enumerate() {
            for (dof, value) in output.iter().enumerate() {
                if value.abs() > peak[node][dof].abs() {
                    peak[node][dof] = *value;
                }
            }
        }
        // Forces are recovered once from the combined displacements and copied to the three axis slots.
        let (members, shells) = crate::time_history::recover_forces(model, &[combined.clone(), zero.clone(), zero.clone()])?;
        let [members, ..] = members;
        let [shells, ..] = shells;
        for (member, forces) in members.iter().enumerate() {
            for (dof, value) in member_peak[member].iter_mut().enumerate() {
                if forces.0[dof].abs() > (*value).abs() {
                    *value = forces.0[dof];
                }
            }
        }
        let q = states.iter().map(|state| state.displacement).collect::<Vec<_>>();
        let responses = evaluate_links(model, &modal.modes, &q, &committed)?.2;
        link_responses.push(std::array::from_fn(|_| responses.clone()));
        samples.push(TimeHistorySample {
            time: step as f64 * input.time_step,
            displacements: std::array::from_fn(|_| combined.clone()),
            members: std::array::from_fn(|_| members.clone()),
            shells: std::array::from_fn(|_| shells.clone()),
        });
        iterations.push(step_iterations);
    }
    let peaks = std::array::from_fn(|_| peak.clone());
    let member_peaks = std::array::from_fn(|_| member_peak.clone());
    Ok(NonlinearTimeHistoryResult { history: TimeHistoryResult { samples, peaks, member_peaks }, link_responses, iterations })
}

fn linear_modal_model(model: &AnalysisModel) -> Result<AnalysisModel, AnalysisError> {
    let mut working = model.clone();
    for (link_index, link) in working.links.iter_mut().enumerate().filter(|(_, link)| link.kind == LinkElementKind::Generic) {
        for material_index in &mut link.materials {
            let Some(material_index) = material_index else { continue };
            let material = model
                .project
                .uniaxial_materials
                .get(*material_index)
                .ok_or(AnalysisError::InvalidReference { entity: EntityKind::RigidLink, index: link_index })?;
            if matches!(material.kind, UniaxialKind::Gap | UniaxialKind::Bilinear) {
                let stiffness = material.tangent(0.0).ok_or(AnalysisError::InvalidProperties { entity: EntityKind::RigidLink, index: link_index })?;
                let replacement = UniaxialMaterial { name: material.name.clone(), kind: UniaxialKind::Elastic, stiffness, ..Default::default() };
                let replacement_index = working.project.uniaxial_materials.len();
                working.project.uniaxial_materials.push(replacement);
                *material_index = replacement_index;
            }
        }
    }
    Ok(working)
}

fn nonlinear_modal_step(
    context: &StepContext<'_>,
    modes: &[crate::ModalMode],
    old: &[ModalNewmarkState],
    committed: &BTreeMap<(usize, usize), f64>,
) -> Result<(Vec<ModalNewmarkState>, Vec<[f64; DOFS]>, usize), AnalysisError> {
    let mut q = old.iter().map(|state| state.displacement).collect::<Vec<_>>();
    let load_norm = modes.iter().map(|mode| modal_load(mode, context.input, context.step)).sum::<f64>().abs().max(1.0);
    let mut last_increment = f64::INFINITY;
    for iteration in 0..=context.settings.max_iterations {
        let (correction, jacobian, _) = evaluate_links(context.model, modes, &q, committed)?;
        let mut residual = vec![0.0; modes.len()];
        let mut effective = jacobian;
        for (index, mode) in modes.iter().enumerate() {
            let predictor =
                old[index].displacement + context.input.time_step * old[index].velocity + context.input.time_step.powi(2) * old[index].acceleration / 4.0;
            let acceleration = 4.0 * (q[index] - predictor) / context.input.time_step.powi(2);
            let velocity = old[index].velocity + context.input.time_step * old[index].acceleration / 2.0 + context.input.time_step * acceleration / 2.0;
            let damping = 2.0 * context.damping_ratio * mode.angular_frequency;
            let load = modal_load(mode, context.input, context.step);
            residual[index] = acceleration + damping * velocity + mode.angular_frequency.powi(2) * q[index] + correction[index] - load;
            effective[index][index] += 4.0 / context.input.time_step.powi(2) + 2.0 * damping / context.input.time_step + mode.angular_frequency.powi(2);
        }
        let displacement_norm = q.iter().map(|value| value * value).sum::<f64>().sqrt().max(1.0e-12);
        let residual_norm = residual.iter().map(|value| value * value).sum::<f64>().sqrt() / load_norm;
        if residual_norm <= context.settings.force_tolerance && last_increment / displacement_norm <= context.settings.displacement_tolerance {
            let final_states = modes
                .iter()
                .enumerate()
                .map(|(index, _)| {
                    let predictor = old[index].displacement
                        + context.input.time_step * old[index].velocity
                        + context.input.time_step.powi(2) * old[index].acceleration / 4.0;
                    let acceleration = 4.0 * (q[index] - predictor) / context.input.time_step.powi(2);
                    ModalNewmarkState {
                        displacement: q[index],
                        velocity: old[index].velocity + context.input.time_step * old[index].acceleration / 2.0 + context.input.time_step * acceleration / 2.0,
                        acceleration,
                    }
                })
                .collect::<Vec<_>>();
            return Ok((final_states, modal_displacements_from_q(modes, &q, context.model.nodes.len()), iteration));
        }
        if iteration == context.settings.max_iterations {
            break;
        }
        let increment = dense_solve(effective, residual.into_iter().map(|value| -value).collect())?;
        last_increment = increment.iter().map(|value| value * value).sum::<f64>().sqrt();
        for (value, increment) in q.iter_mut().zip(increment) {
            *value += increment;
        }
    }
    Err(AnalysisError::NotConverged { iterations: context.settings.max_iterations })
}

fn modal_displacements_from_q(modes: &[crate::ModalMode], q: &[f64], node_count: usize) -> Vec<[f64; DOFS]> {
    let mut displacements = vec![[0.0; DOFS]; node_count];
    for (mode, displacement) in modes.iter().zip(q) {
        for (node, output) in displacements.iter_mut().enumerate() {
            for (dof, value) in output.iter_mut().enumerate() {
                *value += mode.shape[node][dof] * displacement;
            }
        }
    }
    displacements
}

fn evaluate_links(
    model: &AnalysisModel,
    modes: &[crate::ModalMode],
    q: &[f64],
    committed: &BTreeMap<(usize, usize), f64>,
) -> Result<(Vec<f64>, Vec<Vec<f64>>, Vec<CyclicResponsePoint>), AnalysisError> {
    let mut correction = vec![0.0; modes.len()];
    let mut jacobian = vec![vec![0.0; modes.len()]; modes.len()];
    let mut responses = vec![CyclicResponsePoint::default(); model.links.len() * DOFS];
    for (link_index, link) in model.links.iter().enumerate().filter(|(_, link)| link.kind == LinkElementKind::Generic) {
        for (dof, material_index) in link.materials.iter().enumerate() {
            let Some(material_index) = *material_index else { continue };
            let material = model
                .project
                .uniaxial_materials
                .get(material_index)
                .ok_or(AnalysisError::InvalidReference { entity: EntityKind::RigidLink, index: link_index })?;
            let deformation =
                modes.iter().zip(q).map(|(mode, displacement)| (mode.shape[link.end][dof] - mode.shape[link.start][dof]) * displacement).sum::<f64>();
            let plastic = committed.get(&(link_index, dof)).copied().unwrap_or(0.0);
            let (point, tangent, baseline) = if material.kind == UniaxialKind::Bilinear {
                let (point, tangent) = crate::uniaxial::cyclic_bilinear_step(material, deformation, plastic)
                    .ok_or(AnalysisError::InvalidProperties { entity: EntityKind::RigidLink, index: link_index })?;
                (point, tangent, material.yield_force / material.yield_deformation)
            } else {
                let response = material.response(deformation).ok_or(AnalysisError::InvalidProperties { entity: EntityKind::RigidLink, index: link_index })?;
                let tangent = material.tangent(deformation).ok_or(AnalysisError::InvalidProperties { entity: EntityKind::RigidLink, index: link_index })?;
                (CyclicResponsePoint { deformation, response, plastic_deformation: 0.0 }, tangent, material.tangent(0.0).unwrap_or(0.0))
            };
            responses[link_index * DOFS + dof] = point;
            if !matches!(material.kind, UniaxialKind::Gap | UniaxialKind::Bilinear) {
                continue;
            }
            for (mode_index, mode) in modes.iter().enumerate() {
                let phi = mode.shape[link.end][dof] - mode.shape[link.start][dof];
                correction[mode_index] += phi * (point.response - baseline * deformation);
                for (other_index, other) in modes.iter().enumerate() {
                    let other_phi = other.shape[link.end][dof] - other.shape[link.start][dof];
                    jacobian[mode_index][other_index] += phi * (tangent - baseline) * other_phi;
                }
            }
        }
    }
    Ok((correction, jacobian, responses))
}

fn commit_links(model: &AnalysisModel, displacements: &[[f64; DOFS]], committed: &mut BTreeMap<(usize, usize), f64>) -> Result<(), AnalysisError> {
    for (link_index, link) in model.links.iter().enumerate().filter(|(_, link)| link.kind == LinkElementKind::Generic) {
        for (dof, material_index) in link.materials.iter().enumerate() {
            let Some(material_index) = *material_index else { continue };
            let material = &model.project.uniaxial_materials[material_index];
            if material.kind != UniaxialKind::Bilinear {
                continue;
            }
            let deformation = displacements[link.end][dof] - displacements[link.start][dof];
            let plastic = committed.get(&(link_index, dof)).copied().unwrap_or(0.0);
            let point = crate::uniaxial::cyclic_bilinear_step(material, deformation, plastic)
                .ok_or(AnalysisError::InvalidProperties { entity: EntityKind::RigidLink, index: link_index })?
                .0;
            committed.insert((link_index, dof), point.plastic_deformation);
        }
    }
    Ok(())
}

pub(crate) fn dense_solve(mut matrix: Vec<Vec<f64>>, mut rhs: Vec<f64>) -> Result<Vec<f64>, AnalysisError> {
    let n = rhs.len();
    for column in 0..n {
        let pivot = (column..n).max_by(|left, right| matrix[*left][column].abs().total_cmp(&matrix[*right][column].abs())).unwrap_or(column);
        if matrix[pivot][column].abs() <= 1.0e-14 || !matrix[pivot][column].is_finite() {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
        }
        matrix.swap(column, pivot);
        rhs.swap(column, pivot);
        let pivot_values = matrix[column].clone();
        for row in column + 1..n {
            let factor = matrix[row][column] / matrix[column][column];
            for (value, pivot) in matrix[row].iter_mut().zip(&pivot_values).skip(column) {
                *value -= factor * pivot;
            }
            rhs[row] -= factor * rhs[column];
        }
    }
    let mut result = vec![0.0; n];
    for row in (0..n).rev() {
        let value = rhs[row] - (row + 1..n).map(|column| matrix[row][column] * result[column]).sum::<f64>();
        result[row] = value / matrix[row][row];
    }
    Ok(result)
}
