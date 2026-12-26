// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Laws of the plastic hinges from the reinforced sections, Circolare 7/2019 §C8.7.2.3, and the pushover that reads them.
mod common;
#[path = "common/pushover.rs"]
mod pushover;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisModel, ChordRotation, ConcreteJacketData, HingeRefusal, JacketRefusal, LoadCase, Material, MaterialData, MaterialKind, MemberKind,
    MemberVerificationData, NodeLoad, PlasticHingeData, RcShearReinforcement, RebarLayerData, Section, SectionHinges, SeismicDemand, SeismicIssue,
    SeismicLimitState, SteelLapHold, Support, UncarriedAnalysis, UniaxialKind, UniaxialMaterial, UnverifiedReason, VerificationKind, VerificationLimitState,
    WrappingData, verify_seismic,
};
use bimopen_structure_norm_api::{ChordRotations, ChordSection, ConcreteMemberRules, NormPlugin, Refusal};
use bimopen_structure_norm_eurocode::Eurocode;
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use common::{close, member, node};
use pushover::{demand_by, demand_of, state};

const HEIGHT: f64 = 3.0;
const EI: f64 = 2.025e7;
const WEIGHT: f64 = 900.0e3;
const MASS: f64 = WEIGHT / 9.81;

// Square of 0.30 m, 3 + 3 bars of 16 mm at 0.04 and 0.26 m from the top, fc = 25 MPa, fy = 400 MPa, εsy = 0.002, N = 450 kN.
// With the neutral axis at x the parabola reaches ε0 = 0.002·x/(0.26 − x) at the edge; b·fc·x·(ε0/0.002 − (ε0/0.002)²/3) and
// the upper bars at Es·0.002·(x − 0.04)/(0.26 − x) balance N + As·fy = 691.3 kN for x = 0.12019 m.
const CURVATURE: f64 = 0.0143053;
const MOMENT: f64 = 100.321e3;
/// Neutral axis and moment of the section of `jacketed`, as above.
const JACKETED: (f64, f64) = (0.128690, 99631.2);
/// φy·3/3 + 0.0013·(1 + 1.5·0.3/3) + 0.13·φy·0.016·400/√25.
const YIELDING: f64 = 0.0181807;
/// 0.85·0.016/1.5·0.3^0.2·25^0.225·10^0.35, with equal bars in tension and compression.
const ULTIMATE: f64 = 0.0329161;

fn input() -> ChordSection {
    let area = 3.0 * std::f64::consts::PI * 0.016 * 0.016 / 4.0;
    ChordSection {
        shear_span: 3.0,
        height: 0.3,
        concrete_area: 0.09,
        axial_compression: 450.0e3,
        concrete_strength: 25.0e6,
        steel_strength: 400.0e6,
        stirrup_strength: 400.0e6,
        tension_area: area,
        compression_area: area,
        transverse_ratio: 0.00335103,
        confined_share: 0.210718,
        bar_diameter: 0.016,
        yield_curvature: CURVATURE,
        primary: true,
        seismic_details: true,
        smooth_bars: false,
        lap: None,
    }
}

#[test]
fn the_chord_rotations_of_a_column() {
    let of = |input: ChordSection| Ntc2018.chord_rotations(&input).expect("rotations");
    let ChordRotations { yielding, ultimate } = of(input());
    close(yielding, YIELDING, 1.0e-4);
    // 25^(0.210718·0.00335103·16) = 1.03703 on 0.0329161/0.85.
    close(ultimate, 0.0401590, 1.0e-4);
    close(of(ChordSection { primary: false, ..input() }).ultimate, 1.5 * ultimate, 1.0e-12);
    let bare = ChordSection { confined_share: 0.0, seismic_details: false, ..input() };
    close(of(bare).ultimate, ULTIMATE, 1.0e-4);
    // Tension does not help: ν = 0 leaves out 0.3^0.2.
    close(of(ChordSection { axial_compression: -1.0e5, ..bare }).ultimate, ULTIMATE / 0.3_f64.powf(0.2), 1.0e-4);
    // ω = 0.1072 against the least ω′ of 0.01.
    close(of(ChordSection { compression_area: 0.0, ..bare }).ultimate, ULTIMATE * (0.01_f64 / 0.107233).powf(0.225), 1.0e-4);
    // A lap of 20 diameters: 0.025·20 with ribbed bars, 0.02·(10 + 20) with smooth ones; from 40 on nothing is lost.
    let lapped = |smooth_bars: bool, lap: f64| of(ChordSection { lap: Some(lap), smooth_bars, ..bare }).ultimate;
    close(lapped(false, 0.32), 0.5 * ULTIMATE, 1.0e-4);
    close(lapped(true, 0.32), 0.6 * ULTIMATE, 1.0e-4);
    close(lapped(false, 1.0), ULTIMATE, 1.0e-4);
    for wrong in [
        ChordSection { shear_span: 0.0, ..input() },
        ChordSection { concrete_strength: f64::NAN, ..input() },
        ChordSection { tension_area: -1.0e-4, ..input() },
        ChordSection { axial_compression: f64::INFINITY, ..input() },
    ] {
        assert_eq!(Ntc2018.chord_rotations(&wrong), Err(Refusal::invalid("section of a plastic hinge")));
    }
}

