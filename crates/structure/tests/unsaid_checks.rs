// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A check that is due leaves a result or the reason why it was not run: it never drops out of the report.
#[path = "common/buildings.rs"]
mod buildings;
#[path = "common/code.rs"]
#[allow(dead_code)]
mod code;
#[path = "common/other_code.rs"]
mod other_code;
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{
    AnalysisModel, FoundationSoilVerificationData, FoundationVerificationData, MasonryConcentratedLoad, Material, MaterialData, MaterialKind, Member,
    MemberKind, MemberPointLoad, MemberReinforcementData, MemberVerificationData, NodeLoad, PileGeotechnicalVerificationData, PileHead, PilePressure,
    ProfileData, ProfileKind, RcCouplingBeamRedistributionInput, RcDuctilityClass, RcJointCompressionInput, RcJointLocation, RcJointTensionInput,
    RcPunchingInput, RcPunchingReinforcement, RcShearReinforcement, RebarLayerData, Section, Settings, SoilLayer, SteelShearPanel, Stratigraphy, Support, V3,
    VerificationKind as Kind, VerificationLimitState, VerificationReport, class_of, solve, verify, verify_all, verify_combination,
};
use bimopen_structure_norm_api::{
    Answer, DriftLimit, DriftLimitKind, DurabilityRules, NormDescriptor, NormPlugin, SeismicLimitState, SeismicRules, UsageClass,
};
use bimopen_structure_norm_eurocode::Eurocode;
use bimopen_structure_norm_ntc2018::Ntc2018;
use buildings::{bar, footing, joint, push};
use other_code::OtherMembers;

/// A member 3 m high, fixed at its foot, under 40 kN and 5 kN sideways along both axes, at the ultimate state.
fn upright(section: Section, data: MaterialData, kind: MemberKind) -> AnalysisModel {
    let materials = vec![Material { elastic_modulus: 30.0e9, poisson: 0.2, ..Default::default() }];
    let mut model = AnalysisModel { materials, sections: vec![section], ..Default::default() };
    model.project.material_data.insert(0, data);
    let foot = joint(&mut model, 0.0, 0.0, 0.0, Support::FIXED);
    let head = joint(&mut model, 0.0, 0.0, 3.0, Support::FREE);
    bar(&mut model, foot, head, 0, 0, kind);
    model.load_cases = vec![buildings::case("G", 0.0)];
    push(&mut model, 0, head, V3::new(5.0e3, 5.0e3, -40.0e3));
    model
}

fn concrete() -> MaterialData {
    class_of("C25/30", &Ntc2018).expect("NTC 2018").expect("class").data
}

/// A concrete column that asks for every check with data of its own.
fn column(section: Section) -> AnalysisModel {
    let mut model = upright(section, concrete(), MemberKind::Column);
    let layer = |depth| RebarLayerData { position: 0.0, depth, diameter: 0.016, count: 3 };
    let shear = RcShearReinforcement { area: 1.0e-4, spacing: 0.10, stirrup_diameter: 0.008, ..Default::default() };
    let longitudinal = vec![layer(0.05), layer(0.35)];
    model.member_reinforcement.insert(0, MemberReinforcementData { longitudinal, shear, stirrup_blocks: Vec::new(), longitudinal_sections: Vec::new() });
    let tension = RcJointTensionInput {
        stirrup_area: 800.0e-6,
        stirrup_strength: 400.0e6,
        upper_beam_area: 300.0e-6,
        lower_beam_area: 200.0e-6,
        longitudinal_strength: 450.0e6,
        normalized_axial_force: 0.2,
        location: RcJointLocation::Interior,
        ductility_class: RcDuctilityClass::High,
    };
    let compression = RcJointCompressionInput {
        shear_demand: 0.0,
        concrete_design_strength: 14.17e6,
        concrete_characteristic_strength: 25.0e6,
        column_width: 0.4,
        beam_width: 0.3,
        column_depth: 0.4,
        reinforcement_depth: 0.35,
        normalized_axial_force: 0.2,
        location: RcJointLocation::Interior,
    };
    let design = MemberVerificationData {
        rc_torsion: Some(rc::torsion()),
        rc_stability: Some(rc::stability()),
        rc_cyclic_section: Some(rc::cyclic_section()),
        rc_punching: Some(punching()),
        rc_punching_reinforcement: Some(stirrups()),
        rc_joint_tension: Some(tension),
        rc_joint_compression: Some(compression),
        rc_coupling_redistribution: Some(RcCouplingBeamRedistributionInput {
            original_action: 0.0,
            redistributed_action: 1.0e3,
            original_base_axial: 0.0,
            redistributed_base_axial: 40.0e3,
        }),
        ..Default::default()
    };
    model.member_verification.insert(0, design);
    model
}

