// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The code of practice of a project, from the saved id to the values of its module.
use bimopen_structure::{
    ActionKind, AnalysisError, AnalysisModel, BoltPosition, CombinationRule, ConnectorData, ForceJointData, LoadCase, Material, MaterialData, MaterialKind,
    Member, MemberKind, MemberVerificationData, MissingReason, Node, NodeLoad, RcBentBarLayout, RcCyclicDemand, RcDuctilityClass, RcElementImportance,
    RcJointCompressionInput, RcJointLocation, RcJointTensionInput, RcPunchingInput, RcPunchingReinforcement, RcPunchingStirrupLayout, RcShearReinforcement,
    RebarLayer, RectangularRcSection, Section, SeismicAction, SeismicLimitState, Settings, Shell, SiteHazard, Support, V3, VerificationKind,
    VerificationLimitState, VerificationReport, WindInput, WindLoadError, WindSide, apply_wind_loads, check_rc_joint_tension, class_of, code_combination,
    detail_model, rc_beam_design_shear, rc_column_design_shear, redesign_rc_bent_bars, redesign_rc_cyclic_stirrups, redesign_rc_punching_stirrups,
    redesign_rc_shear, redesign_rc_torsion_combined, redesign_rc_torsion_longitudinal, redesign_rc_torsion_stirrups, seed_minimum_reinforcement, solve, verify,
};
use bimopen_structure_norm_api::{Answer, ChoiceId, ExistingBuildingData, KnowledgeLevel, NormPlugin, NormRegistry, PsiFactors, Refusal, TimberProduct};
use bimopen_structure_norm_eurocode::{Eurocode, EurocodeItalianAnnex};
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use std::collections::BTreeMap;

#[path = "common/code.rs"]
#[allow(dead_code)]
mod code;
#[path = "common/material.rs"]
mod material;
#[path = "common/rc.rs"]
mod rc;

fn registry() -> NormRegistry {
    let mut registry = NormRegistry::default();
    registry.register(Ntc2018).expect("NTC 2018");
    registry.register(SampleCode).expect("sample code");
    registry
}

fn reopened(model: &AnalysisModel) -> AnalysisModel {
    serde_json::from_str(&serde_json::to_string(model).expect("saved")).expect("reopened")
}

/// A wall of 5 × 3 m across the wind.
fn wall() -> AnalysisModel {
    let node = |y, z| Node { name: String::new(), position: V3::new(0.0, y, z), support: Support::FREE, springs: [0.0; 6], mass: [0.0; 6] };
    let mut model = AnalysisModel { nodes: vec![node(0.0, 0.0), node(0.0, 3.0), node(5.0, 3.0), node(5.0, 0.0)], ..Default::default() };
    model.shells = vec![Shell { name: "Wall".into(), nodes: vec![0, 1, 2, 3], material: 0, thickness: 0.2, foundation: None }];
    model.load_cases = vec![LoadCase { name: "Wind".into(), self_weight_factor: 0.0 }];
    model
}

#[test]
fn the_saved_id_chooses_the_module_and_its_numbers() {
    let mut model = wall();
    model.project.norm_id = "zz.sample".into();
    model.project.wind = WindInput {
        zone: "plain".into(),
        exposure: "bare".into(),
        altitude: 200.0,
        height: 10.0,
        windward_pressure_coefficient: Some(0.5),
        ..Default::default()
    };
    let mut model = reopened(&model);
    let code = model.project.code(&registry()).expect("registered");
    assert_eq!(code.descriptor().name, "Sample code");
    assert_eq!((code.wind_zones()[0].id.clone(), code.wind_terrains()[0].id.clone()), (ChoiceId::from("plain"), ChoiceId::from("bare")));

    // v = 40 + 0.05·100 = 45 m/s, q = 2025 Pa; ce = 0.5²·ln 10·(7 + ln 10) = 5.354998; 0.5·q·ce = 5421.936 Pa.
    let sides = BTreeMap::from([(0, WindSide::Windward)]);
    apply_wind_loads(&mut model, 0, &sides, code.as_ref()).expect("wind");
    let pressure = model.surface_loads.iter().find(|load| load.shell == 0).expect("load").pressure.abs();
    assert!((pressure - 5421.936).abs() < 0.01, "{pressure}");

    let psi = PsiFactors { psi0: 0.5, psi1: 0.0, psi2: 0.0 };
    let action = |case, kind| code.combination_action(case, kind, psi).expect("factors");
    let actions = [action(0, ActionKind::PermanentStructural), action(1, ActionKind::Variable), action(2, ActionKind::Variable)];
    let combination = code_combination("ULS", CombinationRule::Fundamental, None, &actions, code.as_ref()).expect("combination");
    // 1.7 and 2.1, and 2.1·0.25 for the accompanying load.
    assert_eq!(combination.terms.iter().map(|term| term.factor).collect::<Vec<_>>(), [1.7, 2.1, 0.525]);
    let service = code_combination("SLS", CombinationRule::Frequent, None, &actions, code.as_ref()).expect_err("silent");
    assert!(service.message().contains("combinations of service"), "{service:?}");

    for refusal in [
        code.snow_pressure(&model.project.snow).err(),
        code.existing_knowledge_factor(KnowledgeLevel::Lc1).err(),
        code.timber_bracing_parameters().err(),
        code.combination_action(0, ActionKind::Prestress, psi).err(),
    ] {
        assert!(matches!(refusal, Some(Refusal::NotCovered { .. })), "{refusal:?}");
    }
}

