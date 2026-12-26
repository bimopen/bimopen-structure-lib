// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Linear-static spatial-frame analysis using sparse stiffness matrices and SI units.

use crate::error::{AnalysisError, EntityKind};
use crate::geom::V3;
use crate::model::{AnalysisModel, Member};
use crate::sparse::SparseMatrix;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) const DOFS: usize = 6;
const ELEMENT_DOFS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub load_case: usize,
    pub tolerance: f64,
    pub max_iterations: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self { load_case: 0, tolerance: 1.0e-10, max_iterations: 100_000 }
    }
}

fn shell_elements(model: &AnalysisModel) -> Result<Vec<crate::shell::ShellData>, AnalysisError> {
    model
        .shells
        .iter()
        .enumerate()
        .map(|(index, shell)| crate::shell::data(model, shell).ok_or(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index }))
        .collect()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MemberResult<T = f64> {
    pub local_end_forces: [T; ELEMENT_DOFS],
    pub soil_pressure: [[T; 3]; 2],
}

impl<T: Default> Default for MemberResult<T> {
    fn default() -> Self {
        Self { local_end_forces: std::array::from_fn(|_| T::default()), soil_pressure: std::array::from_fn(|_| std::array::from_fn(|_| T::default())) }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Results {
    pub case: usize,
    pub displacements: Vec<[f64; DOFS]>,
    pub reactions: Vec<[f64; DOFS]>,
    pub members: Vec<MemberResult>,
    pub shells: Vec<crate::shell::ShellResult>,
    pub relative_residual: f64,
}

pub type AnalysisResult = Results;

#[derive(Clone, Debug, PartialEq)]
pub struct GlobalBucklingResult {
    pub critical_multiplier: f64,
    pub mode: Vec<[f64; DOFS]>,
    pub effective_lengths: Vec<Option<f64>>,
    pub relative_residual: f64,
    pub iterations: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModalMode {
    pub angular_frequency: f64,
    pub frequency: f64,
    pub period: f64,
    pub shape: Vec<[f64; DOFS]>,
    pub participation_factor: [f64; 3],
    pub participation: [f64; 3],
    pub relative_residual: f64,
}

impl ModalMode {
    /// Refuses the motion of a body that nothing holds, naming the freedom that moves most.
    pub(crate) fn held(&self) -> Result<(), AnalysisError> {
        if self.angular_frequency > 0.0 {
            return Ok(());
        }
        let freedoms = self.shape.iter().flatten().enumerate();
        let greatest =
            freedoms.fold((0, 0.0_f64), |greatest, (dof, value)| if value.abs() > greatest.1 * (1.0 + 1.0e-9) { (dof, value.abs()) } else { greatest });
        Err(AnalysisError::Singular { dof: greatest.0 })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModalResult {
    pub modes: Vec<ModalMode>,
}

impl Results {
    pub fn node_displacement(&self, node: usize) -> Option<&[f64; DOFS]> {
        self.displacements.get(node)
    }

    pub fn node_reaction(&self, node: usize) -> Option<&[f64; DOFS]> {
        self.reactions.get(node)
    }

    pub fn member_end_forces(&self, member: usize) -> Option<&[f64; ELEMENT_DOFS]> {
        self.members.get(member).map(|result| &result.local_end_forces)
    }

    pub fn translation(&self, node: usize) -> V3 {
        self.node_displacement(node).map(|d| V3::new(d[0], d[1], d[2])).unwrap_or(V3::ZERO)
    }

    pub fn max_translation(&self) -> f64 {
        self.displacements.iter().map(|d| (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()).fold(0.0, f64::max)
    }
}

pub fn solve(model: &AnalysisModel, settings: &Settings) -> Result<Results, AnalysisError> {
    if !settings.tolerance.is_finite() || settings.tolerance <= 0.0 || settings.max_iterations == 0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let case = settings.load_case;
    validate(model, case)?;
    let mut elements = model.members.iter().enumerate().map(|(i, member)| element_data(model, i, member)).collect::<Result<Vec<_>, _>>()?;
    let shells = shell_elements(model)?;
    let dof_count = model.nodes.len() * DOFS;

    let mut force = vec![0.0; dof_count];
    for load in model.node_loads.iter().filter(|load| load.case == case) {
        let base = load.node * DOFS;
        for (i, value) in [load.force.x, load.force.y, load.force.z, load.moment.x, load.moment.y, load.moment.z].into_iter().enumerate() {
            force[base + i] += value;
        }
    }
    for load in model.surface_loads.iter().filter(|load| load.case == case) {
        match load.direction {
            Some(direction) => crate::shell::pressure_vector(&shells[load.shell], &mut force, load.pressure, direction),
            None => crate::shell::pressure(&shells[load.shell], &mut force, load.pressure),
        }
    }
    for load in model.shell_edge_loads.iter().filter(|load| load.case == case) {
        let shell = &model.shells[load.shell];
        let start = model.nodes[shell.nodes[load.edge]].position;
        let end = model.nodes[shell.nodes[(load.edge + 1) % shell.nodes.len()]].position;
        crate::shell::edge_load(&shells[load.shell], &mut force, load, start, end);
    }
    for data in &shells {
        crate::shell::self_weight(data, &mut force, model.materials[data.material].density, model.load_cases[case].self_weight_factor);
    }
    for load in model.shell_thermal_loads.iter().filter(|load| load.case == case) {
        let data = &shells[load.shell];
        crate::shell::thermal(data, &mut force, load.uniform * model.materials[data.material].thermal_expansion);
    }
    let mut consistent_loads = vec![[0.0; ELEMENT_DOFS]; model.members.len()];
    for (index, element) in elements.iter().enumerate() {
        let member = &model.members[index];
        let material = &model.materials[member.material];
        let section = &model.sections[member.section];
        let self_weight = -9.81 * material.density * section.area * model.load_cases[case].self_weight_factor;
        let weight = V3::new(0.0, 0.0, self_weight);
        let mut global_start = weight;
        let mut global_end = weight;
        let mut local_start = V3::ZERO;
        let mut local_end = V3::ZERO;
        let mut torsion_start = 0.0;
        let mut torsion_end = 0.0;
        let mut global_moment_start = V3::ZERO;
        let mut global_moment_end = V3::ZERO;
        let mut local_moment_start = V3::ZERO;
        let mut local_moment_end = V3::ZERO;
        for load in model.member_loads.iter().filter(|load| load.case == case && load.member == index) {
            global_start = global_start + load.global_force_per_length;
            global_end = global_end + load.global_force_per_length_end.unwrap_or(load.global_force_per_length);
            local_start = local_start + load.local_force_per_length;
            local_end = local_end + load.local_force_per_length_end.unwrap_or(load.local_force_per_length);
            torsion_start += load.torsion_per_length;
            torsion_end += load.torsion_per_length_end.unwrap_or(load.torsion_per_length);
            global_moment_start = global_moment_start + load.global_moment_per_length;
            global_moment_end = global_moment_end + load.global_moment_per_length_end.unwrap_or(load.global_moment_per_length);
            local_moment_start = local_moment_start + load.local_moment_per_length;
            local_moment_end = local_moment_end + load.local_moment_per_length_end.unwrap_or(load.local_moment_per_length);
        }
        let moment_start = local_vector(element.rotation, global_moment_start) + local_moment_start + V3::new(torsion_start, 0.0, 0.0);
        let moment_end = local_vector(element.rotation, global_moment_end) + local_moment_end + V3::new(torsion_end, 0.0, 0.0);
        if global_start.len() > 0.0
            || global_end.len() > 0.0
            || local_start.len() > 0.0
            || local_end.len() > 0.0
            || moment_start.len() > 0.0
            || moment_end.len() > 0.0
        {
            consistent_loads[index] = consistent_linear_load(
                element.length,
                element.sliding,
                element.rotation,
                global_start,
                global_end,
                local_start,
                local_end,
                moment_start,
                moment_end,
            );
        }
        for load in model.member_loads.iter().filter(|load| {
            load.case == case && load.member == index && (!load.global_force_per_length_points.is_empty() || !load.local_force_per_length_points.is_empty())
        }) {
            let correction = consistent_piecewise_force_correction(element.length, element.sliding, element.rotation, load);
            for (target, value) in consistent_loads[index].iter_mut().zip(correction) {
                *target += value;
            }
        }
    }
    for load in model.member_point_loads.iter().filter(|load| load.case == case) {
        let element = &elements[load.member];
        let point = consistent_point_load(element.length, element.sliding, element.rotation, load);
        for (target, value) in consistent_loads[load.member].iter_mut().zip(point) {
            *target += value;
        }
    }
    for load in model.thermal_loads.iter().filter(|load| load.case == case) {
        let expansion = model.materials[model.members[load.member].material].thermal_expansion;
        // Warmed, it pushes its joints apart.
        let axial = axial_stiffness(model, load.member) * expansion * load.uniform;
        consistent_loads[load.member][0] -= axial;
        consistent_loads[load.member][6] += axial;
        if load.gradient != 0.0 {
            let moment = bending_stiffness(model, load.member)[0] * expansion * load.gradient / load.depth;
            consistent_loads[load.member][4] -= moment;
            consistent_loads[load.member][10] += moment;
        }
    }
    for load in model.prestrain_loads.iter().filter(|load| load.case == case) {
        let axial = axial_stiffness(model, load.member) * load.strain;
        consistent_loads[load.member][0] += axial;
        consistent_loads[load.member][6] -= axial;
    }
    let mut effective_loads = consistent_loads.clone();
    for (index, element) in elements.iter_mut().enumerate() {
        effective_loads[index] = condense_releases(element, effective_loads[index], &model.members[index])?;
    }
    let stiffness = SparseMatrix::assemble(elastic_rows(model, &elements, &shells)?);
    for (index, element) in elements.iter().enumerate() {
        let global = transpose_transform(element.rotation, effective_loads[index]);
        for (end, &node) in element.nodes.iter().enumerate() {
            for dof in 0..DOFS {
                force[node * DOFS + dof] += global[end * DOFS + dof];
            }
        }
    }

    let bindings = constraint_bindings(model)?;
    let prescribed = prescribed_displacements(model, case, &bindings);
    let prescribed_force = stiffness.multiply(&prescribed);
    let equilibrium_force: Vec<f64> = force.iter().zip(&prescribed_force).map(|(load, restraint)| load - restraint).collect();
    let mut reduced_rows = vec![BTreeMap::<usize, f64>::new(); bindings.independent.len()];
    for global_row in 0..dof_count {
        for entry in stiffness.offsets[global_row]..stiffness.offsets[global_row + 1] {
            let global_column = stiffness.columns[entry];
            for &(row, ca) in &bindings.coefficients[global_row] {
                for &(column, cb) in &bindings.coefficients[global_column] {
                    *reduced_rows[row].entry(column).or_insert(0.0) += stiffness.values[entry] * ca * cb;
                }
            }
        }
    }
    let held = hold_idle_rotations(&mut reduced_rows, &bindings.independent);
    let reduced = SparseMatrix::assemble(reduced_rows);
    let mut rhs = vec![0.0; bindings.independent.len()];
    for (global, load) in equilibrium_force.iter().enumerate() {
        for &(row, coefficient) in &bindings.coefficients[global] {
            rhs[row] += load * coefficient;
        }
    }
    let reduced_displacement = reduced.solve_spd(&rhs, settings.tolerance, settings.max_iterations, &bindings.independent)?;
    // A moment on a joint that nothing keeps from turning has no equilibrium.
    let greatest = rhs.iter().fold(0.0_f64, |greatest, value| greatest.max(value.abs()));
    if let Some((row, _)) = held.iter().find(|(row, stiffness)| (stiffness * reduced_displacement[*row]).abs() > 1.0e-6 * greatest) {
        return Err(AnalysisError::Singular { dof: bindings.independent[*row] });
    }

    let mut displacement = prescribed;
    for (global, displacement) in displacement.iter_mut().enumerate() {
        for &(row, coefficient) in &bindings.coefficients[global] {
            *displacement += reduced_displacement[row] * coefficient;
        }
    }
    let internal = stiffness.multiply(&displacement);
    let residual = bindings.independent.iter().map(|&i| (internal[i] - equilibrium_force[i]).powi(2)).sum::<f64>().sqrt();
    let load_norm = equilibrium_force.iter().map(|value| value * value).sum::<f64>().sqrt();
    let unbalanced: Vec<f64> = internal.iter().zip(&force).map(|(internal, force)| internal - force).collect();
    let reactions = support_reactions(model, &bindings, &unbalanced, &displacement);

    let mut member_results = Vec::with_capacity(elements.len());
    for (index, element) in elements.iter().enumerate() {
        let mut global_u = [0.0; ELEMENT_DOFS];
        for (end, &node) in element.nodes.iter().enumerate() {
            global_u[end * DOFS..end * DOFS + DOFS].copy_from_slice(&displacement[node * DOFS..node * DOFS + DOFS]);
        }
        let local_u = transform(element.rotation, global_u);
        let mut recovered_u = local_u;
        if let Some(release) = &element.release {
            let mut released_rhs = vec![0.0; release.released.len()];
            for (row, &released) in release.released.iter().enumerate() {
                let mut value = consistent_loads[index][released];
                for &fixed in &release.fixed {
                    value -= element.stiffness_local[released][fixed] * local_u[fixed];
                }
                released_rhs[row] = value;
            }
            for (row, &released) in release.released.iter().enumerate() {
                recovered_u[released] = release.inverse[row].iter().zip(&released_rhs).map(|(coefficient, value)| coefficient * value).sum();
            }
        }
        let mut local_forces = [0.0; ELEMENT_DOFS];
        for (i, row) in element.stiffness_local.iter().enumerate() {
            local_forces[i] = row.iter().zip(recovered_u).map(|(k, u)| k * u).sum::<f64>() - consistent_loads[index][i];
        }
        let soil_pressure = model.members[index].foundation.map_or([[0.0; 3]; 2], |foundation| {
            let moduli = [foundation.tangent_modulus, foundation.normal_modulus, foundation.normal_modulus];
            std::array::from_fn(|end| std::array::from_fn(|axis| -moduli[axis] * local_u[end * DOFS + axis]))
        });
        member_results.push(MemberResult { local_end_forces: local_forces, soil_pressure });
    }

    let thermal_delta = |index: usize| {
        let material = model.shells[index].material;
        model.shell_thermal_loads.iter().filter(|load| load.case == case && load.shell == index).map(|load| load.uniform).sum::<f64>()
            * model.materials[material].thermal_expansion
    };
    let shell_results = shells
        .iter()
        .enumerate()
        .map(|(index, data)| crate::shell::results(data, model.shells[index].foundation, &displacement, thermal_delta(index)))
        .collect();
    let displacements = (0..model.nodes.len()).map(|node| std::array::from_fn(|dof| displacement[node * DOFS + dof])).collect();
    Ok(Results { case, displacements, reactions, members: member_results, shells: shell_results, relative_residual: residual / load_norm.max(1.0) })
}

pub fn solve_linear_static(model: &AnalysisModel, case: usize) -> Result<Results, AnalysisError> {
    solve(model, &Settings { load_case: case, ..Settings::default() })
}

pub fn member_forces_from_displacements(
    model: &AnalysisModel,
    displacements: &[[f64; DOFS]],
) -> Result<Vec<([f64; ELEMENT_DOFS], [f64; ELEMENT_DOFS])>, AnalysisError> {
    if displacements.len() != model.nodes.len() {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    validate(model, 0)?;
    let mut elements = model.members.iter().enumerate().map(|(i, member)| element_data(model, i, member)).collect::<Result<Vec<_>, _>>()?;
    for (index, element) in elements.iter_mut().enumerate() {
        condense_releases(element, [0.0; ELEMENT_DOFS], &model.members[index])?;
    }
    let mut output = Vec::with_capacity(elements.len());
    for element in &elements {
        let mut global_u = [0.0; ELEMENT_DOFS];
        for (end, &node) in element.nodes.iter().enumerate() {
            global_u[end * DOFS..end * DOFS + DOFS].copy_from_slice(&displacements[node]);
        }
        let local_u = transform(element.rotation, global_u);
        let mut recovered_u = local_u;
        if let Some(release) = &element.release {
            let mut released_rhs = vec![0.0; release.released.len()];
            for (row, &released) in release.released.iter().enumerate() {
                let mut value = 0.0;
                for &fixed in &release.fixed {
                    value -= element.stiffness_local[released][fixed] * local_u[fixed];
                }
                released_rhs[row] = value;
            }
            for (row, &released) in release.released.iter().enumerate() {
                recovered_u[released] = release.inverse[row].iter().zip(&released_rhs).map(|(coefficient, value)| coefficient * value).sum();
            }
        }
        let local_forces = std::array::from_fn(|index| element.stiffness_local[index].iter().zip(recovered_u).map(|(k, u)| k * u).sum());
        let global_forces = transpose_transform(element.rotation, local_forces);
        output.push((local_forces, global_forces));
    }
    Ok(output)
}

pub fn elastic_support_forces_from_displacements(model: &AnalysisModel, displacements: &[[f64; DOFS]]) -> Result<Vec<[f64; DOFS]>, AnalysisError> {
    if displacements.len() != model.nodes.len() || !displacements.iter().flatten().all(|value| value.is_finite()) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    validate(model, 0)?;
    let mut elements = model.members.iter().enumerate().map(|(i, member)| element_data(model, i, member)).collect::<Result<Vec<_>, _>>()?;
    for (index, element) in elements.iter_mut().enumerate() {
        condense_releases(element, [0.0; ELEMENT_DOFS], &model.members[index])?;
    }
    let mut rows = vec![BTreeMap::<usize, f64>::new(); model.nodes.len() * DOFS];
    add_elastic_supports(model, &elements, &mut rows)?;
    let displacement: Vec<f64> = displacements.iter().flat_map(|node| node.iter().copied()).collect();
    let internal = SparseMatrix::assemble(rows).multiply(&displacement);
    Ok((0..model.nodes.len()).map(|node| std::array::from_fn(|dof| internal[node * DOFS + dof])).collect())
}

/// What the elastic links take from each node for given displacements.
pub(crate) fn link_forces_from_displacements(model: &AnalysisModel, displacements: &[[f64; DOFS]]) -> Result<Vec<[f64; DOFS]>, AnalysisError> {
    let mut rows = vec![BTreeMap::<usize, f64>::new(); model.nodes.len() * DOFS];
    add_links(model, &mut rows)?;
    let internal = SparseMatrix::assemble(rows).multiply(&displacements.iter().flatten().copied().collect::<Vec<_>>());
    Ok((0..model.nodes.len()).map(|node| std::array::from_fn(|dof| internal[node * DOFS + dof])).collect())
}

pub fn shell_forces_from_displacements(model: &AnalysisModel, displacements: &[[f64; DOFS]]) -> Result<Vec<crate::shell::ShellResult>, AnalysisError> {
    if displacements.len() != model.nodes.len() || !displacements.iter().flatten().all(|value| value.is_finite()) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    validate(model, 0)?;
    let displacement: Vec<f64> = displacements.iter().flat_map(|node| node.iter().copied()).collect();
    let shells = shell_elements(model)?;
    Ok(shells.iter().zip(&model.shells).map(|(data, shell)| crate::shell::results(data, shell.foundation, &displacement, 0.0)).collect())
}

pub fn shell_nodal_forces_from_displacements(model: &AnalysisModel, displacements: &[[f64; DOFS]]) -> Result<Vec<[f64; DOFS]>, AnalysisError> {
    if displacements.len() != model.nodes.len() || !displacements.iter().flatten().all(|value| value.is_finite()) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    validate(model, 0)?;
    let shells = shell_elements(model)?;
    let mut rows = vec![BTreeMap::<usize, f64>::new(); model.nodes.len() * DOFS];
    for (data, shell) in shells.iter().zip(&model.shells) {
        crate::shell::assemble(data, &mut rows);
        if let Some(foundation) = shell.foundation {
            crate::shell::foundation(data, &mut rows, foundation);
        }
    }
    let displacement: Vec<f64> = displacements.iter().flat_map(|node| node.iter().copied()).collect();
    let internal = SparseMatrix::assemble(rows).multiply(&displacement);
    Ok((0..model.nodes.len()).map(|node| std::array::from_fn(|dof| internal[node * DOFS + dof])).collect())
}

struct ConstraintBindings {
    independent: Vec<usize>,
    coefficients: Vec<Vec<(usize, f64)>>,
    /// Every degree of freedom over the ones no link governs, the supported ones included.
    governing: Vec<Vec<(usize, f64)>>,
}

/// One displacement of a point of a rigid body from its master's six: u + θ × r, and θ itself.
fn rigid_body_row(dof: usize, offset: V3) -> [f64; DOFS] {
    match dof {
        0 => [1.0, 0.0, 0.0, 0.0, offset.z, -offset.y],
        1 => [0.0, 1.0, 0.0, -offset.z, 0.0, offset.x],
        2 => [0.0, 0.0, 1.0, offset.y, -offset.x, 0.0],
        _ => std::array::from_fn(|column| if column == dof { 1.0 } else { 0.0 }),
    }
}

/// Ties in one plate the nodes of every level declared rigid, over the links already there; the level of each new link.
fn level_diaphragms(model: &AnalysisModel, links: &mut Vec<crate::RigidLink>) -> Result<Vec<usize>, AnalysisError> {
    let mut levels = Vec::new();
    if !model.levels.iter().any(|level| level.rigid_diaphragm) {
        return Ok(levels);
    }
    const PLAN: [usize; 3] = [0, 1, 5];
    // The master that moves a node in plan, or none when a link moves it only in part.
    let leaders = links
        .iter()
        .filter_map(|link| {
            let held = PLAN.map(|dof| match link.kind {
                crate::RigidLinkKind::Body | crate::RigidLinkKind::Diaphragm => true,
                crate::RigidLinkKind::Partial(mask) => mask[dof],
            });
            held.contains(&true).then_some((link.slave, (held[0] && held[1]).then_some(link.master)))
        })
        .collect::<BTreeMap<_, _>>();
    for (level, _) in model.levels.iter().enumerate().filter(|(_, level)| level.rigid_diaphragm) {
        let mut roots = std::collections::BTreeSet::new();
        for node in model.node_levels.iter().filter(|(_, of)| **of == level).map(|(node, _)| *node) {
            if node >= model.nodes.len() || model.is_nonstructural_floor_master(node) {
                continue;
            }
            let mut root = node;
            for _ in 0..=leaders.len() {
                let Some(leader) = leaders.get(&root) else { break };
                root = leader.ok_or(AnalysisError::RigidLevel { level })?;
            }
            roots.insert(root);
        }
        let held = |node: &usize| PLAN.into_iter().filter(|dof| model.support_at(*node).get(*dof)).count();
        // The most supported node leads: the others can only follow.
        let Some(master) = roots.iter().copied().rev().max_by_key(held) else { continue };
        for slave in roots.into_iter().filter(|node| *node != master) {
            links.push(crate::RigidLink { master, slave, kind: crate::RigidLinkKind::Diaphragm });
            levels.push(level);
        }
    }
    Ok(levels)
}

fn constraint_bindings(model: &AnalysisModel) -> Result<ConstraintBindings, AnalysisError> {
    let mut rigid_links: Vec<_> = model
        .rigid_links
        .iter()
        .cloned()
        .chain(model.links.iter().filter(|link| link.kind == crate::LinkElementKind::Rigid).map(|link| crate::RigidLink {
            master: link.start,
            slave: link.end,
            kind: crate::RigidLinkKind::Body,
        }))
        .collect();
    let drawn = rigid_links.len();
    let levels = level_diaphragms(model, &mut rigid_links)?;
    let conflict = |index: usize| match index.checked_sub(drawn) {
        Some(place) => AnalysisError::RigidLevel { level: levels[place] },
        None => AnalysisError::InvalidReference { entity: EntityKind::RigidLink, index },
    };
    let dof_count = model.nodes.len() * DOFS;
    let mut slave_dofs = BTreeMap::<usize, usize>::new();
    let mut constrained = Vec::with_capacity(rigid_links.len());
    for (index, link) in rigid_links.iter().enumerate() {
        let mask = match link.kind {
            crate::model::RigidLinkKind::Body => [true; DOFS],
            crate::model::RigidLinkKind::Diaphragm => [true, true, false, false, false, true],
            crate::model::RigidLinkKind::Partial(mask) => mask,
        };
        for dof in (0..DOFS).filter(|dof| mask[*dof]) {
            if slave_dofs.insert(link.slave * DOFS + dof, index).is_some() {
                return Err(conflict(index));
            }
        }
        constrained.push(mask);
    }

    let mut governing: Vec<Vec<(usize, f64)>> =
        (0..dof_count).map(|global| if slave_dofs.contains_key(&global) { Vec::new() } else { vec![(global, 1.0)] }).collect();
    let mut resolved = vec![false; dof_count];
    let mut pending: std::collections::BTreeSet<usize> = (0..rigid_links.len()).collect();
    while !pending.is_empty() {
        let mut completed = Vec::new();
        for &index in &pending {
            let link = &rigid_links[index];
            let master_ready = (0..DOFS).map(|dof| link.master * DOFS + dof).all(|global| !slave_dofs.contains_key(&global) || resolved[global]);
            if !master_ready {
                continue;
            }
            let offset = model.nodes[link.slave].position - model.nodes[link.master].position;
            for dof in (0..DOFS).filter(|dof| constrained[index][*dof]) {
                let mut row = rigid_body_row(dof, offset);
                if link.kind == crate::RigidLinkKind::Diaphragm {
                    // A diaphragm is rigid only in its own plane.
                    (row[3], row[4]) = (0.0, 0.0);
                }
                let mut merged = BTreeMap::<usize, f64>::new();
                for (master_dof, factor) in row.into_iter().enumerate().filter(|(_, factor)| *factor != 0.0) {
                    for &(global, coefficient) in &governing[link.master * DOFS + master_dof] {
                        *merged.entry(global).or_insert(0.0) += factor * coefficient;
                    }
                }
                let slave = link.slave * DOFS + dof;
                governing[slave] = merged.into_iter().filter(|(_, coefficient)| *coefficient != 0.0).collect();
                resolved[slave] = true;
            }
            completed.push(index);
        }
        if completed.is_empty() {
            return Err(conflict(pending.first().copied().unwrap_or(0)));
        }
        for index in completed {
            pending.remove(&index);
        }
    }

    let mut independent = Vec::new();
    let mut position = vec![None; dof_count];
    for (global, place) in position.iter_mut().enumerate() {
        if !solver_support_at(model, global / DOFS).get(global % DOFS) && !slave_dofs.contains_key(&global) {
            *place = Some(independent.len());
            independent.push(global);
        }
    }
    let coefficients: Vec<Vec<(usize, f64)>> =
        governing.iter().map(|terms| terms.iter().filter_map(|(global, coefficient)| position[*global].map(|row| (row, *coefficient))).collect()).collect();
    for (&global, &index) in &slave_dofs {
        // A support cannot hold a degree of freedom that a link moves.
        if !coefficients[global].is_empty() && solver_support_at(model, global / DOFS).get(global % DOFS) {
            return Err(conflict(index));
        }
    }
    Ok(ConstraintBindings { independent, coefficients, governing })
}

/// Reactions of supports and springs from what the joints leave unbalanced.
fn support_reactions(model: &AnalysisModel, bindings: &ConstraintBindings, unbalanced: &[f64], displacement: &[f64]) -> Vec<[f64; DOFS]> {
    let mut reactions = vec![[0.0; DOFS]; model.nodes.len()];
    let supports: Vec<_> = (0..model.nodes.len()).map(|node| solver_support_at(model, node)).collect();
    for (node_index, node) in model.nodes.iter().enumerate() {
        for dof in 0..DOFS {
            let global = node_index * DOFS + dof;
            if !supports[node_index].get(dof) && node.springs[dof] != 0.0 {
                reactions[node_index][dof] -= node.springs[dof] * displacement[global];
            }
            let unbalanced = unbalanced[global];
            if supports[node_index].get(dof) {
                reactions[node_index][dof] += unbalanced;
                continue;
            }
            // What a link holds goes to the supports of its master.
            for &(governing, coefficient) in bindings.governing[global].iter().filter(|(governing, _)| *governing != global) {
                if supports[governing / DOFS].get(governing % DOFS) {
                    reactions[governing / DOFS][governing % DOFS] += unbalanced * coefficient;
                }
            }
        }
    }
    reactions
}

/// Reactions of a displaced shape without loads, links and rigid levels included.
pub(crate) fn reactions_from_internal(
    model: &AnalysisModel,
    internal: &[[f64; DOFS]],
    displacements: &[[f64; DOFS]],
) -> Result<Vec<[f64; DOFS]>, AnalysisError> {
    Ok(support_reactions(model, &constraint_bindings(model)?, internal.as_flattened(), displacements.as_flattened()))
}

fn prescribed_displacements(model: &AnalysisModel, case: usize, bindings: &ConstraintBindings) -> Vec<f64> {
    let mut settled = vec![0.0; model.nodes.len() * DOFS];
    for settlement in model.support_settlements.iter().filter(|settlement| settlement.case == case) {
        for dof in 0..DOFS {
            settled[settlement.node * DOFS + dof] += settlement.displacement[dof];
        }
    }
    bindings.governing.iter().map(|terms| terms.iter().map(|(global, coefficient)| settled[*global] * coefficient).sum()).collect()
}

fn solver_support_at(model: &AnalysisModel, node: usize) -> crate::Support {
    if model.is_nonstructural_floor_master(node) { crate::Support::FIXED } else { model.support_at(node) }
}

/// Elastic stiffness of the whole model, the same for the statics, the modes and the buckling.
fn elastic_rows(model: &AnalysisModel, elements: &[ElementData], shells: &[crate::shell::ShellData]) -> Result<Vec<BTreeMap<usize, f64>>, AnalysisError> {
    let mut rows = vec![BTreeMap::<usize, f64>::new(); model.nodes.len() * DOFS];
    for element in elements {
        add_element(&mut rows, element.nodes, &element.stiffness_global);
    }
    add_elastic_supports(model, elements, &mut rows)?;
    add_links(model, &mut rows)?;
    for (data, shell) in shells.iter().zip(&model.shells) {
        crate::shell::assemble(data, &mut rows);
        if let Some(foundation) = shell.foundation {
            crate::shell::foundation(data, &mut rows, foundation);
        }
    }
    Ok(rows)
}

fn add_element(rows: &mut [BTreeMap<usize, f64>], nodes: [usize; 2], matrix: &[[f64; ELEMENT_DOFS]; ELEMENT_DOFS]) {
    let global = |dof: usize| nodes[dof / DOFS] * DOFS + dof % DOFS;
    for (a, values) in matrix.iter().enumerate() {
        for (b, value) in values.iter().enumerate().filter(|(_, value)| **value != 0.0) {
            *rows[global(a)].entry(global(b)).or_insert(0.0) += value;
        }
    }
}

fn add_elastic_supports(model: &AnalysisModel, elements: &[ElementData], rows: &mut [BTreeMap<usize, f64>]) -> Result<(), AnalysisError> {
    for (index, node) in model.nodes.iter().enumerate() {
        for (dof, stiffness) in node.springs.iter().enumerate() {
            if *stiffness != 0.0 {
                *rows[index * DOFS + dof].entry(index * DOFS + dof).or_insert(0.0) += stiffness;
            }
        }
    }
    for (member, element) in model.members.iter().zip(elements) {
        let Some(foundation) = member.foundation else { continue };
        let mut local = [[0.0; ELEMENT_DOFS]; ELEMENT_DOFS];
        for (axis, modulus) in [foundation.tangent_modulus, foundation.normal_modulus, foundation.normal_modulus].into_iter().enumerate() {
            let stiffness = modulus * foundation.contact_width * element.length / 6.0;
            for (end, factor) in [(0, 2.0), (1, 2.0)] {
                local[end * DOFS + axis][end * DOFS + axis] += stiffness * factor;
            }
            local[axis][DOFS + axis] += stiffness;
            local[DOFS + axis][axis] += stiffness;
        }
        if foundation.contact_height > 0.0 {
            local = crate::foundation::full_contact_foundation_stiffness_with_faces(
                element.length,
                foundation.contact_width,
                foundation.contact_height,
                foundation.normal_modulus,
                foundation.tangent_modulus,
                foundation.contact_faces,
            )?;
        }
        for end_row in 0..2 {
            for end_column in 0..2 {
                for i in 0..DOFS {
                    for j in 0..DOFS {
                        let value = (0..DOFS)
                            .flat_map(|r| (0..DOFS).map(move |c| (r, c)))
                            .map(|(r, c)| {
                                let left = if r < 3 && i < 3 {
                                    element.rotation[r][i]
                                } else if r >= 3 && i >= 3 {
                                    element.rotation[r - 3][i - 3]
                                } else {
                                    0.0
                                };
                                let right = if c < 3 && j < 3 {
                                    element.rotation[c][j]
                                } else if c >= 3 && j >= 3 {
                                    element.rotation[c - 3][j - 3]
                                } else {
                                    0.0
                                };
                                left * local[end_row * DOFS + r][end_column * DOFS + c] * right
                            })
                            .sum::<f64>();
                        if value != 0.0 {
                            let row = element.nodes[end_row] * DOFS + i;
                            let column = element.nodes[end_column] * DOFS + j;
                            *rows[row].entry(column).or_insert(0.0) += value;
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

fn add_links(model: &AnalysisModel, rows: &mut [BTreeMap<usize, f64>]) -> Result<(), AnalysisError> {
    for (index, link) in model.links.iter().enumerate().filter(|(_, link)| link.kind == crate::LinkElementKind::Generic) {
        for dof in 0..DOFS {
            let Some(material_index) = link.materials[dof] else { continue };
            let Some(material) = model.project.uniaxial_materials.get(material_index) else {
                return Err(AnalysisError::InvalidReference { entity: EntityKind::RigidLink, index });
            };
            if !matches!(material.kind, crate::UniaxialKind::Elastic) || !material.stiffness.is_finite() || material.stiffness < 0.0 {
                return Err(AnalysisError::InvalidProperties { entity: EntityKind::RigidLink, index });
            }
            let stiffness = material.stiffness;
            let start = link.start * DOFS + dof;
            let end = link.end * DOFS + dof;
            *rows[start].entry(start).or_insert(0.0) += stiffness;
            *rows[end].entry(end).or_insert(0.0) += stiffness;
            *rows[start].entry(end).or_insert(0.0) -= stiffness;
            *rows[end].entry(start).or_insert(0.0) -= stiffness;
        }
    }
    Ok(())
}

fn validate(model: &AnalysisModel, case: usize) -> Result<(), AnalysisError> {
    if case >= model.load_cases.len() {
        return Err(AnalysisError::InvalidLoadCase { case });
    }
    if model.nodes.is_empty() || (model.members.is_empty() && model.shells.is_empty() && model.links.is_empty() && model.node_foundations.is_empty()) {
        return Err(AnalysisError::EmptyModel);
    }
    let elastic_support = model.nodes.iter().any(|node| node.springs.iter().any(|stiffness| *stiffness > 0.0))
        || model.members.iter().any(|member| member.foundation.is_some_and(|foundation| foundation.normal_modulus > 0.0 || foundation.tangent_modulus > 0.0))
        || model.shells.iter().any(|shell| shell.foundation.is_some_and(|foundation| foundation.normal_modulus > 0.0 || foundation.tangent_modulus > 0.0))
        || model.links.iter().any(|link| {
            link.kind == crate::LinkElementKind::Generic
                && link.materials.iter().flatten().any(|index| model.project.uniaxial_materials.get(*index).is_some_and(|material| material.stiffness > 0.0))
        })
        || model.node_foundations.values().any(|assignment| assignment.nonlinear.is_some_and(|data| data.initial_stiffness > 0.0));
    let shell_support = model.shell_supports.iter().any(|restraint| restraint.support.count() > 0);
    if !model.nodes.iter().any(|node| node.support.count() > 0) && !shell_support && !elastic_support {
        return Err(AnalysisError::Unrestrained);
    }
    for (i, node) in model.nodes.iter().enumerate() {
        let p = node.position;
        if ![p.x, p.y, p.z].into_iter().all(f64::is_finite) {
            return Err(AnalysisError::NonFinite { entity: EntityKind::Node, index: i });
        }
        if !node.springs.iter().all(|stiffness| stiffness.is_finite() && *stiffness >= 0.0) {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::Node, index: i });
        }
        if !node.mass.iter().all(|mass| mass.is_finite() && *mass >= 0.0) {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::Node, index: i });
        }
    }
    for (i, material) in model.materials.iter().enumerate() {
        if material.elastic_modulus <= 0.0
            || !material.elastic_modulus.is_finite()
            || !(-1.0..0.5).contains(&material.poisson)
            || material.density < 0.0
            || !material.density.is_finite()
            || !material.thermal_expansion.is_finite()
        {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::Material, index: i });
        }
    }
    for (i, section) in model.sections.iter().enumerate() {
        if !section.is_valid() {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: i });
        }
    }
    for (i, member) in model.members.iter().enumerate() {
        if member.start >= model.nodes.len()
            || member.end >= model.nodes.len()
            || member.material >= model.materials.len()
            || member.section >= model.sections.len()
        {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::Member, index: i });
        }
        if !member.angle.is_finite() {
            return Err(AnalysisError::NonFinite { entity: EntityKind::Member, index: i });
        }
        if let Some(foundation) = member.foundation {
            let valid = [foundation.normal_modulus, foundation.tangent_modulus, foundation.contact_width, foundation.contact_height]
                .iter()
                .all(|value| value.is_finite())
                && foundation.normal_modulus >= 0.0
                && foundation.tangent_modulus >= 0.0
                && foundation.contact_height >= 0.0
                && (foundation.contact_height == 0.0 || foundation.contact_faces.iter().any(|active| *active))
                && (foundation.contact_width > 0.0 || (foundation.normal_modulus == 0.0 && foundation.tangent_modulus == 0.0));
            if !valid {
                return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: i });
            }
        }
    }
    for (i, shell) in model.shells.iter().enumerate() {
        if !(3..=4).contains(&shell.nodes.len()) || shell.nodes.iter().any(|node| *node >= model.nodes.len()) || shell.material >= model.materials.len() {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::Shell, index: i });
        }
        if !shell.thickness.is_finite() || shell.thickness <= 0.0 {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: i });
        }
        if let Some(foundation) = shell.foundation {
            let valid = [foundation.normal_modulus, foundation.tangent_modulus].iter().all(|value| value.is_finite() && *value >= 0.0);
            if !valid {
                return Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: i });
            }
        }
    }
    for (i, load) in model.surface_loads.iter().enumerate() {
        if load.case >= model.load_cases.len() || load.shell >= model.shells.len() {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::SurfaceLoad, index: i });
        }
        let invalid_direction =
            load.direction.is_some_and(|direction| ![direction.x, direction.y, direction.z].into_iter().all(f64::is_finite) || direction.len() <= 1.0e-10);
        if !load.pressure.is_finite() || invalid_direction {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::SurfaceLoad, index: i });
        }
    }
    for (i, load) in model.shell_thermal_loads.iter().enumerate() {
        if load.case >= model.load_cases.len() || load.shell >= model.shells.len() {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::ShellThermalLoad, index: i });
        }
        if !load.uniform.is_finite() {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::ShellThermalLoad, index: i });
        }
    }
    for (i, load) in model.shell_edge_loads.iter().enumerate() {
        if load.case >= model.load_cases.len() || load.shell >= model.shells.len() || load.edge >= model.shells[load.shell].nodes.len() {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::ShellEdgeLoad, index: i });
        }
        let vectors = [load.global_start, load.global_end, load.local_start];
        if vectors.into_iter().chain(load.local_end).any(|point| ![point.x, point.y, point.z].into_iter().all(f64::is_finite)) {
            return Err(AnalysisError::NonFinite { entity: EntityKind::ShellEdgeLoad, index: i });
        }
    }
    for (i, restraint) in model.shell_supports.iter().enumerate() {
        let Some(shell) = model.shells.get(restraint.shell) else {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::ShellSupport, index: i });
        };
        if restraint.edge.is_some_and(|edge| edge >= shell.nodes.len()) {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::ShellSupport, index: i });
        }
    }
    for (i, load) in model.node_loads.iter().enumerate() {
        if load.case >= model.load_cases.len() || load.node >= model.nodes.len() {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::NodeLoad, index: i });
        }
        if ![load.force.x, load.force.y, load.force.z, load.moment.x, load.moment.y, load.moment.z].into_iter().all(f64::is_finite) {
            return Err(AnalysisError::NonFinite { entity: EntityKind::NodeLoad, index: i });
        }
    }
    for (i, settlement) in model.support_settlements.iter().enumerate() {
        if settlement.case >= model.load_cases.len() || settlement.node >= model.nodes.len() {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::NodeLoad, index: i });
        }
        let support = solver_support_at(model, settlement.node);
        if !settlement.displacement.iter().all(|value| value.is_finite())
            || settlement.displacement.iter().enumerate().any(|(dof, value)| *value != 0.0 && !support.get(dof))
        {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::Node, index: settlement.node });
        }
    }
    for (i, load) in model.member_loads.iter().enumerate() {
        if load.case >= model.load_cases.len() || load.member >= model.members.len() {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::MemberLoad, index: i });
        }
        let vectors = [
            Some(load.global_force_per_length),
            load.global_force_per_length_end,
            Some(load.local_force_per_length),
            load.local_force_per_length_end,
            Some(load.global_moment_per_length),
            load.global_moment_per_length_end,
            Some(load.local_moment_per_length),
            load.local_moment_per_length_end,
        ];
        if vectors.into_iter().flatten().any(|q| ![q.x, q.y, q.z].into_iter().all(f64::is_finite))
            || !load.torsion_per_length.is_finite()
            || load.torsion_per_length_end.is_some_and(|value| !value.is_finite())
        {
            return Err(AnalysisError::NonFinite { entity: EntityKind::MemberLoad, index: i });
        }
        if !crate::model::valid_member_load_points(&load.global_force_per_length_points)
            || !crate::model::valid_member_load_points(&load.local_force_per_length_points)
        {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::MemberLoad, index: i });
        }
    }
    for (i, load) in model.member_point_loads.iter().enumerate() {
        if load.case >= model.load_cases.len() || load.member >= model.members.len() {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::MemberLoad, index: i });
        }
        let member = &model.members[load.member];
        let length = (model.nodes[member.end].position - model.nodes[member.start].position).len();
        let vectors = [load.global_force, load.local_force, load.global_moment, load.local_moment];
        if !load.station.is_finite() || vectors.into_iter().any(|vector| ![vector.x, vector.y, vector.z].into_iter().all(f64::is_finite)) {
            return Err(AnalysisError::NonFinite { entity: EntityKind::MemberLoad, index: i });
        }
        if load.station < 0.0 || load.station > length {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::MemberLoad, index: i });
        }
    }
    for (i, load) in model.thermal_loads.iter().enumerate() {
        if load.case >= model.load_cases.len() || load.member >= model.members.len() {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::ThermalLoad, index: i });
        }
        if !load.uniform.is_finite() || !load.gradient.is_finite() || !load.depth.is_finite() || (load.gradient != 0.0 && load.depth <= 0.0) {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::ThermalLoad, index: i });
        }
    }
    for (i, load) in model.prestrain_loads.iter().enumerate() {
        if load.case >= model.load_cases.len() || load.member >= model.members.len() {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::PrestrainLoad, index: i });
        }
        if !load.strain.is_finite() || model.members[load.member].kind != crate::model::MemberKind::Truss {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::PrestrainLoad, index: i });
        }
    }
    for (i, link) in model.rigid_links.iter().enumerate() {
        if link.master >= model.nodes.len() || link.slave >= model.nodes.len() || link.master == link.slave {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::RigidLink, index: i });
        }
    }
    for (i, link) in model.links.iter().enumerate() {
        if link.start >= model.nodes.len() || link.end >= model.nodes.len() || link.start == link.end {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::RigidLink, index: i });
        }
        if link.materials.iter().flatten().any(|index| *index >= model.project.uniaxial_materials.len()) {
            return Err(AnalysisError::InvalidReference { entity: EntityKind::RigidLink, index: i });
        }
    }
    if !model.load_cases.iter().all(|load_case| load_case.self_weight_factor.is_finite()) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::LoadCase, index: case });
    }
    Ok(())
}

