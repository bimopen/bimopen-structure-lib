// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

#[path = "common/code.rs"]
mod code;
#[path = "common/material.rs"]
mod material;

use bimopen_structure::{
    AnalysisModel, CombinationTerm, FoundationVerificationData, LevelData, LoadCase, LoadCombination, Material, MaterialData, MaterialKind, Member, MemberKind,
    MemberResult, MemberVerificationData, Node, PileVerificationData, Results, Section, Settings, Support, UnverifiedReason, V3, VerificationCase,
    VerificationKind, combine_results, solve, verify, verify_combination,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;

fn node(name: impl Into<String>, x: f64, y: f64, z: f64, fixed: bool) -> Node {
    Node { name: name.into(), position: V3::new(x, y, z), support: if fixed { Support::FIXED } else { Support::default() }, springs: [0.0; 6], mass: [0.0; 6] }
}

fn member(name: impl Into<String>, start: usize, end: usize, material: usize, section: usize, kind: MemberKind) -> Member {
    Member { name: name.into(), start, end, material, section, kind, releases: [[false; 3]; 2], foundation: None, source_element: None, angle: 0.0 }
}

fn complete_rc_model() -> AnalysisModel {
    let mut model = AnalysisModel {
        name: "Telaio due piani con parete e plinti".into(),
        materials: vec![Material::concrete("C30/37")],
        sections: vec![
            Section::rectangular("Colonna 30×40", 0.30, 0.40),
            Section::rectangular("Trave 30×50", 0.30, 0.50),
            Section::rectangular("Parete 20×200", 0.20, 2.0),
            Section::rectangular("Plinto 200×60", 2.0, 0.60),
        ],
        ..Default::default()
    };
    for z in [0.0, 3.0, 6.0] {
        for y in [0.0, 3.0] {
            for x in [0.0, 4.0] {
                let index = model.nodes.len();
                model.nodes.push(node(format!("N{index}"), x, y, z, z == 0.0));
            }
        }
    }
    let at = |level: usize, y: usize, x: usize| level * 4 + y * 2 + x;
    for level in 0..2 {
        for y in 0..2 {
            for x in 0..2 {
                let index = model.members.len();
                model.members.push(member(format!("P{index}"), at(level, y, x), at(level + 1, y, x), 0, 0, MemberKind::Column));
            }
        }
    }
    for level in [1, 2] {
        for y in 0..2 {
            let index = model.members.len();
            model.members.push(member(format!("TX{index}"), at(level, y, 0), at(level, y, 1), 0, 1, MemberKind::Beam));
        }
        for x in 0..2 {
            let index = model.members.len();
            model.members.push(member(format!("TY{index}"), at(level, 0, x), at(level, 1, x), 0, 1, MemberKind::Beam));
        }
    }
    model.members.push(member("Parete 7", 0, 4, 0, 2, MemberKind::Wall));
    for (start, end) in [(0, 1), (1, 3), (3, 2), (2, 0)] {
        let index = model.members.len();
        model.members.push(member(format!("Plinto {index}"), start, end, 0, 3, MemberKind::Foundation));
        model.member_verification.insert(
            index,
            MemberVerificationData {
                foundation: Some(FoundationVerificationData { width: 20.0, length: 20.0, capacity_pressure: 500_000.0 }),
                ..Default::default()
            },
        );
    }
    model.project.material_data.insert(0, MaterialData { kind: MaterialKind::ReinforcedConcrete, ..material::data() });
    model.project.rebar_layers = [0.04, 0.36].map(|depth| bimopen_structure::RebarLayerData { position: 0.0, depth, diameter: 0.016, count: 2 }).to_vec();
    model.project.shear_reinforcement = rc::stirrups();
    model.project.spectrum.points =
        [(1.0, 100.0), (2.0, 300.0)].map(|(period, pseudo_acceleration)| bimopen_structure::SpectrumPoint { period, pseudo_acceleration }).to_vec();
    model.project.spectrum.damping_ratio = 0.05;
    model.project.fundamental_period = Some(0.5);
    model.project.characteristic_period = Some(0.4);
    model.levels = vec![
        LevelData { name: "Base".into(), height: 0.0, rigid_diaphragm: false },
        LevelData { name: "Piano 1".into(), height: 3.0, rigid_diaphragm: false },
        LevelData { name: "Piano 2".into(), height: 3.0, rigid_diaphragm: false },
    ];
    model.load_cases = vec![LoadCase { name: "Permanenti".into(), self_weight_factor: 0.0 }];
    model.combinations = vec![LoadCombination { name: "SLU 1,3".into(), terms: vec![CombinationTerm { case: 0, factor: 1.3 }] }];
    for index in 8..12 {
        model.node_loads.push(bimopen_structure::NodeLoad { case: 0, node: index, force: V3::new(1.0, 0.0, -100_000.0), moment: V3::ZERO });
    }
    model
}

#[test]
fn complete_model_flows_from_analysis_to_verification_and_combination() {
    let model = complete_rc_model();
    let settings = Settings { load_case: 0, ..Settings::default() };
    let results = solve(&model, &settings).expect("two-storey model solves");
    let report = verify(&model, &results, &settings, &Ntc2018).expect("model-driven verification");
    assert!(!report.entries.is_empty());
    assert!(report.entries.iter().any(|entry| entry.kind == VerificationKind::RcFlexure));
    assert!(report.entries.iter().any(|entry| entry.kind == VerificationKind::RcShear));
    assert!(report.entries.iter().all(|entry| entry.kind != VerificationKind::RcSeismicAxial));
    let mut shaken = model.clone();
    shaken.project.case_limit_states.insert(0, bimopen_structure::VerificationLimitState::Seismic);
    let seismic = verify(&shaken, &results, &settings, &Ntc2018).expect("seismic checks");
    assert!(seismic.entries.iter().any(|entry| entry.kind == VerificationKind::RcSeismicAxial));
    // NTC 2018 §7.4.4.5 is of the SLV: at the SLU the wall has the shear capacity of §4.1.2.3.5.
    assert!(seismic.entries.iter().any(|entry| entry.kind == VerificationKind::RcWallShear));
    assert!(report.entries.iter().all(|entry| entry.kind != VerificationKind::RcWallShear));
    // Points without the damping are not a spectrum: the wall is not verified, and the reason names it.
    shaken.project.spectrum.damping_ratio = 0.0;
    let undamped = verify(&shaken, &results, &settings, &Ntc2018).expect("spectrum without damping");
    assert!(undamped.entries.iter().all(|entry| entry.kind != VerificationKind::RcWallShear));
    let reasons: Vec<_> = undamped.not_verified.iter().map(|check| check.reason.message()).collect();
    assert!(reasons.iter().any(|reason| reason.contains("smorzamento")), "{reasons:?}");
    assert!(report.entries.iter().any(|entry| entry.kind == VerificationKind::FoundationBearing));
    assert!(report.entries.iter().all(|entry| entry.utilization.is_finite()));

    let wall = model.members.iter().position(|member| member.kind == MemberKind::Wall).expect("wall index");
    assert!(report.governing(wall).is_some());
    let plinth_force = report
        .entries
        .iter()
        .filter(|entry| entry.kind == VerificationKind::FoundationBearing)
        .map(|entry| entry.values[0].value * entry.values[2].value)
        .sum::<f64>();
    assert!((plinth_force - 400_000.0).abs() < 1.0e-6, "sum of plinth axial forces = {plinth_force}");

    let solved = vec![(0, results.clone())];
    let combined = combine_results(&model.combinations[0], &solved).expect("combined results");
    assert_eq!(combined.members.len(), model.members.len());
    let combination = verify_combination(&model, &model.combinations[0], 0, &solved, &Ntc2018).expect("combination verification");
    let first_case = report.entries.iter().find(|entry| entry.kind == VerificationKind::RcFlexure).expect("case flexure");
    let first_combination = combination.entries.iter().find(|entry| entry.kind == VerificationKind::RcFlexure).expect("combination flexure");
    assert_eq!(first_case.case, VerificationCase::LoadCase(0));
    assert_eq!(first_combination.case, VerificationCase::Combination(0));
    for (case_value, combination_value) in first_case.values.iter().take(2).zip(&first_combination.values) {
        assert!((combination_value.value - 1.3 * case_value.value).abs() < 1.0e-6, "label={}", case_value.label);
    }
}

#[test]
fn missing_wall_reinforcement_leaves_the_wall_unverified_by_name() {
    let mut model = complete_rc_model();
    let mut reinforcement = model.member_reinforcement(16);
    reinforcement.shear.area = 0.0;
    model.member_reinforcement.insert(16, reinforcement);
    model.project.case_limit_states.insert(0, bimopen_structure::VerificationLimitState::Seismic);
    let settings = Settings { load_case: 0, ..Settings::default() };
    let results = solve(&model, &settings).expect("model still solves");
    let report = verify(&model, &results, &settings, &Ntc2018).expect("the other members are checked");
    let open = report.not_verified.iter().find(|check| check.member == Some(16) && check.kind == VerificationKind::RcWallShear).expect("wall left open");
    assert!(open.reason.message().contains("Parete 7") && open.reason.message().contains("armatura orizzontale"));
    assert!(!report.satisfied());
    assert!(report.entries.iter().any(|entry| entry.member == 16 && entry.kind == VerificationKind::RcFlexure));
}

#[test]
fn rc_service_and_ultimate_paths_use_their_own_checks() {
    let mut model = complete_rc_model();
    model.member_verification.insert(
        0,
        MemberVerificationData {
            rc_torsion: Some(rc::torsion()),
            rc_stability: Some(rc::stability()),
            rc_deformation: Some(rc::deformation()),
            rc_service_materials: Some(rc::service_materials()),
            rc_cracking: Some(rc::cracking()),
            ..Default::default()
        },
    );
    let settings = Settings { load_case: 0, ..Settings::default() };
    let results = solve(&model, &settings).expect("model solves");
    let ultimate = verify(&model, &results, &settings, &Ntc2018).expect("ultimate report");
    assert!(ultimate.entries.iter().any(|entry| entry.kind == VerificationKind::RcTorsion));
    assert!(ultimate.entries.iter().any(|entry| entry.kind == VerificationKind::RcShearTorsion));
    assert!(ultimate.entries.iter().any(|entry| entry.kind == VerificationKind::RcStability));
    assert!(!ultimate.entries.iter().any(|entry| entry.kind == VerificationKind::RcService));

    model.project.case_limit_states.insert(0, bimopen_structure::VerificationLimitState::ServiceQuasiPermanent);
    let service = verify(&model, &results, &settings, &Ntc2018).expect("service report");
    assert!(service.entries.iter().any(|entry| entry.kind == VerificationKind::RcService));
    assert!(service.entries.iter().any(|entry| entry.kind == VerificationKind::RcDeformation));
    assert!(service.entries.iter().any(|entry| entry.kind == VerificationKind::RcCracking));
    assert!(!service.entries.iter().any(|entry| entry.kind == VerificationKind::RcFlexure));
}

#[test]
fn control_stations_include_regular_and_reinforcement_changes() {
    let mut model = complete_rc_model();
    let mut reinforcement = model.member_reinforcement(0);
    let mut end_layers = reinforcement.longitudinal.clone();
    end_layers[0].diameter = 0.024;
    reinforcement.longitudinal_sections = vec![
        bimopen_structure::RebarSectionData { start: 0.25, layers: reinforcement.longitudinal.clone() },
        bimopen_structure::RebarSectionData { start: 1.0, layers: end_layers },
    ];
    reinforcement.stirrup_blocks = vec![bimopen_structure::StirrupBlock { start: 0.5, spacing: 0.10 }];
    model.member_reinforcement.insert(0, reinforcement);
    let settings = Settings { load_case: 0, ..Settings::default() };
    let results = solve(&model, &settings).expect("model solves");
    let report = verify(&model, &results, &settings, &Ntc2018).expect("verification stations");
    let stations =
        report.entries.iter().filter(|entry| entry.member == 0 && entry.kind == VerificationKind::RcFlexure).map(|entry| entry.station).collect::<Vec<_>>();
    for expected in [0.0, 0.3, 0.75, 1.5, 3.0] {
        assert!(stations.iter().any(|station| (station - expected).abs() < 1.0e-9), "missing station {expected}: {stations:?}");
    }
    let reinforcement_at = |station: f64| {
        report
            .entries
            .iter()
            .find(|entry| entry.member == 0 && entry.kind == VerificationKind::RcFlexure && (entry.station - station).abs() < 1.0e-9)
            .map(|entry| entry.values[4].value)
            .expect("longitudinal reinforcement")
    };
    close(reinforcement_at(1.2), reinforcement_at(0.9), 1.0e-12);
    assert!(reinforcement_at(3.0) > reinforcement_at(1.2));
}

#[test]
fn service_and_damage_cases_do_not_run_ultimate_checks() {
    for state in [bimopen_structure::VerificationLimitState::Service, bimopen_structure::VerificationLimitState::Damage] {
        let (mut model, results) = forces_model();
        model.project.case_limit_states.insert(0, state);
        let report = verify(&model, &results, &Settings { load_case: 0, ..Settings::default() }, &Ntc2018).expect("limit state report");
        if state == bimopen_structure::VerificationLimitState::Service {
            assert!(report.entries.is_empty(), "unexpected ultimate checks for {state:?}");
        } else {
            assert!(report.entries.iter().all(|entry| entry.kind == VerificationKind::GlobalDrift), "unexpected checks for {state:?}");
        }
        assert!(report.entries.iter().all(|entry| entry.limit_state == state));
    }
}

/// NTC 2018 table 7.3.III: classes I and II ask for the drift at the SLD, III and IV for the drift at the SLO and strength at the SLD.
#[test]
fn the_usage_class_says_what_is_due_at_the_slo_and_at_the_sld() {
    use bimopen_structure::{UsageClass, VerificationLimitState};
    for (usage, state, drift_limit, strength) in [
        (UsageClass::II, VerificationLimitState::Damage, Some(0.005), false),
        (UsageClass::II, VerificationLimitState::Operational, None, false),
        (UsageClass::III, VerificationLimitState::Operational, Some(0.005 * 2.0 / 3.0), false),
        (UsageClass::IV, VerificationLimitState::Damage, None, true),
    ] {
        let (mut model, mut results) = forces_model();
        model.project.usage = usage;
        model.project.case_limit_states.insert(0, state);
        // 3 mm over 3 m.
        results.displacements[1][0] = 0.003;
        let report = verify(&model, &results, &Settings { load_case: 0, ..Settings::default() }, &Ntc2018).expect("report");
        let drift = report.entries.iter().find(|entry| entry.member == 0 && entry.kind == VerificationKind::GlobalDrift);
        assert_eq!(drift.is_some(), drift_limit.is_some(), "drift in class {usage:?} at {state:?}");
        if let (Some(entry), Some(limit)) = (drift, drift_limit) {
            close(entry.utilization, 0.001 / limit, 1.0e-12);
        }
        let resisting = [VerificationKind::SteelPlastic, VerificationKind::TimberCombined, VerificationKind::MasonryResistance, VerificationKind::PileAxial];
        for kind in resisting {
            assert_eq!(report.entries.iter().any(|entry| entry.kind == kind), strength, "{kind:?} in class {usage:?} at {state:?}");
        }
    }
}

/// A code that does not say where the strength is due at a limit state leaves it open there, and says so once.
#[test]
fn a_code_silent_on_the_seismic_strength_leaves_it_open() {
    use bimopen_structure::{SeismicIssue, SeismicLimitState, UnverifiedReason, VerificationLimitState};
    let (mut model, results) = forces_model();
    for (limit_state, named) in
        [(VerificationLimitState::Damage, Some(SeismicLimitState::Damage)), (VerificationLimitState::Seismic, None), (VerificationLimitState::Ultimate, None)]
    {
        model.project.case_limit_states.insert(0, limit_state);
        let report = verify(&model, &results, &Settings { load_case: 0, ..Settings::default() }, &SampleCode).expect("report");
        let found: Vec<_> =
            report.not_verified.iter().filter(|check| matches!(check.reason, UnverifiedReason::Seismic(_))).map(|check| check.reason.clone()).collect();
        assert_eq!(found, named.map(|state| UnverifiedReason::Seismic(SeismicIssue::StrengthNotGiven(state))).into_iter().collect::<Vec<_>>());
    }
}

fn forces_model() -> (AnalysisModel, Results) {
    let mut model = AnalysisModel {
        materials: vec![Material::concrete("C30/37"), Material::concrete("C30/37"), Material::concrete("C30/37"), Material::concrete("C30/37")],
        sections: vec![Section::rectangular("30×40", 0.30, 0.40)],
        ..Default::default()
    };
    model.project.material_data.insert(0, MaterialData { kind: MaterialKind::Steel, ..material::data() });
    model.project.material_data.insert(1, MaterialData { kind: MaterialKind::Timber, ..material::data() });
    model.project.material_data.insert(2, MaterialData { kind: MaterialKind::Masonry, ..material::data() });
    model.member_verification.insert(0, MemberVerificationData { steel_shear_area: Some(0.06), ..Default::default() });
    model.member_verification.insert(
        3,
        MemberVerificationData {
            pile: Some(PileVerificationData { base_capacity: 200_000.0, shaft_capacity: 100_000.0, self_weight: 20_000.0 }),
            ..Default::default()
        },
    );
    for index in 0..4 {
        model.nodes.push(node(format!("A{index}"), 0.0, 0.0, 0.0, true));
        model.nodes.push(node(format!("B{index}"), 0.0, 0.0, 3.0, false));
    }
    model.members.push(member("Acciaio", 0, 1, 0, 0, MemberKind::Column));
    model.members.push(member("Legno", 2, 3, 1, 0, MemberKind::Beam));
    model.members.push(member("Muratura", 4, 5, 2, 0, MemberKind::Wall));
    model.members.push(member("Palo", 6, 7, 3, 0, MemberKind::Pile));
    model.load_cases = vec![LoadCase { name: "Nota".into(), self_weight_factor: 0.0 }];
    let members = (0..4)
        .map(|_| {
            let mut result = MemberResult::default();
            result.local_end_forces[0] = 100_000.0;
            result.local_end_forces[2] = -20_000.0;
            result.local_end_forces[4] = 10_000.0;
            result.local_end_forces[5] = 5_000.0;
            result
        })
        .collect::<Vec<_>>();
    let mut results = Results {
        case: 0,
        displacements: vec![[0.0; 6]; model.nodes.len()],
        reactions: vec![[0.0; 6]; model.nodes.len()],
        members,
        shells: Vec::new(),
        relative_residual: 0.0,
    };
    results.reactions[6][2] = 100_000.0;
    (model, results)
}

#[test]
fn verification_reads_all_materials_and_pile_data_from_the_model() {
    let (model, results) = forces_model();
    let report = verify(&model, &results, &Settings { load_case: 0, ..Settings::default() }, &Ntc2018).expect("all material reports");
    // Eleven stations; the solid steel section is in class 1 and is checked plastically (NTC 2018 §4.2.4.1.2).
    assert_eq!(report.entries.len(), 67);
    for (kind, count) in [
        (VerificationKind::SteelPlastic, 11),
        (VerificationKind::TimberCombined, 11),
        (VerificationKind::TimberShearTorsion, 11),
        (VerificationKind::MasonryResistance, 11),
        (VerificationKind::MasonryFlexural, 11),
        (VerificationKind::MasonryInPlane, 11),
        (VerificationKind::PileAxial, 1),
    ] {
        assert_eq!(report.entries.iter().filter(|entry| entry.kind == kind).count(), count, "missing {kind:?}");
    }
    let pile = report.entries.iter().find(|entry| entry.kind == VerificationKind::PileAxial).expect("pile report");
    assert!((pile.utilization - 100_000.0 / 280_000.0).abs() < 1.0e-12);
    assert!(pile.satisfied);
}

#[test]
fn a_steel_shear_area_not_given_comes_from_the_shape_or_leaves_the_check_undone() {
    let (mut model, mut results) = forces_model();
    model.member_verification.get_mut(&0).expect("steel data").steel_shear_area = None;
    results.members[0].local_end_forces = [0.0; 12];
    results.members[0].local_end_forces[2] = -1.0e6;
    results.members[0].local_end_forces[8] = 1.0e6;
    let settings = Settings { load_case: 0, ..Settings::default() };
    let report = verify(&model, &results, &settings, &Ntc2018).expect("steel report");
    // Shear alone at the start of a solid 30 × 40: V over A·fyk/(γM0·√3), NTC 2018 [4.2.17].
    let steel = model.project.material_data[&0];
    let plastic = report.entries.iter().find(|entry| entry.member == 0 && entry.kind == VerificationKind::SteelPlastic).expect("plastic");
    let capacity = 0.12 * steel.yield_strength / steel.gamma_m0 / 3.0_f64.sqrt();
    close(plastic.values[1].value, 1.0e6 / capacity, 1.0e-12);
    // An area that contradicts the inertias describes no shape.
    model.sections[0].area *= 1.2;
    let report = verify(&model, &results, &settings, &Ntc2018).expect("report with a check left undone");
    assert!(report.entries.iter().all(|entry| entry.member != 0));
    assert!(report.not_verified.iter().any(|check| check.member == Some(0) && check.reason == UnverifiedReason::UnknownShape));
}

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!((actual - expected).abs() <= tolerance, "actual={actual}, expected={expected}, tolerance={tolerance}");
}