/// A column of 0.20 × 0.20 × 3 m under 40 kN.
fn post() -> AnalysisModel {
    let mut model = AnalysisModel {
        nodes: [(0.0, Support::FIXED), (3.0, Support::FREE)]
            .map(|(z, support)| Node { name: String::new(), position: V3::new(0.0, 0.0, z), support, springs: [0.0; 6], mass: [0.0; 6] })
            .to_vec(),
        ..Default::default()
    };
    model.materials = vec![Material { elastic_modulus: 11.0e9, poisson: 0.3, ..Default::default() }];
    model.sections = vec![Section::rectangular("20×20", 0.2, 0.2)];
    model.members = vec![Member {
        name: "Post".into(),
        start: 0,
        end: 1,
        material: 0,
        section: 0,
        kind: MemberKind::Column,
        releases: [[false; 3]; 2],
        foundation: None,
        source_element: None,
        angle: 0.0,
    }];
    model.load_cases = vec![LoadCase { name: "Permanent".into(), self_weight_factor: 0.0 }];
    model.node_loads = vec![NodeLoad { case: 0, node: 1, force: V3::new(0.0, 0.0, -40.0e3), moment: V3::new(0.0, 0.0, 0.0) }];
    model
}

/// A timber column of 0.20 × 0.20 × 3 m, fc,k = 16 MPa and γM = 1.5, under 40 kN: σ = 1 MPa.
#[test]
fn the_checks_are_those_of_the_code_of_the_project() {
    let mut model = post();
    model
        .project
        .material_data
        .insert(0, MaterialData { kind: MaterialKind::Timber, timber_compression_strength: 16.0e6, timber_safety_factor: 1.5, ..material::data() });
    model.member_verification.insert(0, MemberVerificationData { timber_effective_lengths: Some([6.0; 2]), ..Default::default() });
    let results = solve(&model, &Settings::default()).expect("solved");
    let check = |model: &AnalysisModel| {
        let code = model.project.code(&registry()).expect("registered");
        let report = verify(model, &results, &Settings::default(), code.as_ref()).expect("report");
        let section = report.entries.iter().find(|entry| entry.kind == VerificationKind::TimberCombined).expect("section").utilization;
        let buckling = report.entries.iter().any(|entry| entry.kind == VerificationKind::TimberColumnStability);
        // Each check on its own: the shear, silent too, does not hide the buckling.
        let silent = [
            (VerificationKind::TimberShearTorsion, "Post: not covered by the code: cracks of a timber section in shear"),
            (VerificationKind::TimberColumnStability, "Post: not covered by the code: buckling of a timber column"),
        ]
        .iter()
        .all(|(kind, reason)| report.not_verified.iter().any(|check| check.kind == *kind && check.reason.message() == *reason));
        (section, buckling, silent)
    };
    // NTC 2018: kmod = 0.6, fc,d = 6.4 MPa, squared: (1/6.4)² = 0.0244140625.
    let (section, buckling, silent) = check(&model);
    assert!((section - 0.0244140625).abs() < 1.0e-9 && buckling && !silent, "{section}");
    // Sample code: fc,d = 0.5·16/1.5 = 5.3333 MPa, not squared: 0.1875; and no rule for the buckling.
    model.project.norm_id = "zz.sample".into();
    let (section, buckling, silent) = check(&model);
    assert!((section - 0.1875).abs() < 1.0e-9 && !buckling && silent, "{section}");

    // The same post of steel: 40 kN on 0.04 m² are 1 MPa, over 235/1.05; the sample code has no rule for steel, and says so.
    model.project.material_data.insert(0, MaterialData { kind: MaterialKind::Steel, yield_strength: 235.0e6, gamma_m0: 1.05, ..material::data() });
    // A plate of 160 × 160 × 12 mm with one M20 at its centre: 80 mm from the edges, between 1.2·21 and 4·12 + 40.
    let sizes = ConnectorData { length: 0.1, diameter: 0.02, area: 245.0e-6, yield_strength: 640.0e6, ultimate_strength: 800.0e6, ..Default::default() };
    model.project.connector_types = vec![ConnectorData { class: "8.8".into(), ..sizes }];
    let bolts = vec![BoltPosition::default()];
    model.force_joints = vec![ForceJointData { name: "Plate".into(), node: 1, dimensions: [0.16; 2], thickness: 0.012, bolts, ..Default::default() }];
    for (norm, verified) in [("it.ntc2018", true), ("zz.sample", false)] {
        model.project.norm_id = norm.into();
        let code = model.project.code(&registry()).expect("registered");
        let report = verify(&model, &results, &Settings::default(), code.as_ref()).expect("report");
        let entry = report.entries.iter().find(|entry| entry.kind == VerificationKind::SteelPlastic);
        assert_eq!(entry.map(|entry| (entry.utilization * 235.0 / 1.05 * 1.0e6).round()), verified.then_some(1.0e6));
        let silent = report.not_verified.iter().any(|check| check.reason.message() == "Post: not covered by the code: stresses in steel");
        assert_eq!(silent, !verified);
        let holes = report.not_verified.iter().find(|check| check.kind == VerificationKind::JointBolts).map(|check| check.reason.message());
        assert_eq!(holes.as_deref(), (!verified).then_some("Plate: not covered by the code: holes of bolted joints"));
    }

    // No factor stands for one that the project does not give: the check is open and says which datum is missing.
    model.project.norm_id = "it.ntc2018".into();
    model.force_joints.clear();
    let unfactored = |kind| MaterialData {
        kind,
        gamma_m0: 0.0,
        gamma_m1: 0.0,
        gamma_concrete: 0.0,
        gamma_rebar: 0.0,
        timber_safety_factor: 0.0,
        masonry_safety_factor: 0.0,
        ..material::data()
    };
    let open = |model: &AnalysisModel, datum: &str| {
        let report = verify(model, &results, &Settings::default(), &Ntc2018).expect("report");
        let named = report.not_verified.iter().any(|check| check.reason.message().contains(datum));
        // The cover divides by none of them.
        let checked = report.entries.iter().any(|entry| entry.kind != VerificationKind::Durability);
        assert!(named && !checked, "{:?} {:?}", report.entries, report.not_verified);
    };
    for kind in [MaterialKind::Steel, MaterialKind::ReinforcedConcrete, MaterialKind::Timber, MaterialKind::Masonry] {
        model.project.material_data.insert(0, unfactored(kind));
        open(&model, "Post: coefficienti parziali del materiale non definito");
    }
    model.project.material_data.insert(0, MaterialData { kind: MaterialKind::Steel, ..material::data() });
    model.project.existing_building.enabled = true;
    open(&model, "Post: fattore di confidenza non definito");
}

