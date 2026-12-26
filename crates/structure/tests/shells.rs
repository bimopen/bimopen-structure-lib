// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{
    AnalysisModel, ElasticFoundation, Material, NodeLoad, Shell, ShellEdgeLoad, ShellThermalLoad, Support, SurfaceLoad, V3, shell_forces_from_displacements,
    solve,
};
use common::{close, node};

#[test]
fn triangular_membrane_matches_plane_stress_constitutive_law() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: 30.0e9, ..Material::default() });
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [1.0, 0.0, 0.0], Support { uy: true, uz: true, rx: true, ry: true, rz: true, ..Support::FREE });
    node(&mut model, [0.0, 1.0, 0.0], Support::FIXED);
    model.shells.push(Shell { name: "Triangle".into(), nodes: vec![0, 1, 2], material: 0, thickness: 0.20, foundation: None });
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(1_000.0, 0.0, 0.0), moment: V3::ZERO });
    let results = solve(&model, &Default::default()).expect("stable membrane");
    close(results.reactions[0][0] + results.reactions[2][0], -1_000.0, 0.001);
    let strain = results.displacements[1][0];
    let expected = model.materials[0].elastic_modulus * 0.20 / (1.0 - model.materials[0].poisson.powi(2)) * strain;
    close(results.shells[0].membrane_forces[0], expected, 0.001);
    close(results.shells[0].membrane_forces[1], model.materials[0].poisson * expected, 0.001);
    assert!(results.shells[0].membrane_forces[2].abs() < 1.0e-6);
}

#[test]
fn quadrilateral_membrane_matches_isoparametric_constitutive_law() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: 30.0e9, ..Material::default() });
    let restrained = Support { uy: true, uz: true, rx: true, ry: true, rz: true, ..Support::FREE };
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [2.0, 0.0, 0.0], restrained);
    node(&mut model, [2.0, 1.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 1.0, 0.0], Support::FIXED);
    model.shells.push(Shell { name: "Rectangle".into(), nodes: vec![0, 1, 2, 3], material: 0, thickness: 0.20, foundation: None });
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(1_000.0, 0.0, 0.0), moment: V3::ZERO });
    let results = solve(&model, &bimopen_structure::Settings { tolerance: 1.0e-12, ..Default::default() }).expect("stable Q4 membrane");
    let total_reaction = results.reactions.iter().map(|reaction| reaction[0]).sum::<f64>();
    close(total_reaction, -1_000.0, 0.001);
    let strain = results.displacements[1][0] / 4.0;
    let expected = model.materials[0].elastic_modulus * 0.20 * strain;
    close(results.shells[0].membrane_forces[0], expected, 0.001);
    assert!(results.shells[0].membrane_forces[1].abs() < 1.0e-6);
    close(results.shells[0].membrane_forces[2], -expected, 0.001);
}

#[test]
fn triangular_plate_shear_follows_mindlin_constitutive_law() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: 30.0e9, ..Material::default() });
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [1.0, 0.0, 0.0], Support { ux: true, uy: true, rx: true, ry: true, rz: true, ..Support::FREE });
    node(&mut model, [0.0, 1.0, 0.0], Support::FIXED);
    model.shells.push(Shell { name: "Plate".into(), nodes: vec![0, 1, 2], material: 0, thickness: 0.20, foundation: None });
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(0.0, 0.0, -1_000.0), moment: V3::ZERO });
    let results = solve(&model, &Default::default()).expect("stable T3 plate");
    let expected = model.materials[0].shear_modulus() * 0.20 * results.displacements[1][2] * 5.0 / 6.0;
    close(results.shells[0].transverse_shear[0], expected, 0.001);
    assert!(results.shells[0].plate_moments.iter().all(|value| value.abs() < 1.0e-6));
}

