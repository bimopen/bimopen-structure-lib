// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{
    AnalysisModel, FramePushoverSettings, Material, NodeLoad, NonlinearLinkSettings, PDeltaModel, PDeltaSettings, PlasticHingeData, Section, Support,
    UniaxialKind, UniaxialMaterial, V3, cantilever_pushover, fibre_hinge_material, fibre_mesh, fibre_moment_curvature, frame_pushover, plastic_hinge_model,
    plastic_pushover, solve, solve_nonlinear_links,
};
use common::{member, node};

fn fibres() -> Vec<bimopen_structure::SectionFibre> {
    fibre_mesh(&[[-0.15, -0.20], [0.15, -0.20], [0.15, 0.20], [-0.15, 0.20]], 20).expect("fibre mesh")
}

#[test]
fn elastic_cantilever_pushover_matches_tip_flexibility() {
    let material = UniaxialMaterial { kind: UniaxialKind::Elastic, stiffness: 210.0e9, ..Default::default() };
    let result = cantilever_pushover(&fibres(), &material, 0.0, 3.0, 0.3, &[-0.001, 0.0, 0.001]).expect("elastic pushover");
    let inertia = 0.001596;
    let stiffness = 210.0e9 * inertia;
    let point = result[2];
    assert!((point.base_moment - stiffness * 0.001).abs() < 1.0e-6);
    assert!((point.base_shear - point.base_moment / 3.0).abs() < 1.0e-9);
    // Elastic tip displacement: delta = phi L^2 / 3 = 0.001 x 9 / 3 = 0.003 m (= M L^2 / (3 EI)).
    assert!((point.control_displacement - 0.003).abs() < 1.0e-12);
    assert!((point.control_displacement - point.base_moment * 9.0 / (3.0 * stiffness)).abs() < 1.0e-12);
    assert_eq!(point.plastic_hinge_rotation, 0.0);
    assert_eq!(result[0].control_displacement, -point.control_displacement);
}

#[test]
fn bilinear_pushover_adds_base_plastic_hinge_rotation() {
    let material = UniaxialMaterial {
        kind: UniaxialKind::Bilinear,
        yield_deformation: 0.001,
        yield_force: 200.0e6,
        end_deformation: 0.01,
        end_force: 210.0e6,
        ..Default::default()
    };
    let result = cantilever_pushover(&fibres(), &material, 0.0, 3.0, 0.3, &[0.0, 0.005, 0.01]).expect("bilinear pushover");
    // Circolare 2019 [C8.7.2.5] with theta_y = phi_y L / 3. Hand calculation: 0.30 x 0.40 m section, 20 x 20 fibres,
    // outermost fibre centre at y = 0.20 - 0.01 = 0.19 m; first yield at phi_y = eps_y / y = 0.001 / 0.19 = 0.0052632 1/m.
    // phi = 0.005 < phi_y: elastic, theta_p = 0, delta = 0.005 x 3^2 / 3 = 0.015 m.
    assert!(result[1].plastic_hinge_rotation.abs() < 1.0e-12);
    assert!((result[1].control_displacement - 0.015).abs() < 1.0e-12);
    // phi = 0.01: theta_p = (0.01 - 0.0052632) x 0.3 = 0.00142105 rad,
    // delta = 0.0052632 x 9 / 3 + 0.00142105 x (3 - 0.15) = 0.0157895 + 0.0040500 = 0.0198395 m.
    let yielded = result[2];
    let yield_curvature = 0.001 / 0.19;
    assert!((yielded.elastic_curvature - yield_curvature).abs() < 1.0e-12);
    assert!((yielded.plastic_hinge_rotation - (0.01 - yield_curvature) * 0.3).abs() < 1.0e-12);
    assert!((yielded.control_displacement - (yield_curvature * 3.0 + (0.01 - yield_curvature) * 0.3 * 2.85)).abs() < 1.0e-12);
    assert!((yielded.control_displacement - 0.019_839_5).abs() < 1.0e-7);
    assert_eq!(yielded.base_shear, yielded.base_moment / 3.0);
}

