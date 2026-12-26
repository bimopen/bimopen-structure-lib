// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The frame around the dissipative diagonals: NTC 2018 §7.5.5, by hand.
#[path = "common/braced.rs"]
mod braced;
#[path = "common/buildings.rs"]
mod buildings;
#[path = "common/code.rs"]
mod code;
#[path = "common/other_code.rs"]
mod other_code;

use bimopen_structure::{
    AnalysisModel, MemberKind, SeismicMethod, SteelBracing, SteelJoint, SteelJointHoles, V3, VerificationCase, VerificationEntry, VerificationKind,
    VerificationReport, verify_all,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use braced::{Braced, chevron, crossed};
use buildings::{all, line};

fn verified(model: &AnalysisModel, norm: &dyn NormPlugin) -> VerificationReport {
    verify_all(model, &all(model), norm).expect("verified")
}

fn of(report: &VerificationReport, member: usize, kind: VerificationKind) -> Vec<&VerificationEntry> {
    report.entries.iter().filter(|entry| entry.member == member && entry.kind == kind).collect()
}

fn worst(report: &VerificationReport, member: usize, kind: VerificationKind) -> f64 {
    let entries = of(report, member, kind);
    assert!(!entries.is_empty(), "{kind:?} of {member}: {:?}", open(report, kind));
    entries.iter().map(|entry| entry.utilization).fold(0.0, f64::max)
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

/// 114.3 × 5: A = 1716.9 mm², Npl,Rd = 384.25 kN; pulled by 5/4·100 = 125 kN, Ω = 3.0740; 1.1·1.25·Ω = 4.2268.
/// Column 300 × 20 on the right: 100 + 4.2268·75 = 417.0 kN; λ = 0.3219, curve A, χ = 0.97233, Nb,Rd = 3828.5 kN: 0.10892.
/// Beam: 4.2268·100 = 422.7 kN, χ = 0.94494: 0.11360.
#[test]
fn beams_and_columns_carry_the_seismic_force_that_yields_the_diagonals() {
    let Braced { model, beams, columns, .. } = crossed();
    let report = verified(&model, &Ntc2018);
    let kind = VerificationKind::SteelBracedFrame;
    close(worst(&report, columns[1], kind), 0.10892);
    close(worst(&report, beams[0], kind), 0.11360);
    // The earthquake leaves the column on the left alone.
    assert!(of(&report, columns[0], kind).is_empty());
}

/// 10 kN/m on the column in the case of the earthquake: 15 kN more at its top, so 115 kN of storey shear. N = 143.75 kN in the diagonal, Ω = 2.6731,
/// 1.1·1.25·Ω = 3.6755; the column has 100 + 3.6755·86.25 = 417.0 kN as before, and M = 3.6755·11.25 = 41.35 kN·m.
/// Wpl = (0.3³ − 0.26³)/6 = 1570.7 cm³, Mpl,Rd = 351.53 kN·m; with ten parts the mean of the parabola is 0.66·M, Meq = 1.3·0.66·M = 35.48; Ncr = 40 143 kN:
/// 0.10892 + 35.48/(351.53·(1 − 417.0/40 143)) = 0.21091.
#[test]
fn the_seismic_bending_of_a_column_grows_with_its_axial_force() {
    let Braced { mut model, columns, .. } = crossed();
    model.member_loads.push(line(1, columns[1], V3::new(10.0e3, 0.0, 0.0)));
    close(worst(&verified(&model, &Ntc2018), columns[1], VerificationKind::SteelBracedFrame), 0.21091);
}

/// Two storeys pulled by the same force: Ω goes with the areas. 139.7 × 6 over 114.3 × 5: 1.4679, over 1.25; alike 1.
#[test]
fn the_diagonals_yield_together() {
    let kind = VerificationKind::SteelBraceHomogeneity;
    let checked = |model: &AnalysisModel| {
        let report = verified(model, &Ntc2018);
        assert_eq!(open(&report, kind), Vec::<String>::new());
        let entry = report.entries.iter().find(|entry| entry.kind == kind).expect("checked").clone();
        (entry.satisfied, entry.utilization, entry.values.into_iter().map(|value| value.label).collect::<Vec<_>>())
    };
    let Braced { mut model, braces, .. } = braced::storeys(2);
    let (satisfied, utilization, _) = checked(&model);
    assert!(satisfied);
    close(utilization, 0.8);
    braced::tube(&mut model, braces[1], 0.1397, 0.006);
    let (satisfied, utilization, labels) = checked(&model);
    assert!(!satisfied);
    close(utilization, 1.46789 / 1.25);
    assert!(labels[0].contains(&model.members[braces[0]].name) && labels[1].contains(&model.members[braces[1]].name), "{labels:?}");
}

/// I 300 × 150 × 10.7 × 7.1: Wpl = 602.10 cm³, Mpl,Rd = 134.76 kN·m, Npl,Rd = 1161.1 kN. 1.3·10 kN/m on 6 m: 58.5 kN·m, 0.43412.
/// After the yielding: (1 − 0.3)·384.25·sin 45° = 190.2 kN at midspan and 10 kN/m, 330.3 kN·m; 1.3·384.25·cos 45° = 353.2 kN along the half
/// that is pushed: 353.2/1161.1 + 330.3/134.76 = 2.7553.
#[test]
fn the_beam_of_a_chevron_holds_without_its_diagonals_and_after_they_yield() {
    let Braced { model, beams, .. } = chevron();
    let report = verified(&model, &Ntc2018);
    let entries = beams.iter().flat_map(|beam| of(&report, *beam, VerificationKind::SteelChevronBeam)).collect::<Vec<_>>();
    let worst = |seismic: bool| {
        let own = entries.iter().filter(|entry| (entry.limit_state == bimopen_structure::VerificationLimitState::Seismic) == seismic);
        own.map(|entry| entry.utilization).fold(0.0, f64::max)
    };
    close(worst(false), 0.43412);
    close(worst(true), 2.7553);
}

/// The other diagonal of the bay works as much as the first: the model does not leave it out.
#[test]
fn an_analysis_with_both_diagonals_of_a_cross_says_so() {
    let kind = VerificationKind::SteelBraceAnalysis;
    let Braced { model, .. } = crossed();
    assert_eq!(open(&verified(&model, &Ntc2018), kind), Vec::<String>::new());
    let mut both = model;
    let other = braced::other_diagonal(&mut both);
    let reasons = open(&verified(&both, &Ntc2018), kind);
    assert!(reasons.len() == 1 && reasons[0].contains(&both.members[other].name), "{reasons:?}");
    // Those of a V both work.
    let Braced { model, .. } = chevron();
    assert_eq!(open(&verified(&model, &Ntc2018), kind), Vec::<String>::new());
}

/// The same cross made of four pieces pinned in the middle, and two bays with one diagonal each that lean opposite ways.
#[test]
fn the_diagonals_that_oppose_one_another_are_found_however_they_are_drawn() {
    let kind = VerificationKind::SteelBraceAnalysis;
    let Braced { mut model, .. } = crossed();
    braced::halves(&mut model);
    assert_eq!(open(&verified(&model, &Ntc2018), kind).len(), 4);
    let Braced { mut model, braces, .. } = crossed();
    let other = braced::other_diagonal(&mut model);
    for brace in [braces[0], other] {
        model.member_verification.get_mut(&brace).expect("data").steel_ductility.as_mut().expect("asked").bracing = Some(SteelBracing::Single);
    }
    assert_eq!(open(&verified(&model, &Ntc2018), kind).len(), 1);
}

#[test]
fn a_v_without_its_beam_says_so() {
    let Braced { mut model, beams, .. } = chevron();
    for beam in beams {
        model.members[beam].kind = MemberKind::Truss;
    }
    let reasons = open(&verified(&model, &Ntc2018), VerificationKind::SteelChevronBeam);
    assert!(reasons.iter().any(|reason| reason.contains("nessuna trave in acciaio")), "{reasons:?}");
}

#[test]
fn what_is_missing_is_named() {
    let Braced { mut model, braces, columns, .. } = crossed();
    model.member_verification.get_mut(&columns[1]).expect("data").steel_effective_length = None;
    let kind = VerificationKind::SteelBracedFrame;
    let named = |model: &AnalysisModel, kind, text: &str| {
        let reasons = open(&verified(model, &Ntc2018), kind);
        assert!(reasons.iter().any(|reason| reason.contains(text)), "{reasons:?}");
    };
    named(&model, kind, "lunghezza libera di inflessione");
    named(&model, VerificationKind::SteelBraceJoint, "collegamenti della diagonale");
    model.member_verification.get_mut(&braces[0]).expect("data").steel_ductility.as_mut().expect("asked").bracing = None;
    for kind in [kind, VerificationKind::SteelBraceHomogeneity, VerificationKind::SteelBraceAnalysis] {
        named(&model, kind, "schema dei controventi");
    }
    // Nobody says which case is the earthquake.
    let Braced { mut model, .. } = crossed();
    model.project.seismic_analysis = None;
    named(&model, kind, "azione sismica");
    // A steel that the factor of the material does not name.
    let Braced { mut model, .. } = crossed();
    model.project.material_data.get_mut(&0).expect("steel").yield_strength = 440.0e6 + 9.0e6;
    named(&model, kind, "449");
}

/// 1.375·384.25 = 528.35 kN against 600: 0.8806. [7.5.2]: 1.1·1.25/1.05·235/360 = 0.85483 against 0.80 and 0.90 of the area.
#[test]
fn the_joints_of_a_diagonal_are_stronger_than_its_yielding() {
    let kind = VerificationKind::SteelBraceJoint;
    let area = 1.71688e-3;
    let checked = |norm: &dyn NormPlugin, resistance: f64, holes: SteelJointHoles| {
        let Braced { mut model, braces, .. } = crossed();
        model.member_verification.get_mut(&braces[0]).expect("data").steel_joints =
            [Some(SteelJoint { axial: Some(resistance), holes, ..Default::default() }); 2];
        let report = verified(&model, norm);
        assert_eq!(open(&report, kind), Vec::<String>::new());
        let case = bimopen_structure::VerificationCase::Combination(1);
        of(&report, braces[0], kind)
            .into_iter()
            .filter(|entry| entry.case == case && entry.station == 0.0)
            .map(|entry| (entry.satisfied, entry.utilization))
            .collect::<Vec<_>>()
    };
    let same = |actual: Vec<(bool, f64)>, expected: &[(bool, f64)]| {
        assert_eq!(actual.len(), expected.len());
        actual.iter().zip(expected).for_each(|(actual, expected)| {
            assert_eq!(actual.0, expected.0);
            close(actual.1, expected.1);
        });
    };
    same(checked(&Ntc2018, 600.0e3, SteelJointHoles::None), &[(true, 0.88058)]);
    same(checked(&Ntc2018, 500.0e3, SteelJointHoles::Bolted { net_area: 0.8 * area }), &[(false, 1.05670), (false, 1.06854)]);
    same(checked(&Ntc2018, 600.0e3, SteelJointHoles::Bolted { net_area: 0.9 * area }), &[(true, 0.88058), (true, 0.94981)]);
    // The sample code: 1.2·384.25 = 461.1 kN, and 0.9 of the area against 0.91.
    same(checked(&SampleCode, 600.0e3, SteelJointHoles::Bolted { net_area: 0.91 * area }), &[(true, 0.76851), (true, 0.98901)]);
}

/// The sample code: spread 1.5, and both diagonals of a cross at work. Another one leaves half of its resistance to a buckled diagonal:
/// 0.5·384.25·sin 45° = 135.9 kN on the beam of the V.
#[test]
fn another_code_has_its_own_numbers() {
    let Braced { mut model, .. } = crossed();
    braced::other_diagonal(&mut model);
    assert_eq!(open(&verified(&model, &SampleCode), VerificationKind::SteelBraceAnalysis), Vec::<String>::new());
    let Braced { mut model, braces, .. } = braced::storeys(2);
    braced::tube(&mut model, braces[1], 0.1397, 0.006);
    close(worst(&verified(&model, &SampleCode), braces[0], VerificationKind::SteelBraceHomogeneity), 1.46789 / 1.5);
    let Braced { model, beams, .. } = chevron();
    let unbalanced = |norm: &dyn NormPlugin| {
        let report = verified(&model, norm);
        let entries = of(&report, beams[0], VerificationKind::SteelChevronBeam);
        assert!(!entries.is_empty(), "{:?}", open(&report, VerificationKind::SteelChevronBeam));
        entries.iter().flat_map(|entry| &entry.values).find(|value| value.label.starts_with("Forza verticale")).expect("said").value
    };
    close(unbalanced(&Ntc2018), -190.196e3);
    close(unbalanced(&other_code::OtherMembers), -135.854e3);
}

/// Whatever the earthquake, it grows until the diagonal yields: 1.1·1.25·3/5·384.25 = 317.0 kN more in the column on the right, 417.0 kN with
/// the vertical loads, as in the frame solved by hand. The modes have a vertical part too, 1.5 % of the force of the column.
#[test]
fn the_spectrum_and_the_lateral_forces_grow_to_the_same_mechanism() {
    let Braced { model, columns, .. } = crossed();
    for (method, vertical) in [(SeismicMethod::LateralForces, 0.0), (SeismicMethod::Spectrum, 0.015)] {
        let report = braced::shaken(&model, method, &Ntc2018);
        close(worst(&report, columns[1], VerificationKind::SteelBracedFrame), 0.10892 * (1.0 + vertical));
        close(worst(&report, 3, VerificationKind::SteelBraceHomogeneity), 0.8);
    }
}

/// A structure that does not dissipate owes none of it.
#[test]
fn a_structure_that_does_not_dissipate_has_none_of_these_checks() {
    for Braced { mut model, .. } in [crossed(), chevron()] {
        model.project.non_dissipative = true;
        let report = verified(&model, &Ntc2018);
        for kind in braced::KINDS {
            assert!(report.entries.iter().all(|entry| entry.kind != kind) && open(&report, kind).is_empty(), "{kind:?}");
        }
    }
}

#[test]
fn a_code_without_the_rules_leaves_the_checks_open_by_name() {
    let norm = code::Irregular(None);
    let (across, chevron) = (verified(&crossed().model, &norm), verified(&chevron().model, &norm));
    let expected = ["diagonals that work", "diagonals that work", "diagonals that work", "beams of V bracings", "overstrength of dissipative steel"];
    for (kind, text) in braced::KINDS.into_iter().zip(expected) {
        let report = if kind == VerificationKind::SteelChevronBeam { &chevron } else { &across };
        assert!(report.entries.iter().all(|entry| entry.kind != kind));
        let reasons = open(report, kind);
        assert!(reasons.iter().any(|reason| reason.contains(text)), "{kind:?} {reasons:?}");
    }
}

#[test]
fn the_members_of_the_frames_are_what_they_are_called() {
    let Braced { model, braces, .. } = chevron();
    assert!(braces.iter().all(|brace| model.members[*brace].kind == MemberKind::Brace));
    let bracing = model.member_verification[&braces[0]].steel_ductility.expect("asked").bracing;
    assert_eq!(bracing, Some(SteelBracing::Chevron));
}

/// Fixed to the columns, the beam has at its ends the moments that the analysis gives with the diagonals in place: the line says so.
#[test]
fn a_chevron_beam_with_fixed_ends_says_whose_moments_they_are() {
    // The horizontal force alone leaves the held corners without moment.
    let told = |report: &VerificationReport, beams: &[usize]| {
        let entries = beams.iter().flat_map(|beam| of(report, *beam, VerificationKind::SteelChevronBeam));
        let entries = entries.filter(|entry| entry.case != VerificationCase::LoadCase(1)).collect::<Vec<_>>();
        assert!(!entries.is_empty());
        entries.iter().map(|entry| entry.formula.contains("momenti d'estremità dell'analisi")).collect::<Vec<_>>()
    };
    let Braced { mut model, beams, columns, .. } = chevron();
    assert!(told(&verified(&model, &Ntc2018), &beams).iter().all(|told| !told));
    for member in beams.iter().chain(&columns) {
        model.members[*member].releases = [[false; 3]; 2];
    }
    assert!(told(&verified(&model, &Ntc2018), &beams).iter().all(|told| *told));
}

/// A diagonal drawn as a beam has none of the checks of a bracing, and the report says it once.
#[test]
fn a_leaning_member_that_is_no_diagonal_is_named() {
    let notes = |model: &AnalysisModel, norm: &dyn NormPlugin| {
        let report = verified(model, norm);
        report.notes.iter().filter(|note| note.message.contains("è inclinata tra due piani")).map(|note| note.member).collect::<Vec<_>>()
    };
    let Braced { mut model, braces, .. } = crossed();
    assert!(notes(&model, &Ntc2018).is_empty());
    model.members[braces[0]].kind = MemberKind::Beam;
    assert_eq!(notes(&model, &Ntc2018), [Some(braces[0])]);
    // Also when no diagonal is left.
    for brace in &braces {
        model.members[*brace].kind = MemberKind::Beam;
    }
    assert_eq!(notes(&model, &Ntc2018).len(), braces.len());
    model.project.non_dissipative = true;
    assert!(notes(&model, &Ntc2018).is_empty());
}

/// The diagonals push the column in the middle, where nothing else holds it: no part of the bracing passes. With a beam there, or in a
/// structure that does not dissipate, they are not refused; the sample code takes them as the others.
#[test]
fn diagonals_that_meet_on_a_column_do_not_dissipate() {
    let Braced { mut model, braces, columns, .. } = braced::k_bay();
    let refused = |report: &VerificationReport, kind| open(report, kind).iter().filter(|reason| reason.contains("controvento a K")).count();
    let grown = |report: &VerificationReport| report.entries.iter().filter(|entry| entry.kind == VerificationKind::SteelBracedFrame).count();
    for report in [verified(&model, &Ntc2018), braced::shaken(&model, SeismicMethod::LateralForces, &Ntc2018)] {
        assert_eq!(refused(&report, VerificationKind::SteelBraceAnalysis), 2, "{:?}", open(&report, VerificationKind::SteelBraceAnalysis));
        assert_eq!(refused(&report, VerificationKind::SteelBraceHomogeneity), 2);
        assert!(open(&report, VerificationKind::SteelBraceAnalysis)[0].contains("NTC 2018 §7.5.2.1 b3"));
        assert_eq!((refused(&report, VerificationKind::SteelBracedFrame), grown(&report)), (1, 0));
        assert!(report.not_verified.iter().any(|open| open.member == Some(columns[1]) && open.kind == VerificationKind::SteelBracedFrame));
    }
    let sample = verified(&model, &SampleCode);
    assert!(refused(&sample, VerificationKind::SteelBraceAnalysis) == 0 && !of(&sample, braces[0], VerificationKind::SteelBraceHomogeneity).is_empty());
    let silent = open(&verified(&model, &code::Irregular(None)), VerificationKind::SteelBraceAnalysis);
    assert!(silent.iter().any(|reason| reason.contains("diagonals that meet on a column")), "{silent:?}");

    model.project.non_dissipative = true;
    let free = verified(&model, &Ntc2018);
    assert!(braced::KINDS.iter().all(|kind| open(&free, *kind).is_empty()));
    assert!(free.entries.iter().any(|entry| entry.member == columns[1]));

    model.project.non_dissipative = false;
    model.members.push(bimopen_structure::Member { name: "girder".into(), start: 4, end: 5, ..model.members[3].clone() });
    model.member_verification.insert(6, model.member_verification[&3].clone());
    let far = bimopen_structure::Node { name: "far".into(), position: bimopen_structure::V3::new(8.0, 0.0, 1.5), ..model.nodes[1].clone() };
    model.nodes.push(far);
    assert_eq!(refused(&verified(&model, &Ntc2018), VerificationKind::SteelBraceAnalysis), 0);
}

/// Of a cross over two bays each diagonal goes on beyond the column; at a floor of plates the floor holds the node.
#[test]
fn a_diagonal_that_goes_on_or_a_floor_makes_no_k() {
    let refused =
        |model: &AnalysisModel| open(&verified(model, &Ntc2018), VerificationKind::SteelBraceAnalysis).iter().any(|it| it.contains("controvento a K"));
    let Braced { model, .. } = braced::k_bay();
    assert!(refused(&model));
    let mut crossed = model.clone();
    for (height, opposite) in [(3.0, 4), (0.0, 5)] {
        let node = crossed.nodes.len();
        let position = bimopen_structure::V3::new(8.0, 0.0, height);
        crossed.nodes.push(bimopen_structure::Node { name: format!("far {node}"), position, ..crossed.nodes[1].clone() });
        let index = crossed.members.len();
        crossed.members.push(bimopen_structure::Member { name: format!("beyond {index}"), start: 4, end: node, ..crossed.members[opposite].clone() });
        crossed.member_verification.insert(index, crossed.member_verification[&opposite].clone());
    }
    assert!(!refused(&crossed));
    let mut floor = model;
    let master = floor.nodes.len();
    floor.nodes.push(bimopen_structure::Node { name: "floor".into(), ..floor.nodes[4].clone() });
    floor.nodes[master].position.x = 2.0;
    // The floor stands for the node out of the plane.
    floor.nodes[master].support = bimopen_structure::Support { ux: false, ..bimopen_structure::Support::FIXED };
    floor.nodes[4].support = bimopen_structure::Support { rx: true, ..bimopen_structure::Support::FREE };
    floor.rigid_links.push(bimopen_structure::RigidLink { master, slave: 4, kind: bimopen_structure::RigidLinkKind::Diaphragm });
    assert!(!refused(&floor));
}

/// Two tubes of 1716.9 mm² at 45° are the same on plan. With the top of the V at 2 m from one foot and 4 from the other, 2/√13 = 0.55470 and
/// 4/5 = 0.8 of them: 0.24530/1.35470 = 0.18107, over 0.05 or 0.3. In a cross, 1716.9 and 2137.5 mm² give 420.6/3854.4 = 0.10913.
#[test]
fn a_storey_has_the_same_diagonals_in_the_two_senses() {
    let eurocode = bimopen_structure_norm_eurocode::Eurocode::default();
    let kind = VerificationKind::SteelBraceAnalysis;
    let Braced { mut model, braces, .. } = chevron();
    let even = verified(&model, &eurocode);
    assert!(of(&even, braces[0], kind).iter().all(|entry| entry.satisfied && entry.utilization < 1.0e-9 && entry.formula.contains("direzione X")));
    let apex = model.members[braces[0]].end;
    model.nodes[apex].position.x = 2.0;
    close(worst(&verified(&model, &eurocode), braces[0], kind), 0.18107 / 0.05);
    close(worst(&verified(&model, &SampleCode), braces[0], kind), 0.18107 / 0.3);
    let silent_number = verified(&model, &Ntc2018);
    assert!(of(&silent_number, braces[0], kind).is_empty() && open(&silent_number, kind).is_empty());

    let Braced { mut model, braces, .. } = crossed();
    let alone = verified(&model, &eurocode);
    assert!(of(&alone, braces[0], kind).is_empty());
    assert!(open(&alone, kind).iter().any(|reason| reason.contains("l'altra diagonale della croce")), "{:?}", open(&alone, kind));
    let other = braced::other_diagonal(&mut model);
    braced::tube(&mut model, other, 0.1143, 0.0063);
    close(worst(&verified(&model, &eurocode), braces[0], kind), 0.10913 / 0.05);
}

/// Four pieces of 1716.9 mm² that meet in the middle: the storey is cut once, and holds one of each diagonal.
#[test]
fn a_cross_in_four_pieces_is_counted_once() {
    let Braced { mut model, .. } = crossed();
    braced::halves(&mut model);
    let report = verified(&model, &bimopen_structure_norm_eurocode::Eurocode::default());
    let entries: Vec<_> = report.entries.iter().filter(|entry| entry.kind == VerificationKind::SteelBraceAnalysis).collect();
    assert!(!entries.is_empty(), "{:?}", open(&report, VerificationKind::SteelBraceAnalysis));
    for entry in entries {
        close(entry.values[0].value, 1716.9e-6 * 0.8);
        close(entry.values[1].value, 1716.9e-6 * 0.8);
    }
}

/// EN 1998-1 has the overstrength of the diagonals and their joints as NTC 2018, refuses the K by its own clause, and leaves to EN 1993, that
/// the module does not have, the buckling of beams and columns.
#[test]
fn the_eurocode_says_what_it_takes_from_the_text_it_does_not_have() {
    let norm = bimopen_structure_norm_eurocode::Eurocode::default();
    let Braced { mut model, braces, columns, .. } = crossed();
    model.member_verification.get_mut(&braces[0]).expect("data").steel_joints = [Some(SteelJoint { axial: Some(600.0e3), ..Default::default() }); 2];
    let report = verified(&model, &norm);
    close(worst(&report, braces[0], VerificationKind::SteelBraceHomogeneity), 0.8);
    close(worst(&report, braces[0], VerificationKind::SteelBraceJoint), 0.88058);
    assert!(of(&report, columns[1], VerificationKind::SteelBracedFrame).is_empty());
    assert!(report.not_verified.iter().any(|open| open.member == Some(columns[1]) && open.kind == VerificationKind::SteelBracedFrame));
    let reasons = open(&verified(&braced::k_bay().model, &norm), VerificationKind::SteelBraceAnalysis);
    assert!(reasons.iter().any(|reason| reason.contains("EN 1998-1 §6.3.1(3)")), "{reasons:?}");
}