fn punching() -> RcPunchingInput {
    RcPunchingInput {
        column_width: 0.4,
        column_height: 0.4,
        effective_depth: 0.2,
        reinforcement_ratio_x: 0.01,
        reinforcement_ratio_y: 0.01,
        average_compression: 0.0,
        shear_force: 0.0,
    }
}

fn stirrups() -> RcPunchingReinforcement {
    RcPunchingReinforcement { area: 4.0e-4, radial_spacing: 0.10, angle_degrees: 90.0 }
}

const OF_THE_DATA: [Kind; 10] = [
    Kind::RcTorsion,
    Kind::RcShearTorsion,
    Kind::RcStability,
    Kind::RcCyclicShear,
    Kind::RcCouplingRedistribution,
    Kind::RcJointTension,
    Kind::RcJointCompression,
    Kind::RcPunching,
    Kind::RcPunchingFace,
    Kind::RcPunchingReinforced,
];

fn report(model: &AnalysisModel, code: &dyn NormPlugin) -> VerificationReport {
    let settings = Settings::default();
    verify(model, &solve(model, &settings).expect("solved"), &settings, code).expect("verified")
}

/// The reasons of a kind left undone; none when it was run.
fn open(report: &VerificationReport, kind: Kind) -> Vec<String> {
    report.not_verified.iter().filter(|check| check.kind == kind).map(|check| check.reason.message()).collect()
}

fn run(report: &VerificationReport, kind: Kind) -> bool {
    report.entries.iter().any(|entry| entry.kind == kind)
}

fn all_open(report: &VerificationReport, kinds: &[Kind], reason: &str) {
    for kind in kinds {
        let said = open(report, *kind);
        assert!(!run(report, *kind) && said.iter().any(|said| said.contains(reason)), "{kind:?}: {said:?}");
    }
}

#[test]
fn a_cover_on_which_the_code_is_silent_leaves_the_punching_not_verified() {
    let report = report(&column(Section::rectangular("40x40", 0.4, 0.4)), &code::Irregular(None));
    all_open(&report, &OF_THE_DATA, "environments of the exposure classes");
    all_open(&report, &[Kind::RcFlexure, Kind::RcShear, Kind::RcDetailing], "environments of the exposure classes");
}

#[test]
fn a_section_of_unknown_shape_leaves_the_punching_not_verified() {
    let mut section = Section::rectangular("40x40", 0.4, 0.4);
    // Its area contradicts its name and inertias: no shape goes with them.
    section.area *= 0.7;
    let model = column(section);
    let report = report(&model, &Ntc2018);
    let unknown = bimopen_structure::UnverifiedReason::UnknownShape.message();
    all_open(&report, &OF_THE_DATA, &unknown);
    all_open(&report, &[Kind::RcFlexure, Kind::RcShear, Kind::RcDetailing], &unknown);
}

#[test]
fn a_round_section_leaves_each_check_written_for_rectangles_not_verified() {
    let model = column(Section::circular("D40", 0.2));
    let report = report(&model, &Ntc2018);
    assert!(run(&report, Kind::RcFlexure));
    all_open(&report, &OF_THE_DATA, &bimopen_structure::UnverifiedReason::ShapeNotCovered.message());
}

#[test]
fn a_member_without_bars_names_every_check_it_asks_for() {
    let mut model = column(Section::rectangular("40x40", 0.4, 0.4));
    model.member_reinforcement.clear();
    let report = report(&model, &Ntc2018);
    all_open(&report, &OF_THE_DATA, "armatura longitudinale");
}

#[test]
fn a_check_with_wrong_data_does_not_stop_those_after_it() {
    let mut model = column(Section::rectangular("40x40", 0.4, 0.4));
    let design = model.member_verification.get_mut(&0).expect("design");
    design.rc_torsion.as_mut().expect("torsion").spacing = -1.0;
    let report = report(&model, &Ntc2018);
    all_open(&report, &[Kind::RcTorsion], "dati non validi");
    assert!(open(&report, Kind::RcFlexure).is_empty(), "{:?}", report.not_verified);
    assert!([Kind::RcStability, Kind::RcPunching, Kind::RcPunchingFace, Kind::RcPunchingReinforced].into_iter().all(|kind| run(&report, kind)));
}

#[test]
fn stirrups_against_punching_without_the_punching_are_not_verified() {
    let mut model = column(Section::rectangular("40x40", 0.4, 0.4));
    model.member_verification.get_mut(&0).expect("design").rc_punching = None;
    all_open(&report(&model, &Ntc2018), &[Kind::RcPunchingReinforced], &bimopen_structure::UnverifiedReason::MissingData.message());
}

