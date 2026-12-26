// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Making a model out of members drawn one by one.
//!
//! Beams drawn to a column's face are moved onto its axis, members are cut where another one
//! ends on them, the nodes are given their levels and the floor loads go to the beams under the
//! floors' edges. Lengths are metres.

use std::collections::BTreeSet;

use crate::block::{exclusion_map, renumber};
use crate::cut::Piece;
use crate::element_loads::{ElementLoads, distribute};
use crate::elements::{self, Places};
use crate::geom::{V2, V3};
use crate::model::{AnalysisModel, LevelData, Member, MemberKind, MemberLoad, Support};

/// A node closer than this to a member's axis, away from its ends, splits the member (metres).
const SPLIT_TOLERANCE: f64 = 1.0e-3;
/// A node this close to a level's elevation belongs to the level (metres).
const LEVEL_TOLERANCE: f64 = 1.0e-3;
/// How far beyond a column's section a beam end still rests on it, in plan (metres).
const SNAP_MARGIN: f64 = 0.10;
/// How far above a column's top or below its base a beam end still belongs to it (metres).
const SNAP_HEIGHT: f64 = 0.75;

/// A structural floor or a raft of the building.
#[derive(Clone, Debug, PartialEq)]
pub struct FloorPanel {
    /// The floor's element in the program the model comes from.
    pub element: u64,
    pub outline: Vec<V2>,
    /// The height of its top.
    pub elevation: f64,
    /// The span direction in plan; `None` when the floor has none.
    pub span: Option<V2>,
    /// A raft: a foundation, not a floor that loads the beams.
    pub raft: bool,
}

/// The floor loads carried to the members.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FloorMemberLoads {
    pub member_loads: Vec<MemberLoad>,
    /// The force on edges with no member under them (N).
    pub unsupported: f64,
    /// Loads on elements that are not floors with a span direction: not carried anywhere.
    pub not_distributed: Vec<u64>,
}

/// Moves the ends of beams and braces that rest on a column onto the column's axis.
///
/// A beam drawn to a column's face or corner ends inside the column's section, a little off
/// its axis and up to the beam's depth above its top: the analysis wants one node there. The
/// end goes to the column's end when it is near one, else to the point of the axis at its
/// height (the column is then cut there). Returns the ends moved.
pub fn snap_to_columns(model: &mut AnalysisModel) -> usize {
    let columns: Vec<(usize, usize, f64)> = model
        .members
        .iter()
        .filter(|member| member.kind == MemberKind::Column)
        .map(|member| (member.start, member.end, model.sections[member.section].area.max(0.0).sqrt() * 0.75 + SNAP_MARGIN))
        .collect();
    let mut moved = 0;
    for index in 0..model.members.len() {
        if model.members[index].kind == MemberKind::Column || model.members[index].kind == MemberKind::Foundation {
            continue;
        }
        for end in 0..2 {
            let node = if end == 0 { model.members[index].start } else { model.members[index].end };
            let at = model.nodes[node].position;
            let target = columns.iter().find_map(|(start, finish, reach)| {
                if *start == node || *finish == node {
                    return None;
                }
                let (a, b) = (model.nodes[*start].position, model.nodes[*finish].position);
                let (low, high) = if a.z <= b.z { (a, b) } else { (b, a) };
                // Vertical columns only: an inclined one keeps its own nodes.
                let upright = (high.x - low.x).hypot(high.y - low.y) <= SPLIT_TOLERANCE;
                let near = (at.x - low.x).hypot(at.y - low.y) <= *reach && at.z >= low.z - SNAP_HEIGHT && at.z <= high.z + SNAP_HEIGHT;
                (upright && near).then(|| {
                    let z = at.z.clamp(low.z, high.z);
                    let z = if (z - high.z).abs() <= SNAP_HEIGHT {
                        high.z
                    } else if (z - low.z).abs() <= SNAP_HEIGHT {
                        low.z
                    } else {
                        z
                    };
                    V3::new(low.x, low.y, z)
                })
            });
            let Some(target) = target else { continue };
            // A node already on the axis near that height (another beam's, a level's) wins.
            let target = model
                .nodes
                .iter()
                .map(|other| other.position)
                .filter(|other| (other.x - target.x).hypot(other.y - target.y) <= SPLIT_TOLERANCE && (other.z - at.z).abs() <= SNAP_HEIGHT)
                .min_by(|a, b| (a.z - at.z).abs().total_cmp(&(b.z - at.z).abs()))
                .unwrap_or(target);
            if (target - at).len() <= 1.0e-9 {
                continue;
            }
            let onto = model.nodes.iter().position(|other| (other.position - target).len() <= SPLIT_TOLERANCE).unwrap_or_else(|| {
                model.nodes.push(crate::model::Node {
                    name: format!("N{}", model.nodes.len() + 1),
                    position: target,
                    support: Support::FREE,
                    springs: [0.0; 6],
                    mass: [0.0; 6],
                });
                model.nodes.len() - 1
            });
            if end == 0 {
                model.members[index].start = onto;
            } else {
                model.members[index].end = onto;
            }
            moved += 1;
        }
    }
    if moved > 0 {
        drop_unused_nodes(model);
    }
    moved
}

