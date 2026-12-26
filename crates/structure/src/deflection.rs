// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Deflection of a beam along its length, from its curvatures.
//!
//! The curvature is integrated twice along the beam, with the slope due to shear where it is given, and the line is measured from the chord between its
//! ends or, for a cantilever, from its fixed end with that end's rotation; the span of a cantilever is asked to the code. A beam cut into several members is followed through its
//! inner nodes, and the worst ratio to the span between the member alone and the whole beam is kept.

use crate::solver::{aligned_sections, bending_stiffness, member_axes, shear_stiffness};
use crate::{AnalysisError, AnalysisModel, MemberForces, UnverifiedReason, V3};
use bimopen_structure_norm_api::NormPlugin;

/// Intervals of a member, each with its ends and middle: exact for the linear curvature between them.
const INTERVALS: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deflection {
    /// Greatest transverse displacement from the reference line, positive when it goes down.
    pub value: f64,
    /// Length the limits refer to: the span, or what the code takes for a cantilever.
    pub span: f64,
    /// Where it is, from the start of the member asked for; None when another member of the beam has it.
    pub station: Option<f64>,
}

/// How a member bends at one place.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Bend {
    /// About the local y and z axes, positive like the moments.
    pub curvature: [f64; 2],
    /// Slope due to shear along the local y and z axes, positive like the shear forces.
    pub shear: [f64; 2],
}

/// Why a deflection has no value.
pub(crate) enum NoLine {
    Error(AnalysisError),
    Unverified(UnverifiedReason),
}

impl NoLine {
    pub(crate) fn reason(self, element: &str) -> UnverifiedReason {
        match self {
            Self::Error(error) => UnverifiedReason::refused(element, &error),
            Self::Unverified(reason) => reason,
        }
    }
}

impl From<AnalysisError> for NoLine {
    fn from(error: AnalysisError) -> Self {
        Self::Error(error)
    }
}

impl From<UnverifiedReason> for NoLine {
    fn from(reason: UnverifiedReason) -> Self {
        Self::Unverified(reason)
    }
}

/// How a member bends under its forces.
pub(crate) type Bends<'a> = dyn FnMut(usize, &[MemberForces]) -> Result<Vec<Bend>, NoLine> + 'a;

/// Elastic bending with a shear stiffness G·A/κ; where it is infinite, with that of the analysis.
pub(crate) fn elastic_bends(model: &AnalysisModel, member: usize, forces: &[MemberForces], given: f64) -> Vec<Bend> {
    let [about_y, about_z] = bending_stiffness(model, member);
    let [along_y, along_z] = if given.is_finite() { [given; 2] } else { shear_stiffness(model, member) };
    let bend = |force: &MemberForces| Bend {
        curvature: [force.moment_y / about_y, force.moment_z / about_z],
        shear: [force.shear_y / along_y, force.shear_z / along_z],
    };
    forces.iter().map(bend).collect()
}

/// The governing deflection of a member or of the beam it belongs to, in ratio to the span.
pub(crate) fn member_deflection(
    model: &AnalysisModel,
    displacements: &[[f64; 6]],
    member: usize,
    forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    bends: &mut Bends,
    norm: &dyn NormPlugin,
) -> Result<Deflection, NoLine> {
    let beam = whole_beam(model, member);
    let whole = line(model, displacements, &beam, member, true, forces_at, bends, norm)?;
    if beam.len() == 1 {
        return Ok(whole);
    }
    // A piece alone bends between its own ends, wherever the rest of the beam takes them.
    let alone = line(model, displacements, &[(member, false)], member, false, forces_at, bends, norm)?;
    Ok(if whole.value.abs() / whole.span > alone.value.abs() / alone.span { whole } else { alone })
}

