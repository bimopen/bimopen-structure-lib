// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    ActionKind, AnalysisError, AnalysisModel, BlockDefinition, CombinationAction, CombinationRule, CombinationTerm, LoadCase, LoadCombination, NodeLoad,
    PsiFactors, Section, Settings, Support, ValidationEntity, code_combination, code_combinations, insert_block, member_forces_at_combined, solve_combination,
    validate_model,
};
use bimopen_structure_norm_api::{NormPlugin, UseCategory};
use bimopen_structure_norm_eurocode::{Eurocode, EurocodeItalianAnnex};
use bimopen_structure_norm_ntc2018::{Ntc2018, ntc2018_action, ntc2018_use_factors};
use common::{close, member, node};

fn five_action_model() -> AnalysisModel {
    let mut model = AnalysisModel {
        load_cases: ["G1", "G2", "Q1", "Q2", "E"].iter().map(|name| LoadCase { name: (*name).into(), self_weight_factor: 0.0 }).collect(),
        ..Default::default()
    };
    model.sections.push(Section::rectangular("Rectangular", 0.20, 0.40));
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [4.0, 0.0, 0.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    for (case, force) in [10_000.0, 2_000.0, 4_000.0, 2_000.0, 8_000.0].into_iter().enumerate() {
        model.node_loads.push(NodeLoad { case, node: 1, force: V3::new(0.0, 0.0, -force), moment: V3::ZERO });
    }
    model
}

#[test]
fn ntc_combinations_match_hand_calculated_reactions() {
    let model = five_action_model();
    let actions = [
        ntc2018_action(0, ActionKind::PermanentStructural, PsiFactors::default()),
        ntc2018_action(1, ActionKind::PermanentNonStructural, PsiFactors::default()),
        ntc2018_action(2, ActionKind::Variable, ntc2018_use_factors(UseCategory::A)),
        ntc2018_action(3, ActionKind::Variable, ntc2018_use_factors(UseCategory::Wind)),
        ntc2018_action(4, ActionKind::Seismic, PsiFactors::default()),
    ];
    // Hand calculations in kN, with Q1 leading and Q2 accompanying where applicable:
    // fundamental 1.3*10 + 1.5*2 + 1.5*4 + 1.5*0.6*2 = 23.8;
    // characteristic 10 + 2 + 4 + 0.6*2 = 17.2;
    // frequent 10 + 2 + 0.5*4 + 0*2 = 14.0;
    // quasi-permanent 10 + 2 + 0.3*4 + 0*2 = 13.2;
    // seismic 8 + 10 + 2 + 0.3*4 + 0*2 = 21.2.
    for (rule, expected_kn) in [
        (CombinationRule::Fundamental, 23.8),
        (CombinationRule::Characteristic, 17.2),
        (CombinationRule::Frequent, 14.0),
        (CombinationRule::QuasiPermanent, 13.2),
        (CombinationRule::Seismic, 21.2),
    ] {
        let combination = code_combination("Hand check", rule, Some(2), &actions, &Ntc2018).expect("valid NTC combination");
        let result = solve_combination(&model, &combination, &Settings::default()).expect("solvable combination");
        close(result.reactions[0][2], expected_kn * 1000.0, 1.0e-9);
    }
}

#[test]
fn eurocode_combinations_use_supplied_coefficient_data() {
    let model = five_action_model();
    let residential = PsiFactors { psi0: 0.65, psi1: 0.55, psi2: 0.25 };
    let wind = PsiFactors { psi0: 0.6, psi1: 0.2, psi2: 0.0 };
    let actions = [
        CombinationAction::explicit(0, ActionKind::PermanentStructural, PsiFactors::default(), 1.35, 1.0),
        CombinationAction::explicit(1, ActionKind::PermanentNonStructural, PsiFactors::default(), 1.35, 0.8),
        CombinationAction::explicit(2, ActionKind::Variable, residential, 1.45, 0.0),
        CombinationAction::explicit(3, ActionKind::Variable, wind, 1.45, 0.0),
        CombinationAction::explicit(4, ActionKind::Seismic, PsiFactors::default(), 1.0, 1.0),
    ];
    // The same hand calculation uses only the supplied dataset:
    // 1.35*10 + 1.35*2 + 1.45*4 + 1.45*0.6*2 = 23.74 kN;
    // 10 + 2 + 4 + 0.6*2 = 17.2 kN;
    // 10 + 2 + 0.55*4 + 0*2 = 14.2 kN;
    // 10 + 2 + 0.25*4 + 0*2 = 13.0 kN;
    // 8 + 10 + 2 + 0.25*4 + 0*2 = 21.0 kN.
    for (rule, expected_kn) in [
        (CombinationRule::Fundamental, 23.74),
        (CombinationRule::Characteristic, 17.2),
        (CombinationRule::Frequent, 14.2),
        (CombinationRule::QuasiPermanent, 13.0),
        (CombinationRule::Seismic, 21.0),
    ] {
        let combination = code_combination("Hand check", rule, Some(2), &actions, &Eurocode::default()).expect("valid Eurocode combination");
        let result = solve_combination(&model, &combination, &Settings::default()).expect("solvable combination");
        close(result.reactions[0][2], expected_kn * 1000.0, 1.0e-9);
    }
}

#[test]
fn ntc_favourable_and_prestress_factors_match_hand_calculation() {
    let mut permanent = ntc2018_action(0, ActionKind::PermanentStructural, PsiFactors::default());
    permanent.favourable = true;
    let mut non_structural = ntc2018_action(1, ActionKind::PermanentNonStructural, PsiFactors::default());
    non_structural.favourable = true;
    let mut variable = ntc2018_action(2, ActionKind::Variable, ntc2018_use_factors(UseCategory::A));
    variable.favourable = true;
    let prestress = ntc2018_action(3, ActionKind::Prestress, PsiFactors::default());
    let combination = code_combination("Favourable", CombinationRule::Fundamental, Some(2), &[permanent, non_structural, variable, prestress], &Ntc2018)
        .expect("valid favourable combination");
    // STR/A1 hand factors: favourable G1=1.0, G2=0.8, Q=0.0 and P=1.0.
    let factors: Vec<_> = combination.terms.iter().map(|term| term.factor).collect();
    assert_eq!(factors, [1.0, 0.8, 0.0, 1.0]);
}

#[test]
fn accidental_combination_uses_psi2_and_unit_accidental_action() {
    let actions = [
        ntc2018_action(0, ActionKind::PermanentStructural, PsiFactors::default()),
        ntc2018_action(1, ActionKind::PermanentNonStructural, PsiFactors::default()),
        ntc2018_action(2, ActionKind::Variable, ntc2018_use_factors(UseCategory::A)),
        ntc2018_action(3, ActionKind::Variable, ntc2018_use_factors(UseCategory::Wind)),
        ntc2018_action(4, ActionKind::Accidental, PsiFactors::default()),
    ];
    let combination = code_combination("Accidental", CombinationRule::Accidental, Some(2), &actions, &Ntc2018).expect("accidental combination");
    let factors: Vec<_> = combination.terms.iter().map(|term| term.factor).collect();
    assert_eq!(factors, [1.0, 1.0, 0.3, 0.0, 1.0]);
    let fundamental = code_combination("Fundamental", CombinationRule::Fundamental, Some(2), &actions, &Ntc2018).expect("fundamental combination");
    assert_eq!(fundamental.terms.last().expect("accidental term").factor, 0.0);
}

/// [2.5.1] has γP·P, 1 in NTC 2018 and in the Italian annex, but a country can choose another.
#[test]
fn the_prestress_has_its_partial_factor_in_the_fundamental_combination_alone() {
    let mut prestress = CombinationAction::explicit(0, ActionKind::Prestress, PsiFactors::default(), 1.05, 0.95);
    let factor = |action, rule| code_combination("P", rule, None, &[action], &Eurocode::default()).expect("combination").terms[0].factor;
    assert_eq!(factor(prestress, CombinationRule::Fundamental), 1.05);
    assert_eq!([CombinationRule::Characteristic, CombinationRule::Seismic].map(|rule| factor(prestress, rule)), [1.0, 1.0]);
    prestress.favourable = true;
    assert_eq!(factor(prestress, CombinationRule::Fundamental), 0.95);
}

/// ψ1 or ψ2 beside an accidental action is for each country to say: the Italian annex takes ψ2, the general part does not choose.
#[test]
fn the_leading_load_of_an_accidental_combination_is_the_choice_of_a_country() {
    let actions = [
        ntc2018_action(0, ActionKind::PermanentStructural, PsiFactors::default()),
        ntc2018_action(1, ActionKind::Variable, ntc2018_use_factors(UseCategory::A)),
        ntc2018_action(2, ActionKind::Accidental, PsiFactors::default()),
    ];
    let combined = |norm: &dyn NormPlugin| code_combination("Accidental", CombinationRule::Accidental, None, &actions, norm);
    let italian = combined(&EurocodeItalianAnnex::default()).expect("Italian annex");
    assert_eq!(italian.terms.iter().map(|term| term.factor).collect::<Vec<_>>(), [1.0, 0.3, 1.0]);
    let general = combined(&Eurocode::default()).expect_err("refused").message();
    assert!(general.contains("A1.3.2"), "{general}");
}

#[test]
fn invalid_code_coefficients_return_a_typed_error() {
    let mut action = CombinationAction::explicit(0, ActionKind::Variable, ntc2018_use_factors(UseCategory::A), f64::NAN, 0.0);
    assert!(matches!(code_combination("Invalid", CombinationRule::Fundamental, None, &[action], &Ntc2018), Err(AnalysisError::EmptyCombination)));
    action.gamma_unfavourable = 1.5;
    action.psi.psi1 = 1.1;
    assert!(matches!(code_combination("Invalid", CombinationRule::Fundamental, None, &[action], &Ntc2018), Err(AnalysisError::EmptyCombination)));
    assert!(matches!(code_combination("Empty", CombinationRule::Fundamental, None, &[], &Ntc2018), Err(AnalysisError::EmptyCombination)));
}

/// G, one variable load, two snows and two winds that exclude one another.
fn alternatives() -> (AnalysisModel, [CombinationAction; 6]) {
    let mut model = five_action_model();
    model.load_cases.push(LoadCase { name: "W2".into(), self_weight_factor: 0.0 });
    model.exclusive_cases = [(2, "snow"), (3, "snow"), (4, "wind"), (5, "wind")].map(|(case, group)| (case, group.to_string())).into();
    let variable = |case, psi| ntc2018_action(case, ActionKind::Variable, psi);
    let snow = PsiFactors { psi0: 0.5, psi1: 0.2, psi2: 0.0 };
    let actions = [
        ntc2018_action(0, ActionKind::PermanentStructural, PsiFactors::default()),
        variable(1, ntc2018_use_factors(UseCategory::A)),
        variable(2, snow),
        variable(3, snow),
        variable(4, ntc2018_use_factors(UseCategory::Wind)),
        variable(5, ntc2018_use_factors(UseCategory::Wind)),
    ];
    (model, actions)
}

#[test]
fn exclusive_cases_enter_the_combinations_one_at_a_time() {
    let (model, actions) = alternatives();
    let read = |leading| -> (Vec<String>, Vec<Vec<(usize, f64)>>) {
        let all = code_combinations("ULS", CombinationRule::Fundamental, leading, &actions, &model.exclusive_cases, &Ntc2018).expect("combinations");
        assert!(all.iter().all(|item| item.check_exclusive(&model).is_ok()));
        let terms = |item: &LoadCombination| item.terms.iter().map(|term| (term.case, (term.factor * 1.0e9).round() / 1.0e9)).collect();
        (all.iter().map(|item| item.name.clone()).collect(), all.iter().map(terms).collect())
    };
    // Leading variable load: 1.3 G + 1.5 Q + 0.75 S + 0.9 W with S and W chosen in 2 × 2 ways.
    let (names, terms) = read(Some(1));
    assert_eq!(terms, [(2, 4), (2, 5), (3, 4), (3, 5)].map(|(snow, wind)| vec![(0, 1.3), (1, 1.5), (snow, 0.75), (wind, 0.9)]));
    assert_eq!(names, ["ULS 1", "ULS 2", "ULS 3", "ULS 4"]);
    // Leading second wind: 1.3 G + 1.05 Q + 0.75 S + 1.5 W2, once for each snow.
    assert_eq!(read(Some(5)).1, [2, 3].map(|snow| vec![(0, 1.3), (1, 1.05), (snow, 0.75), (5, 1.5)]));
}

#[test]
fn the_sum_of_exclusive_cases_is_refused() {
    let (mut model, _) = alternatives();
    let combination = |terms: &[(usize, f64)]| LoadCombination {
        name: "Sum".into(),
        terms: terms.iter().map(|(case, factor)| CombinationTerm { case: *case, factor: *factor }).collect(),
    };
    let sum = combination(&[(0, 1.3), (4, 1.5), (5, 0.9)]);
    let refused = Err(AnalysisError::ExclusiveCases { first: 4, second: 5 });
    assert_eq!(sum.check_exclusive(&model), refused);
    assert_eq!(solve_combination(&model, &sum, &Settings::default()).map(|_| ()), refused);
    assert_eq!(member_forces_at_combined(&model, &sum, &[], 0, 0.0).map(|_| ()), refused);
    // A zero factor adds nothing, and cases of different groups go together.
    for allowed in [combination(&[(4, 1.5), (5, 0.0)]), combination(&[(2, 0.75), (4, 1.5)])] {
        assert_eq!(allowed.check_exclusive(&model), Ok(()));
    }
    let errors = |model: &AnalysisModel| {
        let issues = validate_model(model).issues;
        issues.iter().filter(|issue| issue.entity == ValidationEntity::Combination(0)).count()
    };
    model.combinations = vec![sum];
    assert_eq!(errors(&model), 1);
    model.exclusive_cases.remove(&5);
    assert_eq!(errors(&model), 0);
}

#[test]
fn exclusive_cases_are_written_and_read_back() {
    let mut model = five_action_model();
    model.exclusive_cases.insert(2, "wind".into());
    let written = serde_json::to_string(&model).expect("written");
    assert_eq!(serde_json::from_str::<AnalysisModel>(&written).expect("read"), model);
}

#[test]
fn a_block_brings_its_exclusive_cases() {
    let (source, _) = alternatives();
    let mut model = AnalysisModel::default();
    model.project.blocks.push(BlockDefinition::new("Frame", V3::ZERO, &source));
    insert_block(&mut model, 0, V3::ZERO).expect("inserted block");
    // The six cases follow the one already there.
    assert_eq!(model.load_cases.len(), 7);
    assert_eq!(model.exclusive_cases, source.exclusive_cases.iter().map(|(case, group)| (case + 1, group.clone())).collect());
}
