// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A jacket of reinforced concrete round an existing column, from the model to the report. Circolare 7/2019 §C8.7.4.2.1.
mod common;
#[path = "common/material.rs"]
mod material;
#[path = "common/other_code.rs"]
mod other_code;

use bimopen_structure::project_store::{from_bytes, to_bytes};
use bimopen_structure::{
    AnalysisModel, ConcreteJacketData, GeometryTransform, MaterialData, MaterialKind, MemberKind, MemberReinforcementData, MemberVerificationData, NodeLoad,
    RcShearReinforcement, RebarLayerData, RebarSectionData, Section, Settings, Support, TransformScope, V3, VerificationEntry, VerificationKind,
    VerificationLimitState, VerificationReport, redesign, solve, transform_model, verify,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_eurocode::Eurocode;
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{close, member, node};
use other_code::OtherMembers;

const WHOLE: &str = "Sezione con la camicia: N–M";
const WITHOUT: &str = "Sezione con la camicia: N–M senza il permanente del nucleo";
const CORE: &str = "Nucleo dentro la camicia: permanente presente alla posa";

fn layer(depth: f64, count: u32, diameter: f64) -> RebarLayerData {
    RebarLayerData { position: 0.0, depth, diameter, count }
}

/// A column of 0.30 × 0.30 m, fc = 20 MPa, 4 bars of 14 with fy = 300 MPa, stirrups of 6 every 0.20, inside 0.10 m of C25 all round
/// with 3 + 2 + 3 bars of 16 and stirrups of 8 every 0.10, B450C. Confidence factor 1.2; 1 m high, loaded at its head.
fn jacketed(force: V3, change: impl Fn(&mut ConcreteJacketData)) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.sections.push(Section::rectangular("Pilastro", 0.50, 0.50));
    node(&mut model, [0.0; 3], Support::FIXED);
    let top = node(&mut model, [0.0, 0.0, 1.0], Support::FREE);
    let column = member(&mut model, 0, top, 0);
    model.members[column].kind = MemberKind::Column;
    let data = MaterialData {
        kind: MaterialKind::ReinforcedConcrete,
        existing_material: false,
        concrete_strength: 25.0e6,
        yield_strength: 450.0e6,
        ..material::data()
    };
    model.project.material_data.insert(0, data);
    model.project.existing_building.enabled = true;
    model.project.existing_building.confidence_factor = 1.2;
    model.project.case_limit_states.insert(0, VerificationLimitState::Ultimate);
    let ties = |area, spacing, stirrup_diameter| RcShearReinforcement { area, spacing, stirrup_diameter, cot_theta: 1.0, ..Default::default() };
    let longitudinal = vec![layer(0.05, 3, 0.016), layer(0.25, 2, 0.016), layer(0.45, 3, 0.016)];
    let bars = MemberReinforcementData { longitudinal, shear: ties(100.0e-6, 0.10, 0.008), stirrup_blocks: Vec::new(), longitudinal_sections: Vec::new() };
    model.member_reinforcement.insert(column, bars);
    model.member_covers.insert(column, 0.034);
    let mut jacket = ConcreteJacketData {
        thickness: 0.10,
        concrete_strength: 20.0e6,
        yield_strength: 300.0e6,
        longitudinal: vec![layer(0.04, 2, 0.014), layer(0.26, 2, 0.014)],
        cover: 0.027,
        shear: ties(60.0e-6, 0.20, 0.006),
        permanent_compression: Some(600.0e3),
        alike_concretes: true,
    };
    change(&mut jacket);
    model.member_verification.insert(column, MemberVerificationData { concrete_jacket: Some(jacket), ..Default::default() });
    model.node_loads.push(NodeLoad { case: 0, node: top, force, moment: V3::ZERO });
    model
}

fn checked(model: &AnalysisModel, norm: &dyn NormPlugin) -> VerificationReport {
    let settings = Settings { load_case: 0, ..Settings::default() };
    verify(model, &solve(model, &settings).expect("solved"), &settings, norm).expect("verified")
}

fn at_foot<'a>(report: &'a VerificationReport, formula: &str) -> &'a VerificationEntry {
    let found = report.entries.iter().find(|entry| entry.formula == formula && entry.station == 0.0);
    found.unwrap_or_else(|| panic!("{formula}: {:?}", report.not_verified))
}

