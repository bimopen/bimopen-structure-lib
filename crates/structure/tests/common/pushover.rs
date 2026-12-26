// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The seismic demand of a pushover under flat spectra.

use bimopen_structure::*;
use bimopen_structure_norm_api::*;
use bimopen_structure_norm_ntc2018::Ntc2018;

pub fn state(limit_state: SeismicLimitState, acceleration: f64) -> SeismicAction {
    let flat = ResponseSpectrum { points: [0.01, 4.0].map(|period| SpectrumPoint { period, pseudo_acceleration: acceleration }).to_vec(), damping_ratio: 0.05 };
    let spectra = [flat.clone(), flat.clone(), flat.clone()];
    SeismicAction { limit_state, spectra, elastic: [flat.clone(), flat], behaviour: [1.0; 3], ag: 2.0, corner_periods: [0.4, 3.0] }
}

pub fn demand_of(model: &AnalysisModel, limit_states: &[SeismicAction]) -> SeismicDemand {
    demand_by(model, limit_states, &Ntc2018)
}

pub fn demand_by(model: &AnalysisModel, limit_states: &[SeismicAction], norm: &dyn NormPlugin) -> SeismicDemand {
    let permanent = |case| CombinationAction::explicit(case, ActionKind::PermanentStructural, PsiFactors { psi0: 0.0, psi1: 0.0, psi2: 0.0 }, 1.3, 1.0);
    let actions: Vec<CombinationAction> = (0..model.load_cases.len()).map(permanent).collect();
    let input = SeismicDemandInput {
        actions: &actions,
        limit_states,
        method: SeismicMethod::Pushover,
        modes: 1,
        vertical_declared: false,
        eccentricity: 0.05,
        infill: DriftLimitKind::FragileRigid,
        norm,
        settings: Settings::default(),
    };
    seismic_demand(model, &input).expect("demand")
}