/// A storey of 3 m that moves sideways by 15 mm, and the limit of its code: 0.005 at the SLD, 0.02 at the SLV of the sample code.
#[test]
fn the_drift_limit_is_that_of_the_code() {
    let mut model = AnalysisModel {
        nodes: [(0.0, Support::FIXED), (3.0, Support::FREE)]
            .map(|(z, support)| Node { name: String::new(), position: V3::new(0.0, 0.0, z), support, springs: [0.0; 6], mass: [0.0; 6] })
            .to_vec(),
        ..Default::default()
    };
    model.materials = vec![Material { elastic_modulus: 210.0e9, poisson: 0.3, ..Default::default() }];
    model.sections = vec![Section::rectangular("20×20", 0.2, 0.2)];
    model.members = vec![Member {
        name: "Post".into(),
        start: 0,
        end: 1,
        material: 0,
        section: 0,
        kind: MemberKind::Column,
        releases: [[false; 3]; 2],
        foundation: None,
        source_element: None,
        angle: 0.0,
    }];
    model.load_cases = vec![LoadCase { name: "E".into(), self_weight_factor: 0.0 }];
    // F = 3EI·15 mm/h³, with I = 0.2⁴/12 m⁴; the shear of the member adds little.
    let force = 3.0 * 210.0e9 * 0.2_f64.powi(4) / 12.0 * 0.015 / 27.0;
    model.node_loads = vec![NodeLoad { case: 0, node: 1, force: V3::new(force, 0.0, 0.0), moment: V3::new(0.0, 0.0, 0.0) }];
    let results = solve(&model, &Settings::default()).expect("solved");
    let moved = results.displacements[1][0];
    assert!((moved / 0.015 - 1.0).abs() < 0.02, "{moved}");
    let drift = |model: &AnalysisModel| {
        let code = model.project.code(&registry()).expect("registered");
        let report = verify(model, &results, &Settings::default(), code.as_ref()).expect("report");
        let ratio = report.entries.iter().find(|entry| entry.kind == VerificationKind::GlobalDrift).map(|entry| entry.utilization * 3.0 / moved);
        let open = report.not_verified.iter().find(|check| check.kind == VerificationKind::GlobalDrift).map(|check| check.reason.message());
        (ratio.map(|inverse| (1.0e4 / inverse).round() / 1.0e4), open)
    };
    for (norm, limit_state, expected) in [
        ("it.ntc2018", VerificationLimitState::Damage, Some(0.005)),
        ("it.ntc2018", VerificationLimitState::Seismic, None),
        ("zz.sample", VerificationLimitState::Damage, None),
        ("zz.sample", VerificationLimitState::Seismic, Some(0.02)),
    ] {
        model.project.norm_id = norm.into();
        model.project.case_limit_states.insert(0, limit_state);
        assert_eq!(drift(&model), (expected, None), "{norm:?} {limit_state:?}");
    }
    // A wall of masonry, on which the sample code is silent.
    model.project.material_data.insert(0, MaterialData { kind: MaterialKind::Masonry, ..material::data() });
    assert_eq!(drift(&model), (None, Some("Post: not covered by the code: drift of the other buildings".into())));
}