#[test]
fn a_steel_member_names_what_its_missing_factors_leave_undone() {
    let steel = MaterialData {
        kind: MaterialKind::Steel,
        yield_strength: 235.0e6,
        ultimate_strength: 360.0e6,
        gamma_m0: 1.05,
        gamma_m1: 1.05,
        gamma_m2: 1.25,
        ..MaterialData::default()
    };
    let panel = SteelShearPanel { web_height: 0.4, web_thickness: 0.005, ..Default::default() };
    let mut model = upright(Section::i_symmetric("I", 0.2, 0.42, 0.01, 0.01), steel, MemberKind::Column);
    model.materials[0].elastic_modulus = 210.0e9;
    let dimensions = [0.42, 0.2, 0.01, 0.01];
    model.project.profile_data.insert(0, ProfileData { kind: ProfileKind::I, dimensions, ..Default::default() });
    model.member_verification.insert(0, MemberVerificationData { steel_panel: Some(panel), steel_effective_length: Some(6.0), ..Default::default() });
    // The curve is missing: the panel goes on.
    let curve = report(&model, &Ntc2018);
    all_open(&curve, &[Kind::SteelStability], "curva di instabilità");
    assert!(run(&curve, Kind::SteelShearPanel) || !open(&curve, Kind::SteelShearPanel).is_empty());
    assert!(open(&curve, Kind::SteelElastic).iter().all(|said| !said.contains("curva")), "{:?}", curve.not_verified);
    model.project.material_data.get_mut(&0).expect("steel").gamma_m0 = 0.0;
    let factor = report(&model, &Ntc2018);
    let due = [Kind::SteelElastic, Kind::SteelStability, Kind::SteelShearPanel, Kind::SteelBeamColumn, Kind::SteelLateralTorsional, Kind::SteelSlenderness];
    all_open(&factor, &due, "coefficienti parziali");
}

#[test]
fn a_material_without_checks_is_said_so_and_a_generic_one_is_not() {
    let mut model = upright(Section::rectangular("20x20", 0.2, 0.2), MaterialData { kind: MaterialKind::Frc, ..Default::default() }, MemberKind::Beam);
    let kind = Kind::RcFlexure;
    all_open(&report(&model, &Ntc2018), &[kind], "nessuna verifica per il suo materiale");
    model.project.material_data.clear();
    all_open(&report(&model, &Ntc2018), &[kind], "nessuna verifica per il suo materiale");
    model.project.material_data.insert(0, MaterialData { kind: MaterialKind::Generic, ..Default::default() });
    assert!(report(&model, &Ntc2018).not_verified.is_empty());
}

fn masonry() -> MaterialData {
    let (masonry_compression_strength, masonry_shear_strength) = (5.0e6, 0.2e6);
    MaterialData { kind: MaterialKind::Masonry, masonry_compression_strength, masonry_shear_strength, masonry_safety_factor: 2.2, ..Default::default() }
}

#[test]
fn a_masonry_wall_names_the_checks_that_its_shape_and_its_forces_leave_undone() {
    let mut model = upright(Section::rectangular("30x100", 0.3, 1.0), masonry(), MemberKind::Wall);
    let bearing = MasonryConcentratedLoad { force: 0.0, ..Default::default() };
    model.member_verification.insert(0, MemberVerificationData { masonry_concentrated: Some(bearing), masonry_coupling: true, ..Default::default() });
    // Bent out of its plane under no axial force.
    model.node_loads = vec![NodeLoad { case: 0, node: 1, force: V3::new(5.0e3, 5.0e3, 0.0), moment: V3::ZERO }];
    let unloaded = report(&model, &Ntc2018);
    all_open(&unloaded, &[Kind::MasonryFlexural], "senza compressione");
    model.sections[0].area *= 0.7;
    let unknown = report(&model, &Ntc2018);
    let due = [Kind::MasonryResistance, Kind::MasonryInPlane, Kind::MasonryConcentrated, Kind::MasonryCoupling];
    all_open(&unknown, &due, &bimopen_structure::UnverifiedReason::UnknownShape.message());
}

/// Two footings under two columns 5 m apart, with data for the bearing of a ground that the project does not give.
fn footings(limit_state: VerificationLimitState) -> AnalysisModel {
    let mut model = column(Section::rectangular("40x40", 0.4, 0.4));
    let foot = joint(&mut model, 5.0, 0.0, 0.0, Support::FIXED);
    let head = joint(&mut model, 5.0, 0.0, 3.0, Support::FREE);
    bar(&mut model, foot, head, 0, 0, MemberKind::Column);
    push(&mut model, 0, head, V3::new(1.0e3, 0.0, -100.0e3));
    model.project.stratigraphies.clear();
    model.project.case_limit_states.insert(0, limit_state);
    let soil = FoundationSoilVerificationData {
        depth: 1.0,
        shape_factors: [1.0; 3],
        settlement_limit: 0.05,
        time: 1.0,
        differential_limit: 0.002,
        base_friction_angle: 0.5,
        ..Default::default()
    };
    for node in [0, foot] {
        footing(&mut model, node, 2.0, 2.0, 250.0e3);
        model.node_foundations.get_mut(&node).expect("footing").soil_verification = Some(soil);
    }
    model
}