pub(crate) struct ElementData {
    /// Shares of shear along the local y and z axes.
    pub(crate) sliding: [f64; 2],
    pub(crate) length: f64,
    pub(crate) rotation: [[f64; 3]; 3],
    stiffness_local: [[f64; ELEMENT_DOFS]; ELEMENT_DOFS],
    stiffness_global: [[f64; ELEMENT_DOFS]; ELEMENT_DOFS],
    nodes: [usize; 2],
    release: Option<ReleaseData>,
}

struct ReleaseData {
    follows: [[f64; ELEMENT_DOFS]; ELEMENT_DOFS],
    fixed: Vec<usize>,
    released: Vec<usize>,
    inverse: Vec<Vec<f64>>,
}

/// Local axes of a member along a unit direction: x along it, z upwards, or along global Y when it stands.
pub(crate) fn local_axes(x: V3) -> [V3; 3] {
    let reference = if x.z.abs() < 0.95 { V3::new(0.0, 0.0, 1.0) } else { V3::new(0.0, 1.0, 0.0) };
    let y = reference.cross(x).normalized();
    [x, y, x.cross(y).normalized()]
}

/// Local axes of a member, with the turn of its own section.
pub(crate) fn member_axes(model: &AnalysisModel, member: &Member) -> [V3; 3] {
    let [x, y, z] = local_axes((model.nodes[member.end].position - model.nodes[member.start].position).normalized());
    let (sin, cos) = member.angle.sin_cos();
    [x, y * cos + z * sin, z * cos - y * sin]
}

