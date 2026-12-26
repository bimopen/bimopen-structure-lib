// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Spans of the cantilevers, settlements in time and critical moments by the code of the project; where it is silent they are not verified.
mod common;
#[path = "common/other_code.rs"]
mod other_code;

use bimopen_structure::{
    AnalysisModel, FoundationSoilVerificationData, FoundationVerificationData, Material, MaterialData, MaterialKind, MemberKind, MemberVerificationData,
    NodeLoad, ProfileData, ProfileKind, Section, Settings, SoilLayer, SteelBucklingCurve, SteelDeflectionInput, Stratigraphy, Support, UnverifiedReason, V3,
    VerificationKind, VerificationLimitState, VerificationReport, solve, verify,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_eurocode::Eurocode;
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use common::{close, member, node};
use other_code::OtherMembers;

fn report(model: &AnalysisModel, norm: &dyn NormPlugin) -> VerificationReport {
    verify(model, &solve(model, &Settings::default()).expect("solved"), &Settings::default(), norm).expect("report")
}

/// Whether the check is open because the code does not cover `subject`.
fn silent(report: &VerificationReport, kind: VerificationKind, subject: &str) -> bool {
    let refusal = format!("not covered by the code: {subject}");
    let named = |reason: &UnverifiedReason| matches!(reason, UnverifiedReason::Refused { message } if message.ends_with(&refusal));
    report.not_verified.iter().any(|check| check.kind == kind && named(&check.reason))
}

/// A cantilever of 4 m along x in a double T 300×150×7.1×10.7, 5 kN down at its tip.
fn cantilever(design: MemberVerificationData) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::i_symmetric("I", 0.15, 0.30, 0.0107, 0.0071));
    model.project.profile_data.insert(0, ProfileData { kind: ProfileKind::I, dimensions: [0.30, 0.15, 0.0107, 0.0071], ..Default::default() });
    node(&mut model, [0.0; 3], Support::FIXED);
    node(&mut model, [4.0, 0.0, 0.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.materials[0] = Material::steel("S235");
    let data = MaterialData { kind: MaterialKind::Steel, yield_strength: 235.0e6, gamma_m0: 1.05, gamma_m1: 1.05, ..Default::default() };
    model.project.material_data.insert(0, data);
    model.member_verification.insert(0, design);
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(0.0, 0.0, -5.0e3), moment: V3::ZERO });
    model
}

#[test]
fn the_span_of_a_cantilever_is_that_of_the_code() {
    let input = SteelDeflectionInput { permanent_deflection: 0.0, variable_deflection: 0.0, camber: 0.0, total_limit: 0.024, final_limit: 0.020 };
    let mut model = cantilever(MemberVerificationData { steel_deflection: Some(input), ..Default::default() });
    model.project.case_limit_states.insert(0, VerificationLimitState::Service);
    let span = |norm: &dyn NormPlugin| {
        let report = report(&model, norm);
        report.entries.iter().find(|entry| entry.kind == VerificationKind::SteelDeflection).map(|entry| entry.values[2].value)
    };
    close(span(&Ntc2018).expect("checked"), 8.0, 1.0e-12);
    close(span(&SampleCode).expect("checked"), 12.0, 1.0e-12);
    assert_eq!(span(&Eurocode::default()), None);
    assert!(silent(&report(&model, &Eurocode::default()), VerificationKind::SteelDeflection, "deflection of cantilevers"));
}

#[test]
fn the_critical_moment_of_a_beam_is_not_verified_by_a_silent_code() {
    let design = MemberVerificationData { steel_effective_length: Some(4.0), steel_curve: Some(SteelBucklingCurve::C), ..Default::default() };
    let report = report(&cantilever(design), &Eurocode::default());
    assert!(silent(&report, VerificationKind::SteelLateralTorsional, "critical moment of steel beams"), "{:?}", report.not_verified);
}

/// A footing 2×2 m under 100 kN on 2 m of soil with 20 MPa: 25 kPa·2/20 MPa = 2.5 mm, and 1 mm at once.
fn footing(time: f64) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.project.case_limit_states.insert(0, VerificationLimitState::Service);
    model.sections.push(Section::rectangular("Footing", 2.0, 2.0));
    node(&mut model, [0.0; 3], Support::FIXED);
    node(&mut model, [0.0, 0.0, 0.6], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.members[0].kind = MemberKind::Foundation;
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(0.0, 0.0, -1.0e5), moment: V3::ZERO });
    let soil = FoundationSoilVerificationData {
        depth: 1.0,
        surcharge: 0.0,
        shape_factors: [1.0; 3],
        settlement_limit: 0.025,
        time,
        instantaneous_settlement: 0.001,
        differential_limit: 0.001,
        base_friction_angle: 0.0,
    };
    let foundation = FoundationVerificationData { width: 2.0, length: 2.0, capacity_pressure: 5.0e5 };
    model.member_verification.insert(0, MemberVerificationData { foundation: Some(foundation), foundation_soil: Some(soil), ..Default::default() });
    let layer = SoilLayer { thickness: 2.0, unit_weight: 18.0e3, effective_unit_weight: 18.0e3, oedometric_modulus: 20.0e6, ..Default::default() };
    model.project.stratigraphies = vec![Stratigraphy { layers: vec![layer], ..Default::default() }];
    model
}

const YEAR: f64 = 31_557_600.0;

#[test]
fn the_growth_of_a_settlement_is_that_of_the_code() {
    let settlement = |norm: &dyn NormPlugin| {
        let report = report(&footing(YEAR), norm);
        report.entries.iter().find(|entry| entry.kind == VerificationKind::FoundationSettlement).map(|entry| entry.values[0].value)
    };
    // One year: 1 + 2.5·(1 + 0.2·log10(10)) = 4 mm; the sample doubles the layers, 1 + 2.5·2 = 6 mm.
    close(settlement(&Ntc2018).expect("checked"), 0.004, 1.0e-9);
    close(settlement(&SampleCode).expect("checked"), 0.006, 1.0e-9);
    assert_eq!(settlement(&Eurocode::default()), None);
    let refused = report(&footing(YEAR), &Eurocode::default());
    assert!(silent(&refused, VerificationKind::FoundationSettlement, "settlement of foundations in time"));
    assert!(refused.not_verified.iter().all(|check| check.kind != VerificationKind::FoundationPressure), "{:?}", refused.not_verified);
}

#[test]
fn a_time_before_the_first_of_the_code_leaves_the_settlement_open() {
    let report = report(&footing(0.05 * YEAR), &Ntc2018);
    assert!(report.entries.iter().all(|entry| entry.kind != VerificationKind::FoundationSettlement));
    assert!(report.not_verified.iter().any(|check| check.reason.message().contains("years")), "{:?}", report.not_verified);
}

#[test]
fn the_shear_of_a_steel_member_is_measured_on_the_strength_of_the_code() {
    let model = cantilever(MemberVerificationData::default());
    let ratio = |norm: &dyn NormPlugin| {
        let report = report(&model, norm);
        let entry = report.entries.iter().find(|entry| entry.kind == VerificationKind::SteelPlastic).unwrap_or_else(|| panic!("{:?}", report.not_verified));
        entry.values.iter().find(|value| value.label == "Rapporto di taglio [-]").expect("ratio").value
    };
    // fy/√3 against fy/2.
    close(ratio(&OtherMembers) / ratio(&Ntc2018), 2.0 / 3.0_f64.sqrt(), 1.0e-12);
}