#[test]
fn timber_stability_and_serviceability_use_analysis_values() {
    let (mut model, mut results) = forces_model();
    model.member_verification.insert(
        1,
        MemberVerificationData {
            timber_column_type: Some(bimopen_structure::TimberColumnType::Glulam),
            timber_effective_lengths: Some([3.0, 3.0]),
            timber_beam_effective_length: Some(3.0),
            timber_size_factor: true,
            timber_serviceability: Some(bimopen_structure::TimberServiceabilityInput {
                span: 3.0,
                camber: 0.0,
                limit_ratios: Some([300.0, 200.0, 250.0]),
                ..Default::default()
            }),
            ..Default::default()
        },
    );
    let ultimate = verify(&model, &results, &Settings { load_case: 0, ..Settings::default() }, &Ntc2018).expect("timber ultimate checks");
    let column = ultimate.entries.iter().find(|entry| entry.member == 1 && entry.kind == VerificationKind::TimberColumnStability).expect("column stability");
    let area: f64 = 0.12;
    let reduction = |inertia: f64| {
        let radius = (inertia / area).sqrt();
        let critical_stress = std::f64::consts::PI.powi(2) * 9.4e9 / (3.0 / radius).powi(2);
        let relative = (16.0e6 / critical_stress).sqrt();
        let k = 0.5 * (1.0 + 0.1 * (relative - 0.3) + relative.powi(2));
        1.0 / (k + (k.powi(2) - relative.powi(2)).sqrt())
    };
    let governing_reduction = reduction(0.0016).min(reduction(0.0009));
    let capacity = governing_reduction * 0.6 * 16.0e6 / 1.5 * area;
    close(column.values[0].value, capacity, 1.0e-6);
    close(column.utilization, 100_000.0 / capacity, 1.0e-12);
    assert!(ultimate.entries.iter().any(|entry| entry.kind == VerificationKind::TimberBeamStability));
    let combined = ultimate.entries.iter().find(|entry| entry.member == 1 && entry.kind == VerificationKind::TimberCombined).expect("size factored combined");
    let size_factor = (600.0 / 400.0_f64).powf(0.1).min(1.1);
    close(combined.values[2].value, size_factor, 1.0e-12);

    model.project.case_limit_states.insert(0, bimopen_structure::VerificationLimitState::ServiceQuasiPermanent);
    model.project.material_data.get_mut(&1).expect("timber").timber_shear_modulus = Some(0.69e9);
    // A cantilever 3 m long bent by one moment at its end, without shear: u = M·L²/(2EI) = 4 mm.
    let moment = 0.004 * 2.0 * model.materials[1].elastic_modulus * 0.0016 / 9.0;
    results.members[1].local_end_forces = [0.0; 12];
    results.members[1].local_end_forces[4] = moment;
    results.members[1].local_end_forces[10] = -moment;
    let service = verify(&model, &results, &Settings { load_case: 0, ..Settings::default() }, &Ntc2018).expect("timber service checks");
    let deformation = service.entries.iter().find(|entry| entry.kind == VerificationKind::TimberServiceability).expect("timber serviceability");
    assert!(!deformation.formula.contains("L/250"));
    // Without limits given they are those of the module: the law has none for the net deflection, and the report says whose L/250 is.
    model.member_verification.get_mut(&1).expect("design").timber_serviceability.as_mut().expect("data").limit_ratios = None;
    let own = verify(&model, &results, &Settings { load_case: 0, ..Settings::default() }, &Ntc2018).expect("timber service checks");
    let own = own.entries.iter().find(|entry| entry.kind == VerificationKind::TimberServiceability).expect("timber serviceability");
    assert!(own.formula.contains("L/250") && own.formula.contains("scelta della libreria"), "{}", own.formula);
    assert_eq!(own.utilization, deformation.utilization);
    // The load cases carry no permanent/variable tag: the whole deflection u = 4 mm is checked as
    // instantaneous and as fully quasi-permanent for creep, u_fin = 4·(1 + 0.6) = 6.4 mm (class 1,
    // kdef = 0.6). The span of a cantilever is twice its length, 6 m, whatever the data say (§4.4.7).
    close(deformation.values[0].value, 0.004, 1.0e-12);
    let expected_final = 0.004 * 1.6;
    close(deformation.values[1].value, expected_final, 1.0e-12);
    close(deformation.utilization, (0.004_f64 / (6.0 / 300.0)).max(expected_final / (6.0 / 200.0)).max(expected_final / (6.0 / 250.0)), 1.0e-12);
    assert!(!service.entries.iter().any(|entry| entry.kind == VerificationKind::TimberCombined));
}