#[test]
fn a_footing_without_its_ground_keeps_the_sliding_and_names_the_rest() {
    let ultimate = report(&footings(VerificationLimitState::Ultimate), &Ntc2018);
    all_open(&ultimate, &[Kind::FoundationTrinomial], "stratigrafia");
    assert!(run(&ultimate, Kind::FoundationSliding) && run(&ultimate, Kind::FoundationBearing), "{:?}", ultimate.not_verified);
    let service = report(&footings(VerificationLimitState::ServiceRare), &Ntc2018);
    all_open(&service, &[Kind::FoundationSettlement], "stratigrafia");
    all_open(&service, &[Kind::FoundationDifferential], "rotazione differenziale");
}

#[test]
fn a_footing_without_its_capacity_names_every_check() {
    let mut model = footings(VerificationLimitState::Ultimate);
    model.node_foundations.values_mut().for_each(|footing| footing.verification = None);
    let due = [Kind::FoundationPressure, Kind::FoundationOverturning, Kind::FoundationBearing, Kind::FoundationTrinomial, Kind::FoundationSliding];
    all_open(&report(&model, &Ntc2018), &due, "capacità portante");
}

#[test]
fn a_concrete_member_without_its_service_strengths_names_the_stresses() {
    let mut model = column(Section::rectangular("40x40", 0.4, 0.4));
    model.project.case_limit_states.insert(0, VerificationLimitState::ServiceRare);
    all_open(&report(&model, &Ntc2018), &[Kind::RcService], &bimopen_structure::UnverifiedReason::MissingData.message());
    model.member_verification.get_mut(&0).expect("design").rc_service_materials = Some(rc::service_materials());
    assert!(run(&report(&model, &Ntc2018), Kind::RcService));
}

#[test]
fn a_footing_of_a_member_beside_one_under_a_node_names_the_rotation_between_them() {
    let mut model = footings(VerificationLimitState::ServiceRare);
    let soil = model.node_foundations.remove(&0).expect("footing").soil_verification;
    let top = joint(&mut model, 0.0, 0.0, -0.5, Support::FIXED);
    bar(&mut model, top, 0, 0, 0, MemberKind::Foundation);
    let foundation = Some(FoundationVerificationData { width: 2.0, length: 2.0, capacity_pressure: 250.0e3 });
    model.member_verification.insert(2, MemberVerificationData { foundation, foundation_soil: soil, ..Default::default() });
    let report = report(&model, &Ntc2018);
    let named = report.not_verified.iter().filter(|check| check.kind == Kind::FoundationDifferential).map(|check| (check.member, check.node));
    assert!(named.clone().any(|place| place == (Some(2), None)) && named.clone().any(|(_, node)| node.is_some()), "{:?}", report.not_verified);
}

fn timber() -> MaterialData {
    MaterialData {
        kind: MaterialKind::Timber,
        timber_tension_strength: 14.0e6,
        timber_compression_strength: 21.0e6,
        timber_bending_strength: 24.0e6,
        timber_bending_strength_z: 24.0e6,
        timber_shear_strength: 2.5e6,
        timber_elastic_modulus_05: 7.4e9,
        timber_safety_factor: 1.5,
        ..Default::default()
    }
}

#[test]
fn a_timber_member_without_its_factor_names_every_check() {
    let mut model = upright(Section::rectangular("16x32", 0.16, 0.32), timber(), MemberKind::Column);
    let design = MemberVerificationData { timber_effective_lengths: Some([6.0, 6.0]), timber_beam_effective_length: Some(3.0), ..Default::default() };
    model.member_verification.insert(0, design);
    let due = [Kind::TimberCombined, Kind::TimberShearTorsion, Kind::TimberColumnStability, Kind::TimberBeamStability, Kind::TimberStability];
    let whole = report(&model, &Ntc2018);
    assert!(whole.not_verified.is_empty() && due.into_iter().all(|kind| run(&whole, kind)), "{:?}", whole.not_verified);
    model.project.material_data.get_mut(&0).expect("timber").timber_safety_factor = 0.0;
    all_open(&report(&model, &Ntc2018), &due, "coefficienti parziali");
}

