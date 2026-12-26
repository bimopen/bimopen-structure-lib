// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/other_code.rs"]
mod other_code;

use bimopen_structure::{
    AnalysisError, AnalysisModel, LoadCase, Material, MaterialData, MaterialKind, Member, MemberKind, MemberVerificationData, Node, NodeLoad, ProfileData,
    ProfileKind, Section, Settings, SteelBracing, SteelDuctileMember, SteelDuctilityClass, SteelDuctilityInput, Support, V3, VerificationKind,
    VerificationLimitState, VerificationReport, check_steel_ductility, solve, verify_all,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> SteelDuctilityInput {
    SteelDuctilityInput { axial_demand: 600_000.0, axial_capacity: 2.0e6, section_class: 2, ductility_class: SteelDuctilityClass::B, q0: 3.0, bracing: None }
}

#[test]
fn steel_ductility_matches_class_b_and_class_a_examples() {
    let class_b = check_steel_ductility(&input(), SteelDuctileMember::Column, &Ntc2018).expect("class B example");
    assert!((class_b.axial_ratio - 0.3).abs() < 1.0e-12);
    assert_eq!(class_b.required_section_class, 2);
    assert!(class_b.axial_satisfied);
    assert!(class_b.class_satisfied);
    assert!(class_b.satisfied);

    let class_a = check_steel_ductility(
        &SteelDuctilityInput { axial_demand: 700_000.0, section_class: 1, ductility_class: SteelDuctilityClass::A, q0: 4.5, ..input() },
        SteelDuctileMember::Column,
        &Ntc2018,
    )
    .expect("class A example");
    assert!((class_a.axial_ratio - 0.35).abs() < 1.0e-12);
    assert_eq!(class_a.required_section_class, 1);
    assert!(!class_a.axial_satisfied);
    assert!(class_a.class_satisfied);
    assert!(!class_a.satisfied);
}

#[test]
fn dissipative_beams_use_the_tighter_axial_limit() {
    // NTC 2018 [7.5.5]: NEd/Npl,Rd ≤ 0.15 for beams. NEd=400 kN, Npl,Rd=2000 kN → ratio 0.20:
    // within the 0.3 column limit of [7.5.3], beyond the 0.15 beam limit.
    let column =
        check_steel_ductility(&SteelDuctilityInput { axial_demand: 400_000.0, ..input() }, SteelDuctileMember::Column, &Ntc2018).expect("column limit");
    assert!((column.axial_ratio - 0.2).abs() < 1.0e-12);
    assert!(column.axial_satisfied);
    let beam = check_steel_ductility(&SteelDuctilityInput { axial_demand: 400_000.0, ..input() }, SteelDuctileMember::Beam, &Ntc2018).expect("beam limit");
    assert!(!beam.axial_satisfied);
    assert!(!beam.satisfied);
}

#[test]
fn steel_ductility_rejects_wrong_class_and_q0_outside_table() {
    let wrong_class =
        check_steel_ductility(&SteelDuctilityInput { ductility_class: SteelDuctilityClass::A, q0: 4.5, ..input() }, SteelDuctileMember::Column, &Ntc2018)
            .expect("wrong section class example");
    assert!(!wrong_class.class_satisfied);
    assert!(!wrong_class.satisfied);

    assert!(matches!(
        check_steel_ductility(&SteelDuctilityInput { q0: 2.0, ..input() }, SteelDuctileMember::Column, &Ntc2018),
        Err(AnalysisError::Norm { .. })
    ));
    assert!(
        check_steel_ductility(&SteelDuctilityInput { ductility_class: SteelDuctilityClass::A, q0: 4.0, ..input() }, SteelDuctileMember::Column, &Ntc2018)
            .is_err()
    );
}

/// A pinned tower of braced bays, 4 m by 3 m, pushed at the top: every brace, 5 m long, is pulled by 5/4 of the push. S235, class 2, CD"B".
fn tower(storeys: usize, push: f64, tube: [f64; 2]) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    for level in 0..=storeys {
        for x in [0.0, 4.0] {
            let support = Support { ux: level == 0, uz: level == 0, uy: true, rx: true, ry: true, rz: true };
            let position = V3::new(x, 0.0, 3.0 * level as f64);
            model.nodes.push(Node { name: format!("{level} {x}"), position, support, springs: [0.0; 6], mass: [0.0; 6] });
        }
    }
    model.materials.push(Material::steel("S235"));
    let data = MaterialData {
        kind: MaterialKind::Steel,
        yield_strength: 235.0e6,
        ultimate_strength: 360.0e6,
        gamma_m0: 1.05,
        gamma_m1: 1.05,
        gamma_m2: 1.25,
        ..MaterialData::c30_37_b450c()
    };
    model.project.material_data.insert(0, data);
    let [diameter, thickness] = tube;
    for (index, [diameter, thickness]) in [[0.3, 0.02], [diameter, thickness]].into_iter().enumerate() {
        model.sections.push(Section::circular_tube("tube", diameter / 2.0, thickness));
        let dimensions = [diameter, diameter, thickness, thickness];
        model.project.profile_data.insert(index, ProfileData { kind: ProfileKind::CircularTube, dimensions, ..Default::default() });
    }
    for level in 0..storeys {
        let foot = 2 * level;
        let bars = [(foot, foot + 2, MemberKind::Column), (foot + 1, foot + 3, MemberKind::Column), (foot + 2, foot + 3, MemberKind::Beam)];
        for (start, end, kind) in bars.into_iter().chain([(foot, foot + 3, MemberKind::Brace)]) {
            let section = usize::from(kind == MemberKind::Brace);
            let name = format!("{kind:?} {level}");
            let releases = [[false, true, true]; 2];
            model.members.push(Member { name, start, end, material: 0, section, kind, releases, foundation: None, source_element: None, angle: 0.0 });
        }
    }
    model.load_cases = vec![LoadCase { name: "E".into(), self_weight_factor: 0.0 }];
    model.project.case_limit_states.insert(0, VerificationLimitState::Seismic);
    model.node_loads.push(NodeLoad { case: 0, node: 2 * storeys, force: V3::new(push, 0.0, 0.0), moment: V3::ZERO });
    let design = MemberVerificationData { steel_effective_length: Some(5.0), steel_ductility: Some(input()), ..Default::default() };
    for brace in braces(&model) {
        model.member_verification.insert(brace, design.clone());
    }
    model
}

