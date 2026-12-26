// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Detailing, confinement, least eccentricity and ground-floor base of concrete members in the report, NTC 2018 §4.1 and §7.4.
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{
    AnalysisModel, LoadCase, Material, Member, MemberKind, MemberLoad, Node, NodeLoad, PolygonBar, PolygonRcSection, RcDuctilityClass, RcMaterials,
    RebarLayerData, Section, Settings, Support, UnverifiedReason, V3, VerificationEntry, VerificationKind, VerificationLimitState, VerificationReport,
    class_of, rc_moment_capacity, seed_minimum_reinforcement, solve, verify,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() <= 1.0e-4 * expected.abs().max(1.0e-9), "{actual} instead of {expected}");
}

fn add(model: &mut AnalysisModel, start: usize, end: usize, section: usize, kind: MemberKind) {
    let index = model.members.len();
    model.members.push(Member {
        name: format!("{index}"),
        start,
        end,
        material: 0,
        section,
        kind,
        releases: [[false; 3]; 2],
        foundation: None,
        source_element: None,
        angle: 0.0,
    });
    model.member_covers.insert(index, 0.03);
}

fn node(model: &mut AnalysisModel, x: f64, z: f64, support: Support) -> usize {
    model.nodes.push(Node { name: format!("N{x}-{z}"), position: V3::new(x, 0.0, z), support, springs: [0.0; 6], mass: [0.0; 6] });
    model.nodes.len() - 1
}

/// C25/30, B450C, columns 30×30 and beams 30×50, q = 3, T1 = 0.5 s, TC = 0.4 s.
fn empty() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.materials.push(Material::concrete("C25/30"));
    model.project.material_data.insert(0, class_of("C25/30", &Ntc2018).expect("NTC 2018").expect("class").data);
    model.sections = vec![Section::rectangular("30x30", 0.30, 0.30), Section::rectangular("30x50", 0.30, 0.50)];
    model.load_cases = vec![LoadCase { name: "E".into(), self_weight_factor: 0.0 }];
    model.project.qx = 3.0;
    model.project.qy = 3.0;
    model.project.fundamental_period = Some(0.5);
    model.project.characteristic_period = Some(0.4);
    model
}

/// Two columns of 3 m five metres apart and the beam on them, 30 kN/m, with the least reinforcement.
fn portal() -> AnalysisModel {
    let mut model = empty();
    let nodes = [(0.0, 0.0), (0.0, 3.0), (5.0, 0.0), (5.0, 3.0)].map(|(x, z)| node(&mut model, x, z, if z == 0.0 { Support::FIXED } else { Support::FREE }));
    add(&mut model, nodes[0], nodes[1], 0, MemberKind::Column);
    add(&mut model, nodes[2], nodes[3], 0, MemberKind::Column);
    add(&mut model, nodes[1], nodes[3], 1, MemberKind::Beam);
    model.member_loads.push(MemberLoad { case: 0, member: 2, global_force_per_length: V3::new(0.0, 0.0, -30_000.0), ..MemberLoad::default() });
    assert_eq!(seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered"), 3);
    model
}

fn report(model: &AnalysisModel) -> VerificationReport {
    verify(model, &solve(model, &Settings::default()).expect("solved"), &Settings::default(), &Ntc2018).expect("checked")
}

fn rule<'a>(report: &'a VerificationReport, member: usize, station: f64, article: &str) -> Option<&'a VerificationEntry> {
    report.entries.iter().find(|entry| {
        entry.member == member && entry.kind == VerificationKind::RcDetailing && (entry.station - station).abs() < 1.0e-9 && entry.formula.contains(article)
    })
}

#[test]
fn every_rule_that_is_not_met_has_its_entry() {
    let mut model = portal();
    // One spacing all along the beam: 20 cm.
    model.member_reinforcement.get_mut(&2).expect("beam").stirrup_blocks.clear();
    let report = report(&model);
    // Column: 4Φ14 = 615.75 mm² on 90 000 mm², 0.684% under 1%.
    let ratio = rule(&report, 0, 1.5, "[7.4.28]").expect("ratio");
    close(ratio.values[0].value, 0.006_841_7);
    close(ratio.values[1].value, 0.01);
    assert!(!ratio.satisfied);
    // Its foot is dissipative, CD"A": the two bars a side are 300 − 60 − 8 = 232 mm apart, 150 allowed.
    let tied = rule(&report, 0, 0.0, "it ≤ 15|20 cm").expect("tied bars");
    close(tied.values[0].value, 0.232);
    close(tied.values[1].value, 0.15);
    // Zone max(300; 2750/6; 450) = 458 mm from the foot: 1.5 m is out of it.
    assert!(rule(&report, 0, 1.5, "it ≤ 15|20 cm").is_none());
    // Beam: Φ12 are no Φ14.
    close(rule(&report, 2, 2.5, "Φ ≥ 14 mm").expect("bars").values[0].value, 0.0);
    // Its zone is 1.5·500 = 750 mm from the face of the column, 150 mm from the node: 0.5 m in, 1.0 m out.
    // s ≤ min(456/4; 175; 6·12 = 72; 24·8) = 72 mm where 100 are asked of CD"B" at most.
    assert!(rule(&report, 2, 0.5, "24 Φst").is_some());
    assert!(rule(&report, 2, 1.0, "24 Φst").is_none());
}

