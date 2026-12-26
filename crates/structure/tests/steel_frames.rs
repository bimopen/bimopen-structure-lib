// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Moment-resisting steel frames: NTC 2018 §7.5.4, by hand.
#[path = "common/braced.rs"]
mod braced;
#[path = "common/buildings.rs"]
mod buildings;
#[path = "common/code.rs"]
mod code;
#[path = "common/other_code.rs"]
mod other_code;

use bimopen_structure::{
    AnalysisModel, SeismicMethod, SteelDuctilityClass, SteelDuctilityInput, SteelJoint, SteelJointPlates, VerificationCase, VerificationEntry,
    VerificationKind, VerificationReport, verify_all,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use braced::{FRAME_KINDS, Portal, portal};
use buildings::all;

fn verified(model: &AnalysisModel, norm: &dyn NormPlugin) -> VerificationReport {
    verify_all(model, &all(model), norm).expect("verified")
}

/// In the combination with the earthquake along X, those whose formula has `formula`.
fn of<'a>(report: &'a VerificationReport, member: usize, kind: VerificationKind, formula: &str) -> Vec<&'a VerificationEntry> {
    let asked = |entry: &&VerificationEntry| entry.member == member && entry.kind == kind && entry.case == VerificationCase::Combination(1);
    report.entries.iter().filter(asked).filter(|entry| entry.formula.contains(formula)).collect()
}

fn worst(report: &VerificationReport, member: usize, kind: VerificationKind, formula: &str) -> f64 {
    let entries = of(report, member, kind, formula);
    assert!(!entries.is_empty(), "{kind:?} {formula} of {member}: {:?}", open(report, kind));
    entries.iter().map(|entry| entry.utilization).fold(0.0, f64::max)
}

fn open(report: &VerificationReport, kind: VerificationKind) -> Vec<String> {
    let mut reasons: Vec<_> = report.not_verified.iter().filter(|open| open.kind == kind).map(|open| open.reason.message()).collect();
    reasons.sort();
    reasons.dedup();
    reasons
}

/// The column that is pushed takes 0.3 % more than the half, the beam being shorter under its axial force.
#[track_caller]
fn close(actual: f64, expected: f64) {
    assert!((actual / expected - 1.0).abs() < 5.0e-3, "{actual} for {expected}");
}

/// Each foot takes half of the push, so the corners have 20·3/2 = 30 kN·m from G and 60·3/2 = 90 from E.
/// I 300 × 150: Wpl = 602.10 cm³, Mpl,Rd = 134.755 kN·m: 120/134.755 = 0.89050 beside N = 40/1161.1 = 0.0344 (0.15).
/// Shear between the faces of the columns: 2·30/6 + 2·134.755/5.7 = 57.28 kN over 265.41 = 0.2158, and 0.4316 of the 0.50.
#[test]
fn the_hinge_of_a_beam_has_its_moment_axial_force_and_shear() {
    let Portal { model, beam, .. } = portal(false);
    let report = verified(&model, &Ntc2018);
    let ends = of(&report, beam, VerificationKind::SteelFrameBeam, "cerniera della trave");
    assert_eq!(ends.iter().map(|entry| entry.station).collect::<Vec<_>>(), [0.0, 6.0]);
    for entry in ends {
        close(entry.utilization, 0.89050);
        close(entry.values[1].value, 0.034449);
        close(entry.values[3].value, 0.21582);
    }
}

/// Ω = (134.755 − 30)/90 = 1.16395, 1.1·1.25·Ω = 1.60043. The column on the right has N = 100 + 10 + 1.60043·30 = 158.01 kN,
/// M = 30 + 1.60043·90 = 174.04 kN·m and V = 10 + 1.60043·30 = 58.01 kN. H 300 × 300: Npl,Rd = 3196.4, Mpl,Rd = 400.72, Vpl,Rd = 399.41:
/// 0.04943 + 0.43431 = 0.48374, and 0.14525 of the 0.50 of the shear.
#[test]
fn a_column_is_checked_when_the_first_beam_yields() {
    let Portal { model, columns, .. } = portal(false);
    let report = verified(&model, &Ntc2018);
    close(worst(&report, columns[1], VerificationKind::SteelFrameColumn, "quando le travi si plasticizzano"), 0.48374);
    close(worst(&report, columns[1], VerificationKind::SteelFrameColumn, "taglio della colonna"), 0.29049);
    // The feet are pinned.
    assert!(of(&report, columns[1], VerificationKind::SteelColumnBase, "").is_empty());
    assert_eq!(open(&report, VerificationKind::SteelColumnBase), Vec::<String>::new());
}

