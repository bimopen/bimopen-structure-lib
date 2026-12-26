// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Laws of the plastic hinges of the piers and of the spandrels of masonry, and the curve of its buildings: Circolare 7/2019 §C8.7.1.3.1.1 and
//! §C8.7.1.3.1, NTC 2018 §7.8.2.2 and §7.8.3.2.
mod common;
#[path = "common/material.rs"]
mod material;
#[path = "common/pushover.rs"]
mod pushover;

use bimopen_structure::*;
use bimopen_structure_norm_api::{DriftLimitKind, MasonryLintel};
use bimopen_structure_norm_eurocode::Eurocode;
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{close, member, node};
use pushover::{demand_by, demand_of, state};

const HEIGHT: f64 = 3.0;
const MODULUS: f64 = 1.5e9;

/// Two piers `length` × 0.25 m and 3 m high, cantilevers in the plane x-z joined by a hinged beam, each under `weight`. The strengths are the
/// design ones, f = 2.5 MPa and fb = 20 MPa, times the confidence factor of 1.2.
fn piers(length: f64, weight: f64, sliding: f64, diagonal: f64) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    for name in ["Masonry", "Beam"] {
        model.materials.push(Material { name: name.into(), elastic_modulus: MODULUS, density: 0.0, ..Material::default() });
    }
    model.sections.push(Section::rectangular("Pier", 0.25, length));
    for x in [0.0, 2.0] {
        node(&mut model, [x, 0.0, 0.0], Support::FIXED);
    }
    for x in [0.0, 2.0] {
        let top = node(&mut model, [x, 0.0, HEIGHT], Support { uy: true, rx: true, rz: true, ..Support::FREE });
        model.node_loads.push(NodeLoad { case: 0, node: top, force: V3::new(0.0, 0.0, -weight), moment: V3::ZERO });
        // The longer side along the sway.
        let pier = member(&mut model, top - 2, top, 0);
        model.members[pier].angle = std::f64::consts::FRAC_PI_2;
        model.members[pier].kind = MemberKind::Wall;
        model.project.member_section_hinges.insert(pier, SectionHinges::default());
        model.member_verification.insert(pier, MemberVerificationData { masonry_state: Some(typed("SplitStone")), ..Default::default() });
    }
    let beam = member(&mut model, 2, 3, 0);
    model.members[beam].releases = [[false, true, true]; 2];
    (model.members[beam].material, model.members[beam].kind) = (1, MemberKind::Beam);
    let data = MaterialData {
        kind: MaterialKind::Masonry,
        masonry_compression_strength: 3.0e6,
        masonry_shear_strength: 1.2 * sliding,
        masonry_diagonal_strength: Some(1.2 * diagonal),
        masonry_horizontal_strength: Some(3.0e6),
        masonry_block_strength: Some(24.0e6),
        masonry_safety_factor: 2.0,
        ..material::data()
    };
    let first = model.members[0].material;
    model.project.material_data.insert(first, data);
    model.project.existing_building.enabled = true;
    model.project.existing_building.confidence_factor = 1.2;
    model
}

fn typed(masonry: &str) -> MasonryStateData {
    MasonryStateData {
        masonry: masonry.into(),
        good_mortar: false,
        mortar_strength: None,
        courses: false,
        connected: false,
        interlocking: None,
        hollow_blocks: false,
    }
}

fn collapse() -> [SeismicAction; 1] {
    [state(SeismicLimitState::Collapse, 0.5)]
}

/// The moment and the greatest rotation of the first hinge of a member.
#[track_caller]
fn law_of(model: &AnalysisModel, member: usize) -> (f64, ChordRotation) {
    let demand = demand_of(model, &collapse());
    let hinges = demand.model.project.member_further_hinges.get(&member).unwrap_or_else(|| panic!("{:?}", demand.issues));
    let law = &demand.model.project.uniaxial_materials[hinges[0].material];
    close(law.end_force, law.yield_force, 1.0e-12);
    (law.yield_force, law.chord.expect("chord"))
}

