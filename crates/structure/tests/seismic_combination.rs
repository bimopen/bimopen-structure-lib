// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Seismic combinations, accidental torques, vertical component and storey forces against hand values.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    ActionKind, AnalysisModel, CombinationAction, Material, NodeLoad, PsiFactors, Section, SeismicAction, SeismicCases, SeismicLimitState, Shell, SiteHazard,
    Support, VerticalCause, accidental_torques, directional_factors, gravity_combinations, seismic_combinations, solve, storeys, vertical_component_causes,
};
use bimopen_structure_norm_api::{NormPlugin, Refusal, SeismicRules};
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use common::{close, member, node};
use std::collections::BTreeMap;

fn action(case: usize, kind: ActionKind, psi2: f64) -> CombinationAction {
    CombinationAction::explicit(case, kind, PsiFactors { psi0: 0.7, psi1: 0.5, psi2 }, 1.5, 1.0)
}

#[test]
fn the_directional_rule_has_every_permutation_and_sign() {
    // 2 leading components × 2² signs × 2² signs of the torsions; 3 × 2³ × 2² with the vertical one (NTC 2018 [7.3.10]).
    let plane = directional_factors(false, 0.3);
    assert_eq!(plane.len(), 32);
    assert!(plane.iter().all(|factors| factors.components[2] == 0.0));
    let space = directional_factors(true, 0.3);
    assert_eq!(space.len(), 96);
    for expected in [[1.0, -0.3, 0.3], [-0.3, 1.0, -0.3], [0.3, 0.3, -1.0]] {
        assert_eq!(space.iter().filter(|factors| factors.components == expected).count(), 4);
    }
    for (index, factors) in space.iter().enumerate() {
        assert!(!space[..index].contains(factors));
        for axis in 0..2 {
            assert_eq!(factors.torsion[axis].abs(), factors.components[axis].abs());
        }
    }
}

/// An invented code takes half of every variable load, whatever its ψ2: this one can be there or not as the others.
#[test]
fn the_factor_of_the_code_says_which_loads_can_be_left_out() {
    let actions = [action(0, ActionKind::PermanentStructural, 0.0), action(1, ActionKind::Variable, 0.0)];
    let gravity = gravity_combinations(&actions, &BTreeMap::new(), &SampleCode).expect("combinations");
    let read: Vec<Vec<(usize, f64)>> = gravity.iter().map(|item| item.terms.iter().map(|term| (term.case, term.factor)).collect()).collect();
    assert_eq!(read, [vec![(0, 1.0), (1, 0.5)], vec![(0, 1.0)]]);
}

#[test]
fn permanent_loads_are_whole_and_variable_ones_quasi_permanent_or_absent() {
    // [2.5.5]: G1 + G2 + P + 0.3·Q1 + 0.6·Q2 (+ 0·wind), and the same without the variable loads that help.
    let actions = [
        action(0, ActionKind::PermanentStructural, 0.0),
        action(1, ActionKind::PermanentNonStructural, 0.0),
        action(2, ActionKind::Prestress, 0.0),
        action(3, ActionKind::Variable, 0.3),
        action(4, ActionKind::Variable, 0.6),
        action(5, ActionKind::Variable, 0.0),
    ];
    let terms = |factors: &[(usize, f64)]| factors.to_vec();
    let gravity = gravity_combinations(&actions, &BTreeMap::new(), &Ntc2018).expect("combinations");
    let read: Vec<Vec<(usize, f64)>> = gravity.iter().map(|item| item.terms.iter().map(|term| (term.case, term.factor)).collect()).collect();
    assert_eq!(read.len(), 4);
    assert_eq!(read[0], terms(&[(0, 1.0), (1, 1.0), (2, 1.0), (3, 0.3), (4, 0.6)]));
    for expected in [vec![(3, 0.3)], vec![(4, 0.6)], vec![]] {
        let whole: Vec<_> = [(0, 1.0), (1, 1.0), (2, 1.0)].into_iter().chain(expected).collect();
        assert!(read.contains(&whole));
    }
    let cases = SeismicCases { components: [Some(6), Some(7), None], torsion: [Some(8), Some(9)] };
    let complete = seismic_combinations("E", &gravity, &cases, [1.25, 1.0], 0.3);
    assert_eq!(complete.len(), 4 * 32);
    // Second-order effects of x: 1.25 on the component and on its torsion.
    let first = &complete[0].terms;
    assert_eq!(first[first.len() - 4..].iter().map(|term| (term.case, term.factor)).collect::<Vec<_>>(), [(6, 1.25), (7, 0.3), (8, 1.25), (9, 0.3)]);
}

