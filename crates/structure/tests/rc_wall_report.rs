// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The wall checks of the report on a wall of four storeys whose base is not at zero, NTC 2018 §7.4.4.5.
#[path = "common/code.rs"]
mod code;
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{
    AnalysisModel, LevelData, LoadCase, Material, Member, MemberKind, MemberReinforcementData, MemberVerificationData, Node, NodeLoad, PolygonBar,
    PolygonRcSection, RcDuctilityClass, RcShearReinforcement, RcSlidingInput, RcWallCompressionInput, RcWallKind, RebarLayerData, ResponseSpectrum, Section,
    Settings, SpectrumPoint, Support, UnverifiedReason, V3, VerificationEntry, VerificationKind, VerificationLimitState, VerificationReport, class_of,
    rc_moment_capacity, redesign, solve, verify, verify_all,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_ntc2018::Ntc2018;

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!((actual - expected).abs() <= tolerance * expected.abs().max(1.0), "{actual} instead of {expected}");
}

const PUSH: f64 = 400.0e3;
const WEIGHT: f64 = 1.0e6;

/// Wall 250×4000 from 1 m to 13 m, one member a storey, the second drawn from the top down; pushed along its length at the
/// top. q = 3, T1 = 0.5 s, TC = 0.4 s. Φ20 rows of six at the edges, pairs of Φ12 every 400 mm between.
fn model() -> AnalysisModel {
    let mut model = AnalysisModel {
        materials: vec![Material::concrete("C30/37")],
        sections: vec![Section::rectangular("Wall", 0.25, 4.0)],
        load_cases: vec![LoadCase { name: "E".into(), self_weight_factor: 0.0 }],
        ..AnalysisModel::default()
    };
    model.nodes = (0..5)
        .map(|index| Node {
            name: format!("N{index}"),
            springs: [0.0; 6],
            mass: [0.0; 6],
            position: V3::new(2.0, 0.0, 1.0 + 3.0 * f64::from(index)),
            support: if index == 0 { Support::FIXED } else { Support::default() },
        })
        .collect();
    model.members = (0..4)
        .map(|index| Member {
            name: format!("W{index}"),
            start: if index == 1 { 2 } else { index },
            end: if index == 1 { 1 } else { index + 1 },
            material: 0,
            section: 0,
            kind: MemberKind::Wall,
            releases: [[false; 3]; 2],
            foundation: None,
            source_element: None,
            angle: 0.0,
        })
        .collect();
    model.levels = (0..5).map(|index| LevelData { name: format!("L{index}"), height: 1.0 + 3.0 * f64::from(index), rigid_diaphragm: false }).collect();
    model.node_loads.push(NodeLoad { case: 0, node: 4, force: V3::new(0.0, PUSH, -WEIGHT), moment: V3::ZERO });
    // NTC 2018 §7.4: the rules of the walls of a dissipative structure are of the SLV.
    model.project.case_limit_states.insert(0, VerificationLimitState::Seismic);
    model.project.material_data.insert(0, class_of("C30/37", &Ntc2018).expect("NTC 2018").expect("class").data);
    model.project.qx = 3.0;
    model.project.qy = 2.0;
    model.project.fundamental_period = Some(0.5);
    model.project.characteristic_period = Some(0.4);
    model.project.spectrum = ResponseSpectrum {
        points: [(0.1, 2.0), (0.4, 2.5), (0.5, 2.0), (4.0, 0.1)]
            .into_iter()
            .map(|(period, pseudo_acceleration)| SpectrumPoint { period, pseudo_acceleration })
            .collect(),
        damping_ratio: 0.05,
    };
    for member in 0..4 {
        let row = |depth, count, diameter| RebarLayerData { position: 0.0, depth, diameter, count };
        let mut longitudinal = vec![row(0.1, 6, 0.020), row(3.9, 6, 0.020)];
        longitudinal.extend((1..=9).map(|index| row(0.4 * f64::from(index), 2, 0.012)));
        let shear = RcShearReinforcement { area: 157.08e-6, spacing: 0.20, ..RcShearReinforcement::default() };
        let reinforcement = MemberReinforcementData { longitudinal, shear, stirrup_blocks: Vec::new(), longitudinal_sections: Vec::new() };
        model.member_reinforcement.insert(member, reinforcement);
        model.member_covers.insert(member, 0.040);
        let compression = RcWallCompressionInput { wall_length: 4.0, wall_thickness: 0.25, axial_compression: 0.0, shear_demand: 0.0, critical_region: false };
        model.member_verification.insert(
            member,
            MemberVerificationData { rc_wall_compression: Some(compression), rc_longitudinal_clear_spacing: Some(0.025), ..Default::default() },
        );
    }
    model
}