fn read(entry: &VerificationEntry, label: &str) -> f64 {
    entry.values.iter().find(|value| value.label == label).expect("value").value
}

/// fcd = 14.1667 MPa on 0.25 m² and 391.30 MPa on 8 bars of 16, 300/1.2 = 250 MPa on 4 of 14, whose partial factor is of the shear alone:
/// 3541.67 + 629.41 + 153.94 = 4325.02 kN.
#[test]
fn the_two_columns_work_as_one_in_compression() {
    let report = checked(&jacketed(V3::new(0.0, 0.0, -1000.0e3), |_| ()), &Ntc2018);
    close(at_foot(&report, WHOLE).utilization, 1000.0 / 4325.02, 1.0e-3);
    close(at_foot(&report, WITHOUT).utilization, 400.0 / 4325.02, 1.0e-3);
    // The old one alone: 0.85·20/1.2/1.5 = 9.4444 MPa on 0.09 m² and 217.39 on its bars, 850 + 133.86 = 983.86 kN.
    close(at_foot(&report, CORE).utilization, 600.0 / 983.86, 1.0e-3);
}

/// Concretes that are not declared alike: 9.4444 MPa all over, 2361.11 + 783.35 = 3144.46 kN.
#[test]
fn the_weaker_concrete_counts_unless_they_are_alike() {
    let report = checked(&jacketed(V3::new(0.0, 0.0, -1000.0e3), |jacket| jacket.alike_concretes = false), &Ntc2018);
    close(at_foot(&report, WHOLE).utilization, 1000.0 / 3144.46, 1.0e-3);
}

/// 600 kN were there: nothing is left on the whole section but 100 kN·m. With the neutral axis at 0.072557 m the concrete gives 416.1 kN,
/// the bars at 0.05 m 407 MPa → 391.3 with those of 0.14, 0.25, 0.36 and 0.45 in tension: M = 164.915 kN·m, of which 0.9 counts.
#[test]
fn nine_tenths_of_the_bending_count_without_the_permanent_load() {
    let report = checked(&jacketed(V3::new(100.0e3, 0.0, -600.0e3), |_| ()), &Ntc2018);
    let entry = at_foot(&report, WITHOUT);
    close(entry.utilization, 100.0 / (0.9 * 164.9153), 1.0e-3);
    close(read(entry, "My [N·m]").hypot(read(entry, "Mz [N·m]")), 100.0e3, 1.0e-6);
}

/// 0.9·(0.9·0.45·1.0·391.304 + 0.9·0.26·0.3·217.391)/1000 = 0.9·(158.478 + 15.261) = 156.365 kN: the old stirrups have their own depth.
#[test]
fn the_stirrups_of_both_carry_the_shear() {
    let report = checked(&jacketed(V3::new(100.0e3, 0.0, -600.0e3), |_| ()), &Ntc2018);
    let shear = at_foot(&report, "Sezione con la camicia: taglio");
    close(read(shear, "V capacità [N]"), 156_365.2, 1.0e-6);
    close(shear.utilization, 100.0 / 156.3652, 1.0e-6);
    assert_eq!(shear.kind, VerificationKind::RcShear);
}

#[test]
fn what_is_missing_or_has_no_rule_is_named() {
    let pressed = V3::new(10.0e3, 0.0, -600.0e3);
    let why = |model: &AnalysisModel, what: &str| {
        let report = checked(model, &Ntc2018);
        assert!(!report.entries.iter().any(|entry| entry.kind == VerificationKind::RcFlexure), "{what}");
        assert!(report.not_verified.iter().any(|check| check.reason.message().contains(what)), "{what}: {:?}", report.not_verified);
    };
    why(&jacketed(pressed, |jacket| jacket.permanent_compression = None), "compressione permanente presente alla posa");
    why(&jacketed(pressed, |jacket| jacket.thickness = 0.0), "spessore della camicia");
    why(&jacketed(pressed, |jacket| jacket.longitudinal.clear()), "barre del pilastro dentro la camicia");
    let mut new = jacketed(pressed, |_| ());
    new.project.existing_building.enabled = false;
    why(&new, "edificio esistente, per la camicia in cemento armato");
    let mut beam = jacketed(pressed, |_| ());
    beam.members[0].kind = MemberKind::Beam;
    why(&beam, "verificata solo sui pilastri");
    let mut service = jacketed(pressed, |_| ());
    service.project.case_limit_states.insert(0, VerificationLimitState::Service);
    why(&service, "verifica non prevista per un pilastro con camicia");
    // Of the details the code has the thickness alone.
    let report = checked(&jacketed(pressed, |_| ()), &Ntc2018);
    let detail = report.not_verified.iter().find(|check| check.kind == VerificationKind::RcDetailing).expect("detailing");
    assert!(detail.reason.message().contains("verifica non prevista"));
}