#[test]
fn surface_pressure_is_shared_by_triangle_nodes() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: 30.0e9, ..Material::default() });
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [1.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 1.0, 0.0], Support::FIXED);
    model.shells.push(Shell { name: "Plate".into(), nodes: vec![0, 1, 2], material: 0, thickness: 0.20, foundation: None });
    model.surface_loads.push(SurfaceLoad { case: 0, shell: 0, pressure: -1_000.0, ..Default::default() });
    let results = solve(&model, &Default::default()).expect("pressure-loaded plate");
    for node in 0..3 {
        close(results.reactions[node][2], 1_000.0 / 6.0, 0.001);
    }
}

#[test]
fn quadrilateral_plate_shear_follows_mindlin_constitutive_law() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: 30.0e9, ..Material::default() });
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [2.0, 0.0, 0.0], Support { ux: true, uy: true, rx: true, ry: true, rz: true, ..Support::FREE });
    node(&mut model, [2.0, 1.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 1.0, 0.0], Support::FIXED);
    model.shells.push(Shell { name: "Q4 plate".into(), nodes: vec![0, 1, 2, 3], material: 0, thickness: 0.20, foundation: None });
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(0.0, 0.0, -1_000.0), moment: V3::ZERO });
    let results = solve(&model, &Default::default()).expect("stable Q4 plate");
    let expected = model.materials[0].shear_modulus() * 0.20 * results.displacements[1][2] / 4.0 * 5.0 / 6.0;
    close(results.shells[0].transverse_shear[0], expected, 0.001);
    close(results.shells[0].transverse_shear[1], -2.0 * expected, 0.001);
    assert!(results.shells[0].plate_moments.iter().all(|value| value.abs() < 1.0e-6));
}

#[test]
fn shell_self_weight_uses_area_thickness_and_density() {
    let mut model = AnalysisModel::default();
    model.materials.push(Material { elastic_modulus: 30.0e9, density: 2500.0, ..Material::default() });
    model.load_cases[0].self_weight_factor = 1.0;
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [1.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 1.0, 0.0], Support::FIXED);
    model.shells.push(Shell { name: "Plate".into(), nodes: vec![0, 1, 2], material: 0, thickness: 0.20, foundation: None });
    let results = solve(&model, &Default::default()).expect("self-weight shell");
    let expected = 9.81 * 2500.0 * 0.20 * 0.50 / 3.0;
    for node in 0..3 {
        close(results.reactions[node][2], expected, 0.001);
    }
}

#[test]
fn uniform_shell_temperature_is_removed_from_recovered_forces() {
    let mut model = AnalysisModel::default();
    model.materials.push(Material { elastic_modulus: 30.0e9, ..Material::default() });
    model.load_cases[0].self_weight_factor = 0.0;
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [1.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 1.0, 0.0], Support::FIXED);
    model.shells.push(Shell { name: "Plate".into(), nodes: vec![0, 1, 2], material: 0, thickness: 0.20, foundation: None });
    model.shell_thermal_loads.push(ShellThermalLoad { case: 0, shell: 0, uniform: 10.0 });
    let results = solve(&model, &Default::default()).expect("thermal shell");
    let expected = -model.materials[0].elastic_modulus * 0.20 * model.materials[0].thermal_expansion * 10.0;
    close(results.shells[0].membrane_forces[0], expected, 0.001);
    close(results.shells[0].membrane_forces[1], expected, 0.001);
    assert!(results.shells[0].membrane_forces[2].abs() < 1.0e-6);
}

#[test]
fn shell_winkler_foundation_has_expected_settlement() {
    let mut model = AnalysisModel::default();
    model.materials.push(Material { elastic_modulus: 30.0e9, ..Material::default() });
    model.load_cases[0].self_weight_factor = 0.0;
    let support = Support { ux: true, uy: true, rx: true, ry: true, rz: true, ..Support::FREE };
    node(&mut model, [0.0, 0.0, 0.0], support);
    node(&mut model, [1.0, 0.0, 0.0], support);
    node(&mut model, [0.0, 1.0, 0.0], support);
    model.shells.push(Shell {
        name: "Raft".into(),
        nodes: vec![0, 1, 2],
        material: 0,
        thickness: 0.20,
        foundation: Some(ElasticFoundation { normal_modulus: 2.0e6, tangent_modulus: 0.0, contact_width: 1.0, contact_height: 0.0, ..Default::default() }),
    });
    model.surface_loads.push(SurfaceLoad { case: 0, shell: 0, pressure: -1_000.0, ..Default::default() });
    let results = solve(&model, &Default::default()).expect("shell on elastic soil");
    for node in 0..3 {
        close(results.displacements[node][2], -0.0005, 0.001);
    }
    close(results.shells[0].soil_pressure[2], 1_000.0, 0.001);
}

