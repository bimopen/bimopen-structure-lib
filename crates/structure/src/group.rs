// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Persistent groups of structural members and shells with compatibility validation.

use crate::AnalysisModel;
use crate::i18n::{tr, trf};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GroupKind {
    #[default]
    Members,
    Shells,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ElementGroup {
    pub name: String,
    pub kind: GroupKind,
    pub members: Vec<usize>,
    pub shells: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupError {
    Empty,
    MixedMemberKinds,
    InvalidReference,
}

impl GroupError {
    pub fn message(self) -> String {
        match self {
            Self::Empty => tr("Seleziona almeno un elemento per il gruppo").to_string(),
            Self::MixedMemberKinds => tr("Le aste di un gruppo devono avere lo stesso tipo").to_string(),
            Self::InvalidReference => tr("Il gruppo contiene riferimenti non validi").to_string(),
        }
    }
}

pub fn create_member_group(model: &AnalysisModel, name: &str, mut members: Vec<usize>) -> Result<ElementGroup, GroupError> {
    if members.is_empty() {
        return Err(GroupError::Empty);
    }
    if members.iter().any(|index| *index >= model.members.len()) {
        return Err(GroupError::InvalidReference);
    }
    let kind = model.members[members[0]].kind;
    if members.iter().any(|index| model.members[*index].kind != kind) {
        return Err(GroupError::MixedMemberKinds);
    }
    members.sort_unstable();
    members.dedup();
    Ok(ElementGroup { name: group_name(model, name), kind: GroupKind::Members, members, shells: Vec::new() })
}

pub fn create_shell_group(model: &AnalysisModel, name: &str, mut shells: Vec<usize>) -> Result<ElementGroup, GroupError> {
    if shells.is_empty() {
        return Err(GroupError::Empty);
    }
    if shells.iter().any(|index| *index >= model.shells.len()) {
        return Err(GroupError::InvalidReference);
    }
    shells.sort_unstable();
    shells.dedup();
    Ok(ElementGroup { name: group_name(model, name), kind: GroupKind::Shells, members: Vec::new(), shells })
}

fn group_name(model: &AnalysisModel, name: &str) -> String {
    if name.trim().is_empty() { trf("Gruppo {n}", &[("n", &(model.project.groups.len() + 1))]).to_string() } else { name.trim().to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn member_groups_require_same_kind_and_valid_references() {
        let model = AnalysisModel::demo();
        let group = create_member_group(&model, "Travi", vec![5, 4, 4]).expect("valid group");
        assert_eq!(group.members, vec![4, 5]);
        assert_eq!(group.name, "Travi");
        assert_eq!(create_member_group(&model, "Misto", vec![0, 4]), Err(GroupError::MixedMemberKinds));
        assert_eq!(create_member_group(&model, "Vuoto", Vec::new()), Err(GroupError::Empty));
        assert_eq!(create_member_group(&model, "Errore", vec![99]), Err(GroupError::InvalidReference));
    }

    #[test]
    fn shell_groups_deduplicate_and_assign_a_default_name() {
        let mut model = AnalysisModel::demo();
        model.shells.push(crate::Shell { name: "S1".into(), nodes: vec![4, 5, 6, 7], material: 0, thickness: 0.2, foundation: None });
        model.shells.push(crate::Shell { name: "S2".into(), nodes: vec![4, 5, 6, 7], material: 0, thickness: 0.2, foundation: None });
        let group = create_shell_group(&model, "", vec![1, 0, 1]).expect("valid group");
        assert_eq!(group.shells, vec![0, 1]);
        assert_eq!(group.name, "Gruppo 1");
        assert_eq!(create_shell_group(&model, "Errore", vec![2]), Err(GroupError::InvalidReference));
    }
}
