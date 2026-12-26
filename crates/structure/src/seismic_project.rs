// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The seismic analysis and the checks of a project from what is saved in it: hazards of the site, code of practice, choices.

use crate::{
    ActionKind, AnalysisError, AnalysisModel, CombinationAction, DriftLimitKind, PsiFactors, SeismicDemand, SeismicDemandInput, SeismicIssue, SeismicMethod,
    SeismicSite, Settings, UseCategory, VerificationReport, seismic_demand, verify_seismic,
};
use bimopen_structure_norm_api::{NormRegistry, Refusal};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// What a load case is for the code of practice, that gives its factors.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaseAction {
    pub case: usize,
    pub kind: ActionKind,
    /// Of a variable action.
    pub category: Option<UseCategory>,
    /// Of a variable action, see `CombinationAction::storey_factor`: wanted by the codes that reduce the masses with it.
    pub storey_factor: Option<f64>,
}

/// The choices of the seismic analysis, that neither the model nor the code gives.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeismicAnalysisData {
    /// Every load case with what it is for the code; one with loads that is not here is left out, and an issue names it.
    pub actions: Vec<CaseAction>,
    pub method: SeismicMethod,
    /// Modes to compute.
    pub modes: usize,
    /// See [`SeismicDemandInput::vertical_declared`].
    pub vertical_declared: bool,
    /// The infills are irregular in plan: the accidental eccentricity covers them.
    pub irregular_infills: bool,
    /// The infill that limits the drift.
    pub infill: DriftLimitKind,
}

/// The demand of the site of a project, for all its limit states, and the checks run on it. The combinations that the report
/// names are those of the model of the demand, which come after those of the project.
pub fn verify_project_seismic(
    model: &AnalysisModel,
    registry: &NormRegistry,
    settings: Settings,
) -> Result<(SeismicDemand, VerificationReport), AnalysisError> {
    let site = SeismicSite::of(model, registry)?;
    let norm = site.norm.as_ref();
    let choices = model.project.seismic_analysis.as_ref().ok_or_else(|| Refusal::missing("seismic analysis of the project"))?;
    let mut listed = BTreeSet::new();
    let mut actions = Vec::with_capacity(choices.actions.len());
    for CaseAction { case, kind, category, storey_factor } in choices.actions.iter().copied() {
        if case >= model.load_cases.len() {
            return Err(Refusal::invalid(format!("load case {} of the seismic analysis, that the project does not have", case + 1)).into());
        }
        if !listed.insert(case) {
            return Err(Refusal::invalid(format!("load case {} listed twice in the seismic analysis", case + 1)).into());
        }
        let psi = match (kind, category) {
            (ActionKind::Variable, None) => return Err(Refusal::missing(format!("category of use of the load case {}", case + 1)).into()),
            (ActionKind::Variable, Some(category)) => norm.use_category_factors(category)?,
            _ => PsiFactors::default(),
        };
        actions.push(CombinationAction { storey_factor, ..norm.combination_action(case, kind, psi)? });
    }
    let input = SeismicDemandInput {
        actions: &actions,
        limit_states: &site.limit_states,
        method: choices.method,
        modes: choices.modes,
        vertical_declared: choices.vertical_declared,
        eccentricity: norm.accidental_eccentricity(choices.irregular_infills)?,
        infill: choices.infill,
        norm,
        settings,
    };
    let mut demand = seismic_demand(&site.model, &input)?;
    demand.issues.extend(model.loaded_cases().difference(&listed).map(|case| SeismicIssue::CaseNotListed { case: *case }));
    let report = verify_seismic(&demand, norm)?;
    Ok((demand, report))
}