#[test]
fn pushover_validates_geometry_and_curvature_order() {
    let material = UniaxialMaterial { kind: UniaxialKind::Elastic, stiffness: 210.0e9, ..Default::default() };
    assert!(cantilever_pushover(&fibres(), &material, 0.0, 3.0, 3.1, &[0.0, 0.001]).is_err());
    assert!(cantilever_pushover(&fibres(), &material, 0.0, 3.0, 0.3, &[0.001, 0.0]).is_err());
}

fn column() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material::steel("Steel"));
    model.sections.push(Section { name: "Constant EI".into(), area: 0.01, iy: 1.0e-4, iz: 1.0e-4, it: 1.0e-4, ..Default::default() });
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 0.0, 3.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    model.node_loads.push(NodeLoad { case: 0, node: 1, force: V3::new(1000.0, 0.0, -1.0e6), moment: V3::ZERO });
    model
}

#[test]
fn frame_pushover_matches_scaled_geometric_series() {
    let model = column();
    let original = model.clone();
    let settings = FramePushoverSettings { control_node: 1, control_dof: 0, maximum_factor: 2.0, steps: 4 };
    let curve = frame_pushover(&model, &settings, &PDeltaSettings { displacement_tolerance: 1.0e-10, ..Default::default() }).expect("frame pushover");
    assert_eq!(curve.len(), 4);
    // NTC 2018 §7.3.4.2: the gravity load P = 1000 kN stays constant, only H = 1 kN grows with the factor.
    // delta_lin = H L^3 / (3 EI) = 1000 x 27 / (3 x 210e9 x 1e-4) = 4.2857e-4 m; theta = P L^2 / (3 EI) = 1e6 x 9 / 6.3e7 = 0.142857.
    // delta(lambda) = lambda delta_lin / (1 - theta); at lambda = 2: 8.5714e-4 / 0.857143 = 1.0000e-3 m
    // (scaling P too would give 8.5714e-4 / (1 - 0.285714) = 1.2000e-3 m, +20 %).
    let linear = 1000.0 * 3.0_f64.powi(3) / (3.0 * 210.0e9 * 1.0e-4);
    let theta = 1.0e6 * 3.0_f64.powi(2) / (3.0 * 210.0e9 * 1.0e-4);
    assert!((curve[3].control_displacement - 1.0e-3).abs() < 1.0e-9, "actual={}", curve[3].control_displacement);
    for point in &curve {
        let expected = point.factor * linear / (1.0 - theta);
        assert!((point.control_displacement - expected).abs() < 1.0e-9, "actual={}, expected={expected}", point.control_displacement);
        assert!(point.iterations > 0);
    }
    assert_eq!(model, original);
}

#[test]
fn frame_pushover_validates_control_and_steps() {
    let model = column();
    assert!(
        frame_pushover(&model, &FramePushoverSettings { control_dof: 6, maximum_factor: 2.0, steps: 10, ..Default::default() }, &Default::default()).is_err()
    );
    assert!(frame_pushover(&model, &FramePushoverSettings { steps: 0, maximum_factor: 2.0, ..Default::default() }, &Default::default()).is_err());
}

fn plastic_column() -> AnalysisModel {
    let mut model = column();
    model.project.uniaxial_materials[0].kind = UniaxialKind::Bilinear;
    model.project.uniaxial_materials[0].yield_deformation = 0.001;
    model.project.uniaxial_materials[0].yield_force = 1000.0;
    model.project.uniaxial_materials[0].end_deformation = 0.003;
    model.project.uniaxial_materials[0].end_force = 1300.0;
    model.project.member_plastic_hinges.insert(0, PlasticHingeData { end: 0, dof: 4, material: 0 });
    model
}

