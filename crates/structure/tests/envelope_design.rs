// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Beams laid out from the envelope of their forces, against hand values.
#[path = "common/other_code.rs"]
mod other_code;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisModel, LoadCase, Material, Member, MemberKind, MemberLoad, Node, RcShearReinforcement, Section, Settings, Support, class_of,
    design_beams_from_envelope, seed_minimum_reinforcement, solve,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_ntc2018::Ntc2018;
use other_code::OtherMembers;

/// A 6 m beam 30×50 in C25/30 on two supports under 30 kN/m.
fn simple_beam() -> AnalysisModel {
    let hinge = Support { ux: true, uy: true, uz: true, rx: true, ry: false, rz: false };
    let roller = Support { ux: false, uy: true, uz: true, rx: false, ry: false, rz: false };
    let node = |x: f64, support| Node { name: String::new(), position: V3::new(x, 0.0, 0.0), support, springs: [0.0; 6], mass: [0.0; 6] };
    let mut model = AnalysisModel {
        materials: vec![Material::concrete("C25/30")],
        sections: vec![Section::rectangular("30x50", 0.30, 0.50)],
        load_cases: vec![LoadCase { name: "Q".into(), self_weight_factor: 0.0 }],
        nodes: vec![node(0.0, hinge), node(6.0, roller)],
        members: vec![Member {
            name: "T1".into(),
            start: 0,
            end: 1,
            material: 0,
            section: 0,
            kind: MemberKind::Beam,
            releases: [[false; 3]; 2],
            foundation: None,
            source_element: None,
            angle: 0.0,
        }],
        ..AnalysisModel::default()
    };
    model.project.material_data.insert(0, class_of("C25/30", &Ntc2018).expect("NTC 2018").expect("class").data);
    model.member_loads.push(MemberLoad { case: 0, member: 0, global_force_per_length: V3::new(0.0, 0.0, -30_000.0), ..MemberLoad::default() });
    model
}