/// Bending, 1 m under 100 kN: x = 100/531.25 = 0.188235 m, M = 100·(1 − x)/2 = 40.5882 kN·m. Diagonal, 2 m under 200 kN with τ0d = 30 kPa:
/// 0.5·45/1.5·√(1 + 400/45) = 47.1699 kN by 3 m, less than the 162.353 of the bending. Sliding, 3 m under 200 kN with fv0 = 24 kPa, friction and all
/// over 1.2: V = (0.25·24·3·(1.5 − 3·V/200) + 80)/1.2 is 107/1.47 = 72.7891 kN by 3 m, less than the 262.353 of the bending.
#[test]
fn the_least_mechanism_gives_the_law_of_a_pier() {
    for (length, weight, strengths, moment, rotation) in
        [(1.0, 100.0e3, [0.2e6, 0.1e6], 40_588.2, 0.01), (2.0, 200.0e3, [0.2e6, 30.0e3], 141_509.7, 0.005), (3.0, 200.0e3, [20.0e3, 0.1e6], 218_367.3, 0.005)]
    {
        let (found, chord) = law_of(&piers(length, weight, strengths[0], strengths[1]), 0);
        close(found, moment, 1.0e-5);
        assert_eq!(chord.ultimate, rotation);
        close(chord.shear_span, HEIGHT, 1.0e-6);
        // Elastic up to its strength.
        let inertia = 0.25 * length.powi(3) / 12.0;
        close(chord.yielding, 1.001 * moment * HEIGHT / (3.0 * MODULUS * inertia), 1.0e-5);
    }
}

/// Regular, φ = 1.2: 0.5/1.5·(20 + 0.577·400)/(1 + 0.577·1.2) = 49.397 kN by 3 m, less than the 162.353 of the bending.
#[test]
fn modern_hollow_blocks_crack_at_a_smaller_rotation() {
    for (hollow_blocks, rotation) in [(false, 0.005), (true, 0.004)] {
        let mut model = piers(2.0, 200.0e3, 20.0e3, 0.1e6);
        masonry(&mut model).masonry_diagonal_strength = None;
        let state = MasonryStateData { interlocking: Some(1.2), hollow_blocks, ..typed("SolidBricks") };
        model.member_verification.get_mut(&0).expect("pier").masonry_state = Some(state);
        let (moment, chord) = law_of(&model, 0);
        close(moment, 148_191.9, 1.0e-5);
        assert_eq!(chord.ultimate, rotation);
    }
}

fn masonry(model: &mut AnalysisModel) -> &mut MaterialData {
    let material = model.members[0].material;
    model.project.material_data.get_mut(&material).expect("masonry")
}

/// A new masonry, fm = 2.5 MPa, whose fvk0 is 0.7 of the shear strength of `model`.
fn new(mut model: AnalysisModel) -> AnalysisModel {
    model.project.existing_building.enabled = false;
    model.member_verification.values_mut().for_each(|design| design.masonry_state = None);
    let data = masonry(&mut model);
    (data.masonry_mean_compression_strength, data.masonry_mean_horizontal_strength) = (Some(2.5e6), Some(2.5e6));
    data.masonry_shear_strength *= 0.7 / 1.2;
    model
}

/// Bending, 1 m under 100 kN as in the first test, ν = 0.16; under 200 kN 200·(1 − 200/531.25)/2 = 62.3529 kN·m, ν = 0.32: 1.25 %·0.68 = 0.0085.
/// Sliding, 3 m under 200 kN with fvm0 = 14/0.7 = 20 kPa: V = 0.25·20·(4.5 − 0.045·V) + 80 is 102.5/1.225 = 83.6735 kN by 3 m.
#[test]
fn a_new_masonry_has_its_laws_from_mean_strengths() {
    for (length, weight, sliding, moment, rotation) in
        [(1.0, 100.0e3, 0.2e6, 40_588.2, 0.01), (1.0, 200.0e3, 0.2e6, 62_352.9, 0.0085), (3.0, 200.0e3, 20.0e3, 251_020.4, 0.005)]
    {
        let mut model = new(piers(length, weight, sliding, 1.0));
        let (found, chord) = law_of(&model, 0);
        close(found, moment, 1.0e-5);
        close(chord.ultimate, rotation, 1.0e-9);
        // The mean value given comes first.
        masonry(&mut model).masonry_shear_strength = 1.0;
        masonry(&mut model).masonry_mean_shear_strength = Some(sliding);
        close(law_of(&model, 0).0, moment, 1.0e-5);
    }
}

fn bars() -> MasonryReinforcementData {
    MasonryReinforcementData {
        edge_area: 2.0e-4,
        edge_distance: 0.1,
        shear_area: 1.0e-5,
        shear_spacing: 0.4,
        yield_strength: 450.0e6,
        characteristic_yield_strength: None,
        face_distance: None,
        elastic_modulus: 200.0e9,
    }
}