#[test]
fn fibre_hinge_material_matches_elastic_and_post_yield_branches() {
    let source = UniaxialMaterial {
        kind: UniaxialKind::Bilinear,
        yield_deformation: 0.001,
        yield_force: 200.0e6,
        end_deformation: 0.01,
        end_force: 210.0e6,
        ..Default::default()
    };
    let curvatures = [0.0, 0.001, 0.005, 0.01];
    let response = fibre_moment_curvature(&fibres(), &source, 0.0, &curvatures).expect("fibre response");
    let hinge = fibre_hinge_material(&fibres(), &source, 0.0, 0.3, &curvatures).expect("hinge material");
    let initial = (response[1].response.moment - response[0].response.moment) / (response[1].curvature - response[0].curvature) / 0.3;
    let post_yield = (response[3].response.moment - response[2].response.moment) / (response[3].curvature - response[2].curvature) / 0.3;
    assert!((hinge.tangent(0.0).expect("initial tangent") - initial).abs() < 1.0e-6 * initial.abs());
    assert!((hinge.tangent(hinge.end_deformation).expect("post-yield tangent") - post_yield).abs() < 1.0e-6 * post_yield.abs());
    assert!((hinge.response(hinge.end_deformation).expect("end response") - response[3].response.moment).abs() < 1.0e-6);
    assert!(hinge.yield_deformation > 0.0 && hinge.yield_deformation < hinge.end_deformation && hinge.yield_force > 0.0);
    let elastic = UniaxialMaterial { kind: UniaxialKind::Elastic, stiffness: 210.0e9, ..Default::default() };
    assert!(fibre_hinge_material(&fibres(), &elastic, 0.0, 0.3, &curvatures).is_err());
}

#[test]
fn plastic_hinge_preserves_equilibrium_and_increases_tip_displacement() {
    let model = plastic_column();
    let elastic = solve(&model, &Default::default()).expect("elastic column");
    let hinged = plastic_hinge_model(&model).expect("hinged model");
    assert_eq!(hinged.nodes.len(), 3);
    assert!(matches!(hinged.rigid_links[0].kind, bimopen_structure::RigidLinkKind::Partial(_)));
    let result = solve_nonlinear_links(&hinged, &NonlinearLinkSettings::default()).expect("plastic hinge");
    assert!((result.results.reactions[0][4].abs() - 3000.0).abs() < 1.0e-6);
    assert!(result.results.displacements[1][0].abs() > elastic.displacements[1][0].abs());
    assert!(result.iterations > 0);
}

#[test]
fn plastic_pushover_converges_and_validates_hinges() {
    let model = plastic_column();
    let settings = FramePushoverSettings { control_node: 1, control_dof: 0, maximum_factor: 2.0, steps: 4 };
    let curve = plastic_pushover(&model, &settings, &Default::default()).expect("plastic pushover");
    assert_eq!(curve.len(), 4);
    assert!(curve.windows(2).all(|pair| pair[1].control_displacement > pair[0].control_displacement));
    assert!(curve.iter().any(|point| point.iterations > 0));
    let mut invalid = model;
    invalid.project.member_plastic_hinges.get_mut(&0).expect("hinge").dof = 2;
    assert!(plastic_pushover(&invalid, &settings, &Default::default()).is_err());
}

#[test]
fn plastic_pushover_can_include_p_delta() {
    let mut model = plastic_column();
    model.node_loads[0].force.z = -1000.0;
    let settings = FramePushoverSettings { control_node: 1, control_dof: 0, maximum_factor: 1.0, steps: 2 };
    let material = plastic_pushover(&model, &settings, &Default::default()).expect("material pushover");
    let combined =
        plastic_pushover(&model, &settings, &NonlinearLinkSettings { p_delta: Some(PDeltaModel::Frame), displacement_tolerance: 1.0e-8, ..Default::default() })
            .expect("combined pushover");
    assert!(combined[1].control_displacement.abs() > material[1].control_displacement.abs());
    assert!(combined[1].iterations > 0);
}
