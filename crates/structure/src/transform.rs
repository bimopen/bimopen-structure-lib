// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Rigid geometry transformations for model entities and their associated vector data.

use crate::i18n::{tr, trf};
use crate::{AnalysisModel, CustomSectionData, Member, PlasticHingeData, ProfileData, ProfileKind, ProjectData, Section, Shell, V3};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GeometryTransform {
    pub linear: [[f64; 3]; 3],
    pub translation: V3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuplicateSummary {
    pub nodes: usize,
    pub members: usize,
    pub shells: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformScope {
    All,
    Level(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformError {
    NonFinite,
    DegenerateAxis,
    EmptySelection,
    UnsupportedShellReinforcement,
    /// A support, spring, mass, link or plastic hinge of one direction would leave the global axes.
    DirectionOffAxes,
    IncompatibleModel,
}

impl TransformError {
    pub fn message(self) -> String {
        match self {
            Self::NonFinite => tr("Parametri di trasformazione non finiti").to_string(),
            Self::DegenerateAxis => tr("L'asse di rotazione deve avere lunghezza non nulla").to_string(),
            Self::EmptySelection => tr("Nessun nodo nel campo di applicazione").to_string(),
            Self::UnsupportedShellReinforcement => tr("La rotazione non conserva le zone di armatura piane dei gusci").to_string(),
            Self::DirectionOffAxes => tr("La rotazione porta vincoli, molle, masse, collegamenti o cerniere plastiche fuori dagli assi globali").to_string(),
            Self::IncompatibleModel => tr("Il contenuto copiato non è compatibile con il modello corrente").to_string(),
        }
    }
}

impl GeometryTransform {
    pub fn translation(delta: V3) -> Self {
        Self { linear: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], translation: delta }
    }

    pub fn mirror_vertical(first: V3, second: V3) -> Result<Self, TransformError> {
        if !vector_finite(first) || !vector_finite(second) {
            return Err(TransformError::NonFinite);
        }
        let direction = second - first;
        let normal = V3::new(-direction.y, direction.x, 0.0);
        if normal.len() <= 1.0e-12 {
            return Err(TransformError::DegenerateAxis);
        }
        let normal = normal.normalized();
        let (x, y) = (normal.x, normal.y);
        let linear = [[1.0 - 2.0 * x * x, -2.0 * x * y, 0.0], [-2.0 * x * y, 1.0 - 2.0 * y * y, 0.0], [0.0, 0.0, 1.0]];
        Ok(Self { linear, translation: first - apply_linear(linear, first) })
    }

    pub fn rotation(origin: V3, axis: V3, angle_radians: f64) -> Result<Self, TransformError> {
        if !vector_finite(origin) || !vector_finite(axis) || !angle_radians.is_finite() {
            return Err(TransformError::NonFinite);
        }
        if axis.len() <= 1.0e-12 {
            return Err(TransformError::DegenerateAxis);
        }
        let axis = axis.normalized();
        let (x, y, z) = (axis.x, axis.y, axis.z);
        let (sine, cosine) = angle_radians.sin_cos();
        let remainder = 1.0 - cosine;
        let linear = [
            [cosine + x * x * remainder, x * y * remainder - z * sine, x * z * remainder + y * sine],
            [y * x * remainder + z * sine, cosine + y * y * remainder, y * z * remainder - x * sine],
            [z * x * remainder - y * sine, z * y * remainder + x * sine, cosine + z * z * remainder],
        ];
        let rotated_origin = apply_linear(linear, origin);
        Ok(Self { linear, translation: origin - rotated_origin })
    }

    pub fn then_translate(self, delta: V3) -> Self {
        Self { translation: self.translation + delta, ..self }
    }

    pub fn point(self, point: V3) -> V3 {
        apply_linear(self.linear, point) + self.translation
    }

    pub fn vector(self, vector: V3) -> V3 {
        apply_linear(self.linear, vector)
    }

    /// Moments and rotations: a mirror turns them over besides reflecting them.
    pub fn axial(self, vector: V3) -> V3 {
        self.vector(vector) * self.hand()
    }

    /// 1 for a turn, −1 for a mirror.
    fn hand(self) -> f64 {
        let [x, y, z] = self.linear.map(|row| V3::new(row[0], row[1], row[2]));
        x.cross(y).dot(z).signum()
    }

    fn is_finite(self) -> bool {
        vector_finite(self.translation) && self.linear.iter().flatten().all(|value| value.is_finite())
    }
}

pub fn transform_model(model: &mut AnalysisModel, scope: TransformScope, transform: GeometryTransform) -> Result<usize, TransformError> {
    if !transform.is_finite() {
        return Err(TransformError::NonFinite);
    }
    let selected = selected_nodes(model, scope);
    if !selected.iter().any(|selected| *selected) {
        return Err(TransformError::EmptySelection);
    }
    validate_shell_reinforcement(model, &selected, transform)?;
    let held = turned_directions(model, &selected, transform)?;
    // From here on nothing fails: a refused transformation leaves the model as it was.
    let hinges;
    (model.nodes, model.shell_supports, model.rigid_links, model.links, hinges) = held;
    let [first, further] = hinges;
    model.project.member_plastic_hinges = first.into_iter().filter_map(|(member, hinges)| Some((member, *hinges.first()?))).collect();
    model.project.member_further_hinges = further;
    let old_positions = model.nodes.iter().map(|node| node.position).collect::<Vec<_>>();
    let old_member_frames = model.members.iter().map(|member| crate::solver::member_axes(model, member)).collect::<Vec<_>>();
    let old_shell_frames = model.shells.iter().map(|shell| shell_frame(model, shell)).collect::<Vec<_>>();
    for (index, node) in model.nodes.iter_mut().enumerate() {
        if selected[index] {
            node.position = transform.point(old_positions[index]);
        }
    }
    let member_affected = model.members.iter().map(|member| selected[member.start] && selected[member.end]).collect::<Vec<_>>();
    let shell_affected = model.shells.iter().map(|shell| shell.nodes.iter().all(|node| selected[*node])).collect::<Vec<_>>();
    for index in (0..model.members.len()).filter(|index| member_affected[*index]) {
        model.members[index].angle = angle_of(model, &model.members[index], transform.vector(old_member_frames[index][2]));
    }
    if transform.hand() < 0.0 {
        turn_shells_over(model, &shell_affected);
        for index in (0..model.members.len()).filter(|index| member_affected[*index]) {
            change_sides(model, index);
        }
    }
    let new_member_frames = model.members.iter().map(|member| crate::solver::member_axes(model, member)).collect::<Vec<_>>();
    let new_shell_frames = model.shells.iter().map(|shell| shell_frame(model, shell)).collect::<Vec<_>>();
    transform_vaults(&mut model.project, &member_affected, transform);
    transform_nodal_data(model, &selected, transform);
    transform_member_data(model, &member_affected, &old_member_frames, &new_member_frames, transform);
    transform_shell_data(model, &shell_affected, &old_shell_frames, &new_shell_frames, transform);
    for floor in model.project.floors.iter_mut().filter(|floor| floor.nodes.iter().all(|node| selected.get(*node) == Some(&true))) {
        let span = transform.vector(V3::new(floor.rotation.cos(), floor.rotation.sin(), 0.0));
        floor.rotation = span.y.atan2(span.x);
    }
    for instance in &mut model.block_instances {
        if instance.nodes.iter().all(|node| selected[*node]) {
            instance.origin = transform.point(instance.origin);
        }
    }
    for plane in model.project.frames.iter_mut().chain(model.project.work_planes.iter_mut()) {
        plane.origin = transform.point(plane.origin);
        plane.normal = transform.vector(plane.normal).normalized();
    }
    Ok(selected.iter().filter(|selected| **selected).count())
}

pub fn append_model(model: &mut AnalysisModel, source: &AnalysisModel, transform: GeometryTransform) -> Result<DuplicateSummary, TransformError> {
    if source.materials.len() > model.materials.len()
        || source.sections.len() > model.sections.len()
        || source.load_cases.len() > model.load_cases.len()
        || source.project.uniaxial_materials.len() > model.project.uniaxial_materials.len()
        || source.project.blocks.len() > model.project.blocks.len()
        || source.project.infill_types.len() > model.project.infill_types.len()
        || source.project.wrapping_types.len() > model.project.wrapping_types.len()
        || source.project.wall_reinforcement_types.len() > model.project.wall_reinforcement_types.len()
    {
        return Err(TransformError::IncompatibleModel);
    }
    let mut source = source.clone();
    let shared_sections = source.sections.len();
    transform_model(&mut source, TransformScope::All, transform)?;
    let made = (shared_sections..source.sections.len())
        .map(|index| {
            let (profile, polygon) = (source.project.profile_data.remove(&index), source.project.custom_sections.remove(&index));
            place_section(model, source.sections[index].clone(), profile, polygon)
        })
        .collect::<Vec<_>>();
    for member in source.members.iter_mut().filter(|member| member.section >= shared_sections) {
        member.section = made[member.section - shared_sections];
    }
    let summary = DuplicateSummary { nodes: source.nodes.len(), members: source.members.len(), shells: source.shells.len() };
    append_vaults(&mut model.project, &mut source.project);
    for node in &mut source.nodes {
        node.name = copy_name(&node.name);
    }
    for member in &mut source.members {
        member.name = copy_name(&member.name);
        member.source_element = None;
    }
    for shell in &mut source.shells {
        shell.name = copy_name(&shell.name);
    }
    for group in &mut source.project.groups {
        group.name = copy_name(&group.name);
    }
    for plane in source.project.frames.iter_mut().chain(&mut source.project.work_planes) {
        plane.name = copy_name(&plane.name);
    }
    crate::elements::append(model, source);
    Ok(summary)
}

pub fn duplicate_model(model: &mut AnalysisModel, transform: GeometryTransform) -> Result<DuplicateSummary, TransformError> {
    let source = model.clone();
    append_model(model, &source, transform)
}

fn copy_name(name: &str) -> String {
    if name.is_empty() { String::new() } else { trf("{name} — copia", &[("name", &name)]).to_string() }
}

fn selected_nodes(model: &AnalysisModel, scope: TransformScope) -> Vec<bool> {
    (0..model.nodes.len())
        .map(|node| match scope {
            TransformScope::All => true,
            TransformScope::Level(level) => model.node_levels.get(&node).copied().unwrap_or(0) == level,
        })
        .collect()
}

fn validate_shell_reinforcement(model: &AnalysisModel, selected: &[bool], transform: GeometryTransform) -> Result<(), TransformError> {
    for (shell, zones) in &model.project.shell_reinforcement {
        if zones.is_empty() || !model.shells.get(*shell).is_some_and(|shell| shell.nodes.iter().all(|node| selected[*node])) {
            continue;
        }
        let planar = transform.linear[2][0].abs() < 1.0e-10
            && transform.linear[2][1].abs() < 1.0e-10
            && transform.linear[0][2].abs() < 1.0e-10
            && transform.linear[1][2].abs() < 1.0e-10;
        let diagonal = transform.linear[0][1].abs() < 1.0e-10 && transform.linear[1][0].abs() < 1.0e-10;
        let swapped = transform.linear[0][0].abs() < 1.0e-10 && transform.linear[1][1].abs() < 1.0e-10;
        if !planar || (!diagonal && !swapped) {
            return Err(TransformError::UnsupportedShellReinforcement);
        }
    }
    Ok(())
}

type Directions = (Vec<crate::Node>, Vec<crate::ShellSupport>, Vec<crate::RigidLink>, Vec<crate::LinkElement>, [BTreeMap<usize, Vec<PlasticHingeData>>; 2]);

/// What is said for each global direction, turned with the model.
fn turned_directions(model: &AnalysisModel, selected: &[bool], transform: GeometryTransform) -> Result<Directions, TransformError> {
    let (mut nodes, mut supports, mut rigid, mut links) = (model.nodes.clone(), model.shell_supports.clone(), model.rigid_links.clone(), model.links.clone());
    let turned = |support: crate::Support| -> Result<crate::Support, TransformError> {
        let mut out = support;
        turn_axes(std::array::from_fn(|dof| support.get(dof)), transform)?.into_iter().enumerate().for_each(|(dof, held)| out.set(dof, held));
        Ok(out)
    };
    for (_, node) in nodes.iter_mut().enumerate().filter(|(index, _)| selected[*index]) {
        node.support = turned(node.support)?;
        node.springs = turn_axes(node.springs, transform)?;
        node.mass = turn_axes(node.mass, transform)?;
    }
    for support in supports.iter_mut().filter(|support| model.shells.get(support.shell).is_some_and(|shell| shell.nodes.iter().all(|node| selected[*node]))) {
        support.support = turned(support.support)?;
    }
    for link in rigid.iter_mut().filter(|link| selected[link.master] && selected[link.slave]) {
        match &mut link.kind {
            crate::RigidLinkKind::Partial(mask) => *mask = turn_axes(*mask, transform)?,
            crate::RigidLinkKind::Diaphragm => drop(turn_axes([true, true, false, false, false, true], transform)?),
            crate::RigidLinkKind::Body => {}
        }
    }
    for link in links.iter_mut().filter(|link| selected[link.start] && selected[link.end]) {
        link.materials = turn_axes(link.materials, transform)?;
    }
    // A hinge keeps its end, and its law is the same in both senses: only the axis of its rotation turns.
    let first = model.project.member_plastic_hinges.iter().map(|(member, hinge)| (*member, vec![*hinge])).collect();
    let mut hinges = [first, model.project.member_further_hinges.clone()];
    let turns = |member: &usize| model.members.get(*member).is_some_and(|member| selected[member.start] && selected[member.end]);
    for hinge in hinges.iter_mut().flatten().filter(|(member, _)| turns(member)).flat_map(|(_, hinges)| hinges) {
        let axes = turn_axes(std::array::from_fn(|dof| dof == hinge.dof), transform)?;
        hinge.dof = axes.iter().position(|axis| *axis).unwrap_or(hinge.dof);
    }
    Ok((nodes, supports, rigid, links, hinges))
}

/// One value for each global direction, after the turn; an error when equal values no longer lie along the axes.
fn turn_axes<T: Copy + PartialEq>(values: [T; 6], transform: GeometryTransform) -> Result<[T; 6], TransformError> {
    let mut out = values;
    for first in [0, 3] {
        for value in &values[first..first + 3] {
            // The directions with this value span a line, a plane or the whole space: the projector on it, turned.
            let along = |row: usize, column: usize| -> f64 {
                (0..3).filter(|axis| values[first + axis] == *value).map(|axis| transform.linear[row][axis] * transform.linear[column][axis]).sum()
            };
            for row in 0..3 {
                if (0..3).any(|column| column != row && along(row, column).abs() > 1.0e-9) {
                    return Err(TransformError::DirectionOffAxes);
                }
                if along(row, row) > 0.5 {
                    out[first + row] = *value;
                }
            }
        }
    }
    Ok(out)
}

fn transform_nodal_data(model: &mut AnalysisModel, selected: &[bool], transform: GeometryTransform) {
    for load in &mut model.node_loads {
        if selected[load.node] {
            load.force = transform.vector(load.force);
            load.moment = transform.axial(load.moment);
        }
    }
    for settlement in &mut model.support_settlements {
        if selected[settlement.node] {
            let translation = transform.vector(V3::new(settlement.displacement[0], settlement.displacement[1], settlement.displacement[2]));
            let rotation = transform.axial(V3::new(settlement.displacement[3], settlement.displacement[4], settlement.displacement[5]));
            settlement.displacement = [translation.x, translation.y, translation.z, rotation.x, rotation.y, rotation.z];
        }
    }
}

/// The members with this type, when it is of a vault, whose curve has its centre in the model.
fn vault_members(project: &ProjectData, kind: usize) -> Vec<usize> {
    let centred = project.wall_reinforcement_types[kind].mesh().and_then(|mesh| mesh.vault).is_some_and(|vault| vault.centre.is_some());
    project.member_wall_reinforcements.iter().filter(|(_, held)| centred && **held == kind).map(|(member, _)| *member).collect()
}

/// A vault moves with the centre of its curve; one of which a part stays leaves its type to that part.
pub(crate) fn transform_vaults(project: &mut ProjectData, affected: &[bool], transform: GeometryTransform) {
    for kind in 0..project.wall_reinforcement_types.len() {
        let (moved, still): (Vec<_>, Vec<_>) = vault_members(project, kind).into_iter().partition(|member| affected.get(*member) == Some(&true));
        if moved.is_empty() {
            continue;
        }
        let mut data = project.wall_reinforcement_types[kind].clone();
        if let Some(vault) = data.vault() {
            vault.centre = vault.centre.map(|centre| transform.point(centre));
        }
        if still.is_empty() {
            project.wall_reinforcement_types[kind] = data;
        } else {
            hold_vault(project, data, moved);
        }
    }
}

fn hold_vault(project: &mut ProjectData, data: crate::WallReinforcementData, members: Vec<usize>) {
    let kind = project.wall_reinforcement_types.len();
    project.wall_reinforcement_types.push(data);
    project.member_wall_reinforcements.extend(members.into_iter().map(|member| (member, kind)));
}

/// The vaults of a copy have types of their own, each with its centre.
fn append_vaults(project: &mut ProjectData, source: &mut ProjectData) {
    for kind in 0..source.wall_reinforcement_types.len() {
        let members = vault_members(source, kind);
        if members.is_empty() {
            continue;
        }
        let held = project.wall_reinforcement_types.len();
        project.wall_reinforcement_types.push(source.wall_reinforcement_types[kind].clone());
        source.member_wall_reinforcements.extend(members.into_iter().map(|member| (member, held)));
    }
}

fn transform_member_data(model: &mut AnalysisModel, affected: &[bool], old_frames: &[[V3; 3]], new_frames: &[[V3; 3]], transform: GeometryTransform) {
    for load in &mut model.member_loads {
        if !affected[load.member] {
            continue;
        }
        let local_moment = |value: V3| transform_local(value, old_frames[load.member], new_frames[load.member], transform) * transform.hand();
        load.global_force_per_length = transform.vector(load.global_force_per_length);
        load.global_force_per_length_end = load.global_force_per_length_end.map(|value| transform.vector(value));
        for point in &mut load.global_force_per_length_points {
            point.force = transform.vector(point.force);
        }
        load.global_moment_per_length = transform.axial(load.global_moment_per_length);
        load.global_moment_per_length_end = load.global_moment_per_length_end.map(|value| transform.axial(value));
        load.local_force_per_length = transform_local(load.local_force_per_length, old_frames[load.member], new_frames[load.member], transform);
        load.local_force_per_length_end =
            load.local_force_per_length_end.map(|value| transform_local(value, old_frames[load.member], new_frames[load.member], transform));
        for point in &mut load.local_force_per_length_points {
            point.force = transform_local(point.force, old_frames[load.member], new_frames[load.member], transform);
        }
        load.local_moment_per_length = local_moment(load.local_moment_per_length);
        load.local_moment_per_length_end = load.local_moment_per_length_end.map(local_moment);
        load.torsion_per_length *= transform.hand();
        load.torsion_per_length_end = load.torsion_per_length_end.map(|value| value * transform.hand());
    }
    for load in &mut model.member_point_loads {
        if !affected[load.member] {
            continue;
        }
        load.global_force = transform.vector(load.global_force);
        load.global_moment = transform.axial(load.global_moment);
        load.local_force = transform_local(load.local_force, old_frames[load.member], new_frames[load.member], transform);
        load.local_moment = transform_local(load.local_moment, old_frames[load.member], new_frames[load.member], transform) * transform.hand();
    }
}

fn transform_shell_data(model: &mut AnalysisModel, affected: &[bool], old_frames: &[[V3; 3]], new_frames: &[[V3; 3]], transform: GeometryTransform) {
    for load in &mut model.surface_loads {
        if affected[load.shell] {
            load.direction = load.direction.map(|value| transform.vector(value));
        }
    }
    for load in &mut model.shell_edge_loads {
        if !affected[load.shell] {
            continue;
        }
        load.global_start = transform.vector(load.global_start);
        load.global_end = transform.vector(load.global_end);
        load.local_start = transform_local(load.local_start, old_frames[load.shell], new_frames[load.shell], transform);
        load.local_end = load.local_end.map(|value| transform_local(value, old_frames[load.shell], new_frames[load.shell], transform));
    }
    for (shell, zones) in &mut model.project.shell_reinforcement {
        if !affected.get(*shell).copied().unwrap_or(false) {
            continue;
        }
        let center_z = model.shells[*shell].nodes.iter().map(|node| model.nodes[*node].position.z).sum::<f64>() / model.shells[*shell].nodes.len() as f64;
        let swapped = transform.linear[0][0].abs() < 1.0e-10 && transform.linear[1][1].abs() < 1.0e-10;
        for zone in zones {
            let center = transform.point(V3::new(zone.center_x, zone.center_y, center_z));
            zone.center_x = center.x;
            zone.center_y = center.y;
            if swapped {
                std::mem::swap(&mut zone.width, &mut zone.height);
                zone.spacing.swap(0, 1);
                if let Some(column) = &mut zone.column {
                    column.sides.swap(0, 1);
                }
            }
        }
    }
}

fn transform_local(vector: V3, old: [V3; 3], new: [V3; 3], transform: GeometryTransform) -> V3 {
    let global = transform.vector(old[0] * vector.x + old[1] * vector.y + old[2] * vector.z);
    V3::new(new[0].dot(global), new[1].dot(global), new[2].dot(global))
}

/// In a mirror the local z of a member keeps its place and its local y points the other way: what is not the same
/// on the two sides changes side.
fn change_sides(model: &mut AnalysisModel, index: usize) {
    model.members[index].section = mirrored_section(model, model.members[index].section);
    if let Some(foundation) = &mut model.members[index].foundation {
        foundation.contact_faces.swap(2, 3);
    }
    let mut bars = model.member_reinforcement(index);
    let mut moved = false;
    for layer in bars.longitudinal.iter_mut().chain(bars.longitudinal_sections.iter_mut().flat_map(|section| &mut section.layers)) {
        moved |= layer.position != 0.0;
        layer.position = -layer.position;
    }
    if moved {
        model.member_reinforcement.insert(index, bars);
    }
    if let Some(jacket) = model.member_verification.get_mut(&index).and_then(|design| design.concrete_jacket.as_mut()) {
        jacket.longitudinal.iter_mut().for_each(|layer| layer.position = -layer.position);
    }
}

/// The section with its sides exchanged: itself when they are equal, or when only its numbers are known.
fn mirrored_section(model: &mut AnalysisModel, index: usize) -> usize {
    let mut profile = model.project.profile_data.get(&index).cloned();
    let polygon = model
        .project
        .custom_sections
        .get(&index)
        .map(|data| CustomSectionData { points: data.points.iter().rev().map(|[y, z]| [-y, *z]).collect(), grid: data.grid });
    match (&polygon, &mut profile) {
        (Some(polygon), _) if !same_sides(&polygon.points) => {}
        (None, Some(profile)) if matches!(profile.kind, ProfileKind::Angle | ProfileKind::Channel) => profile.mirrored = !profile.mirrored,
        _ => return index,
    }
    let section = Section { name: copy_name(&model.sections[index].name), ..model.sections[index].clone() };
    place_section(model, section, profile, polygon)
}

/// Whether an outline is its own image left to right.
fn same_sides(points: &[[f64; 2]]) -> bool {
    let whole = crate::section_shape::Moments::of(points);
    let axis = whole.first[0] / whole.area;
    let near = 1.0e-9 * whole.area.abs().sqrt();
    let count = points.len();
    (0..count).any(|shift| {
        (0..count).all(|index| {
            let (point, image) = (points[index], points[(shift + count - index) % count]);
            (point[0] + image[0] - 2.0 * axis).abs() <= near && (point[1] - image[1]).abs() <= near
        })
    })
}

/// The section of the model with the same numbers and shape, or a new one.
fn place_section(model: &mut AnalysisModel, section: Section, profile: Option<ProfileData>, polygon: Option<CustomSectionData>) -> usize {
    let numbers = |section: &Section| ([section.area, section.iy, section.iz, section.it], section.shear_areas);
    let same = |index: &usize| numbers(&model.sections[*index]) == numbers(&section) && has_shape(&model.project, *index, profile.as_ref(), polygon.as_ref());
    if let Some(index) = (0..model.sections.len()).find(same) {
        return index;
    }
    let index = model.sections.len();
    model.sections.push(section);
    give_shape(&mut model.project, index, profile, polygon);
    index
}

/// Whether a section of the project is drawn with this profile and this polygon.
pub(crate) fn has_shape(project: &ProjectData, section: usize, profile: Option<&ProfileData>, polygon: Option<&CustomSectionData>) -> bool {
    let drawn = |profile: &ProfileData| (profile.kind, profile.dimensions, profile.mirrored);
    project.profile_data.get(&section).map(drawn) == profile.map(drawn) && project.custom_sections.get(&section) == polygon
}

pub(crate) fn give_shape(project: &mut ProjectData, section: usize, profile: Option<ProfileData>, polygon: Option<CustomSectionData>) {
    if let Some(profile) = profile {
        project.profile_data.insert(section, ProfileData { kept: false, ..profile });
    }
    if let Some(polygon) = polygon {
        project.custom_sections.insert(section, polygon);
    }
}

/// The angle that points the local z of a member, already in its place, along the given direction.
fn angle_of(model: &AnalysisModel, member: &Member, upright: V3) -> f64 {
    let [_, y, z] = crate::solver::member_axes(model, &Member { angle: 0.0, ..member.clone() });
    let angle = (-upright.dot(y)).atan2(upright.dot(z));
    if angle.abs() < 1.0e-12 { 0.0 } else { angle }
}

fn shell_frame(model: &AnalysisModel, shell: &Shell) -> [V3; 3] {
    let positions = shell.nodes.iter().map(|node| model.nodes[*node].position).collect::<Vec<_>>();
    crate::shell::axes(&positions).unwrap_or([V3::new(1.0, 0.0, 0.0), V3::new(0.0, 1.0, 0.0), V3::new(0.0, 0.0, 1.0)])
}

/// A mirror reverses the order of the nodes: read backwards from the same first edge, the faces stay where they were.
fn turn_shells_over(model: &mut AnalysisModel, affected: &[bool]) {
    let counts = model.shells.iter().map(|shell| shell.nodes.len()).collect::<Vec<_>>();
    let edge = |shell: usize, edge: usize| if edge < counts[shell] { (counts[shell] - edge) % counts[shell] } else { edge };
    for shell in model.shells.iter_mut().zip(affected).filter(|(shell, affected)| **affected && shell.nodes.len() > 2).map(|(shell, _)| shell) {
        shell.nodes.reverse();
        let count = shell.nodes.len();
        shell.nodes.rotate_left(count - 2);
    }
    for load in model.shell_edge_loads.iter_mut().filter(|load| affected[load.shell]) {
        load.edge = edge(load.shell, load.edge);
        std::mem::swap(&mut load.global_start, &mut load.global_end);
        if let Some(end) = &mut load.local_end {
            std::mem::swap(&mut load.local_start, end);
        }
    }
    for support in model.shell_supports.iter_mut().filter(|support| affected[support.shell]) {
        support.edge = support.edge.map(|value| edge(support.shell, value));
    }
    for (_, reinforcement) in model.project.shell_base_reinforcement.iter_mut().filter(|(shell, _)| affected.get(**shell) == Some(&true)) {
        reinforcement.angle = -reinforcement.angle;
    }
}

fn vector_finite(vector: V3) -> bool {
    vector.x.is_finite() && vector.y.is_finite() && vector.z.is_finite()
}

fn apply_linear(linear: [[f64; 3]; 3], vector: V3) -> V3 {
    V3::new(dot(linear[0], vector), dot(linear[1], vector), dot(linear[2], vector))
}

fn dot(row: [f64; 3], vector: V3) -> f64 {
    row[0] * vector.x + row[1] * vector.y + row[2] * vector.z
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MemberLoad, ShellReinforcementZone};

    #[test]
    fn rotation_moves_geometry_and_preserves_physical_load_directions() {
        let mut model = AnalysisModel::demo();
        model.member_loads.push(MemberLoad {
            case: 0,
            member: 4,
            global_force_per_length: V3::new(10.0, 20.0, 30.0),
            local_force_per_length: V3::new(1000.0, 2000.0, 3000.0),
            ..Default::default()
        });
        model.member_point_loads.push(crate::MemberPointLoad {
            case: 0,
            member: 4,
            station: 1.0,
            global_force: V3::new(10.0, 20.0, 30.0),
            local_moment: V3::new(100.0, 200.0, 300.0),
            ..Default::default()
        });
        let transform = GeometryTransform::rotation(V3::ZERO, V3::new(0.0, 0.0, 1.0), std::f64::consts::FRAC_PI_2).expect("rotation");
        assert_eq!(transform_model(&mut model, TransformScope::All, transform), Ok(8));
        assert_vector(model.nodes[5].position, V3::new(0.0, 5.0, 3.0));
        assert_vector(model.node_loads[0].force, V3::new(0.0, 10_000.0, -50_000.0));
        let load = &model.member_loads[0];
        assert_vector(load.global_force_per_length, V3::new(-20.0, 10.0, 30.0));
        assert_vector(load.local_force_per_length, V3::new(1000.0, 2000.0, 3000.0));
        let point = &model.member_point_loads[0];
        assert_vector(point.global_force, V3::new(-20.0, 10.0, 30.0));
        assert_vector(point.local_moment, V3::new(100.0, 200.0, 300.0));
    }

    #[test]
    fn translation_and_level_scope_only_move_the_requested_nodes() {
        let mut model = AnalysisModel::demo();
        assert_eq!(transform_model(&mut model, TransformScope::Level(1), GeometryTransform::translation(V3::new(1.0, 2.0, 3.0))), Ok(4));
        assert_vector(model.nodes[0].position, V3::ZERO);
        assert_vector(model.nodes[4].position, V3::new(1.0, 2.0, 6.0));
        assert_vector(model.node_loads[0].force, V3::new(10_000.0, 0.0, -50_000.0));
        let before = model.clone();
        assert_eq!(
            transform_model(&mut model, TransformScope::Level(99), GeometryTransform::translation(V3::new(1.0, 0.0, 0.0))),
            Err(TransformError::EmptySelection)
        );
        assert_eq!(model, before);
    }

    #[test]
    fn unsupported_shell_reinforcement_rotation_leaves_model_unchanged() {
        let mut model = AnalysisModel::demo();
        model.shells.push(Shell { name: "Solaio".into(), nodes: vec![4, 5, 6, 7], material: 0, thickness: 0.2, foundation: None });
        model.project.shell_reinforcement.insert(
            0,
            vec![ShellReinforcementZone {
                shell: 0,
                center_x: 2.5,
                center_y: 2.5,
                width: 1.0,
                height: 2.0,
                diameter: 0.01,
                spacing: [0.0, 0.25],
                anchorage: 0.0,
                face: None,
                column: None,
            }],
        );
        let before = model.clone();
        let transform = GeometryTransform::rotation(V3::ZERO, V3::new(1.0, 0.0, 0.0), 0.3).expect("rotation");
        assert_eq!(transform_model(&mut model, TransformScope::All, transform), Err(TransformError::UnsupportedShellReinforcement));
        assert_eq!(model, before);
    }

    #[test]
    fn right_angle_rotation_updates_shell_reinforcement_zones() {
        let mut model = AnalysisModel::demo();
        model.shells.push(Shell { name: "Solaio".into(), nodes: vec![4, 5, 6, 7], material: 0, thickness: 0.2, foundation: None });
        model.project.shell_reinforcement.insert(
            0,
            vec![ShellReinforcementZone {
                shell: 0,
                center_x: 2.0,
                center_y: 1.0,
                width: 1.0,
                height: 2.0,
                diameter: 0.01,
                spacing: [0.10, 0.25],
                anchorage: 0.0,
                face: None,
                column: Some(crate::PunchingColumn { sides: [0.30, 0.50], ..Default::default() }),
            }],
        );
        let transform = GeometryTransform::rotation(V3::ZERO, V3::new(0.0, 0.0, 1.0), std::f64::consts::FRAC_PI_2).expect("rotation");
        assert_eq!(transform_model(&mut model, TransformScope::All, transform), Ok(8));
        let zone = model.project.shell_reinforcement[&0][0];
        assert!((zone.center_x + 1.0).abs() < 1.0e-9 && (zone.center_y - 2.0).abs() < 1.0e-9);
        assert_eq!((zone.width, zone.height, zone.spacing), (2.0, 1.0, [0.25, 0.10]));
        assert_eq!(zone.column.expect("column").sides, [0.50, 0.30]);
    }

    #[test]
    fn mirror_duplicates_every_entity_and_reflects_global_loads() {
        let mut model = AnalysisModel::demo();
        model.member_loads.push(MemberLoad { case: 0, member: 4, torsion_per_length: 50.0, ..Default::default() });
        model.member_point_loads.push(crate::MemberPointLoad { case: 0, member: 4, station: 1.0, ..Default::default() });
        let transform = GeometryTransform::mirror_vertical(V3::ZERO, V3::new(0.0, 1.0, 0.0)).expect("mirror");
        assert_eq!(duplicate_model(&mut model, transform), Ok(DuplicateSummary { nodes: 8, members: 8, shells: 0 }));
        assert_eq!(model.nodes.len(), 16);
        assert_eq!(model.members.len(), 16);
        assert_vector(model.nodes[8 + 5].position, V3::new(-5.0, 0.0, 3.0));
        assert_vector(model.node_loads[1].force, V3::new(-10_000.0, 0.0, -50_000.0));
        assert_eq!(model.member_loads[1].member, 12);
        // The member's axis is mirrored with it and the torque, an axial vector, is turned over.
        assert_eq!(model.member_loads[1].torsion_per_length, -50.0);
        assert_eq!(model.member_point_loads[1].member, 12);
        assert!(model.members[12].name.contains("copia"));
        assert!(model.members[12].source_element.is_none());
    }

    #[test]
    fn paste_remaps_associated_data_and_rejects_incompatible_catalogs() {
        let mut model = AnalysisModel::demo();
        model.member_reinforcement.insert(0, model.member_reinforcement(0));
        let source = model.clone();
        assert_eq!(
            append_model(&mut model, &source, GeometryTransform::translation(V3::new(10.0, 0.0, 0.0))),
            Ok(DuplicateSummary { nodes: 8, members: 8, shells: 0 })
        );
        assert!(model.member_reinforcement.contains_key(&8));
        assert_eq!(model.node_levels.len(), 16);
        assert_eq!(model.node_loads.len(), 2);
        assert_vector(source.nodes[5].position, V3::new(5.0, 0.0, 3.0));
        let mut incompatible = AnalysisModel::demo();
        incompatible.sections.clear();
        let before = incompatible.clone();
        assert_eq!(append_model(&mut incompatible, &source, GeometryTransform::translation(V3::ZERO)), Err(TransformError::IncompatibleModel));
        assert_eq!(incompatible, before);
    }

    fn assert_vector(actual: V3, expected: V3) {
        assert!((actual - expected).len() < 1.0e-8, "actual={actual:?}, expected={expected:?}");
    }
}