/// 1 m under 100 kN with 2 cm² at 0.1 m from each edge, 450 MPa: with x = 0.249615 m the near bars have 419.568 MPa and 0.85·2.5·0.25·0.8·x = 106.086 kN
/// press the masonry: 106.086·0.400154 + (83.9136 + 90)·0.4 = 112.016 kN·m. Sliding, 3 m under 200 kN: 2.9·0.25·20 + 80 = 94.5 kN by 3 m, as 0.1 cm² every
/// 0.4 m are 0.01 % and do not count; 0.4 cm² do, 94.5 + 0.6·2.9·0.4·450/0.4·0.1 = 172.8 kN, with 6 cm² at the edges.
#[test]
fn a_reinforced_masonry_has_the_strength_and_the_rotation_of_its_bars() {
    let bars = bars();
    let with = |length, weight, bars| {
        let mut model = new(piers(length, weight, 20.0e3, 1.0));
        model.member_verification.get_mut(&0).expect("pier").masonry_reinforcement = Some(bars);
        model
    };
    let many = MasonryReinforcementData { edge_area: 6.0e-4, shear_area: 4.0e-5, ..bars };
    for (length, weight, bars, moment, rotation) in
        [(1.0, 100.0e3, bars, 112_016.3, 0.016), (3.0, 200.0e3, bars, 283_500.0, 0.008), (3.0, 200.0e3, many, 518_400.0, 0.008)]
    {
        let (found, chord) = law_of(&with(length, weight, bars), 0);
        close(found, moment, 1.0e-5);
        close(chord.ultimate, rotation, 1.0e-9);
    }
    let lacking = with(1.0, 100.0e3, MasonryReinforcementData { yield_strength: 0.0, ..bars });
    assert_eq!(refused(&lacking, 0), HingeRefusal::MasonryReinforcement);
    let report = verify_seismic(&demand_of(&with(1.0, 100.0e3, bars), &[state(SeismicLimitState::LifeSafety, 0.5)]), &Ntc2018).expect("report");
    assert!(report.notes.iter().any(|note| note.message.contains("l'armatura della muratura non conta in queste verifiche")));
}

/// Two walls of the same strength reach 0.01 together at 0.03 m; three quarters of it at the SLV. At the SLD the elastic limit of the bilinear.
#[test]
fn the_pushover_follows_the_laws_of_the_piers() {
    let limits = [state(SeismicLimitState::LifeSafety, 1.0), state(SeismicLimitState::Damage, 0.5), state(SeismicLimitState::Collapse, 1.2)];
    let model = piers(1.0, 100.0e3, 0.2e6, 0.1e6);
    let demand = demand_of(&model, &limits);
    let (moment, chord) = law_of(&model, 0);
    let run = &demand.limit_states[0].pushover[0];
    close(run.curve[1].displacement, chord.yielding * HEIGHT, 1.0e-6);
    close(run.curve[1].shear, 2.0 * moment / HEIGHT, 1.0e-6);
    close(run.curve[2].displacement, 0.01 * HEIGHT, 1.0e-6);
    for (limit, capacity) in demand.limit_states.iter().zip([0.75 * 0.01 * HEIGHT, chord.yielding * HEIGHT, 0.01 * HEIGHT]) {
        let run = &limit.pushover[0];
        close(run.capacity * run.bilinear.participation, capacity, 1.0e-5);
    }
    let report = verify_seismic(&demand, &Ntc2018).expect("report");
    let kinds =
        |report: &VerificationReport, kind| report.entries.iter().filter(|entry| entry.node.is_none() && entry.member == 0 && entry.kind == kind).count();
    // The capacity is that of the building; its bending and its shear in the plane are in the law; the rest is checked.
    assert_eq!(kinds(&report, VerificationKind::SeismicAnalysis), 0);
    assert_eq!(kinds(&report, VerificationKind::MasonryInPlane), 0);
    assert!(kinds(&report, VerificationKind::MasonryFlexural) > 0 && kinds(&report, VerificationKind::MasonryResistance) > 0);
    assert!(report.notes.iter().any(|note| note.message.contains("sono nelle leggi delle sue cerniere")));
    // Hinges that the engineer asks at one end alone leave its checks, and end the curve.
    let mut one = model;
    one.project.member_section_hinges.values_mut().for_each(|hinges| hinges.ends = [true, false]);
    let demand = demand_of(&one, &limits);
    assert!(matches!(demand.limit_states[0].pushover[0].end, CurveEnd::HingeUltimate { .. }));
    let report = verify_seismic(&demand, &Ntc2018).expect("report");
    assert!(kinds(&report, VerificationKind::MasonryInPlane) > 0);
    let rotation = report.entries.iter().find(|entry| {
        (entry.kind, entry.limit_state, entry.node, entry.member) == (VerificationKind::SeismicAnalysis, VerificationLimitState::Seismic, None, 0)
    });
    close(rotation.expect("chord rotation").values[1].value, 0.0075, 1.0e-9);
}