/// The sections of two members of one line stand the same way.
pub(crate) fn aligned_sections(model: &AnalysisModel, a: &Member, b: &Member) -> bool {
    member_axes(model, a)[2].dot(member_axes(model, b)[2]) > 1.0 - 1.0e-6
}

fn stiffness_factors(model: &AnalysisModel, member: usize) -> [f64; 2] {
    let factor = model.member_stiffness.get(&member).and_then(|index| model.project.stiffness_factors.get(*index));
    factor.map_or([1.0, 1.0], |factor| [factor.axial, factor.bending])
}

/// Axial stiffness of a member, as the analysis uses it.
fn axial_stiffness(model: &AnalysisModel, member: usize) -> f64 {
    let data = &model.members[member];
    model.materials[data.material].elastic_modulus * stiffness_factors(model, member)[0] * model.sections[data.section].area
}

/// The share φ/(1 + φ), φ = 12·EI/(G·As·L²), that shear has in the stiffness of a member along its local y and z axes.
pub(crate) fn sliding_shares(model: &AnalysisModel, member: usize, length: f64) -> [f64; 2] {
    let data = &model.members[member];
    let Some(areas) = model.sections[data.section].shear_areas.filter(|_| data.kind != crate::model::MemberKind::Truss) else { return [0.0; 2] };
    let [about_y, about_z] = bending_stiffness(model, member);
    let modulus = shear_modulus(model, member);
    [(about_z, areas[0]), (about_y, areas[1])].map(|(bending, area)| {
        let ratio = 12.0 * bending / (modulus * area * length * length);
        ratio / (1.0 + ratio)
    })
}

