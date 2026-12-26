// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/code.rs"]
mod code;
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{
    AnalysisModel, Material, NodeLoad, ResponseSpectrum, Section, SeismicDirection, SpectrumPoint, StaticSeismicInput, Support, solve_static_seismic,
};
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use code::Irregular;
use common::{close, member, node};

#[test]
fn static_seismic_matches_base_shear_and_height_distribution() {
    let mut model = AnalysisModel::default();
    model.materials.push(Material::concrete("Concrete"));
    model.sections.push(Section { name: "A".into(), area: 0.01, iy: 1.0e-4, iz: 1.0e-4, it: 1.0e-4, ..Default::default() });
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 0.0, 3.0], Support::PINNED);
    node(&mut model, [0.0, 0.0, 6.0], Support::PINNED);
    member(&mut model, 0, 1, 0);
    member(&mut model, 1, 2, 0);
    model.nodes[2].mass[0] = 100.0;
    let spectrum = ResponseSpectrum {
        points: vec![SpectrumPoint { period: 1.0, pseudo_acceleration: 10.0 }, SpectrumPoint { period: 2.0, pseudo_acceleration: 10.0 }],
        damping_ratio: 0.05,
    };
    let input = StaticSeismicInput {
        case: 0,
        weight_case: 0,
        direction: SeismicDirection::X,
        period: Some(1.0),
        characteristic_period: Some(1.0),
        lambda: None,
        spectrum,
    };
    // An invented code with λ = 0.9, that shares the force by the weights: 37.5, 75 and 137.5 kg of 250.
    let sample = solve_static_seismic(&model, &input, &SampleCode).expect("sample code");
    assert!((sample.base_shear - 2250.0).abs() < 1.0e-8);
    for (load, mass) in sample.nodal_loads.iter().zip([37.5, 75.0, 137.5]) {
        assert!((load.force.x - 9.0 * mass).abs() < 1.0e-8, "{}", load.force.x);
    }
    let given = solve_static_seismic(&model, &StaticSeismicInput { lambda: Some(0.85), ..input.clone() }, &SampleCode).expect("λ given");
    assert_eq!(given.lambda, 0.85);
    // Two storeys (z = 3 m and 6 m above the base): NTC 2018 §7.3.3.2 gives λ = 1.0 because the
    // building does not have three storeys, even with T1 = 1.0 s < 2·TC = 2.0 s.
    // W = 9.81·(2 bars · 2500 kg/m³ · 0.01 m² · 3 m + 100 kg) = 9.81·250 = 2452.5 N.
    // Fh = Sd·W·λ/g = 10 · 2452.5 · 1.0 / 9.81 = 2500 N.
    let result = solve_static_seismic(&model, &input, &Ntc2018).expect("NTC static seismic result");
    assert!((result.total_weight - 2452.5).abs() < 1.0e-8);
    assert!((result.base_shear - 2500.0).abs() < 1.0e-8);
    assert_eq!(result.lambda, 1.0);
    assert_eq!(result.nodal_loads.len(), 3);
    assert_eq!(result.nodal_loads[0].force.x, 0.0);
    // Eq. 7.3.7: each 75 kg bar gives half its mass to each end, so m1 = 75 kg at z = 3 m and
    // m2 = 37.5 + 100 = 137.5 kg at z = 6 m; Σz·m = 3·75 + 6·137.5 = 225 + 825 = 1050 kg·m.
    assert!((result.nodal_loads[1].force.x - 2500.0 * 225.0 / 1050.0).abs() < 1.0e-8);
    assert!((result.nodal_loads[2].force.x - 2500.0 * 825.0 / 1050.0).abs() < 1.0e-8);
    assert!((result.nodal_loads.iter().map(|load| load.force.x).sum::<f64>() - 2500.0).abs() < 1.0e-8);
}

fn spectrum_10() -> ResponseSpectrum {
    ResponseSpectrum {
        points: vec![SpectrumPoint { period: 1.0, pseudo_acceleration: 10.0 }, SpectrumPoint { period: 2.0, pseudo_acceleration: 10.0 }],
        damping_ratio: 0.05,
    }
}

/// A plane frame of `storeys` storeys 3 m high and 4 m wide; each column has a node at mid-height.
fn frame(storeys: usize) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.materials.push(Material::concrete("Concrete"));
    model.sections.push(Section { name: "A".into(), area: 0.01, iy: 1.0e-4, iz: 1.0e-4, it: 1.0e-4, ..Default::default() });
    for x in [0.0, 4.0] {
        node(&mut model, [x, 0.0, 0.0], Support::FIXED);
    }
    for storey in 1..=storeys {
        let z = 3.0 * storey as f64;
        let below = model.nodes.len() - 2;
        let middle = [node(&mut model, [0.0, 0.0, z - 1.5], Support::FREE), node(&mut model, [4.0, 0.0, z - 1.5], Support::FREE)];
        let top = [node(&mut model, [0.0, 0.0, z], Support::FREE), node(&mut model, [4.0, 0.0, z], Support::FREE)];
        for column in 0..2 {
            member(&mut model, below + column, middle[column], 0);
            member(&mut model, middle[column], top[column], 0);
        }
        member(&mut model, top[0], top[1], 0);
    }
    model
}

fn frame_input(direction: SeismicDirection) -> StaticSeismicInput {
    StaticSeismicInput { case: 0, weight_case: 0, direction, period: Some(1.0), characteristic_period: Some(1.0), lambda: None, spectrum: spectrum_10() }
}