/// The two piers of 13.5294 kN up to 0.03 m with a third that cracks at 0.25·3/1.5·√(1 + 400/3) = 5.79511 kN, up to 0.015 m; stiff beams make them
/// sway together. The third is in the wall of the others, or in another at 4 m.
fn three(apart: f64) -> AnalysisModel {
    let mut model = piers(1.0, 100.0e3, 0.2e6, 0.1e6);
    model.materials[1].elastic_modulus *= 1.0e4;
    let mut weak = model.materials[model.members[0].material].clone();
    weak.name = "Weak".into();
    model.materials.push(weak);
    let foot = node(&mut model, [4.0, apart, 0.0], Support::FIXED);
    let top = node(&mut model, [4.0, apart, HEIGHT], Support { uy: true, rx: true, rz: true, ..Support::FREE });
    model.node_loads.push(NodeLoad { case: 0, node: top, force: V3::new(0.0, 0.0, -100.0e3), moment: V3::ZERO });
    let pier = member(&mut model, foot, top, 0);
    let first = model.members[0].clone();
    (model.members[pier].angle, model.members[pier].kind, model.members[pier].material) = (first.angle, first.kind, model.materials.len() - 1);
    model.project.member_section_hinges.insert(pier, SectionHinges::default());
    model.member_verification.insert(pier, model.member_verification[&0].clone());
    let data = MaterialData { masonry_diagonal_strength: Some(1.2 * 2.0e3), ..model.project.material_data[&first.material] };
    model.project.material_data.insert(model.materials.len() - 1, data);
    let beam = member(&mut model, 3, top, 0);
    let other = model.members[2].clone();
    (model.members[beam].releases, model.members[beam].material, model.members[beam].kind) = (other.releases, other.material, other.kind);
    // Across the wall it would hold the turn of the head by its torsion.
    model.members[beam].releases[0][0] = true;
    model
}

const EVERY: [SeismicLimitState; 4] = [SeismicLimitState::Collapse, SeismicLimitState::LifeSafety, SeismicLimitState::Damage, SeismicLimitState::Operational];

/// The displacement that each limit state admits along x, and the first run.
#[track_caller]
fn admitted(model: &AnalysisModel) -> ([f64; 4], PushoverRun) {
    let demand = demand_of(model, &EVERY.map(|limit| state(limit, 0.5)));
    let run = |limit: usize| demand.limit_states[limit].pushover.first().unwrap_or_else(|| panic!("{:?}", demand.issues)).clone();
    ([0, 1, 2, 3].map(|limit| run(limit).capacity * run(limit).bilinear.participation), run(0))
}

/// The third pier loses its shear at 0.015 m and the curve goes on with 27.0588 of 32.8539 kN, over 80 %, up to 0.03 m. Bilinear: k = 0.6·32.8539/2.00607 mm =
/// 9826.27 kN/m, 29.5134 kN, elastic up to 3.00352 mm, before the 3.90037 at which the last pier of the wall has its strength.
#[test]
fn a_pier_at_its_limit_loses_its_shear_and_the_curve_goes_on() {
    let (limits, run) = admitted(&three(0.0));
    let at =
        |displacement: f64| run.curve.iter().filter(|point| (point.displacement - displacement).abs() < 1.0e-5).map(|point| point.shear).collect::<Vec<_>>();
    let shears = at(0.015);
    assert!(shears.len() > 1, "{:?}", run.curve);
    close(shears[0], 32_853.94, 1.0e-4);
    close(shears[shears.len() - 1], 27_058.82, 1.0e-4);
    close(at(0.03)[0], 27_058.82, 1.0e-4);
    assert_eq!(run.end, CurveEnd::StrengthLost);
    for (found, expected) in limits.into_iter().zip([0.03, 0.0225, 3.003_52e-3, 2.002_35e-3]) {
        close(found, expected, 1.0e-3);
    }
}

/// Alone in its wall the third pier ends the curve: 0.015 m. At the SLD it has its strength from 1.67066 mm, that count from three quarters of the greatest
/// shear, 2.71644 mm; the bilinear is elastic up to 3.32004. With stiff floors the engineer leaves the end out: 0.03 m.
#[test]
fn all_the_piers_of_a_storey_in_a_wall_end_the_curve() {
    let mut model = three(4.0);
    let (limits, run) = admitted(&model);
    assert_eq!(run.end, CurveEnd::PiersUltimate);
    for (found, expected) in limits.into_iter().zip([0.015, 0.01125, 2.716_44e-3, 1.810_96e-3]) {
        close(found, expected, 1.0e-3);
    }
    let left_out = |model: &AnalysisModel| {
        let report = verify_seismic(&demand_of(model, &collapse()), &Ntc2018).expect("report");
        report.notes.iter().any(|note| note.message.contains("condizione su tutti i maschi di un piano omessa"))
    };
    assert!(!left_out(&model));
    model.project.masonry_piers_left_out = true;
    assert!(left_out(&model));
    let (limits, run) = admitted(&model);
    assert_eq!(run.end, CurveEnd::StrengthLost);
    close(limits[0], 0.03, 1.0e-3);
}