#[test]
fn structures_that_do_not_dissipate_follow_chapter_four() {
    let mut model = portal();
    model.project.non_dissipative = true;
    let report = report(&model);
    let detailing: Vec<_> = report.entries.iter().filter(|entry| entry.kind == VerificationKind::RcDetailing).collect();
    // One entry a section on 11 stations or more of each member, none of them of §7.4.
    assert!((0..3).all(|member| detailing.iter().filter(|entry| entry.member == member).count() >= 11));
    assert!(detailing.iter().all(|entry| entry.formula.contains("§4.1.6")));
    assert!(detailing.iter().filter(|entry| entry.member < 2).all(|entry| entry.satisfied));
    assert!(report.entries.iter().all(|entry| entry.kind != VerificationKind::RcConfinementDuctility));
}

#[test]
fn the_confinement_of_the_base_replaces_the_ductility_check_or_asks_for_it() {
    let mut model = portal();
    model.project.ductility = RcDuctilityClass::Medium;
    model.member_reinforcement.clear();
    seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered");
    let confined = |model: &AnalysisModel| {
        let report = report(model);
        let entry = report.entries.iter().find(|entry| entry.member == 0 && entry.kind == VerificationKind::RcConfinementDuctility).cloned();
        let reason = report.not_verified.iter().find(|check| check.member == Some(0) && check.kind == VerificationKind::RcConfinementDuctility);
        (entry, reason.map(|check| check.reason.clone()))
    };
    // Core 232 mm, Φ8 every 100 mm: ωwd = 4·50.265·232/(232²·100)·391.30/14.167 = 0.23939;
    // α = (1 − 4/6)·(1 − 100/464)² = 0.20511, α·ωwd = 0.049102; 30·6·0.0588·0.00196·300/232 is under 0.035: nothing is asked.
    let (entry, reason) = confined(&model);
    close(entry.expect("entry").values[0].value, 0.049_102);
    assert_eq!(reason, None);
    // 1 MN more: νd = 0.84, 0.37 asked.
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(0.0, 0.0, -1.0e6), moment: V3::ZERO });
    assert_eq!(confined(&model), (None, Some(UnverifiedReason::DuctilityCheckDue)));
    model.project.fundamental_period = None;
    assert_eq!(confined(&model), (None, Some(UnverifiedReason::MissingData)));
}

/// A column 30×30 with 4Φ20, fixed at its foot and loaded at its free top.
fn column(height: f64, force: V3) -> AnalysisModel {
    let mut model = empty();
    let (foot, top) = (node(&mut model, 0.0, 0.0, Support::FIXED), node(&mut model, 0.0, height, Support::FREE));
    add(&mut model, foot, top, 0, MemberKind::Column);
    model.node_loads.push(NodeLoad { case: 0, node: top, force, moment: V3::ZERO });
    seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered");
    let row = |depth| RebarLayerData { position: 0.0, depth, diameter: 0.020, count: 2 };
    model.member_reinforcement.get_mut(&0).expect("reinforcement").longitudinal = vec![row(0.05), row(0.25)];
    model
}

fn bending(report: &VerificationReport, station: f64) -> Vec<[f64; 3]> {
    let at = |entry: &&VerificationEntry| entry.member == 0 && entry.kind == VerificationKind::RcFlexure && (entry.station - station).abs() < 1.0e-9;
    report.entries.iter().filter(at).map(|entry| [0, 1, 5].map(|index| entry.values[index].value)).collect()
}

