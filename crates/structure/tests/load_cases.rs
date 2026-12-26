// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Load cases in another order, or fewer: whoever names one names the same one after.
use bimopen_structure::element_loads::{ElementLoads, ElementPointLoad, FloorLoad};
use bimopen_structure::geom::V3;
use bimopen_structure::*;

const NAMES: [&str; 3] = ["G", "Q", "N"];

/// One datum of each kind for every case of `cases`, given by their place in `NAMES`.
fn model(cases: &[usize]) -> (AnalysisModel, ElementLoads) {
    let mut model = AnalysisModel::default();
    model.load_cases.clear();
    let mut loads = ElementLoads::default();
    let mut actions = Vec::new();
    let mut terms = Vec::new();
    for (case, which) in cases.iter().copied().enumerate() {
        let (value, force) = (which as f64 + 1.0, V3::new(0.0, 0.0, which as f64 + 1.0));
        model.load_cases.push(LoadCase { name: NAMES[which].into(), self_weight_factor: value });
        model.node_loads.push(NodeLoad { case, node: 0, force, moment: V3::ZERO });
        model.support_settlements.push(SupportSettlement { case, node: 0, displacement: [value; 6] });
        model.member_loads.push(MemberLoad { case, global_force_per_length: force, ..Default::default() });
        model.member_point_loads.push(MemberPointLoad { case, global_force: force, ..Default::default() });
        model.thermal_loads.push(ThermalLoad { case, member: 0, uniform: value, gradient: 0.0, depth: 0.3 });
        model.prestrain_loads.push(PrestrainLoad { case, member: which, ..Default::default() });
        model.surface_loads.push(SurfaceLoad { case, pressure: value, ..Default::default() });
        model.shell_thermal_loads.push(ShellThermalLoad { case, shell: 0, uniform: value });
        model.shell_edge_loads.push(ShellEdgeLoad { case, shell: 0, edge: 0, global_start: force, global_end: force, local_start: V3::ZERO, local_end: None });
        model.exclusive_cases.insert(case, format!("group of {}", NAMES[which]));
        let limit_state = [VerificationLimitState::Ultimate, VerificationLimitState::Service][which % 2];
        model.project.case_limit_states.insert(case, limit_state);
        terms.push(CombinationTerm { case, factor: value });
        actions.push(CaseAction { case, kind: ActionKind::PermanentStructural, category: None, storey_factor: None });
        loads.point_loads.push(ElementPointLoad { case, element: which as u64, ratio: 0.5, force, moment: V3::ZERO });
        loads.floor_loads.push(FloorLoad { case, element: which as u64, pressure: value });
    }
    let at = |which: usize| cases.iter().position(|case| *case == which).unwrap_or(usize::MAX);
    model.combinations = vec![LoadCombination { name: "C".into(), terms }];
    model.project.combination_limit_states.insert(0, VerificationLimitState::Ultimate);
    model.project.seismic_analysis = Some(SeismicAnalysisData {
        actions,
        method: SeismicMethod::Spectrum,
        modes: 3,
        vertical_declared: false,
        irregular_infills: false,
        infill: DriftLimitKind::FragileRigid,
    });
    model.project.snow_case = at(2);
    model.project.wind_case = at(1);
    model.project.p_delta = PDeltaSettings { solver: Settings { load_case: at(1), ..Default::default() }, max_iterations: 7, ..Default::default() };
    model.project.nonlinear_links.solver.load_case = at(2);
    model.project.nonlinear_foundations =
        NonlinearFoundationSettings { solver: Settings { load_case: at(0), ..Default::default() }, max_iterations: 7, ..Default::default() };
    model.project.snow_roof_assignments.insert(0, RoofSide::First);
    model.project.wind_assignments.insert(0, WindSide::Leeward);
    model.project.floors = vec![FloorRecord { master: 0, nodes: vec![], load_case: at(1), pressure: 1.0, span_direction: Default::default(), rotation: 0.0 }];
    (model, loads)
}

