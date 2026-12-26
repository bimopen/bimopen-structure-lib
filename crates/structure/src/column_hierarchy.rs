// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Strong columns and weak beams at a joint, of concrete or of steel, in SI units.

use crate::i18n::trf;
use crate::model::{Member, MemberKind};
use crate::verification::UnverifiedReason;
use crate::{AnalysisError, AnalysisModel, EntityKind, MemberForces, V3};
use bimopen_structure_norm_api::{Answer, Clause, NormPlugin, Refusal};
use serde::{Deserialize, Serialize};

/// Resisting moments of the members that meet at a joint.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColumnHierarchyInput {
    pub column_moments: Vec<f64>,
    pub beam_moments: Vec<f64>,
}

impl ColumnHierarchyInput {
    /// When the columns bend the node in opposite senses the greater capacity stays alone and the smaller joins the beams, if the code wants
    /// it so; more than two are summed by the sense `turning` gives them.
    fn at_node(column_moments: Vec<f64>, turning: &[f64], mut beam_moments: Vec<f64>, norm: &dyn NormPlugin) -> Answer<Self> {
        let of = |sense: f64| column_moments.iter().zip(turning).filter(move |(_, turning)| **turning * sense > 0.0).map(|(moment, _)| *moment);
        let lesser = if of(1.0).sum::<f64>() < of(-1.0).sum::<f64>() { 1.0 } else { -1.0 };
        if of(-lesser).next().is_none() || of(lesser).next().is_none() || !norm.lesser_column_with_beams()? {
            return Ok(Self { column_moments, beam_moments });
        }
        beam_moments.extend(of(lesser));
        let column_moments = column_moments.iter().zip(turning).filter(|(_, turning)| **turning * lesser <= 0.0).map(|(moment, _)| *moment).collect();
        Ok(Self { column_moments, beam_moments })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColumnHierarchyCheck {
    pub column_capacity: f64,
    pub beam_capacity: f64,
    pub required_capacity: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

/// The columns against what the code asks of them beside those beams; `overstrength` is its γRd for the material of the columns.
pub fn check_column_hierarchy(input: &ColumnHierarchyInput, overstrength: f64, norm: &dyn NormPlugin) -> Result<ColumnHierarchyCheck, AnalysisError> {
    let invalid = AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 };
    if input.column_moments.is_empty()
        || input.beam_moments.is_empty()
        || !input.column_moments.iter().chain(&input.beam_moments).all(|moment| moment.is_finite() && *moment >= 0.0)
        || !overstrength.is_finite()
        || overstrength <= 0.0
    {
        return Err(invalid);
    }
    let column_capacity = input.column_moments.iter().sum::<f64>();
    let beam_capacity = input.beam_moments.iter().sum::<f64>();
    let required_capacity = norm.required_column_moment(beam_capacity, overstrength)?;
    if column_capacity <= 0.0 || !column_capacity.is_finite() || !required_capacity.is_finite() {
        return Err(invalid);
    }
    let utilization = required_capacity / column_capacity;
    Ok(ColumnHierarchyCheck { column_capacity, beam_capacity, required_capacity, utilization, satisfied: column_capacity >= required_capacity })
}

/// Under this component a member has no part in a direction.
pub(crate) const ALIGNED: f64 = 1.0e-6;
/// Share of its capacity under which the moment of a column has no sense.
const NOISE: f64 = 1.0e-9;

/// Whether no column goes up from a node, nor from another place above it.
fn is_last_storey(model: &AnalysisModel, node: usize) -> bool {
    let height = |node: usize| model.nodes[node].position.z;
    let middle = |member: &Member| (height(member.start) + height(member.end)) / 2.0;
    !model.members.iter().any(|member| member.kind == MemberKind::Column && middle(member) > height(node))
}

/// Whether the node is at the top of the last column and the code, by `wanted`, leaves it out of the comparison.
pub(crate) fn left_out(model: &AnalysisModel, node: usize, wanted: impl Fn(bool) -> Answer<Option<Clause>>) -> bool {
    is_last_storey(model, node) && matches!(wanted(single_storey(model, node)), Ok(None))
}

/// Whether the columns that end at a node have no other column at their feet.
fn single_storey(model: &AnalysisModel, node: usize) -> bool {
    let columns = || model.members.iter().enumerate().filter(|(_, member)| member.kind == MemberKind::Column);
    let foot = |member: &Member| if member.start == node { member.end } else { member.start };
    let below: Vec<_> = columns().filter(|(_, member)| member.start == node || member.end == node).map(|(index, member)| (index, foot(member))).collect();
    !columns().any(|(index, member)| below.iter().any(|(column, foot)| *column != index && (member.start == *foot || member.end == *foot)))
}

/// Resisting moments compared by the capacity design at a beam-column node, for the worst direction and sense of the seismic action: along
/// the axes of the column and along the beams oblique to them. Columns enter with their axial force, beams without, each beam for its
/// component along the action and with the sign the sway gives it. `last_storey`, told whether the building has one storey, says who
/// wants the comparison at the top of the last column; a node without beams has nothing to compare. `read` gives the section of a member
/// at its first or second end, `capacity` its resisting moment, of a column with its axial force, for the moment that compresses the side towards
/// (y, z). A member hinged at the node about an axis gives it
/// no moment about that axis.
pub(crate) fn node_capacities<S>(
    model: &AnalysisModel,
    node: usize,
    column: usize,
    ends: &[[MemberForces; 2]],
    last_storey: impl Fn(bool) -> Answer<Option<Clause>>,
    read: impl Fn(usize, usize) -> Result<S, UnverifiedReason>,
    capacity: impl Fn(&S, Option<f64>, [f64; 2]) -> Result<f64, UnverifiedReason>,
    norm: &dyn NormPlugin,
) -> Result<Option<(ColumnHierarchyInput, Option<Clause>)>, UnverifiedReason> {
    struct End<S> {
        section: S,
        outwards: V3,
        axes: [V3; 3],
        /// The vertical in the axes y and z of a beam.
        upright: [f64; 2],
        /// Free to turn towards y, about z, and towards z, about y.
        hinged: [bool; 2],
        forces: MemberForces,
    }
    let position = |index: usize| model.nodes[index].position;
    let (mut columns, mut beams) = (Vec::new(), Vec::new());
    for (index, member) in model.members.iter().enumerate().filter(|(_, member)| member.start == node || member.end == node) {
        if !matches!(member.kind, MemberKind::Column | MemberKind::Beam) {
            continue;
        }
        let station = usize::from(member.end == node);
        let [_, about_y, about_z] = member.releases[station];
        let direction = (position(member.end) - position(member.start)).normalized();
        let (sin, cos) = member.angle.sin_cos();
        let end = End {
            section: read(index, station)?,
            outwards: if station == 1 { direction * -1.0 } else { direction },
            axes: crate::solver::member_axes(model, member),
            upright: [sin, cos],
            hinged: [about_z, about_y],
            forces: ends[index][station],
        };
        if member.kind == MemberKind::Column { columns.push(end) } else { beams.push(end) }
    }
    if beams.is_empty() {
        return Ok(None);
    }
    let last = is_last_storey(model, node);
    let top = if last { last_storey(single_storey(model, node)) } else { Ok(None) };
    let refused = |refusal: Refusal| UnverifiedReason::refused(&model.members[column].name, &refusal.into());
    let top = top.map_err(refused)?;
    if last && top.is_none() {
        return Ok(None);
    }
    let [_, y, z] = crate::solver::member_axes(model, &model.members[column]);
    let mut actions = vec![y, y * -1.0, z, z * -1.0];
    for end in &beams {
        let plan = V3::new(end.outwards.x, end.outwards.y, 0.0);
        if plan.len() > ALIGNED && actions.iter().all(|action| (plan.normalized() - *action).len() > ALIGNED) {
            actions.extend([plan.normalized(), plan.normalized() * -1.0]);
        }
    }
    let mut worst: Option<(f64, ColumnHierarchyInput)> = None;
    for action in actions {
        let mut beam_moments = Vec::new();
        for end in &beams {
            let share = end.outwards.dot(action);
            if share.abs() > ALIGNED {
                // Pushed along the action, a beam that leaves the node that way sags at the node, the opposite one hogs.
                let towards = [0, 1].map(|axis| if end.hinged[axis] { 0.0 } else { end.upright[axis] * share.signum() + 0.0 });
                let part = towards[0].hypot(towards[1]);
                if part > ALIGNED {
                    beam_moments.push(share.abs() * part * capacity(&end.section, None, towards.map(|value| value / part))?);
                }
            }
        }
        if beam_moments.is_empty() {
            continue;
        }
        let mut column_moments = Vec::new();
        let mut turning = Vec::new();
        for end in &columns {
            let towards = [action.dot(end.axes[1]), action.dot(end.axes[2])];
            let axial = Some(end.forces.axial);
            let hinged = [0, 1].into_iter().any(|axis| end.hinged[axis] && towards[axis].abs() > ALIGNED);
            let either = |section| Ok(f64::min(capacity(section, axial, towards)?, capacity(section, axial, towards.map(|part| -part))?));
            let resisting = if hinged { 0.0 } else { either(&end.section)? };
            column_moments.push(resisting);
            // Compression side along the action, turned over for the column below: the sense it gives the node, none for the noise of the solver.
            let moment = (end.forces.moment_y * towards[1] + end.forces.moment_z * towards[0]) * end.outwards.z.signum();
            turning.push(if moment.abs() > NOISE * resisting { moment } else { 0.0 });
        }
        let input = ColumnHierarchyInput::at_node(column_moments, &turning, beam_moments, norm).map_err(refused)?;
        let ratio = input.beam_moments.iter().sum::<f64>() / input.column_moments.iter().sum::<f64>().max(f64::MIN_POSITIVE);
        if worst.as_ref().is_none_or(|(governing, _)| ratio > *governing) {
            worst = Some((ratio, input));
        }
    }
    if worst.as_ref().is_some_and(|(_, input)| input.column_moments.iter().sum::<f64>() <= 0.0) {
        let message = trf("{element}: le colonne non hanno momento resistente al nodo", &[("element", &model.members[column].name)]);
        return Err(UnverifiedReason::Refused { message });
    }
    Ok(worst.map(|(_, input)| (input, top)))
}