/// Shear modulus of a member; a reduced bending stiffness is reduced in shear too.
fn shear_modulus(model: &AnalysisModel, member: usize) -> f64 {
    model.materials[model.members[member].material].shear_modulus() * stiffness_factors(model, member)[1]
}

/// G·As of a member along its local y and z axes; infinite without shear areas.
pub(crate) fn shear_stiffness(model: &AnalysisModel, member: usize) -> [f64; 2] {
    let areas = model.sections[model.members[member].section].shear_areas;
    areas.map_or([f64::INFINITY; 2], |areas| areas.map(|area| shear_modulus(model, member) * area))
}

/// How a member bends across one axis at a fraction of its length: the displacement and the turn of the section for a
/// unit displacement and a unit turn of each end. `sliding` is the share of shear, zero in a slender member.
pub(crate) struct BendingShapes {
    pub place: [f64; 4],
    pub turn: [f64; 4],
}

pub(crate) fn bending_shapes(length: f64, xi: f64, sliding: f64) -> BendingShapes {
    let (xi2, xi3) = (xi * xi, xi * xi * xi);
    let slope = 6.0 * (xi2 - xi) / length;
    let bent = [1.0 - 3.0 * xi2 + 2.0 * xi3, length * (xi - 2.0 * xi2 + xi3), 3.0 * xi2 - 2.0 * xi3, length * (-xi2 + xi3)];
    let turned = [slope, 1.0 - 4.0 * xi + 3.0 * xi2, -slope, -2.0 * xi + 3.0 * xi2];
    let bow = length * (xi - xi2) / 2.0;
    let mix = |bent: [f64; 4], slid: [f64; 4]| std::array::from_fn(|index| bent[index] + sliding * (slid[index] - bent[index]));
    BendingShapes { place: mix(bent, [1.0 - xi, bow, xi, -bow]), turn: mix(turned, [0.0, 1.0 - xi, 0.0, xi]) }
}