#[test]
fn timber_shear_uses_the_cracked_width_and_rectangular_torsion() {
    let (mut model, mut results) = forces_model();
    let data = model.project.material_data.get_mut(&1).expect("timber data");
    data.timber_shear_strength = 4.0e6;
    data.timber_safety_factor = 1.5;
    model.project.timber_service_class = bimopen_structure::TimberServiceClass::Class1;
    model.project.timber_load_duration = bimopen_structure::LoadDuration::Permanent;
    results.members[1].local_end_forces[3] = 2_000.0;
    let report = verify(&model, &results, &Settings { load_case: 0, ..Settings::default() }, &Ntc2018).expect("timber shear and torsion");
    let entry = report
        .entries
        .iter()
        .find(|entry| entry.member == 1 && entry.station == 0.0 && entry.kind == VerificationKind::TimberShearTorsion)
        .expect("timber shear-torsion entry");
    // Section b=0.30 m, h=0.40 m, A=0.12 m²; fv,k=4 MPa, kmod=0.6, γM=1.5 → fv,d=1.6 MPa.
    // Shear, Circolare §C4.4.8.1.9: no timber type declared → solid, kcr=2.0/4=0.5;
    // τ=1.5·20000/(0.5·0.12)=0.5 MPa → 0.5/1.6=0.3125 (without kcr: 0.15625).
    close(entry.values[0].value, 0.3125, 1.0e-12);
    // Torsion, rectangle a=0.40, b=0.30: τtor=T·(3a + 1.8b)/(a²b²)=2000·1.74/0.0144=241666.67 Pa;
    // ksh=min(1 + 0.15·0.4/0.3; 2)=1.2 → 0.24166667/(1.2·1.6)=0.12586806
    // (the old T·max(b,h)/(2(Iy+Iz)) gave 160000 Pa).
    close(entry.values[1].value, 2_000.0 * 1.74 / 0.0144 / (1.2 * 1.6e6), 1.0e-12);
    // NTC [4.4.10]: τtor/(ksh·fv,d) + (τ/fv,d)² = 0.12586806 + 0.3125² = 0.22352431.
    close(entry.values[2].value, 2_000.0 * 1.74 / 0.0144 / (1.2 * 1.6e6) + 0.3125_f64.powi(2), 1.0e-12);

    // Declared glulam: kcr=2.5/4=0.625 → τ=1.5·20000/(0.625·0.12)=0.4 MPa → 0.25.
    model.member_verification.insert(1, MemberVerificationData { timber_column_type: Some(bimopen_structure::TimberColumnType::Glulam), ..Default::default() });
    let report = verify(&model, &results, &Settings { load_case: 0, ..Settings::default() }, &Ntc2018).expect("glulam shear");
    let entry = report
        .entries
        .iter()
        .find(|entry| entry.member == 1 && entry.station == 0.0 && entry.kind == VerificationKind::TimberShearTorsion)
        .expect("glulam shear-torsion entry");
    close(entry.values[0].value, 0.25, 1.0e-12);
}