/// Another code: 0.6 of the bending and half of the shear, the permanent loads on the whole; a silent one leaves the column open.
#[test]
fn the_factors_are_of_the_code() {
    let model = jacketed(V3::new(100.0e3, 0.0, -600.0e3), |_| ());
    let report = checked(&model, &OtherMembers);
    assert!(report.entries.iter().all(|entry| entry.formula != WITHOUT && entry.formula != CORE));
    // 0.5·0.8·(0.45·391.304 + 0.26·0.3·217.391) kN.
    close(read(at_foot(&report, "Sezione con la camicia: taglio"), "V capacità [N]"), 77_217.4, 1.0e-5);
    let bent = |report: &VerificationReport| report.entries.iter().any(|entry| entry.formula == WHOLE);
    assert!(bent(&report));
    let silent = checked(&model, &Eurocode::default());
    assert!(!bent(&silent));
    assert!(silent.not_verified.iter().any(|check| check.reason.message().ends_with("jackets of reinforced concrete")), "{:?}", silent.not_verified);
}

#[test]
fn a_jacket_is_saved_and_read_back() {
    let model = jacketed(V3::ZERO, |_| ());
    let written = to_bytes(&model).expect("written");
    assert_eq!(from_bytes(&written).expect("read").member_verification, model.member_verification);
}

/// 3 + 2 + 3 bars of 16 up to half of the height and of 20 from there on: 3541.67 + 983.45 + 153.94 = 4679.06 kN.
#[test]
fn the_bars_of_the_jacket_are_those_of_the_station() {
    let mut model = jacketed(V3::new(0.0, 0.0, -1000.0e3), |_| ());
    let bars = model.member_reinforcement.get_mut(&0).expect("bars");
    let of = |diameter: f64| bars.longitudinal.iter().map(|layer| RebarLayerData { diameter, ..*layer }).collect::<Vec<_>>();
    let sections = vec![RebarSectionData { start: 0.0, layers: of(0.016) }, RebarSectionData { start: 0.5, layers: of(0.020) }];
    bars.longitudinal_sections = sections;
    let report = checked(&model, &Ntc2018);
    let at = |station: f64| report.entries.iter().find(|entry| entry.formula == WHOLE && entry.station == station).expect("entry").utilization;
    close(at(0.0), 1000.0 / 4325.02, 1.0e-3);
    close(at(1.0), 1000.0 / 4679.06, 1.0e-3);
}

/// The old bars change side with the column.
#[test]
fn the_old_bars_follow_a_mirror() {
    let mut model = jacketed(V3::ZERO, |jacket| jacket.longitudinal[0].position = 0.02);
    let mirror = GeometryTransform::mirror_vertical(V3::ZERO, V3::new(0.0, 1.0, 0.0)).expect("mirror");
    transform_model(&mut model, TransformScope::All, mirror).expect("mirrored");
    let jacket = model.member_verification[&0].concrete_jacket.as_ref().expect("jacket");
    assert_eq!(jacket.longitudinal.iter().map(|layer| layer.position).collect::<Vec<_>>(), [-0.02, 0.0]);
}