#[test]
fn the_choices_of_another_code_are_refused_by_name() {
    let mut model = wall();
    model.project.norm_id = "zz.sample".into();
    model.project.wind.height = 10.0;
    model.project.wind.windward_pressure_coefficient = Some(0.5);
    let code = model.project.code(&registry()).expect("registered");
    let refused = apply_wind_loads(&mut model, 0, &BTreeMap::from([(0, WindSide::Windward)]), code.as_ref());
    assert!(matches!(refused, Err(WindLoadError::Norm(Refusal::InvalidDatum { name })) if name == "wind zone Zone1"));
    assert!(model.surface_loads.is_empty());
}

#[test]
fn an_unknown_id_is_refused_by_name_and_kept() {
    let mut model = AnalysisModel::default();
    model.project.norm_id = "xx.missing".into();
    let model = reopened(&model);
    let refusal = model.project.code(&registry()).err().expect("no such module").to_string();
    assert!(refusal.contains("xx.missing"), "{refusal}");
    assert_eq!(model.project.norm_id, "xx.missing");
}

const HAZARD: SiteHazard = SiteHazard { ag: 2.0, f0: 2.5, tc_star: 0.3 };

fn action(model: &AnalysisModel) -> Answer<SeismicAction> {
    SeismicAction::from_project(&model.project, &registry(), SeismicLimitState::LifeSafety, HAZARD, [4.0, 2.0])
}

#[test]
fn the_spectra_are_those_of_the_code_of_the_project() {
    let mut model = AnalysisModel::default();
    model.project.norm_id = "zz.sample".into();
    model.project.soil_category = "mud".into();
    model.project.topographic_category = "dune".into();
    let mut model = reopened(&model);
    // 3·2·(2·1.5) = 18 m/s²: over 4 and over 2, half of it upwards.
    let spectra = action(&model).expect("spectra");
    let at = |axis: usize| spectra.spectra[axis].evaluate(1.0).expect("ordinate");
    assert_eq!(([at(0), at(1), at(2)], spectra.elastic[0].damping_ratio, spectra.corner_periods), ([4.5, 9.0, 9.0], 0.03, [0.5, 2.0]));
    // Halfway up the dune: 3·2·(2·1.25) = 15 m/s².
    model.project.topographic_factor = 1.25;
    assert_eq!(action(&model).expect("spectra").elastic[0].evaluate(1.0), Ok(15.0));
    model.project.topographic_factor = 1.6;
    assert_eq!(action(&model), Err(Refusal::invalid("topographic factor 1.6 of category dune")));
    model.project.q_from_code = true;
    model.project.behaviour[0].q0 = 4.0;
    model.project.regular_elevation = false;
    assert_eq!(model.behaviour_factor(0, &SampleCode), Ok(2.0));
    // Another code for the spectra alone: its choices are other ones.
    model.project.topographic_factor = 1.0;
    model.project.spectrum_norm_id = Some("it.ntc2018".into());
    let mut model = reopened(&model);
    assert_eq!(action(&model), Err(Refusal::invalid("topographic category dune")));
    model.project.topographic_category = "T2".into();
    model.project.soil_category = "A".into();
    // NTC 2018: 2·1.2·2.5/4 on the plateau of rigid ground.
    let ordinate = action(&model).expect("spectra").spectra[0].evaluate(0.3).expect("ordinate");
    assert!((ordinate - 1.5).abs() < 1.0e-12, "{ordinate}");
    model.project.geometric_seismic_multiplier = 1.1;
    assert!(matches!(action(&model), Err(Refusal::NotCovered { .. })));
}

