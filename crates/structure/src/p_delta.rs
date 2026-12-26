// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Iterative chord P–Delta analysis through equivalent nodal loads.

use crate::{AnalysisError, AnalysisModel, EntityKind, NodeLoad, Results, Settings, V3, solve};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PDeltaModel {
    #[default]
    Chord,
    Frame,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PDeltaSettings {
    pub solver: Settings,
    pub displacement_tolerance: f64,
    pub max_iterations: usize,
    pub formulation: PDeltaModel,
}

impl Default for PDeltaSettings {
    fn default() -> Self {
        Self { solver: Settings::default(), displacement_tolerance: 1.0e-6, max_iterations: 50, formulation: PDeltaModel::Chord }
    }
}

#[derive(Clone, Debug)]
pub struct PDeltaResult {
    pub results: Results,
    pub iterations: usize,
    pub displacement_increment: f64,
    pub translation_amplification: f64,
}

pub fn solve_p_delta(model: &AnalysisModel, settings: &PDeltaSettings) -> Result<PDeltaResult, AnalysisError> {
    if !settings.displacement_tolerance.is_finite() || settings.displacement_tolerance <= 0.0 || settings.max_iterations == 0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let linear = solve(model, &settings.solver)?;
    let linear_maximum = linear.max_translation();
    let mut current = linear;
    for iteration in 0..=settings.max_iterations {
        let loads = equivalent_loads(model, &current, settings.formulation)?;
        if loads.iter().flatten().map(|value| value * value).sum::<f64>().sqrt() <= 1.0e-12 {
            return Ok(PDeltaResult { results: current, iterations: iteration, displacement_increment: 0.0, translation_amplification: 1.0 });
        }
        if iteration == settings.max_iterations {
            break;
        }
        let mut working = model.clone();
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
        let next = solve(&working, &settings.solver)?;
        let difference = next
            .displacements
            .iter()
            .zip(&current.displacements)
            .flat_map(|(next, current)| next.iter().zip(current.iter()).map(|(next, current)| next - current))
            .collect::<Vec<_>>();
        let scale = next.displacements.iter().flatten().map(|value| value * value).sum::<f64>().sqrt().max(1.0e-12);
        let increment = vector_norm(&difference) / scale;
        let amplification = if linear_maximum > 1.0e-12 { next.max_translation() / linear_maximum } else { 1.0 };
        current = next;
        if increment <= settings.displacement_tolerance {
            return Ok(PDeltaResult {
                results: current,
                iterations: iteration + 1,
                displacement_increment: increment,
                translation_amplification: amplification,
            });
        }
    }
    Err(AnalysisError::NotConverged { iterations: settings.max_iterations })
}

pub(crate) fn equivalent_loads(model: &AnalysisModel, results: &Results, formulation: PDeltaModel) -> Result<Vec<[f64; 6]>, AnalysisError> {
    let mut loads = match formulation {
        PDeltaModel::Chord => chord_loads(model, results)?,
        PDeltaModel::Frame => frame_loads(model, results)?,
    };
    let displacement = results.displacements.iter().flatten().copied().collect::<Vec<_>>();
    for index in 0..model.shells.len() {
        let shell_loads = crate::shell::geometric_loads(model, index, &displacement, results.case)?;
        for (target, source) in loads.iter_mut().zip(shell_loads) {
            for dof in 0..6 {
                target[dof] += source[dof];
            }
        }
    }
    Ok(loads)
}

fn chord_loads(model: &AnalysisModel, results: &Results) -> Result<Vec<[f64; 6]>, AnalysisError> {
    let mut loads = vec![[0.0; 6]; model.nodes.len()];
    for (index, member) in model.members.iter().enumerate() {
        let start = model.nodes.get(member.start).ok_or(AnalysisError::InvalidReference { entity: EntityKind::Node, index: member.start })?;
        let end = model.nodes.get(member.end).ok_or(AnalysisError::InvalidReference { entity: EntityKind::Node, index: member.end })?;
        let direction = end.position - start.position;
        let length = direction.len();
        if length <= 1.0e-10 {
            return Err(AnalysisError::ZeroLength { member: index });
        }
        let forces = results.members.get(index).ok_or(AnalysisError::InvalidProperties { entity: EntityKind::Member, index })?.local_end_forces;
        let axial_tension = 0.5 * (forces[6] - forces[0]);
        let difference = results.translation(member.end) - results.translation(member.start);
        let chord = direction * (1.0 / length);
        let transverse = difference - chord * difference.dot(chord);
        let equivalent = transverse * (axial_tension / length);
        for (dof, value) in [equivalent.x, equivalent.y, equivalent.z].into_iter().enumerate() {
            loads[member.start][dof] += value;
            loads[member.end][dof] -= value;
        }
    }
    Ok(loads)
}

fn frame_loads(model: &AnalysisModel, results: &Results) -> Result<Vec<[f64; 6]>, AnalysisError> {
    let mut loads = vec![[0.0; 6]; model.nodes.len()];
    for (index, member) in model.members.iter().enumerate() {
        let mut element = crate::solver::element_data(model, index, member)?;
        crate::solver::condense_releases(&mut element, [0.0; 12], member)?;
        let forces = results.members.get(index).ok_or(AnalysisError::InvalidProperties { entity: EntityKind::Member, index })?.local_end_forces;
        let compression = 0.5 * (forces[0] - forces[6]);
        let geometric = crate::solver::condense_geometric_stiffness(
            &element,
            crate::solver::local_geometric_stiffness(element.length, element.sliding, compression, member.kind),
        );
        let mut global_displacement = [0.0; 12];
        global_displacement[..6].copy_from_slice(&results.displacements[member.start]);
        global_displacement[6..].copy_from_slice(&results.displacements[member.end]);
        let local_displacement = crate::solver::transform(element.rotation, global_displacement);
        let mut local_load = [0.0; 12];
        for row in 0..12 {
            local_load[row] = (0..12).map(|column| geometric[row][column] * local_displacement[column]).sum();
        }
        let global_load = crate::solver::transpose_transform(element.rotation, local_load);
        for dof in 0..6 {
            loads[member.start][dof] += global_load[dof];
            loads[member.end][dof] += global_load[dof + 6];
        }
    }
    Ok(loads)
}

fn vector_norm(values: &[f64]) -> f64 {
    values.iter().map(|value| value * value).sum::<f64>().sqrt()
}

#[cfg(test)]
mod tests {
    use super::{PDeltaModel, equivalent_loads, solve_p_delta};
    use crate::{AnalysisModel, Material, Node, NodeLoad, Shell, Support, SupportSettlement, V3, solve};

    fn prescribed_shell(quad: bool) -> (AnalysisModel, crate::Results) {
        let mut model = AnalysisModel::default();
        model.load_cases[0].self_weight_factor = 0.0;
        model.materials.push(Material::concrete("Concrete"));
        let positions: &[[f64; 3]] =
            if quad { &[[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 2.0, 0.0], [0.0, 2.0, 0.0]] } else { &[[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [0.0, 3.0, 0.0]] };
        for (index, position) in positions.iter().enumerate() {
            model.nodes.push(Node {
                name: format!("N{index}"),
                position: V3::new(position[0], position[1], position[2]),
                support: Support::FIXED,
                springs: [0.0; 6],
                mass: [0.0; 6],
            });
            let mut displacement = [0.0; 6];
            displacement[0] = 0.001 * position[0];
            model.support_settlements.push(SupportSettlement { case: 0, node: index, displacement });
        }
        model.shells.push(Shell { name: "Shell".into(), nodes: (0..positions.len()).collect(), material: 0, thickness: 0.2, foundation: None });
        let results = solve(&model, &Default::default()).expect("prescribed shell");
        (model, results)
    }

    fn close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() <= 1.0e-8 * expected.abs().max(1.0), "actual={actual}, expected={expected}");
    }

    #[test]
    fn triangular_shell_geometric_loads_match_initial_stress_integration() {
        let (model, results) = prescribed_shell(false);
        let membrane = results.shells[0].membrane_forces[0];
        let expected = [membrane * 6.0 * 0.001 / 4.0, -membrane * 6.0 * 0.001 / 4.0, 0.0];
        for formulation in [PDeltaModel::Chord, PDeltaModel::Frame] {
            let loads = equivalent_loads(&model, &results, formulation).expect("triangle geometric loads");
            for (node, expected) in expected.into_iter().enumerate() {
                close(loads[node][0], expected);
            }
        }
        let converged = solve_p_delta(&model, &Default::default()).expect("shell P-Delta");
        assert_eq!(converged.results.displacements, results.displacements);
    }

    #[test]
    fn compressed_shell_cantilever_amplifies_lateral_displacement() {
        let mut model = AnalysisModel::default();
        model.load_cases[0].self_weight_factor = 0.0;
        model.materials.push(Material::concrete("Concrete"));
        for (index, position) in [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 3.0, 0.0]].into_iter().enumerate() {
            model.nodes.push(Node {
                name: format!("N{index}"),
                position: V3::new(position[0], position[1], position[2]),
                support: if index < 2 { Support::FIXED } else { Support { rx: true, ry: true, rz: true, ..Support::FREE } },
                springs: [0.0; 6],
                mass: [0.0; 6],
            });
        }
        model.shells.push(Shell { name: "Wall".into(), nodes: vec![0, 1, 2], material: 0, thickness: 0.2, foundation: None });
        model.node_loads.push(NodeLoad { case: 0, node: 2, force: V3::new(1000.0, -10_000.0, 0.0), moment: V3::ZERO });
        let linear = solve(&model, &Default::default()).expect("linear shell cantilever");
        let result =
            solve_p_delta(&model, &crate::PDeltaSettings { formulation: PDeltaModel::Frame, ..Default::default() }).expect("nonlinear shell cantilever");
        assert!(result.results.displacements[2][0].abs() > linear.displacements[2][0].abs() * 1.000000001);
        assert!(result.iterations > 0);
    }

    #[test]
    fn quadrilateral_shell_geometric_loads_match_initial_stress_integration() {
        let (model, results) = prescribed_shell(true);
        let membrane = results.shells[0].membrane_forces[0];
        let force = membrane * 2.0 * 0.001 * 0.5;
        let expected = [force, -force, -force, force];
        for formulation in [PDeltaModel::Chord, PDeltaModel::Frame] {
            let loads = equivalent_loads(&model, &results, formulation).expect("quad geometric loads");
            for (node, expected) in expected.into_iter().enumerate() {
                close(loads[node][0], expected);
            }
        }
    }
}
