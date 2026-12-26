// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Geometry-driven timber effective lengths with explicit engineering assumptions.

use crate::{AnalysisError, AnalysisModel, EntityKind, MemberKind, V3, check_timber_beam_stability};
use bimopen_structure_norm_api::{NormPlugin, TimberBeamScheme, TimberLoadPattern, TimberLoadPosition};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

mod storey;
pub(crate) use storey::{lengths_asked_for, timber_free_lengths};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimberLengthInferenceOptions {
    pub sway: [bool; 2],
    pub torsional_restraints: bool,
    pub load_position: TimberLoadPosition,
    pub section_depth: f64,
}

impl Default for TimberLengthInferenceOptions {
    fn default() -> Self {
        Self { sway: [false; 2], torsional_restraints: false, load_position: TimberLoadPosition::Centroid, section_depth: 0.0 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimberEffectiveLengthInference {
    pub macro_members: Vec<usize>,
    pub macro_length: f64,
    pub column_lengths: [f64; 2],
    pub beam_effective_length: Option<f64>,
}

struct MacroGeometry {
    members: BTreeSet<usize>,
    nodes: Vec<usize>,
    positions: Vec<f64>,
    length: f64,
    axis: V3,
    /// Where the member can bend: along its local z and y.
    directions: [V3; 2],
}

pub fn dumonteil_effective_length_factor(g_a: f64, g_b: f64, sway: bool) -> Result<f64, AnalysisError> {
    if g_a.is_nan() || g_b.is_nan() || g_a < 0.0 || g_b < 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let factor = if sway {
        match (g_a.is_infinite(), g_b.is_infinite()) {
            (true, true) => f64::INFINITY,
            (true, false) => (4.0 + 1.6 * g_b).sqrt(),
            (false, true) => (4.0 + 1.6 * g_a).sqrt(),
            (false, false) => ((1.6 * g_a * g_b + 4.0 * (g_a + g_b) + 7.5) / (g_a + g_b + 7.5)).sqrt(),
        }
    } else {
        match (g_a.is_infinite(), g_b.is_infinite()) {
            (true, true) => 1.0,
            (true, false) => (1.4 + 3.0 * g_b) / (2.0 + 3.0 * g_b),
            (false, true) => (1.4 + 3.0 * g_a) / (2.0 + 3.0 * g_a),
            (false, false) => (3.0 * g_a * g_b + 1.4 * (g_a + g_b) + 0.64) / (3.0 * g_a * g_b + 2.0 * (g_a + g_b) + 1.28),
        }
    };
    if factor.is_nan() {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    Ok(factor)
}

pub fn infer_timber_effective_lengths(
    model: &AnalysisModel,
    member: usize,
    case: usize,
    axial_compression: f64,
    moment: f64,
    norm: &dyn NormPlugin,
    options: TimberLengthInferenceOptions,
) -> Result<TimberEffectiveLengthInference, AnalysisError> {
    if !axial_compression.is_finite() || axial_compression < 0.0 || !moment.is_finite() {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: member });
    }
    let geometry = macro_geometry(model, member)?;
    let target = &model.members[member];
    let target_position = (position_of(model, &geometry, target.start) + position_of(model, &geometry, target.end)) / 2.0;
    let stabilizing_force = stabilizing_force(model, member, geometry.length, axial_compression, moment, norm)?;
    let mut column_lengths = [geometry.length; 2];
    let mut beam_segments = None;
    for (plane, column_length) in column_lengths.iter_mut().enumerate() {
        let direction = geometry.directions[plane];
        let restraints = restraint_nodes(model, &geometry, direction, stabilizing_force, norm)?;
        let boundaries = boundaries(&geometry, &restraints);
        let segment = segment_at(model, &geometry, &boundaries, target_position).ok_or(AnalysisError::UnsupportedBuckling { member })?;
        let free_start = free_end(model, &geometry, segment.0, &restraints);
        let free_end = free_end(model, &geometry, segment.1, &restraints);
        let length = position_of(model, &geometry, segment.1) - position_of(model, &geometry, segment.0);
        let beta = match (free_start, free_end) {
            (true, true) => return Err(AnalysisError::UnsupportedBuckling { member }),
            (true, false) | (false, true) => 2.0,
            (false, false) => {
                let rotation_axis = geometry.axis.cross(direction).normalized();
                let g_a = node_stiffness_ratio(model, segment.0, plane, rotation_axis);
                let g_b = node_stiffness_ratio(model, segment.1, plane, rotation_axis);
                dumonteil_effective_length_factor(g_a, g_b, options.sway[plane])?
            }
        };
        *column_length = beta * length;
        if plane == 1 {
            beam_segments = Some((restraints, boundaries, segment, length));
        }
    }
    let beam_effective_length = if target.kind == MemberKind::Beam {
        let (_, boundaries, segment, length) = beam_segments.ok_or(AnalysisError::UnsupportedBuckling { member })?;
        let scheme = beam_scheme(model, &geometry, segment)?;
        validate_torsional_restraints(model, &geometry, &boundaries, options.torsional_restraints)?;
        let pattern = infer_load_pattern(model, &geometry, case, scheme)?;
        let ratio = norm.timber_effective_length_ratio(scheme, pattern).map_err(|_| AnalysisError::UnsupportedBuckling { member })?;
        let correction = norm.timber_load_position_correction(scheme, options.load_position).map_err(|_| AnalysisError::UnsupportedBuckling { member })?;
        if !options.section_depth.is_finite() || options.section_depth <= 0.0 {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: target.section });
        }
        let effective = ratio * length + correction * options.section_depth;
        if !effective.is_finite() || effective <= 0.0 {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: member });
        }
        Some(effective)
    } else {
        None
    };
    Ok(TimberEffectiveLengthInference {
        macro_members: geometry.members.iter().copied().collect(),
        macro_length: geometry.length,
        column_lengths,
        beam_effective_length,
    })
}

