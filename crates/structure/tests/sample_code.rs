// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Whole buildings checked by a code of invented numbers: its numbers are in the report, and nothing fills its silences.
#[path = "common/buildings.rs"]
mod buildings;

use bimopen_structure::{AnalysisModel, UnverifiedReason, VerificationKind, VerificationReport, verify_all};
use bimopen_structure_norm_sample::SampleCode;

fn report(model: &AnalysisModel) -> VerificationReport {
    verify_all(model, &buildings::all(model), &SampleCode).expect("report")
}

fn checked(report: &VerificationReport) -> Vec<VerificationKind> {
    let mut kinds: Vec<_> = report.entries.iter().map(|entry| entry.kind).collect();
    kinds.sort_by_key(|kind| format!("{kind:?}"));
    kinds.dedup();
    kinds
}

/// Whether a check is open because the code does not cover `subject`.
fn silent(report: &VerificationReport, kind: VerificationKind, subject: &str) -> bool {
    let refusal = format!("not covered by the code: {subject}");
    report.not_verified.iter().any(|check| check.kind == kind && matches!(&check.reason, UnverifiedReason::Refused { message } if message.ends_with(&refusal)))
}

#[test]
fn the_numbers_and_the_clauses_of_the_report_are_those_of_the_code() {
    let building = buildings::concrete();
    let report = report(&building.model);
    let beam = building.beams[0][0][0];
    let detail = report.entries.iter().find(|entry| entry.kind == VerificationKind::RcDetailing && entry.member == beam).expect("checked");
    // Sample 5.2: 0.004·0.30·0.456 m² over 4 φ16.
    let expected = 0.004 * 0.30 * 0.456 / (4.0 * std::f64::consts::PI * 0.016_f64.powi(2) / 4.0);
    assert!(detail.formula.ends_with("Sample 5.2") && (detail.utilization - expected).abs() < 1.0e-9, "{} {}", detail.formula, detail.utilization);
    let mut drifts = report.entries.iter().filter(|entry| entry.kind == VerificationKind::GlobalDrift).peekable();
    assert!(drifts.peek().is_some() && drifts.all(|entry| entry.values.iter().any(|value| value.value == 0.02)));
}

/// What is checked is mechanics, data of the project or a rule of the code; each subject that it leaves out is open by name.
#[test]
fn the_subjects_left_out_are_not_verified() {
    use VerificationKind::*;
    let concrete = report(&buildings::concrete().model);
    assert_eq!(checked(&concrete), [Durability, FoundationBearing, FoundationEffective, FoundationPressure, GlobalDrift, RcDetailing, RcFlexure]);
    // The bending asked at the foot of the columns is a rule of capacity design, not mechanics.
    assert!(concrete.entries.iter().all(|entry| entry.kind != RcFlexure || entry.formula == "N–M: domanda/capacità"));
    for (kind, subject) in [
        (RcFlexure, "bending at the foot of the concrete columns"),
        (RcShear, "shear of reinforced concrete with stirrups"),
        (RcSeismicAxial, "seismic axial force of concrete columns and walls"),
        (RcDetailing, "dissipative zones of a concrete column"),
        (RcFlexure, "least eccentricity of a concrete column"),
        (FoundationOverturning, "resistance of foundations"),
    ] {
        assert!(silent(&concrete, kind, subject), "{kind:?}: {:?}", concrete.not_verified);
    }
    let house = report(&buildings::house().model);
    assert_eq!(checked(&house), [Durability, RcDetailing, RcFlexure, TimberCombined]);
    for (kind, subject) in [
        (MasonryResistance, "eccentricity of the load on a masonry wall"),
        (MasonryInPlane, "bending of a masonry wall in its plane"),
        (TimberShearTorsion, "cracks of a timber section in shear"),
    ] {
        assert!(silent(&house, kind, subject), "{kind:?}: {:?}", house.not_verified);
    }
    let shed = report(&buildings::shed().model);
    assert_eq!(checked(&shed), [FoundationBearing, FoundationEffective, FoundationPressure]);
    for (kind, subject) in [
        (SteelElastic, "classes of steel sections"),
        (SteelElastic, "stresses in steel"),
        (SteelBeamColumn, "buckling of a steel column"),
        (SteelLateralTorsional, "lateral buckling of steel beams"),
    ] {
        assert!(silent(&shed, kind, subject), "{kind:?}: {:?}", shed.not_verified);
    }
}