#[test]
fn a_simple_beam_gets_bottom_bars_for_ql2_over_8_and_stirrups_for_ql_over_2() {
    let mut model = simple_beam();
    assert_eq!(seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered"), 1);
    let results = solve(&model, &Settings::default()).expect("solved");
    let designs = design_beams_from_envelope(&mut model, &[(0, results)], &Ntc2018).expect("designed").beams;
    let design = &designs[0];

    // M = q·L²/8 = 135 kN·m in the span, no hogging; V = q·L/2 = 90 kN at the supports.
    assert!((design.sagging - 135_000.0).abs() < 500.0, "sagging {}", design.sagging);
    assert!(design.hogging < 1_000.0, "hogging {}", design.hogging);
    assert!((design.shear - 90_000.0).abs() < 500.0, "shear {}", design.shear);

    // As = M/(0.9·d·fyd), fyd = 450/1.15 MPa; φ12 bars.
    let fyd = 450.0e6 / 1.15;
    let area = 135_000.0 / (0.9 * design.effective_depth * fyd);
    assert!((design.bottom_area - area).abs() / area < 0.005);
    let bar = std::f64::consts::PI * 0.012 * 0.012 / 4.0;
    assert_eq!(design.bottom_bars.1, (area / bar).ceil() as u32, "bottom bars in the span");
    assert_eq!(design.top_bars.1, design.top_bars.0, "no additional top bars without hogging");

    // The additional bottom bars stay in the span: the ends keep the continuous ones.
    let reinforcement = &model.member_reinforcement[&0];
    let sections = reinforcement.sections();
    let bottom_at = |fraction: f64| {
        let section = sections.iter().rfind(|section| section.start <= fraction).expect("section");
        section.layers.iter().max_by(|a, b| a.depth.total_cmp(&b.depth)).expect("bottom").count
    };
    assert_eq!(bottom_at(0.0), design.bottom_bars.0);
    assert_eq!(bottom_at(0.5), design.bottom_bars.1);

    // s = 0.9·d·Asw·fyd/V with two φ8 legs, rounded down to 2.5 cm, and closer at the supports than in the span.
    let needed = 0.9 * design.effective_depth * 2.0 * std::f64::consts::PI * 0.008 * 0.008 / 4.0 * fyd / 90_000.0;
    assert!(design.closest_spacing <= needed + 1.0e-9, "{} against {needed}", design.closest_spacing);
    let blocks = reinforcement.blocks();
    let spacing_at = |fraction: f64| blocks.iter().rfind(|block| block.start <= fraction).expect("block").spacing;
    assert!(spacing_at(0.0) < spacing_at(0.5));
}

/// NTC 2018 [4.1.30] and [4.1.27]: a1 = 0.9·d·cot θ/2 = 0.21 m with cot θ = 1 and 0.41 m with 2, one station of 0.15 m or two. The
/// continuous 2φ12 carry 36.5 kNm, less than M(0.45) = 15·0.45·5.55 = 37.5 kNm and more than M(0.30) = 25.7: the additional bars start
/// half a station before 0.30 m or before 0.15 m, 0.0375 or 0.0125 of the length. With 2 the stirrups are twice as far apart.
#[test]
fn flatter_struts_shift_the_moments_further_and_need_fewer_stirrups() {
    let designed = |cot_theta: f64, norm: &dyn NormPlugin| {
        let mut model = simple_beam();
        seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered");
        let given = model.member_reinforcement.get_mut(&0).expect("seeded");
        given.shear.cot_theta = cot_theta;
        given.shear.spacing = 1.0;
        given.stirrup_blocks.clear();
        let results = solve(&model, &Settings::default()).expect("solved");
        let design = design_beams_from_envelope(&mut model, &[(0, results)], norm).expect("designed").beams.remove(0);
        let sections = model.member_reinforcement[&0].sections();
        let more = sections.iter().find(|section| section.layers.iter().any(|layer| layer.count > design.bottom_bars.0)).expect("additional bars");
        (more.start, design.closest_spacing, design.effective_depth)
    };
    let (upright, flat) = (designed(1.0, &Ntc2018), designed(2.0, &Ntc2018));
    assert!((upright.0 - 0.0375).abs() < 1.0e-9 && (flat.0 - 0.0125).abs() < 1.0e-9, "{} and {}", upright.0, flat.0);
    let spacing = |lever_arm: f64, cot_theta: f64| {
        let area = std::f64::consts::PI * 0.008 * 0.008 / 2.0;
        (lever_arm * flat.2 * cot_theta * area * 450.0e6 / 1.15 / 90_000.0 / 0.025).floor() * 0.025
    };
    assert!((upright.1 - spacing(0.9, 1.0)).abs() < 1.0e-9 && (flat.1 - spacing(0.9, 2.0)).abs() < 1.0e-9, "{} and {}", upright.1, flat.1);
    // Without its own angle, that of the code: 2 for the invented one, with a lever arm of 0.8·d.
    let other = designed(0.0, &OtherMembers).1;
    assert!((other - spacing(0.8, 2.0)).abs() < 1.0e-9, "{other}");
}

/// VRcd = 0.9·d·b·0.5·fcd·cot θ/(1 + cot² θ), fcd = 0.85·25/1.5 MPa: half of the rest with cot θ = 1, 0.4 of it with 2. A shear of
/// 0.45 is drawn with the first and refused with the second, one of 0.39 is drawn with both.
#[test]
fn a_beam_whose_struts_are_too_weak_is_named_and_not_drawn() {
    let designed = |cot_theta: f64, share: f64| {
        let mut model = simple_beam();
        seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered");
        let given = model.member_reinforcement.get_mut(&0).expect("seeded");
        given.shear.cot_theta = cot_theta;
        let depth = given.longitudinal.iter().map(|layer| layer.depth).fold(0.0, f64::max);
        let shear = share * 0.9 * depth * 0.30 * 0.5 * 0.85 * 25.0e6 / 1.5;
        let given = given.clone();
        model.member_loads[0].global_force_per_length = V3::new(0.0, 0.0, -shear / 3.0);
        let results = solve(&model, &Settings::default()).expect("solved");
        let design = design_beams_from_envelope(&mut model, &[(0, results)], &Ntc2018).expect("designed");
        (design, model.member_reinforcement[&0] == given)
    };
    for (cot_theta, share) in [(1.0, 0.45), (2.0, 0.39)] {
        let (design, kept) = designed(cot_theta, share);
        assert!(design.left.is_empty() && design.beams.len() == 1 && !kept, "{design:?}");
    }
    let (design, kept) = designed(2.0, 0.45);
    assert!(design.beams.is_empty() && kept);
    let [(0, reason)] = &design.left[..] else { panic!("{:?}", design.left) };
    assert!(reason.starts_with("T1: ") && reason.contains("puntone"), "{reason}");
}

/// Two legs of 8 mm given by their area alone: z·Asw·fyd/V = 0.9·d·100.5·391.3/90 kN, not the 56.5 mm² of two of 6 mm.
#[test]
fn stirrups_given_by_their_area_are_spaced_for_that_area() {
    let mut model = simple_beam();
    seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered");
    let given = model.member_reinforcement.get_mut(&0).expect("seeded");
    given.shear = RcShearReinforcement { area: 100.5e-6, spacing: 1.0, stirrup_diameter: 0.0, ..given.shear };
    given.stirrup_blocks.clear();
    let results = solve(&model, &Settings::default()).expect("solved");
    let design = design_beams_from_envelope(&mut model, &[(0, results)], &Ntc2018).expect("designed").beams.remove(0);
    let needed = 0.9 * design.effective_depth * 100.5e-6 * 450.0e6 / 1.15 / 90_000.0;
    assert!((design.closest_spacing - (needed / 0.025).floor() * 0.025).abs() < 1.0e-9, "{} and {needed}", design.closest_spacing);
}
