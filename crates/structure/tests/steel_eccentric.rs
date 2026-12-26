// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Eccentric bracings: NTC 2018 §7.5.6, by hand.
#[path = "common/braced.rs"]
mod braced;
#[path = "common/buildings.rs"]
mod buildings;
#[path = "common/code.rs"]
mod code;
#[path = "common/other_code.rs"]
mod other_code;

use bimopen_structure::{
    AnalysisModel, Section, SeismicMethod, SteelJoint, SteelLinkMiddleStiffeners, SteelLinkStiffeners, V3, VerificationCase, VerificationEntry,
    VerificationKind, VerificationReport, verify_all,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_eurocode::Eurocode;
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use braced::{Eccentric, KINDS, LINK_KINDS, eccentric};
use buildings::{all, push};

fn verified(model: &AnalysisModel, norm: &dyn NormPlugin) -> VerificationReport {
    verify_all(model, &all(model), norm).expect("verified")
}

fn of(report: &VerificationReport, member: usize, kind: VerificationKind) -> Vec<&VerificationEntry> {
    report.entries.iter().filter(|entry| entry.member == member && entry.kind == kind).collect()
}

/// In the combination with the earthquake along X.
fn shaken(report: &VerificationReport, member: usize, kind: VerificationKind) -> Vec<&VerificationEntry> {
    let entries: Vec<_> = of(report, member, kind).into_iter().filter(|entry| entry.case == VerificationCase::Combination(1)).collect();
    assert!(!entries.is_empty(), "{kind:?} of {member}: {:?}", open(report, kind));
    entries
}

fn worst(report: &VerificationReport, member: usize, kind: VerificationKind) -> f64 {
    shaken(report, member, kind).iter().map(|entry| entry.utilization).fold(0.0, f64::max)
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

/// The columns shorten by 0.08 mm under G and bend the link by 0.41 kN·m, that the hand leaves out beside 30.
#[track_caller]
fn close_beside_gravity(actual: f64, expected: f64) {
    assert!((actual / expected - 1.0).abs() < 1.5e-2, "{actual} for {expected}");
}

/// The two ends are bent as much, one up and one down: α = 1, so the link of 1 m lies between 0.8·2·0.39155 = 0.62648 and 1.5·2·0.39155 = 1.17465 m
/// and its limit is 0.08 − 0.06·(1 − 0.62648)/0.54817 = 0.03912 rad.
#[test]
fn the_end_moments_of_a_link_enter_without_their_signs() {
    let Eccentric { model, link, .. } = eccentric(1.0);
    let report = verified(&model, &Ntc2018);
    let rotation = of(&report, link, VerificationKind::SteelLinkRotation).into_iter().find(|entry| entry.case == VerificationCase::LoadCase(1));
    close(rotation.expect("rotation").values[1].value, 0.03912);
}

/// The analysis gives the same θ to both: 5·4 − 4 = 16 times it by NTC 2018, and 3 times it with 0.001 rad more by the other code.
#[test]
fn another_code_asks_another_rotation_of_a_link() {
    let Eccentric { mut model, link, .. } = eccentric(1.0);
    (model.project.qx, model.project.qy) = (4.0, 4.0);
    let rotation = |norm: &dyn NormPlugin| shaken(&verified(&model, norm), link, VerificationKind::SteelLinkRotation)[0].values[0].value;
    close(rotation(&other_code::OtherMembers), 3.0 * rotation(&Ntc2018) / 16.0 + 0.001);
}

/// Ml,Rd = 103.921 kN·m and Vl,Rd = 265.415 kN; V = 60 kN, M = 30 kN·m at both ends: 0.22606 and 0.28868.
#[test]
fn a_link_bears_its_shear_and_its_bending() {
    let Eccentric { model, link, .. } = eccentric(1.0);
    let report = verified(&model, &Ntc2018);
    let entries = shaken(&report, link, VerificationKind::SteelLinkResistance);
    assert_eq!(entries.iter().map(|entry| entry.station).collect::<Vec<_>>(), [0.0, 1.0]);
    for entry in entries {
        close(entry.values[1].value, 0.22606);
        close_beside_gravity(entry.utilization, 0.28868);
    }
}

/// Its resistance asks only for the forces of the combination, whichever part of them is the earthquake.
#[test]
fn a_link_is_checked_also_where_the_earthquake_is_not_told_apart() {
    let Eccentric { mut model, link, .. } = eccentric(1.0);
    model.project.seismic_analysis = None;
    let report = verified(&model, &Ntc2018);
    close_beside_gravity(worst(&report, link, VerificationKind::SteelLinkResistance), 0.28868);
    assert!(open(&report, VerificationKind::SteelLinkFrame).iter().any(|reason| reason.contains("azione sismica non distinta")));
}

/// 400 kN of compression, 0.3445 of the 1161.1 of Npl,Rd: V/(0.22606·√(1 − 0.1187)) and M/(1 − 0.3445), and with R = 400/60·0.3813 = 2.54
/// no length is left by 1.15 − 0.5·R.
#[test]
fn an_axial_force_takes_from_a_link() {
    let Eccentric { mut model, link, .. } = eccentric(1.0);
    push(&mut model, 1, 4, V3::new(400.0e3, 0.0, 0.0));
    push(&mut model, 1, 5, V3::new(-400.0e3, 0.0, 0.0));
    let report = verified(&model, &Ntc2018);
    let entries = shaken(&report, link, VerificationKind::SteelLinkResistance);
    let of = |formula: &str| entries.iter().filter(|entry| entry.formula.contains(formula)).copied().collect::<Vec<_>>();
    let ends = of("taglio e momento");
    assert!((ends[0].values[0].value / 0.3445 - 1.0).abs() < 2.0e-2, "{:?}", ends[0].values);
    let shear = 0.22606 / (1.0 - ends[0].values[0].value.powi(2)).sqrt();
    assert!((ends[0].values[1].value / shear - 1.0).abs() < 5.0e-2, "{:?}", ends[0].values);
    assert!(of("lunghezza").iter().all(|entry| !entry.satisfied) && of("lunghezza").len() == 2);
}

/// Intermediate link: Ω = 1.5·103.921/30 = 5.1961, 1.1·1.25·Ω = 7.1446. Beside it 1.2·60 = 72 kN climb each diagonal: N = 72·3.9051/3 = 93.72,
/// grown 669.6 kN; tube 300 × 20, λ = 0.4190, χ = 0.9477, Nb,Rd = 3731.5: 0.17945. Column on the left: 100 + 7.1446·12 = 185.7 kN over 3828.5: 0.04852.
/// Beam: 7.1446·60 = 428.7 kN with 30 kN·m as they are: λz = 0.7811, χ = 0.8063, 0.4579 + 0.6·30·1.017/(134.755·0.984) = 0.5959.
#[test]
fn what_stands_beside_a_link_carries_its_yielding() {
    let Eccentric { model, beams, columns, braces, link } = eccentric(1.0);
    let report = verified(&model, &Ntc2018);
    let kind = VerificationKind::SteelLinkFrame;
    close_beside_gravity(shaken(&report, braces[1], kind)[0].values[1].value, 7.1446);
    close_beside_gravity(worst(&report, braces[1], kind), 0.17945);
    close_beside_gravity(worst(&report, columns[0], kind), 0.04852);
    close_beside_gravity(worst(&report, beams[1], kind), 0.5959);
    assert!(of(&report, link, kind).is_empty());
    // The diagonals are not those of a concentric bracing.
    for concentric in KINDS {
        assert!(report.entries.iter().all(|entry| entry.kind != concentric) && open(&report, concentric).is_empty(), "{concentric:?}");
    }
}

/// Of 0.5 m, under 0.62648, it yields by shear: Ω = 1.5·265.415/60 = 6.6354.
#[test]
fn the_overstrength_of_a_short_link_is_of_its_shear() {
    let Eccentric { model, link, .. } = eccentric(0.5);
    let homogeneity = verified(&model, &Ntc2018);
    let entry = shaken(&homogeneity, link, VerificationKind::SteelLinkHomogeneity)[0];
    close(entry.values[0].value, 6.6354);
    close(entry.utilization, 0.8);
}

/// The factors given, 1.0 and 2.0, would fail; the only link has its own and nothing to be compared with: 1/1.25.
#[test]
fn the_overstrengths_given_stand_only_where_none_is_computed() {
    let Eccentric { mut model, link, .. } = eccentric(0.5);
    model.member_verification.get_mut(&link).expect("data").steel_overstrength = Some(vec![1.0, 2.0]);
    let kind = VerificationKind::SteelLinkHomogeneity;
    let computed = verified(&model, &Ntc2018);
    let rows = shaken(&computed, link, kind);
    assert_eq!(rows.len(), 1);
    close(rows[0].utilization, 0.8);
    // A load case that nothing says to be the earthquake.
    model.project.seismic_analysis = None;
    let given = verified(&model, &Ntc2018);
    let rows = shaken(&given, link, kind);
    assert!(rows.iter().all(|entry| !entry.satisfied && (entry.values[1].value - 2.0).abs() < 1.0e-12) && !rows.is_empty(), "{rows:?}");
}

/// Long, with α = 0: Ω = 1.5·103.921/60 = 2.5980 and 1.375·2.5980·60 = 214.34 kN of shear at the column; the beam goes on at the other end.
#[test]
fn the_joint_of_a_link_with_a_column_bears_its_yielding() {
    let (mut model, link) = braced::beside_a_column();
    let kind = VerificationKind::SteelLinkJoint;
    assert!(open(&verified(&model, &Ntc2018), kind).iter().any(|reason| reason.contains("capacità a taglio del collegamento del link")));
    let joint = SteelJoint { shear: Some(200.0e3), moment: Some(100.0e3), axial: Some(100.0e3), ..Default::default() };
    model.member_verification.get_mut(&link).expect("data").steel_joints[1] = Some(joint);
    let report = verified(&model, &Ntc2018);
    close(worst(&report, link, kind), 214.34 / 200.0);
    assert!(shaken(&report, link, kind).iter().all(|entry| entry.station == 1.0));
}

/// 10 mm, 150/2 − 7.1 = 67.9 mm, 300 − 21.4 = 278.6 mm, both sides, 225 mm from the end; Ast·fy = 679·235 = 159.565 kN and a quarter.
#[test]
fn the_stiffeners_of_a_link() {
    let (mut model, link) = braced::beside_a_column();
    let kind = VerificationKind::SteelLinkStiffeners;
    assert!(open(&verified(&model, &Ntc2018), kind).iter().any(|reason| reason.contains("irrigidimenti")));
    let right = SteelLinkStiffeners {
        thickness: 0.010,
        width: 0.0679,
        height: 0.2786,
        both_sides: true,
        distance: Some(0.225),
        weld_resistances: Some([159.565e3, 39.892e3]),
        middle: None,
    };
    let utilization = |stiffeners: SteelLinkStiffeners, norm: &dyn NormPlugin| {
        let mut model = model.clone();
        model.member_verification.get_mut(&link).expect("data").steel_link_stiffeners = Some(stiffeners);
        let report = verified(&model, norm);
        let entry = shaken(&report, link, kind)[0];
        (entry.utilization, entry.satisfied)
    };
    let (own, satisfied) = utilization(right, &Ntc2018);
    close(own, 1.0);
    assert!(satisfied);
    for (wrong, expected) in [
        (SteelLinkStiffeners { thickness: 0.008, ..right }, 1.25),
        (SteelLinkStiffeners { width: 0.0485, ..right }, 1.4),
        (SteelLinkStiffeners { height: 0.2229, ..right }, 1.25),
        (SteelLinkStiffeners { both_sides: false, ..right }, 2.0),
        (SteelLinkStiffeners { distance: Some(0.45), ..right }, 2.0),
        (SteelLinkStiffeners { weld_resistances: Some([79.7825e3, 39.892e3]), ..right }, 2.0),
        (SteelLinkStiffeners { weld_resistances: Some([159.565e3, 19.946e3]), ..right }, 2.0),
    ] {
        let (own, satisfied) = utilization(wrong, &Ntc2018);
        close(own, expected);
        assert!(!satisfied);
    }
    // The sample code: half the height, on one side, of 6 mm by a third of the flange, 50/67.9.
    let welded = SteelLinkStiffeners { weld_resistances: Some([159.565e3; 2]), ..right };
    close(utilization(welded, &SampleCode).0, 0.73638);
    model.member_verification.get_mut(&link).expect("data").steel_link_stiffeners = Some(SteelLinkStiffeners { distance: None, ..right });
    assert!(open(&verified(&model, &Ntc2018), kind).iter().any(|reason| reason.contains("distanza degli irrigidimenti")));
}

/// A link of 0.5 m turns by far less than 0.02 rad: every 52·7.1 − 300/5 = 309.2 mm, of 10 mm by 67.9 on one side; 1.25·159.565 = 199.456 kN and a
/// quarter of it to the flanges.
#[test]
fn the_stiffeners_along_a_short_link() {
    let Eccentric { mut model, link, .. } = eccentric(0.5);
    let kind = VerificationKind::SteelLinkStiffeners;
    let middle = SteelLinkMiddleStiffeners {
        thickness: 0.010,
        width: 0.0679,
        height: 0.2786,
        both_sides: false,
        spacing: Some(0.25),
        weld_resistances: Some([199.457e3, 49.865e3]),
    };
    let verify = |model: &mut AnalysisModel, middle: Option<SteelLinkMiddleStiffeners>, norm: &dyn NormPlugin| {
        let ends = SteelLinkStiffeners {
            thickness: 0.010,
            width: 0.0679,
            height: 0.2786,
            both_sides: true,
            distance: None,
            weld_resistances: Some([199.457e3, 49.865e3]),
            middle,
        };
        model.member_verification.get_mut(&link).expect("data").steel_link_stiffeners = Some(ends);
        verified(model, norm)
    };
    // Of an unknown ductility nothing says how much it turns.
    let unknown = verify(&mut model, Some(middle), &Eurocode::default());
    assert_eq!(shaken(&unknown, link, kind).len(), 1);
    assert!(unknown.not_verified.iter().any(|open| open.kind == kind && open.member == Some(link)));
    (model.project.qx, model.project.qy) = (4.0, 4.0);
    let absent = verify(&mut model, None, &Eurocode::default());
    assert!(open(&absent, kind).iter().any(|reason| reason.contains("irrigidimenti intermedi")), "{:?}", open(&absent, kind));
    // A code that has none along the link does not ask for them.
    assert!(open(&verify(&mut model, None, &Ntc2018), kind).is_empty());
    let mut utilization = |middle: SteelLinkMiddleStiffeners, norm: &dyn NormPlugin| {
        let report = verify(&mut model, Some(middle), norm);
        let entry = shaken(&report, link, kind)[1];
        assert!(entry.formula.contains("intermedi"));
        (entry.utilization, entry.satisfied, entry.values.last().expect("interval").value)
    };
    let (own, satisfied, interval) = utilization(middle, &Eurocode::default());
    close(own, 1.0);
    close(interval, 0.25 / 0.3092);
    assert!(satisfied);
    for (wrong, expected) in [
        (SteelLinkMiddleStiffeners { spacing: Some(0.3865), ..middle }, 1.25),
        (SteelLinkMiddleStiffeners { thickness: 0.008, ..middle }, 1.25),
        (SteelLinkMiddleStiffeners { width: 0.0485, ..middle }, 1.4),
        (SteelLinkMiddleStiffeners { height: 0.2229, ..middle }, 1.25),
        (SteelLinkMiddleStiffeners { weld_resistances: Some([99.728e3, 49.865e3]), ..middle }, 2.0),
    ] {
        let (own, satisfied, _) = utilization(wrong, &Eurocode::default());
        close(own, expected);
        assert!(!satisfied);
    }
    // The other code: 300 mm less a tenth and more, by its 0.01 rad and what the link turns.
    let interval = utilization(middle, &SampleCode).2;
    assert!(interval > 0.25 / 0.3 * 1.1 && interval < 0.25 / 0.3 * 2.0, "{interval}");
}

#[test]
fn a_code_without_the_rules_leaves_the_checks_open_by_name() {
    let report = verified(&eccentric(1.0).model, &code::Irregular(None));
    for kind in LINK_KINDS.into_iter().take(5) {
        assert!(open(&report, kind).iter().any(|reason| reason.contains("links of eccentric bracings")), "{kind:?} {:?}", open(&report, kind));
    }
}

/// The flanges of 71.45 mm are 6.68 times their 10.7 mm, within 9; the web of 278.6 is 39.24 times its 7.1, within 72 in bending and in shear: 0.54499.
/// Flanges of 7.5 mm are at 9.53, of the second class, and of 7.0 at 10.21, of the third; a web of 285.0/3.8 = 75 buckles by shear.
#[test]
fn a_short_link_is_plastic_before_its_plates_buckle() {
    let kind = VerificationKind::SteelLinkBuckling;
    let with = |[flange, web]: [f64; 2], length: f64, norm: &dyn NormPlugin| {
        let Eccentric { mut model, link, .. } = eccentric(length);
        model.sections[2] = Section::i_symmetric("I 300", 0.15, 0.30, flange, web);
        model.project.profile_data.get_mut(&2).expect("profile").dimensions = [0.30, 0.15, flange, web];
        let report = verified(&model, norm);
        (shaken(&report, link, kind)[0].clone(), open(&report, kind))
    };
    let (own, reasons) = with([0.0107, 0.0071], 0.4, &Ntc2018);
    assert!(own.satisfied && own.values[0].value == 1.0 && reasons.is_empty(), "{own:?} {reasons:?}");
    close(own.utilization, 0.54499);
    assert!(with([0.0075, 0.0071], 0.4, &Ntc2018).0.satisfied);
    let slender = with([0.0070, 0.0071], 0.4, &Ntc2018).0;
    close(slender.utilization, 1.5);
    close(with([0.0075, 0.0038], 0.4, &Ntc2018).0.utilization, 75.0 / 72.0);
    // Another code wants the first class.
    let other = with([0.0075, 0.0071], 0.4, &other_code::OtherMembers).0;
    close(other.utilization, 2.0);
    // An intermediate link is also of the class of the dissipative members, that waits for its ductility.
    assert!(with([0.0107, 0.0071], 1.0, &Ntc2018).1.iter().any(|reason| reason.contains("classe di duttilità e q0")));
    // The Eurocode at hand has no rule of its own.
    assert!(open(&verified(&eccentric(0.4).model, &Eurocode::default()), kind).iter().any(|reason| reason.contains("local buckling")));
}

/// 2 m/s² of the 200 kN are 40.8 kN, so the link has 60·40.8/120·0.5 = 10.2 kN·m and the 0.41 of G:
/// the diagonal of 0.17945 has 10.2/10.61 of it.
#[test]
fn the_seismic_analyses_grow_to_the_same_mechanism() {
    let Eccentric { model, braces, .. } = eccentric(1.0);
    for method in [SeismicMethod::Spectrum, SeismicMethod::LateralForces] {
        let report = braced::shaken(&model, method, &Ntc2018);
        let entries = report.entries.iter().filter(|entry| entry.member == braces[1] && entry.kind == VerificationKind::SteelLinkFrame);
        let utilization = entries.map(|entry| entry.utilization).fold(0.0, f64::max);
        assert!((utilization / 0.17255 - 1.0).abs() < 2.0e-2, "{method:?} {utilization}");
    }
}

#[test]
fn a_structure_that_does_not_dissipate_has_none_of_these_checks() {
    let Eccentric { mut model, .. } = eccentric(1.0);
    model.project.non_dissipative = true;
    let report = verified(&model, &Ntc2018);
    for kind in LINK_KINDS {
        assert!(report.entries.iter().all(|entry| entry.kind != kind) && open(&report, kind).is_empty(), "{kind:?}");
    }
}