/// 300 kN over g and 29.5 kN of strength: q* is over 3 at the SLV and within 4 at the SLC under the same 3.5 m/s².
#[test]
fn the_ratio_of_the_forces_has_its_own_limits() {
    let demand = demand_of(&three(0.0), &[state(SeismicLimitState::Collapse, 3.5), state(SeismicLimitState::LifeSafety, 3.5)]);
    let report = verify_seismic(&demand, &Ntc2018).expect("report");
    for (state, limit, satisfied) in [(VerificationLimitState::Collapse, 4.0, true), (VerificationLimitState::Seismic, 3.0, false)] {
        let row = report.entries.iter().find(|entry| entry.limit_state == state && entry.formula.contains("q*/q* limite")).expect("q*");
        assert_eq!((row.values[1].value, row.satisfied), (limit, satisfied));
        close(row.values[0].value, 3.5 * 300.0e3 / 9.81 / 29_513.4, 2.0e-3);
    }
}

/// The curve of a new masonry: no more than the displacement of its greatest shear at the SLD and SLO, and within the drift, 0.002·3 = 6 mm and two thirds
/// of it. Yielding is at 3.90 mm, or at 7.80 with half of the modulus; with bars at 10.76 mm, and the drift is 0.003·3 = 9 mm.
#[test]
fn a_new_masonry_has_its_limits_on_the_curve() {
    let stiff = || new(piers(1.0, 100.0e3, 0.2e6, 1.0));
    let mut soft = stiff();
    let masonry = soft.members[0].material;
    soft.materials[masonry].elastic_modulus /= 2.0;
    let mut reinforced = stiff();
    reinforced.member_verification.values_mut().for_each(|design| design.masonry_reinforcement = Some(bars()));
    let mut mixed = reinforced.clone();
    // Of two stiffnesses, they sway together with a stiff beam alone.
    mixed.materials[1].elastic_modulus *= 1.0e4;
    mixed.member_verification.get_mut(&1).expect("pier").masonry_reinforcement = None;
    for (model, damage, operational) in
        [(stiff(), None, None), (soft, Some(6.0e-3), Some(4.0e-3)), (reinforced, Some(9.0e-3), Some(6.0e-3)), (mixed, Some(6.0e-3), Some(4.0e-3))]
    {
        let (limits, run) = admitted(&model);
        let greatest = run.curve.iter().find(|point| point.shear > 0.999_999 * run.curve.iter().map(|point| point.shear).fold(0.0, f64::max));
        let greatest = greatest.expect("greatest shear").displacement;
        close(limits[2], damage.unwrap_or(greatest), 1.0e-5);
        close(limits[3], operational.unwrap_or(greatest), 1.0e-5);
        let demand = demand_of(&model, &EVERY.map(|limit| state(limit, 0.5)));
        assert!(!demand.issues.iter().any(|issue| matches!(issue, SeismicIssue::MasonryDrift(_))), "{:?}", demand.issues);
        let report = verify_seismic(&demand, &Ntc2018).expect("report");
        assert!(report.notes.iter().any(|note| note.message.contains("entro uno spostamento di interpiano di")));
    }
}

