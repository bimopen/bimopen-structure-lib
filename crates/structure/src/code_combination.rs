// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Combinations of the actions, each with the factor that the code gives it.

use crate::{AnalysisError, CombinationTerm, EntityKind, LoadCombination};
use bimopen_structure_norm_api::{Answer, NormPlugin};
use std::collections::BTreeMap;

pub use bimopen_structure_norm_api::{ActionKind, CombinationAction, CombinationRule, PsiFactors, UseCategory};

pub fn code_combination(
    name: impl Into<String>,
    rule: CombinationRule,
    leading: Option<usize>,
    actions: &[CombinationAction],
    norm: &dyn NormPlugin,
) -> Result<LoadCombination, AnalysisError> {
    if actions.is_empty() || actions.iter().any(|action| !valid_action(action)) {
        return Err(AnalysisError::EmptyCombination);
    }
    let leading = leading.or_else(|| actions.iter().position(|action| action.kind == ActionKind::Variable));
    if leading.is_some_and(|index| actions.get(index).is_none_or(|action| action.kind != ActionKind::Variable)) {
        let index = leading.unwrap_or(0);
        return Err(AnalysisError::InvalidReference { entity: EntityKind::LoadCase, index });
    }
    let terms = actions
        .iter()
        .enumerate()
        .map(|(index, action)| Ok(CombinationTerm { case: action.case, factor: norm.action_factor(action, rule, leading == Some(index))? }))
        .collect::<Answer<_>>()?;
    Ok(LoadCombination { name: name.into(), terms })
}

/// The actions with one load case of each exclusive group at a time: every choice, in the order given. `groups` is
/// `AnalysisModel::exclusive_cases`.
pub fn exclusive_alternatives(actions: &[CombinationAction], groups: &BTreeMap<usize, String>) -> Vec<Vec<CombinationAction>> {
    let mut chosen: Vec<(&String, Vec<usize>)> = Vec::new();
    for action in actions {
        let Some(group) = groups.get(&action.case) else { continue };
        match chosen.iter_mut().find(|(name, _)| *name == group) {
            Some((_, cases)) if cases.contains(&action.case) => {}
            Some((_, cases)) => cases.push(action.case),
            None => chosen.push((group, vec![action.case])),
        }
    }
    let mut alternatives = vec![actions.to_vec()];
    for (_, cases) in &chosen {
        let without = |actions: &[CombinationAction], kept: usize| -> Vec<CombinationAction> {
            actions.iter().copied().filter(|action| action.case == kept || !cases.contains(&action.case)).collect()
        };
        alternatives = alternatives.iter().flat_map(|actions| cases.iter().map(|kept| without(actions, *kept))).collect();
    }
    alternatives
}

/// `code_combination` for every choice of the exclusive load cases, numbered when there is more than one. With a `leading`
/// action that is one of the alternatives, only the choices that take it.
pub fn code_combinations(
    name: &str,
    rule: CombinationRule,
    leading: Option<usize>,
    actions: &[CombinationAction],
    groups: &BTreeMap<usize, String>,
    norm: &dyn NormPlugin,
) -> Result<Vec<LoadCombination>, AnalysisError> {
    let leading = match leading {
        Some(index) => Some(*actions.get(index).ok_or(AnalysisError::InvalidReference { entity: EntityKind::LoadCase, index })?),
        None => None,
    };
    let mut output = Vec::new();
    for alternative in exclusive_alternatives(actions, groups) {
        let place = leading.map(|leading| alternative.iter().position(|action| *action == leading));
        if place != Some(None) {
            output.push(code_combination(name, rule, place.flatten(), &alternative, norm)?);
        }
    }
    if output.len() > 1 {
        output.iter_mut().enumerate().for_each(|(index, combination)| combination.name = format!("{name} {}", index + 1));
    }
    Ok(output)
}

fn valid_action(action: &CombinationAction) -> bool {
    [action.psi.psi0, action.psi.psi1, action.psi.psi2].into_iter().all(|value| value.is_finite() && (0.0..=1.0).contains(&value))
        && action.gamma_unfavourable.is_finite()
        && action.gamma_unfavourable >= 0.0
        && action.gamma_favourable.is_finite()
        && action.gamma_favourable >= 0.0
}