fn report(model: &AnalysisModel) -> VerificationReport {
    let settings = Settings::default();
    verify(model, &solve(model, &settings).expect("solved"), &settings, &Ntc2018).expect("checked")
}

fn at(report: &VerificationReport, member: usize, station: f64, kind: VerificationKind) -> Vec<&VerificationEntry> {
    report.entries.iter().filter(|entry| entry.member == member && entry.kind == kind && (entry.station - station).abs() < 1.0e-9).collect()
}

/// MRd at the base: bars from the centroid, compression above.
fn base_capacity(model: &AnalysisModel) -> f64 {
    let bars = model.member_reinforcement[&0]
        .longitudinal
        .iter()
        .flat_map(|layer| {
            let bar = PolygonBar { x: 0.0, y: 2.0 - layer.depth, area: std::f64::consts::PI * layer.diameter.powi(2) / 4.0 };
            std::iter::repeat_n(bar, layer.count as usize)
        })
        .collect();
    let outline = vec![[-0.125, -2.0], [0.125, -2.0], [0.125, 2.0], [-0.125, 2.0]];
    // C30/37: fcd = 0.85·30/1.5 = 17 MPa; B450C: 450/1.15.
    let materials = bimopen_structure::RcMaterials {
        concrete_design_strength: 17.0e6,
        steel_design_strength: 450.0e6 / 1.15,
        steel_ultimate_strain: None,
        ..rc::materials()
    };
    rc_moment_capacity(&PolygonRcSection { outline, bars }, &materials, WEIGHT, [0.0, 1.0]).expect("capacity")
}

#[test]
fn every_storey_takes_the_amplification_of_the_base_of_the_whole_wall() {
    let model = model();
    let report = report(&model);
    // hw/lw = 12/4 = 3 > 2: slender though each storey is 3 m long. MEd at the base = 400·12 = 4800 kN·m, Se(TC)/Se(T1) = 1.25.
    let ratio = 1.2 / 3.0 * base_capacity(&model) / (PUSH * 12.0);
    let amplification = (3.0 * (ratio.powi(2) + 0.1 * 1.25_f64.powi(2)).sqrt()).clamp(1.5, 3.0);
    for member in 0..4 {
        for station in [0.0, 1.5, 3.0] {
            let entries = at(&report, member, station, VerificationKind::RcWallShear);
            assert_eq!(entries.len(), 1);
            close(entries[0].values[1].value, amplification, 1.0e-6);
            close(entries[0].values[0].value, amplification * PUSH, 1.0e-6);
        }
    }
}

#[test]
fn the_dissipative_zone_is_measured_from_the_base() {
    let report = report(&model());
    // hcr = max(4; 12/6) = 4 m, held at one storey, 3 m: the web resists 0.4 of the rest there. αc is the same all along.
    let capacity = |member, station| at(&report, member, station, VerificationKind::RcWallCompression)[0].values[0].value;
    let above = capacity(3, 1.5);
    for (member, station, factor) in [(0, 0.0, 0.4), (0, 3.0, 0.4), (1, 3.0, 0.4), (1, 2.7, 1.0), (1, 0.0, 1.0), (2, 0.0, 1.0), (3, 3.0, 1.0)] {
        close(capacity(member, station), factor * above, 1.0e-6);
    }
}

#[test]
fn slender_walls_are_bent_by_the_moved_up_moment() {
    let report = report(&model());
    // The analysis is a straight line, 400·(12 − z): moved up by hcr = 3 m it is 4800 up to 3 m, 400·(12 − z + 3) above.
    for (member, station, expected) in [(0, 3.0, 4800.0e3), (1, 0.0, 3600.0e3), (2, 3.0, 2400.0e3), (3, 3.0, 1200.0e3)] {
        let greatest = at(&report, member, station, VerificationKind::RcFlexure).iter().map(|entry| entry.values[1].value.abs()).fold(0.0, f64::max);
        close(greatest, expected, 1.0e-6);
    }
}