#[test]
fn the_chord_rotations_are_of_the_code() {
    // 3 m over 200 and over 60, half of it at life safety.
    let rotations = SampleCode.chord_rotations(&input()).expect("rotations");
    assert_eq!(rotations, ChordRotations { yielding: 0.015, ultimate: 0.05 });
    assert_eq!(SampleCode.chord_rotation_limit(rotations, SeismicLimitState::LifeSafety), Ok(0.025));
    assert_eq!(SampleCode.chord_rotation_limit(rotations, SeismicLimitState::Collapse), Err(Refusal::not_covered("limit states of the chord rotations")));
    assert!(matches!(Eurocode::default().chord_rotations(&input()), Err(Refusal::NotCovered { .. })));
}

/// The demand of one code verified by another that says nothing of the damage limit state.
#[test]
fn a_rotation_without_a_limit_is_not_verified() {
    let demand = demand_of(&frame(), &[state(SeismicLimitState::Damage, 0.5)]);
    let report = verify_seismic(&demand, &SampleCode).expect("report");
    let open = |member: usize| {
        let refused =
            |reason: &UnverifiedReason| matches!(reason, UnverifiedReason::Refused { message } if message.ends_with("limit states of the chord rotations"));
        report.not_verified.iter().any(|check| check.member == Some(member) && refused(&check.reason))
    };
    assert!(open(0) && open(1), "{:?}", report.not_verified);
    let member = |entry: &&bimopen_structure::VerificationEntry| entry.kind == VerificationKind::SeismicAnalysis && entry.node.is_none();
    assert_eq!(report.entries.iter().filter(member).count(), 0);
}

/// Circolare §C8.7.2.3 gives a rotation at the SLC, the SLV and the SLD, none at the SLO.
#[test]
fn the_rotations_at_the_operational_limit_state_are_not_verified() {
    let demand = demand_of(&frame(), &[state(SeismicLimitState::Operational, 0.3)]);
    let report = verify_seismic(&demand, &Ntc2018).expect("report");
    for column in [0, 1] {
        let refused = |reason: &UnverifiedReason| matches!(reason, UnverifiedReason::Refused { message } if message.ends_with("chord rotations at the operational limit state"));
        assert!(report.not_verified.iter().any(|check| check.member == Some(column) && refused(&check.reason)), "{:?}", report.not_verified);
    }
    assert!(!report.entries.iter().any(|entry| entry.kind == VerificationKind::SeismicAnalysis && entry.node.is_none() && entry.member < 2));
}

/// Two columns, cantilevers in the plane x-z, joined by a beam hinged at both ends.
fn frame() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: 30.0e9, density: 0.0, ..Material::concrete("Massless") });
    model.sections.push(Section::rectangular("Square", 0.3, 0.3));
    for x in [0.0, 5.0] {
        node(&mut model, [x, 0.0, 0.0], Support::FIXED);
    }
    for x in [0.0, 5.0] {
        let top = node(&mut model, [x, 0.0, HEIGHT], Support { uy: true, rx: true, rz: true, ..Support::FREE });
        model.node_loads.push(NodeLoad { case: 0, node: top, force: V3::new(0.0, 0.0, -WEIGHT / 2.0), moment: V3::ZERO });
        // The layers of bars lie across the direction of the sway.
        let column = member(&mut model, top - 2, top, 0);
        model.members[column].angle = std::f64::consts::FRAC_PI_2;
    }
    let beam = member(&mut model, 2, 3, 0);
    model.members[beam].releases = [[false, true, true]; 2];
    let data = MaterialData { concrete_strength: 25.0e6, yield_strength: 400.0e6, rebar_elastic_modulus: 200.0e9, ..MaterialData::c30_37_b450c() };
    model.project.material_data.insert(0, data);
    model.project.rebar_layers = [0.04, 0.26].map(|depth| RebarLayerData { position: 0.0, depth, diameter: 0.016, count: 3 }).to_vec();
    model.project.shear_reinforcement = RcShearReinforcement { spacing: 0.10, stirrup_diameter: 0.008, area: 1.00531e-4, ..Default::default() };
    for column in [0, 1] {
        model.member_covers.insert(column, 0.024);
        model.project.member_section_hinges.insert(column, SectionHinges::default());
    }
    model
}