#[test]
fn the_eccentricity_is_a_torque_without_resultant() {
    // Floor 6 × 10 m, 25 kN on each corner along x: T = 100 kN · 0.05 · 10 m = 50 kN·m; the second level has one node.
    let mut model = AnalysisModel::default();
    for position in [[0.0, 0.0, 3.0], [6.0, 0.0, 3.0], [6.0, 10.0, 3.0], [0.0, 10.0, 3.0], [3.0, 5.0, 6.0]] {
        node(&mut model, position, Support::FREE);
    }
    let lateral: Vec<NodeLoad> = [25.0e3, 25.0e3, 25.0e3, 25.0e3, 40.0e3]
        .iter()
        .enumerate()
        .map(|(node, force)| NodeLoad { case: 0, node, force: V3::new(*force, 0.0, 0.0), moment: V3::ZERO })
        .collect();
    let loads = accidental_torques(&model, &lateral, 0, 0.05, 7);
    assert!(loads.iter().all(|load| load.case == 7));
    let sum = loads.iter().fold(V3::ZERO, |sum, load| sum + load.force);
    assert!(sum.len() < 1.0e-9);
    let torque: f64 = loads.iter().map(|load| model.nodes[load.node].position.cross(load.force).z).sum();
    close(torque, 50.0e3, 1.0e-12);
    // One node: 40 kN · 0.5 m.
    close(loads.iter().map(|load| load.moment.z).sum(), 20.0e3, 1.0e-12);
}

#[test]
fn the_vertical_spectrum_and_the_limits_of_q() {
    // ag = 0.25 g, F0 = 2.5: Fv = 1.35·2.5·√0.25 = 1.6875 ([3.2.9]); plateau 0.25 g·1.6875/1.5 with q = 1.5 (§7.3.1).
    let hazard = SiteHazard { ag: 0.25 * 9.81, f0: 2.5, tc_star: 0.3 };
    let shape = Ntc2018.vertical_spectrum_shape(hazard, &"C".into(), 1.0).expect("shape");
    close(shape.plateau, 0.25 * 9.81 * 1.6875, 1.0e-12);
    let site = |limit_state, soil: &str, q| SeismicAction::from_site(&Ntc2018, limit_state, hazard, &soil.into(), 1.0, None, q);
    let action = site(SeismicLimitState::LifeSafety, "C", [3.0, 2.0]).expect("action");
    close(action.spectra[2].evaluate(0.10).expect("ordinate"), 0.25 * 9.81 * 1.6875 / 1.5, 1.0e-9);
    // Horizontal: ag·S·F0/q with S = 1.325 on soil C.
    close(action.spectra[1].evaluate(0.3).expect("ordinate"), 0.25 * 9.81 * 1.325 * 2.5 / 2.0, 1.0e-9);
    // 1.23 s lies between two samples of the elastic spectrum: η = 1, ag·S·F0·TC/T.
    assert!(action.elastic[0].points.windows(2).all(|pair| pair[0].period < pair[1].period));
    close(action.elastic[0].evaluate(1.23).expect("ordinate"), 0.25 * 9.81 * 1.325 * 2.5 * action.corner_periods[0] / 1.23, 2.0e-3);
    // Table 7.3.I: q ≤ 1.5 at the SLD, q = 1 at the SLO.
    assert!(matches!(site(SeismicLimitState::Damage, "C", [1.6, 1.0]), Err(Refusal::OutOfRange { value: 1.6, .. })));
    assert!(matches!(site(SeismicLimitState::Operational, "C", [1.5, 1.0]), Err(Refusal::OutOfRange { value: 1.5, .. })));
    assert!(site(SeismicLimitState::Operational, "C", [1.0, 1.0]).is_ok());
    assert_eq!(site(SeismicLimitState::LifeSafety, "S2", [3.0, 2.0]).err(), Some(Refusal::invalid("soil category S2")));
}

fn causes(model: &AnalysisModel) -> Vec<VerticalCause> {
    vertical_component_causes(model, &Ntc2018.vertical_component_limits().expect("limits"))
}

