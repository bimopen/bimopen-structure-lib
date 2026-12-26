// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{SectionFibre, UniaxialKind, UniaxialMaterial, fibre_mesh, fibre_moment_curvature, fibre_response};

fn rectangle() -> Vec<SectionFibre> {
    fibre_mesh(&[[-0.15, -0.20], [0.15, -0.20], [0.15, 0.20], [-0.15, 0.20]], 20).expect("rectangular fibre mesh")
}

fn elastic() -> UniaxialMaterial {
    UniaxialMaterial { kind: UniaxialKind::Elastic, stiffness: 210.0e9, ..Default::default() }
}

#[test]
fn elastic_rectangular_fibres_match_area_axial_strain_and_ei_curvature() {
    let fibres = rectangle();
    assert_eq!(fibres.len(), 400);
    assert!((fibres.iter().map(|fibre| fibre.area).sum::<f64>() - 0.12).abs() < 1.0e-12);
    let bending = fibre_moment_curvature(&fibres, &elastic(), 0.0, &[0.001]).expect("elastic bending");
    assert!((bending[0].response.axial_tension).abs() < 1.0e-6);
    let discrete_inertia = fibres.iter().map(|fibre| fibre.area * fibre.position[1].powi(2)).sum::<f64>();
    let expected_moment = 210.0e9 * discrete_inertia * 0.001;
    assert!((bending[0].response.moment - expected_moment).abs() < 1.0e-6, "moment={}, axial_strain={}", bending[0].response.moment, bending[0].axial_strain);
    assert!((bending[0].response.moment - 336_000.0).abs() / 336_000.0 < 0.003);
    assert!(bending[0].axial_strain.abs() < 1.0e-14);
    let axial = fibre_moment_curvature(&fibres, &elastic(), 100_000.0, &[0.0]).expect("elastic axial");
    assert!((axial[0].response.axial_tension - 100_000.0).abs() < 1.0e-5);
    assert!((axial[0].axial_strain - 100_000.0 / (210.0e9 * 0.12)).abs() < 1.0e-14);
    assert!(axial[0].response.moment.abs() < 1.0e-6);
}

#[test]
fn bilinear_fibres_soften_after_the_yield_strain() {
    let material = UniaxialMaterial {
        kind: UniaxialKind::Bilinear,
        yield_deformation: 0.001,
        yield_force: 200.0e6,
        end_deformation: 0.01,
        end_force: 210.0e6,
        ..Default::default()
    };
    let points = fibre_moment_curvature(&rectangle(), &material, 0.0, &[0.005, 0.01]).expect("bilinear bending");
    assert!((points[0].response.moment - 1_596_000.0).abs() < 1.0e-5, "moment={}", points[0].response.moment);
    assert!(points[1].response.maximum_strain > material.yield_deformation);
    assert!(points[1].response.moment > points[0].response.moment);
    assert!(points[1].response.moment < 3_200_000.0);
    let direct = fibre_response(&rectangle(), &material, points[1].axial_strain, 0.01).expect("direct response");
    assert_eq!(direct, points[1].response);
}

#[test]
fn fibre_mesh_and_material_data_are_validated() {
    assert!(fibre_mesh(&[[0.0, 0.0], [1.0, 0.0]], 20).is_err());
    let mut material = elastic();
    material.kind = UniaxialKind::Bilinear;
    material.yield_deformation = 0.01;
    material.end_deformation = 0.01;
    assert!(fibre_response(&rectangle(), &material, 0.0, 0.001).is_err());
}
