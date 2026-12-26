// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What nothing holds has no seismic response: the analyses refuse it and name the node and the direction that move.
mod common;

use bimopen_structure::{
    ActionKind, AnalysisError, AnalysisModel, CombinationAction, DriftLimitKind, Material, PsiFactors, ResponseSpectrum, Section, SeismicAction,
    SeismicDemandInput, SeismicDirection, SeismicLimitState, SeismicMethod, Settings, SpectrumPoint, StaticSeismicInput, Support, seismic_demand, solve_modal,
    solve_response_spectrum, solve_static_seismic,
};
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{member, node};

fn steel() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.materials.push(Material::steel("Steel"));
    model.sections.push(Section { name: "A".into(), area: 0.01, iy: 1.0e-4, iz: 2.0e-4, it: 1.0e-4, ..Default::default() });
    model
}

/// A column that turns about Y on its base: it falls along X, and its head moves the most (node 1, ux).
fn hinged_column(height: f64) -> AnalysisModel {
    let mut model = steel();
    node(&mut model, [0.0, 0.0, 0.0], Support { ry: false, ..Support::FIXED });
    node(&mut model, [0.0, 0.0, height], Support::FREE);
    member(&mut model, 0, 1, 0);
    model
}

const HEAD_ALONG_X: AnalysisError = AnalysisError::Singular { dof: 6 };

/// A fixed column (nodes 0 and 1) and a bar beside it that touches nothing (nodes 2 and 3).
fn loose_bar() -> AnalysisModel {
    let mut model = steel();
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 0.0, 3.0], Support::FREE);
    node(&mut model, [5.0, 0.0, 0.0], Support::FREE);
    node(&mut model, [5.0, 0.0, 3.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    member(&mut model, 2, 3, 0);
    model
}

fn heights() -> impl Iterator<Item = f64> {
    (0..40).map(|step| 3.0 + 0.07 * f64::from(step))
}

fn spectrum() -> ResponseSpectrum {
    ResponseSpectrum {
        points: [(0.1, 3.0), (2.0, 1.0)].map(|(period, pseudo_acceleration)| SpectrumPoint { period, pseudo_acceleration }).to_vec(),
        damping_ratio: 0.05,
    }
}

#[test]
fn the_period_of_a_free_motion_is_infinite_at_every_height() {
    let finite = heights().filter(|height| solve_modal(&hinged_column(*height), 3, &Settings::default()).expect("modes").modes[0].period.is_finite());
    assert_eq!(finite.collect::<Vec<_>>(), Vec::<f64>::new());
}

#[test]
fn the_response_spectrum_refuses_a_free_motion() {
    let refusal = |height| solve_response_spectrum(&hinged_column(height), 3, &spectrum(), 0.05, &Settings::default()).err();
    let others = heights().map(|height| (height, refusal(height))).filter(|(_, error)| *error != Some(HEAD_ALONG_X)).collect::<Vec<_>>();
    assert!(others.is_empty(), "{} of 40: {others:?}", others.len());
    for modes in [1, 3, 7] {
        let error = solve_response_spectrum(&loose_bar(), modes, &spectrum(), 0.05, &Settings::default()).expect_err("loose bar");
        assert!(matches!(error, AnalysisError::Singular { dof } if dof / 6 >= 2), "{error:?}");
    }
}

#[test]
fn the_static_seismic_analysis_refuses_a_free_motion() {
    let input = StaticSeismicInput {
        case: 0,
        weight_case: 0,
        direction: SeismicDirection::X,
        period: None,
        characteristic_period: None,
        lambda: Some(1.0),
        spectrum: spectrum(),
    };
    let others = heights().map(|height| solve_static_seismic(&hinged_column(height), &input, &Ntc2018).err()).filter(|error| *error != Some(HEAD_ALONG_X));
    assert_eq!(others.collect::<Vec<_>>(), Vec::new());
    let error = solve_static_seismic(&loose_bar(), &input, &Ntc2018).expect_err("loose bar");
    assert!(matches!(error, AnalysisError::Singular { dof } if dof / 6 >= 2), "{error:?}");
}

#[test]
fn the_seismic_demand_refuses_a_free_motion() {
    let actions = [CombinationAction::explicit(0, ActionKind::PermanentStructural, PsiFactors { psi0: 1.0, psi1: 1.0, psi2: 1.0 }, 1.3, 1.0)];
    let limit_states = [SeismicAction {
        limit_state: SeismicLimitState::LifeSafety,
        spectra: [spectrum(), spectrum(), spectrum()],
        elastic: [spectrum(), spectrum()],
        behaviour: [1.5; 3],
        ag: 2.0,
        corner_periods: [0.4, 2.0],
    }];
    for method in [SeismicMethod::Spectrum, SeismicMethod::LateralForces] {
        let input = SeismicDemandInput {
            actions: &actions,
            limit_states: &limit_states,
            method,
            modes: 3,
            vertical_declared: false,
            eccentricity: 0.05,
            infill: DriftLimitKind::FragileRigid,
            norm: &Ntc2018,
            settings: Settings::default(),
        };
        let others = heights().map(|height| seismic_demand(&hinged_column(height), &input).err()).filter(|error| *error != Some(HEAD_ALONG_X));
        assert_eq!(others.collect::<Vec<_>>(), Vec::new());
        let error = seismic_demand(&loose_bar(), &input).err();
        assert!(matches!(error, Some(AnalysisError::Singular { dof }) if dof / 6 >= 2), "{error:?}");
    }
}
