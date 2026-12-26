// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Newton–Raphson analysis for generic links with monotone nonlinear uniaxial materials.

use crate::{AnalysisError, AnalysisModel, EntityKind, LinkElementKind, NodeLoad, Results, Settings, UniaxialKind, UniaxialMaterial, V3, solve};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NonlinearLinkSettings {
    pub solver: Settings,
    pub displacement_tolerance: f64,
    pub force_tolerance: f64,
    pub max_iterations: usize,
    pub p_delta: Option<crate::PDeltaModel>,
}

impl Default for NonlinearLinkSettings {
    fn default() -> Self {
        Self { solver: Settings::default(), displacement_tolerance: 1.0e-6, force_tolerance: 1.0e-6, max_iterations: 50, p_delta: None }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CyclicLinkData {
    pub control_node: usize,
    pub control_dof: usize,
    pub deformation_history: String,
}

impl Default for CyclicLinkData {
    fn default() -> Self {
        Self { control_node: 1, control_dof: 0, deformation_history: String::new() }
    }
}

#[derive(Clone, Debug)]
pub struct CyclicLinkStep {
    pub prescribed_deformation: f64,
    pub control_displacement: f64,
    pub control_reaction: f64,
    pub iterations: usize,
    pub results: Results,
}

#[derive(Clone, Debug)]
pub struct CyclicLinkResult {
    pub steps: Vec<CyclicLinkStep>,
}

#[derive(Clone, Debug)]
pub struct NonlinearLinkResult {
    pub results: Results,
    pub iterations: usize,
    pub displacement_increment: f64,
    pub force_residual: f64,
}

#[derive(Clone)]
struct Linearization {
    link: usize,
    start: usize,
    end: usize,
    dof: usize,
    deformation: f64,
    force: f64,
    tangent: f64,
    material: UniaxialMaterial,
}

pub fn solve_nonlinear_links(model: &AnalysisModel, settings: &NonlinearLinkSettings) -> Result<NonlinearLinkResult, AnalysisError> {
    if !settings.displacement_tolerance.is_finite()
        || settings.displacement_tolerance <= 0.0
        || !settings.force_tolerance.is_finite()
        || settings.force_tolerance <= 0.0
        || settings.max_iterations == 0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let has_nonlinear = model.links.iter().any(|link| {
        link.kind == LinkElementKind::Generic
            && link.materials.iter().flatten().any(|index| {
                model.project.uniaxial_materials.get(*index).is_some_and(|material| matches!(material.kind, UniaxialKind::Gap | UniaxialKind::Bilinear))
            })
    });
    let load_norm = model
        .node_loads
        .iter()
        .filter(|load| load.case == settings.solver.load_case)
        .map(|load| load.force.x.powi(2) + load.force.y.powi(2) + load.force.z.powi(2) + load.moment.x.powi(2) + load.moment.y.powi(2) + load.moment.z.powi(2))
        .sum::<f64>()
        .sqrt()
        .max(1.0);
    let mut current: Option<Results> = None;
    for iteration in 0..=settings.max_iterations {
        let (mut working, linearizations) = linearized_model(model, current.as_ref(), settings.solver.load_case)?;
        if let (Some(formulation), Some(results)) = (settings.p_delta, current.as_ref()) {
            let loads = crate::p_delta::equivalent_loads(model, results, formulation)?;
            for (node, load) in loads.into_iter().enumerate() {
                if load != [0.0; 6] {
                    working.node_loads.push(NodeLoad {
                        case: settings.solver.load_case,
                        node,
                        force: V3::new(load[0], load[1], load[2]),
                        moment: V3::new(load[3], load[4], load[5]),
                    });
                }
            }
        }
        let next = solve(&working, &settings.solver)?;
        if !has_nonlinear && settings.p_delta.is_none() {
            return Ok(NonlinearLinkResult { results: next, iterations: 0, displacement_increment: 0.0, force_residual: 0.0 });
        }
        if let Some(previous) = &current {
            let difference = next
                .displacements
                .iter()
                .zip(&previous.displacements)
                .flat_map(|(next, previous)| next.iter().zip(previous.iter()).map(|(next, previous)| next - previous))
                .collect::<Vec<_>>();
            let scale = next.displacements.iter().flatten().map(|value| value * value).sum::<f64>().sqrt().max(1.0e-12);
            let increment = vector_norm(&difference) / scale;
            let residual = nonlinear_force_residual(&next, &linearizations)? / load_norm;
            if increment <= settings.displacement_tolerance && residual <= settings.force_tolerance {
                return Ok(NonlinearLinkResult { results: next, iterations: iteration, displacement_increment: increment, force_residual: residual });
            }
        }
        if iteration == settings.max_iterations {
            break;
        }
        current = Some(next);
    }
    Err(AnalysisError::NotConverged { iterations: settings.max_iterations })
}

fn linearized_model(model: &AnalysisModel, current: Option<&Results>, case: usize) -> Result<(AnalysisModel, Vec<Linearization>), AnalysisError> {
    let mut working = model.clone();
    let mut linearizations = Vec::new();
    let mut nodal_loads = vec![[0.0; 6]; model.nodes.len()];
    for (link_index, link) in model.links.iter().enumerate().filter(|(_, link)| link.kind == LinkElementKind::Generic) {
        for (dof, material_index) in link.materials.iter().enumerate() {
            let Some(material_index) = *material_index else { continue };
            let material = model
                .project
                .uniaxial_materials
                .get(material_index)
                .ok_or(AnalysisError::InvalidReference { entity: EntityKind::RigidLink, index: link_index })?;
            if !matches!(material.kind, UniaxialKind::Gap | UniaxialKind::Bilinear) {
                continue;
            }
            let deformation = current.map_or(0.0, |results| results.displacements[link.end][dof] - results.displacements[link.start][dof]);
            let force = material.response(deformation).ok_or(AnalysisError::InvalidProperties { entity: EntityKind::RigidLink, index: link_index })?;
            let tangent = material.tangent(deformation).ok_or(AnalysisError::InvalidProperties { entity: EntityKind::RigidLink, index: link_index })?;
            if tangent < 0.0 {
                return Err(AnalysisError::InvalidProperties { entity: EntityKind::RigidLink, index: link_index });
            }
            let initial_tangent = material.tangent(0.0).unwrap_or(0.0).abs();
            let tangent = tangent.max((initial_tangent * 1.0e-8).max(1.0e-12));
            let replacement = UniaxialMaterial { name: material.name.clone(), kind: UniaxialKind::Elastic, stiffness: tangent, ..Default::default() };
            let replacement_index = working.project.uniaxial_materials.len();
            working.project.uniaxial_materials.push(replacement);
            working.links[link_index].materials[dof] = Some(replacement_index);
            if current.is_some() {
                let equivalent = force - tangent * deformation;
                nodal_loads[link.start][dof] += equivalent;
                nodal_loads[link.end][dof] -= equivalent;
            }
            linearizations.push(Linearization {
                link: link_index,
                start: link.start,
                end: link.end,
                dof,
                deformation,
                force,
                tangent,
                material: material.clone(),
            });
        }
    }
    for (node, values) in nodal_loads.into_iter().enumerate() {
        if values != [0.0; 6] {
            working.node_loads.push(NodeLoad { case, node, force: V3::new(values[0], values[1], values[2]), moment: V3::new(values[3], values[4], values[5]) });
        }
    }
    Ok((working, linearizations))
}

fn nonlinear_force_residual(results: &Results, linearizations: &[Linearization]) -> Result<f64, AnalysisError> {
    let mut squared = 0.0;
    for state in linearizations {
        let deformation = results.displacements[state.end][state.dof] - results.displacements[state.start][state.dof];
        let actual = state.material.response(deformation).ok_or(AnalysisError::InvalidProperties { entity: EntityKind::RigidLink, index: state.link })?;
        let predicted = state.force + state.tangent * (deformation - state.deformation);
        squared += (actual - predicted).powi(2);
    }
    Ok(squared.sqrt())
}

fn vector_norm(values: &[f64]) -> f64 {
    values.iter().map(|value| value * value).sum::<f64>().sqrt()
}

#[derive(Clone)]
struct CyclicLinearization {
    link: usize,
    start: usize,
    end: usize,
    dof: usize,
    deformation: f64,
    force: f64,
    tangent: f64,
    plastic: f64,
    material: UniaxialMaterial,
}

pub fn solve_cyclic_links(
    model: &AnalysisModel,
    data: &CyclicLinkData,
    history: &[f64],
    settings: &NonlinearLinkSettings,
) -> Result<CyclicLinkResult, AnalysisError> {
    if data.control_node >= model.nodes.len()
        || data.control_dof >= 6
        || history.is_empty()
        || history.iter().any(|value| !value.is_finite())
        || !settings.displacement_tolerance.is_finite()
        || settings.displacement_tolerance <= 0.0
        || !settings.force_tolerance.is_finite()
        || settings.force_tolerance <= 0.0
        || settings.max_iterations == 0
    {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let has_nonlinear = model.links.iter().any(|link| {
        link.kind == LinkElementKind::Generic
            && link.materials.iter().flatten().any(|index| {
                model.project.uniaxial_materials.get(*index).is_some_and(|material| matches!(material.kind, UniaxialKind::Gap | UniaxialKind::Bilinear))
            })
    });
    let mut committed = BTreeMap::new();
    let mut previous = None;
    let mut steps = Vec::with_capacity(history.len());
    for target in history {
        let mut working = model.clone();
        working.nodes[data.control_node].support.set(data.control_dof, true);
        if let Some(settlement) =
            working.support_settlements.iter_mut().find(|settlement| settlement.node == data.control_node && settlement.case == settings.solver.load_case)
        {
            settlement.displacement[data.control_dof] = *target;
        } else {
            let mut displacement = [0.0; 6];
            displacement[data.control_dof] = *target;
            working.support_settlements.push(crate::SupportSettlement { case: settings.solver.load_case, node: data.control_node, displacement });
        }
        let (results, iterations) = cyclic_link_step(&working, previous, &committed, settings, has_nonlinear)?;
        for (link_index, link) in working.links.iter().enumerate().filter(|(_, link)| link.kind == LinkElementKind::Generic) {
            for (dof, material_index) in link.materials.iter().enumerate() {
                let Some(material_index) = *material_index else { continue };
                let material = &working.project.uniaxial_materials[material_index];
                if material.kind != UniaxialKind::Bilinear {
                    continue;
                }
                let deformation = results.displacements[link.end][dof] - results.displacements[link.start][dof];
                let plastic = committed.get(&(link_index, dof)).copied().unwrap_or(0.0);
                let point = crate::uniaxial::cyclic_bilinear_step(material, deformation, plastic)
                    .ok_or(AnalysisError::InvalidProperties { entity: EntityKind::RigidLink, index: link_index })?
                    .0;
                committed.insert((link_index, dof), point.plastic_deformation);
            }
        }
        steps.push(CyclicLinkStep {
            prescribed_deformation: *target,
            control_displacement: results.displacements[data.control_node][data.control_dof],
            control_reaction: results.reactions[data.control_node][data.control_dof],
            iterations,
            results: results.clone(),
        });
        previous = Some(results);
    }
    Ok(CyclicLinkResult { steps })
}

fn cyclic_link_step(
    model: &AnalysisModel,
    previous: Option<Results>,
    committed: &BTreeMap<(usize, usize), f64>,
    settings: &NonlinearLinkSettings,
    has_nonlinear: bool,
) -> Result<(Results, usize), AnalysisError> {
    let load_norm = model
        .node_loads
        .iter()
        .filter(|load| load.case == settings.solver.load_case)
        .flat_map(|load| [load.force.x, load.force.y, load.force.z, load.moment.x, load.moment.y, load.moment.z])
        .map(|value| value * value)
        .sum::<f64>()
        .sqrt()
        .max(1.0);
    let mut current = previous;
    for iteration in 0..=settings.max_iterations {
        let (working, linearizations) = cyclic_linearized_model(model, current.as_ref(), settings.solver.load_case, committed)?;
        let next = solve(&working, &settings.solver)?;
        if !has_nonlinear {
            return Ok((next, 0));
        }
        if let Some(previous) = &current {
            let difference = next
                .displacements
                .iter()
                .zip(&previous.displacements)
                .flat_map(|(next, previous)| next.iter().zip(previous.iter()).map(|(next, previous)| next - previous))
                .collect::<Vec<_>>();
            let scale = next.displacements.iter().flatten().map(|value| value * value).sum::<f64>().sqrt().max(1.0e-12);
            let increment = vector_norm(&difference) / scale;
            let residual = cyclic_force_residual(&next, &linearizations)? / load_norm;
            if increment <= settings.displacement_tolerance && residual <= settings.force_tolerance {
                return Ok((next, iteration));
            }
        }
        if iteration == settings.max_iterations {
            break;
        }
        current = Some(next);
    }
    Err(AnalysisError::NotConverged { iterations: settings.max_iterations })
}

fn cyclic_linearized_model(
    model: &AnalysisModel,
    current: Option<&Results>,
    case: usize,
    committed: &BTreeMap<(usize, usize), f64>,
) -> Result<(AnalysisModel, Vec<CyclicLinearization>), AnalysisError> {
    let mut working = model.clone();
    let mut linearizations = Vec::new();
    let mut nodal_loads = vec![[0.0; 6]; model.nodes.len()];
    for (link_index, link) in model.links.iter().enumerate().filter(|(_, link)| link.kind == LinkElementKind::Generic) {
        for (dof, material_index) in link.materials.iter().enumerate() {
            let Some(material_index) = *material_index else { continue };
            let material = model
                .project
                .uniaxial_materials
                .get(material_index)
                .ok_or(AnalysisError::InvalidReference { entity: EntityKind::RigidLink, index: link_index })?;
            if !matches!(material.kind, UniaxialKind::Gap | UniaxialKind::Bilinear) {
                continue;
            }
            let deformation = current.map_or(0.0, |results| results.displacements[link.end][dof] - results.displacements[link.start][dof]);
            let plastic = committed.get(&(link_index, dof)).copied().unwrap_or(0.0);
            let (force, tangent) = if material.kind == UniaxialKind::Bilinear {
                let (point, tangent) = crate::uniaxial::cyclic_bilinear_step(material, deformation, plastic)
                    .ok_or(AnalysisError::InvalidProperties { entity: EntityKind::RigidLink, index: link_index })?;
                (point.response, tangent)
            } else {
                let force = material.response(deformation).ok_or(AnalysisError::InvalidProperties { entity: EntityKind::RigidLink, index: link_index })?;
                let tangent = material.tangent(deformation).ok_or(AnalysisError::InvalidProperties { entity: EntityKind::RigidLink, index: link_index })?;
                (force, tangent)
            };
            let initial_tangent = material.tangent(0.0).unwrap_or(0.0).abs();
            let tangent = tangent.max((initial_tangent * 1.0e-8).max(1.0e-12));
            let replacement = UniaxialMaterial { name: material.name.clone(), kind: UniaxialKind::Elastic, stiffness: tangent, ..Default::default() };
            let replacement_index = working.project.uniaxial_materials.len();
            working.project.uniaxial_materials.push(replacement);
            working.links[link_index].materials[dof] = Some(replacement_index);
            if current.is_some() {
                let equivalent = force - tangent * deformation;
                nodal_loads[link.start][dof] += equivalent;
                nodal_loads[link.end][dof] -= equivalent;
            }
            linearizations.push(CyclicLinearization {
                link: link_index,
                start: link.start,
                end: link.end,
                dof,
                deformation,
                force,
                tangent,
                plastic,
                material: material.clone(),
            });
        }
    }
    for (node, values) in nodal_loads.into_iter().enumerate() {
        if values != [0.0; 6] {
            working.node_loads.push(NodeLoad { case, node, force: V3::new(values[0], values[1], values[2]), moment: V3::new(values[3], values[4], values[5]) });
        }
    }
    Ok((working, linearizations))
}

fn cyclic_force_residual(results: &Results, linearizations: &[CyclicLinearization]) -> Result<f64, AnalysisError> {
    let mut squared = 0.0;
    for state in linearizations {
        let deformation = results.displacements[state.end][state.dof] - results.displacements[state.start][state.dof];
        let actual = if state.material.kind == UniaxialKind::Bilinear {
            crate::uniaxial::cyclic_bilinear_step(&state.material, deformation, state.plastic)
                .ok_or(AnalysisError::InvalidProperties { entity: EntityKind::RigidLink, index: state.link })?
                .0
                .response
        } else {
            state.material.response(deformation).ok_or(AnalysisError::InvalidProperties { entity: EntityKind::RigidLink, index: state.link })?
        };
        let predicted = state.force + state.tangent * (deformation - state.deformation);
        squared += (actual - predicted).powi(2);
    }
    Ok(squared.sqrt())
}