#[test]
fn the_pushover_follows_the_laws_of_the_sections() {
    let limits = [state(SeismicLimitState::LifeSafety, 1.0), state(SeismicLimitState::Damage, 0.5), state(SeismicLimitState::Collapse, 1.2)];
    let demand = demand_of(&frame(), &limits);
    // A hinge at each foot: the heads have no moment.
    let hinges = &demand.model.project.member_further_hinges;
    assert_eq!(hinges.values().flatten().map(|hinge| (hinge.end, hinge.dof)).collect::<Vec<_>>(), [(0, 4), (0, 4)]);
    let law = &demand.model.project.uniaxial_materials[hinges[&0][0].material];
    let chord = law.chord.expect("chord");
    // The slices of the section are not a closed integral.
    close(law.yield_force, MOMENT, 1.0e-3);
    close(chord.yielding, YIELDING, 1.0e-3);
    close(chord.ultimate, ULTIMATE, 1.0e-3);
    close(chord.flexibility, HEIGHT / (3.0 * EI), 1.0e-9);
    close(law.yield_deformation, chord.yielding - law.yield_force * chord.flexibility, 1.0e-9);
    // A cantilever: the displacement of the head is the rotation of the chord by the height.
    let run = &demand.limit_states[0].pushover[0];
    close(run.curve[1].displacement, chord.yielding * HEIGHT, 1.0e-6);
    close(run.curve[1].shear, 2.0 * law.yield_force / HEIGHT, 1.0e-6);
    close(run.curve[2].displacement, chord.ultimate * HEIGHT, 1.0e-6);
    let stiffness = 2.0 * law.yield_force / HEIGHT / (chord.yielding * HEIGHT);
    let report = verify_seismic(&demand, &Ntc2018).expect("report");
    // θu at the SLC, three quarters of it at the SLV, θy at the SLD.
    for (state, acceleration, capacity) in [
        (VerificationLimitState::Seismic, 1.0, 0.75 * chord.ultimate),
        (VerificationLimitState::Damage, 0.5, chord.yielding),
        (VerificationLimitState::Collapse, 1.2, chord.ultimate),
    ] {
        let of = |entry: &&bimopen_structure::VerificationEntry| {
            entry.kind == VerificationKind::SeismicAnalysis && entry.limit_state == state && entry.node.is_none() && entry.member == 0
        };
        let entry = report.entries.iter().find(of).expect("chord rotation");
        close(entry.utilization, acceleration * MASS / stiffness / HEIGHT / capacity, 1.0e-6);
        assert_eq!(entry.satisfied, entry.utilization <= 1.0);
    }
    // The text has no rotation for the operational limit state.
    let demand = demand_of(&frame(), &[state(SeismicLimitState::Operational, 0.3)]);
    let report = verify_seismic(&demand, &Ntc2018).expect("report");
    let open = |missing: &bimopen_structure::UnverifiedCheck| missing.member == Some(0) && missing.reason.message().contains("operational");
    assert!(report.not_verified.iter().any(open), "{:?}", report.not_verified);
}

#[test]
fn the_confidence_factor_and_the_stirrups_count() {
    let ultimate = |change: &dyn Fn(&mut AnalysisModel)| {
        let mut model = frame();
        change(&mut model);
        let demand = demand_of(&model, &[state(SeismicLimitState::LifeSafety, 0.5)]);
        let hinge = demand.model.project.member_further_hinges[&0][0];
        demand.model.project.uniaxial_materials[hinge.material].chord.expect("chord").ultimate
    };
    let hinges = SectionHinges { seismic_details: true, hooked_stirrups: true, ..Default::default() };
    let detailed = ultimate(&|model| {
        model.project.member_section_hinges.insert(0, hinges);
    });
    close(detailed, 0.0401590, 1.0e-4);
    // ν = 0.27 and fc = 18.52 MPa with a factor of 1.35; ω′/ω stays 1.
    let existing = ultimate(&|model| {
        model.project.existing_building.enabled = true;
        model.project.existing_building.confidence_factor = 1.35;
    });
    close(existing, ULTIMATE * 0.3_f64.powf(0.07) * 1.35_f64.powf(-0.225), 1.0e-4);
}