fn braces(model: &AnalysisModel) -> Vec<usize> {
    (0..model.members.len()).filter(|member| model.members[*member].kind == MemberKind::Brace).collect()
}

fn verified(model: &AnalysisModel, norm: &dyn NormPlugin) -> VerificationReport {
    let results = solve(model, &Settings::default()).expect("solved");
    verify_all(model, &[(0, results)], norm).expect("verified")
}

/// The outcome of the braces and the worst of their utilizations; or why they have none.
fn outcome(model: &AnalysisModel, norm: &dyn NormPlugin) -> Result<(bool, f64), String> {
    let report = verified(model, norm);
    let kind = VerificationKind::SteelDuctility;
    if let Some(open) = report.not_verified.iter().find(|open| open.kind == kind) {
        return Err(open.reason.message());
    }
    let entries: Vec<_> = report.entries.iter().filter(|entry| entry.kind == kind).collect();
    let every = braces(model).iter().all(|brace| entries.iter().any(|entry| entry.member == *brace));
    assert!(every, "{:?}", report.not_verified);
    Ok((entries.iter().all(|entry| entry.satisfied), entries.iter().map(|entry| entry.utilization).fold(0.0, f64::max)))
}

fn asked(mut model: AnalysisModel, change: impl Fn(&mut MemberVerificationData)) -> AnalysisModel {
    model.member_verification.values_mut().for_each(change);
    model
}

fn laid(model: AnalysisModel, bracing: SteelBracing) -> AnalysisModel {
    asked(model, |design| design.steel_ductility.as_mut().expect("asked").bracing = Some(bracing))
}

fn near((satisfied, utilization): (bool, f64), expected: (bool, f64)) {
    assert!(satisfied == expected.0 && (utilization / expected.1 - 1.0).abs() < 2.0e-3, "{satisfied} {utilization} for {expected:?}");
}

