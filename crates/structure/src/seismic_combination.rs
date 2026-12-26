// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Seismic combinations: G1 + G2 + P + E + Σψ2j·Qkj with the directional rule and every sign.
//!
//! The effects of the accidental eccentricity follow the
//! component they come from, with its factor and a sign of their own.

use crate::{ActionKind, AnalysisError, CombinationAction, CombinationRule, CombinationTerm, LoadCombination, code_combination, exclusive_alternatives};
use bimopen_structure_norm_api::NormPlugin;
use std::collections::BTreeMap;

/// Factors of the components and of their accidental torsions in one seismic combination.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DirectionalFactors {
    pub components: [f64; 3],
    pub torsion: [f64; 2],
}

/// Every permutation of the whole component and of the `share` of the others with every sign: 32 for the horizontal components, 96 with the vertical one.
pub fn directional_factors(vertical: bool, share: f64) -> Vec<DirectionalFactors> {
    let components = if vertical { 3 } else { 2 };
    let sign = |bits: usize, bit: usize| if bits >> bit & 1 == 0 { 1.0 } else { -1.0 };
    let mut output = Vec::with_capacity(components << (components + 2));
    for leading in 0..components {
        for signs in 0..1_usize << (components + 2) {
            let size = |axis: usize| if axis == leading { 1.0 } else { share };
            output.push(DirectionalFactors {
                components: std::array::from_fn(|axis| if axis < components { size(axis) * sign(signs, axis) } else { 0.0 }),
                torsion: std::array::from_fn(|axis| size(axis) * sign(signs, components + axis)),
            });
        }
    }
    output
}

/// The vertical loads that go with the earthquake, G1 + G2 + P + Σψ2j·Qkj, with and without the variable loads: the
/// ones that help are left out. Every subset up to three variable loads; above that all, none, each one alone and each one missing.
/// Of the exclusive load cases, `groups`, one at a time; what two choices have in common is there once.
pub fn gravity_combinations(
    actions: &[CombinationAction],
    groups: &BTreeMap<usize, String>,
    norm: &dyn NormPlugin,
) -> Result<Vec<LoadCombination>, AnalysisError> {
    let mut output: Vec<LoadCombination> = Vec::new();
    for alternative in exclusive_alternatives(actions, groups) {
        for combination in gravity_subsets(&alternative, norm)? {
            if !output.contains(&combination) {
                output.push(combination);
            }
        }
    }
    Ok(output)
}

fn gravity_subsets(actions: &[CombinationAction], norm: &dyn NormPlugin) -> Result<Vec<LoadCombination>, AnalysisError> {
    let carried: Vec<CombinationAction> =
        actions.iter().copied().filter(|action| !matches!(action.kind, ActionKind::Seismic | ActionKind::Accidental)).collect();
    let full = code_combination("G", CombinationRule::Seismic, None, &carried, norm)?;
    let variable: Vec<usize> = (0..carried.len()).filter(|index| carried[*index].kind == ActionKind::Variable && full.terms[*index].factor != 0.0).collect();
    let count = variable.len();
    let subsets: Vec<Vec<bool>> = if count <= 3 {
        (0..1_usize << count).rev().map(|bits| (0..count).map(|bit| bits >> bit & 1 == 1).collect()).collect()
    } else {
        let one = |special: Option<usize>, value: bool| (0..count).map(|index| (Some(index) == special) == value).collect::<Vec<_>>();
        let singles = (0..count).flat_map(|index| [one(Some(index), true), one(Some(index), false)]);
        [vec![true; count], vec![false; count]].into_iter().chain(singles).collect()
    };
    Ok(subsets
        .into_iter()
        .map(|present| {
            let left_out: Vec<usize> = variable.iter().zip(&present).filter(|(_, present)| !**present).map(|(index, _)| *index).collect();
            let kept = full.terms.iter().enumerate().filter(|(index, term)| !left_out.contains(index) && term.factor != 0.0);
            LoadCombination { name: full.name.clone(), terms: kept.map(|(_, term)| *term).collect() }
        })
        .collect())
}

/// The load cases of the seismic components and of their accidental torsions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeismicCases {
    pub components: [Option<usize>; 3],
    pub torsion: [Option<usize>; 2],
}

/// The complete combinations, for each of the vertical ones, when the components are solved load cases with their signs (lateral forces).
/// `share` is `SeismicRules::directional_share`; `amplification` multiplies the two horizontal components, for the second-order effects.
pub fn seismic_combinations(name: &str, gravity: &[LoadCombination], cases: &SeismicCases, amplification: [f64; 2], share: f64) -> Vec<LoadCombination> {
    let factors = directional_factors(cases.components[2].is_some(), share);
    let mut output = Vec::with_capacity(gravity.len() * factors.len());
    for vertical in gravity {
        for factors in &factors {
            let amplified = |axis: usize| if axis < 2 { amplification[axis] } else { 1.0 };
            let components =
                (0..3).filter_map(|axis| cases.components[axis].map(|case| CombinationTerm { case, factor: factors.components[axis] * amplified(axis) }));
            let torsion = (0..2).filter_map(|axis| cases.torsion[axis].map(|case| CombinationTerm { case, factor: factors.torsion[axis] * amplified(axis) }));
            let terms = vertical.terms.iter().copied().chain(components).chain(torsion).collect();
            output.push(LoadCombination { name: format!("{name} {}", output.len() + 1), terms });
        }
    }
    output
}