#[test]
fn what_gives_no_law_is_said() {
    let limits = [state(SeismicLimitState::LifeSafety, 0.5)];
    let refused = |change: &dyn Fn(&mut AnalysisModel)| {
        let mut model = frame();
        change(&mut model);
        let demand = demand_of(&model, &limits);
        assert!(demand.model.project.member_further_hinges.is_empty());
        let reason = demand.issues.iter().find_map(|issue| if let SeismicIssue::HingeNotDerived { member: 0, reason } = issue { Some(*reason) } else { None });
        reason.expect("refusal")
    };
    // §C8.7.2.4 has no ultimate rotation for steel.
    let steel = |model: &mut AnalysisModel| model.project.material_data.get_mut(&0).expect("data").kind = MaterialKind::Steel;
    assert_eq!(refused(&steel), HingeRefusal::Material);
    assert_eq!(refused(&|model| model.project.rebar_layers.clear()), HingeRefusal::MissingData);
    // At N = 1004.5 kN the edge reaches 0.0035 with the bars at yield.
    let crushed = |model: &mut AnalysisModel| model.node_loads.iter_mut().for_each(|load| load.force.z = -1010.0e3);
    assert_eq!(refused(&crushed), HingeRefusal::Brittle);
    // More bars on one side: one law cannot be that of both senses.
    let mut model = frame();
    model.project.rebar_layers[1].count = 4;
    let demand = demand_of(&model, &limits);
    assert!(demand.issues.contains(&SeismicIssue::HingeWeakerSense { member: 0 }), "{:?}", demand.issues);
    assert!(!demand_of(&frame(), &limits).issues.contains(&SeismicIssue::HingeWeakerSense { member: 0 }));
    // The other methods read no hinge.
    assert!(bimopen_structure::seismic_demand::uncarried_analyses(&model).contains(&UncarriedAnalysis::Pushover));
}

#[test]
fn a_hinge_given_by_hand_stays() {
    let mut model = frame();
    let law = UniaxialMaterial {
        kind: UniaxialKind::Bilinear,
        yield_deformation: 0.01,
        yield_force: 50.0e3,
        end_deformation: 0.03,
        end_force: 50.0e3,
        ..Default::default()
    };
    model.project.uniaxial_materials.push(law);
    let given = PlasticHingeData { end: 0, dof: 4, material: 1 };
    model.project.member_plastic_hinges.insert(0, given);
    let demand = demand_of(&model, &[state(SeismicLimitState::LifeSafety, 0.5)]);
    assert_eq!(demand.model.project.member_plastic_hinges[&0], given);
    assert_eq!(demand.model.project.member_further_hinges.keys().copied().collect::<Vec<_>>(), [1]);
}

/// The frame with a stiff joint between columns and beam, so that all four ends bend, on a span of its own.
fn portal(span: f64, weight: f64) -> AnalysisModel {
    let mut model = frame();
    model.nodes[1].position.x = span;
    model.nodes[3].position.x = span;
    model.members[2].releases = [[false; 3]; 2];
    model.node_loads.iter_mut().for_each(|load| load.force.z = -weight / 2.0);
    model
}

fn axial_changes(demand: &SeismicDemand) -> Vec<(usize, f64, Option<f64>)> {
    let of = |issue: &SeismicIssue| {
        if let SeismicIssue::HingeAxialForce { member, compression, change } = *issue { Some((member, compression, change)) } else { None }
    };
    demand.issues.iter().filter_map(of).collect()
}

