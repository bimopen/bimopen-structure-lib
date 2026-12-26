// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The code minimum as a starting point and the redesign from the checks, moved from the bench.
use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisModel, BarHost, LoadCase, Material, Member, MemberKind, MemberLoad, Node, NodeLoad, RcDuctilityClass, Section, Settings, Support, VerificationKind,
    VerificationReport, class_of, detail_model, redesign, seed_minimum_reinforcement, solve, verify_all,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[path = "common/other_code.rs"]
mod other_code;

/// Two 3 m columns 30×30 five metres apart and a 30×50 beam with 30 kN/m on top, C25/30.
fn portal() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.materials.push(Material::concrete("C25/30"));
    model.project.material_data.insert(0, class_of("C25/30", &Ntc2018).expect("NTC 2018").expect("class").data);
    model.sections.push(Section::rectangular("30x30", 0.30, 0.30));
    model.sections.push(Section::rectangular("30x50", 0.30, 0.50));
    let mut node = |x: f64, z: f64, support: Support| {
        model.nodes.push(Node { name: format!("N{}", model.nodes.len() + 1), position: V3::new(x, 0.0, z), support, springs: [0.0; 6], mass: [0.0; 6] });
        model.nodes.len() - 1
    };
    let (a, b, c, d) = (node(0.0, 0.0, Support::FIXED), node(0.0, 3.0, Support::FREE), node(5.0, 0.0, Support::FIXED), node(5.0, 3.0, Support::FREE));
    for (start, end, section, kind) in [(a, b, 0, MemberKind::Column), (c, d, 0, MemberKind::Column), (b, d, 1, MemberKind::Beam)] {
        let index = model.members.len();
        model.members.push(Member {
            name: format!("{}", index + 1),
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
    model.load_cases = vec![LoadCase { name: "G".into(), self_weight_factor: 1.0 }];
    model.member_loads.push(MemberLoad { case: 0, member: 2, global_force_per_length: V3::new(0.0, 0.0, -30_000.0), ..MemberLoad::default() });
    model
}

#[test]
fn members_without_reinforcement_start_from_the_code_minimum() {
    let mut model = portal();
    assert_eq!(seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered"), 3);
    // Beam: d = 50 − 3 − 0.8 − 0.6 = 45.6 cm; As,min = 0.26·2.565/450·30·45.6 = 2.03 cm² → 2φ12 per face;
    // stirrups 2 legs φ8: Asw = 2·50.27 = 100.53 mm²; NTC 2018 §4.1.6.1.1: Ast >= 1.5·300 = 450 mm²/m
    // -> s <= 100.53/450 = 0.2234 m, also <= 0.8·45.6 = 36.5 cm and <= 1/3 m -> 22.3 → 20 cm (5 cm steps).
    // (The former 30 cm gave 335 mm²/m < 450 mm²/m.)
    let beam = &model.member_reinforcement[&2];
    assert_eq!(beam.longitudinal.iter().map(|layer| (layer.count, (layer.diameter * 1000.0).round() as i64)).collect::<Vec<_>>(), [(2, 12), (2, 12)]);
    assert!((beam.longitudinal[0].depth - 0.044).abs() < 1.0e-12 && (beam.longitudinal[1].depth - 0.456).abs() < 1.0e-12);
    assert!((beam.shear.spacing - 0.20).abs() < 1.0e-12);
    assert!((beam.shear.area - 2.0 * std::f64::consts::PI * 0.008 * 0.008 / 4.0).abs() < 1.0e-15);
    assert!(beam.shear.area / beam.shear.spacing >= 1.5e-3 * 0.30);
    // Column: 0.003·900 cm² = 2.7 cm², half per face → 2φ14 per face; stirrups at 12·1.4 = 16.8 → 15 cm.
    let column = &model.member_reinforcement[&0];
    assert_eq!(column.longitudinal[0].count, 2);
    assert!((column.shear.spacing - 0.15).abs() < 1.0e-12);
    // The stirrup area matches the seeded φ8 (not the 157 mm² default of 2φ10).
    assert!((column.shear.area - 2.0 * std::f64::consts::PI * 0.008 * 0.008 / 4.0).abs() < 1.0e-15);
    // Members that have reinforcement keep it.
    assert_eq!(seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered"), 0);
}

/// Three φ16 per face in the beam and φ20 in the columns, φ10 with four legs, by steps of 10 cm. Beam: d = 50 − 3 − 1 − 0.8 = 45.2 cm,
/// 4·78.54 = 314.16 mm² over 450 mm²/m, 0.8·d and 1/3 m → 30 cm. Columns: 12·2.0 = 24 → 20 cm.
#[test]
fn another_code_starts_from_its_own_bars() {
    let mut model = portal();
    assert_eq!(seed_minimum_reinforcement(&mut model, &other_code::OtherMembers).expect("covered"), 3);
    let bars = |member: usize| {
        let data = &model.member_reinforcement[&member];
        let millimetres = |value: f64| (value * 1000.0).round() as i64;
        let layer = data.longitudinal[0];
        (layer.count, millimetres(layer.diameter), millimetres(layer.depth), millimetres(data.shear.spacing), data.shear.stirrup_legs_x)
    };
    assert_eq!((bars(2), bars(0)), ((3, 16, 48, 300, 4), (3, 20, 50, 200, 4)));
    let joint = &model.node_reinforcement[&1];
    assert_eq!((joint.diameter, joint.legs_x, joint.legs_y), (0.010, 4, 4));
    let mut model = portal();
    assert!(seed_minimum_reinforcement(&mut model, &bimopen_structure_norm_sample::SampleCode).is_err());
}

#[test]
fn the_redesign_raises_what_the_checks_need_and_the_bars_are_drawn() {
    let mut model = portal();
    seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered");
    let results = solve(&model, &Settings::default()).expect("solved");
    let report = verify_all(&model, &[(0, results)], &Ntc2018).expect("checked");
    assert!(report.entries.iter().any(|entry| entry.member == 2 && !entry.satisfied), "the minimum is not enough under 30 kN/m");
    let before: u32 = model.member_reinforcement[&2].longitudinal.iter().map(|layer| layer.count).sum();
    // The distance between the bars is the designer's: without it that member keeps its bars and says so, the others go on.
    let mut partial = model.clone();
    for member in 0..2 {
        partial.member_verification.entry(member).or_default().rc_longitudinal_clear_spacing = Some(0.025);
    }
    let outcome = redesign(&mut partial, &report, &Ntc2018).expect("redesigned");
    let [(2, error)] = &outcome.left[..] else { panic!("{:?}", outcome.left) };
    assert!(error.contains("distanza minima tra le barre"), "{error}");
    assert_eq!(partial.member_reinforcement[&2].sections()[0].layers, model.member_reinforcement[&2].sections()[0].layers);
    for member in 0..3 {
        model.member_verification.entry(member).or_default().rc_longitudinal_clear_spacing = Some(0.025);
    }
    let outcome = redesign(&mut model, &report, &Ntc2018).expect("redesigned");
    assert!(outcome.changed > 0 && outcome.left.is_empty(), "{outcome:?}");
    let after: u32 = model.member_reinforcement[&2].sections().iter().flat_map(|section| section.layers.iter()).map(|layer| layer.count).max().unwrap_or(0);
    assert!(after >= before / 2, "{before} → {after}");
    // The checks pass after the redesign for bending.
    let results = solve(&model, &Settings::default()).expect("solved again");
    let report = verify_all(&model, &[(0, results)], &Ntc2018).expect("checked again");
    assert!(report.entries.iter().filter(|entry| entry.kind == VerificationKind::RcFlexure).all(|entry| entry.satisfied));
    let rebar = detail_model(&model, &Ntc2018);
    assert!(rebar.bars_of(BarHost::Member(2)).count() > 0);
    assert!(rebar.bars_of(BarHost::Member(0)).count() > 0);
}

#[test]
fn the_first_stirrups_follow_the_ductility_class_from_the_faces() {
    let blocks = |class| {
        let mut model = portal();
        model.project.ductility = class;
        seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered");
        [0, 2].map(|member| model.member_reinforcement[&member].stirrup_blocks.iter().map(|block| (block.start, block.spacing)).collect::<Vec<_>>())
    };
    let close = |found: &[(f64, f64)], expected: &[(f64, f64)]| {
        assert_eq!(found.len(), expected.len());
        assert!(found.iter().zip(expected).all(|(a, b)| (a.0 - b.0).abs() < 1.0e-9 && (a.1 - b.1).abs() < 1.0e-9), "{found:?}");
    };
    // Column, 3 m, half the beam (25 cm) at its top: zone max(30; 275/6; 45) = 45.83 cm.
    let column = 2.75 / 6.0;
    let ends = [column / 3.0, 1.0 - (0.25 + column) / 3.0];
    // Beam, 5 m between 30 cm columns: zones from 15 cm, 1.5·50 cm in class A and 50 cm in class B.
    // A: min(30/3; 12.5; 6·1.4 = 8.4) → 7.5 cm; min(45.6/4; 17.5; 6·1.2 = 7.2; 24·0.8) → 5 cm.
    let [a, beam] = blocks(RcDuctilityClass::High);
    close(&a, &[(0.0, 0.075), (ends[0], 0.15), (ends[1], 0.075)]);
    close(&beam, &[(0.0, 0.05), (0.18, 0.20), (0.82, 0.05)]);
    // B: min(30/2; 17.5; 8·1.4 = 11.2) → 10 cm; min(11.4; 22.5; 8·1.2 = 9.6; 19.2) → 7.5 cm.
    let [b, beam] = blocks(RcDuctilityClass::Medium);
    close(&b, &[(0.0, 0.10), (ends[0], 0.15), (ends[1], 0.10)]);
    close(&beam, &[(0.0, 0.075), (0.13, 0.20), (0.87, 0.075)]);
}

/// The portal pushed by 40 kN in its plane and by 40 kN across it on each column.
#[test]
fn the_redesign_counts_the_moments_about_both_axes() {
    let mut model = portal();
    for (node, force) in [(1, V3::new(40.0e3, 40.0e3, 0.0)), (3, V3::new(0.0, 40.0e3, 0.0))] {
        model.node_loads.push(NodeLoad { case: 0, node, force, moment: V3::ZERO });
    }
    for member in 0..3 {
        model.member_verification.entry(member).or_default().rc_longitudinal_clear_spacing = Some(0.025);
    }
    seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered");
    let check = |model: &AnalysisModel| {
        let results = solve(model, &Settings::default()).expect("solved");
        verify_all(model, &[(0, results)], &Ntc2018).expect("checked")
    };
    let failed = |report: &VerificationReport| report.entries.iter().filter(|entry| entry.kind == VerificationKind::RcFlexure && !entry.satisfied).count();
    let mut report = check(&model);
    assert!(failed(&report) > 0);
    for _ in 0..3 {
        redesign(&mut model, &report, &Ntc2018).expect("redesigned");
        report = check(&model);
    }
    assert_eq!(failed(&report), 0);
}
