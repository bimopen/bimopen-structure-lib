// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{
    AnalysisModel, ConstructionType, DurabilityData, DurabilityEnvironment, ExposureClass, RcEnvironment, Shell, check_durability, environment_for_cracking,
};
use bimopen_structure_norm_api::{Answer, DurabilityRules, NormPlugin};
use bimopen_structure_norm_eurocode::Eurocode;
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;

#[test]
fn durability_maps_environment_and_checks_cover() {
    let data = DurabilityData { environment: DurabilityEnvironment::SeaWater, minimum_cover: 0.05, ..Default::default() };
    assert_eq!(environment_for_cracking(&data, &Ntc2018), Ok(RcEnvironment::VeryAggressive.id()));
    assert!(check_durability(&data, 0.05).expect("cover satisfied").satisfied);
    assert!(!check_durability(&data, 0.04).expect("cover insufficient").satisfied);
    // Without the exact class the most severe one of the family is assumed (XD3, XC4).
    let data = DurabilityData { environment: DurabilityEnvironment::Chlorides, ..Default::default() };
    assert_eq!(environment_for_cracking(&data, &Ntc2018), Ok(RcEnvironment::VeryAggressive.id()));
    let data = DurabilityData { environment: DurabilityEnvironment::Carbonation, ..Default::default() };
    assert_eq!(environment_for_cracking(&data, &Ntc2018), Ok(RcEnvironment::Aggressive.id()));
    let data = DurabilityData { environment: DurabilityEnvironment::NoRisk, ..Default::default() };
    assert_eq!(environment_for_cracking(&data, &Ntc2018), Ok(RcEnvironment::Ordinary.id()));
}

#[test]
fn exposure_classes_follow_table_4_1_iii() {
    use ExposureClass::*;
    // NTC 2018 Tab. 4.1.III.
    for class in [X0, XC1, XC2, XC3, XF1] {
        assert_eq!(Ntc2018.exposure_environment(&class.id()), Ok(RcEnvironment::Ordinary.id()), "{class:?}");
    }
    for class in [XC4, XD1, XS1, XA1, XA2, XF2, XF3] {
        assert_eq!(Ntc2018.exposure_environment(&class.id()), Ok(RcEnvironment::Aggressive.id()), "{class:?}");
    }
    for class in [XD2, XD3, XS2, XS3, XA3, XF4] {
        assert_eq!(Ntc2018.exposure_environment(&class.id()), Ok(RcEnvironment::VeryAggressive.id()), "{class:?}");
    }
    // The exact class wins over the family: XC4 is aggressive, XS1 is aggressive, XC2 is ordinary.
    let data = |environment, class| DurabilityData { environment, exposure_class: Some(class), ..Default::default() };
    assert_eq!(environment_for_cracking(&data(DurabilityEnvironment::Carbonation, XC4), &Ntc2018), Ok(RcEnvironment::Aggressive.id()));
    assert_eq!(environment_for_cracking(&data(DurabilityEnvironment::Carbonation, XC2), &Ntc2018), Ok(RcEnvironment::Ordinary.id()));
    assert_eq!(environment_for_cracking(&data(DurabilityEnvironment::SeaWater, XS1), &Ntc2018), Ok(RcEnvironment::Aggressive.id()));
    assert_eq!(environment_for_cracking(&data(DurabilityEnvironment::Chlorides, XD2), &Ntc2018), Ok(RcEnvironment::VeryAggressive.id()));
}

#[test]
fn durability_rejects_invalid_cover() {
    let data = DurabilityData { minimum_cover: 0.0, ..Default::default() };
    assert!(check_durability(&data, 0.04).is_err());
}

/// The demo with none of its covers given: member 0 is a column, shell 0 a slab, node 0 has a footing.
fn bare(strength: f64) -> AnalysisModel {
    let mut model = AnalysisModel::demo();
    model.member_covers.clear();
    model.shells = vec![Shell { name: "S".into(), nodes: Vec::new(), material: 0, thickness: 0.2, foundation: None }];
    model.node_foundations.get_mut(&0).expect("footing").cover = 0.0;
    model.project.foundation_types[0].material = 0;
    model.project.material_data.get_mut(&0).expect("concrete").concrete_strength = strength;
    model
}

fn covers(model: &AnalysisModel, code: &dyn NormPlugin) -> [Answer<f64>; 3] {
    [model.member_cover(0, code), model.shell_cover(0, code), model.footing_cover(0, code)]
}

#[test]
fn a_cover_that_the_project_does_not_give_is_of_the_code() {
    let mut model = bare(30.0e6);
    // Carbonation, 50 years: Circolare 2019 Tab. C4.1.IV plus 10 mm.
    assert_eq!(covers(&model, &Ntc2018), [Ok(0.045), Ok(0.040), Ok(0.045)]);
    assert_eq!(covers(&bare(25.0e6), &Ntc2018), [Ok(0.050), Ok(0.045), Ok(0.050)]);
    assert_eq!(covers(&model, &SampleCode), [Ok(0.030), Ok(0.025), Ok(0.030)]);
    for answer in covers(&model, &Eurocode::default()) {
        assert!(answer.as_ref().is_err_and(|refusal| refusal.to_string().contains("environments of the exposure classes")), "{answer:?}");
    }
    assert!(covers(&bare(0.0), &Ntc2018).iter().all(Result::is_err));
    // The life follows the kind of construction, Tab. 2.4.I, unless it is given.
    model.project.construction_type = ConstructionType::Grand;
    assert_eq!((model.project.design_life(&Ntc2018), model.project.design_life(&SampleCode)), (Ok(100.0), Ok(30.0)));
    assert_eq!(model.member_cover(0, &Ntc2018), Ok(0.055));
    model.project.nominal_life = 50.0;
    assert_eq!(model.member_cover(0, &Ntc2018), Ok(0.045));
    model.project.durability.minimum_cover = 0.07;
    assert_eq!(covers(&model, &Ntc2018), [Ok(0.07), Ok(0.07), Ok(0.07)]);
    model.project.cover_defaults.members = 0.035;
    assert_eq!(model.member_cover(0, &Eurocode::default()), Ok(0.035));
}