#[test]
fn the_materials_are_those_of_the_code_and_the_project_stores_them() {
    // NTC 2018: §4.1.2.1.1, B450C, tab. 4.2.VII, tab. 4.4.III (solid and glued laminated).
    let found = |text: &str| class_of(text, &Ntc2018).expect("NTC 2018").expect("class").data;
    let concrete = found("C25/30");
    assert_eq!((concrete.gamma_concrete, concrete.gamma_rebar, concrete.yield_strength, concrete.rebar_elastic_modulus), (1.5, 1.15, 450.0e6, 200.0e9));
    let steel = found("S275");
    assert_eq!((steel.gamma_m0, steel.gamma_m1, steel.gamma_m2), (1.05, 1.05, 1.25));
    assert_eq!((found("C24").timber_safety_factor, found("GL24h").timber_safety_factor), (1.5, 1.45));
    // Another code has its own steel, no concrete, and does not know the grades of the first.
    let hard = class_of("steel HARD", &SampleCode).expect("sample code").expect("class");
    assert_eq!((hard.elastic_modulus, hard.data.yield_strength), (190.0e9, 300.0e6));
    assert_eq!((hard.data.gamma_m0, hard.data.gamma_m1, hard.data.gamma_m2), (1.2, 1.3, 1.4));
    assert_eq!(class_of("S275", &SampleCode), Ok(None));
    let by_hand = MaterialData { kind: MaterialKind::ReinforcedConcrete, concrete_strength: 25.0e6, ..MaterialData::default() };
    assert!(matches!(by_hand.with_factors(&SampleCode, TimberProduct::Solid), Err(Refusal::NotCovered { .. })));
    // The Eurocodes: factors in the Italian annex alone, classes in neither.
    let italian = by_hand.with_factors(&EurocodeItalianAnnex::default(), TimberProduct::Solid).expect("Italian annex");
    assert_eq!((italian.gamma_concrete, italian.gamma_rebar, italian.concrete_strength), (1.5, 1.15, 25.0e6));
    assert!(matches!(by_hand.with_factors(&Eurocode::default(), TimberProduct::Solid), Err(Refusal::NotCovered { .. })));
    assert!(matches!(class_of("S275", &EurocodeItalianAnnex::default()), Err(Refusal::NotCovered { .. })));
    // The confidence factor comes with the level of knowledge.
    let known = |level| ExistingBuildingData::known(level, &Ntc2018).expect("NTC 2018").confidence_factor;
    assert_eq!([KnowledgeLevel::Lc1, KnowledgeLevel::Lc2, KnowledgeLevel::Lc3].map(known), [1.35, 1.2, 1.0]);
    assert!(ExistingBuildingData::known(KnowledgeLevel::Lc1, &SampleCode).is_err());
    // Values, once in the project: they stay whatever its code becomes.
    let mut model = AnalysisModel::default();
    model.project.material_data.insert(0, hard.data);
    model.project.norm_id = "it.ntc2018".into();
    assert_eq!(reopened(&model).project.material_data[&0], hard.data);
}

fn joint() -> RcJointTensionInput {
    RcJointTensionInput {
        stirrup_area: 800.0e-6,
        stirrup_strength: 400.0e6,
        upper_beam_area: 300.0e-6,
        lower_beam_area: 200.0e-6,
        longitudinal_strength: 450.0e6,
        normalized_axial_force: 0.2,
        location: RcJointLocation::Interior,
        ductility_class: RcDuctilityClass::High,
    }
}

