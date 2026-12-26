// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisModel, ConstructionType, SeismicStructure};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn general_project_data_survives_bpr_round_trip() {
    let mut model = AnalysisModel::default();
    model.project.non_dissipative = true;
    model.project.construction_type = ConstructionType::Grand;
    model.project.nominal_life = 120.0;
    model.project.q_from_code = true;
    model.project.qx = 3.0;
    model.project.qy = 2.5;
    model.project.qz = 1.5;
    model.project.behaviour[0].structure = SeismicStructure::Composite;
    model.project.behaviour[0].q0 = 4.0;
    model.project.behaviour[0].overstrength_ratio = 1.2;
    model.project.behaviour[1].q0 = 3.5;
    model.project.isolated = true;
    model.project.regular_elevation = false;
    model.project.regular_plan = false;
    model.project.spectrum_norm_id = Some("en.eurocode".into());
    model.project.soil_category = "C".into();
    model.project.topographic_category = "T4".into();
    model.project.topographic_factor = 1.4;

    let text = serde_json::to_string(&model).expect("serialize project");
    let reopened: AnalysisModel = serde_json::from_str(&text).expect("deserialize project");
    assert_eq!(reopened.project, model.project);
}

#[test]
fn behaviour_factor_takes_the_regularity_and_the_choice_not_to_dissipate() {
    let mut model = AnalysisModel::default();
    model.project.q_from_code = true;
    model.project.behaviour[0].q0 = 4.0;
    model.project.behaviour[0].overstrength_ratio = 1.25;
    assert_eq!(model.behaviour_factor(0, &Ntc2018), Ok(5.0));
    model.project.regular_elevation = false;
    assert_eq!(model.behaviour_factor(0, &Ntc2018), Ok(4.0));
    model.project.non_dissipative = true;
    assert_eq!(model.behaviour_factor(0, &Ntc2018), Ok(1.0));
}

#[test]
fn covers_go_by_the_ground_and_the_casting_unless_given() {
    let mut model = AnalysisModel::demo();
    model.project.cover_defaults = bimopen_structure::CoverDefaults { members: 0.03, plates: 0.025, ground: 0.06 };
    model.member_covers.clear();
    model.shells = vec![bimopen_structure::Shell { name: "S1".into(), nodes: vec![4, 5, 6, 7], material: 0, thickness: 0.2, foundation: None }];
    assert_eq!((model.member_cover(0, &Ntc2018), model.member_cover(4, &Ntc2018)), (Ok(0.03), Ok(0.03)));
    assert_eq!((model.shell_cover(0, &Ntc2018), model.footing_cover(0, &Ntc2018)), (Ok(0.025), Ok(0.06)));
    let soil = Some(bimopen_structure::ElasticFoundation::default());
    (model.members[4].foundation, model.shells[0].foundation) = (soil, soil);
    assert_eq!((model.member_cover(4, &Ntc2018), model.shell_cover(0, &Ntc2018)), (Ok(0.06), Ok(0.06)));
    model.member_covers.insert(4, 0.045);
    model.shell_covers.insert(0, 0.02);
    assert_eq!((model.member_cover(4, &Ntc2018), model.shell_cover(0, &Ntc2018)), (Ok(0.045), Ok(0.02)));

    let text = serde_json::to_string(&model).expect("serialize covers");
    let reopened: AnalysisModel = serde_json::from_str(&text).expect("deserialize covers");
    assert_eq!(reopened.project.cover_defaults, model.project.cover_defaults);
    assert_eq!(reopened.member_covers, model.member_covers);
    assert_eq!(reopened.shell_covers, model.shell_covers);
}

#[test]
fn member_reinforcement_is_independent_and_persistent() {
    let mut model = AnalysisModel::demo();
    let defaults = model.member_reinforcement(4);
    let mut custom = model.member_reinforcement(0);
    custom.longitudinal[0].diameter = 0.024;
    custom.longitudinal[0].count = 4;
    custom.shear.spacing = 0.20;
    custom.stirrup_blocks = vec![
        bimopen_structure::StirrupBlock { start: 0.0, spacing: 0.10 },
        bimopen_structure::StirrupBlock { start: 0.5, spacing: 0.20 },
        bimopen_structure::StirrupBlock { start: 0.75, spacing: 0.05 },
    ];
    assert_eq!(custom.shear_at(0.60).spacing, 0.20);
    assert_eq!(custom.stirrup_stations(4.0).len(), 46);
    let mut end_layers = custom.longitudinal.clone();
    end_layers[0].diameter = 0.012;
    custom.longitudinal_sections = vec![
        bimopen_structure::RebarSectionData { start: 0.0, layers: custom.longitudinal.clone() },
        bimopen_structure::RebarSectionData { start: 0.5, layers: end_layers },
        bimopen_structure::RebarSectionData { start: 1.0, layers: custom.longitudinal.clone() },
    ];
    assert_eq!(custom.layers_at(0.25)[0].diameter, 0.024);
    assert_eq!(custom.layers_at(0.75)[0].diameter, 0.012);
    model.member_reinforcement.insert(0, custom.clone());
    assert_eq!(model.member_reinforcement(0), custom);
    assert_eq!(model.member_reinforcement(4), defaults);
    assert_ne!(model.member_reinforcement(0).longitudinal[0].diameter, model.member_reinforcement(4).longitudinal[0].diameter);
    let text = serde_json::to_string(&model).expect("serialize member reinforcement");
    let reopened: AnalysisModel = serde_json::from_str(&text).expect("deserialize member reinforcement");
    assert_eq!(reopened.member_reinforcement(0), custom);
    assert_eq!(reopened.member_reinforcement(4), defaults);
}

