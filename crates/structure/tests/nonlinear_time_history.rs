// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{
    AnalysisModel, LinkElement, Material, Member, MemberKind, Node, NonlinearTimeHistorySettings, Section, Support, TimeHistoryInput, UniaxialKind, V3,
    solve_nonlinear_time_history, solve_time_history,
};

fn model(kind: UniaxialKind) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.nodes = vec![
        Node { name: "N1".into(), position: V3::ZERO, support: Support::FIXED, springs: [0.0; 6], mass: [0.0; 6] },
        Node {
            name: "N2".into(),
            position: V3::new(1.0, 0.0, 0.0),
            support: Support { ux: false, uy: true, uz: true, rx: true, ry: true, rz: true },
            springs: [0.0; 6],
            mass: [1000.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        },
    ];
    model.links.push(LinkElement::default());
    model.project.uniaxial_materials[0].kind = kind;
    model.project.uniaxial_materials[0].stiffness = 10_000.0;
    model.project.uniaxial_materials[0].yield_deformation = 0.01;
    model.project.uniaxial_materials[0].yield_force = 100.0;
    model.project.uniaxial_materials[0].end_deformation = 0.03;
    model.project.uniaxial_materials[0].end_force = 160.0;
    model
}

fn input(amplitude: f64) -> TimeHistoryInput {
    TimeHistoryInput {
        time_step: 0.01,
        acceleration: std::array::from_fn(|axis| (0..101).map(|index| if axis == 0 { amplitude * (index as f64 * 0.08).sin() } else { 0.0 }).collect()),
        damping_ratio: Some(0.0),
        mode_count: 1,
    }
}

#[test]
fn nonlinear_modal_history_matches_linear_result_in_elastic_range() {
    let input = input(0.001);
    let linear = solve_time_history(&model(UniaxialKind::Elastic), &input, &Default::default()).expect("linear history");
    let nonlinear =
        solve_nonlinear_time_history(&model(UniaxialKind::Elastic), &input, &Default::default(), &Default::default()).expect("nonlinear elastic history");
    for (actual, expected) in nonlinear.history.samples.iter().zip(&linear.samples) {
        for (actual, expected) in actual.displacements[0].iter().zip(&expected.displacements[0]) {
            for (actual, expected) in actual.iter().zip(expected) {
                assert!((actual - expected).abs() < 1.0e-10, "actual={actual}, expected={expected}");
            }
        }
    }
}

#[test]
fn nonlinear_modal_history_yields_and_commits_link_state() {
    let result = solve_nonlinear_time_history(&model(UniaxialKind::Bilinear), &input(2.0), &NonlinearTimeHistorySettings::default(), &Default::default())
        .expect("nonlinear yielding history");
    assert!(result.iterations.iter().any(|iterations| *iterations > 0));
    let yielded =
        result.link_responses.iter().flat_map(|axis| axis[0].iter()).any(|point| point.response.abs() > 100.0 && point.plastic_deformation.abs() > 0.0);
    assert!(yielded);
    assert!(result.history.samples.iter().all(|sample| sample.displacements[0][1][0].is_finite()));
}

#[test]
fn nonlinear_history_validates_newton_settings() {
    let settings = NonlinearTimeHistorySettings { max_iterations: 0, ..Default::default() };
    assert!(solve_nonlinear_time_history(&model(UniaxialKind::Bilinear), &input(1.0), &settings, &Default::default()).is_err());
}