#[test]
fn compressed_columns_take_the_least_eccentricity() {
    // l0/200 = 6000/200 = 30 mm over 20: 500·0.030 = 15 kN·m about one axis at a time.
    let found = bending(&report(&column(6.0, V3::new(0.0, 0.0, -500.0e3))), 3.0);
    assert_eq!(found.len(), 3);
    for (actual, expected) in found.iter().zip([[0.0, 0.0], [15.0e3, 0.0], [0.0, 15.0e3]]) {
        assert!((actual[0] - 500.0e3).abs() < 1.0 && (actual[1].abs() - expected[0]).abs() < 1.0 && (actual[2].abs() - expected[1]).abs() < 1.0, "{actual:?}");
    }
    // 3 m: 20 mm. The length of the stability data comes first.
    let mut short = column(3.0, V3::new(0.0, 0.0, -500.0e3));
    close(bending(&report(&short), 1.5)[1][1].abs(), 10.0e3);
    let stability = bimopen_structure::RcStabilityInput {
        effective_length: 6.0,
        axial_compression: 500.0e3,
        column_height: 3.0,
        concrete_characteristic_strength: 25.0e6,
        ..Default::default()
    };
    short.member_verification.entry(0).or_default().rc_stability = Some(stability);
    close(bending(&report(&short), 1.5)[1][1].abs(), 15.0e3);
    // A moment beyond N·e, 20 kN·3 m at the foot, and tension ask for nothing.
    assert_eq!(bending(&report(&column(3.0, V3::new(20.0e3, 0.0, -500.0e3))), 0.0).len(), 1);
    assert_eq!(bending(&report(&column(3.0, V3::new(0.0, 0.0, 100.0e3))), 0.0).len(), 1);
}

#[test]
fn the_base_of_ground_floor_columns_takes_the_capacity_of_the_top() {
    let mut model = column(3.0, V3::new(20.0e3, 0.0, -500.0e3));
    model.project.case_limit_states.insert(0, VerificationLimitState::Seismic);
    let area = std::f64::consts::PI * 0.020_f64.powi(2) / 4.0;
    // Pairs at 100 mm from the axis, their outer faces 38 mm from the sides: 102 mm across.
    let bars = [(-0.102, 0.1), (0.102, 0.1), (-0.102, -0.1), (0.102, -0.1)].map(|(x, y)| PolygonBar { x, y, area }).to_vec();
    let section = PolygonRcSection { outline: vec![[-0.15, -0.15], [0.15, -0.15], [0.15, 0.15], [-0.15, 0.15]], bars };
    let materials =
        RcMaterials { concrete_design_strength: 0.85 * 25.0e6 / 1.5, steel_design_strength: 450.0e6 / 1.15, steel_ultimate_strain: None, ..rc::materials() };
    let capacity = |towards| rc_moment_capacity(&section, &materials, 500.0e3, towards).expect("capacity");
    let found = bending(&report(&model), 0.0);
    assert_eq!(found.len(), 3);
    close(found[1][1].abs(), capacity([0.0, 1.0]));
    close(found[2][2].abs(), capacity([1.0, 0.0]));
    // Not at its top, nor without an earthquake, nor on another column.
    assert_eq!(bending(&report(&model), 3.0).iter().filter(|values| values[1].abs() > 30.0e3).count(), 0);
    let mut still = model.clone();
    still.project.case_limit_states.clear();
    assert_eq!(bending(&report(&still), 0.0).len(), 1);
    let below = node(&mut model, 0.0, -3.0, Support::FIXED);
    model.nodes[0].support = Support::FREE;
    add(&mut model, below, 0, 0, MemberKind::Column);
    let reinforcement = model.member_reinforcement[&0].clone();
    model.member_reinforcement.insert(1, reinforcement);
    assert_eq!(bending(&report(&model), 0.0).len(), 1);
}

#[test]
fn columns_buckle_in_the_plane_that_resists_less_under_the_force_of_the_analysis() {
    let mut model = empty();
    model.sections.push(Section::rectangular("30x60", 0.30, 0.60));
    let (foot, head) = (node(&mut model, 0.0, 0.0, Support::FIXED), node(&mut model, 0.0, 3.0, Support::FREE));
    add(&mut model, foot, head, 2, MemberKind::Column);
    model.node_loads.push(NodeLoad { case: 0, node: head, force: V3::new(0.0, 0.0, -1.0e6), moment: V3::ZERO });
    seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered");
    let stability =
        bimopen_structure::RcStabilityInput { effective_length: 6.0, concrete_characteristic_strength: 25.0e6, column_height: 3.0, ..Default::default() };
    model.member_verification.entry(0).or_default().rc_stability = Some(stability);
    let report = report(&model);
    let entry = report.entries.iter().find(|entry| entry.kind == VerificationKind::RcStability).expect("stability");
    // λ = 6/(0.30/√12) = 69.282, against 34.641 in the plane of the 60 cm; M2 = N/r·l0²/10 with the 1000 kN of the analysis.
    close(entry.values[3].value, 69.282_0);
    close(entry.values[0].value, 1.0e6 * entry.values[2].value * 3.6);
}