fn steel_braced_frame() -> AnalysisModel {
    let mut model = AnalysisModel {
        name: "Capannone controventato".into(),
        materials: vec![Material::steel("S235")],
        sections: vec![Section::rectangular("Profilo 20×30", 0.20, 0.30)],
        nodes: vec![node("N0", 0.0, 0.0, 0.0, true), node("N1", 6.0, 0.0, 0.0, true), node("N2", 0.0, 0.0, 4.0, false), node("N3", 6.0, 0.0, 4.0, false)],
        members: vec![
            member("Colonna 0", 0, 2, 0, 0, MemberKind::Column),
            member("Colonna 1", 1, 3, 0, 0, MemberKind::Column),
            member("Trave", 2, 3, 0, 0, MemberKind::Beam),
            member("Controvento 0", 0, 3, 0, 0, MemberKind::Beam),
            member("Controvento 1", 1, 2, 0, 0, MemberKind::Beam),
        ],
        ..Default::default()
    };
    model.project.material_data.insert(0, MaterialData { kind: MaterialKind::Steel, ..material::data() });
    for index in 0..model.members.len() {
        model.member_verification.insert(
            index,
            MemberVerificationData {
                steel_shear_area: Some(0.02),
                steel_plastic_modulus_y: Some(0.001),
                steel_plastic_modulus_z: Some(0.0008),
                steel_curve: Some(bimopen_structure::SteelBucklingCurve::B),
                steel_effective_length: Some(4.0),
                ..Default::default()
            },
        );
    }
    model.member_verification.get_mut(&2).expect("beam design data").steel_link = Some(bimopen_structure::SteelLinkRotationInput {
        length: 1.0,
        plastic_moment_capacity: 100_000.0,
        plastic_shear_capacity: 50_000.0,
        end_moment_ratio: 0.0,
        rotation_demand: 0.0,
    });
    model.member_verification.get_mut(&2).expect("beam design data").steel_overstrength = Some(vec![1.0, 1.1]);
    model.load_cases = vec![LoadCase { name: "SLU".into(), self_weight_factor: 0.0 }];
    model.node_loads.push(bimopen_structure::NodeLoad { case: 0, node: 2, force: V3::new(20_000.0, 0.0, -100_000.0), moment: V3::ZERO });
    model
}

#[test]
fn steel_braced_frame_solves_and_checks_hand_calculated_stress() {
    let model = steel_braced_frame();
    let settings = Settings { load_case: 0, ..Settings::default() };
    let results = solve(&model, &settings).expect("braced frame solves");
    close(results.reactions[0][0] + results.reactions[1][0], -20_000.0, 1.0e-6);
    close(results.reactions[0][2] + results.reactions[1][2], 100_000.0, 1.0e-6);
    let report = verify(&model, &results, &settings, &Ntc2018).expect("steel verification");
    assert!(report.entries.iter().any(|entry| entry.kind == VerificationKind::SteelPlastic));
    assert!(report.entries.iter().any(|entry| entry.kind == VerificationKind::SteelStability));
    let forces = bimopen_structure::member_forces_at(&model, &results, 0, 0.0).expect("column forces");
    let section = &model.sections[0];
    let normal = forces.axial.abs() / section.area + forces.moment_y.abs() * 0.30 / (2.0 * section.iy) + forces.moment_z.abs() * 0.20 / (2.0 * section.iz);
    let shear = (forces.shear_y.powi(2) + forces.shear_z.powi(2)).sqrt() / 0.02;
    let expected = (normal.powi(2) + 3.0 * shear.powi(2)).sqrt();
    let entry =
        report.entries.iter().find(|entry| entry.member == 0 && entry.station == 0.0 && entry.kind == VerificationKind::SteelPlastic).expect("steel report");
    close(entry.values[2].value, expected, 1.0e-6);
    let link = report.entries.iter().find(|entry| entry.member == 2 && entry.kind == VerificationKind::SteelLinkRotation).expect("link rotation");
    // Link along +x from N2 to N3, e=6 m. Chord rotation x̂ × Δu / e = (0, −Δuz/e, Δuy/e) minus the mean
    // nodal rotation of N2 and N3, without the torsional x component (rad, NTC [7.5.26a]).
    let (start, end) = (results.displacements[2], results.displacements[3]);
    let about_y = -(end[2] - start[2]) / 6.0 - 0.5 * (start[4] + end[4]);
    let about_z = (end[1] - start[1]) / 6.0 - 0.5 * (start[5] + end[5]);
    close(link.values[0].value, (about_y.powi(2) + about_z.powi(2)).sqrt(), 1.0e-12);
    assert_eq!(report.entries.iter().filter(|entry| entry.kind == VerificationKind::SteelLinkRotation).count(), 1);
    assert_eq!(report.entries.iter().filter(|entry| entry.kind == VerificationKind::SteelLinkHomogeneity).count(), 1);
}

#[test]
fn steel_link_rotation_is_the_rigid_rotation_in_radians() {
    let model = steel_braced_frame();
    let settings = Settings { load_case: 0, ..Settings::default() };
    let mut results = solve(&model, &settings).expect("braced frame solves");
    let link_rotation = |results: &Results| {
        verify(&model, results, &settings, &Ntc2018)
            .expect("link verification")
            .entries
            .iter()
            .find(|entry| entry.member == 2 && entry.kind == VerificationKind::SteelLinkRotation)
            .map(|entry| entry.values[0].value)
            .expect("link rotation")
    };
    // Rigid rotation of the whole frame by θy=0.001 rad about the origin: u = θ × r gives
    // N2 (0,0,4): ux=0.004; N3 (6,0,4): ux=0.004, uz=−0.006; every node rotates by θy. No link rotation.
    results.displacements = vec![[0.0; 6]; model.nodes.len()];
    for (index, node) in model.nodes.iter().enumerate() {
        results.displacements[index] = [0.001 * node.position.z, 0.0, -0.001 * node.position.x, 0.0, 0.001, 0.0];
    }
    close(link_rotation(&results), 0.0, 1.0e-15);
    // Extra 3 mm drop of N3 with unchanged nodal rotations: the link turns by 0.003/6 = 0.0005 rad
    // relative to the adjacent members. The old |Δθ|/L measure gave 0 rad/m here.
    results.displacements[3][2] -= 0.003;
    close(link_rotation(&results), 0.0005, 1.0e-15);
}

/// NTC 2018 [7.3.8], [7.3.9]: dE = μd·dEe with q ≤ μd ≤ 5q − 4; T1 and TC are not in the model.
#[test]
fn a_seismic_combination_multiplies_the_link_rotation_by_the_ductility() {
    use bimopen_structure::{UnverifiedReason, VerificationLimitState};
    let mut model = steel_braced_frame();
    let mut results = solve(&model, &Settings { load_case: 0, ..Settings::default() }).expect("braced frame solves");
    let combination = LoadCombination { name: "E".into(), terms: vec![CombinationTerm { case: 0, factor: 1.0 }] };
    model.combinations = vec![combination.clone()];
    // N3 goes down by 6·γ m on a link of 6 m: elastic rotation γ. Long link, limit 0.02 rad.
    let mut check = |model: &AnalysisModel, elastic: f64| {
        results.displacements = vec![[0.0; 6]; model.nodes.len()];
        results.displacements[3][2] = -6.0 * elastic;
        let report = verify_combination(model, &combination, 0, &[(0, results.clone())], &Ntc2018).expect("report");
        let entry = report.entries.iter().find(|entry| entry.kind == VerificationKind::SteelLinkRotation).map(|entry| (entry.values[0].value, entry.satisfied));
        let missing = report
            .not_verified
            .iter()
            .any(|check| check.member == Some(2) && check.kind == VerificationKind::SteelLinkRotation && check.reason == UnverifiedReason::MissingData);
        assert_ne!(entry.is_some(), missing, "either checked or not verified");
        entry
    };
    let expect = |found: Option<(f64, bool)>, value: f64, satisfied: bool| {
        let (rotation, passed) = found.expect("checked");
        close(rotation, value, 1.0e-12);
        assert_eq!(passed, satisfied);
    };
    expect(check(&model, 0.003), 0.003, true);
    model.project.combination_limit_states.insert(0, VerificationLimitState::Seismic);
    assert_eq!(check(&model, 0.003), None, "no q");
    // q = 4: 4 ≤ μd ≤ 16.
    (model.project.qx, model.project.qy) = (4.0, 4.0);
    expect(check(&model, 0.001), 0.016, true);
    expect(check(&model, 0.006), 0.096, false);
    assert_eq!(check(&model, 0.003), None, "0.012 passes and 0.048 does not");
    // Strength at the SLD in class IV, q ≤ 1.5 (table 7.3.I): 1 ≤ μd ≤ 3.5.
    model.project.usage = bimopen_structure::UsageClass::IV;
    model.project.combination_limit_states.insert(0, VerificationLimitState::Damage);
    expect(check(&model, 0.005), 0.0175, true);
    assert_eq!(check(&model, 0.006), None, "0.006 passes and 0.021 does not");
    model.project.combination_limit_states.insert(0, VerificationLimitState::Seismic);
    model.project.non_dissipative = true;
    expect(check(&model, 0.003), 0.003, true);
}

/// q = 6·0.5 = 3 by a code of its own, 3 ≤ μd ≤ 11; a code silent on the irregular buildings leaves the link not verified.
#[test]
fn the_link_of_an_irregular_building_reads_the_q_of_the_code() {
    let mut model = steel_braced_frame();
    let mut results = solve(&model, &Settings { load_case: 0, ..Settings::default() }).expect("braced frame solves");
    results.displacements = vec![[0.0; 6]; model.nodes.len()];
    results.displacements[3][2] = -6.0 * 0.001;
    let combination = LoadCombination { name: "E".into(), terms: vec![CombinationTerm { case: 0, factor: 1.0 }] };
    model.combinations = vec![combination.clone()];
    model.project.combination_limit_states.insert(0, bimopen_structure::VerificationLimitState::Seismic);
    model.project.q_from_code = true;
    model.project.regular_elevation = false;
    (model.project.behaviour[0].q0, model.project.behaviour[1].q0) = (6.0, 6.0);
    let link = VerificationKind::SteelLinkRotation;
    let report = |code: &code::Irregular| verify_combination(&model, &combination, 0, &[(0, results.clone())], code).expect("report");
    let checked = report(&code::Irregular(Some(0.5)));
    close(checked.entries.iter().find(|entry| entry.kind == link).expect("link").values[0].value, 0.011, 1.0e-12);
    let silent = report(&code::Irregular(None));
    assert!(silent.entries.iter().all(|entry| entry.kind != link));
    let reasons: Vec<_> = silent.not_verified.iter().filter(|check| check.kind == link).map(|check| &check.reason).collect();
    assert!(matches!(reasons[..], [UnverifiedReason::Refused { message }] if message.contains("irregular buildings")), "{reasons:?}");
}