/// Two-component model: the link (x only, k = 10000 N/m, Fy = 100 N) and a diagonal bar at 45 degrees with
/// EA/L = 20000 / sqrt(2) N/m. Stiffness of the free node (ux, uy):
/// K = [[10000 + 7071, 7071], [7071, 7071]] N/m, so both modes have x and y participation and the
/// y ground acceleration also deforms the x link.
fn coupled_model(kind: UniaxialKind) -> AnalysisModel {
    let mut model = model(kind);
    model.nodes[1].support = Support { ux: false, uy: false, uz: true, rx: true, ry: true, rz: true };
    model.nodes[1].mass = [1000.0, 1000.0, 0.0, 0.0, 0.0, 0.0];
    model.nodes.push(Node { name: "N3".into(), position: V3::new(0.0, -1.0, 0.0), support: Support::FIXED, springs: [0.0; 6], mass: [0.0; 6] });
    model.links[0].materials = [Some(0), None, None, None, None, None];
    model.materials = vec![Material { elastic_modulus: 30.0e9, ..Material::default() }];
    // A = 20000 / 30e9 m2 gives EA = 20000 N; I negligible (bending stiffness ~0.1 N/m).
    model.sections = vec![Section { name: "Bar".into(), area: 20_000.0 / 30.0e9, iy: 1.0e-12, iz: 1.0e-12, it: 1.0e-12, ..Default::default() }];
    model.members = vec![Member {
        name: "M1".into(),
        start: 2,
        end: 1,
        material: 0,
        section: 0,
        kind: MemberKind::Beam,
        releases: [[false; 3]; 2],
        foundation: None,
        source_element: None,
        angle: 0.0,
    }];
    model
}

fn two_component_input(amplitude_x: f64, amplitude_y: f64) -> TimeHistoryInput {
    let wave = |index: usize| (index as f64 * 0.08).sin();
    TimeHistoryInput {
        time_step: 0.01,
        acceleration: [(0..101).map(|index| amplitude_x * wave(index)).collect(), (0..101).map(|index| amplitude_y * wave(index)).collect(), vec![0.0; 101]],
        damping_ratio: Some(0.0),
        mode_count: 2,
    }
}

fn peak_link_force(model: &AnalysisModel, input: &TimeHistoryInput) -> (f64, f64) {
    let result = solve_nonlinear_time_history(model, input, &NonlinearTimeHistorySettings::default(), &Default::default()).expect("coupled history");
    let force = result.link_responses.iter().map(|axis| axis[0][0].response.abs()).fold(0.0, f64::max);
    let plastic = result.link_responses.iter().map(|axis| axis[0][0].plastic_deformation.abs()).fold(0.0, f64::max);
    (force, plastic)
}

#[test]
fn nonlinear_history_applies_components_simultaneously() {
    // NTC 2018 §7.3.5: the components act together. In the elastic range the link force under (ag_x, ag_y)
    // is the sum of the two single-component histories; pick the amplitude so that the combined elastic peak is
    // 1.1 Fy = 110 N while each single component stays below Fy = 100 N. With the bilinear link only the
    // simultaneous excitation may yield it; integrating each component on its own (with its own link state)
    // never reaches Fy and misses the plastic excursion.
    let elastic = coupled_model(UniaxialKind::Elastic);
    let (single_x, _) = peak_link_force(&elastic, &two_component_input(1.0, 0.0));
    let (single_y, _) = peak_link_force(&elastic, &two_component_input(0.0, 1.0));
    // The y component pushes the link in the sign that maximises the combined peak.
    let (combined, sign) = [1.0, -1.0]
        .into_iter()
        .map(|sign| (peak_link_force(&elastic, &two_component_input(1.0, sign)).0, sign))
        .fold((0.0, 1.0), |best, candidate| if candidate.0 > best.0 { candidate } else { best });
    assert!(single_x.max(single_y) < 0.85 * combined, "x={single_x}, y={single_y}, combined={combined}");
    let amplitude = 110.0 / combined;
    let bilinear = coupled_model(UniaxialKind::Bilinear);
    for (x, y) in [(amplitude, 0.0), (0.0, sign * amplitude)] {
        let (force, plastic) = peak_link_force(&bilinear, &two_component_input(x, y));
        assert!(force < 100.0 && plastic == 0.0, "single component: force={force}, plastic={plastic}");
    }
    let (force, plastic) = peak_link_force(&bilinear, &two_component_input(amplitude, sign * amplitude));
    assert!(force > 100.0 && plastic > 0.0, "simultaneous components: force={force}, plastic={plastic}");
    let result = solve_nonlinear_time_history(&bilinear, &two_component_input(amplitude, sign * amplitude), &Default::default(), &Default::default())
        .expect("coupled history");
    for sample in &result.history.samples {
        assert_eq!(sample.displacements[0], sample.displacements[1]);
        assert_eq!(sample.displacements[0], sample.displacements[2]);
    }
}