/// The checks of a concrete column that the sample code is silent on hide neither one another nor the bending, which is mechanics.
#[test]
fn each_concrete_check_is_refused_on_its_own() {
    let mut model = post();
    model.project.material_data.insert(0, class_of("C25/30", &Ntc2018).expect("NTC 2018").expect("class").data);
    seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered");
    let punching = RcPunchingInput {
        column_width: 0.2,
        column_height: 0.2,
        effective_depth: 0.2,
        reinforcement_ratio_x: 0.01,
        reinforcement_ratio_y: 0.01,
        average_compression: 0.0,
        shear_force: 0.0,
    };
    let compressed = RcJointCompressionInput {
        shear_demand: 0.0,
        concrete_design_strength: 14.17e6,
        concrete_characteristic_strength: 25.0e6,
        column_width: 0.2,
        beam_width: 0.2,
        column_depth: 0.2,
        reinforcement_depth: 0.15,
        normalized_axial_force: 0.2,
        location: RcJointLocation::Interior,
    };
    let design = MemberVerificationData {
        rc_torsion: Some(rc::torsion()),
        rc_stability: Some(rc::stability()),
        rc_cyclic_section: Some(rc::cyclic_section()),
        rc_punching: Some(punching),
        rc_joint_tension: Some(joint()),
        rc_joint_compression: Some(compressed),
        ..Default::default()
    };
    model.member_verification.insert(0, design);
    model.project.norm_id = "zz.sample".into();
    let results = solve(&model, &Settings::default()).expect("solved");
    let code = model.project.code(&registry()).expect("registered");
    let report = verify(&model, &results, &Settings::default(), code.as_ref()).expect("report");
    assert!(report.entries.iter().any(|entry| entry.kind == VerificationKind::RcFlexure));
    let silent = |report: &VerificationReport, kind| {
        report.not_verified.iter().any(|check| check.kind == kind && check.reason.message().starts_with("Post: not covered by the code"))
    };
    let due = [
        VerificationKind::RcShear,
        VerificationKind::RcDetailing,
        VerificationKind::RcJointTension,
        VerificationKind::RcJointCompression,
        VerificationKind::RcTorsion,
        VerificationKind::RcStability,
        VerificationKind::RcCyclicShear,
    ];
    let hidden: Vec<_> = due.into_iter().filter(|kind| !silent(&report, *kind)).collect();
    assert!(hidden.is_empty(), "{hidden:?}");
    // The sample code writes of punching and anchorage; one that does not leaves the first open and draws no bars.
    assert!(report.entries.iter().any(|entry| entry.kind == VerificationKind::RcPunching));
    let other = code::Irregular(None);
    // Nor of the cover, that the project does not give: the place of the bars is not known.
    let report = verify(&model, &results, &Settings::default(), &other).expect("report");
    for kind in [VerificationKind::RcFlexure, VerificationKind::RcShear] {
        assert!(silent(&report, kind) && report.entries.iter().all(|entry| entry.kind != kind), "{kind:?}: {:?}", report.not_verified);
    }
    model.member_covers.insert(0, 0.03);
    let report = verify(&model, &results, &Settings::default(), &other).expect("report");
    for kind in [VerificationKind::RcPunching, VerificationKind::RcPunchingFace, VerificationKind::Durability] {
        assert!(silent(&report, kind), "{kind:?}: {:?}", report.not_verified);
    }
    let rebar = detail_model(&model, &other);
    assert!(rebar.bars.is_empty() && rebar.missing.iter().any(|missing| missing.reason == MissingReason::Code));
}

/// Two storeys of a column with a beam at the middle joint, every member of the material of `data`.
fn beam_on_a_column(data: MaterialData) -> AnalysisModel {
    let mut model = post();
    let free = |x: f64, z: f64| Node { position: V3::new(x, 0.0, z), ..model.nodes[1].clone() };
    let more = [free(0.0, 6.0), free(4.0, 3.0)];
    model.nodes.extend(more);
    model.members.push(Member { name: "Upper".into(), start: 1, end: 2, ..model.members[0].clone() });
    model.members.push(Member { name: "Beam".into(), start: 1, end: 3, kind: MemberKind::Beam, ..model.members[0].clone() });
    model.project.material_data.insert(0, data);
    model.project.case_limit_states.insert(0, VerificationLimitState::Seismic);
    for member in 0..2 {
        model.member_verification.insert(member, MemberVerificationData { rc_hierarchy: true, steel_hierarchy: true, ..Default::default() });
    }
    model
}