/// The report of the whole model keeps the checks that could not be run.
#[test]
fn the_report_of_every_case_keeps_what_is_not_verified() {
    let mut model = steel_braced_frame();
    for member in 0..model.members.len() {
        model.member_verification.entry(member).or_default().laterally_restrained = true;
    }
    let results = solve(&model, &Settings { load_case: 0, ..Settings::default() }).expect("braced frame solves");
    model.combinations = vec![LoadCombination { name: "E".into(), terms: vec![CombinationTerm { case: 0, factor: 1.0 }] }];
    model.project.combination_limit_states.insert(0, bimopen_structure::VerificationLimitState::Seismic);
    let report = bimopen_structure::verify_all(&model, &[(0, results)], &Ntc2018).expect("report");
    let missing: Vec<_> = report.not_verified.iter().map(|check| (check.case, check.kind)).collect();
    // The combination does not say which case is the earthquake, and the link has neither a known shape nor stiffeners.
    let kinds = [
        VerificationKind::SteelLinkRotation,
        VerificationKind::SteelLinkResistance,
        VerificationKind::SteelLinkBuckling,
        VerificationKind::SteelLinkStiffeners,
        VerificationKind::SteelLinkHomogeneity,
        VerificationKind::SteelLinkFrame,
        VerificationKind::SteelLinkJoint,
    ];
    assert_eq!(missing, kinds.map(|kind| (VerificationCase::Combination(0), kind)));
}

#[test]
fn a_combination_of_two_alternative_cases_is_not_checked() {
    let mut model = steel_braced_frame();
    model.load_cases.push(LoadCase { name: "Neve 2".into(), self_weight_factor: 0.0 });
    let results = solve(&model, &Settings { load_case: 0, ..Settings::default() }).expect("braced frame solves");
    let solved = [(0, results.clone()), (1, Results { case: 1, ..results })];
    let terms = [0, 1].map(|case| CombinationTerm { case, factor: 1.0 }).to_vec();
    let both = LoadCombination { name: "Neve + Neve 2".into(), terms };
    assert!(verify_combination(&model, &both, 0, &solved, &Ntc2018).is_ok());
    let refused = Err(bimopen_structure::AnalysisError::ExclusiveCases { first: 0, second: 1 });
    model.exclusive_cases = [0, 1].map(|case| (case, "neve".to_string())).into();
    assert_eq!(verify_combination(&model, &both, 0, &solved, &Ntc2018), refused);
    // Without members nothing reads their forces, and the sum is refused all the same.
    model.members.clear();
    assert_eq!(verify_combination(&model, &both, 0, &solved, &Ntc2018), refused);
}

/// Two columns of 3 m with a beam at the middle node, `held` at its far end, pushed at the two nodes under 200 kN.
fn steel_joint(held: bool, pushes: [f64; 2]) -> AnalysisModel {
    let mut model = AnalysisModel {
        materials: vec![Material::steel("S235")],
        sections: vec![Section::rectangular("Profilo 20×30", 0.20, 0.30)],
        nodes: vec![node("N0", 0.0, 0.0, 0.0, true), node("N1", 0.0, 0.0, 3.0, false), node("N2", 0.0, 0.0, 6.0, false), node("N3", 5.0, 0.0, 3.0, held)],
        members: vec![
            member("Colonna 0", 0, 1, 0, 0, MemberKind::Column),
            member("Colonna 1", 1, 2, 0, 0, MemberKind::Column),
            member("Trave", 1, 3, 0, 0, MemberKind::Beam),
        ],
        ..Default::default()
    };
    // The far end slides, so that the pushes reach the columns.
    model.nodes[3].support.ux = false;
    model.project.material_data.insert(0, MaterialData { kind: MaterialKind::Steel, ..material::data() });
    for (index, modulus) in [(0, 0.002), (1, 0.003), (2, 0.001)] {
        model.member_verification.insert(
            index,
            MemberVerificationData {
                steel_shear_area: Some(0.02),
                steel_plastic_modulus_y: Some(0.001),
                steel_plastic_modulus_z: Some(modulus),
                steel_hierarchy: index < 2,
                ..Default::default()
            },
        );
    }
    model.load_cases = vec![LoadCase { name: "Sisma".into(), self_weight_factor: 0.0 }];
    for (node, force) in [(1, V3::new(pushes[0], 0.0, 0.0)), (2, V3::new(pushes[1], 0.0, -200_000.0))] {
        model.node_loads.push(bimopen_structure::NodeLoad { case: 0, node, force, moment: V3::ZERO });
    }
    model
}

/// The entries of the hierarchy, with the axial forces and the moments of the two columns at the middle node.
fn steel_hierarchy(model: &AnalysisModel, code: &dyn NormPlugin) -> (Vec<bimopen_structure::VerificationEntry>, [f64; 2], [f64; 2]) {
    let settings = Settings { load_case: 0, ..Settings::default() };
    let results = solve(model, &settings).expect("column line solves");
    let report = verify(model, &results, &settings, code).expect("hierarchy verification");
    let ends = [(0, 3.0), (1, 0.0)].map(|(member, station)| match model.members.get(member).filter(|member| member.kind == MemberKind::Column) {
        Some(_) => bimopen_structure::member_forces_at(model, &results, member, station).expect("column forces"),
        None => Default::default(),
    });
    let entries = report.entries.into_iter().filter(|entry| entry.kind == VerificationKind::SteelHierarchy).collect();
    (entries, ends.map(|forces| forces.axial), ends.map(|forces| forces.moment_z))
}

/// fyd = 235/1.05 = 223.81 MPa, Npl,Rd = 0.06·fyd = 13.43 MN: Mc,pl,Rd = Wpl·fyd by the share the code leaves to n = NEd/Npl,Rd, and
/// Mb,pl,Rd = 0.001·fyd by its γRd, with 10 kN·m more by the sample code. The frame bends the columns about their weak axis.
#[test]
fn steel_hierarchy_compares_plastic_capacities_of_columns_and_beams() {
    let fyd = 235.0e6 / 1.05;
    let (own, other): (fn(f64) -> f64, fn(f64) -> f64) = (|n| 1.0 - n, |n| 1.0 - n.powi(3));
    let codes: [(&dyn NormPlugin, f64, fn(f64) -> f64); 2] = [(&Ntc2018, 1.3 * 0.001 * fyd, own), (&SampleCode, 1.6 * 0.001 * fyd + 10.0e3, other)];
    for (code, required, left) in codes {
        let (entries, axial, moments) = steel_hierarchy(&steel_joint(true, [100_000.0, 10_000.0]), code);
        assert!(moments[0] * moments[1] < 0.0, "of one sense on the node: {moments:?}");
        assert_eq!(entries.iter().map(|entry| (entry.member, entry.station)).collect::<Vec<_>>(), [(0, 3.0), (1, 0.0)]);
        let columns = 0.002 * fyd * left(axial[0].abs() / (0.06 * fyd)) + 0.003 * fyd * left(axial[1].abs() / (0.06 * fyd));
        for entry in entries {
            close(entry.values[0].value, columns, 1.0e-9);
            close(entry.values[1].value, required, 1.0e-9);
            close(entry.utilization, required / columns, 1.0e-9);
            assert!(entry.satisfied);
        }
    }
}

/// NTC 2018 §7.5.4.2: with moments of opposite senses in the two columns the greater capacity stays alone, the smaller joins the beams.
#[test]
fn a_steel_column_moment_of_the_other_sense_goes_with_the_beams() {
    let fyd = 235.0e6 / 1.05;
    // The beam is free at its far end: the push bends the two columns on one side.
    let (entries, axial, moments) = steel_hierarchy(&steel_joint(false, [0.0, 10_000.0]), &Ntc2018);
    assert!(moments[0] * moments[1] > 0.0, "{moments:?}");
    let [below, above] = [(0.002, axial[0]), (0.003, axial[1])].map(|(modulus, axial)| modulus * (fyd - axial.abs() / 0.06));
    assert_eq!(entries.len(), 2);
    for entry in entries {
        close(entry.values[0].value, above, 1.0e-9);
        close(entry.values[1].value, 1.3 * (0.001 * fyd + below), 1.0e-9);
    }
}

/// NTC 2018 §7.5.4 does not ask for the hinges in the beams at the top of the frames, nor in the buildings of one storey. The sample code
/// leaves the top out only where there is a storey below.
#[test]
fn the_last_storey_is_compared_where_the_code_wants_it() {
    let fyd = 235.0e6 / 1.05;
    let notes = |model: &AnalysisModel, code: &dyn NormPlugin| {
        let settings = Settings::default();
        let report = verify(model, &solve(model, &settings).expect("solved"), &settings, code).expect("report");
        report.notes.into_iter().filter(|note| note.not_asked.is_empty()).collect::<Vec<_>>()
    };
    let mut single = steel_joint(true, [0.0; 2]);
    single.members.remove(1);
    single.nodes.remove(2);
    single.members[1].end = 2;
    let mut beam = single.member_verification.remove(&2).expect("beam");
    single.member_verification.insert(1, beam.clone());
    single.node_loads[1].node = 1;
    assert!(steel_hierarchy(&single, &Ntc2018).0.is_empty() && notes(&single, &Ntc2018).is_empty());
    let (entries, axial, _) = steel_hierarchy(&single, &SampleCode);
    let [entry] = &entries[..] else { panic!("{entries:?}") };
    assert_eq!((entry.member, entry.station), (0, 3.0));
    close(entry.values[0].value, 0.002 * fyd * (1.0 - (axial[0].abs() / (0.06 * fyd)).powi(3)), 1.0e-9);
    close(entry.values[1].value, 1.6 * 0.001 * fyd + 10.0e3, 1.0e-9);
    assert!(entry.satisfied && notes(&single, &SampleCode).is_empty());
    // A beam three times as strong: the report says who asks for that node.
    beam.steel_plastic_modulus_y = Some(0.003);
    single.member_verification.insert(1, beam.clone());
    assert!(!steel_hierarchy(&single, &SampleCode).0[0].satisfied);
    let [note] = &notes(&single, &SampleCode)[..] else { panic!("no note") };
    assert!(note.member == Some(0) && note.kind == VerificationKind::SteelHierarchy && note.message.contains("Sample 8"), "{}", note.message);
    // Hinged to the column, it gives the node no moment.
    single.members[1].releases[0] = [false, true, false];
    assert!(steel_hierarchy(&single, &SampleCode).0.is_empty());
    // Two storeys: a beam at the top of the second.
    let mut double = steel_joint(true, [0.0; 2]);
    double.members[2].start = 2;
    double.nodes[3].position.z = 6.0;
    for code in [&Ntc2018 as &dyn NormPlugin, &SampleCode] {
        assert!(steel_hierarchy(&double, code).0.is_empty());
    }
}