fn line(
    model: &AnalysisModel,
    displacements: &[[f64; 6]],
    beam: &[(usize, bool)],
    asked: usize,
    may_be_cantilever: bool,
    forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    bends: &mut Bends,
    norm: &dyn NormPlugin,
) -> Result<Deflection, NoLine> {
    let ends = |(member, reversed): (usize, bool)| {
        let data = &model.members[member];
        if reversed { [data.end, data.start] } else { [data.start, data.end] }
    };
    let (Some(first), Some(last)) = (beam.first().map(|piece| ends(*piece)[0]), beam.last().map(|piece| ends(*piece)[1])) else {
        return Err(AnalysisError::ZeroLength { member: asked }.into());
    };
    let [_, y, z] = member_axes(model, &model.members[beam[0].0]);
    let y = if beam[0].1 { y * -1.0 } else { y };
    // Position, transverse displacement and slope along y and z, starting flat.
    let mut points = vec![(0.0_f64, [0.0_f64; 2], [0.0_f64; 2])];
    let mut stations = vec![beam.first().filter(|piece| piece.0 == asked).map(|(_, reversed)| if *reversed { length_of(model, asked) } else { 0.0 })];
    for &(member, reversed) in beam {
        let length = length_of(model, member);
        let samples = (0..=2 * INTERVALS).map(|index| length * index as f64 / (2 * INTERVALS) as f64).collect::<Vec<_>>();
        let forces = samples.iter().map(|station| forces_at(member, *station)).collect::<Result<Vec<_>, _>>()?;
        let mut bent = bends(member, &forces)?;
        if reversed {
            // Seen from the other end the local y axis turns over and z does not.
            bent.reverse();
            bent.iter_mut().for_each(|bend| {
                bend.curvature[1] = -bend.curvature[1];
                bend.shear[1] = -bend.shear[1];
            });
        }
        let step = length / INTERVALS as f64;
        for index in 0..INTERVALS {
            let (position, mut place, mut slope) = points[points.len() - 1];
            for (axis, about) in [(0, 1), (1, 0)] {
                let [start, middle, end] = [0, 1, 2].map(|offset| bent[2 * index + offset].curvature[about]);
                let sliding = [0, 1, 2].map(|offset| bent[2 * index + offset].shear[axis]);
                place[axis] += slope[axis] * step + (start + 2.0 * middle) * step.powi(2) / 6.0 + (sliding[0] + 4.0 * sliding[1] + sliding[2]) * step / 6.0;
                slope[axis] += (start + 4.0 * middle + end) * step / 6.0;
            }
            points.push((position + step, place, slope));
            let walked = step * (index + 1) as f64;
            stations.push((member == asked).then_some(if reversed { length - walked } else { walked }));
        }
    }
    let end = points[points.len() - 1];
    let length = end.0;
    let free = [first, last].map(|node| may_be_cantilever && is_free(model, node));
    let root = match free {
        [false, true] => Some((points[0], first)),
        [true, false] => Some((end, last)),
        _ => None,
    };
    let span = match root {
        Some(_) => norm.cantilever_deflection_span(length).map_err(|refusal| UnverifiedReason::refused(&model.members[asked].name, &refusal.into()))?,
        None => length,
    };
    let mut worst = Deflection { value: 0.0, span, station: None };
    for ((position, place, _), station) in points.iter().zip(stations) {
        let across: [f64; 2] = std::array::from_fn(|axis| match &root {
            Some((origin, node)) => {
                let turn = V3::new(displacements[*node][3], displacements[*node][4], displacements[*node][5]);
                let slope = if axis == 0 { turn.dot(z) } else { -turn.dot(y) };
                place[axis] - origin.1[axis] + (slope - origin.2[axis]) * (position - origin.0)
            }
            None => place[axis] - end.1[axis] * position / length,
        });
        let moved = y * across[0] + z * across[1];
        if moved.len() > worst.value.abs() {
            worst = Deflection { value: if moved.z > 0.0 { -moved.len() } else { moved.len() }, station, ..worst };
        }
    }
    Ok(worst)
}

fn length_of(model: &AnalysisModel, member: usize) -> f64 {
    let data = &model.members[member];
    (model.nodes[data.end].position - model.nodes[data.start].position).len()
}

/// Something else than members holds the end of a member; a floor diaphragm holds a standing one only.
fn held(model: &AnalysisModel, node: usize, member: usize) -> bool {
    let data = &model.members[member];
    let rise = (model.nodes[data.end].position - model.nodes[data.start].position).normalized().z;
    let loose = |link: &crate::RigidLink| link.kind == crate::RigidLinkKind::Diaphragm && rise.abs() < 0.95;
    model.support_at(node).count() > 0
        || model.nodes[node].springs.iter().any(|spring| *spring != 0.0)
        || model.rigid_links.iter().any(|link| (link.master == node || link.slave == node) && !loose(link))
        || model.links.iter().any(|link| link.start == node || link.end == node)
        || model.connections.iter().any(|connection| connection.start == node || connection.end == node)
        || model.shells.iter().any(|shell| shell.nodes.contains(&node))
}

fn members_at(model: &AnalysisModel, node: usize) -> impl Iterator<Item = usize> + '_ {
    model.members.iter().enumerate().filter(move |(_, member)| member.start == node || member.end == node).map(|(index, _)| index)
}

/// Nothing but the end of one member reaches the node.
fn is_free(model: &AnalysisModel, node: usize) -> bool {
    let mut members = members_at(model, node);
    members.next().is_some_and(|member| !held(model, node, member)) && members.next().is_none()
}

/// The members, in order and with their sense, that make one straight beam with the given one: through
/// nodes where nothing else holds it, or where the project says that the pieces are one element.
fn whole_beam(model: &AnalysisModel, member: usize) -> Vec<(usize, bool)> {
    let mut beam = vec![(member, false)];
    for forwards in [true, false] {
        loop {
            let (last, reversed) = if forwards { beam[beam.len() - 1] } else { beam[0] };
            let data = &model.members[last];
            let at_end = forwards != reversed;
            let node = if at_end { data.end } else { data.start };
            if held(model, node, last) || data.releases[usize::from(at_end)].iter().any(|released| *released) {
                break;
            }
            let along = (model.nodes[data.end].position - model.nodes[data.start].position).normalized();
            let others = members_at(model, node).filter(|index| *index != last).collect::<Vec<_>>();
            let next = others.iter().copied().find(|index| {
                let other = &model.members[*index];
                let direction = (model.nodes[other.end].position - model.nodes[other.start].position).normalized();
                let same_element = data.source_element.is_some() && other.source_element == data.source_element;
                let away = if other.start == node { direction } else { direction * -1.0 };
                let onwards = if at_end { along } else { along * -1.0 };
                away.dot(onwards) > 1.0 - 1.0e-6
                    && aligned_sections(model, data, other)
                    && (same_element || others.len() == 1)
                    && !other.releases[usize::from(other.end == node)].iter().any(|released| *released)
                    && beam.iter().all(|(known, _)| known != index)
            });
            let Some(next) = next else { break };
            // Walking forwards a piece is reversed when the node is its end; backwards, when it is its start.
            let turned = if forwards { model.members[next].end == node } else { model.members[next].start == node };
            if forwards { beam.push((next, turned)) } else { beam.insert(0, (next, turned)) }
        }
    }
    beam
}