#[test]
fn the_overstrength_is_that_of_the_code() {
    let concrete = class_of("C25/30", &Ntc2018).expect("NTC 2018").expect("class").data;
    let steel = MaterialData { kind: MaterialKind::Steel, ..material::data() };
    // 1.3 for both by tab. 7.2.I of NTC 2018, 2 and 1.6 by the sample code, that adds 10 kN·m. The beam of concrete has the design strength of each code: a few per cent.
    for (data, kind, factor, tolerance) in [(concrete, VerificationKind::RcHierarchy, 2.0, 0.05), (steel, VerificationKind::SteelHierarchy, 1.6, 1.0e-9)] {
        let mut model = beam_on_a_column(data);
        if kind == VerificationKind::RcHierarchy {
            seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered");
        }
        let results = solve(&model, &Settings::default()).expect("solved");
        let required = |code: &dyn NormPlugin| {
            let report = verify(&model, &results, &Settings::default(), code).expect("report");
            let entry = report.entries.iter().find(|entry| entry.kind == kind);
            entry.unwrap_or_else(|| panic!("{kind:?} is missing: {:?}", report.not_verified)).values[1].value
        };
        let ratio = (required(&SampleCode) - 10.0e3) / required(&Ntc2018);
        assert!((ratio / (factor / 1.3) - 1.0).abs() < tolerance, "{kind:?}: {ratio}");
    }
    let refused = |error: AnalysisError| matches!(error, AnalysisError::Norm { .. });
    assert!(refused(check_rc_joint_tension(&joint(), &SampleCode).expect_err("joint")));
    assert!(refused(rc_column_design_shear(200.0e3, 250.0e3, 3.0, RcDuctilityClass::High, &SampleCode).expect_err("column")));
    assert!(refused(rc_beam_design_shear(20.0e3, 10.0e3, 0.3, 4.0, 150.0e3, 200.0e3, RcDuctilityClass::High, &SampleCode).expect_err("beam")));
}

/// A compressed post: at the strain where the concrete reaches its strength, 0.2 % and 0.18 %, the bars yield by NTC 2018 and not by the sample code.
#[test]
fn the_strength_of_a_concrete_section_has_the_strains_of_the_code() {
    let mut model = post();
    model.project.material_data.insert(0, class_of("C25/30", &Ntc2018).expect("NTC 2018").expect("class").data);
    seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered");
    let results = solve(&model, &Settings::default()).expect("solved");
    let report = |model: &AnalysisModel, code: &dyn NormPlugin| verify(model, &results, &Settings::default(), code).expect("report");
    let bars: f64 =
        model.member_reinforcement(0).layers_at(0.0).iter().map(|layer| f64::from(layer.count) * std::f64::consts::PI * layer.diameter.powi(2) / 4.0).sum();
    for (code, factor, stress) in [(&Ntc2018 as &dyn NormPlugin, 0.85, 450.0e6 / 1.15), (&SampleCode, 0.9, 200.0e9 * 0.0018)] {
        let report = report(&model, code);
        let entry = report.entries.iter().find(|entry| entry.kind == VerificationKind::RcFlexure).expect("checked");
        let expected = factor * 25.0e6 / 1.5 * 0.2 * 0.2 + bars * stress;
        let capacity = entry.values.iter().find(|value| value.label == "N capacità [N]").expect("capacity").value;
        assert!((capacity / expected - 1.0).abs() < 1.0e-5, "{capacity} instead of {expected}");
    }
    // Where the code gives no strains nothing is checked with those of another one, and the report says so.
    model.project.material_data.get_mut(&0).expect("concrete").concrete_strength = 60.0e6;
    let silent = report(&model, &SampleCode);
    assert!(silent.entries.iter().all(|entry| entry.kind != VerificationKind::RcFlexure && entry.kind != VerificationKind::RcShear));
    let named = |check: &bimopen_structure::UnverifiedCheck| {
        check.kind == VerificationKind::RcFlexure && check.reason.message() == "Post: not covered by the code: strong concrete"
    };
    assert!(silent.not_verified.iter().any(named), "{:?}", silent.not_verified);
}

#[test]
fn the_tensile_strength_that_the_project_does_not_give_is_of_the_code() {
    let concrete = |tensile| MaterialData { concrete_tensile_strength: tensile, ..MaterialData::c30_37_b450c() };
    let strength = |tensile, code: &dyn NormPlugin| concrete(tensile).concrete_mean_tensile_strength(code);
    // 0.30·30^(2/3) MPa, and by the invented code a twentieth of fck.
    assert!((strength(0.0, &Ntc2018).expect("NTC 2018") - 2.896_468e6).abs() < 1.0);
    assert!((strength(0.0, &SampleCode).expect("sample") - 1.5e6).abs() < 1.0e-6);
    assert_eq!(strength(2.0e6, &SampleCode), Ok(2.0e6));
    let refusal = strength(0.0, &Eurocode::default()).expect_err("silent").to_string();
    assert!(refusal.contains("tensile strength of concrete"), "{refusal}");
}