/// A beam in pieces between columns at x = 0 and at the end given, prolonged by an overhang.
fn beam(span: f64, overhang: f64) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.sections.push(Section::rectangular("Square", 0.3, 0.3));
    for x in [0.0, span] {
        node(&mut model, [x, 0.0, 0.0], Support::FIXED);
        node(&mut model, [x, 0.0, 3.0], Support::FREE);
    }
    node(&mut model, [span / 3.0, 0.0, 3.0], Support::FREE);
    node(&mut model, [span + overhang, 0.0, 3.0], Support::FREE);
    for (start, end) in [(0, 1), (2, 3), (1, 4), (4, 3), (3, 5)] {
        member(&mut model, start, end, 0);
    }
    model
}

#[test]
fn long_spans_cantilevers_and_floating_columns_ask_for_the_vertical_component() {
    assert!(causes(&beam(20.0, 4.0)).is_empty());
    assert_eq!(causes(&beam(21.0, 1.0)), [VerticalCause::LongSpan { member: 2, span: 21.0 }]);
    assert_eq!(causes(&beam(6.0, 4.5)), [VerticalCause::Cantilever { member: 4, length: 4.5 }]);
    let mut floating = beam(6.0, 1.0);
    let top = node(&mut floating, [2.0, 0.0, 6.0], Support::FREE);
    let column = member(&mut floating, 4, top, 0);
    assert_eq!(causes(&floating), [VerticalCause::FloatingColumn { member: column }]);
}

#[test]
fn a_storey_of_shell_walls_carries_what_is_above_it() {
    // A wall 2 m long, meshed at mid-height, with a floor beam on top: 80 kN sideways and 600 kN down cross the storey.
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material::concrete("Concrete"));
    model.sections.push(Section::rectangular("Beam", 0.3, 0.3));
    for z in [0.0, 1.5, 3.0] {
        for x in [0.0, 2.0] {
            node(&mut model, [x, 0.0, z], if z == 0.0 { Support::FIXED } else { Support::FREE });
        }
    }
    for nodes in [vec![0, 1, 3, 2], vec![2, 3, 5, 4]] {
        model.shells.push(Shell { name: "Wall".into(), nodes, material: 0, thickness: 0.2, foundation: None });
    }
    member(&mut model, 4, 5, 0);
    for top in [4, 5] {
        model.node_loads.push(NodeLoad { case: 0, node: top, force: V3::new(40.0e3, 0.0, -300.0e3), moment: V3::ZERO });
    }
    let results = solve(&model, &Default::default()).expect("wall");
    let found = storeys(&model);
    assert_eq!(found.len(), 1);
    let force = found[0].force(&model, &results.displacements, &results.members).expect("force");
    close(force.x, 80.0e3, 1.0e-6);
    close(force.z, -600.0e3, 1.0e-6);
    close(found[0].mean_drift(&results.displacements)[0], (results.displacements[4][0] + results.displacements[5][0]) / 2.0, 1.0e-12);
}

#[test]
fn alternative_loads_enter_the_seismic_combination_one_at_a_time() {
    // Snow of ψ2 = 0.2, spread or drifted: G + 0.2 S1, G, G + 0.2 S2.
    let actions = [action(0, ActionKind::PermanentStructural, 0.0), action(1, ActionKind::Variable, 0.2), action(2, ActionKind::Variable, 0.2)];
    let groups = BTreeMap::from([(1, "snow".to_string()), (2, "snow".to_string())]);
    let gravity = gravity_combinations(&actions, &groups, &Ntc2018).expect("combinations");
    let read: Vec<Vec<(usize, f64)>> = gravity.iter().map(|item| item.terms.iter().map(|term| (term.case, term.factor)).collect()).collect();
    assert_eq!(read, [vec![(0, 1.0), (1, 0.2)], vec![(0, 1.0)], vec![(0, 1.0), (2, 0.2)]]);
}

#[test]
fn a_spectrum_ends_where_the_code_says() {
    let hazard = SiteHazard { ag: 0.25 * 9.81, f0: 2.5, tc_star: 0.3 };
    let last = |code: &dyn NormPlugin, soil: &str| {
        let action = SeismicAction::from_site(code, SeismicLimitState::LifeSafety, hazard, &soil.into(), 1.0, None, [2.0, 2.0]).expect("spectra");
        action.spectra.map(|spectrum| spectrum.points.last().expect("points").period)
    };
    for (found, expected) in last(&Ntc2018, "C").into_iter().chain(last(&SampleCode, "mud")).zip([4.0, 4.0, 4.0, 3.0, 3.0, 3.0]) {
        close(found, expected, 1.0e-9);
    }
}