/// Without a period: that of the mode with the greatest mass along the direction, with the masses of the weight case (§7.3.3.2).
#[test]
fn the_period_is_that_of_the_main_mode_of_the_direction() {
    let mut model = AnalysisModel::default();
    model.materials.push(Material { elastic_modulus: 30.0e9, density: 0.0, ..Material::concrete("Massless") });
    model.sections.push(Section { name: "A".into(), area: 0.01, iy: 1.0e-4, iz: 1.0e-4, it: 1.0e-4, ..Default::default() });
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 0.0, 3.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    let input = |direction| StaticSeismicInput { period: None, ..frame_input(direction) };
    // Cantilever: k = 3EI/h³ = 3·30e9·1e-4/27 = 333333 N/m, T = 2π·√(m/k): 0.34414 s with 1 t along x, 0.68829 s with 4 t
    // along y, which is the first mode.
    model.nodes[1].mass = [1000.0, 4000.0, 0.0, 0.0, 0.0, 0.0];
    let period = |mass: f64| 2.0 * std::f64::consts::PI * (mass * 27.0 / 9.0e6).sqrt();
    let along = |model: &AnalysisModel, direction| solve_static_seismic(model, &input(direction), &Ntc2018).expect("period from the modes").period;
    close(along(&model, SeismicDirection::Y), period(4000.0), 1.0e-6);
    close(along(&model, SeismicDirection::X), period(1000.0), 1.0e-6);
    // 19.62 kN hung at the top are 2 t more.
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(0.0, 0.0, -19_620.0), moment: V3::ZERO });
    close(along(&model, SeismicDirection::X), period(3000.0), 1.0e-6);
}

#[test]
fn lambda_counts_storeys_not_node_elevations() {
    // Two-storey frame with mid-height column nodes: node elevations 0, 1.5, 3, 4.5, 6 m (five
    // distinct values) but only two storeys (beams at 3 m and 6 m), so NTC 2018 §7.3.3.2 gives λ = 1.0.
    // Masses: every bar is 2500 kg/m³ · 0.01 m² = 25 kg/m; columns 4 · 2 · 1.5 m · 25 = 300 kg, beams 2 · 4 m · 25 = 200 kg.
    // W = 9.81 · 500 = 4905 N; Fh = Sd·W·λ/g = 10 · 4905 · 1.0 / 9.81 = 5000 N.
    let two = solve_static_seismic(&frame(2), &frame_input(SeismicDirection::X), &Ntc2018).expect("two-storey frame");
    assert!((two.total_weight - 4905.0).abs() < 1.0e-8);
    assert!((two.base_shear - 5000.0).abs() < 1.0e-8, "{}", two.base_shear);
    // Three storeys with T1 = 1.0 s < 2·TC = 2.0 s: λ = 0.85.
    // W = 9.81 · (6 · 2 · 1.5 · 25 + 3 · 4 · 25) = 9.81 · 750 = 7357.5 N; Fh = 10 · 750 · 0.85 = 6375 N.
    let three = solve_static_seismic(&frame(3), &frame_input(SeismicDirection::X), &Ntc2018).expect("three-storey frame");
    assert!((three.total_weight - 7357.5).abs() < 1.0e-8);
    assert!((three.base_shear - 6375.0).abs() < 1.0e-8, "{}", three.base_shear);
}

#[test]
fn vertical_static_action_follows_the_weights() {
    // Direction Z: the forces are proportional to the nodal masses, not to z·m.
    // Two-storey frame, Fh = 5000 N (see above), total mass 500 kg. Top-storey corner node: half of a
    // 1.5 m column (18.75 kg) + half of the 4 m beam (50 kg) = 68.75 kg → Fz = 5000 · 68.75 / 500 = 687.5 N.
    let result = solve_static_seismic(&frame(2), &frame_input(SeismicDirection::Z), &Ntc2018).expect("vertical");
    let top = 8;
    assert!((result.nodal_loads[top].force.z - 687.5).abs() < 1.0e-8, "{}", result.nodal_loads[top].force.z);
    assert!((result.nodal_loads.iter().map(|load| load.force.z).sum::<f64>() - 5000.0).abs() < 1.0e-8);
    assert_eq!(result.nodal_loads[top].force.x, 0.0);
}

/// Three storeys at T1 < 2·TC: λ = 0.85 along X, 1 along Z, where no code is asked for it.
#[test]
fn the_vertical_action_takes_the_whole_mass() {
    let run = |direction| solve_static_seismic(&frame(3), &frame_input(direction), &Ntc2018).expect("frame");
    assert_eq!((run(SeismicDirection::X).lambda, run(SeismicDirection::Z).lambda), (0.85, 1.0));
    // m = 750 kg (see above): F = 750 · 10 N.
    assert!((run(SeismicDirection::Z).base_shear - 7500.0).abs() < 1.0e-8);
    let silent = Irregular(None);
    let alone = solve_static_seismic(&frame(3), &frame_input(SeismicDirection::Z), &silent).expect("silent code");
    assert_eq!(alone.lambda, 1.0);
    // Along X nobody says λ and, where the project gives it, how the force goes with the height.
    for (lambda, missing) in [(None, "lambda"), (Some(1.0), "height")] {
        let input = StaticSeismicInput { lambda, ..frame_input(SeismicDirection::X) };
        let refusal = solve_static_seismic(&frame(3), &input, &silent).expect_err("silent code").message();
        assert!(refusal.contains(missing), "{refusal}");
    }
}