/// 1.375·134.755 = 185.29 kN·m, and 10 + 1.375·47.283 = 75.01 kN.
#[test]
fn the_joint_of_a_beam_is_stronger_than_its_hinge() {
    let Portal { mut model, beam, .. } = portal(false);
    let kind = VerificationKind::SteelBeamJoint;
    assert!(open(&verified(&model, &Ntc2018), kind).iter().any(|reason| reason.contains("capacità a flessione del collegamento trave-colonna")));
    let joint = SteelJoint { shear: Some(70.0e3), moment: Some(200.0e3), ..Default::default() };
    model.member_verification.get_mut(&beam).expect("data").steel_joints = [Some(joint); 2];
    let report = verified(&model, &Ntc2018);
    assert_eq!(open(&report, kind), Vec::<String>::new());
    let entries = of(&report, beam, kind, "");
    assert_eq!(entries.iter().map(|entry| entry.satisfied).collect::<Vec<_>>(), [true, false, true, false]);
    close(worst(&report, beam, kind, "flessione"), 185.289 / 200.0);
    close(worst(&report, beam, kind, "taglio"), 75.014 / 70.0);
}

/// 134.755/(0.300 − 0.0107) = 465.80 kN over Vpl,Rd = 399.41 kN of the web of the column: 1.1662. Its 262/11 = 23.8 is far from buckling.
#[test]
fn the_web_of_a_node_bears_the_hinges_of_its_beams() {
    let Portal { mut model, columns, .. } = portal(false);
    let kind = VerificationKind::SteelNodePanel;
    let report = verified(&model, &Ntc2018);
    close(worst(&report, columns[0], kind, ""), 1.16622);
    assert!(of(&report, columns[0], kind, "").iter().all(|entry| !entry.satisfied && entry.station == 3.0));
    model.members[columns[0]].angle = 0.0;
    assert!(open(&verified(&model, &Ntc2018), kind).iter().any(|reason| reason.contains("non ha un pannello d'anima")));
}

/// A plate of 8 mm by 200 on one side: 1600 mm² of 0.5·235/1.05 = 179.05 kN beside the 345.90 of the web; on both sides up to the 11 mm of the web,
/// 246.19 kN: 465.80/592.09. NTC 2018 and the Eurocode at hand give the plates no share: the line stays that of the web and the plates are named.
#[test]
fn the_plates_on_the_web_of_a_node_count_as_the_code_has_them() {
    let kind = VerificationKind::SteelNodePanel;
    let run = |plates: SteelJointPlates, norm: &dyn NormPlugin| {
        let Portal { mut model, beam, columns } = portal(false);
        let joint = SteelJoint { panel_plates: Some(plates), ..Default::default() };
        model.member_verification.get_mut(&beam).expect("data").steel_joints = [Some(joint); 2];
        (verified(&model, norm), columns[0])
    };
    let one = SteelJointPlates { thickness: 0.008, width: 0.2, both_sides: false };
    for (plates, added) in [(one, 179.05), (SteelJointPlates { both_sides: true, ..one }, 246.19)] {
        let (report, column) = run(plates, &other_code::OtherMembers);
        close(worst(&report, column, kind, ""), 465.80 / (345.90 + added));
        close(of(&report, column, kind, "")[0].values[2].value, added * 1.0e3);
    }
    let (report, column) = run(one, &Ntc2018);
    close(worst(&report, column, kind, ""), 1.16622);
    assert!(open(&report, kind).iter().any(|reason| reason.contains("plates on the web panel")), "{:?}", open(&report, kind));
    // Wider than the web between the flanges.
    let (report, _) = run(SteelJointPlates { width: 0.29, ..one }, &other_code::OtherMembers);
    assert!(!open(&report, kind).is_empty());
}

/// The hinge at the foot has Mpl,Rd = 400.72 kN·m, the axial force being small: 1.375·400.72 = 551.00 kN·m for the base.
/// With k = (Ib/6)/(Ic/3) = 0.16536 the corner has 3k/(6k + 1) = 0.24901 of V·h: 7.470 kN·m from G and 22.411 from E, so
/// Ω = (134.755 − 7.470)/22.411 = 5.680, and at the corner 7.470 + 1.375·5.680·22.411 = 182.49 kN·m.
/// V = (400.72 + 182.49)/3 = 194.40 kN over 0.5·399.41.
#[test]
fn a_held_foot_has_its_hinge() {
    let Portal { mut model, columns, .. } = portal(true);
    let kind = VerificationKind::SteelColumnBase;
    assert!(open(&verified(&model, &Ntc2018), kind).iter().any(|reason| reason.contains("collegamento colonna-fondazione")));
    model.member_verification.get_mut(&columns[1]).expect("data").steel_joints[0] = Some(SteelJoint { moment: Some(500.0e3), ..Default::default() });
    let report = verified(&model, &Ntc2018);
    close(worst(&report, columns[1], kind, ""), 550.996 / 500.0);
    let shear = worst(&report, columns[1], VerificationKind::SteelFrameColumn, "taglio della colonna");
    assert!((shear / 0.97344 - 1.0).abs() < 1.0e-2, "{shear}");
}