/// Removes the nodes that no member, shell, link, floor or load uses and renumbers the others.
fn drop_unused_nodes(model: &mut AnalysisModel) {
    let mut used: BTreeSet<usize> = model.members.iter().flat_map(|member| [member.start, member.end]).collect();
    used.extend(model.shells.iter().flat_map(|shell| shell.nodes.iter().copied()));
    used.extend(model.rigid_links.iter().flat_map(|link| [link.master, link.slave]));
    used.extend(model.links.iter().flat_map(|link| [link.start, link.end]));
    used.extend(model.connections.iter().flat_map(|link| [link.start, link.end]));
    used.extend(model.project.floors.iter().flat_map(|floor| floor.nodes.iter().copied().chain([floor.master])));
    used.extend(model.node_loads.iter().map(|load| load.node));
    used.extend(model.support_settlements.iter().map(|settlement| settlement.node));
    used.extend(model.force_joints.iter().map(|joint| joint.node));
    used.extend(model.node_foundations.keys());
    let removed: Vec<usize> = (0..model.nodes.len()).filter(|index| !used.contains(index)).collect();
    let all = |count: usize| (0..count).map(Some).collect::<Vec<_>>();
    let (nodes, members, shells) = (exclusion_map(model.nodes.len(), &removed), all(model.members.len()), all(model.shells.len()));
    renumber(model, nodes, &members, shells);
}

/// Cuts every member at the nodes lying on its axis between its ends, with all that is on it; returns the cuts made.
pub fn split_members(model: &mut AnalysisModel) -> usize {
    let mut members = Vec::with_capacity(model.members.len());
    let mut splits = 0;
    let mut places = Places::as_they_are(model);
    for (index, member) in model.members.iter().enumerate() {
        let a = model.nodes[member.start].position;
        let axis = model.nodes[member.end].position - a;
        let length = axis.len();
        if length <= SPLIT_TOLERANCE {
            places.members[index] = vec![Piece { member: members.len(), start: 0.0, end: length }];
            members.push(member.clone());
            continue;
        }
        let direction = axis * (1.0 / length);
        let mut cuts: Vec<(f64, usize)> = model
            .nodes
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != member.start && *index != member.end)
            .filter_map(|(index, node)| {
                let relative = node.position - a;
                let along = relative.dot(direction);
                let off = (relative - direction * along).len();
                (along > SPLIT_TOLERANCE && along < length - SPLIT_TOLERANCE && off <= SPLIT_TOLERANCE).then_some((along, index))
            })
            .collect();
        cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut chain = vec![(0.0, member.start)];
        chain.extend(cuts);
        chain.push((length, member.end));
        let piece = |(piece, ends): (usize, &[(f64, usize)])| Piece { member: members.len() + piece, start: ends[0].0, end: ends[1].0 };
        places.members[index] = chain.windows(2).enumerate().map(piece).collect();
        let pieces = chain.len() - 1;
        splits += pieces - 1;
        for (piece, ends) in chain.windows(2).enumerate() {
            members.push(Member {
                start: ends[0].1,
                end: ends[1].1,
                releases: [if piece == 0 { member.releases[0] } else { [false; 3] }, if piece + 1 == pieces { member.releases[1] } else { [false; 3] }],
                ..member.clone()
            });
        }
    }
    if splits > 0 {
        elements::carry(model, &mut places);
        model.members = members;
    }
    splits
}

/// Gives the model its levels (name and height), lowest first, and the nodes lying on each.
pub fn set_levels(model: &mut AnalysisModel, mut levels: Vec<(String, f64)>) {
    if levels.is_empty() {
        return;
    }
    levels.sort_by(|a, b| a.1.total_cmp(&b.1));
    model.node_levels = model
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(node, data)| levels.iter().position(|level| (level.1 - data.position.z).abs() <= LEVEL_TOLERANCE).map(|level| (node, level)))
        .collect();
    model.levels = levels.into_iter().map(|(name, height)| LevelData { name, height, rigid_diaphragm: false }).collect();
}

/// Carries the floor loads to the members under the floors' edges, along each floor's span
/// direction.
pub fn floor_member_loads(model: &AnalysisModel, floors: &[FloorPanel], loads: &ElementLoads) -> FloorMemberLoads {
    let mut out = FloorMemberLoads::default();
    for load in &loads.floor_loads {
        let panel = floors.iter().find(|panel| panel.element == load.element && !panel.raft);
        let Some((panel, span)) = panel.and_then(|panel| panel.span.map(|span| (panel, span))) else {
            out.not_distributed.push(load.element);
            continue;
        };
        let distributed = distribute(model, load.case, load.pressure, &panel.outline, panel.elevation, span);
        out.member_loads.extend(distributed.member_loads);
        out.unsupported += distributed.unsupported;
    }
    out
}