#[test]
fn an_axial_force_far_from_that_of_the_vertical_loads_is_said() {
    let limits = [state(SeismicLimitState::LifeSafety, 50.0)];
    // With the four ends at yield the shear of the beam is 2·My/span: over 1 m a column goes from 450 to 249.36 kN, where the
    // section above gives My = 81.829 kNm, −18.43 %, and to 650.64 kN, +16.05 %; θu changes by 0.3^(∓0.0892), +11.3 and −10.2 %.
    let demand = demand_of(&portal(1.0, WEIGHT), &limits);
    let changes = axial_changes(&demand);
    assert_eq!(changes.iter().map(|change| change.0).collect::<Vec<_>>(), [0, 1], "{:?}", demand.issues);
    for (_, compression, change) in changes {
        close(compression, 249.36e3, 1.0e-3);
        close(change.expect("law"), -0.18432, 5.0e-3);
    }
    let report = verify_seismic(&demand, &Ntc2018).expect("report");
    let said = report.not_verified.iter().filter(|missing| matches!(missing.reason, UnverifiedReason::Seismic(SeismicIssue::HingeAxialForce { .. })));
    assert_eq!(said.count(), 2);
    // Over 5 m the force changes by 40.13 kN: −3.5 % and +3.4 % of My.
    assert_eq!(axial_changes(&demand_of(&portal(5.0, WEIGHT), &limits)), []);
    // Hinged beam: the force is that of the vertical loads.
    assert_eq!(axial_changes(&demand_of(&frame(), &limits)), []);
    // From 900 kN the column in compression passes the 1004.5 kN at which the bars yield no more.
    let crushed = axial_changes(&demand_of(&portal(1.0, 1800.0e3), &limits));
    assert_eq!(crushed.iter().map(|change| (change.0, change.2)).collect::<Vec<_>>(), [(0, None), (1, None)]);
    assert!(crushed.iter().all(|change| change.1 > 1004.5e3));
}

#[test]
fn of_two_alternative_loads_the_heavier_gives_the_law() {
    let mut model = frame();
    model.load_cases.push(LoadCase { name: "Heavy".into(), self_weight_factor: 0.0 });
    for node in [2, 3] {
        model.node_loads.push(NodeLoad { case: 1, node, force: V3::new(0.0, 0.0, -WEIGHT / 2.0), moment: V3::ZERO });
    }
    model.node_loads[..2].iter_mut().for_each(|load| load.force.z = -300.0e3);
    model.exclusive_cases = [(0, "Load".into()), (1, "Load".into())].into();
    let demand = demand_of(&model, &[state(SeismicLimitState::LifeSafety, 1.0)]);
    let hinge = demand.model.project.member_further_hinges[&0][0];
    close(demand.model.project.uniaxial_materials[hinge.material].yield_force, MOMENT, 1.0e-3);
    // The runs with the lighter one have 300 kN: My = 86.700 kNm, −13.58 %.
    let changes = axial_changes(&demand);
    assert_eq!(changes.iter().map(|change| change.0).collect::<Vec<_>>(), [0, 1]);
    for (_, compression, change) in changes {
        close(compression, 300.0e3, 1.0e-6);
        close(change.expect("law"), -0.13577, 5.0e-3);
    }
}

/// The frame with shear areas that give the columns half as much sway again: 3EI/(G·As·h²) = 0.5.
fn sliding() -> AnalysisModel {
    let mut model = frame();
    let area = 3.0 * EI / (0.5 * model.materials[0].shear_modulus() * HEIGHT * HEIGHT);
    model.sections[0].shear_areas = Some([area; 2]);
    model
}

#[test]
fn the_hinge_leaves_the_sway_in_shear_to_the_member() {
    let demand = demand_of(&sliding(), &[state(SeismicLimitState::LifeSafety, 1.0)]);
    let hinge = demand.model.project.member_further_hinges[&0][0];
    let law = &demand.model.project.uniaxial_materials[hinge.material];
    let chord = law.chord.expect("chord");
    // LV/3EI + 1/(G·As·LV) = 1.5·LV/3EI; the capacities are those of the text.
    close(chord.flexibility, 1.5 * HEIGHT / (3.0 * EI), 1.0e-9);
    close(chord.yielding, YIELDING, 1.0e-3);
    close(chord.ultimate, ULTIMATE, 1.0e-3);
    let curve = &demand.limit_states[0].pushover[0].curve;
    close(curve[1].displacement, chord.yielding * HEIGHT, 1.0e-6);
    close(curve[2].displacement, chord.ultimate * HEIGHT, 1.0e-6);
}

#[test]
fn the_shear_of_the_member_is_no_change_of_axial_force() {
    // The beam is hinged: the force is that of the vertical loads, and so is the law.
    assert_eq!(axial_changes(&demand_of(&sliding(), &[state(SeismicLimitState::LifeSafety, 50.0)])), []);
}