#[test]
fn the_q_of_an_irregular_building_is_that_of_the_code() {
    let mut model = model();
    let solved = [(0, solve(&model, &Settings::default()).expect("solved"))];
    let regular = verify_all(&model, &solved, &Ntc2018).expect("checked");
    // q = 6·0.5 = 3 by this code: the same amplification as the 3 typed in.
    model.project.q_from_code = true;
    model.project.regular_elevation = false;
    model.project.behaviour[0].q0 = 6.0;
    let amplification = |report: &VerificationReport| at(report, 0, 0.0, VerificationKind::RcWallShear)[0].values[1].value;
    let report = |code: &code::Irregular| verify_all(&model, &solved, code).expect("checked");
    close(amplification(&report(&code::Irregular(Some(0.5)))), amplification(&regular), 1.0e-12);
    let silent = report(&code::Irregular(None));
    assert!(silent.entries.iter().all(|entry| entry.kind != VerificationKind::RcWallShear));
    let refused =
        |check: &bimopen_structure::UnverifiedCheck| matches!(&check.reason, UnverifiedReason::Refused { message } if message.contains("irregular buildings"));
    assert!(silent.not_verified.iter().any(|check| check.kind == VerificationKind::RcWallShear && refused(check)));
}

#[test]
fn a_wall_whose_shear_the_code_does_not_give_is_not_verified() {
    let model = model();
    let solved = [(0, solve(&model, &Settings::default()).expect("solved"))];
    let silent = verify_all(&model, &solved, &code::Irregular(None)).expect("checked");
    for kind in [VerificationKind::RcWallShear, VerificationKind::RcFlexure, VerificationKind::RcSeismicAxial] {
        // The bending with the moment of the analysis stays; that with the moved-up one is open.
        assert!(kind == VerificationKind::RcFlexure || silent.entries.iter().all(|entry| entry.kind != kind), "{kind:?}");
        let named = |reason: &UnverifiedReason| matches!(reason, UnverifiedReason::Refused { message } if message.contains("concrete"));
        assert!(silent.not_verified.iter().any(|check| check.member == Some(0) && check.kind == kind && named(&check.reason)), "{kind:?}");
    }
}

#[test]
fn walls_that_cannot_be_checked_stay_in_the_report() {
    let mut model = model();
    model.project.fundamental_period = None;
    let solved = [(0, solve(&model, &Settings::default()).expect("solved"))];
    let open = |model: &AnalysisModel, reason, last| {
        let report = verify_all(model, &solved, &Ntc2018).expect("checked");
        assert!(report.entries.iter().all(|entry| entry.kind != VerificationKind::RcWallShear));
        // The bending with the moved-up moment reads the same demand.
        for kind in [VerificationKind::RcWallShear, VerificationKind::RcFlexure] {
            let named = |member| report.not_verified.iter().any(|check| check.member == Some(member) && check.kind == kind && check.reason == reason);
            assert!((0..=last).all(named), "{kind:?}");
        }
    };
    open(&model, UnverifiedReason::MissingData, 3);
    model.project.fundamental_period = Some(0.5);
    model.project.spectrum.points.clear();
    open(&model, UnverifiedReason::Refused { message: "W0: spettro di risposta non definito".into() }, 0);
    model.project.spectrum = self::model().project.spectrum;
    model.members.push(Member { name: "Twin".into(), ..model.members[0].clone() });
    let report = report(&model);
    assert!(report.not_verified.iter().any(|check| check.member == Some(2) && check.reason == UnverifiedReason::WallNotFollowed));
}