/// Bending stiffness of a member about its local y and z axes, as the analysis uses it.
pub(crate) fn bending_stiffness(model: &AnalysisModel, member: usize) -> [f64; 2] {
    let data = &model.members[member];
    let modulus = model.materials[data.material].elastic_modulus * stiffness_factors(model, member)[1];
    [modulus * model.sections[data.section].iy, modulus * model.sections[data.section].iz]
}

pub(crate) fn element_data(model: &AnalysisModel, index: usize, member: &Member) -> Result<ElementData, AnalysisError> {
    let a = model.nodes[member.start].position;
    let b = model.nodes[member.end].position;
    let direction = b - a;
    let length = direction.len();
    if length <= 1.0e-8 || !length.is_finite() {
        return Err(AnalysisError::ZeroLength { member: index });
    }
    let rotation = member_axes(model, member).map(|axis| [axis.x, axis.y, axis.z]);
    let material = &model.materials[member.material];
    let section = &model.sections[member.section];
    // A truss turns freely about its own axis too.
    let torsion = if member.kind == crate::model::MemberKind::Truss { 0.0 } else { material.shear_modulus() * section.it };
    let sliding = sliding_shares(model, index, length);
    let stiffness_local = local_stiffness(length, axial_stiffness(model, index), bending_stiffness(model, index), torsion, sliding);
    let mut stiffness_global = [[0.0; ELEMENT_DOFS]; ELEMENT_DOFS];
    for end_row in 0..4 {
        for end_col in 0..4 {
            for i in 0..3 {
                for j in 0..3 {
                    stiffness_global[end_row * 3 + i][end_col * 3 + j] = (0..3)
                        .flat_map(|r| (0..3).map(move |c| (r, c)))
                        .map(|(r, c)| rotation[r][i] * stiffness_local[end_row * 3 + r][end_col * 3 + c] * rotation[c][j])
                        .sum();
                }
            }
        }
    }
    Ok(ElementData { length, sliding, rotation, stiffness_local, stiffness_global, nodes: [member.start, member.end], release: None })
}

pub(crate) fn condense_releases(element: &mut ElementData, loads: [f64; ELEMENT_DOFS], member: &Member) -> Result<[f64; ELEMENT_DOFS], AnalysisError> {
    let flags = if member.kind == crate::model::MemberKind::Truss { [[false, true, true]; 2] } else { member.releases };
    let rotational = [3, 4, 5, 9, 10, 11];
    let released = rotational.into_iter().filter(|dof| flags[dof / 6][dof % 6 - 3]).collect::<Vec<_>>();
    if released.is_empty() {
        return Ok(loads);
    }
    let fixed = (0..ELEMENT_DOFS).filter(|dof| !released.contains(dof)).collect::<Vec<_>>();
    let inverse = invert_release_matrix(element, &released)?;
    // Displacements of the whole element from those of the joints: a released end turns by itself.
    let mut follows = [[0.0; ELEMENT_DOFS]; ELEMENT_DOFS];
    for &column in &fixed {
        follows[column][column] = 1.0;
        for (r, &released_r) in released.iter().enumerate() {
            follows[released_r][column] =
                -released.iter().enumerate().map(|(c, &released_c)| inverse[r][c] * element.stiffness_local[released_c][column]).sum::<f64>();
        }
    }
    let effective_loads = std::array::from_fn(|column| (0..ELEMENT_DOFS).map(|row| follows[row][column] * loads[row]).sum());
    element.stiffness_global = transform_square(element.rotation, congruent(&follows, &element.stiffness_local));
    element.release = Some(ReleaseData { fixed, released, inverse, follows });
    Ok(effective_loads)
}