fn macro_geometry(model: &AnalysisModel, member: usize) -> Result<MacroGeometry, AnalysisError> {
    let Some(target) = model.members.get(member) else {
        return Err(AnalysisError::InvalidReference { entity: EntityKind::Member, index: member });
    };
    let target_vector = model.nodes[target.end].position - model.nodes[target.start].position;
    if !target_vector.len().is_finite() || target_vector.len() <= 0.0 {
        return Err(AnalysisError::ZeroLength { member });
    }
    let [axis, y, z] = crate::solver::member_axes(model, target);
    let mut members = BTreeSet::from([member]);
    let mut nodes = BTreeSet::from([target.start, target.end]);
    loop {
        let mut changed = false;
        for (index, candidate) in model.members.iter().enumerate() {
            if members.contains(&index) || (!nodes.contains(&candidate.start) && !nodes.contains(&candidate.end)) {
                continue;
            }
            let direction = (model.nodes[candidate.end].position - model.nodes[candidate.start].position).normalized();
            let shared_release = [candidate.start, candidate.end].into_iter().filter(|node| nodes.contains(node)).any(|node| {
                let end = if candidate.start == node { 0 } else { 1 };
                candidate.releases[end].into_iter().any(|release| release)
                    || members.iter().any(|index| {
                        let current = &model.members[*index];
                        if current.start != node && current.end != node {
                            return false;
                        }
                        let end = if current.start == node { 0 } else { 1 };
                        current.releases[end].into_iter().any(|release| release)
                    })
            });
            let compatible = candidate.material == target.material
                && candidate.section == target.section
                && candidate.kind == target.kind
                && crate::solver::aligned_sections(model, candidate, target)
                && axis.dot(direction).abs() >= (1.0_f64.to_radians()).cos()
                && !shared_release;
            if compatible {
                members.insert(index);
                nodes.insert(candidate.start);
                nodes.insert(candidate.end);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    for &node in &nodes {
        let degree = members
            .iter()
            .filter(|index| {
                let member = &model.members[**index];
                member.start == node || member.end == node
            })
            .count();
        if degree > 2 {
            return Err(AnalysisError::UnsupportedBuckling { member });
        }
    }
    let endpoints = nodes
        .iter()
        .copied()
        .filter(|node| {
            members
                .iter()
                .filter(|index| {
                    let member = &model.members[**index];
                    member.start == *node || member.end == *node
                })
                .count()
                == 1
        })
        .collect::<Vec<_>>();
    if endpoints.len() != 2 {
        return Err(AnalysisError::UnsupportedBuckling { member });
    }
    let origin = model.nodes[target.start].position;
    let mut positioned = nodes.into_iter().map(|node| ((model.nodes[node].position - origin).dot(axis), node)).collect::<Vec<_>>();
    positioned.sort_by(|a, b| a.0.total_cmp(&b.0));
    let length = positioned.last().map_or(0.0, |last| last.0) - positioned.first().map_or(0.0, |first| first.0);
    if !length.is_finite() || length <= 0.0 {
        return Err(AnalysisError::ZeroLength { member });
    }
    Ok(MacroGeometry {
        members,
        nodes: positioned.iter().map(|entry| entry.1).collect(),
        positions: positioned.iter().map(|entry| entry.0).collect(),
        length,
        axis,
        directions: [z, y],
    })
}

fn stabilizing_force(model: &AnalysisModel, member: usize, length: f64, axial: f64, moment: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    let data = &model.members[member];
    if data.kind != MemberKind::Beam || moment == 0.0 {
        return Ok(axial);
    }
    let section = &model.sections[data.section];
    let material_data =
        model.project.material_data.get(&data.material).ok_or(AnalysisError::InvalidReference { entity: EntityKind::Material, index: data.material })?;
    let depth = section_depth_from_properties(section.area, section.iy)
        .ok_or_else(|| AnalysisError::MissingVerificationData { element: section.name.clone(), data: "altezza della sezione" })?;
    let material = crate::TimberMaterial {
        tension_strength: material_data.timber_tension_strength,
        compression_strength: material_data.timber_compression_strength,
        bending_strength: material_data.timber_bending_strength,
        bending_strength_z: material_data.timber_bending_strength_z,
        shear_strength: material_data.timber_shear_strength,
        elastic_modulus_05: material_data.timber_elastic_modulus_05,
        safety_factor: material_data.timber_safety_factor,
    };
    let check = check_timber_beam_stability(
        &crate::TimberBeamSection { width: 1.0, depth, section_modulus: 1.0 },
        &material,
        model.project.timber_service_class,
        model.project.timber_load_duration,
        length,
        0.0,
        norm,
    )?;
    Ok((1.0 - check.reduction_factor) * moment.abs() / depth)
}

fn section_depth_from_properties(area: f64, inertia: f64) -> Option<f64> {
    let depth = (12.0 * inertia / area).sqrt();
    depth.is_finite().then_some(depth).filter(|depth| *depth > 0.0)
}

fn restraint_nodes(
    model: &AnalysisModel,
    geometry: &MacroGeometry,
    direction: V3,
    stabilizing_force: f64,
    norm: &dyn NormPlugin,
) -> Result<BTreeSet<usize>, AnalysisError> {
    let parameters = norm
        .timber_bracing_parameters()
        .map_err(|_| AnalysisError::MissingVerificationData { element: "Legno".into(), data: "parametri nazionali dei controventi" })?;
    let mut restrained = BTreeSet::new();
    for (index, &node) in geometry.nodes.iter().enumerate() {
        if has_translation_support(model, node, direction) || has_rigid_diaphragm(model, node, direction) {
            restrained.insert(node);
            continue;
        }
        let bay = [
            index.checked_sub(1).map(|previous| geometry.positions[index] - geometry.positions[previous]),
            geometry.positions.get(index + 1).map(|next| next - geometry.positions[index]),
        ]
        .into_iter()
        .flatten()
        .filter(|length| *length > 0.0)
        .fold(f64::INFINITY, f64::min);
        if !bay.is_finite() {
            continue;
        }
        let required = parameters.ks * stabilizing_force / bay;
        let springs = nodal_stiffness(model, node, direction);
        let bracing = bracing_stiffness(model, node, direction, &geometry.members);
        let available = springs + bracing;
        if available > 0.0 && available >= required {
            restrained.insert(node);
        }
    }
    Ok(restrained)
}

fn bracing_stiffness(model: &AnalysisModel, node: usize, direction: V3, excluded: &BTreeSet<usize>) -> f64 {
    let mut visited = BTreeSet::new();
    axial_path_stiffness(model, node, direction, excluded, &mut visited, 0)
}

fn axial_path_stiffness(model: &AnalysisModel, node: usize, direction: V3, excluded: &BTreeSet<usize>, visited: &mut BTreeSet<usize>, depth: usize) -> f64 {
    if depth >= 32 {
        return 0.0;
    }
    if has_translation_support(model, node, direction) || has_rigid_diaphragm(model, node, direction) {
        return f64::INFINITY;
    }
    let mut total = 0.0;
    for (index, member) in model.members.iter().enumerate() {
        if excluded.contains(&index) || visited.contains(&index) || (member.start != node && member.end != node) {
            continue;
        }
        let other = if member.start == node { member.end } else { member.start };
        let axis = (model.nodes[other].position - model.nodes[node].position).normalized();
        let projection = axis.dot(direction);
        let length = (model.nodes[other].position - model.nodes[node].position).len();
        let stiffness = model.materials[member.material].elastic_modulus * model.sections[member.section].area / length * projection * projection;
        if !stiffness.is_finite() || stiffness <= 0.0 {
            continue;
        }
        visited.insert(index);
        let downstream = axial_path_stiffness(model, other, direction, excluded, visited, depth + 1);
        if downstream.is_infinite() {
            total += stiffness;
        } else if downstream > 0.0 {
            total += stiffness * downstream / (stiffness + downstream);
        }
        visited.remove(&index);
    }
    total
}

fn boundaries(geometry: &MacroGeometry, restraints: &BTreeSet<usize>) -> Vec<usize> {
    let mut nodes = restraints.clone();
    if let Some(first) = geometry.nodes.first() {
        nodes.insert(*first);
    }
    if let Some(last) = geometry.nodes.last() {
        nodes.insert(*last);
    }
    // Along the member, whatever the order of the nodes in the model.
    geometry.nodes.iter().copied().filter(|node| nodes.contains(node)).collect()
}

fn segment_at(model: &AnalysisModel, geometry: &MacroGeometry, boundaries: &[usize], position: f64) -> Option<(usize, usize)> {
    boundaries.windows(2).map(|pair| (pair[0], pair[1])).find(|(start, end)| {
        let a = position_of(model, geometry, *start);
        let b = position_of(model, geometry, *end);
        position >= a - 1.0e-9 && position <= b + 1.0e-9
    })
}

fn position_of(_model: &AnalysisModel, geometry: &MacroGeometry, node: usize) -> f64 {
    geometry.nodes.iter().position(|candidate| *candidate == node).map_or(0.0, |index| geometry.positions[index])
}

fn free_end(model: &AnalysisModel, geometry: &MacroGeometry, node: usize, restraints: &BTreeSet<usize>) -> bool {
    let endpoint = geometry.nodes.first() == Some(&node) || geometry.nodes.last() == Some(&node);
    endpoint
        && !restraints.contains(&node)
        && !model.members.iter().enumerate().any(|(index, member)| !geometry.members.contains(&index) && (member.start == node || member.end == node))
        && model.support_at(node).count() == 0
}

fn node_stiffness_ratio(model: &AnalysisModel, node: usize, plane: usize, rotation_axis: V3) -> f64 {
    if has_rotation_support(model, node, rotation_axis) {
        return 0.0;
    }
    let mut columns = 0.0;
    let mut beams = rotational_spring_stiffness(model, node, rotation_axis);
    for member in &model.members {
        if member.start != node && member.end != node {
            continue;
        }
        let length = (model.nodes[member.end].position - model.nodes[member.start].position).len();
        let inertia = if plane == 0 { model.sections[member.section].iy } else { model.sections[member.section].iz };
        let stiffness = model.materials[member.material].elastic_modulus * inertia / length;
        match member.kind {
            MemberKind::Column => columns += stiffness,
            MemberKind::Beam => beams += stiffness,
            _ => {}
        }
    }
    if beams == 0.0 { f64::INFINITY } else { columns / beams }
}

fn beam_scheme(model: &AnalysisModel, geometry: &MacroGeometry, segment: (usize, usize)) -> Result<TimberBeamScheme, AnalysisError> {
    let start_supported = has_any_translation_support(model, segment.0);
    let end_supported = has_any_translation_support(model, segment.1);
    let bending_axis = geometry.directions[0];
    let start_fixed = has_rotation_support(model, segment.0, bending_axis);
    let end_fixed = has_rotation_support(model, segment.1, bending_axis);
    if start_supported && end_supported && !start_fixed && !end_fixed {
        return Ok(TimberBeamScheme::SimplySupported);
    }
    let start_free = !start_supported && !has_external_members(model, geometry, segment.0);
    let end_free = !end_supported && !has_external_members(model, geometry, segment.1);
    if start_free != end_free && ((start_free && end_fixed) || (end_free && start_fixed)) {
        return Ok(TimberBeamScheme::Cantilever);
    }
    Err(AnalysisError::UnsupportedBuckling { member: geometry.members.iter().copied().next().unwrap_or(0) })
}

fn validate_torsional_restraints(model: &AnalysisModel, geometry: &MacroGeometry, boundaries: &[usize], assumed: bool) -> Result<(), AnalysisError> {
    for &node in boundaries {
        let external = has_any_translation_support(model, node);
        let torsional = has_rotation_support(model, node, geometry.axis) || (assumed && external);
        if !torsional {
            let member = geometry.members.iter().copied().next().unwrap_or(0);
            return Err(AnalysisError::UnsupportedBuckling { member });
        }
    }
    Ok(())
}

fn infer_load_pattern(model: &AnalysisModel, geometry: &MacroGeometry, case: usize, scheme: TimberBeamScheme) -> Result<TimberLoadPattern, AnalysisError> {
    let member = geometry.members.iter().copied().next().unwrap_or(0);
    let mut uniform = false;
    for load in model.member_loads.iter().filter(|load| load.case == case && geometry.members.contains(&load.member)) {
        if !load.global_force_per_length_points.is_empty()
            || !load.local_force_per_length_points.is_empty()
            || load.torsion_per_length != 0.0
            || load.torsion_per_length_end.is_some_and(|value| value != 0.0)
            || load.global_moment_per_length != V3::ZERO
            || load.local_moment_per_length != V3::ZERO
            || load.global_moment_per_length_end.is_some_and(|value| value != V3::ZERO)
            || load.local_moment_per_length_end.is_some_and(|value| value != V3::ZERO)
            || !same_optional_vector(load.global_force_per_length, load.global_force_per_length_end)
            || !same_optional_vector(load.local_force_per_length, load.local_force_per_length_end)
        {
            return Err(AnalysisError::UnsupportedBuckling { member });
        }
        uniform |= load.global_force_per_length != V3::ZERO || load.local_force_per_length != V3::ZERO;
    }
    if uniform {
        return Ok(TimberLoadPattern::UniformLoad);
    }
    let points = model.member_point_loads.iter().filter(|load| load.case == case && geometry.members.contains(&load.member)).collect::<Vec<_>>();
    if points.is_empty() {
        return Ok(TimberLoadPattern::ConstantMoment);
    }
    if points.len() != 1 || points[0].global_moment != V3::ZERO || points[0].local_moment != V3::ZERO {
        return Err(AnalysisError::UnsupportedBuckling { member });
    }
    let point = points[0];
    let data = &model.members[point.member];
    let position =
        position_of(model, geometry, data.start) + (position_of(model, geometry, data.end) - position_of(model, geometry, data.start)).signum() * point.station;
    let target = match scheme {
        TimberBeamScheme::SimplySupported => (geometry.positions[0] + geometry.positions[geometry.positions.len() - 1]) / 2.0,
        TimberBeamScheme::Cantilever => {
            let first = geometry.nodes[0];
            let last = geometry.nodes[geometry.nodes.len() - 1];
            if !has_any_translation_support(model, first) {
                geometry.positions[0]
            } else if !has_any_translation_support(model, last) {
                geometry.positions[geometry.positions.len() - 1]
            } else {
                return Err(AnalysisError::UnsupportedBuckling { member });
            }
        }
    };
    if (position - target).abs() > geometry.length * 1.0e-6 {
        return Err(AnalysisError::UnsupportedBuckling { member });
    }
    Ok(match scheme {
        TimberBeamScheme::SimplySupported => TimberLoadPattern::MidspanPointLoad,
        TimberBeamScheme::Cantilever => TimberLoadPattern::FreeEndPointLoad,
    })
}

fn same_optional_vector(start: V3, end: Option<V3>) -> bool {
    end.is_none_or(|end| (end - start).len() <= 1.0e-12)
}

fn has_translation_support(model: &AnalysisModel, node: usize, direction: V3) -> bool {
    let support = model.support_at(node);
    let components = components(direction);
    (0..3).any(|dof| support.get(dof) && components[dof].abs() > 1.0e-8)
}

fn has_any_translation_support(model: &AnalysisModel, node: usize) -> bool {
    let support = model.support_at(node);
    (0..3).any(|dof| support.get(dof))
}

fn has_rotation_support(model: &AnalysisModel, node: usize, axis: V3) -> bool {
    let support = model.support_at(node);
    let components = components(axis);
    (3..6).any(|dof| support.get(dof) && components[dof - 3].abs() > 1.0e-8)
}

fn has_rigid_diaphragm(model: &AnalysisModel, node: usize, direction: V3) -> bool {
    (direction.x.abs() > 1.0e-8 || direction.y.abs() > 1.0e-8)
        && model.node_levels.get(&node).and_then(|level| model.levels.get(*level)).is_some_and(|level| level.rigid_diaphragm)
}

fn has_external_members(model: &AnalysisModel, geometry: &MacroGeometry, node: usize) -> bool {
    model.members.iter().enumerate().any(|(index, member)| !geometry.members.contains(&index) && (member.start == node || member.end == node))
}

fn nodal_stiffness(model: &AnalysisModel, node: usize, direction: V3) -> f64 {
    let components = components(direction);
    (0..3).map(|dof| model.nodes[node].springs[dof] * components[dof] * components[dof]).sum()
}

fn rotational_spring_stiffness(model: &AnalysisModel, node: usize, axis: V3) -> f64 {
    let components = components(axis);
    (0..3).map(|dof| model.nodes[node].springs[dof + 3] * components[dof] * components[dof]).sum()
}

fn components(vector: V3) -> [f64; 3] {
    [vector.x, vector.y, vector.z]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LoadCase, Material, MaterialData, MaterialKind, Member, Node, Section, Support};
    use bimopen_structure_norm_ntc2018::Ntc2018;

    fn close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() <= expected.abs().max(1.0) * 1.0e-9, "actual={actual}, expected={expected}");
    }

    #[test]
    fn dumonteil_matches_reference_vectors_and_limit_cases() {
        close(dumonteil_effective_length_factor(0.5, 1.0, false).expect("braced"), 0.733_564_014);
        close(dumonteil_effective_length_factor(1.5, 2.0, true).expect("sway"), 1.546_256_476);
        close(dumonteil_effective_length_factor(0.0, 0.0, false).expect("fixed"), 0.5);
        close(dumonteil_effective_length_factor(f64::INFINITY, f64::INFINITY, false).expect("hinged"), 1.0);
        assert!(dumonteil_effective_length_factor(f64::INFINITY, f64::INFINITY, true).expect("unstable").is_infinite());
    }

    #[test]
    fn collinear_mesh_is_reconstructed_and_external_restraints_delimit_segments() {
        let mut model = timber_model();
        model.nodes = vec![node(0.0, true), node(1.0, false), node(2.0, false), node(3.0, true)];
        model.members = vec![member(0, 0, 1), member(1, 1, 2), member(2, 2, 3)];
        let inferred =
            infer_timber_effective_lengths(&model, 1, 0, 10_000.0, 0.0, &Ntc2018, TimberLengthInferenceOptions::default()).expect("simply supported column");
        assert_eq!(inferred.macro_members, vec![0, 1, 2]);
        close(inferred.macro_length, 3.0);
        assert_eq!(inferred.column_lengths, [1.5, 1.5]);
    }

    #[test]
    fn segments_follow_the_member_and_not_the_numbers_of_its_nodes() {
        let mut model = timber_model();
        model.nodes = vec![node(3.0, true), node(0.0, true), node(1.0, true)];
        model.members = vec![member(0, 1, 2), member(1, 2, 0)];
        let inferred = infer_timber_effective_lengths(&model, 1, 0, 1_000.0, 0.0, &Ntc2018, TimberLengthInferenceOptions::default()).expect("two spans");
        assert_eq!(inferred.column_lengths, [1.0, 1.0]);
    }

    #[test]
    fn releases_and_section_changes_stop_the_macro_member() {
        let mut model = timber_model();
        model.nodes = vec![node(0.0, true), node(1.0, false), node(2.0, true)];
        model.members = vec![member(0, 0, 1), member(1, 1, 2)];
        model.members[0].releases[1][0] = true;
        let inferred = infer_timber_effective_lengths(&model, 0, 0, 1_000.0, 0.0, &Ntc2018, TimberLengthInferenceOptions::default()).expect("single member");
        assert_eq!(inferred.macro_members, vec![0]);
        close(inferred.macro_length, 1.0);
    }

    #[test]
    fn active_axial_brace_splits_the_effective_length() {
        let mut model = timber_model();
        model.nodes = vec![node(0.0, true), node(1.0, false), node(2.0, true), node(0.0, true)];
        model.nodes[3].position = V3::new(1.0, 1.0, 0.0);
        model.members = vec![member(0, 0, 1), member(1, 1, 2)];
        let mut brace = member(2, 1, 3);
        brace.kind = MemberKind::Brace;
        model.members.push(brace);
        let inferred = infer_timber_effective_lengths(&model, 0, 0, 100.0, 0.0, &Ntc2018, TimberLengthInferenceOptions::default()).expect("braced column");
        close(inferred.column_lengths[0], 0.7);
        close(inferred.column_lengths[1], 0.7);
    }

    #[test]
    fn ec5_and_cnr_beam_coefficients_remain_in_their_normative_plugins() {
        let mut model = timber_model();
        model.nodes = vec![node(0.0, true), node(1.0, true)];
        for node in &mut model.nodes {
            node.support = Support::PINNED;
        }
        model.members = vec![member(0, 0, 1)];
        model.members[0].kind = MemberKind::Beam;
        model.member_loads.push(crate::MemberLoad { case: 0, member: 0, global_force_per_length: V3::new(0.0, 0.0, -1000.0), ..Default::default() });
        let options = TimberLengthInferenceOptions { torsional_restraints: true, section_depth: 0.4, ..Default::default() };
        let inferred = infer_timber_effective_lengths(&model, 0, 0, 0.0, 1000.0, &Ntc2018, options).expect("CNR beam");
        close(inferred.beam_effective_length.expect("beam length"), 0.88);
    }

    #[test]
    fn ambiguous_beam_load_and_missing_torsional_restraints_are_rejected() {
        let mut model = timber_model();
        model.nodes = vec![node(0.0, true), node(1.0, true)];
        for node in &mut model.nodes {
            node.support = Support::PINNED;
        }
        model.members = vec![member(0, 0, 1)];
        model.members[0].kind = MemberKind::Beam;
        model.member_loads.push(crate::MemberLoad {
            case: 0,
            member: 0,
            global_force_per_length: V3::new(0.0, 0.0, -1000.0),
            global_force_per_length_end: Some(V3::new(0.0, 0.0, -2000.0)),
            ..Default::default()
        });
        let options = TimberLengthInferenceOptions { torsional_restraints: true, section_depth: 0.4, ..Default::default() };
        assert_eq!(infer_timber_effective_lengths(&model, 0, 0, 0.0, 1000.0, &Ntc2018, options), Err(AnalysisError::UnsupportedBuckling { member: 0 }));
    }

    #[test]
    fn a_bent_beam_without_the_depth_of_its_section_is_refused() {
        let mut model = timber_model();
        model.nodes = vec![node(0.0, true), node(1.0, true)];
        model.members = vec![member(0, 0, 1)];
        model.members[0].kind = MemberKind::Beam;
        model.member_loads.push(crate::MemberLoad { case: 0, member: 0, global_force_per_length: V3::new(0.0, 0.0, -1000.0), ..Default::default() });
        model.sections[0].iy = 0.0;
        let options = TimberLengthInferenceOptions { torsional_restraints: true, section_depth: 0.4, ..Default::default() };
        let missing = AnalysisError::MissingVerificationData { element: "Legno".into(), data: "altezza della sezione" };
        assert_eq!(infer_timber_effective_lengths(&model, 0, 0, 0.0, 1000.0, &Ntc2018, options), Err(missing));
    }

    fn timber_model() -> AnalysisModel {
        let mut model = AnalysisModel {
            materials: vec![Material { elastic_modulus: 10.0e9, ..Material::default() }],
            sections: vec![Section::rectangular("Legno", 0.2, 0.4)],
            ..Default::default()
        };
        model.project.material_data.insert(
            0,
            MaterialData {
                kind: MaterialKind::Timber,
                timber_tension_strength: 14.0e6,
                timber_compression_strength: 16.0e6,
                timber_bending_strength: 24.0e6,
                timber_bending_strength_z: 24.0e6,
                timber_shear_strength: 4.0e6,
                timber_elastic_modulus_05: 9.4e9,
                timber_safety_factor: 1.5,
                ..Default::default()
            },
        );
        model.load_cases = vec![LoadCase { name: "Test".into(), self_weight_factor: 0.0 }];
        model
    }

    fn node(x: f64, fixed: bool) -> Node {
        Node {
            name: format!("N{x}"),
            position: V3::new(0.0, 0.0, x),
            support: if fixed { Support::FIXED } else { Support::FREE },
            springs: [0.0; 6],
            mass: [0.0; 6],
        }
    }

    fn member(index: usize, start: usize, end: usize) -> Member {
        Member {
            name: format!("M{index}"),
            start,
            end,
            material: 0,
            section: 0,
            kind: MemberKind::Column,
            releases: [[false; 3]; 2],
            foundation: None,
            source_element: None,
            angle: 0.0,
        }
    }
}