fn masonry_wall_model() -> AnalysisModel {
    let mut model = AnalysisModel {
        name: "Parete in muratura".into(),
        materials: vec![Material { name: "Muratura".into(), elastic_modulus: 2.0e9, poisson: 0.2, density: 1800.0, ..Material::default() }],
        sections: vec![Section::rectangular("Parete 25×200", 0.25, 2.0)],
        nodes: vec![node("Base", 0.0, 0.0, 0.0, true), node("Testa", 0.0, 0.0, 3.0, false)],
        members: vec![member("Parete", 0, 1, 0, 0, MemberKind::Wall)],
        ..Default::default()
    };
    model.project.material_data.insert(0, MaterialData { kind: MaterialKind::Masonry, ..material::data() });
    model.member_verification.insert(
        0,
        MemberVerificationData {
            masonry_concentrated: Some(bimopen_structure::MasonryConcentratedLoad { force: 0.0, width: 0.20, depth: 0.10, edge_distance: 1.0 }),
            masonry_coupling: true,
            ..Default::default()
        },
    );
    model.load_cases = vec![LoadCase { name: "SLU".into(), self_weight_factor: 0.0 }];
    model.node_loads.push(bimopen_structure::NodeLoad { case: 0, node: 1, force: V3::new(1_000.0, 0.0, -120_000.0), moment: V3::ZERO });
    model
}

#[test]
fn masonry_wall_solves_and_matches_hand_eccentricities() {
    let model = masonry_wall_model();
    let settings = Settings { load_case: 0, ..Settings::default() };
    let results = solve(&model, &settings).expect("masonry wall solves");
    close(results.reactions[0][0], -1_000.0, 1.0e-6);
    close(results.reactions[0][2], 120_000.0, 1.0e-6);
    let report = verify(&model, &results, &settings, &Ntc2018).expect("masonry verification");
    let flexural = report.entries.iter().find(|entry| entry.station == 0.0 && entry.kind == VerificationKind::MasonryFlexural).expect("flexural report");
    close(flexural.values[0].value, 3.0 / 200.0, 1.0e-12);
    // NTC 2018 eq. 4.5.10: e2 = e1/2 + |ev| = (3.0/200)/2 + |3 000 N·m / 120 000 N| = 0.0075 + 0.025 = 0.0325 m.
    close(flexural.values[1].value, 3.0 / 400.0 + 3_000.0 / 120_000.0, 1.0e-9);
    let in_plane = report.entries.iter().find(|entry| entry.station == 0.0 && entry.kind == VerificationKind::MasonryInPlane).expect("in-plane report");
    let design_strength = 5.0e6 / 2.2;
    let compressed_length = 120_000.0 / (0.85 * design_strength * 0.25);
    let moment_capacity = 120_000.0 * (2.0 - compressed_length) / 2.0;
    close(in_plane.values[0].value, compressed_length, 1.0e-12);
    close(in_plane.values[2].value, moment_capacity, 1.0e-6);
    // The force along X bends the wall across its 0.25 m: nothing in its plane but the axial force.
    close(in_plane.utilization, 120_000.0 / (design_strength * 0.5), 1.0e-12);
    assert!(report.entries.iter().any(|entry| entry.kind == VerificationKind::MasonryConcentrated));
    assert!(report.entries.iter().any(|entry| entry.kind == VerificationKind::MasonryCoupling));
}

#[test]
fn the_report_reads_the_strength_of_the_blocks() {
    // At the head no moment: σn = 120/0.5 = 240 kPa, fvk = 300 + 0.4·240 = 396 kPa, V = 396·0.5/2.2 = 90 kN.
    // Without fb the limit is 0.065·5000 = 325 kPa; with fb = 4 MPa it is 260 kPa.
    for push in [V3::new(90.0e3, 0.0, -120.0e3), V3::new(0.0, 90.0e3, -120.0e3)] {
        for (block, strength) in [(None, 325.0e3), (Some(20.0e6), 396.0e3), (Some(4.0e6), 260.0e3)] {
            let mut model = masonry_wall_model();
            model.node_loads[0].force = push;
            model.project.material_data.get_mut(&0).expect("masonry").masonry_block_strength = block;
            let settings = Settings { load_case: 0, ..Settings::default() };
            let report = verify(&model, &solve(&model, &settings).expect("wall"), &settings, &Ntc2018).expect("report");
            let head = report.entries.iter().find(|entry| entry.station == 3.0 && entry.kind == VerificationKind::MasonryResistance).expect("head");
            close(head.utilization, 90.0e3 / (strength * 0.5 / 2.2), 1.0e-9);
        }
    }
}

fn geotechnical_model() -> (AnalysisModel, Results) {
    let mut model = AnalysisModel {
        materials: vec![Material::default()],
        sections: vec![Section::rectangular("Fondazione", 2.0, 0.6)],
        nodes: vec![
            node("F0", 0.0, 0.0, 0.0, true),
            node("F1", 4.0, 0.0, 0.0, true),
            node("T0", 0.0, 0.0, 0.6, false),
            node("T1", 4.0, 0.0, 0.6, false),
            node("P0", 8.0, 0.0, 0.0, true),
            node("P1", 8.0, 0.0, 5.0, false),
        ],
        members: vec![
            member("Plinto 0", 0, 2, 0, 0, MemberKind::Foundation),
            member("Plinto 1", 1, 3, 0, 0, MemberKind::Foundation),
            member("Palo", 4, 5, 0, 0, MemberKind::Pile),
        ],
        ..Default::default()
    };
    let soil = bimopen_structure::FoundationSoilVerificationData {
        depth: 1.0,
        surcharge: 0.0,
        shape_factors: [1.0; 3],
        settlement_limit: 0.025,
        time: 31_557_600.0,
        instantaneous_settlement: 0.001,
        differential_limit: 0.001,
        base_friction_angle: 0.0,
    };
    for index in 0..2 {
        model.member_verification.insert(
            index,
            MemberVerificationData {
                foundation: Some(FoundationVerificationData { width: 2.0, length: 2.0, capacity_pressure: 500_000.0 }),
                foundation_soil: Some(soil),
                ..Default::default()
            },
        );
    }
    model.member_verification.insert(
        2,
        MemberVerificationData {
            pile_geotechnical: Some(bimopen_structure::PileGeotechnicalVerificationData {
                diameter: 0.5,
                perimeter: std::f64::consts::PI * 0.5,
                adhesion_factor: 0.5,
                horizontal_coefficient: 1.0,
                self_weight: 20_000.0,
                installation: bimopen_structure::PileInstallation::Bored,
                investigated_verticals: 1,
                ..Default::default()
            }),
            ..Default::default()
        },
    );
    model.project.stratigraphies = vec![bimopen_structure::Stratigraphy {
        layers: vec![bimopen_structure::SoilLayer {
            thickness: 2.0,
            unit_weight: 18_000.0,
            effective_unit_weight: 18_000.0,
            friction_angle: std::f64::consts::FRAC_PI_6,
            drained_cohesion: 10_000.0,
            oedometric_modulus: 20.0e6,
            ..Default::default()
        }],
        ..Default::default()
    }];
    model.load_cases = vec![LoadCase { name: "Geotecnica".into(), self_weight_factor: 0.0 }];
    let mut results = Results {
        case: 0,
        displacements: vec![[0.0; 6]; 6],
        reactions: vec![[0.0; 6]; 6],
        members: vec![MemberResult::default(); 3],
        shells: Vec::new(),
        relative_residual: 0.0,
    };
    for node in [0, 1] {
        results.reactions[node][2] = if node == 0 { 100_000.0 } else { 120_000.0 };
        results.reactions[node][4] = 10_000.0;
    }
    results.reactions[4][2] = 100_000.0;
    (model, results)
}

