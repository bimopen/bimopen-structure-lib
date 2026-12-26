// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Inverted pendulums of steel: NTC 2018 §7.5.2.1 d) and EN 1998-1 §6.9, by hand.
#[path = "common/braced.rs"]
mod braced;
#[path = "common/buildings.rs"]
mod buildings;
#[path = "common/code.rs"]
#[allow(dead_code)]
mod code;

use bimopen_structure::{AnalysisModel, SeismicMethod, SteelJoint, VerificationEntry, VerificationKind, VerificationReport, verify_all};
use bimopen_structure_norm_api::{CapacityDesignRules, NormPlugin, PendulumShape};
use bimopen_structure_norm_eurocode::Eurocode;
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use buildings::all;

const KIND: VerificationKind = VerificationKind::SteelPendulum;

fn verified(model: &AnalysisModel, norm: &dyn NormPlugin) -> VerificationReport {
    verify_all(model, &all(model), norm).expect("verified")
}

fn worst<'a>(report: &'a VerificationReport, kind: VerificationKind, formula: &str) -> &'a VerificationEntry {
    let entries = report.entries.iter().filter(|entry| entry.kind == kind && entry.formula.contains(formula));
    entries.max_by(|a, b| a.utilization.total_cmp(&b.utilization)).unwrap_or_else(|| panic!("{formula}: {:?}", open(report, kind)))
}

fn open(report: &VerificationReport, kind: VerificationKind) -> Vec<String> {
    let mut reasons: Vec<_> = report.not_verified.iter().filter(|open| open.kind == kind).map(|open| open.reason.message()).collect();
    reasons.sort();
    reasons.dedup();
    reasons
}

#[track_caller]
fn close(actual: f64, expected: f64) {
    assert!((actual / expected - 1.0).abs() < 2.0e-3, "{actual} for {expected}");
}

/// q = 2.5 over 2.0. Tube 300 × 20: Mpl,Rd = 1.57067e-3·235/1.05 = 351.53 kN·m, less 100/3937.5 of it: 342.60, and 1.375 times it at the joint, 471.08 of 500.
#[test]
fn a_held_column_is_an_inverted_pendulum() {
    let (mut model, column) = braced::cantilever(false);
    assert!(open(&verified(&model, &Ntc2018), KIND).iter().any(|reason| reason.contains("fattore di comportamento")));
    (model.project.qx, model.project.qy) = (2.5, 2.5);
    assert!(open(&verified(&model, &Ntc2018), VerificationKind::SteelColumnBase).iter().any(|reason| reason.contains("colonna-fondazione")));
    let joint = SteelJoint { moment: Some(500.0e3), ..Default::default() };
    model.member_verification.get_mut(&column).expect("data").steel_joints[0] = Some(joint);
    let report = verified(&model, &Ntc2018);
    let factor = worst(&report, KIND, "fattore di comportamento in direzione X");
    close(factor.utilization, 1.25);
    assert!(!factor.satisfied);
    close(worst(&report, VerificationKind::SteelColumnBase, "").utilization, 471.08 / 500.0);
    // The code has no rule for its columns, and nothing bounds their slenderness.
    let reasons = open(&report, KIND);
    assert!(reasons.len() == 1 && reasons[0].contains("NTC 2018 §7.5 has no rule"), "{reasons:?}");
    // The plane of the column alone is free.
    assert!(report.entries.iter().all(|entry| !entry.formula.contains("direzione Y")));
}

/// 6/π·√(17592.9·235/(210000·1.73296e8)) = 0.64373 over 1.5 and over 1.2; q over 2.0 and over 1.6·1.1.
#[test]
fn each_code_bounds_the_columns_of_a_pendulum() {
    let (mut model, _) = braced::cantilever(false);
    (model.project.qx, model.project.qy) = (2.5, 2.5);
    let eurocode = verified(&model, &Eurocode::default());
    close(worst(&eurocode, KIND, "snellezza").utilization, 0.64373 / 1.5);
    close(worst(&eurocode, KIND, "fattore di comportamento").utilization, 1.25);
    let reasons = open(&eurocode, KIND);
    assert!(reasons.iter().any(|reason| reason.contains("§6.9(2)")) && reasons.iter().any(|reason| reason.contains("θ dei piani")), "{reasons:?}");
    let sample = verified(&model, &SampleCode);
    close(worst(&sample, KIND, "snellezza").utilization, 0.64373 / 1.2);
    close(worst(&sample, KIND, "fattore di comportamento").utilization, 2.5 / 1.76);
    // Nothing says whether the irregular code knows of pendulums.
    let silent = verified(&model, &code::Irregular(None));
    assert!(silent.entries.iter().all(|entry| entry.kind != KIND));
    assert!(open(&silent, KIND).iter().any(|reason| reason.contains("inverted pendulums of steel")), "{:?}", open(&silent, KIND));
}