/// Cover, stirrup and bar take 34 + 8 + 16 = 58 mm of the 100 of the jacket.
#[test]
fn the_jacket_has_room_for_its_bars() {
    let thickness = |model: &AnalysisModel, norm: &dyn NormPlugin| {
        let report = checked(model, norm);
        let entry = report.entries.iter().find(|entry| entry.kind == VerificationKind::RcDetailing).expect("thickness");
        (entry.utilization, entry.satisfied)
    };
    let model = jacketed(V3::ZERO, |_| ());
    close(thickness(&model, &Ntc2018).0, 0.58, 1.0e-9);
    close(thickness(&model, &OtherMembers).0, 1.16, 1.0e-9);
    assert!(!thickness(&jacketed(V3::ZERO, |jacket| jacket.thickness = 0.05), &Ntc2018).1);
    // A bar drawn within the old concrete.
    let mut inside = model.clone();
    inside.member_reinforcement.get_mut(&0).expect("bars").longitudinal[0].depth = 0.12;
    close(thickness(&inside, &Ntc2018).0, 1.28, 1.0e-9);
}

/// The jacketed column with 600 kN, of which 600 were there, below a node; a beam of 0.30 × 0.50 m on each side of it.
fn node_of_a_frame() -> AnalysisModel {
    let mut model = jacketed(V3::ZERO, |_| ());
    model.sections.push(Section::rectangular("Trave", 0.30, 0.50));
    let above = node(&mut model, [0.0, 0.0, 2.0], Support::FREE);
    model.node_loads[0] = NodeLoad { case: 0, node: above, force: V3::new(0.0, 0.0, -600.0e3), moment: V3::ZERO };
    let upper = member(&mut model, 1, above, 0);
    model.members[upper].kind = MemberKind::Column;
    let far = node(&mut model, [3.0, 0.0, 1.0], Support { rx: true, ..Support::FREE });
    member(&mut model, 1, far, 1);
    for index in [upper, upper + 1] {
        let bars = model.member_reinforcement[&0].clone();
        model.member_reinforcement.insert(index, bars);
        model.member_covers.insert(index, 0.034);
    }
    model.member_verification.insert(upper, model.member_verification[&0].clone());
    for column in [0, upper] {
        model.member_verification.get_mut(&column).expect("column").rc_hierarchy = true;
    }
    model
}

/// Without the permanent 600 kN each column has 0.9·164.9153 = 148.4238 kN·m, 296.848 in all.
#[test]
fn a_jacketed_column_is_compared_with_the_beams_at_its_node() {
    let model = node_of_a_frame();
    let report = checked(&model, &Ntc2018);
    let hierarchy = |report: &VerificationReport, member: usize| {
        report.entries.iter().find(|entry| entry.kind == VerificationKind::RcHierarchy && entry.member == member).cloned()
    };
    for column in [0, 1] {
        let entry = hierarchy(&report, column).unwrap_or_else(|| panic!("{:?}", report.not_verified));
        close(read(&entry, "Somma colonne [N·m]"), 296_847.5, 1.0e-3);
    }
    let mut lacking = model.clone();
    lacking.member_verification.get_mut(&1).expect("upper").concrete_jacket.as_mut().expect("jacket").permanent_compression = None;
    let report = checked(&lacking, &Ntc2018);
    assert!(hierarchy(&report, 0).is_none());
    let open = report.not_verified.iter().find(|check| check.kind == VerificationKind::RcHierarchy && check.member == Some(0)).expect("open");
    assert!(open.reason.message().contains("compressione permanente"), "{:?}", open.reason);
}

/// A column that stands on the jacketed one, and a beam at their node.
#[test]
fn the_redesign_leaves_a_jacketed_column() {
    let mut model = jacketed(V3::new(10.0e3, 0.0, -600.0e3), |_| ());
    let (above, aside) = (node(&mut model, [0.0, 0.0, 2.0], Support::FREE), node(&mut model, [3.0, 0.0, 1.0], Support::FIXED));
    let upper = member(&mut model, 1, above, 0);
    let beam = member(&mut model, 1, aside, 0);
    model.members[upper].kind = MemberKind::Column;
    model.members[beam].kind = MemberKind::Beam;
    for index in [upper, beam] {
        let bars = model.member_reinforcement[&0].clone();
        model.member_reinforcement.insert(index, bars);
        model.member_covers.insert(index, 0.034);
    }
    let report = checked(&model, &Ntc2018);
    let before = model.member_reinforcement[&0].clone();
    let outcome = redesign(&mut model, &report, &Ntc2018).expect("redesigned");
    assert!(outcome.left.iter().any(|(index, why)| *index == 0 && why.contains("non è riprogettata")), "{outcome:?}");
    assert_eq!(model.member_reinforcement[&0], before);
}