#[test]
fn weakly_reinforced_walls_are_checked_at_both_ends_of_the_axial_range() {
    let mut model = model();
    for design in model.member_verification.values_mut() {
        design.rc_wall_kind = RcWallKind::WeaklyReinforced;
        design.rc_wall_gravity_compression = Some(WEIGHT);
    }
    let checked = report(&model);
    // q = 3 > 2: N = 1000 ± 500 kN, V·(3 + 1)/2, and no moved-up moment.
    let axial: Vec<f64> = at(&checked, 0, 1.5, VerificationKind::RcFlexure).iter().map(|entry| entry.values[0].value).collect();
    for (actual, expected) in axial.iter().zip([1.0e6, 0.5e6, 1.5e6]) {
        close(*actual, expected, 1.0e-6);
    }
    close(at(&checked, 0, 1.5, VerificationKind::RcFlexure)[1].values[1].value.abs(), PUSH * 10.5, 1.0e-6);
    close(at(&checked, 0, 1.5, VerificationKind::RcWallShear)[0].values[0].value, 2.0 * PUSH, 1.0e-6);
    model.member_verification.get_mut(&0).expect("design").rc_wall_gravity_compression = None;
    assert!(report(&model).not_verified.iter().any(|check| check.member == Some(0) && check.reason == UnverifiedReason::MissingData));
}

#[test]
fn the_redesign_of_a_wall_satisfies_its_shear_in_every_storey() {
    let mut model = model();
    model.node_loads[0].force = V3::new(0.0, 300.0e3, -100.0e3);
    for reinforcement in model.member_reinforcement.values_mut() {
        // Two Φ8 every 30 cm.
        reinforcement.shear = RcShearReinforcement { area: 100.53e-6, spacing: 0.30, stirrup_diameter: 0.008, ..RcShearReinforcement::default() };
    }
    let failed = |report: &VerificationReport| report.entries.iter().filter(|entry| entry.kind == VerificationKind::RcWallShear && !entry.satisfied).count();
    let before = report(&model);
    assert!(failed(&before) > 0);
    let web = |model: &AnalysisModel| {
        let layers = model.member_reinforcement[&3].layers_at(0.0);
        layers.iter().filter(|layer| layer.depth > 0.8 && layer.depth < 3.2).map(|layer| f64::from(layer.count) * layer.diameter.powi(2)).sum::<f64>()
    };
    let steel = web(&model);
    // New vertical bars raise MRd at the base and with it the amplified shear: the design settles in a few rounds.
    let mut current = before;
    for _ in 0..4 {
        redesign(&mut model, &current, &Ntc2018).expect("redesigned");
        current = report(&model);
    }
    assert_eq!(failed(&current), 0);
    // The top storey, αs = 0.4: ρh = 0.29% asks for more vertical bars than the 0.23% there were.
    assert!(web(&model) > steel);
}

#[test]
fn shear_with_torsion_in_a_dissipative_wall_is_named_as_not_verified() {
    let mut model = model();
    model.member_verification.get_mut(&0).expect("design").rc_torsion = Some(rc::torsion());
    let report = report(&model);
    let open = |kind| report.not_verified.iter().filter(|check| check.member == Some(0) && check.kind == kind).collect::<Vec<_>>();
    assert!(open(VerificationKind::RcShearTorsion).iter().any(|check| check.reason.message().contains("pareti dissipative")), "{:?}", report.not_verified);
    assert!(!at(&report, 0, 0.0, VerificationKind::RcTorsion).is_empty());
}

#[test]
fn shear_across_the_thickness_is_carried_without_stirrups() {
    let mut model = model();
    assert!(at(&report(&model), 0, 0.0, VerificationKind::RcShear).is_empty());
    model.node_loads[0].force = V3::new(100.0e3, 0.0, -WEIGHT);
    let checked = report(&model);
    let entry = at(&checked, 0, 0.0, VerificationKind::RcShear)[0];
    // d < 200 mm: k = 2; vmin = 0.035·2^1.5·√30 = 0.5422 MPa; σcp = 1 MPa: at least 0.6922·4000·d; the web bars raise it.
    // To the pairs of Φ12, [mm].
    let d = 250.0 - 1000.0 * (model.member_cover(0, &Ntc2018).expect("cover") + model.member_reinforcement[&0].shear.stirrup_bar_diameter()) - 6.0;
    let area = (12.0 * 314.159 + 18.0 * 113.097) / 2.0;
    let ratio = area / (4000.0 * d);
    let expected = ((0.18 * 2.0 * (100.0 * ratio * 30.0_f64).cbrt() / 1.5).max(0.5422) + 0.15) * 4000.0 * d;
    close(entry.values[0].value, 100.0e3, 1.0e-6);
    close(entry.values[1].value, expected, 1.0e-3);
    // At the SLU the same shear, beside none along the wall.
    model.project.case_limit_states.clear();
    let checked = report(&model);
    let entry = at(&checked, 0, 0.0, VerificationKind::RcShear)[0];
    close(entry.values[2].value, expected, 1.0e-3);
    close(entry.utilization, 100.0e3 / expected, 1.0e-3);
    model.project.case_limit_states.insert(0, VerificationLimitState::Seismic);
    // Pulled up by 100 kN: σcp = −0.1 MPa, EN 1992-1-1 §6.2.2(1).
    model.node_loads[0].force = V3::new(100.0e3, 0.0, WEIGHT / 10.0);
    let pulled = expected - 0.15 * 1.1 * 4000.0 * d;
    close(at(&report(&model), 0, 0.0, VerificationKind::RcShear)[0].values[1].value, pulled, 1.0e-3);
}