/// 3EI/h³ = 4.0436 MN/m under 200 kN: θ = 200/(4043.6·3) = 0.016487 for q = 1, T = 0.446 s under TC = 0.5 and μd = 1 + 3·0.5/0.446 = 4.362: 0.0719 of 0.20.
/// The q of the spectrum is 4.
#[test]
fn the_second_order_of_a_pendulum_has_its_own_limit() {
    let (model, _) = braced::cantilever(true);
    let report = braced::shaken(&model, SeismicMethod::Spectrum, &Eurocode::default());
    let theta = worst(&report, KIND, "secondo ordine").utilization;
    assert!((theta / 0.3596 - 1.0).abs() < 3.0e-2, "{theta}");
    close(worst(&report, KIND, "fattore di comportamento").utilization, 2.0);
}

/// One storey, two columns tied along the only way they can go, and little axial force: NTC 2018 takes them as a frame, that yields at its feet.
/// EN 1998-1 counts the columns that resist, and there is one.
#[test]
fn tied_columns_of_one_storey_are_a_frame() {
    let (mut model, _) = braced::cantilever(true);
    (model.project.qx, model.project.qy) = (2.5, 2.5);
    let frame = verified(&model, &Ntc2018);
    assert!(frame.entries.iter().all(|entry| entry.kind != KIND) && open(&frame, KIND).is_empty(), "{:?}", open(&frame, KIND));
    assert!(!open(&frame, VerificationKind::SteelColumnBase).is_empty());
    close(worst(&verified(&model, &Eurocode::default()), KIND, "fattore di comportamento").utilization, 1.25);
}

/// All the mass at the top of a frame of one storey on two columns that nothing ties across its plane, which cannot go there: a frame. On top of
/// two braced storeys: called a pendulum by NTC 2018, in a note, with the checks of its bracings.
#[test]
fn a_heavy_top_is_said_where_the_bracings_are_checked() {
    let notes = |model: &AnalysisModel| {
        let report = verified(model, &Ntc2018);
        assert!(report.entries.iter().all(|entry| entry.kind != KIND));
        report.notes.iter().filter(|note| note.kind == KIND).count()
    };
    assert_eq!(notes(&braced::portal(false).model), 0);
    assert_eq!(notes(&braced::storeys(2).model), 1);
}

/// 0.49 and 0.50 of the mass on top of two storeys; one storey that is tied, up to 0.3 of the plastic axial force.
#[test]
fn what_is_a_pendulum() {
    let frame = PendulumShape { top_mass: Some(0.5), feet_alone: false, storeys: 2, columns: 4, columns_in_plane: 2, tied: true, axial_ratio: 0.3 };
    let ntc = |shape: PendulumShape| Ntc2018.steel_pendulum(&shape).expect("§7.5.2.1");
    assert!(ntc(frame) && !ntc(PendulumShape { top_mass: Some(0.49), ..frame }) && !ntc(PendulumShape { top_mass: None, ..frame }));
    let low = PendulumShape { storeys: 1, ..frame };
    assert!(!ntc(low) && ntc(PendulumShape { tied: false, ..low }) && ntc(PendulumShape { columns: 1, ..low }));
    assert!(ntc(PendulumShape { axial_ratio: 0.301, ..low }) && ntc(PendulumShape { top_mass: None, feet_alone: true, ..frame }));
    let eurocode = |shape: PendulumShape| Eurocode::default().steel_pendulum(&shape).expect("§6.3.1");
    assert!(eurocode(frame) && !eurocode(PendulumShape { axial_ratio: 0.299, ..frame }));
    assert!(eurocode(PendulumShape { axial_ratio: 0.1, columns_in_plane: 1, ..frame }));
}

#[test]
fn a_structure_that_does_not_dissipate_is_no_pendulum() {
    let (mut model, _) = braced::cantilever(false);
    model.project.non_dissipative = true;
    let report = verified(&model, &Ntc2018);
    assert!(report.entries.iter().all(|entry| entry.kind != KIND) && open(&report, KIND).is_empty());
}
