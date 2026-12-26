// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Reinforcements given to members, nodes and shells that no resistance check reads: each is left not verified under its name, and
//! the checks of its element are those without it.
//!
//! The works of tradition on a masonry go by its type: [`crate::masonry_state`] reads them where it is given.

use crate::i18n::trf;
use crate::verification::{resistance_kind, stiffness_only};
use crate::wrapping::Wrapping;
use crate::{AnalysisModel, MaterialKind, UnverifiedCheck, UnverifiedReason, VerificationCase, VerificationKind, VerificationLimitState, VerificationReport};
use serde::{Deserialize, Serialize};

/// A work on these elements that the library has no check of, such as a jacket on a joint or a tie.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UncheckedWork {
    pub name: String,
    pub members: Vec<usize>,
    pub nodes: Vec<usize>,
    pub shells: Vec<usize>,
}

/// One entry for each name.
pub(crate) fn add(works: &mut Vec<UncheckedWork>, work: UncheckedWork) {
    let Some(held) = works.iter_mut().find(|held| held.name == work.name) else { return works.push(work) };
    for (list, more) in [(&mut held.members, work.members), (&mut held.nodes, work.nodes), (&mut held.shells, work.shells)] {
        for index in more {
            if !list.contains(&index) {
                list.push(index);
            }
        }
    }
}

struct Unread<'a> {
    model: &'a AnalysisModel,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    report: &'a mut VerificationReport,
}

pub(crate) fn report_unread(
    model: &AnalysisModel,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    report: &mut VerificationReport,
    norm: &dyn bimopen_structure_norm_api::NormPlugin,
) {
    if limit_state.is_service() || stiffness_only(model, limit_state, norm) {
        return;
    }
    crate::masonry_state::report_states(model, case, limit_state, report, norm);
    let project = &model.project;
    let mut unread = Unread { model, case, limit_state, report };
    let wraps = project.member_wrappings.iter().filter(|(member, _)| matches!(Wrapping::of(model, **member, limit_state, norm), Ok(None)));
    unread.members(wraps.map(|(member, kind)| (*member, project.wrapping_types.get(*kind).map_or("?", |kind| &kind.name))));
    let on_wall = |kind: &usize| project.wall_reinforcement_types.get(*kind).map_or("?", |kind| &kind.name);
    let walls = project.member_wall_reinforcements.iter().filter(|(member, _)| !read_on_wall(model, **member));
    unread.members(walls.map(|(member, kind)| (*member, on_wall(kind))));
    let walls = project.shell_wall_reinforcements.iter().filter(|(shell, _)| !read_on_shells(model, **shell));
    unread.shells(walls.map(|(shell, kind)| (*shell, on_wall(kind))));
    for work in &project.unchecked_works {
        unread.members(work.members.iter().map(|index| (*index, work.name.as_str())));
        unread.nodes(work.nodes.iter().map(|index| (*index, work.name.as_str())));
        unread.shells(work.shells.iter().map(|index| (*index, work.name.as_str())));
    }
}

/// On a masonry the composites are read by [`crate::frcm_wall`] and [`crate::polymer_wall`], the works of tradition by [`crate::masonry_state`].
fn read_on_wall(model: &AnalysisModel, member: usize) -> bool {
    let material = model.members.get(member).and_then(|member| model.project.material_data.get(&member.material));
    material.is_some_and(|data| data.kind == MaterialKind::Masonry)
}

/// The same of an upright shell of masonry, read with its wall.
fn read_on_shells(model: &AnalysisModel, shell: usize) -> bool {
    let material = model.shells.get(shell).and_then(|shell| model.project.material_data.get(&shell.material));
    material.is_some_and(|data| data.kind == MaterialKind::Masonry) && crate::shell_walls::wall_direction(model, shell).is_some()
}

impl<'a> Unread<'a> {
    fn members(&mut self, given: impl Iterator<Item = (usize, &'a str)>) {
        for (index, name) in given {
            let Some(member) = self.model.members.get(index) else { continue };
            let material = self.model.project.material_data.get(&member.material).map(|data| data.kind);
            let check = resistance_kind(material, self.limit_state);
            self.push([Some(index), None, None], check, &member.name, name);
        }
    }

    fn nodes(&mut self, given: impl Iterator<Item = (usize, &'a str)>) {
        for (index, name) in given {
            let Some(node) = self.model.nodes.get(index) else { continue };
            self.push([None, Some(index), None], VerificationKind::RcJointExisting, &node.name, name);
        }
    }

    fn shells(&mut self, given: impl Iterator<Item = (usize, &'a str)>) {
        for (index, name) in given {
            let Some(shell) = self.model.shells.get(index) else { continue };
            let material = self.model.project.material_data.get(&shell.material).map(|data| data.kind);
            let check = resistance_kind(material, self.limit_state);
            self.push([None, None, Some(index)], check, &shell.name, name);
        }
    }

    fn push(&mut self, [member, node, shell]: [Option<usize>; 3], kind: VerificationKind, element: &str, name: &str) {
        let message = trf("{element}: rinforzo «{name}» assegnato, nessuna verifica ne tiene conto", &[("element", &element), ("name", &name)]);
        let reason = UnverifiedReason::Refused { message };
        self.report.not_verified.push(UnverifiedCheck { member, node, case: self.case, limit_state: self.limit_state, kind, reason, shell });
    }
}
