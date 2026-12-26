// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Linear superposition of independently solved load cases.

use crate::{AnalysisError, AnalysisModel, MemberResult, Results, Settings, solve};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CombinationTerm {
    pub case: usize,
    pub factor: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LoadCombination {
    pub name: String,
    pub terms: Vec<CombinationTerm>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CombinedResults {
    pub displacements: Vec<[f64; 6]>,
    pub reactions: Vec<[f64; 6]>,
    pub members: Vec<MemberResult>,
    pub shells: Vec<crate::ShellResult>,
}

impl LoadCombination {
    /// Refuses the sum of two load cases that are alternatives of one another.
    pub fn check_exclusive(&self, model: &AnalysisModel) -> Result<(), AnalysisError> {
        let group = |term: &CombinationTerm| model.exclusive_cases.get(&term.case);
        for (index, term) in self.terms.iter().enumerate().filter(|(_, term)| term.factor != 0.0 && group(term).is_some()) {
            let clash = self.terms[..index].iter().find(|other| other.factor != 0.0 && other.case != term.case && group(other) == group(term));
            if let Some(other) = clash {
                return Err(AnalysisError::ExclusiveCases { first: other.case, second: term.case });
            }
        }
        Ok(())
    }
}

impl CombinedResults {
    pub fn max_translation(&self) -> f64 {
        self.displacements.iter().map(|d| (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()).fold(0.0, f64::max)
    }
}

pub fn solve_combination(model: &AnalysisModel, combination: &LoadCombination, settings: &Settings) -> Result<CombinedResults, AnalysisError> {
    if combination.terms.is_empty() || !combination.terms.iter().all(|term| term.factor.is_finite()) {
        return Err(AnalysisError::EmptyCombination);
    }
    combination.check_exclusive(model)?;
    let mut solved = Vec::with_capacity(combination.terms.len());
    for term in &combination.terms {
        let result = solve(model, &Settings { load_case: term.case, ..*settings })?;
        solved.push((term.case, result));
    }
    combine_results(combination, &solved)
}

pub fn combine_results(combination: &LoadCombination, solved: &[(usize, Results)]) -> Result<CombinedResults, AnalysisError> {
    if combination.terms.is_empty() || !combination.terms.iter().all(|term| term.factor.is_finite()) {
        return Err(AnalysisError::EmptyCombination);
    }
    let first = &combination.terms[0];
    let first = solved.iter().find(|(case, _)| *case == first.case).map(|(_, result)| result).ok_or(AnalysisError::InvalidLoadCase { case: first.case })?;
    let mut output = CombinedResults {
        displacements: vec![[0.0; 6]; first.displacements.len()],
        reactions: vec![[0.0; 6]; first.reactions.len()],
        members: vec![MemberResult::default(); first.members.len()],
        shells: vec![crate::ShellResult::default(); first.shells.len()],
    };
    for term in &combination.terms {
        let result = solved.iter().find(|(case, _)| *case == term.case).map(|(_, result)| result).ok_or(AnalysisError::InvalidLoadCase { case: term.case })?;
        if result.displacements.len() != output.displacements.len()
            || result.reactions.len() != output.reactions.len()
            || result.members.len() != output.members.len()
            || result.shells.len() != output.shells.len()
        {
            return Err(AnalysisError::IncompatibleCombination);
        }
        for (target, source) in output.displacements.iter_mut().zip(&result.displacements) {
            for dof in 0..6 {
                target[dof] += term.factor * source[dof];
            }
        }
        for (target, source) in output.reactions.iter_mut().zip(&result.reactions) {
            for dof in 0..6 {
                target[dof] += term.factor * source[dof];
            }
        }
        for (target, source) in output.members.iter_mut().zip(&result.members) {
            for dof in 0..12 {
                target.local_end_forces[dof] += term.factor * source.local_end_forces[dof];
            }
            for end in 0..2 {
                for axis in 0..3 {
                    target.soil_pressure[end][axis] += term.factor * source.soil_pressure[end][axis];
                }
            }
        }
        for (target, source) in output.shells.iter_mut().zip(&result.shells) {
            for dof in 0..3 {
                target.membrane_forces[dof] += term.factor * source.membrane_forces[dof];
                target.plate_moments[dof] += term.factor * source.plate_moments[dof];
                for axis in 0..2 {
                    target.membrane_moments[axis][dof] += term.factor * source.membrane_moments[axis][dof];
                }
                target.soil_pressure[dof] += term.factor * source.soil_pressure[dof];
            }
            for dof in 0..2 {
                target.transverse_shear[dof] += term.factor * source.transverse_shear[dof];
            }
        }
    }
    Ok(output)
}