#[test]
fn demo_frame_has_complete_reinforced_concrete_material_data() {
    let model = AnalysisModel::demo();
    assert!(model.members.iter().all(|member| member.material == 0));
    assert_eq!(model.node_foundations.len(), 4);
    for (column, member) in model.members.iter().take(4).enumerate() {
        assert_eq!(member.kind, bimopen_structure::MemberKind::Column);
        let foundation = model.node_foundations.get(&member.start).expect("footing under demo column");
        assert_eq!(member.start, column);
        assert_eq!(foundation.foundation, 0);
        assert!(foundation.is_valid());
        assert!(foundation.verification.is_some());
        assert!(foundation.soil_verification.is_some());
        assert!(model.foundation_reinforcement.get(&member.start).is_some_and(|data| data.is_valid()));
    }
    let data = model.project.material_data.get(&0).expect("demo material design data");
    assert_eq!(data.kind, bimopen_structure::MaterialKind::ReinforcedConcrete);
    assert_eq!(data.concrete_strength, 30.0e6);
    assert_eq!(data.concrete_tensile_strength, 2.896e6);
    assert_eq!(data.yield_strength, 450.0e6);
    assert_eq!(data.ultimate_strength, 540.0e6);
    assert_eq!(data.rebar_elastic_modulus, 200.0e9);
    let soil = &model.project.stratigraphies[0].layers[0];
    assert_eq!(soil.friction_angle, 30.0_f64.to_radians());
    assert_eq!(soil.oedometric_modulus, 20.0e6);
    assert_eq!(soil.elastic_modulus, 20.0e6);
    assert_eq!(soil.shear_modulus, 8.0e6);
    assert_eq!(model.materials[0].elastic_modulus, 33.0e9);
    assert_eq!(model.materials[0].density, 2500.0);
    for (index, expected_depth) in [0.24, 0.24, 0.24, 0.24, 0.44, 0.44, 0.44, 0.44].into_iter().enumerate() {
        let reinforcement = model.member_reinforcement(index);
        assert_eq!(model.member_cover(index, &Ntc2018), Ok(0.06));
        assert_eq!(reinforcement.longitudinal.len(), 2);
        assert_eq!(reinforcement.longitudinal[0].depth, 0.06);
        assert_eq!(reinforcement.longitudinal[1].depth, expected_depth);
        assert!(reinforcement.longitudinal.iter().all(|layer| layer.diameter == 0.016 && layer.count == 2));
        let section_height = if index < 4 { 0.30 } else { 0.50 };
        assert!(reinforcement.longitudinal.iter().all(|layer| layer.depth > 0.0 && layer.depth < section_height));
    }

    let text = serde_json::to_string(&model).expect("serialize demo model");
    let reopened: AnalysisModel = serde_json::from_str(&text).expect("deserialize demo model");
    assert_eq!(reopened.project.material_data, model.project.material_data);
    assert_eq!(reopened.node_foundations, model.node_foundations);
    assert_eq!(reopened.foundation_reinforcement, model.foundation_reinforcement);
    assert_eq!(reopened.member_reinforcement, model.member_reinforcement);
}

/// Zero is what was not given: no entry of a catalogue is used without its values.
#[test]
fn an_entry_without_its_values_is_not_valid() {
    use bimopen_structure::{
        ConnectorData, FoundationData, FoundationReinforcementData, InfillData, NodeReinforcementData, ShellBaseReinforcementData, UniaxialMaterial,
    };
    assert!(!InfillData::default().is_valid());
    assert!(!ConnectorData::default().is_valid());
    assert!(!FoundationData::default().is_valid());
    assert!(!FoundationReinforcementData::default().is_valid());
    assert!(!NodeReinforcementData::default().is_valid());
    assert!(!ShellBaseReinforcementData::default().is_valid());
    assert_eq!(UniaxialMaterial::default().response(0.01), None);
}

/// Category III at 12 m: 0.2²·ln 120·(7 + ln 120) = 2.257301.
#[test]
fn the_exposure_of_the_wind_follows_the_height_of_the_project() {
    use bimopen_structure_norm_api::ActionRules;
    let mut wind = AnalysisModel::default().project.wind;
    (wind.exposure, wind.height, wind.topographic_coefficient) = ("III".into(), 12.0, 1.0);
    let answer = bimopen_structure_norm_ntc2018::Ntc2018.wind_exposure_coefficient(&wind).expect("exposure");
    assert!((answer - 2.257_301).abs() < 1.0e-6);
}