/// The earthquake that hardly bends a foot asks no more of the column than the hinge: 50 times less leaves the same shear.
#[test]
fn a_small_earthquake_comes_to_the_same_hinge_at_the_foot() {
    let Portal { mut model, columns, .. } = portal(true);
    for load in model.node_loads.iter_mut().filter(|load| load.case == 1) {
        load.force = load.force * 0.02;
    }
    let shear = worst(&verified(&model, &Ntc2018), columns[1], VerificationKind::SteelFrameColumn, "taglio della colonna");
    assert!((shear / 0.97344 - 1.0).abs() < 1.0e-2, "{shear}");
}

/// Ω of the whole moment, 134.755/120 = 1.12296, and 1.2·Ω = 1.34755: V = 10 + 1.34755·30 = 50.43 kN over 0.5/0.57735·399.41 = 345.90 kN,
/// and over 0.8.
#[test]
fn another_code_has_its_own_numbers() {
    let Portal { model, columns, .. } = portal(false);
    let report = verified(&model, &other_code::OtherMembers);
    close(worst(&report, columns[1], VerificationKind::SteelFrameColumn, "taglio della colonna"), 0.18223);
}

#[test]
fn a_code_without_the_rules_leaves_the_checks_open_by_name() {
    let report = verified(&portal(true).model, &code::Irregular(None));
    let expected = [
        "shear of dissipative steel frames",
        "moment of the hinges of steel members",
        "overstrength of dissipative steel",
        "",
        "moment of the hinges of steel members",
    ];
    for (kind, reason) in FRAME_KINDS.into_iter().zip(expected) {
        assert!(kind == VerificationKind::SteelNodePanel || open(&report, kind).iter().any(|open| open.contains(reason)), "{kind:?} {:?}", open(&report, kind));
    }
}

/// The beams in the plane of a bracing are left to it, unless their data call them dissipative; along the other direction they are not.
#[test]
fn the_beams_beside_a_bracing_have_hinges_only_when_asked() {
    let Portal { mut model, beam, .. } = portal(false);
    braced::braced_bay(&mut model);
    let kind = VerificationKind::SteelFrameBeam;
    assert!(of(&verified(&model, &Ntc2018), beam, kind, "").is_empty());
    let ductility =
        SteelDuctilityInput { axial_demand: 0.0, axial_capacity: 1.0, section_class: 1, ductility_class: SteelDuctilityClass::B, q0: 4.0, bracing: None };
    model.member_verification.get_mut(&beam).expect("data").steel_ductility = Some(ductility);
    assert!(!of(&verified(&model, &Ntc2018), beam, kind, "").is_empty());
}

/// The spectrum and the lateral forces reach the same mechanism: whatever the size of the earthquake, the first hinge has 134.755 kN·m.
/// The column on the right has then M = 30 + 1.375·104.755 = 174.04 kN·m; its axial force moves by the vertical part of the modes.
#[test]
fn the_seismic_analyses_grow_to_the_same_mechanism() {
    let Portal { model, columns, .. } = portal(false);
    for method in [SeismicMethod::Spectrum, SeismicMethod::LateralForces] {
        let report = braced::shaken(&model, method, &Ntc2018);
        let entries = report.entries.iter().filter(|entry| entry.member == columns[1] && entry.kind == VerificationKind::SteelFrameColumn);
        let resistance = entries.filter(|entry| entry.formula.contains("colonna quando")).map(|entry| entry.utilization).fold(0.0, f64::max);
        assert!((resistance / 0.48374 - 1.0).abs() < 1.0e-2, "{method:?} {resistance}");
    }
}

/// A structure that does not dissipate owes none of it.
#[test]
fn a_structure_that_does_not_dissipate_has_none_of_these_checks() {
    let Portal { mut model, .. } = portal(true);
    model.project.non_dissipative = true;
    let report = verified(&model, &Ntc2018);
    for kind in FRAME_KINDS {
        assert!(report.entries.iter().all(|entry| entry.kind != kind) && open(&report, kind).is_empty(), "{kind:?}");
    }
}