/// A pile of 60 cm, 3 m in one ground, 8 kN across it with 8 kNm at its head.
fn pile(head: Option<PileHead>, plastic_moment: f64, layers: Vec<SoilLayer>) -> AnalysisModel {
    let mut model = upright(Section::circular("D60", 0.3), concrete(), MemberKind::Pile);
    model.node_loads[0].force = V3::new(8.0e3, 0.0, -40.0e3);
    model.node_loads[0].moment = V3::new(0.0, 8.0e3, 0.0);
    let factor = if layers[0].friction_angle > 0.0 { 3.0 } else { 9.0 };
    model.project.stratigraphies = vec![Stratigraphy { layers, ..Default::default() }];
    let perimeter = std::f64::consts::PI * 0.6;
    let pile = PileGeotechnicalVerificationData { diameter: 0.6, perimeter, adhesion_factor: 0.5, horizontal_coefficient: 1.0, ..Default::default() };
    let lateral_pressure = Some(PilePressure { strength_factor: factor, unloaded_diameters: 1.5 });
    let pile = Some(PileGeotechnicalVerificationData { head, plastic_moment, lateral_pressure, ..pile });
    model.member_verification.insert(0, MemberVerificationData { pile_geotechnical: pile, ..Default::default() });
    model
}

fn clay(undrained_cohesion: f64) -> SoilLayer {
    SoilLayer { thickness: 1.0, undrained_cohesion, friction_angle: 0.0, effective_unit_weight: 10.0e3, ..Default::default() }
}

#[test]
fn a_pile_pushed_sideways_without_its_data_is_not_verified() {
    let restrained = Some(PileHead::Restrained);
    let of = |model: &AnalysisModel, reason: &str| all_open(&report(model, &Ntc2018), &[Kind::PileLateral], reason);
    of(&pile(None, 500.0e3, vec![clay(50.0e3)]), "vincolo di testa");
    of(&pile(restrained, 0.0, vec![clay(50.0e3)]), "momento plastico");
    of(&pile(restrained, 500.0e3, vec![clay(0.0)]), "coesione non drenata");
    of(&pile(restrained, 500.0e3, vec![clay(50.0e3), clay(80.0e3)]), "terreno non uniforme");
    let mut model = pile(restrained, 500.0e3, vec![clay(50.0e3)]);
    all_open(&report(&model, &Eurocode::default()), &[Kind::PileLateral], "resistance of piles");
    model.nodes[1].position.x = 0.5;
    of(&model, "palo inclinato");
    model = pile(restrained, 500.0e3, vec![clay(50.0e3)]);
    model.member_verification.insert(0, Default::default());
    of(&model, "dati geotecnici");
    model.node_loads.clear();
    push(&mut model, 0, 1, V3::new(0.0, 0.0, -40.0e3));
    let still = report(&model, &Ntc2018);
    assert!(open(&still, Kind::PileLateral).is_empty() && !run(&still, Kind::PileLateral), "{:?}", still.not_verified);
}

/// With ξ 1.70 of one vertical and γT 1.3, over 2.21. Clay of 50 kPa, 270 kN/m under 0.9 m: a restrained head with 500 kNm turns about
/// its hinge at H = 350.673 kN; a free one, 1 m of arm, at 97.899. Sand of 30° and 10 kN/m³, 54 kN/m for each metre: 54·3²/6 + 300/3 = 181 kN.
#[test]
fn a_pile_pushed_sideways_is_measured_against_the_ground_and_its_own_hinges() {
    let sand = SoilLayer { friction_angle: std::f64::consts::FRAC_PI_6, undrained_cohesion: 0.0, ..clay(0.0) };
    let two = vec![clay(50.0e3), SoilLayer { name: "same".into(), ..clay(50.0e3) }];
    for (head, moment, layers, capacity) in [
        (PileHead::Restrained, 500.0e3, two, 350_673.0),
        (PileHead::Free, 500.0e3, vec![clay(50.0e3)], 97_898.6),
        (PileHead::Restrained, 300.0e3, vec![sand], 181_000.0),
    ] {
        let mut model = pile(Some(head), moment, layers);
        let whole = report(&model, &Ntc2018);
        let entry = whole.entries.iter().find(|entry| entry.kind == Kind::PileLateral).unwrap_or_else(|| panic!("{:?}", whole.not_verified));
        assert!((entry.utilization * capacity / (8.0e3 * 2.21) - 1.0).abs() < 1.0e-4 && entry.satisfied, "{entry:?}");
        assert!(open(&whole, Kind::PileLateral).is_empty());
        // Held at its head instead of at its foot, the ground has the same to resist.
        model.nodes[1].support = Support::FIXED;
        model.nodes[0].support = Support::FREE;
        let held = report(&model, &Ntc2018);
        let other = held.entries.iter().find(|entry| entry.kind == Kind::PileLateral).expect("lateral");
        assert!((other.utilization - entry.utilization).abs() < 1.0e-9, "{other:?}");
        let axial = |report: &VerificationReport| report.entries.iter().find(|entry| entry.kind == Kind::PileAxial).expect("axial").utilization;
        assert!(axial(&whole) > 0.0 && (axial(&held) - axial(&whole)).abs() < 1.0e-9, "{} {}", axial(&held), axial(&whole));
        model.node_loads[0].force = model.node_loads[0].force * 100.0;
        model.node_loads[0].moment = model.node_loads[0].moment * 100.0;
        assert!(report(&model, &Ntc2018).entries.iter().any(|entry| entry.kind == Kind::PileLateral && !entry.satisfied));
    }
}

