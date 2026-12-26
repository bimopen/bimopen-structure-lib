// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A square footing of 2 m under a reaction written by hand: sign, sliding, overturning, offset.
#[path = "common/code.rs"]
mod code;
mod common;

use bimopen_structure::{
    AnalysisModel, FoundationSoilVerificationData, FoundationVerificationData, NodeFoundationData, Results, Settings, SoilLayer, Stratigraphy, Support,
    VerificationEntry, VerificationKind, VerificationReport, verify,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{close, node};

fn report(reaction: [f64; 6], friction: f64, offset: [f64; 2]) -> VerificationReport {
    report_by(&Ntc2018, reaction, friction, offset)
}

fn report_by(norm: &dyn NormPlugin, reaction: [f64; 6], friction: f64, offset: [f64; 2]) -> VerificationReport {
    let mut model = AnalysisModel::default();
    let foot = node(&mut model, [0.0; 3], Support::FIXED);
    model.project.stratigraphies = vec![Stratigraphy {
        layers: vec![SoilLayer {
            thickness: 5.0,
            unit_weight: 18_000.0,
            effective_unit_weight: 18_000.0,
            friction_angle: 30.0_f64.to_radians(),
            oedometric_modulus: 20.0e6,
            ..Default::default()
        }],
        ..Default::default()
    }];
    let mut soil = FoundationSoilVerificationData { depth: 1.0, shape_factors: [1.0; 3], settlement_limit: 0.025, ..Default::default() };
    soil.base_friction_angle = friction;
    model.node_foundations.insert(
        foot,
        NodeFoundationData {
            offset,
            verification: Some(FoundationVerificationData { width: 2.0, length: 2.0, capacity_pressure: 300_000.0 }),
            soil_verification: Some(soil),
            ..Default::default()
        },
    );
    let results =
        Results { case: 0, displacements: vec![[0.0; 6]], reactions: vec![reaction], members: Vec::new(), shells: Vec::new(), relative_residual: 0.0 };
    verify(&model, &results, &Settings::default(), norm).expect("footing report")
}

fn entry(report: &VerificationReport, kind: VerificationKind) -> &VerificationEntry {
    report.entries.iter().find(|entry| entry.kind == kind).expect("entry")
}

#[test]
fn a_pull_on_the_ground_is_uplift_and_not_pressure() {
    let report = report([0.0, 0.0, -100_000.0, 0.0, 0.0, 0.0], 0.4, [0.0; 2]);
    assert_eq!(report.entries.len(), 1);
    let uplift = entry(&report, VerificationKind::FoundationPressure);
    assert!(!uplift.satisfied && uplift.utilization.is_infinite());
    close(uplift.values[0].value, 100_000.0, 1.0e-12);
}

#[test]
fn sliding_compares_the_horizontal_force_with_the_friction_of_the_standard() {
    // H = √(30² + 40²) = 50 kN; N·tan δ/1.1 = 200·0.5/1.1 = 90.909 kN; ratio 0.55 (NTC 2018 Tab. 6.4.I).
    let angle = 0.5_f64.atan();
    let sliding = report([30_000.0, 40_000.0, 200_000.0, 0.0, 0.0, 0.0], angle, [0.0; 2]);
    let check = entry(&sliding, VerificationKind::FoundationSliding);
    close(check.utilization, 0.55, 1.0e-12);
    assert!(check.satisfied);
    // Half the vertical force: ratio 1.10.
    let failed = report([30_000.0, 40_000.0, 100_000.0, 0.0, 0.0, 0.0], angle, [0.0; 2]);
    let check = entry(&failed, VerificationKind::FoundationSliding);
    close(check.utilization, 1.10, 1.0e-12);
    assert!(!check.satisfied);
    // Without the angle the check is declared, not skipped.
    let unknown = report([30_000.0, 40_000.0, 200_000.0, 0.0, 0.0, 0.0], 0.0, [0.0; 2]);
    assert!(unknown.not_verified.iter().any(|check| check.kind == VerificationKind::FoundationSliding && check.node == Some(0)));
    assert!(!unknown.satisfied());
}

#[test]
fn overturning_compares_the_moments_about_the_edge() {
    // Stabilising N·B/2 = 200 kN·m; overturning 50 and 250 kN·m.
    let stable = report([0.0, 0.0, 200_000.0, 0.0, 50_000.0, 0.0], 0.4, [0.0; 2]);
    close(entry(&stable, VerificationKind::FoundationOverturning).utilization, 0.25, 1.0e-12);
    let falling = report([0.0, 0.0, 200_000.0, 0.0, 250_000.0, 0.0], 0.4, [0.0; 2]);
    let check = entry(&falling, VerificationKind::FoundationOverturning);
    close(check.utilization, 1.25, 1.0e-12);
    assert!(!check.satisfied);
}

#[test]
fn the_offset_of_the_footing_moves_the_reaction_from_its_centre() {
    // The node stands 0.25 m short of the centre along x: the resultant is 0.25 m on the other side,
    // σ = N/A·(1 ± 6e/B) = 50 kPa·(1 ± 0.75).
    let report = report([0.0, 0.0, 200_000.0, 0.0, 0.0, 0.0], 0.4, [0.25, 0.0]);
    let pressure = entry(&report, VerificationKind::FoundationPressure);
    close(pressure.values[1].value, 87_500.0, 1.0e-12);
    close(pressure.values[2].value, 12_500.0, 1.0e-12);
    // A moment that brings the resultant back under the centre: p × R = (0, −0.25·200, 0) kN·m.
    let centred = self::report([0.0, 0.0, 200_000.0, 0.0, -50_000.0, 0.0], 0.4, [0.25, 0.0]);
    close(entry(&centred, VerificationKind::FoundationPressure).values[1].value, 50_000.0, 1.0e-12);
}

#[test]
fn a_code_without_rules_on_foundations_leaves_the_overturning_not_verified() {
    let report = report_by(&code::Irregular(None), [0.0, 0.0, 200_000.0, 0.0, 50_000.0, 0.0], 0.4, [0.0; 2]);
    assert!(report.entries.iter().all(|entry| entry.kind != VerificationKind::FoundationOverturning));
    let silent = report.not_verified.iter().find(|check| check.kind == VerificationKind::FoundationOverturning).expect("named");
    assert!(silent.reason.message().ends_with("not covered by the code: resistance of foundations"), "{}", silent.reason.message());
}