/// Along X Ω = (134.755 − 30)/90 = 1.16394; along Y half of the earthquake gives twice as much. The utilizations stay those of the least.
#[test]
fn the_overstrengths_of_the_two_directions_are_told_when_they_are_apart() {
    let said = |share: f64| {
        let Portal { mut model, beam, columns } = portal(false);
        let alone = verified(&model, &Ntc2018);
        let members = model.members.len();
        braced::turned(&mut model, share);
        let report = verified(&model, &Ntc2018);
        let kind = VerificationKind::SteelFrameColumn;
        for column in columns {
            close(worst(&report, column, kind, "travi si plasticizzano"), worst(&alone, column, kind, "travi si plasticizzano"));
        }
        let amplified = |column: usize| of(&report, column, kind, "travi si plasticizzano")[0].values[1].value;
        close(amplified(columns[0]), amplified(columns[0] + members));
        let notes: Vec<_> = report.notes.iter().filter(|note| note.message.contains("in direzione")).cloned().collect();
        assert!(notes.iter().all(|note| note.member == Some(beam + members) && note.kind == kind));
        notes.into_iter().map(|note| note.message).collect::<Vec<_>>()
    };
    let notes = said(0.5);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].starts_with("Ω minimo 1.16 in direzione X e 2.32 in direzione Y"), "{notes:?}");
    // 11 % is not worth a word.
    assert!(said(0.9).is_empty());
}

/// The columns as the beam, I 300 × 150: 30 + 1.375·1.16394·90 = 174.04 kN·m would be asked of their tops, that have 134.755 beside N/Npl = 0.136,
/// under 0.62 of it. The hinge is let form there: V = 134.755/3 = 44.918 kN over 265.41 = 0.16924. On the
/// left, 0.3 m under it, 0.9 and N/Npl = 42.1/1161.1; the column on the right buckles with 158 kN. The sample code wants the beams to yield
/// also in a building of one storey.
#[test]
fn a_column_of_the_last_storey_may_yield_at_its_top() {
    let Portal { mut model, columns, .. } = portal(false);
    for column in columns {
        model.members[column].section = 2;
    }
    let kind = VerificationKind::SteelFrameColumn;
    let report = verified(&model, &Ntc2018);
    for column in columns {
        let row = of(&report, column, kind, "travi si plasticizzano").into_iter().find(|entry| !entry.formula.contains("taglio")).expect("column");
        let hinge = row.values.iter().find(|value| value.label.starts_with("Momento alla cerniera della sommità")).expect("hinge");
        close(hinge.value, 134.755e3);
        close(of(&report, column, kind, "taglio della colonna")[0].values[0].value, 0.16924);
        assert_eq!(of(&report, column, kind, "").iter().filter(|entry| !entry.satisfied).count(), usize::from(column == columns[1]));
    }
    close(worst(&report, columns[0], kind, "quando le travi"), 0.93623);
    let sample = verified(&model, &SampleCode);
    let told = |entry: &VerificationEntry| entry.values.iter().any(|value| value.label.contains("sommità"));
    assert!(sample.entries.iter().all(|entry| !told(entry)));
    // The columns of the portal are stronger than its beam and need none.
    assert!(verified(&portal(false).model, &Ntc2018).entries.iter().all(|entry| !told(entry)));
}

/// By EN 1998-1 the joint of the beam bears 1.375·134.755 = 185.29 kN·m, the columns grow with Ω = 134.755/120 and their
/// resistance, of EN 1993, is not in the module; nothing passes for it.
#[test]
fn the_eurocode_says_what_it_takes_from_the_text_it_does_not_have() {
    let Portal { mut model, beam, columns } = portal(false);
    let joint = SteelJoint { moment: Some(200.0e3), shear: Some(200.0e3), ..Default::default() };
    let data = model.member_verification.get_mut(&beam).expect("data");
    // The class of the section is of EN 1993: its modulus is given.
    (data.steel_joints, data.steel_plastic_modulus_y) = ([Some(joint); 2], Some(134.755e3 * 1.05 / 235.0e6));
    let report = verified(&model, &bimopen_structure_norm_eurocode::Eurocode::default());
    close(worst(&report, beam, VerificationKind::SteelBeamJoint, "capacità a flessione"), 185.29 / 200.0);
    assert!(of(&report, columns[0], VerificationKind::SteelFrameColumn, "").is_empty());
    let reasons = open(&report, VerificationKind::SteelFrameColumn);
    assert!(!reasons.is_empty() && reasons.iter().all(|reason| !reason.contains("overstrength")), "{reasons:?}");
}