/// The same pile again, 1.80 m away.
fn beside_another(mut model: AnalysisModel, lateral_group: f64) -> AnalysisModel {
    model.member_verification.get_mut(&0).expect("data").pile_geotechnical.as_mut().expect("pile").lateral_group = lateral_group;
    for node in 0..2 {
        let mut other = model.nodes[node].clone();
        other.position.x += 1.8;
        model.nodes.push(other);
    }
    model.members.push(Member { start: 2, end: 3, ..model.members[0].clone() });
    model.node_loads.push(NodeLoad { node: 3, ..model.node_loads[0].clone() });
    model.member_verification.insert(1, model.member_verification[&0].clone());
    model
}

/// NTC 2018 §6.4.3.1.2 says that the ground and the group are to be counted and not how: both are data. 350.673·0.7 kN over 2.21.
#[test]
fn the_pressure_of_the_ground_and_the_group_are_asked_for() {
    let restrained = |ground: f64| pile(Some(PileHead::Restrained), 500.0e3, vec![clay(ground)]);
    let mut model = restrained(50.0e3);
    model.member_verification.get_mut(&0).expect("data").pile_geotechnical.as_mut().expect("pile").lateral_pressure = None;
    all_open(&report(&model, &Ntc2018), &[Kind::PileLateral], "pressione laterale limite");
    let lateral = |model: &AnalysisModel, code: &dyn NormPlugin| {
        let report = report(model, code);
        report.entries.iter().find(|entry| entry.kind == Kind::PileLateral).unwrap_or_else(|| panic!("{:?}", report.not_verified)).utilization
    };
    for wrong in [0.0, 1.2] {
        all_open(&report(&beside_another(restrained(50.0e3), wrong), &Ntc2018), &[Kind::PileLateral], "riduzione di gruppo");
    }
    let near = |actual: f64, expected: f64| assert!((actual / expected - 1.0).abs() < 1.0e-4, "{actual} for {expected}");
    near(lateral(&beside_another(restrained(50.0e3), 0.7), &Ntc2018), 8.0 * 2.21 / (0.7 * 350.673));
    // Another code gives the pressure, 8·50·0.6 = 240 kN/m under 0.6 m, and no group: 384.308 kN over 1.5·1.2.
    near(lateral(&model, &OtherMembers), 8.0 * 1.8 / 384.308);
    near(lateral(&beside_another(restrained(50.0e3), 0.0), &OtherMembers), 8.0 * 1.8 / 384.308);
}

/// The one note that names what the forces of the first member make due and its data do not ask for.
fn unasked(model: &AnalysisModel) -> Vec<Kind> {
    let report = report(model, &Ntc2018);
    let notes = report.notes.iter().filter(|note| !note.not_asked.is_empty()).collect::<Vec<_>>();
    let [note] = notes[..] else { return notes.iter().flat_map(|note| note.not_asked.clone()).collect() };
    assert!(note.member == Some(0) && note.not_asked.iter().all(|kind| note.message.contains(kind.label())), "{}", note.message);
    assert!(note.message.contains(": non richiesta: "), "{}", note.message);
    note.not_asked.clone()
}

fn in_service(model: &AnalysisModel) -> AnalysisModel {
    let mut model = model.clone();
    model.project.case_limit_states.insert(0, VerificationLimitState::ServiceQuasiPermanent);
    model
}