#[test]
fn shell_soil_pressure_uses_all_three_local_displacements() {
    let mut model = AnalysisModel::default();
    model.materials.push(Material { elastic_modulus: 30.0e9, ..Material::default() });
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [1.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 1.0, 0.0], Support::FIXED);
    model.shells.push(Shell {
        name: "Raft".into(),
        nodes: vec![0, 1, 2],
        material: 0,
        thickness: 0.20,
        foundation: Some(ElasticFoundation { normal_modulus: 2.0e6, tangent_modulus: 500.0, contact_width: 1.0, contact_height: 0.0, ..Default::default() }),
    });
    let displacement = vec![[0.001, -0.002, -0.0005, 0.0, 0.0, 0.0]; 3];
    let result = shell_forces_from_displacements(&model, &displacement).expect("prescribed shell displacement");
    close(result[0].soil_pressure[0], -0.5, 1.0e-12);
    close(result[0].soil_pressure[1], 1.0, 1.0e-12);
    close(result[0].soil_pressure[2], 1_000.0, 1.0e-12);
}

fn edge_load_model(local: bool) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.materials.push(Material { elastic_modulus: 30.0e9, ..Material::default() });
    model.load_cases[0].self_weight_factor = 0.0;
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [1.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 1.0, 0.0], Support::FIXED);
    model.shells.push(Shell { name: "Plate".into(), nodes: vec![0, 1, 2], material: 0, thickness: 0.20, foundation: None });
    model.shell_edge_loads.push(ShellEdgeLoad {
        case: 0,
        shell: 0,
        edge: 0,
        global_start: if local { V3::ZERO } else { V3::new(0.0, 0.0, -12_000.0) },
        global_end: V3::ZERO,
        local_start: if local { V3::new(0.0, 0.0, -12_000.0) } else { V3::ZERO },
        local_end: Some(V3::ZERO),
    });
    model
}

#[test]
fn global_shell_edge_load_is_shared_by_edge_nodes() {
    let model = edge_load_model(false);
    let results = solve(&model, &Default::default()).expect("global edge load");
    close(results.reactions[0][2], 4_000.0, 0.001);
    close(results.reactions[1][2], 2_000.0, 0.001);
}

#[test]
fn local_shell_edge_load_is_shared_by_edge_nodes() {
    let model = edge_load_model(true);
    let results = solve(&model, &Default::default()).expect("local edge load");
    close(results.reactions[0][2], 4_000.0, 0.001);
    close(results.reactions[1][2], 2_000.0, 0.001);
}

#[test]
fn triangular_edge_load_uses_the_selected_edge() {
    let mut model = edge_load_model(false);
    model.shell_edge_loads[0].edge = 1;
    let results = solve(&model, &Default::default()).expect("second triangular edge");
    assert!(results.reactions[0][2].abs() < 1.0e-8);
    close(results.reactions[1][2], 4_000.0 * 2.0_f64.sqrt(), 0.001);
    close(results.reactions[2][2], 2_000.0 * 2.0_f64.sqrt(), 0.001);
}

#[test]
fn quadrilateral_edge_load_uses_the_selected_edge() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: 30.0e9, ..Material::default() });
    for position in [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]] {
        node(&mut model, position, Support::FIXED);
    }
    model.shells.push(Shell { name: "Q4".into(), nodes: vec![0, 1, 2, 3], material: 0, thickness: 0.2, foundation: None });
    model.shell_edge_loads.push(ShellEdgeLoad {
        case: 0,
        shell: 0,
        edge: 2,
        global_start: V3::new(0.0, 0.0, -12_000.0),
        global_end: V3::ZERO,
        local_start: V3::ZERO,
        local_end: Some(V3::ZERO),
    });
    let results = solve(&model, &Default::default()).expect("third quadrilateral edge");
    assert!(results.reactions[0][2].abs() < 1.0e-8 && results.reactions[1][2].abs() < 1.0e-8);
    close(results.reactions[2][2], 4_000.0, 0.001);
    close(results.reactions[3][2], 2_000.0, 0.001);
}

