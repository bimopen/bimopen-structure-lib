// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The nonlinear static analysis with a code of invented numbers: its numbers are in the demand, and nothing fills its silences.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    ActionKind, AnalysisModel, CombinationAction, DriftLimitKind, Material, MaterialData, NodeLoad, PsiFactors, RcShearReinforcement, RebarLayerData,
    ResponseSpectrum, Section, SectionHinges, SeismicAction, SeismicDemand, SeismicDemandInput, SeismicLimitState, SeismicMethod, Settings, SpectrumPoint,
    Support, VerificationKind, VerificationLimitState, seismic_demand, verify_seismic,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_sample::SampleCode;
use common::{close, member, node};

const HEIGHT: f64 = 3.0;

/// Two cantilevers of 0.30 × 0.30 m joined by a hinged beam, with the hinges of their sections.
fn frame() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: 30.0e9, density: 0.0, ..Material::concrete("Massless") });
    model.sections.push(Section::rectangular("Square", 0.3, 0.3));
    for x in [0.0, 5.0] {
        node(&mut model, [x, 0.0, 0.0], Support::FIXED);
    }
    for x in [0.0, 5.0] {
        let top = node(&mut model, [x, 0.0, HEIGHT], Support { uy: true, rx: true, rz: true, ..Support::FREE });
        model.node_loads.push(NodeLoad { case: 0, node: top, force: V3::new(0.0, 0.0, -300.0e3), moment: V3::ZERO });
        let column = member(&mut model, top - 2, top, 0);
        model.members[column].angle = std::f64::consts::FRAC_PI_2;
    }
    let beam = member(&mut model, 2, 3, 0);
    model.members[beam].releases = [[false, true, true]; 2];
    let data = MaterialData { concrete_strength: 25.0e6, yield_strength: 400.0e6, rebar_elastic_modulus: 200.0e9, ..MaterialData::c30_37_b450c() };
    model.project.material_data.insert(0, data);
    model.project.rebar_layers = [0.04, 0.26].map(|depth| RebarLayerData { position: 0.0, depth, diameter: 0.016, count: 3 }).to_vec();
    model.project.shear_reinforcement = RcShearReinforcement { spacing: 0.10, stirrup_diameter: 0.008, area: 1.00531e-4, ..Default::default() };
    for column in [0, 1] {
        model.member_covers.insert(column, 0.024);
        model.project.member_section_hinges.insert(column, SectionHinges::default());
    }
    model
}

fn state(limit_state: SeismicLimitState) -> SeismicAction {
    let flat = ResponseSpectrum { points: [0.01, 4.0].map(|period| SpectrumPoint { period, pseudo_acceleration: 1.0 }).to_vec(), damping_ratio: 0.05 };
    let spectra = [flat.clone(), flat.clone(), flat.clone()];
    SeismicAction { limit_state, spectra, elastic: [flat.clone(), flat], behaviour: [1.0; 3], ag: 2.0, corner_periods: [0.4, 3.0] }
}

fn demand_of(model: &AnalysisModel, limit_states: &[SeismicAction], norm: &dyn NormPlugin) -> SeismicDemand {
    let none = PsiFactors { psi0: 0.0, psi1: 0.0, psi2: 0.0 };
    let input = SeismicDemandInput {
        actions: &[CombinationAction::explicit(0, ActionKind::PermanentStructural, none, 1.3, 1.0)],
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

#[test]
fn the_rotations_of_the_hinges_are_those_of_the_code() {
    let demand = demand_of(&frame(), &[state(SeismicLimitState::LifeSafety), state(SeismicLimitState::Collapse)], &SampleCode);
    let hinge = demand.model.project.member_further_hinges[&0][0];
    let chord = demand.model.project.uniaxial_materials[hinge.material].chord.expect("chord");
    // Invented: LV/200 and LV/60, and half of the last at life safety; collapse has no limit.
    close(chord.yielding, HEIGHT / 200.0, 1.0e-9);
    close(chord.ultimate, HEIGHT / 60.0, 1.0e-9);
    let report = verify_seismic(&demand, &SampleCode).expect("report");
    let rotation = |state| {
        let of = |entry: &&bimopen_structure::VerificationEntry| {
            entry.kind == VerificationKind::SeismicAnalysis && entry.limit_state == state && entry.node.is_none() && entry.member == 0
        };
        report.entries.iter().find(of).map(|entry| entry.values[1].value)
    };
    close(rotation(VerificationLimitState::Seismic).expect("life safety"), HEIGHT / 120.0, 1.0e-9);
    assert_eq!(rotation(VerificationLimitState::Collapse), None);
    let open = |missing: &bimopen_structure::UnverifiedCheck| {
        missing.member == Some(0) && missing.limit_state == VerificationLimitState::Collapse && missing.reason.message().contains("limit states of the chord")
    };
    assert!(report.not_verified.iter().any(open), "{:?}", report.not_verified);
}

#[test]
fn the_displacement_asked_for_is_that_of_the_code() {
    let demand = demand_of(&frame(), &[state(SeismicLimitState::LifeSafety)], &SampleCode);
    let runs = &demand.limit_states[0].pushover;
    assert!(!runs.is_empty(), "{:?}", demand.issues);
    for run in runs {
        // Invented: one and a half times the elastic displacement, Se·(T*/2π)² with Se = 1 m/s².
        let elastic = (run.bilinear.period / std::f64::consts::TAU).powi(2);
        close(run.demand.equivalent, 1.5 * elastic, 1.0e-9);
    }
}