#[test]
fn a_concrete_member_names_the_stability_the_torsion_and_the_cracks_not_asked_for() {
    let mut model = column(Section::rectangular("40x40", 0.4, 0.4));
    model.member_verification.clear();
    // λ = 2·3/0.1155 = 52 against 25/√ν: under 40 kN the code leaves the second order out, under 1500 kN it does not.
    assert_eq!(unasked(&model), []);
    model.node_loads[0].force.z = -1500.0e3;
    assert_eq!(unasked(&model), [Kind::RcStability]);
    model.node_loads[0].moment = V3::new(0.0, 0.0, 10.0e3);
    assert_eq!(unasked(&model), [Kind::RcTorsion, Kind::RcStability]);
    // Compressed all over it does not crack.
    assert_eq!(unasked(&in_service(&model)), []);
    model.node_loads[0].force.z = -40.0e3;
    assert_eq!(unasked(&in_service(&model)), [Kind::RcCracking]);
    model.members[0].kind = MemberKind::Beam;
    assert_eq!(unasked(&in_service(&model)), [Kind::RcCracking, Kind::RcDeformation]);
    // The states of a project are named together, in one note.
    model.load_cases.push(buildings::case("Q", 0.0));
    model.node_loads.push(NodeLoad { case: 1, ..model.node_loads[0] });
    model.project.case_limit_states.insert(1, VerificationLimitState::ServiceQuasiPermanent);
    let whole = verify_all(&model, &buildings::all(&model), &Ntc2018).expect("verified");
    let [note] = &whole.notes.iter().filter(|note| !note.not_asked.is_empty()).collect::<Vec<_>>()[..] else { panic!("{:?}", whole.notes) };
    assert_eq!(note.not_asked, [Kind::RcTorsion, Kind::RcCracking, Kind::RcDeformation]);
}

#[test]
fn a_steel_member_names_the_slenderness_and_the_deflection_not_asked_for() {
    let steel = MaterialData { kind: MaterialKind::Steel, yield_strength: 235.0e6, gamma_m0: 1.05, gamma_m1: 1.05, gamma_m2: 1.25, ..Default::default() };
    let mut model = upright(Section::rectangular("10x20", 0.1, 0.2), steel, MemberKind::Beam);
    model.materials[0].elastic_modulus = 210.0e9;
    assert_eq!(unasked(&model), [Kind::SteelSlenderness]);
    assert_eq!(unasked(&in_service(&model)), [Kind::SteelDeflection]);
}

const HIERARCHY: Kind = Kind::RcHierarchy;
const JOINTS: [Kind; 2] = [Kind::RcJointCompression, Kind::RcJointTension];

/// Of the capacity design, what the notes of a member name under the earthquake.
fn of_the_structure(model: &AnalysisModel, member: usize, code: &dyn NormPlugin) -> Vec<Kind> {
    let report = verify_combination(model, &model.combinations[0], 0, &buildings::all(model), code).expect("verified");
    let notes = report.notes.iter().filter(|note| note.member == Some(member)).flat_map(|note| note.not_asked.clone());
    let by_forces = [Kind::RcStability, Kind::RcTorsion, Kind::SteelSlenderness];
    notes.filter(|kind| !by_forces.contains(kind)).collect()
}

/// Two storeys: a joint at the first floor, with a column over it, and one at the roof, whose columns the code does not compare.
#[test]
fn a_frame_of_concrete_names_the_hierarchy_and_the_joints_not_asked_for() {
    let buildings::Frame { mut model, columns: [[lower, ..], [upper, ..]], .. } = buildings::concrete_frame();
    let whole = [HIERARCHY, JOINTS[0], JOINTS[1]];
    // Asked at every column.
    assert_eq!(of_the_structure(&model, lower, &Ntc2018), JOINTS);
    let asked = std::mem::take(&mut model.member_verification);
    for class in [RcDuctilityClass::High, RcDuctilityClass::Medium] {
        model.project.ductility = class;
        assert_eq!([lower, upper].map(|column| of_the_structure(&model, column, &Ntc2018)), [whole, whole]);
    }
    // A silent code leaves them all due.
    assert_eq!(of_the_structure(&model, lower, &Eurocode::default()), whole);
    // The column below asks for the floor, and the roof is not compared.
    model.member_verification.insert(lower, asked[&lower].clone());
    assert_eq!(of_the_structure(&model, upper, &Ntc2018), JOINTS);
    let given = column(Section::rectangular("40x40", 0.4, 0.4)).member_verification[&0].clone();
    let joint = MemberVerificationData { rc_joint_compression: given.rc_joint_compression, rc_joint_tension: given.rc_joint_tension, ..Default::default() };
    model.member_verification.insert(lower, joint);
    assert_eq!(of_the_structure(&model, lower, &Ntc2018), [HIERARCHY]);
    // One that does not dissipate owes its joints all the same.
    model.member_verification.clear();
    model.project.non_dissipative = true;
    (model.project.qx, model.project.qy) = (1.0, 1.0);
    assert_eq!(of_the_structure(&model, lower, &Ntc2018), JOINTS);
    assert_eq!(of_the_structure(&model, lower, &Eurocode::default()), []);
    model.project.combination_limit_states.clear();
    assert_eq!(of_the_structure(&model, lower, &Ntc2018), []);
}