#[test]
fn outside_the_dissipative_structures_a_wall_has_the_capacity_of_any_member() {
    let mut ultimate = model();
    ultimate.project.case_limit_states.clear();
    let mut elastic = model();
    elastic.project.non_dissipative = true;
    for model in [ultimate, elastic] {
        let checked = report(&model);
        assert!(checked.entries.iter().all(|entry| entry.kind != VerificationKind::RcWallShear && entry.kind != VerificationKind::RcWallCompression));
        assert!(checked.not_verified.iter().all(|check| check.kind != VerificationKind::RcWallShear), "{:?}", checked.not_verified);
        // The shear of the analysis; NTC 2018 [4.1.27], cot θ = 1: 0.9·3.90·(157.08/0.20)·391.3 = 1078.7 kN.
        let entry = at(&checked, 0, 0.0, VerificationKind::RcShear)[0];
        close(entry.values[0].value, PUSH, 1.0e-6);
        close(entry.values[1].value, 1078.7e3, 1.0e-3);
        close(entry.utilization, 400.0 / 1078.7, 1.0e-3);
        // The moment of the analysis at the second storey, 400·(12 − 3), not moved up.
        close(at(&checked, 1, 3.0, VerificationKind::RcFlexure)[0].values[1].value.abs(), 3600.0e3, 1.0e-6);
    }
}

#[test]
fn the_redesign_of_a_wall_satisfies_its_shear_at_the_ultimate_state() {
    let mut model = model();
    model.project.case_limit_states.clear();
    model.node_loads[0].force.y = 600.0e3;
    for reinforcement in model.member_reinforcement.values_mut() {
        // Two Φ8 every 30 cm: 460 kN.
        reinforcement.shear = RcShearReinforcement { area: 100.53e-6, spacing: 0.30, stirrup_diameter: 0.008, ..RcShearReinforcement::default() };
    }
    let failed = |report: &VerificationReport| report.entries.iter().filter(|entry| entry.kind == VerificationKind::RcShear && !entry.satisfied).count();
    let before = report(&model);
    assert!(failed(&before) > 0);
    redesign(&mut model, &before, &Ntc2018).expect("redesigned");
    assert_eq!(failed(&report(&model)), 0);
}

/// The wall of `model` in storeys of `storey` metres, hw = 4·storey over lw = 4 m, without inclined bars at its construction joints.
fn sliding_wall(storey: f64) -> AnalysisModel {
    let mut model = model();
    for index in 0..5 {
        let height = 1.0 + storey * f64::from(index as u8);
        model.nodes[index].position.z = height;
        model.levels[index].height = height;
    }
    for design in model.member_verification.values_mut() {
        design.rc_sliding = Some(RcSlidingInput {
            vertical_area: 0.0058,
            inclined_area: 0.0,
            inclined_angle_degrees: 45.0,
            wall_length: 4.0,
            wall_thickness: 0.25,
            neutral_axis_ratio: 0.3,
            axial_compression: 0.0,
            moment: 0.0,
            shear: 0.0,
            wall_height: None,
        });
    }
    model
}