#[test]
fn foundation_and_pile_reports_match_hand_geotechnical_values() {
    let (mut model, results) = geotechnical_model();
    let report = verify(&model, &results, &Settings { load_case: 0, ..Settings::default() }, &Ntc2018).expect("geotechnical verification");
    let pressure = report.entries.iter().find(|entry| entry.member == 0 && entry.kind == VerificationKind::FoundationPressure).expect("contact pressure");
    close(pressure.values[0].value, 25_000.0, 1.0e-9);
    close(pressure.values[1].value, 32_500.0, 1.0e-9);
    let effective = report.entries.iter().find(|entry| entry.member == 0 && entry.kind == VerificationKind::FoundationEffective).expect("effective area");
    close(effective.values[2].value, 3.6, 1.0e-12);
    let trinomial = report.entries.iter().find(|entry| entry.kind == VerificationKind::FoundationTrinomial).expect("trinomial");
    let phi = std::f64::consts::FRAC_PI_6;
    let nq = (std::f64::consts::PI * phi.tan()).exp() * (std::f64::consts::FRAC_PI_4 + phi / 2.0).tan().powi(2);
    let nc = (nq - 1.0) / phi.tan();
    let ngamma = 2.0 * (nq - 1.0) * phi.tan();
    // q_lim = c' Nc + gamma D Nq + 0.5 B' gamma Ngamma, B' = 2 - 2 * 0.1 = 1.8 m, H = 0 (i = 1)
    // = 10 kPa * 30.1396 + 18 kPa * 18.4011 + 0.5 * 1.8 * 18 kPa * 20.0931 = 301.40 + 331.22 + 325.51 = 958.13 kPa
    // demand N / A' = 100 kN / 3.6 m² = 27.778 kPa; Rd = q_lim / 2.3 (NTC Tab. 6.4.I) = 416.58 kPa
    let capacity = 10_000.0 * nc + 18_000.0 * nq + 0.5 * 1.8 * 18_000.0 * ngamma;
    close(trinomial.values[3].value, capacity, 1.0e-6);
    close(trinomial.values[4].value, capacity / 2.3, 1.0e-6);
    close(trinomial.utilization, 100_000.0 / 3.6 / (capacity / 2.3), 1.0e-12);
    let pile = report.entries.iter().find(|entry| entry.kind == VerificationKind::PileAxial).expect("pile axial");
    let base_area = std::f64::consts::PI * 0.5_f64.powi(2) / 4.0;
    // Pile L = 5 m (P0-P1), single 2 m layer extended below the profile: sigma'_v,tip = 5 * 18 = 90 kPa.
    // Rb,cal = (90 kPa Nq + 1.3 * 10 kPa * 9 + 0.3 * 0.5 * 18 kPa * Ngamma) * pi 0.5² / 4
    //        = (1656.10 + 117.0 + 54.25) kPa * 0.19635 m² = 358.88 kN
    // Rs,cal = pi 0.5 * 5 * (0.5 * 10 kPa + 1.0 * 45 kPa * tan30°) = 7.854 * 30.981 kPa = 243.32 kN
    // NTC Tab. 6.4.IV (1 vertical) xi_3 = 1.70; Tab. 6.4.II bored: gamma_b = 1.35, gamma_s = 1.15
    // Rd = 358.88 / (1.70 * 1.35) + 243.32 / (1.70 * 1.15) - 20 = 156.38 + 124.46 - 20 = 260.84 kN
    let base = (90_000.0 * nq + 1.3 * 10_000.0 * 9.0 + 0.3 * 0.5 * 18_000.0 * ngamma) * base_area;
    let shaft = std::f64::consts::PI * 0.5 * 5.0 * (0.5 * 10_000.0 + 45_000.0 * phi.tan());
    let design = base / (1.70 * 1.35) + shaft / (1.70 * 1.15) - 20_000.0;
    close(pile.values[1].value, design, 1.0e-6);
    close(pile.utilization, 100_000.0 / design, 1.0e-12);

    model.project.case_limit_states.insert(0, bimopen_structure::VerificationLimitState::ServiceRare);
    let service = verify(&model, &results, &Settings { load_case: 0, ..Settings::default() }, &Ntc2018).expect("service geotechnical verification");
    assert!(!service.entries.iter().any(|entry| entry.kind == VerificationKind::PileAxial || entry.kind == VerificationKind::FoundationTrinomial));
    let settlement = service.entries.iter().find(|entry| entry.member == 0 && entry.kind == VerificationKind::FoundationSettlement).expect("settlement");
    // s = s_i + (1 + 0.2 log10(1 / 0.1)) * H q / E_oed = 0.001 + 1.2 * 2 * 32.5 kPa / 20 MPa = 0.00490 m
    close(settlement.values[0].value, 0.001 + 1.2 * 2.0 * 32_500.0 / 20.0e6, 1.0e-12);
    let differential =
        service.entries.iter().find(|entry| entry.member == 0 && entry.kind == VerificationKind::FoundationDifferential).expect("differential settlement");
    let other = 0.001 + 1.2 * 2.0 * 37_500.0 / 20.0e6;
    let current = settlement.values[0].value;
    close(differential.values[0].value, other - current, 1.0e-12);
    close(differential.utilization, (other - current) / 4.0 / 0.001, 1.0e-12);
}

#[test]
fn a_footing_beside_one_without_its_capacity_keeps_its_settlement() {
    let (mut model, results) = geotechnical_model();
    model.member_verification.get_mut(&1).expect("design").foundation = None;
    model.project.case_limit_states.insert(0, bimopen_structure::VerificationLimitState::ServiceRare);
    let report = verify(&model, &results, &Settings { load_case: 0, ..Settings::default() }, &Ntc2018).expect("service report");
    assert!(report.entries.iter().any(|entry| entry.member == 0 && entry.kind == VerificationKind::FoundationSettlement));
    let open = |member: usize| report.not_verified.iter().filter(|check| check.member == Some(member)).map(|check| check.kind).collect::<Vec<_>>();
    assert!(open(0).contains(&VerificationKind::FoundationDifferential) && !open(0).contains(&VerificationKind::FoundationSettlement));
    for kind in [VerificationKind::FoundationPressure, VerificationKind::FoundationSettlement, VerificationKind::FoundationDifferential] {
        assert!(open(1).contains(&kind), "{:?}", report.not_verified);
    }
}

#[test]
fn an_overturned_footing_does_not_stop_the_report() {
    // My = 150 kN·m on 120 kN: e = 1.25 m, out of the 2 m footing, that no pressure holds.
    let (mut model, mut results) = geotechnical_model();
    results.reactions[1][4] = 150_000.0;
    model.project.case_limit_states.insert(0, bimopen_structure::VerificationLimitState::ServiceRare);
    let report = verify(&model, &results, &Settings { load_case: 0, ..Settings::default() }, &Ntc2018).expect("service report");
    let entry = |member: usize, kind: VerificationKind| report.entries.iter().find(|entry| entry.member == member && entry.kind == kind).expect("entry");
    let pressure = entry(1, VerificationKind::FoundationPressure);
    assert!(!pressure.satisfied && pressure.utilization.is_infinite());
    // The other footing keeps its own settlement and fails only against this one.
    close(entry(0, VerificationKind::FoundationSettlement).values[0].value, 0.001 + 1.2 * 2.0 * 32_500.0 / 20.0e6, 1.0e-12);
    assert!(entry(0, VerificationKind::FoundationDifferential).utilization.is_infinite());
}

#[test]
fn foundation_and_pile_use_the_layers_at_their_own_depth() {
    // Two layers: 3 m (phi 30°, c' 10 kPa, gamma 18) over a soft 10 m layer (phi 20°, c' 0, gamma 17).
    // Before the fix both checks read the last (deepest) layer and the pile integrated all 13 m.
    let (mut model, results) = geotechnical_model();
    let soft = bimopen_structure::SoilLayer {
        thickness: 10.0,
        unit_weight: 17_000.0,
        effective_unit_weight: 17_000.0,
        friction_angle: 20.0_f64.to_radians(),
        drained_cohesion: 0.0,
        oedometric_modulus: 5.0e6,
        ..Default::default()
    };
    model.project.stratigraphies[0].layers[0].thickness = 3.0;
    model.project.stratigraphies[0].layers.push(soft);
    let report = verify(&model, &results, &Settings { load_case: 0, ..Settings::default() }, &Ntc2018).expect("layered verification");

    // Foundation at D = 1 m lies in the top layer: same q_lim as the single-layer case (958.13 kPa).
    let phi = std::f64::consts::FRAC_PI_6;
    let nq = (std::f64::consts::PI * phi.tan()).exp() * (std::f64::consts::FRAC_PI_4 + phi / 2.0).tan().powi(2);
    let nc = (nq - 1.0) / phi.tan();
    let ngamma = 2.0 * (nq - 1.0) * phi.tan();
    let trinomial = report.entries.iter().find(|entry| entry.member == 0 && entry.kind == VerificationKind::FoundationTrinomial).expect("trinomial");
    close(trinomial.values[3].value, 10_000.0 * nc + 18_000.0 * nq + 0.5 * 1.8 * 18_000.0 * ngamma, 1.0e-6);

    // Pile L = 5 m: 3 m in layer 1 + 2 m in layer 2; tip in layer 2 (phi = 20°, Nq2 = 6.399, Ngamma2 = 3.930).
    // sigma'_v,tip = 3 * 18 + 2 * 17 = 88 kPa; Rb,cal = (88 Nq2 + 0 + 0.3 * 0.5 * 17 * Ngamma2) kPa * 0.19635 m²
    // Rs,cal = pi 0.5 [3 (5 + 27 tan30°) + 2 (0 + 71 tan20°)] kPa (mid-layer stresses 27 and 54 + 17 = 71 kPa)
    let phi2 = 20.0_f64.to_radians();
    let nq2 = (std::f64::consts::PI * phi2.tan()).exp() * (std::f64::consts::FRAC_PI_4 + phi2 / 2.0).tan().powi(2);
    let ngamma2 = 2.0 * (nq2 - 1.0) * phi2.tan();
    let base_area = std::f64::consts::PI * 0.5_f64.powi(2) / 4.0;
    let base = (88_000.0 * nq2 + 0.3 * 0.5 * 17_000.0 * ngamma2) * base_area;
    let shaft = std::f64::consts::PI * 0.5 * (3.0 * (5_000.0 + 27_000.0 * phi.tan()) + 2.0 * (71_000.0 * phi2.tan()));
    let pile = report.entries.iter().find(|entry| entry.kind == VerificationKind::PileAxial).expect("pile axial");
    close(pile.values[1].value, base / (1.70 * 1.35) + shaft / (1.70 * 1.15) - 20_000.0, 1.0e-6);
}