#[test]
fn a_frame_of_steel_names_the_hierarchy_and_the_ductility_not_asked_for() {
    let buildings::Frame { mut model, columns: [[lower, ..], [upper, ..]], .. } = buildings::steel_frame();
    let beam = model.members.iter().position(|member| member.kind == MemberKind::Beam).expect("beam");
    model.member_verification.clear();
    let named = |model: &AnalysisModel| [lower, upper, beam].map(|member| of_the_structure(model, member, &Ntc2018));
    let ductility = vec![Kind::SteelDuctility];
    assert_eq!(named(&model), [vec![Kind::SteelDuctility, Kind::SteelHierarchy], vec![Kind::SteelHierarchy], ductility]);
    // A beam that hangs from hinges forms none of its own, and gives nothing to compare.
    for member in model.members.iter_mut().filter(|member| member.kind == MemberKind::Beam) {
        member.releases = [[false, true, true]; 2];
    }
    assert_eq!(named(&model), [vec![Kind::SteelDuctility], vec![], vec![]]);
    model.project.non_dissipative = true;
    assert_eq!(named(&model), [vec![], vec![], vec![]]);
}

/// 600 kN one way and 600 the other, past 3·fctd·b·d = 3·1.197·400·350/1000 = 502.7 kN of [7.4.1] with the shears equal and opposite.
#[test]
fn a_beam_whose_shear_turns_names_the_diagonal_bars_not_asked_for() {
    let mut model = column(Section::rectangular("40x40", 0.4, 0.4));
    model.member_verification.clear();
    model.members[0].kind = MemberKind::Beam;
    model.project.case_limit_states.insert(0, VerificationLimitState::Seismic);
    model.node_loads[0].force = V3::new(600.0e3, 0.0, 0.0);
    let back = V3::new(-1200.0e3, 0.0, 0.0);
    model.member_point_loads.push(MemberPointLoad { member: 0, station: 1.5, global_force: back, ..Default::default() });
    assert_eq!(unasked(&model), [Kind::RcBeamDiagonal]);
    model.project.ductility = RcDuctilityClass::Medium;
    assert_eq!(unasked(&model), []);
    model.project.ductility = RcDuctilityClass::High;
    model.node_loads[0].force.x = 480.0e3;
    model.member_point_loads[0].global_force.x = -960.0e3;
    assert_eq!(unasked(&model), []);
}

#[test]
fn a_timber_beam_names_the_deflection_not_asked_for() {
    let model = upright(Section::rectangular("16x32", 0.16, 0.32), timber(), MemberKind::Beam);
    assert_eq!(unasked(&in_service(&model)), [Kind::TimberServiceability]);
    // Its buckling is not verified, which says more.
    all_open(&report(&model, &Ntc2018), &[Kind::TimberColumnStability, Kind::TimberBeamStability], "non definito");
    assert_eq!(unasked(&model), []);
}

#[test]
fn a_masonry_beam_names_the_coupling_not_asked_for() {
    let mut model = upright(Section::rectangular("30x100", 0.3, 1.0), masonry(), MemberKind::Beam);
    assert_eq!(unasked(&model), [Kind::MasonryCoupling]);
    model.members[0].kind = MemberKind::Wall;
    assert_eq!(unasked(&model), []);
}

/// A code whose limit of the drift is no number.
struct NoLimit;

macro_rules! silent_on { ($($rules:ident)*) => { $(impl bimopen_structure_norm_api::$rules for NoLimit {})* }; }
silent_on!(ActionRules CombinationRules ExistingBuildingRules CapacityDesignRules LateralForceRules NonlinearRules WindRoofRules TimberRules MasonryRules
    CompositeRules SlabRules ConcreteRules ConcreteMemberRules DetailingRules FoundationRules SteelRules SteelDesignRules DeformationRules MaterialRules);

impl NormPlugin for NoLimit {
    fn descriptor(&self) -> NormDescriptor {
        NormDescriptor::new("zz.no-limit", "No limit", "ZZ", "1")
    }
}

impl DurabilityRules for NoLimit {}

impl SeismicRules for NoLimit {
    fn drift_limit(&self, _: DriftLimitKind, _: UsageClass) -> Answer<DriftLimit> {
        Ok(DriftLimit { limit_state: SeismicLimitState::Damage, ratio: f64::NAN })
    }
}

#[test]
fn a_drift_that_cannot_be_measured_is_said_under_its_own_name() {
    let mut model = column(Section::rectangular("40x40", 0.4, 0.4));
    model.project.case_limit_states.insert(0, VerificationLimitState::Damage);
    let report = report(&model, &NoLimit);
    all_open(&report, &[Kind::GlobalDrift], "dati non validi");
    assert!(open(&report, Kind::Durability).iter().all(|said| !said.contains("dati non validi")), "{:?}", report.not_verified);
}