/// hcr = max(4, 12/6) = 4 m from the base: the first two storeys of 3 m have a section in it, the others none.
#[test]
fn a_wall_names_the_checks_of_its_dissipative_zone_not_asked_for() {
    use VerificationKind::{RcSliding, RcWallCompression, RcWallConfinement};
    let mut model = model();
    let named = |model: &AnalysisModel| {
        let report = report(model);
        [0, 1, 2, 3].map(|member| {
            let kinds = report.notes.iter().filter(|note| note.member == Some(member)).flat_map(|note| note.not_asked.clone());
            kinds.filter(|kind| [RcSliding, RcWallCompression, RcWallConfinement].contains(kind)).collect::<Vec<_>>()
        })
    };
    let base = vec![RcSliding, RcWallConfinement];
    assert_eq!(named(&model), [base.clone(), base, vec![], vec![]]);
    for design in model.member_verification.values_mut() {
        design.rc_wall_compression = None;
        design.rc_cyclic_importance = bimopen_structure::RcElementImportance::Secondary;
    }
    let base = vec![RcWallCompression, RcSliding];
    assert_eq!(named(&model), [base.clone(), base, vec![RcWallCompression], vec![RcWallCompression]]);
    // Its shear has no struts of its own where the structure does not dissipate.
    model.project.non_dissipative = true;
    (model.project.qx, model.project.qy) = (1.0, 1.0);
    assert_eq!(named(&model), [const { Vec::new() }; 4]);
}

/// αs = MEd/(VEd·lw) at the base, as the entry holds them.
fn shear_ratio(entry: &VerificationEntry) -> f64 {
    entry.values[3].value / (entry.values[4].value * 4.0)
}

/// NTC 2018 §7.4.4.5: slender when hw/lw > 2, squat otherwise; §7.4.4.5.1: Vid > VEd/2 for the squat ones.
#[test]
fn inclined_bars_are_due_by_the_height_of_the_wall_and_not_by_its_shear_ratio() {
    // hw/lw = 12/4 = 3, pushed at 6 m: αs = 6/4 = 1.5 of the analysis, less with the amplified shear.
    let mut slender = sliding_wall(3.0);
    slender.node_loads.push(NodeLoad { case: 0, node: 2, force: V3::new(0.0, PUSH, 0.0), moment: V3::ZERO });
    slender.node_loads[0].force.y = 0.0;
    let checked = report(&slender);
    let entry = at(&checked, 0, 0.0, VerificationKind::RcSliding)[0];
    assert!(shear_ratio(entry) <= 1.5 + 1.0e-9, "{}", shear_ratio(entry));
    assert!(entry.utilization <= 1.0 && entry.satisfied && entry.values[5].value == 0.0, "{entry:?}");
    redesign(&mut slender, &checked, &Ntc2018).expect("redesigned");
    assert_eq!(slender.member_verification[&0].rc_sliding.expect("sliding").inclined_area, 0.0);

    // hw/lw = 6/4 = 1.5, bent by a moment at the top: αs above 2.
    let mut squat = sliding_wall(1.5);
    squat.node_loads[0].force.y = PUSH / 4.0;
    squat.node_loads[0].moment = V3::new(-4.0e6, 0.0, 0.0);
    let checked = report(&squat);
    let entry = at(&checked, 0, 0.0, VerificationKind::RcSliding)[0];
    assert!(shear_ratio(entry) > 2.0, "{}", shear_ratio(entry));
    assert!(entry.utilization <= 1.0 && !entry.satisfied && entry.values[5].value == 1.0, "{entry:?}");
    redesign(&mut squat, &checked, &Ntc2018).expect("redesigned");
    let entries = report(&squat).entries;
    assert!(entries.iter().filter(|entry| entry.kind == VerificationKind::RcSliding).all(|entry| entry.satisfied));
    // Vid = fyd·Asi·cos 45° > VEd/2.
    let area = squat.member_verification[&0].rc_sliding.expect("sliding").inclined_area;
    assert!(391.3e6 * area * 45.0_f64.to_radians().cos() > 0.5 * entry.values[4].value, "{area}");
}