#[test]
fn drift_and_durability_use_displacements_and_cover() {
    let (mut model, mut results) = forces_model();
    model.project.case_limit_states.insert(0, bimopen_structure::VerificationLimitState::Damage);
    results.displacements[1][0] = 0.003;
    let report = verify(&model, &results, &Settings { load_case: 0, ..Settings::default() }, &Ntc2018).expect("damage report");
    let drift = report.entries.iter().find(|entry| entry.member == 0 && entry.kind == VerificationKind::GlobalDrift).expect("drift");
    close(drift.values[0].value, 0.001, 1.0e-12);
    // Drift ratio 0.001 against the fragile-infill limit 0.005 (NTC 2018 eq. 7.3.11a, CU II): 0.001/0.005 = 0.2.
    close(drift.values[3].value, 0.005, 1.0e-12);
    close(drift.utilization, 0.2, 1.0e-12);

    let mut rc = complete_rc_model();
    rc.member_covers.insert(0, 0.05);
    rc.project.durability.minimum_cover = 0.04;
    let settings = Settings { load_case: 0, ..Settings::default() };
    let solved = solve(&rc, &settings).expect("RC model solves");
    let report = verify(&rc, &solved, &settings, &Ntc2018).expect("durability report");
    let durability = report.entries.iter().find(|entry| entry.member == 0 && entry.kind == VerificationKind::Durability).expect("durability");
    close(durability.utilization, 0.04 / 0.05, 1.0e-12);
    assert!(durability.satisfied);
    // Not given: C30 in carbonation (aggressive), 50 years: 30 + 5 + 10 = 45 mm, Circolare 2019 Tab. C4.1.IV.
    rc.project.durability.minimum_cover = 0.0;
    let report = verify(&rc, &solved, &settings, &Ntc2018).expect("cover of the table");
    let durability = report.entries.iter().find(|entry| entry.member == 0 && entry.kind == VerificationKind::Durability).expect("durability");
    close(durability.utilization, 0.045 / 0.05, 1.0e-12);
}

#[test]
fn rc_without_stirrups_uses_the_concrete_shear_check() {
    let mut model = complete_rc_model();
    let mut reinforcement = model.member_reinforcement(0);
    reinforcement.shear.area = 0.0;
    model.member_reinforcement.insert(0, reinforcement);
    let settings = Settings { load_case: 0, ..Settings::default() };
    let results = solve(&model, &settings).expect("model solves");
    let report = verify(&model, &results, &settings, &Ntc2018).expect("no-stirrup verification");
    let entry = report.entries.iter().find(|entry| entry.member == 0 && entry.kind == VerificationKind::RcShear).expect("concrete shear report");
    assert_eq!(entry.formula, "Taglio senza staffe: domanda/capacità");
    let forces = bimopen_structure::member_forces_at(&model, &results, 0, 0.0).expect("column forces");
    let area = 0.30 * 0.40;
    let depth = 0.36;
    // NTC 2018 eq. 4.1.23: only the tension layer (2φ16 at d = 0.36 m) enters rho_l, not the 2φ16 at the top.
    let reinforcement_area = 2.0 * std::f64::consts::PI * 0.016_f64.powi(2) / 4.0;
    let ratio = (reinforcement_area / (0.30 * depth)).min(0.02);
    let size_factor = (1.0 + (0.2_f64 / depth).sqrt()).min(2.0);
    let compression_stress = (-forces.axial) / area / 1.0e6;
    let base = (0.18 * size_factor * (100.0 * ratio * 30.0_f64).cbrt() / 1.5 + 0.15 * compression_stress) * 300.0 * 360.0;
    let minimum = (0.035 * size_factor.powf(1.5) * 30.0_f64.sqrt() + 0.15 * compression_stress) * 300.0 * 360.0;
    close(entry.values[1].value, base.max(minimum), 1.0e-6);
}

#[test]
fn rc_cyclic_and_redistribution_checks_read_analysis_envelopes() {
    let mut model = complete_rc_model();
    model.member_verification.insert(
        0,
        MemberVerificationData {
            rc_cyclic_section: Some(bimopen_structure::RcCyclicSection {
                height: 0.40,
                area: 0.12,
                neutral_axis_depth: 0.04,
                shear_span: 1.5,
                longitudinal_ratio: 0.01,
            }),
            rc_cyclic_importance: bimopen_structure::RcElementImportance::Primary,
            rc_cyclic_ductility: 1.0,
            rc_coupling_redistribution: Some(bimopen_structure::RcCouplingBeamRedistributionInput {
                original_action: 0.0,
                redistributed_action: 1.0,
                original_base_axial: 0.0,
                redistributed_base_axial: 0.0,
            }),
            ..Default::default()
        },
    );
    model.member_verification.insert(
        16,
        MemberVerificationData {
            rc_wall_redistribution: Some(bimopen_structure::RcWallRedistributionInput {
                original_action: 0.0,
                redistributed_action: 1.0,
                original_total_action: 1.0,
                redistributed_total_action: 1.0,
            }),
            ..Default::default()
        },
    );
    model.project.case_limit_states.insert(0, bimopen_structure::VerificationLimitState::Seismic);
    let settings = Settings { load_case: 0, ..Settings::default() };
    let results = solve(&model, &settings).expect("model solves");
    let report = verify(&model, &results, &settings, &Ntc2018).expect("cyclic and redistribution report");
    assert_eq!(report.entries.iter().filter(|entry| entry.member == 0 && entry.kind == VerificationKind::RcCyclicShear).count(), 11);
    assert_eq!(report.entries.iter().filter(|entry| entry.member == 0 && entry.kind == VerificationKind::RcCouplingRedistribution).count(), 1);
    assert_eq!(report.entries.iter().filter(|entry| entry.member == 16 && entry.kind == VerificationKind::RcWallRedistribution).count(), 1);
    let wall = report.entries.iter().find(|entry| entry.kind == VerificationKind::RcWallRedistribution).expect("wall redistribution");
    let envelope = (0..=10)
        .map(|step| bimopen_structure::member_forces_at(&model, &results, 16, 3.0 * f64::from(step) / 10.0).expect("wall forces"))
        .map(|forces| if forces.moment_y.abs() >= forces.moment_z.abs() { forces.moment_y } else { forces.moment_z })
        .max_by(|a, b| a.abs().total_cmp(&b.abs()))
        .expect("wall envelope");
    close(wall.values[0].value, ((1.0 - envelope) / envelope).abs(), 1.0e-12);
}

#[test]
fn a_member_without_bars_is_refused_and_the_diagonals_use_the_design_tensile_strength() {
    let mut model = complete_rc_model();
    model.member_verification.insert(
        8,
        MemberVerificationData {
            rc_diagonal: Some(bimopen_structure::RcBeamDiagonalInput {
                minimum_shear: 0.0,
                maximum_shear: 0.0,
                concrete_tensile_strength: 0.0,
                web_width: 0.0,
                effective_depth: 0.0,
                diagonal_area: 0.0,
                longitudinal_strength: 0.0,
                ductility_class: bimopen_structure::RcDuctilityClass::High,
            }),
            ..Default::default()
        },
    );
    let data = model.project.material_data.get_mut(&0).expect("concrete");
    data.existing_material = false;
    data.concrete_tensile_strength = 0.0;
    let settings = Settings { load_case: 0, ..Settings::default() };
    let results = solve(&model, &settings).expect("model solves");
    let report = verify(&model, &results, &settings, &Ntc2018).expect("diagonals");
    let entry = report.entries.iter().find(|entry| entry.member == 8 && entry.kind == VerificationKind::RcBeamDiagonal).expect("diagonals");
    // NTC 2018 [7.4.1]: (2 - Vmin/Vmax) fctd bw d, fctd = 0.7 · 0.30 · 30^(2/3) / 1.5 = 1.351684 MPa, beam 300 × 500 with d = 360 mm.
    let ratio = entry.values[3].value / entry.values[4].value;
    close(entry.values[0].value, (2.0 - ratio) * 1.351_684e6 * 0.30 * 0.36, 1.0);

    model.project.rebar_layers.clear();
    let report = verify(&model, &results, &settings, &Ntc2018).expect("the report stays");
    let open = report.not_verified.iter().find(|check| check.member == Some(8) && check.kind == VerificationKind::RcFlexure).expect("beam left open");
    assert!(open.reason.message().contains("armatura longitudinale"));
    assert!(report.entries.iter().all(|entry| entry.kind != VerificationKind::RcFlexure));
}

/// Circolare 7/2019 [C4.1.6]: αe = Es/Ecm, 200/33 here. With the 15 of the stresses the cracks would be narrower.
#[test]
fn the_cracks_of_a_member_take_the_ratio_of_the_moduli() {
    let mut model = complete_rc_model();
    model.materials[0].elastic_modulus = 33.0e9;
    model.node_loads.iter_mut().for_each(|load| load.force = load.force * 12.0);
    model.project.case_limit_states.insert(0, bimopen_structure::VerificationLimitState::ServiceQuasiPermanent);
    let settings = Settings { load_case: 0, ..Settings::default() };
    let results = solve(&model, &settings).expect("model solves");
    let mut widest = |modular_ratio: f64| {
        let rc_cracking = Some(bimopen_structure::RcCrackingInput { modular_ratio, ..rc::cracking() });
        for member in 0..model.members.len() {
            let design = MemberVerificationData { rc_service_materials: Some(rc::service_materials()), rc_cracking, ..Default::default() };
            model.member_verification.insert(member, design);
        }
        let report = verify(&model, &results, &settings, &Ntc2018).expect("service report");
        let widths = report.entries.iter().filter(|entry| entry.kind == VerificationKind::RcCracking).map(|entry| entry.values[0].value);
        let notes = report.notes.into_iter().filter(|note| note.not_asked.is_empty()).collect::<Vec<_>>();
        (widths.fold(0.0, f64::max), notes)
    };
    let ((own, none), (given, same), (wide, notes)) = (widest(0.0), widest(200.0 / 33.0), widest(15.0));
    // A project saved with 15 keeps it, and the report says it once for each member.
    assert!(none.is_empty() && same.is_empty());
    let first = notes.iter().filter(|note| note.member == Some(0)).collect::<Vec<_>>();
    let [note] = first[..] else { panic!("{first:?}") };
    assert!(note.kind == VerificationKind::RcCracking && note.message.contains("15.00") && note.message.contains("6.06"), "{}", note.message);
    assert!((own / given - 1.0).abs() < 1.0e-12 && own > 1.01 * wide, "{own} {given} {wide}");
}