/// Hinges of 30 kN·m given by the engineer, 1 mrad to their strength and then down to a half in 20 mrad. The greatest shear is 20 kN at 2.88 + 3 = 5.88 mm;
/// at 80 % of it, 16 kN, the hinges have turned by 9 mrad: 2.304 + 27 = 29.304 mm. The area is 480.432 J, k = 20/5.88 = 3401.36 kN/m and
/// 18.0245 kN: elastic up to 5.29920 mm. Under 3.5 m/s² q* = 3.5·200/9.81/18.0245 = 3.95882, within 4 at the SLC and over 3 at the SLV.
#[test]
fn hinges_given_by_hand_follow_the_curve_of_a_masonry() {
    let mut model = piers(1.0, 100.0e3, 0.2e6, 0.1e6);
    model.project.member_section_hinges.clear();
    let law = UniaxialMaterial {
        kind: UniaxialKind::Bilinear,
        yield_deformation: 1.0e-3,
        yield_force: 30.0e3,
        end_deformation: 21.0e-3,
        end_force: 15.0e3,
        ..Default::default()
    };
    model.project.uniaxial_materials = vec![law];
    for pier in [0, 1] {
        model.project.member_plastic_hinges.insert(pier, PlasticHingeData { end: 0, dof: 4, material: 0 });
    }
    let (limits, run) = admitted(&model);
    assert_eq!(run.end, CurveEnd::StrengthLost);
    for (found, expected) in limits.into_iter().zip([29.304e-3, 0.75 * 29.304e-3, 5.299_20e-3, 5.299_20e-3 * 2.0 / 3.0]) {
        close(found, expected, 1.0e-5);
    }
    let demand = demand_of(&model, &[state(SeismicLimitState::Collapse, 3.5), state(SeismicLimitState::LifeSafety, 3.5)]);
    let report = verify_seismic(&demand, &Ntc2018).expect("report");
    for (state, limit, satisfied) in [(VerificationLimitState::Collapse, 4.0, true), (VerificationLimitState::Seismic, 3.0, false)] {
        let row = report.entries.iter().find(|entry| entry.limit_state == state && entry.formula.contains("q*/q* limite")).expect("q*");
        assert_eq!((row.values[1].value, row.satisfied), (limit, satisfied));
        close(row.values[0].value, 3.958_82, 1.0e-4);
    }
    // The rotation of each hinge has its row, against the end of its own law.
    assert!(report.entries.iter().any(|entry| entry.formula.contains("Cerniera plastica") && entry.values[1].value == 21.0e-3));
}

/// A second storey on the piers, 3.75 m high, with a third of the load of the first; stiff, for a short period.
fn two_storeys() -> AnalysisModel {
    let mut model = piers(1.0, 100.0e3, 0.2e6, 0.1e6);
    let masonry = model.members[0].material;
    model.materials[masonry].elastic_modulus *= 10.0;
    for (pier, x) in [0.0, 2.0].into_iter().enumerate() {
        let top = node(&mut model, [x, 0.0, 2.25 * HEIGHT], Support { uy: true, rx: true, rz: true, ..Support::FREE });
        model.node_loads.push(NodeLoad { case: 0, node: top, force: V3::new(0.0, 0.0, -100.0e3 / 3.0), moment: V3::ZERO });
        let upper = member(&mut model, pier + 2, top, 0);
        (model.members[upper].angle, model.members[upper].kind) = (model.members[pier].angle, MemberKind::Wall);
        model.project.member_section_hinges.insert(upper, SectionHinges::default());
        model.member_verification.insert(upper, model.member_verification[&pier].clone());
    }
    model
}

/// The first mode has about two thirds of the mass: enough for a new masonry. An existing one has forces by weight and height: 100·3 to 33.3·6.75.
#[test]
fn the_forces_of_a_masonry_need_less_mass_in_the_mode() {
    for (model, distribution, said) in [
        (new(two_storeys()), PushoverDistribution::FundamentalMode, "nella forma del modo fondamentale"),
        (two_storeys(), PushoverDistribution::StaticForces, "dell'analisi statica lineare"),
    ] {
        let demand = demand_of(&model, &collapse());
        let run = &demand.limit_states[0].pushover[0];
        assert!(run.mode_mass > 0.60 && run.mode_mass < 0.75, "{}", run.mode_mass);
        assert_eq!(run.distribution, distribution, "{:?}", demand.issues);
        let report = verify_seismic(&demand, &Ntc2018).expect("report");
        let mass = format!("{:.1}%", 100.0 * run.mode_mass);
        assert!(report.notes.iter().any(|note| note.message.contains(said) && note.message.contains(&mass)), "{:?}", report.notes);
        if distribution == PushoverDistribution::StaticForces {
            let case = demand.model.load_cases.iter().position(|case| case.name == "SLC Px4").expect("push");
            let force =
                |node: usize| demand.model.node_loads.iter().filter(|load| load.case == case && load.node == node).map(|load| load.force.x).sum::<f64>();
            close(force(2) / force(4), 4.0 / 3.0, 1.0e-9);
        }
    }
}

/// The beam between the piers as a spandrel 1 m high and 2 m long, stiffly joined: its shear span is 1 m.
fn spandrel(diagonal: f64, data: MasonrySpandrelData) -> AnalysisModel {
    let mut model = piers(1.0, 100.0e3, 0.1e6, diagonal);
    model.project.member_section_hinges = [(2, SectionHinges::default())].into();
    model.members[2].releases = [[false; 3]; 2];
    model.members[2].material = model.members[0].material;
    let state = MasonryStateData { interlocking: Some(0.8), ..typed("SolidBricks") };
    let design = MemberVerificationData { masonry_state: Some(state), masonry_coupling: true, masonry_spandrel: Some(data), ..Default::default() };
    model.member_verification.insert(2, design);
    model
}