/// The length and the thickness of the sliding plane are those of the section: 4.00 × 0.25 m.
#[test]
fn the_sliding_plane_has_the_size_of_the_model() {
    // Pushed at the top of 6 m: squat by the model, slender by a length of 2 m.
    let model = sliding_wall(1.5);
    let declared = |length: f64, thickness: f64| {
        let mut model = model.clone();
        for design in model.member_verification.values_mut() {
            let input = design.rc_sliding.as_mut().expect("sliding");
            (input.wall_length, input.wall_thickness) = (length, thickness);
        }
        model
    };
    let entry = |model: &AnalysisModel| at(&report(model), 0, 0.0, VerificationKind::RcSliding)[0].clone();
    let expected = entry(&model);
    assert_eq!(expected.values.len(), 6);
    // Within a millimetre nothing is said, and the size of the model is the one read all the same.
    assert_eq!(entry(&declared(4.0009, 0.2491)), expected);
    let other = entry(&declared(2.0, 0.30));
    assert_eq!((other.utilization, other.satisfied), (expected.utilization, expected.satisfied));
    assert_eq!(other.values[..6], expected.values[..]);
    let named: Vec<_> = other.values[6..].iter().map(|value| (value.label.as_str(), value.value)).collect();
    assert_eq!(named, [("lw data, sostituita da quella del modello [m]", 2.0), ("bw dato, sostituito da quello del modello [m]", 0.30)]);

    let bars = |mut model: AnalysisModel| {
        let checked = report(&model);
        redesign(&mut model, &checked, &Ntc2018).expect("redesigned");
        assert!(report(&model).entries.iter().filter(|entry| entry.kind == VerificationKind::RcSliding).all(|entry| entry.satisfied));
        model.member_verification[&0].rc_sliding.expect("sliding").inclined_area
    };
    let area = bars(model.clone());
    assert!(area > 0.0);
    assert_eq!(bars(declared(2.0, 0.30)), area);
}

/// NTC 2018 tab. 7.2.I: 1.20 for the walls in CD"A", a dash in CD"B", where the value is a choice of the library and the report says it.
#[test]
fn an_overstrength_that_the_table_does_not_write_is_told_as_a_choice() {
    let notes = |model: &AnalysisModel, norm: &dyn NormPlugin| {
        let settings = Settings::default();
        let report = verify(model, &solve(model, &settings).expect("solved"), &settings, norm).expect("checked");
        report.notes.into_iter().filter(|note| note.kind == VerificationKind::RcWallShear).map(|note| note.message).collect::<Vec<_>>()
    };
    let mut medium = model();
    medium.project.ductility = RcDuctilityClass::Medium;
    let told = |wall: usize| {
        format!("W{wall}: NTC 2018 tab. 7.2.I non dà γRd per il taglio delle pareti in questa classe di duttilità: 1.20 è una scelta della libreria")
    };
    assert_eq!(notes(&medium, &Ntc2018), [0, 1, 2, 3].map(told));
    // A code that has the value and declares no choice.
    assert_eq!(notes(&medium, &code::Irregular(Some(1.0))), Vec::<String>::new());
    let mut high = medium.clone();
    high.project.ductility = RcDuctilityClass::High;
    let mut elastic = medium.clone();
    elastic.project.non_dissipative = true;
    let mut weak = medium;
    weak.member_verification.values_mut().for_each(|design| design.rc_wall_kind = RcWallKind::WeaklyReinforced);
    for model in [high, elastic, weak] {
        assert_eq!(notes(&model, &Ntc2018), Vec::<String>::new());
    }
}

/// The words on γRd are of the code that declares the choice, whatever the class of the building.
#[test]
fn the_shear_of_a_wall_names_the_choice_of_overstrength_only_for_its_code() {
    let formulas = |ductility: RcDuctilityClass, norm: &dyn NormPlugin| {
        let mut model = model();
        model.project.ductility = ductility;
        let settings = Settings::default();
        let report = verify(&model, &solve(&model, &settings).expect("solved"), &settings, norm).expect("checked");
        let mut formulas: Vec<_> = report.entries.into_iter().filter(|entry| entry.kind == VerificationKind::RcWallShear).map(|entry| entry.formula).collect();
        formulas.dedup();
        formulas
    };
    for ductility in [RcDuctilityClass::High, RcDuctilityClass::Medium] {
        let own = "Parete: taglio amplificato/capacità; scelte della libreria: γRd 1,20 anche in CD«B», q maggiore, piano lordo, ρl tese e ρv d'anima";
        assert_eq!(formulas(ductility, &Ntc2018), [own]);
        let other = "Parete: taglio amplificato/capacità; scelte della libreria: q maggiore, piano lordo, ρl tese e ρv d'anima";
        assert_eq!(formulas(ductility, &code::Irregular(Some(1.0))), [other]);
    }
}