#[test]
fn without_shear_areas_the_chord_is_that_of_the_slender_member() {
    let model = frame();
    let demand = demand_of(&model, &[state(SeismicLimitState::LifeSafety, 1.0)]);
    let hinge = demand.model.project.member_further_hinges[&0][0];
    let chord = demand.model.project.uniaxial_materials[hinge.material].chord.expect("chord");
    let stiffness = model.materials[0].elastic_modulus * model.sections[0].iy;
    assert_eq!(chord.flexibility.to_bits(), (chord.shear_span / (3.0 * stiffness)).to_bits());
}

/// The columns of the frame as jackets: 0.10 m of the same concrete round an old column of 0.10 × 0.10 m.
fn jacketed(change: impl Fn(&mut ConcreteJacketData)) -> AnalysisModel {
    let mut model = frame();
    model.project.existing_building.enabled = true;
    model.project.existing_building.confidence_factor = 1.0;
    let mut jacket = ConcreteJacketData {
        thickness: 0.10,
        concrete_strength: 25.0e6,
        yield_strength: 400.0e6,
        longitudinal: vec![RebarLayerData { position: 0.0, depth: 0.05, diameter: 0.016, count: 1 }],
        cover: 0.02,
        permanent_compression: Some(0.0),
        alike_concretes: true,
        ..Default::default()
    };
    change(&mut jacket);
    for column in [0, 1] {
        model.members[column].kind = MemberKind::Column;
        model.member_verification.insert(column, MemberVerificationData { concrete_jacket: Some(jacket.clone()), ..Default::default() });
    }
    model
}

fn chord_of(model: &AnalysisModel) -> (f64, ChordRotation) {
    let demand = demand_of(model, &[state(SeismicLimitState::LifeSafety, 1.0)]);
    let hinge = demand.model.project.member_further_hinges[&0][0];
    let law = &demand.model.project.uniaxial_materials[hinge.material];
    (law.yield_force, law.chord.expect("chord"))
}

/// Partial factors of one, αcc of 0.85 on the new concrete: fc = 21.25 MPa, and one more bar at half depth. With the neutral axis at x
/// ε0 = 0.002·x/(0.26 − x), the parabola and the bars balance 450 + 241.274 + the middle one.
#[test]
fn a_concrete_jacket_has_the_rotations_of_the_whole_section() {
    let unit = |mut model: AnalysisModel| {
        let data = model.project.material_data.get_mut(&0).expect("concrete");
        (data.gamma_concrete, data.gamma_rebar, data.existing_material) = (1.0, 1.0, false);
        model
    };
    let (moment, chord) = chord_of(&unit(jacketed(|_| ())));
    let (neutral, whole) = JACKETED;
    let curvature = 0.002 / (0.26 - neutral);
    close(moment, 0.9 * whole, 1.0e-3);
    close(chord.yielding, 0.9 * (curvature + 0.0013 * 1.15 + 0.13 * curvature * 0.016 * 400.0 / 21.25_f64.sqrt()), 1.0e-3);
    // ν = 450/(0.09·21250); the middle bar is in tension with three of the others.
    let axial: f64 = 450.0 / (0.09 * 21_250.0);
    close(chord.ultimate, 0.85 * 0.016 / 1.5 * 0.3_f64.powf(axial) * (0.75 * 21.25_f64).powf(0.225) * 10.0_f64.powf(0.35), 1.0e-3);
    // With 200 kN there before, 250 stay on the whole section: a lesser moment, the rotations of the greater force.
    let (lighter, _) = chord_of(&unit(jacketed(|jacket| jacket.permanent_compression = Some(200.0e3))));
    assert!(lighter < 0.95 * moment, "{lighter} {moment}");
}

/// The first column of the frame, existing, within bands of 50 × 5 mm every 0.20 m of a steel of 250 MPa and angles of 50 × 5 mm.
fn banded(lap: Option<f64>, steel_lap: Option<SteelLapHold>) -> AnalysisModel {
    let mut model = frame();
    model.project.existing_building.enabled = true;
    model.project.existing_building.confidence_factor = 1.0;
    let concrete = model.project.material_data.get_mut(&0).expect("concrete");
    concrete.existing_material = true;
    let steel = MaterialData { kind: MaterialKind::Steel, existing_material: false, yield_strength: 262.5e6, gamma_m0: 1.05, ..*concrete };
    model.materials.push(Material::steel("Bands"));
    model.project.material_data.insert(1, steel);
    model.members[0].kind = MemberKind::Column;
    model.project.member_section_hinges.insert(0, SectionHinges { lap, ..Default::default() });
    let bands = WrappingData {
        material: 1,
        continuous: false,
        strip_width: 0.05,
        spacing: 0.20,
        steel_thickness: Some(0.005),
        steel_angle: Some([0.05, 0.005]),
        steel_lap,
        ..Default::default()
    };
    model.project.wrapping_types.push(bands);
    model.project.member_wrappings.insert(0, model.project.wrapping_types.len() - 1);
    model
}