#[allow(clippy::needless_range_loop)]
fn invert_release_matrix(element: &ElementData, released: &[usize]) -> Result<Vec<Vec<f64>>, AnalysisError> {
    let matrix = &element.stiffness_local;
    let n = released.len();
    let mut augmented = vec![vec![0.0; n * 2]; n];
    for row in 0..n {
        for column in 0..n {
            augmented[row][column] = matrix[released[row]][released[column]];
        }
        augmented[row][n + row] = 1.0;
    }
    let scale = augmented.iter().flat_map(|row| row.iter()).fold(0.0_f64, |maximum, value| maximum.max(value.abs()));
    for column in 0..n {
        let pivot = (column..n).max_by(|a, b| augmented[*a][column].abs().total_cmp(&augmented[*b][column].abs())).unwrap_or(column);
        if augmented[pivot][column].abs() <= scale * 1.0e-12 {
            // The global direction nearest to the local axis that turns freely.
            let axis = element.rotation[released[column] % 3];
            let direction = (0..3).fold(0, |nearest, next| if axis[next].abs() > axis[nearest].abs() { next } else { nearest });
            return Err(AnalysisError::Singular { dof: element.nodes[released[column] / DOFS] * DOFS + 3 + direction });
        }
        augmented.swap(column, pivot);
        let divisor = augmented[column][column];
        for entry in 0..n * 2 {
            augmented[column][entry] /= divisor;
        }
        for row in 0..n {
            if row != column {
                let factor = augmented[row][column];
                for entry in 0..n * 2 {
                    augmented[row][entry] -= factor * augmented[column][entry];
                }
            }
        }
    }
    Ok(augmented.into_iter().map(|row| row[n..].to_vec()).collect())
}

fn local_stiffness(length: f64, axial: f64, [about_y, about_z]: [f64; 2], torsion: f64, [along_y, along_z]: [f64; 2]) -> [[f64; ELEMENT_DOFS]; ELEMENT_DOFS] {
    let mut k = [[0.0; ELEMENT_DOFS]; ELEMENT_DOFS];
    let axial = axial / length;
    k[0][0] = axial;
    k[0][6] = -axial;
    k[6][0] = -axial;
    k[6][6] = axial;
    let torsion = torsion / length;
    k[3][3] = torsion;
    k[3][9] = -torsion;
    k[9][3] = -torsion;
    k[9][9] = torsion;
    add_bending(&mut k, [1, 5, 7, 11], about_z, length, 1.0, along_y);
    add_bending(&mut k, [2, 4, 8, 10], about_y, length, -1.0, along_z);
    k
}