/// The lists in the order of the cases, as `model` writes them.
fn sorted(mut model: AnalysisModel, mut loads: ElementLoads) -> (AnalysisModel, ElementLoads) {
    model.node_loads.sort_by_key(|load| load.case);
    model.support_settlements.sort_by_key(|load| load.case);
    model.member_loads.sort_by_key(|load| load.case);
    model.member_point_loads.sort_by_key(|load| load.case);
    model.thermal_loads.sort_by_key(|load| load.case);
    model.prestrain_loads.sort_by_key(|load| load.case);
    model.surface_loads.sort_by_key(|load| load.case);
    model.shell_thermal_loads.sort_by_key(|load| load.case);
    model.shell_edge_loads.sort_by_key(|load| load.case);
    model.combinations.iter_mut().for_each(|combination| combination.terms.sort_by_key(|term| term.case));
    if let Some(analysis) = &mut model.project.seismic_analysis {
        analysis.actions.sort_by_key(|action| action.case);
    }
    loads.point_loads.sort_by_key(|load| load.case);
    loads.floor_loads.sort_by_key(|load| load.case);
    (model, loads)
}

#[test]
fn everything_follows_a_case_that_moves() {
    let (mut moved, mut loads) = model(&[0, 1, 2]);
    assert_eq!(arrange_load_cases(&mut moved, &mut loads, &[2, 0, 1]), Ok(vec![]));
    assert_eq!(sorted(moved, loads), model(&[2, 0, 1]));
}

#[test]
fn what_a_case_taken_away_had_goes_with_it_and_is_named() {
    let (mut fewer, mut loads) = model(&[0, 1, 2]);
    let gone = arrange_load_cases(&mut fewer, &mut loads, &[2, 0]).expect("two cases");
    assert_eq!(sorted(fewer.clone(), loads), model(&[2, 0]));
    // No other case takes the place of the one of the wind and of the floor: they are refused.
    assert!(fewer.project.wind_case >= 2 && fewer.project.floors[0].load_case >= 2);
    assert!(gone.iter().all(|lost| (lost.entity, lost.name.as_str()) == (EntityKind::LoadCase, "Q")));
    let mut data: Vec<&str> = gone.iter().map(|lost| lost.data).collect();
    data.sort_unstable();
    let mut wanted = vec![
        "node_loads",
        "support_settlements",
        "member_loads",
        "member_point_loads",
        "thermal_loads",
        "prestrain_loads",
        "surface_loads",
        "shell_thermal_loads",
        "shell_edge_loads",
        "combinations",
        "exclusive_cases",
        "case_limit_states",
        "seismic_analysis",
        "wind_case",
        "p_delta",
        "floors",
        "point_loads",
        "floor_loads",
    ];
    wanted.sort_unstable();
    assert_eq!(data, wanted);
}

#[test]
fn a_case_never_used_leaves_no_word_and_a_wrong_order_changes_nothing() {
    let mut model = AnalysisModel {
        load_cases: vec![LoadCase { name: "G".into(), self_weight_factor: 1.0 }, LoadCase { name: "Q".into(), self_weight_factor: 0.0 }],
        ..AnalysisModel::default()
    };
    let mut loads = ElementLoads::default();
    let before = model.clone();
    for (order, case) in [(&[0, 2][..], 2), (&[1, 1], 1)] {
        assert_eq!(arrange_load_cases(&mut model, &mut loads, order), Err(AnalysisError::InvalidLoadCase { case }));
        assert_eq!(model, before);
    }
    // The snow and the wind of a new project name the first case and are not set.
    assert_eq!(arrange_load_cases(&mut model, &mut loads, &[1]), Ok(vec![]));
    assert_eq!((model.load_cases.len(), model.project.snow_case, model.project.wind_case), (1, 0, 0));
}