/// p = 0.0251736 of fc = 25 MPa: fcc = 28.899 MPa, εc2 = 0.0026725, εcu = 0.0143886. The bars reach 4 % with the edge at 0.011090 and the
/// neutral axis at 0.056438 m: φu = 0.196501. Lpl = 0.3 + 0.051 + 0.24·0.016·400/5 = 0.6582 m, on θy and φy of the frame, by 1.5.
const BY_CURVATURE: f64 = 0.0832976;

#[test]
fn a_steel_jacket_gives_the_rotation_of_its_concrete() {
    let (bare, before) = chord_of(&frame());
    let (moment, chord) = chord_of(&banded(None, None));
    close(chord.ultimate, BY_CURVATURE, 2.0e-3);
    close(moment, bare, 1.0e-9);
    close(chord.yielding, before.yielding, 1.0e-9);
}

/// 30 diameters of lap leave three quarters of the rotation of the formula; the jacket counts only where it holds them.
#[test]
fn a_lap_counts_unless_the_jacket_holds_it() {
    let left_out = |model: &AnalysisModel, reason: JacketRefusal| {
        let demand = demand_of(model, &[state(SeismicLimitState::LifeSafety, 1.0)]);
        demand.issues.contains(&SeismicIssue::HingeJacketLeftOut { member: 0, reason })
    };
    let hold = |length: f64, bolt_rows: &[f64]| Some(SteelLapHold { length, bolt_rows: bolt_rows.to_vec() });
    let held = banded(Some(0.48), hold(0.72, &[0.16, 0.48]));
    close(chord_of(&held).1.ultimate, BY_CURVATURE, 2.0e-3);
    assert!(!left_out(&held, JacketRefusal::Lap));
    for wrong in [None, hold(0.70, &[0.16, 0.48]), hold(0.72, &[0.48]), hold(0.72, &[0.30, 0.35])] {
        let model = banded(Some(0.48), wrong);
        close(chord_of(&model).1.ultimate, 0.75 * ULTIMATE, 1.0e-3);
        assert!(left_out(&model, JacketRefusal::Lap));
    }
    let mut unread = banded(None, None);
    unread.project.wrapping_types.last_mut().expect("bands").spacing = 0.70;
    close(chord_of(&unread).1.ultimate, ULTIMATE, 1.0e-3);
    assert!(left_out(&unread, JacketRefusal::Data));
}

/// The sample code has rotations of its own and says nothing of jackets.
#[test]
fn a_code_without_rules_for_jackets_does_not_count_them() {
    let states = [state(SeismicLimitState::LifeSafety, 1.0)];
    let steel = demand_by(&banded(None, None), &states, &SampleCode);
    assert!(steel.issues.contains(&SeismicIssue::HingeJacketLeftOut { member: 0, reason: JacketRefusal::Data }), "{:?}", steel.issues);
    let concrete = demand_by(&jacketed(|_| ()), &states, &SampleCode);
    assert!(concrete.issues.iter().any(|issue| matches!(issue, SeismicIssue::HingeNotDerived { member: 0, .. })), "{:?}", concrete.issues);
}

/// The head of a cantilever bends for the round-off of the solution alone: no hinge goes there, and none is missed.
#[test]
fn an_end_that_does_not_bend_has_no_hinge() {
    for norm in [&SampleCode as &dyn NormPlugin, &Ntc2018] {
        let demand = demand_by(&frame(), &[state(SeismicLimitState::LifeSafety, 1.0)], norm);
        assert!(demand.model.project.member_further_hinges[&0].iter().all(|hinge| hinge.end == 0), "{:?}", demand.model.project.member_further_hinges);
        assert!(!demand.issues.iter().any(|issue| matches!(issue, SeismicIssue::HingeNotDerived { .. })), "{:?}", demand.issues);
    }
}