/// With τ0d = 0.2 MPa it bends first. A bar of 80 kN: 80·(1 − 80/531.25)/2 = 33.9765 kN·m up to 0.02. The blocks alone, under 0.4 MPa in the piers:
/// ft = 0.1 + 0.577·0.2/0.8 = 0.24425 MPa, x = 0.103092 m, M = 27.3837 kN·m up to 0.015. With τ0d = 30 kPa it cracks at 0.25·45/1.5 = 7.5 kN, up to
/// 0.005; its lintel then keeps a share of it, up to 0.015.
#[test]
fn a_spandrel_bends_or_cracks_and_a_lintel_keeps_its_residual_shear() {
    let tie = MasonryTie { kind: MasonryTieKind::BondBeam, capacity: MasonryTieCapacity::Force(80.0e3), held: true };
    let tied = MasonrySpandrelData { tie: Some(tie), ..Default::default() };
    let blocks = MasonrySpandrelData { pier_stress: Some(0.4e6), ..Default::default() };
    let over = |lintel| MasonrySpandrelData { lintel: Some(lintel), ..tied };
    for (diagonal, data, moment, rotation) in [
        (0.2e6, tied, 33_976.5, 0.02),
        (0.2e6, over(MasonryLintel::Timber), 33_976.5, 0.02),
        (0.2e6, blocks, 27_383.7, 0.015),
        (30.0e3, tied, 7_500.0, 0.005),
        (30.0e3, over(MasonryLintel::ConcreteOrSteel), 7_500.0, 0.005),
        (30.0e3, over(MasonryLintel::Timber), 7_500.0, 0.005),
        (30.0e3, over(MasonryLintel::Arch), 7_500.0, 0.005),
    ] {
        let (found, chord) = law_of(&spandrel(diagonal, data), 2);
        close(chord.shear_span, 1.0, 1.0e-6);
        close(found, moment, 1.0e-5);
        assert_eq!(chord.ultimate, rotation);
        let after = chord.after.expect("a spandrel lets the curve go on");
        let kept = if rotation < 0.015 { data.lintel } else { None };
        let share = kept.map_or(0.0, |lintel| [0.6, 0.4, 0.1][lintel as usize]);
        assert_eq!((after.share, after.rotation), (share, if kept.is_some() { 0.015 } else { rotation }));
    }
}

/// Between piers that stay elastic, V = 3EI/h³·u + 1.5·M/h each: the base shear falls by what the moment at the two ends does. The spandrel goes from
/// 7.5 kN·m to the 4.5 that a lintel of steel keeps, and then to nothing.
#[test]
fn a_spandrel_keeps_its_residual_shear_and_then_nothing() {
    let tie = MasonryTie { kind: MasonryTieKind::BondBeam, capacity: MasonryTieCapacity::Force(80.0e3), held: true };
    let falls = |lintel| {
        let data = MasonrySpandrelData { tie: Some(tie), lintel, ..Default::default() };
        let demand = demand_of(&spandrel(30.0e3, data), &collapse());
        let run = demand.limit_states[0].pushover[0].clone();
        let level = run.curve.windows(2).filter(|pair| pair[1].displacement == pair[0].displacement);
        level.map(|pair| pair[0].shear - pair[1].shear).collect::<Vec<_>>()
    };
    let kept = falls(Some(MasonryLintel::ConcreteOrSteel));
    assert_eq!(kept.len(), 2, "{kept:?}");
    close(kept[0], 3.0e3, 1.0e-4);
    close(kept[1], 4.5e3, 1.0e-4);
    let lost = falls(None);
    assert_eq!(lost.len(), 1, "{lost:?}");
    close(lost[0], 7.5e3, 1.0e-4);
}

/// 34 kN·m of a new spandrel with a bond beam, up to 0.01; with fvm0 = 20 kPa h·t·fvm0 = 5 kN by 1 m, up to 0.005. A tie alone does not carry it.
#[test]
fn a_new_spandrel_has_its_laws_with_a_bond_beam_alone() {
    let with = |kind, sliding: f64| {
        let tie = MasonryTie { kind, capacity: MasonryTieCapacity::Force(80.0e3), held: true };
        let mut model = new(spandrel(1.0, MasonrySpandrelData { tie: Some(tie), ..Default::default() }));
        masonry(&mut model).masonry_shear_strength = 0.7 * sliding;
        model
    };
    for (sliding, moment, rotation) in [(0.2e6, 33_976.5, 0.01), (20.0e3, 5_000.0, 0.005)] {
        let (found, chord) = law_of(&with(MasonryTieKind::BondBeam, sliding), 2);
        close(found, moment, 1.0e-5);
        close(chord.ultimate, rotation, 1.0e-9);
    }
    assert_eq!(refused(&with(MasonryTieKind::Tie, 0.2e6), 2), HingeRefusal::SpandrelHold);
}