fn add_bending(k: &mut [[f64; ELEMENT_DOFS]; ELEMENT_DOFS], dofs: [usize; 4], ei: f64, length: f64, sign: f64, sliding: f64) {
    let bending = 1.0 - sliding;
    let (near, far) = (4.0 - 3.0 * sliding, 2.0 - 3.0 * sliding);
    let coefficients = [
        [12.0 * ei / length.powi(3), sign * 6.0 * ei / length.powi(2), -12.0 * ei / length.powi(3), sign * 6.0 * ei / length.powi(2)],
        [sign * 6.0 * ei / length.powi(2), near * ei / length, -sign * 6.0 * ei / length.powi(2), far * ei / length],
        [-12.0 * ei / length.powi(3), -sign * 6.0 * ei / length.powi(2), 12.0 * ei / length.powi(3), -sign * 6.0 * ei / length.powi(2)],
        [sign * 6.0 * ei / length.powi(2), far * ei / length, -sign * 6.0 * ei / length.powi(2), near * ei / length],
    ];
    for i in 0..4 {
        for j in 0..4 {
            k[dofs[i]][dofs[j]] += if i % 2 == 1 && j % 2 == 1 { coefficients[i][j] } else { coefficients[i][j] * bending };
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn consistent_linear_load(
    length: f64,
    sliding: [f64; 2],
    rotation: [[f64; 3]; 3],
    global_start: V3,
    global_end: V3,
    local_start: V3,
    local_end: V3,
    moment_start: V3,
    moment_end: V3,
) -> [f64; ELEMENT_DOFS] {
    let start = local_vector(rotation, global_start) + local_start;
    let end = local_vector(rotation, global_end) + local_end;
    let start = [start.x, start.y, start.z];
    let end = [end.x, end.y, end.z];
    let mut f = [0.0; ELEMENT_DOFS];
    for axis in 0..3 {
        let q0 = start[axis];
        let q1 = end[axis];
        f[axis] = length * (q0 / 3.0 + q1 / 6.0);
        f[axis + 6] = length * (q0 / 6.0 + q1 / 3.0);
    }
    let dy = end[1] - start[1];
    f[5] = start[1] * length.powi(2) / 12.0 + dy * length.powi(2) / 30.0;
    f[11] = -start[1] * length.powi(2) / 12.0 - dy * length.powi(2) / 20.0;
    let dz = end[2] - start[2];
    f[4] = -start[2] * length.powi(2) / 12.0 - dz * length.powi(2) / 30.0;
    f[10] = start[2] * length.powi(2) / 12.0 + dz * length.powi(2) / 20.0;
    // Across the member the cubic shape functions carry 3/20 and 7/20 of a triangle, not a sixth and a third.
    for (axis, difference) in [(1, dy), (2, dz)] {
        f[axis] -= difference * length / 60.0;
        f[axis + 6] += difference * length / 60.0;
    }
    // ∫ m·N′ dx with the cubic shape functions: the couple of the end forces balances the whole applied moment.
    let mean = (moment_start + moment_end) * 0.5;
    let variation = (moment_end - moment_start) * (length / 12.0);
    f[1] -= mean.z;
    f[7] += mean.z;
    f[5] -= variation.z;
    f[11] += variation.z;
    f[2] += mean.y;
    f[8] -= mean.y;
    f[4] -= variation.y;
    f[10] += variation.y;
    // The shear a deep member slides with evens out the ends.
    for (axis, difference, couple, [near, near_turn, far, far_turn], sign) in [(0, dy, mean.z, [1, 5, 7, 11], 1.0), (1, dz, -mean.y, [2, 4, 8, 10], -1.0)] {
        let force = sliding[axis] * (difference * length / 60.0 + couple);
        let moment = sliding[axis] * (difference * length.powi(2) / 120.0 + couple * length / 2.0);
        f[near] += force;
        f[far] -= force;
        f[near_turn] += sign * moment;
        f[far_turn] += sign * moment;
    }
    f[3] = length * (moment_start.x / 3.0 + moment_end.x / 6.0);
    f[9] = length * (moment_start.x / 6.0 + moment_end.x / 3.0);
    f
}

fn consistent_piecewise_force_correction(length: f64, sliding: [f64; 2], rotation: [[f64; 3]; 3], load: &crate::MemberLoad) -> [f64; ELEMENT_DOFS] {
    let linear = consistent_linear_load(
        length,
        sliding,
        rotation,
        load.global_force_per_length,
        load.global_force_per_length_end.unwrap_or(load.global_force_per_length),
        load.local_force_per_length,
        load.local_force_per_length_end.unwrap_or(load.local_force_per_length),
        V3::ZERO,
        V3::ZERO,
    );
    let mut exact = [0.0; ELEMENT_DOFS];
    let mut fractions = vec![0.0, 1.0];
    fractions.extend(load.global_force_per_length_points.iter().map(|point| point.fraction));
    fractions.extend(load.local_force_per_length_points.iter().map(|point| point.fraction));
    fractions.sort_by(|a, b| a.total_cmp(b));
    fractions.dedup();
    let gauss = [(-0.6_f64.sqrt(), 5.0 / 18.0), (0.0, 8.0 / 18.0), (0.6_f64.sqrt(), 5.0 / 18.0)];
    for interval in fractions.windows(2) {
        let [start, end] = interval else { continue };
        let width = end - start;
        for (offset, weight) in gauss {
            let fraction = (start + end) * 0.5 + offset * width * 0.5;
            let force = local_vector(rotation, load.global_force_at(fraction)) + load.local_force_at(fraction);
            add_consistent_force(&mut exact, length, sliding, fraction, force, length * width * weight);
        }
    }
    for (value, linear) in exact.iter_mut().zip(linear) {
        *value -= linear;
    }
    exact
}

fn add_consistent_force(target: &mut [f64; ELEMENT_DOFS], length: f64, sliding: [f64; 2], fraction: f64, force: V3, weight: f64) {
    let [across_y, across_z] = sliding.map(|share| bending_shapes(length, fraction, share).place);
    target[0] += weight * force.x * (1.0 - fraction);
    target[6] += weight * force.x * fraction;
    for (dof, shape) in [1, 5, 7, 11].into_iter().zip(across_y) {
        target[dof] += weight * force.y * shape;
    }
    for ((dof, sign), shape) in [(2, 1.0), (4, -1.0), (8, 1.0), (10, -1.0)].into_iter().zip(across_z) {
        target[dof] += sign * weight * force.z * shape;
    }
}

fn consistent_point_load(length: f64, sliding: [f64; 2], rotation: [[f64; 3]; 3], load: &crate::MemberPointLoad) -> [f64; ELEMENT_DOFS] {
    let force = local_vector(rotation, load.global_force) + load.local_force;
    let moment = local_vector(rotation, load.global_moment) + load.local_moment;
    let xi = load.station / length;
    let [across_y, across_z] = sliding.map(|share| bending_shapes(length, xi, share));
    let mut f = [0.0; ELEMENT_DOFS];
    f[0] = force.x * (1.0 - xi);
    f[6] = force.x * xi;
    f[3] = moment.x * (1.0 - xi);
    f[9] = moment.x * xi;
    for (index, dof) in [1, 5, 7, 11].into_iter().enumerate() {
        f[dof] = force.y * across_y.place[index] + moment.z * across_y.turn[index];
    }
    for (index, (dof, sign)) in [(2, 1.0), (4, -1.0), (8, 1.0), (10, -1.0)].into_iter().enumerate() {
        f[dof] = sign * (force.z * across_z.place[index] - moment.y * across_z.turn[index]);
    }
    f
}

fn local_vector(rotation: [[f64; 3]; 3], global: V3) -> V3 {
    V3::new(
        rotation[0][0] * global.x + rotation[0][1] * global.y + rotation[0][2] * global.z,
        rotation[1][0] * global.x + rotation[1][1] * global.y + rotation[1][2] * global.z,
        rotation[2][0] * global.x + rotation[2][1] * global.y + rotation[2][2] * global.z,
    )
}

pub(crate) fn transform(rotation: [[f64; 3]; 3], global: [f64; ELEMENT_DOFS]) -> [f64; ELEMENT_DOFS] {
    let mut local = [0.0; ELEMENT_DOFS];
    for block in 0..4 {
        for row in 0..3 {
            local[block * 3 + row] = (0..3).map(|col| rotation[row][col] * global[block * 3 + col]).sum();
        }
    }
    local
}

pub(crate) fn transpose_transform(rotation: [[f64; 3]; 3], local: [f64; ELEMENT_DOFS]) -> [f64; ELEMENT_DOFS] {
    let mut global = [0.0; ELEMENT_DOFS];
    for block in 0..4 {
        for row in 0..3 {
            global[block * 3 + row] = (0..3).map(|col| rotation[col][row] * local[block * 3 + col]).sum();
        }
    }
    global
}

pub fn solve_buckling(model: &AnalysisModel, settings: &Settings) -> Result<GlobalBucklingResult, AnalysisError> {
    if !settings.tolerance.is_finite() || settings.tolerance <= 0.0 || settings.max_iterations == 0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    validate(model, settings.load_case)?;
    let shells = shell_elements(model)?;
    let static_results = solve(model, settings)?;
    let mut elements = model.members.iter().enumerate().map(|(i, member)| element_data(model, i, member)).collect::<Result<Vec<_>, _>>()?;
    for (index, element) in elements.iter_mut().enumerate() {
        condense_releases(element, [0.0; ELEMENT_DOFS], &model.members[index])?;
    }
    let dof_count = model.nodes.len() * DOFS;
    let stiffness_rows = elastic_rows(model, &elements, &shells)?;
    let mut geometric_rows = vec![BTreeMap::<usize, f64>::new(); dof_count];
    for (index, element) in elements.iter().enumerate() {
        let forces = static_results.members[index].local_end_forces;
        let axial_compression = 0.5 * (forces[0] - forces[6]);
        let local_geometric = local_geometric_stiffness(element.length, element.sliding, axial_compression, model.members[index].kind);
        let condensed_geometric = condense_geometric_stiffness(element, local_geometric);
        let global_geometric = transform_square(element.rotation, condensed_geometric);
        add_element(&mut geometric_rows, element.nodes, &global_geometric);
    }
    let displacement = static_results.displacements.iter().flatten().copied().collect::<Vec<_>>();
    for (index, data) in shells.iter().enumerate() {
        crate::shell::assemble_geometric(model, index, data, &displacement, settings.load_case, &mut geometric_rows);
    }
    let bindings = constraint_bindings(model)?;
    if bindings.independent.is_empty() {
        return Err(AnalysisError::Unrestrained);
    }
    let stiffness = reduced_stiffness(&stiffness_rows, &bindings);
    let geometric = SparseMatrix::assemble(reduce_rows(&geometric_rows, &bindings));
    let stiffness = regularize_null_geometric_rows(stiffness, &geometric);
    let size = bindings.independent.len();
    let probe = vec![1.0 / (size as f64).sqrt(); size];
    if vector_norm(&geometric.multiply(&probe)) <= 1.0e-20 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let found = crate::eigen::lowest(&stiffness, &geometric, 1, &bindings.independent)?;
    let iterations = found.iterations;
    let Some((multiplier, mode)) = found.pairs.into_iter().next() else { return Err(AnalysisError::NotConverged { iterations }) };
    let residual_vector =
        stiffness.multiply(&mode).iter().zip(geometric.multiply(&mode)).map(|(elastic, geometric)| elastic - multiplier * geometric).collect::<Vec<_>>();
    let relative_residual = vector_norm(&residual_vector) / vector_norm(&stiffness.multiply(&mode)).max(1.0e-20);
    let mut global_mode = vec![0.0; dof_count];
    for (global, value) in global_mode.iter_mut().enumerate() {
        for &(row, coefficient) in &bindings.coefficients[global] {
            *value += mode[row] * coefficient;
        }
    }
    let mode_norm = global_mode.iter().map(|value| value.abs()).fold(0.0_f64, f64::max);
    for value in &mut global_mode {
        *value /= mode_norm;
    }
    let effective_lengths = model
        .members
        .iter()
        .enumerate()
        .map(|(index, member)| {
            let forces = static_results.members[index].local_end_forces;
            let compression = 0.5 * (forces[0] - forces[6]);
            if compression > 0.0 {
                let material = &model.materials[member.material];
                let section = &model.sections[member.section];
                Some((std::f64::consts::PI.powi(2) * material.elastic_modulus * section.iy.min(section.iz) / (multiplier * compression)).sqrt())
            } else {
                None
            }
        })
        .collect();
    let mode = (0..model.nodes.len()).map(|node| std::array::from_fn(|dof| global_mode[node * DOFS + dof])).collect();
    Ok(GlobalBucklingResult { critical_multiplier: multiplier, mode, effective_lengths, relative_residual, iterations })
}

fn regularize_null_geometric_rows(stiffness: SparseMatrix, geometric: &SparseMatrix) -> SparseMatrix {
    let scale = stiffness.values.iter().map(|value| value.abs()).fold(0.0_f64, f64::max) * 1.0e-8;
    let mut rows = vec![BTreeMap::<usize, f64>::new(); stiffness.rows];
    for row in 0..stiffness.rows {
        for entry in stiffness.offsets[row]..stiffness.offsets[row + 1] {
            rows[row].insert(stiffness.columns[entry], stiffness.values[entry]);
        }
        if geometric.offsets[row] == geometric.offsets[row + 1] {
            *rows[row].entry(row).or_insert(0.0) += scale;
        }
    }
    SparseMatrix::assemble(rows)
}

pub(crate) fn local_geometric_stiffness(
    length: f64,
    sliding: [f64; 2],
    compression: f64,
    kind: crate::model::MemberKind,
) -> [[f64; ELEMENT_DOFS]; ELEMENT_DOFS] {
    let mut matrix = [[0.0; ELEMENT_DOFS]; ELEMENT_DOFS];
    if kind == crate::model::MemberKind::Truss {
        for dofs in [[1, 7], [2, 8]] {
            let value = compression / length;
            matrix[dofs[0]][dofs[0]] = value;
            matrix[dofs[0]][dofs[1]] = -value;
            matrix[dofs[1]][dofs[0]] = -value;
            matrix[dofs[1]][dofs[1]] = value;
        }
    } else {
        add_geometric_bending(&mut matrix, [1, 5, 7, 11], compression, length, 1.0, sliding[0]);
        add_geometric_bending(&mut matrix, [2, 4, 8, 10], compression, length, -1.0, sliding[1]);
    }
    matrix
}

fn add_geometric_bending(matrix: &mut [[f64; ELEMENT_DOFS]; ELEMENT_DOFS], dofs: [usize; 4], compression: f64, length: f64, sign: f64, sliding: f64) {
    // ∫ w′·w′ dx with the whole slope, that of shear included (Engesser).
    let bending = (1.0 - sliding).powi(2);
    let (ends, mixed) = (30.0 + 6.0 * bending, 3.0 * bending);
    let (near, far) = (2.5 + 1.5 * bending, 2.5 - 1.5 * bending);
    let coefficients = [
        [ends, sign * mixed * length, -ends, sign * mixed * length],
        [sign * mixed * length, near * length.powi(2), -sign * mixed * length, -far * length.powi(2)],
        [-ends, -sign * mixed * length, ends, -sign * mixed * length],
        [sign * mixed * length, -far * length.powi(2), -sign * mixed * length, near * length.powi(2)],
    ];
    for i in 0..4 {
        for j in 0..4 {
            matrix[dofs[i]][dofs[j]] = compression / (30.0 * length) * coefficients[i][j];
        }
    }
}

/// Geometric stiffness or mass of an element, brought to its joints with the shape the released ends give it.
pub(crate) fn condense_geometric_stiffness(element: &ElementData, matrix: [[f64; ELEMENT_DOFS]; ELEMENT_DOFS]) -> [[f64; ELEMENT_DOFS]; ELEMENT_DOFS] {
    element.release.as_ref().map_or(matrix, |release| congruent(&release.follows, &matrix))
}

/// Tᵀ·M·T.
fn congruent(shape: &[[f64; ELEMENT_DOFS]; ELEMENT_DOFS], matrix: &[[f64; ELEMENT_DOFS]; ELEMENT_DOFS]) -> [[f64; ELEMENT_DOFS]; ELEMENT_DOFS] {
    let half: [[f64; ELEMENT_DOFS]; ELEMENT_DOFS] =
        std::array::from_fn(|row| std::array::from_fn(|column| (0..ELEMENT_DOFS).map(|k| matrix[row][k] * shape[k][column]).sum()));
    std::array::from_fn(|row| std::array::from_fn(|column| (0..ELEMENT_DOFS).map(|k| shape[k][row] * half[k][column]).sum()))
}

/// The independent rotations that displace no node through a rigid link.
fn turning_rows(bindings: &ConstraintBindings) -> Vec<usize> {
    let mut turning = bindings.independent.iter().map(|dof| dof % DOFS >= 3).collect::<Vec<_>>();
    for (row, _) in bindings.coefficients.iter().enumerate().filter(|(global, _)| global % DOFS < 3).flat_map(|(_, terms)| terms) {
        turning[*row] = false;
    }
    (0..turning.len()).filter(|row| turning[*row]).collect()
}

/// Holds the joint rotations that no element resists, so that the matrix stays regular; returns the rows
/// held and their stiffness. Nothing else changes, as these rotations carry no force.
fn hold_idle_rotations(rows: &mut [BTreeMap<usize, f64>], independent: &[usize]) -> Vec<(usize, f64)> {
    let largest = rows.iter().enumerate().filter_map(|(row, values)| values.get(&row)).fold(0.0_f64, |largest, value| largest.max(*value));
    let mut held = Vec::new();
    let mut first = 0;
    while first < independent.len() {
        let node = independent[first] / DOFS;
        let last = (first..independent.len()).find(|row| independent[*row] / DOFS != node).unwrap_or(independent.len());
        let mut left = (first..last).filter(|row| independent[*row] % DOFS >= 3).collect::<Vec<_>>();
        first = last;
        let mut block = [[0.0; DOFS]; DOFS];
        for &row in &left {
            for &column in &left {
                block[independent[row] % DOFS][independent[column] % DOFS] = rows[row].get(&column).copied().unwrap_or(0.0);
            }
        }
        let own = left.iter().map(|row| block[independent[*row] % DOFS][independent[*row] % DOFS]).fold(0.0_f64, f64::max);
        while let Some(place) = (0..left.len()).max_by(|a, b| {
            let diagonal = |place: usize| block[independent[left[place]] % DOFS][independent[left[place]] % DOFS];
            diagonal(*a).total_cmp(&diagonal(*b))
        }) {
            let pivot = independent[left[place]] % DOFS;
            if block[pivot][pivot] <= 1.0e-9 * own {
                let stiffness = if own > 0.0 { own } else { largest };
                held.extend(left.drain(..).map(|row| (row, stiffness)));
                break;
            }
            left.remove(place);
            let row_of_pivot = block[pivot];
            for (row, values) in block.iter_mut().enumerate().filter(|(row, _)| *row != pivot) {
                let factor = row_of_pivot[row] / row_of_pivot[pivot];
                values.iter_mut().zip(row_of_pivot).for_each(|(value, pivot_value)| *value -= factor * pivot_value);
            }
        }
    }
    for &(row, stiffness) in &held {
        *rows[row].entry(row).or_insert(0.0) += stiffness;
    }
    held
}

fn transform_square(rotation: [[f64; 3]; 3], local: [[f64; ELEMENT_DOFS]; ELEMENT_DOFS]) -> [[f64; ELEMENT_DOFS]; ELEMENT_DOFS] {
    let mut global = [[0.0; ELEMENT_DOFS]; ELEMENT_DOFS];
    for end_row in 0..4 {
        for end_column in 0..4 {
            for i in 0..3 {
                for j in 0..3 {
                    global[end_row * 3 + i][end_column * 3 + j] = (0..3)
                        .flat_map(|r| (0..3).map(move |c| (r, c)))
                        .map(|(r, c)| rotation[r][i] * local[end_row * 3 + r][end_column * 3 + c] * rotation[c][j])
                        .sum();
                }
            }
        }
    }
    global
}

fn reduce_rows(rows: &[BTreeMap<usize, f64>], bindings: &ConstraintBindings) -> Vec<BTreeMap<usize, f64>> {
    let mut reduced = vec![BTreeMap::<usize, f64>::new(); bindings.independent.len()];
    for (global_row, row) in rows.iter().enumerate() {
        for (&global_column, &value) in row {
            for &(reduced_row, ca) in &bindings.coefficients[global_row] {
                for &(reduced_column, cb) in &bindings.coefficients[global_column] {
                    *reduced[reduced_row].entry(reduced_column).or_insert(0.0) += value * ca * cb;
                }
            }
        }
    }
    reduced
}

fn reduced_stiffness(rows: &[BTreeMap<usize, f64>], bindings: &ConstraintBindings) -> SparseMatrix {
    let mut reduced = reduce_rows(rows, bindings);
    hold_idle_rotations(&mut reduced, &bindings.independent);
    SparseMatrix::assemble(reduced)
}

fn vector_dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

fn vector_norm(vector: &[f64]) -> f64 {
    vector_dot(vector, vector).sqrt()
}

pub fn solve_modal(model: &AnalysisModel, mode_count: usize, settings: &Settings) -> Result<ModalResult, AnalysisError> {
    if mode_count == 0 || !settings.tolerance.is_finite() || settings.tolerance <= 0.0 || settings.max_iterations == 0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    validate(model, settings.load_case)?;
    let mut elements = model.members.iter().enumerate().map(|(i, member)| element_data(model, i, member)).collect::<Result<Vec<_>, _>>()?;
    for (index, element) in elements.iter_mut().enumerate() {
        condense_releases(element, [0.0; ELEMENT_DOFS], &model.members[index])?;
    }
    let shells = shell_elements(model)?;
    let dof_count = model.nodes.len() * DOFS;
    let stiffness_rows = elastic_rows(model, &elements, &shells)?;
    let mut mass_rows = vec![BTreeMap::<usize, f64>::new(); dof_count];
    for (index, element) in elements.iter().enumerate() {
        let member = &model.members[index];
        let material = &model.materials[member.material];
        let section = &model.sections[member.section];
        let local_mass = local_consistent_mass(element.length, element.sliding, material.density, section.area, section.iy + section.iz, member.kind);
        let condensed_mass = condense_geometric_stiffness(element, local_mass);
        let global_mass = transform_square(element.rotation, condensed_mass);
        add_element(&mut mass_rows, element.nodes, &global_mass);
    }
    for data in &shells {
        crate::shell::mass(data, &mut mass_rows, model.materials[data.material].density);
    }
    for (index, node) in model.nodes.iter().enumerate() {
        for (dof, mass) in node.mass.iter().enumerate() {
            if *mass > 0.0 {
                *mass_rows[index * DOFS + dof].entry(index * DOFS + dof).or_insert(0.0) += mass;
            }
        }
    }
    let bindings = constraint_bindings(model)?;
    if bindings.independent.is_empty() || mode_count > bindings.independent.len() {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let total_mass = std::array::from_fn::<_, 3, _>(|axis| {
        mass_rows.iter().skip(axis).step_by(DOFS).flatten().filter(|(column, _)| *column % DOFS == axis).map(|(_, mass)| mass).sum::<f64>()
    });
    let stiffness = reduced_stiffness(&stiffness_rows, &bindings);
    let mass = SparseMatrix::assemble(reduce_rows(&mass_rows, &bindings));
    let turning = turning_rows(&bindings);
    let mut modes = Vec::with_capacity(mode_count);
    for (eigenvalue, mode) in crate::eigen::lowest_with_bodies(&stiffness, &mass, mode_count, &bindings.independent, &turning)?.pairs {
        let residual = stiffness.multiply(&mode).iter().zip(mass.multiply(&mode)).map(|(elastic, inertia)| elastic - eigenvalue * inertia).collect::<Vec<_>>();
        let relative_residual = vector_norm(&residual) / vector_norm(&stiffness.multiply(&mode)).max(1.0e-20);
        let angular_frequency = eigenvalue.sqrt();
        let frequency = angular_frequency / (2.0 * std::f64::consts::PI);
        let mut global_mode = vec![0.0; dof_count];
        for (global, value) in global_mode.iter_mut().enumerate() {
            for &(row, coefficient) in &bindings.coefficients[global] {
                *value += mode[row] * coefficient;
            }
        }
        let participation_factor = std::array::from_fn::<_, 3, _>(|axis| {
            if total_mass[axis] <= 0.0 {
                0.0
            } else {
                let direction = bindings.independent.iter().map(|global| if global % DOFS == axis { 1.0 } else { 0.0 }).collect::<Vec<_>>();
                vector_dot(&mode, &mass.multiply(&direction))
            }
        });
        let participation = std::array::from_fn::<_, 3, _>(|axis| {
            if total_mass[axis] <= 0.0 { 0.0 } else { participation_factor[axis] * participation_factor[axis] / total_mass[axis] }
        });
        let shape = (0..model.nodes.len()).map(|node| std::array::from_fn(|dof| global_mode[node * DOFS + dof])).collect();
        modes.push(ModalMode { angular_frequency, frequency, period: 1.0 / frequency, shape, participation_factor, participation, relative_residual });
    }
    Ok(ModalResult { modes })
}

fn local_consistent_mass(
    length: f64,
    sliding: [f64; 2],
    density: f64,
    area: f64,
    polar_inertia: f64,
    kind: crate::model::MemberKind,
) -> [[f64; ELEMENT_DOFS]; ELEMENT_DOFS] {
    let mut matrix = [[0.0; ELEMENT_DOFS]; ELEMENT_DOFS];
    let translational = density * area * length / 6.0;
    // A member in bending has its transverse mass from the shape of its deflection, below.
    let straight: &[[usize; 2]] = if kind == crate::model::MemberKind::Truss { &[[0, 6], [1, 7], [2, 8]] } else { &[[0, 6]] };
    for dofs in straight {
        matrix[dofs[0]][dofs[0]] = 2.0 * translational;
        matrix[dofs[0]][dofs[1]] = translational;
        matrix[dofs[1]][dofs[0]] = translational;
        matrix[dofs[1]][dofs[1]] = 2.0 * translational;
    }
    if kind != crate::model::MemberKind::Truss {
        let rotational = density * polar_inertia * length / 6.0;
        matrix[3][3] = 2.0 * rotational;
        matrix[3][9] = rotational;
        matrix[9][3] = rotational;
        matrix[9][9] = 2.0 * rotational;
        add_consistent_bending_mass(&mut matrix, [1, 5, 7, 11], density * area * length, length, 1.0, sliding[0]);
        add_consistent_bending_mass(&mut matrix, [2, 4, 8, 10], density * area * length, length, -1.0, sliding[1]);
    }
    matrix
}

fn add_consistent_bending_mass(matrix: &mut [[f64; ELEMENT_DOFS]; ELEMENT_DOFS], dofs: [usize; 4], mass: f64, length: f64, sign: f64, sliding: f64) {
    // ∫ N·N dx, bending alone, mixed and shear alone.
    let bending = 1.0 - sliding;
    let mix = |alone: f64, mixed: f64, slid: f64| alone * bending * bending + mixed * bending * sliding + slid * sliding * sliding;
    let (own, other) = (mix(156.0, 294.0, 140.0), mix(54.0, 126.0, 70.0));
    let (near, far) = (mix(22.0, 38.5, 17.5), mix(13.0, 31.5, 17.5));
    let (turn, across) = (mix(4.0, 7.0, 3.5), mix(3.0, 7.0, 3.5));
    let coefficients = [
        [own, sign * near * length, other, -sign * far * length],
        [sign * near * length, turn * length.powi(2), sign * far * length, -across * length.powi(2)],
        [other, sign * far * length, own, -sign * near * length],
        [-sign * far * length, -across * length.powi(2), -sign * near * length, turn * length.powi(2)],
    ];
    for i in 0..4 {
        for j in 0..4 {
            matrix[dofs[i]][dofs[j]] += mass / 420.0 * coefficients[i][j];
        }
    }
}