/// 114.3 × 5: A = 1717 mm², Npl,Rd = 1717·235/1.05 = 384 kN; pulled by 154 kN, 0.40 of it. NTC 2018 §7.5.5 bounds the tube alone: 114.3/5
/// = 22.86 over 36.
#[test]
fn a_brace_has_no_limit_on_its_axial_force() {
    near(outcome(&tower(2, 123.2e3, [0.1143, 0.005]), &Ntc2018).expect("checked"), (true, 0.635));
}

/// 60.3 × 4: i = 19.95 mm, λ = 5000/19.95 = 250.6, over π·√(210000/235) = 93.9: 2.669, past the 2 of NTC 2018 §7.5.5 above two storeys.
/// 114.3 × 5: i = 38.69 mm, λ = 1.376, 1.3/1.376 = 0.945; 219.1 × 8: i = 74.69 mm, λ = 0.713, too stocky for an X alone.
#[test]
fn the_slenderness_of_a_brace_is_bounded_above_two_storeys() {
    use SteelBracing::{Chevron, Crossed, Single};
    let checked = |storeys, tube, bracing| outcome(&laid(tower(storeys, 10.0e3, tube), bracing), &Ntc2018).expect("checked");
    let (thin, middle, stocky) = ([0.0603, 0.004], [0.1143, 0.005], [0.2191, 0.008]);
    near(checked(3, thin, Crossed), (false, 1.334));
    near(checked(3, thin, Chevron), (false, 1.334));
    near(checked(3, middle, Crossed), (true, 0.945));
    near(checked(3, middle, Chevron), (true, 0.688));
    near(checked(3, stocky, Crossed), (false, 1.823));
    near(checked(3, stocky, Chevron), (true, 0.761));
    // 60.3/4 = 15.08 over 36 is what is left where the slenderness has no bound.
    near(checked(2, thin, Crossed), (true, 0.4188));
    near(checked(3, thin, Single), (true, 0.4188));
}

#[test]
fn a_brace_without_its_layout_or_its_length_is_not_verified_and_says_why() {
    let model = tower(3, 10.0e3, [0.1143, 0.005]);
    assert_eq!(outcome(&model, &Ntc2018), Err("Brace 0: schema dei controventi non definito".into()));
    let model = asked(laid(model, SteelBracing::Crossed), |design| design.steel_effective_length = None);
    assert_eq!(outcome(&model, &Ntc2018), Err("Brace 0: lunghezza libera di inflessione non definito".into()));
    // Of the frame of the brace the others say nothing.
    let mut model = tower(2, 10.0e3, [0.1143, 0.005]);
    let brace = braces(&model)[0];
    model.members[brace].kind = MemberKind::Truss;
    assert_eq!(outcome(&model, &Ntc2018), Err("Brace 0: la duttilità dell'acciaio si verifica per travi, colonne e controventi".into()));
}

/// A tube of 100 × 60 × 4: (100 − 8)/4 = 23 over 18; a round one of 219.1 × 5: 43.82 over 36.
#[test]
fn the_walls_of_a_tube_are_bounded_at_any_height() {
    near(outcome(&tower(2, 10.0e3, [0.2191, 0.005]), &Ntc2018).expect("checked"), (false, 1.2172));
    let mut model = tower(2, 10.0e3, [0.1143, 0.005]);
    model.sections[1] = Section::rectangular_tube("tube", 0.06, 0.10, 0.004, 0.004);
    let dimensions = [0.10, 0.06, 0.004, 0.004];
    model.project.profile_data.insert(1, ProfileData { kind: ProfileKind::RectangularTube, dimensions, ..Default::default() });
    near(outcome(&model, &Ntc2018).expect("checked"), (false, 1.2778));
}

/// The bounds are those of the code of the project: here 0.5 of the axial force, slenderness 3 at any height, tubes 20.
#[test]
fn another_code_has_other_bounds_for_a_brace() {
    // It says nothing of the limit states under the earthquake: the case is an ordinary one.
    let checked = |mut model: AnalysisModel| {
        model.project.case_limit_states.clear();
        outcome(&model, &other_code::OtherMembers).expect("checked")
    };
    near(checked(laid(tower(2, 123.2e3, [0.1143, 0.005]), SteelBracing::Single)), (false, 1.143));
    near(checked(laid(tower(3, 10.0e3, [0.0603, 0.004]), SteelBracing::Crossed)), (true, 0.8897));
}