fn refused(model: &AnalysisModel, member: usize) -> HingeRefusal {
    let demand = demand_of(model, &collapse());
    assert!(!demand.model.project.member_further_hinges.contains_key(&member));
    let of = |issue: &SeismicIssue| {
        if let SeismicIssue::HingeNotDerived { member: other, reason } = issue { (*other == member).then_some(*reason) } else { None }
    };
    demand.issues.iter().find_map(of).expect("refusal")
}

#[test]
fn what_gives_no_law_to_a_masonry_is_said() {
    let pier = |change: &dyn Fn(&mut AnalysisModel)| {
        let mut model = piers(1.0, 100.0e3, 0.2e6, 0.1e6);
        change(&mut model);
        refused(&model, 0)
    };
    assert_eq!(pier(&|model| masonry(model).existing_material = false), HingeRefusal::MasonryMeanStrength);
    assert_eq!(pier(&|model| model.member_verification.clear()), HingeRefusal::MasonryType);
    assert_eq!(pier(&|model| masonry(model).masonry_diagonal_strength = None), HingeRefusal::MasonryCracking);
    assert_eq!(pier(&|model| model.members[0].angle = 0.0), HingeRefusal::OutOfPlane);
    // More than the 531.25 kN that crush it.
    assert_eq!(pier(&|model| model.node_loads.iter_mut().for_each(|load| load.force.z = -540.0e3)), HingeRefusal::AxialForce);
    let mesh = |model: &mut AnalysisModel| {
        model.project.wall_reinforcement_types =
            vec![WallReinforcementData { composite: Some(WallComposite::Mesh(WallMesh::default())), ..Default::default() }];
        model.project.member_wall_reinforcements.insert(0, 0);
    };
    assert_eq!(pier(&mesh), HingeRefusal::MasonryComposite);
    // Nothing says how much the piers press the ends of the spandrel.
    assert_eq!(refused(&spandrel(0.2e6, MasonrySpandrelData::default()), 2), HingeRefusal::SpandrelHold);
    // Another code is silent on these pushovers, and gives no law.
    let demand = demand_by(&piers(1.0, 100.0e3, 0.2e6, 0.1e6), &collapse(), &Eurocode::default());
    assert!(demand.model.project.member_further_hinges.is_empty());
}

/// Said of a building whose drift is that of a confined masonry.
#[test]
fn a_confined_masonry_is_refused_by_name() {
    let mut model = new(piers(1.0, 100.0e3, 0.2e6, 1.0));
    model.project.member_section_hinges.clear();
    let permanent = CombinationAction::explicit(0, ActionKind::PermanentStructural, PsiFactors { psi0: 0.0, psi1: 0.0, psi2: 0.0 }, 1.3, 1.0);
    for (infill, refused) in [(DriftLimitKind::ConfinedMasonry, true), (DriftLimitKind::OrdinaryMasonry, false)] {
        let input = SeismicDemandInput {
            actions: &[permanent],
            limit_states: &[state(SeismicLimitState::LifeSafety, 0.5)],
            method: SeismicMethod::LateralForces,
            modes: 1,
            vertical_declared: false,
            eccentricity: 0.05,
            infill,
            norm: &Ntc2018,
            settings: Settings::default(),
        };
        let demand = seismic_demand(&model, &input).expect("demand");
        assert_eq!(demand.issues.contains(&SeismicIssue::ConfinedMasonry), refused, "{:?}", demand.issues);
        let report = verify_seismic(&demand, &Ntc2018).expect("report");
        let named = |report: &VerificationReport, text: &str| report.not_verified.iter().any(|check| check.reason.message().contains(text));
        assert_eq!(named(&report, "EN 1996-1-1"), refused);
        // A code that says nothing of it, not even where to look.
        assert_eq!(named(&verify_seismic(&demand, &Eurocode::default()).expect("report"), "strengths of a confined masonry"), refused);
        // Tab. 7.3.II: 2.0, and 3.0 designed by capacity.
        for (q0, capacity_design, open) in [(2.0, false, false), (2.5, false, true), (3.0, true, false)] {
            let mut demand = demand.clone();
            let project = &mut demand.model.project;
            (project.q_from_code, project.masonry_capacity_design) = (true, capacity_design);
            (project.behaviour[0].q0, project.behaviour[1].q0) = (q0, q0);
            let report = verify_seismic(&demand, &Ntc2018).expect("report");
            assert_eq!(named(&report, "q0 without capacity design = 2.5 outside 1–2 of"), refused && open, "{:?}", report.not_verified);
        }
    }
}
