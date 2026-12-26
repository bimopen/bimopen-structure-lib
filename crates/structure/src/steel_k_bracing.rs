// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Diagonals that push a column between its ends.

use crate::steel_bracing::on_plan;
use crate::{AnalysisModel, MemberKind, RigidLinkKind, V3};
use std::collections::BTreeSet;

/// The diagonals, among `braces`, that stop with another on a column where no floor holds it in their plane.
pub(crate) fn k_diagonals(model: &AnalysisModel, braces: &[usize]) -> BTreeSet<usize> {
    let nodes: BTreeSet<usize> = braces.iter().flat_map(|brace| [model.members[*brace].start, model.members[*brace].end]).collect();
    nodes.into_iter().filter(|node| inside_a_column(model, *node) && !on_a_floor(model, *node)).flat_map(|node| pushing(model, braces, node)).collect()
}

/// The way of a member from one of its nodes.
fn away(model: &AnalysisModel, member: usize, node: usize) -> Option<V3> {
    let member = &model.members[member];
    let other = if member.start == node { member.end } else { (member.end == node).then_some(member.start)? };
    Some((model.nodes[other].position - model.nodes[node].position).normalized())
}

/// Whether a column comes to the node from below and goes on above it.
fn inside_a_column(model: &AnalysisModel, node: usize) -> bool {
    let columns = (0..model.members.len()).filter(|member| model.members[*member].kind == MemberKind::Column);
    let ways: Vec<V3> = columns.filter_map(|column| away(model, column, node)).collect();
    ways.iter().any(|way| ways.iter().any(|other| way.dot(*other) < -0.99))
}

/// Whether the diaphragm or the plates of a floor hold the node.
fn on_a_floor(model: &AnalysisModel, node: usize) -> bool {
    let height = |other: &usize| model.nodes[*other].position.z;
    let tied = model.rigid_links.iter().any(|link| link.kind == RigidLinkKind::Diaphragm && [link.master, link.slave].contains(&node));
    let plate = |shell: &crate::Shell| shell.nodes.contains(&node) && shell.nodes.iter().all(|other| (height(other) - height(&node)).abs() < 1.0e-3);
    tied || model.shells.iter().any(plate)
}

/// The diagonals that stop at the node with another of their vertical plane, neither a beam of that plane nor a support holding it.
fn pushing(model: &AnalysisModel, braces: &[usize], node: usize) -> Vec<usize> {
    let here: Vec<(usize, V3)> = braces.iter().filter_map(|brace| Some((*brace, away(model, *brace, node)?))).collect();
    let stops = |way: V3| here.iter().all(|(_, other)| way.dot(*other) > -0.999);
    let along = |one: usize, other: usize| on_plan(model, one).zip(on_plan(model, other)).is_some_and(|(one, other)| one.dot(other).abs() > 0.999);
    let beams: Vec<usize> =
        (0..model.members.len()).filter(|member| model.members[*member].kind == MemberKind::Beam && away(model, *member, node).is_some()).collect();
    let alone: Vec<usize> = here.iter().filter(|(_, way)| stops(*way)).map(|(brace, _)| *brace).collect();
    let support = &model.nodes[node].support;
    let held = |brace: usize| on_plan(model, brace).is_some_and(|way| if way.x.abs() >= way.y.abs() { support.ux } else { support.uy });
    let borne = |brace: usize| held(brace) || beams.iter().any(|beam| along(brace, *beam));
    let pushes = |brace: &usize| !borne(*brace) && alone.iter().any(|other| other != brace && along(*brace, *other));
    alone.iter().copied().filter(pushes).collect()
}