/// The post in concrete with the data of a cyclic shear, pushed by `shear`, and its notes.
fn notes_on_cyclic_shear(plastic_ductility: f64, shear: f64) -> Vec<String> {
    let mut model = post();
    model.project.material_data.insert(0, class_of("C25/30", &Ntc2018).expect("NTC 2018").expect("class").data);
    seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered");
    let design = MemberVerificationData { rc_cyclic_section: Some(rc::cyclic_section()), rc_cyclic_ductility: plastic_ductility, ..Default::default() };
    model.member_verification.insert(0, design);
    model.node_loads[0].force.x = shear;
    let results = solve(&model, &Settings::default()).expect("solved");
    let report = verify(&model, &results, &Settings::default(), &Ntc2018).expect("report");
    let checked = report.entries.iter().filter(|entry| entry.kind == VerificationKind::RcCyclicShear);
    assert!(checked.count() > 0);
    let told = report.notes.iter().filter(|note| note.not_asked.is_empty());
    told.map(|note| format!("{:?} {:?} {}", note.kind, note.member, note.message)).collect()
}

#[test]
fn a_doubtful_print_is_told_once_beside_the_printed_value() {
    assert_eq!(notes_on_cyclic_shear(0.5, 1.0e3), Vec::<String>::new());
    let [holds] = &notes_on_cyclic_shear(3.0, 1.0e3)[..] else { panic!("one line") };
    assert!(holds.starts_with("RcCyclicShear Some(0) Post: Circolare 2019 [C8.7.2.8]") && holds.ends_with("la verifica regge"), "{holds}");
    let [fails] = &notes_on_cyclic_shear(3.0, 1.0e6)[..] else { panic!("one line") };
    assert!(fails.ends_with("la verifica non regge"), "{fails}");
}

/// A redesign that the code does not cover says so, not that the data are wrong.
#[test]
fn a_redesign_keeps_the_reason_of_the_code() {
    let section = RectangularRcSection { width: 0.3, height: 0.4, reinforcement: vec![RebarLayer { area: 0.001, depth: 0.36 }] };
    let (materials, stirrups, code) = (rc::materials(), rc::stirrups(), &SampleCode);
    let bent = RcShearReinforcement { bent_bars: Some(rc::bent_bars()), ..stirrups };
    let demand = RcCyclicDemand { axial_compression: 0.0, plastic_ductility: 1.0, transverse_capacity: 0.0, shear: 1.0e6 };
    let cyclic = rc::cyclic_section();
    let punching = RcPunchingInput {
        column_width: 0.3,
        column_height: 0.3,
        effective_depth: 0.2,
        reinforcement_ratio_x: 0.01,
        reinforcement_ratio_y: 0.01,
        average_compression: 0.0,
        shear_force: 1.0e5,
    };
    let rows = RcPunchingReinforcement { area: 0.001, radial_spacing: 0.1, angle_degrees: 90.0 };
    let reasons = [
        redesign_rc_shear(&section, &materials, &stirrups, 0.0, 1.0e6, code).expect_err("silent").message(),
        redesign_rc_bent_bars(&section, &materials, &bent, 0.0, 1.0e6, RcBentBarLayout { diameter: 0.016, count: 2 }, code).expect_err("silent").message(),
        redesign_rc_torsion_stirrups(&section, &materials, &rc::torsion(), 0.008, 1, 1.0e5, code).expect_err("silent").message(),
        redesign_rc_torsion_longitudinal(&section, &materials, &rc::torsion(), 1.0e5, code).expect_err("silent").message(),
        redesign_rc_torsion_combined(&section, &materials, &rc::torsion(), 0.008, 1, 1.0e5, code).expect_err("silent").message(),
        redesign_rc_cyclic_stirrups(&cyclic, &materials, RcElementImportance::Primary, demand, &stirrups, 0.36, code).expect_err("silent").message(),
        redesign_rc_punching_stirrups(&punching, &rows, &materials, 25.0e6, 1.5, RcPunchingStirrupLayout { diameter: 0.008, count: 8 }, code)
            .expect_err("silent")
            .message(),
    ];
    for reason in reasons {
        assert!(reason.contains("not covered by the code"), "{reason}");
    }
}