#[test]
fn shell_edge_supports_restrain_only_the_two_edge_nodes() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: 30.0e9, ..Material::default() });
    for position in [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
        node(&mut model, position, Support::FREE);
    }
    model.shells.push(Shell { name: "Plate".into(), nodes: vec![0, 1, 2], material: 0, thickness: 0.20, foundation: None });
    let lateral = Support { uy: true, uz: true, rx: true, ry: true, rz: true, ..Support::FREE };
    model.shell_supports.push(bimopen_structure::ShellSupport { shell: 0, edge: Some(0), support: lateral });
    model.shell_supports.push(bimopen_structure::ShellSupport { shell: 0, edge: Some(2), support: Support::FIXED });
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(1_000.0, 0.0, 0.0), moment: V3::ZERO });
    let results = solve(&model, &Default::default()).expect("shell edge supports");
    close(results.reactions[0][0] + results.reactions[2][0], -1_000.0, 0.001);
    assert_eq!(results.reactions[1][0], 0.0);
    assert!(results.displacements[1][0].abs() > 0.0);
    for node in 0..3 {
        assert_eq!(results.displacements[node][1], 0.0);
        assert_eq!(results.displacements[node][2], 0.0);
    }
}

#[test]
fn whole_shell_support_replaces_nodal_restraints() {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: 30.0e9, ..Material::default() });
    for position in [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
        node(&mut model, position, Support::FREE);
    }
    model.shells.push(Shell { name: "Plate".into(), nodes: vec![0, 1, 2], material: 0, thickness: 0.20, foundation: None });
    model.shell_supports.push(bimopen_structure::ShellSupport { shell: 0, edge: None, support: Support::FIXED });
    model.surface_loads.push(SurfaceLoad { case: 0, shell: 0, pressure: -1_000.0, ..Default::default() });
    let results = solve(&model, &Default::default()).expect("whole shell support");
    for node in 0..3 {
        close(results.reactions[node][2], 1_000.0 / 6.0, 0.001);
    }
}

#[test]
fn triangular_shell_reproduces_linear_displacement_fields() {
    let mut model = AnalysisModel::default();
    model.materials.push(Material { elastic_modulus: 30.0e9, ..Material::default() });
    for position in [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
        node(&mut model, position, Support::FIXED);
    }
    model.shells.push(Shell { name: "T3".into(), nodes: vec![0, 1, 2], material: 0, thickness: 0.2, foundation: None });
    let displacements: Vec<[f64; 6]> = model
        .nodes
        .iter()
        .map(|node| {
            let (x, y) = (node.position.x, node.position.y);
            [2.0 * x + 3.0 * y, -x + 4.0 * y, 2.0 * x + 3.0 * y, 0.0, 0.0, 0.0]
        })
        .collect();
    let result = shell_forces_from_displacements(&model, &displacements).expect("linear T3 field")[0].clone();
    let factor = model.materials[0].elastic_modulus * 0.2;
    close(result.membrane_forces[0], 2.0 * factor, 1.0e-10);
    close(result.membrane_forces[1], 4.0 * factor, 1.0e-10);
    close(result.membrane_forces[2], 2.0 * model.materials[0].shear_modulus() * 0.2, 1.0e-10);
    let shear = model.materials[0].shear_modulus() * 0.2 * 5.0 / 6.0;
    close(result.transverse_shear[0], 2.0 * shear, 1.0e-10);
    close(result.transverse_shear[1], 3.0 * shear, 1.0e-10);
    assert!(result.plate_moments.iter().all(|value| value.abs() < 1.0e-6));
}
