// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Free lengths of a timber column whose sway is prevented by bracing, from the storeys of the model.

use super::{has_rigid_diaphragm, has_translation_support, macro_geometry};
use crate::i18n::trf;
use crate::verification::missing;
use crate::{AnalysisError, AnalysisModel, MemberKind, MemberVerificationData, UnverifiedReason, V3};
use bimopen_structure_norm_api::NormPlugin;

/// Nearer to the direction than to the one across it, with the rounding of a beam at 45°.
const TOWARDS: f64 = 0.707;

/// For bending about y and about z.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FreeLengths {
    pub lengths: [f64; 2],
    /// Elevations of the two floors that each comes from, where the model gave them.
    floors: Option<[[f64; 2]; 2]>,
}

impl FreeLengths {
    /// Where the lengths come from and on what word they stand; nothing of those given.
    pub(crate) fn note(&self) -> Option<String> {
        let metres = |value: f64| format!("{value:.2}");
        let [about_y, about_z] = self.lengths.map(metres);
        let [[low_y, high_y], [low_z, high_z]] = self.floors?.map(|floors| floors.map(metres));
        Some(trf(
            "Lunghezze libere lette dal modello: {about_y} m attorno a y, tra gli impalcati a quota {low_y} e {high_y} m; {about_z} m attorno a z, tra quelli a quota {low_z} e {high_z} m. Valgono perché è dichiarato il controventamento che impedisce lo sbandamento dei piani",
            &[("about_y", &about_y), ("low_y", &low_y), ("high_y", &high_y), ("about_z", &about_z), ("low_z", &low_z), ("high_z", &high_z)],
        ))
    }
}

/// As given, else those of the storey where the engineer says that bracing prevents the sway.
/// `None` leaves them to be asked for.
pub(crate) fn timber_free_lengths(
    model: &AnalysisModel,
    index: usize,
    design: &MemberVerificationData,
    norm: &dyn NormPlugin,
) -> Result<Option<FreeLengths>, AnalysisError> {
    if let Some(lengths) = design.timber_effective_lengths {
        return Ok(Some(FreeLengths { lengths, floors: None }));
    }
    let member = &model.members[index];
    let braced = design.timber_length_inference.is_some_and(|options| options.sway == [false; 2]);
    if !braced || member.kind != MemberKind::Column {
        return Ok(None);
    }
    let Ok(column) = macro_geometry(model, index) else { return Ok(None) };
    if column.axis.z.abs() < 0.999 {
        return Ok(None);
    }
    let own = |node: usize| column.positions[column.nodes.iter().position(|other| *other == node).unwrap_or_default()];
    let (from, to) = (own(member.start).min(own(member.end)), own(member.start).max(own(member.end)));
    // The axis can go down.
    let elevation = |position: f64| model.nodes[column.nodes[0]].position.z + (position - column.positions[0]) * column.axis.z;
    let (mut lengths, mut floors) = ([0.0; 2], [[0.0; 2]; 2]);
    for ((length, floors), direction) in lengths.iter_mut().zip(&mut floors).zip(column.directions) {
        let held = || column.nodes.iter().zip(&column.positions).filter(|(node, _)| at_a_floor(model, **node, direction)).map(|(_, position)| *position);
        let below = held().filter(|position| *position <= from).fold(f64::NEG_INFINITY, f64::max);
        let above = held().filter(|position| *position >= to).fold(f64::INFINITY, f64::min);
        if !(above - below).is_finite() {
            return Ok(None);
        }
        let Some(free) = norm.timber_braced_free_length(above - below)? else { return Ok(None) };
        *length = free;
        *floors = [below, above].map(elevation);
        floors.sort_by(f64::total_cmp);
    }
    Ok(Some(FreeLengths { lengths, floors: Some(floors) }))
}

/// Held by the ground, or reached by a floor or by a beam that goes that way.
fn at_a_floor(model: &AnalysisModel, node: usize, direction: V3) -> bool {
    let position = |node: usize| model.nodes[node].position;
    let beam = |member: &crate::Member| {
        let axis = (position(member.end) - position(member.start)).normalized();
        member.kind == MemberKind::Beam && [member.start, member.end].contains(&node) && axis.z.abs() <= 1.0e-3 && axis.dot(direction).abs() >= TOWARDS
    };
    let floor = |shell: &crate::Shell| shell.nodes.contains(&node) && shell.nodes.iter().all(|other| (position(*other).z - position(node).z).abs() <= 1.0e-3);
    has_translation_support(model, node, direction)
        || has_rigid_diaphragm(model, node, direction)
        || model.members.iter().any(beam)
        || model.shells.iter().any(floor)
}

/// Why a check waits for the free lengths.
pub(crate) fn lengths_asked_for(model: &AnalysisModel, index: usize) -> UnverifiedReason {
    let member = &model.members[index];
    let datum = if member.kind == MemberKind::Column {
        "lunghezze libere di inflessione, o controventamento che impedisce lo sbandamento dei piani"
    } else {
        "lunghezze libere di inflessione"
    };
    UnverifiedReason::refused(&member.name, &missing(member, datum))
}
