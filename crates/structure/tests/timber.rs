// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/material.rs"]
mod material;

use bimopen_structure::{
    LoadDuration, TimberBeamSection, TimberColumnSection, TimberColumnType, TimberCombinedDemand, TimberCombinedSection, TimberDemand, TimberMaterial,
    TimberSection, TimberSectionShape, TimberServiceClass, TimberServiceabilityInput, TimberShearDemand, TimberShearSection, check_timber_beam_stability,
    check_timber_column, check_timber_combined, check_timber_section, check_timber_serviceability, check_timber_shear_torsion,
};
use bimopen_structure_norm_api::TimberRules;
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn kmod_table_matches_service_classes_and_durations() {
    for (service, values) in [
        (TimberServiceClass::Class1, [0.6, 0.7, 0.8, 0.9, 1.1]),
        (TimberServiceClass::Class2, [0.6, 0.7, 0.8, 0.9, 1.1]),
        (TimberServiceClass::Class3, [0.5, 0.55, 0.65, 0.7, 0.9]),
    ] {
        for (duration, expected) in [
            (LoadDuration::Permanent, values[0]),
            (LoadDuration::Long, values[1]),
            (LoadDuration::Medium, values[2]),
            (LoadDuration::Short, values[3]),
            (LoadDuration::Instantaneous, values[4]),
        ] {
            assert_eq!(Ntc2018.timber_strength_factor(&service.id(), &duration.id()), Ok(expected));
        }
    }
}

#[test]
fn timber_tension_capacity_matches_hand_calculation() {
    let material = TimberMaterial::of(&material::data());
    let section = TimberSection::default();
    let check = check_timber_section(
        &section,
        &material,
        TimberServiceClass::Class1,
        LoadDuration::Permanent,
        TimberDemand { axial: 200_000.0, moment: 0.0 },
        &Ntc2018,
    )
    .expect("valid tension check");
    let capacity = 0.6 * material.tension_strength / material.safety_factor * section.area;
    assert!((check.tension_capacity - capacity).abs() < 1.0e-6);
    assert!((check.tension_utilization - 200_000.0 / capacity).abs() < 1.0e-12);
    assert!(check.satisfied);
}

#[test]
fn timber_compression_capacity_matches_hand_calculation() {
    let material = TimberMaterial::of(&material::data());
    let section = TimberSection::default();
    let check =
        check_timber_section(&section, &material, TimberServiceClass::Class2, LoadDuration::Long, TimberDemand { axial: -300_000.0, moment: 0.0 }, &Ntc2018)
            .expect("valid compression check");
    let capacity = 0.7 * material.compression_strength / material.safety_factor * section.area;
    assert!((check.compression_capacity - capacity).abs() < 1.0e-6);
    assert!((check.compression_utilization - 300_000.0 / capacity).abs() < 1.0e-12);
    assert!(!check.satisfied);
}

#[test]
fn timber_bending_capacity_matches_hand_calculation() {
    let material = TimberMaterial::of(&material::data());
    let section = TimberSection::default();
    let check =
        check_timber_section(&section, &material, TimberServiceClass::Class3, LoadDuration::Medium, TimberDemand { axial: 0.0, moment: 10_000.0 }, &Ntc2018)
            .expect("valid bending check");
    let capacity = 0.65 * material.bending_strength / material.safety_factor * section.section_modulus;
    assert!((check.moment_capacity - capacity).abs() < 1.0e-8);
    assert!((check.moment_utilization - 10_000.0 / capacity).abs() < 1.0e-12);
    assert!(check.satisfied);
}

fn combined_demand(axial_ratio: f64, moment_y_ratio: f64, moment_z_ratio: f64) -> TimberCombinedDemand {
    let material = TimberMaterial::of(&material::data());
    let section = TimberCombinedSection::default();
    let design_factor = 0.6 / material.safety_factor;
    TimberCombinedDemand {
        axial: axial_ratio * design_factor * if axial_ratio >= 0.0 { material.tension_strength } else { material.compression_strength } * section.area,
        moment_y: moment_y_ratio * design_factor * material.bending_strength * section.section_modulus_y,
        moment_z: moment_z_ratio * design_factor * material.bending_strength_z * section.section_modulus_z,
    }
}

#[test]
fn biaxial_bending_uses_km_on_opposite_axes() {
    let check = check_timber_combined(
        &TimberCombinedSection::default(),
        &TimberMaterial::of(&material::data()),
        TimberServiceClass::Class1,
        LoadDuration::Permanent,
        TimberSectionShape::Rectangular,
        combined_demand(0.0, 0.4, 0.5),
        &Ntc2018,
    )
    .expect("valid biaxial bending");
    assert!((check.interaction_y - (0.4 + 0.7 * 0.5)).abs() < 1.0e-12);
    assert!((check.interaction_z - (0.7 * 0.4 + 0.5)).abs() < 1.0e-12);
    assert!(check.satisfied);
}

#[test]
fn tension_bending_interaction_is_linear_in_axial() {
    let check = check_timber_combined(
        &TimberCombinedSection::default(),
        &TimberMaterial::of(&material::data()),
        TimberServiceClass::Class1,
        LoadDuration::Permanent,
        TimberSectionShape::Rectangular,
        combined_demand(0.2, 0.3, 0.4),
        &Ntc2018,
    )
    .expect("valid tension and bending");
    assert!((check.axial_interaction - 0.2).abs() < 1.0e-12);
    assert!((check.interaction_y - (0.2 + 0.3 + 0.7 * 0.4)).abs() < 1.0e-12);
    assert!((check.interaction_z - (0.2 + 0.7 * 0.3 + 0.4)).abs() < 1.0e-12);
}

#[test]
fn compression_bending_interaction_squares_axial_utilization() {
    let check = check_timber_combined(
        &TimberCombinedSection::default(),
        &TimberMaterial::of(&material::data()),
        TimberServiceClass::Class1,
        LoadDuration::Permanent,
        TimberSectionShape::Rectangular,
        combined_demand(-0.5, 0.3, 0.4),
        &Ntc2018,
    )
    .expect("valid compression and bending");
    assert!((check.axial_utilization - 0.5).abs() < 1.0e-12);
    assert!((check.axial_interaction - 0.25).abs() < 1.0e-12);
    assert!((check.interaction_y - (0.25 + 0.3 + 0.7 * 0.4)).abs() < 1.0e-12);
    assert!((check.interaction_z - (0.25 + 0.7 * 0.3 + 0.4)).abs() < 1.0e-12);
}

#[test]
fn other_shapes_and_invalid_combined_data_are_checked() {
    let check = check_timber_combined(
        &TimberCombinedSection::default(),
        &TimberMaterial::of(&material::data()),
        TimberServiceClass::Class1,
        LoadDuration::Permanent,
        TimberSectionShape::Other,
        combined_demand(0.0, 0.6, 0.6),
        &Ntc2018,
    )
    .expect("valid non-rectangular section");
    assert_eq!(check.bending_factor, 1.0);
    assert!((check.utilization - 1.2).abs() < 1.0e-12);
    assert!(!check.satisfied);
    assert!(matches!(
        check_timber_combined(
            &TimberCombinedSection { section_modulus_z: 0.0, ..Default::default() },
            &TimberMaterial::of(&material::data()),
            TimberServiceClass::Class1,
            LoadDuration::Permanent,
            TimberSectionShape::Rectangular,
            TimberCombinedDemand::default(),
            &Ntc2018
        ),
        Err(bimopen_structure::AnalysisError::InvalidProperties { .. })
    ));
}

#[test]
fn circular_timber_torsion_uses_shape_factor() {
    let material = TimberMaterial::of(&material::data());
    let design_shear = 0.6 * material.shear_strength / material.safety_factor;
    let check = check_timber_shear_torsion(
        &TimberShearSection { shape: TimberSectionShape::Circular, ..Default::default() },
        &material,
        TimberServiceClass::Class1,
        LoadDuration::Permanent,
        TimberShearDemand { shear_stress: 0.0, torsional_stress: 0.75 * 1.2 * design_shear },
        &Ntc2018,
    )
    .expect("valid circular torsion");
    assert_eq!(check.shape_factor, 1.2);
    assert!((check.torsion_utilization - 0.75).abs() < 1.0e-12);
    assert!(check.satisfied);
}

#[test]
fn rectangular_timber_shear_torsion_matches_hand_calculation() {
    let material = TimberMaterial::of(&material::data());
    let design_shear = 0.6 * material.shear_strength / material.safety_factor;
    let check = check_timber_shear_torsion(
        &TimberShearSection { shape: TimberSectionShape::Rectangular, width: 0.10, depth: 0.20 },
        &material,
        TimberServiceClass::Class1,
        LoadDuration::Permanent,
        TimberShearDemand { shear_stress: 0.5 * design_shear, torsional_stress: 0.4 * 1.3 * design_shear },
        &Ntc2018,
    )
    .expect("valid rectangular shear-torsion");
    assert!((check.shape_factor - 1.3).abs() < 1.0e-12);
    assert!((check.shear_utilization - 0.5).abs() < 1.0e-12);
    assert!((check.torsion_utilization - 0.4).abs() < 1.0e-12);
    assert!((check.interaction - (0.4 + 0.5_f64.powi(2))).abs() < 1.0e-12);
    let capped = check_timber_shear_torsion(
        &TimberShearSection { shape: TimberSectionShape::Rectangular, width: 0.10, depth: 2.0 },
        &material,
        TimberServiceClass::Class1,
        LoadDuration::Permanent,
        TimberShearDemand::default(),
        &Ntc2018,
    )
    .expect("valid capped shape factor");
    assert_eq!(capped.shape_factor, 2.0);
}

#[test]
fn timber_other_shape_and_excessive_shear_are_checked() {
    let material = TimberMaterial::of(&material::data());
    let design_shear = 0.6 * material.shear_strength / material.safety_factor;
    let check = check_timber_shear_torsion(
        &TimberShearSection { shape: TimberSectionShape::Other, ..Default::default() },
        &material,
        TimberServiceClass::Class1,
        LoadDuration::Permanent,
        TimberShearDemand { shear_stress: 1.1 * design_shear, torsional_stress: 0.0 },
        &Ntc2018,
    )
    .expect("valid shear demand");
    assert_eq!(check.shape_factor, 1.0);
    assert!(check.shear_utilization > 1.0);
    assert!(!check.satisfied);
}

#[test]
fn invalid_rectangular_timber_geometry_returns_typed_error() {
    assert!(matches!(
        check_timber_shear_torsion(
            &TimberShearSection { shape: TimberSectionShape::Rectangular, width: 0.20, depth: 0.10 },
            &TimberMaterial::of(&material::data()),
            TimberServiceClass::Class1,
            LoadDuration::Permanent,
            TimberShearDemand::default(),
            &Ntc2018
        ),
        Err(bimopen_structure::AnalysisError::InvalidProperties { .. })
    ));
}

#[test]
fn stocky_timber_column_does_not_reduce_compression_capacity() {
    let material = TimberMaterial::of(&material::data());
    let section = TimberColumnSection::default();
    let check =
        check_timber_column(&section, &material, TimberServiceClass::Class1, LoadDuration::Permanent, TimberColumnType::Glulam, [0.5, 0.5], 0.0, &Ntc2018)
            .expect("valid stocky column");
    assert!(check.relative_slenderness_y < 0.3 && check.relative_slenderness_z < 0.3);
    assert_eq!(check.reduction_factor, 1.0);
    assert!(!check.required);
    assert!((check.capacity - 0.6 * material.compression_strength / material.safety_factor * section.area).abs() < 1.0e-6);
}

#[test]
fn solid_timber_column_matches_hand_calculated_reduction() {
    let material = TimberMaterial::of(&material::data());
    let section = TimberColumnSection::default();
    let critical = std::f64::consts::PI.powi(2) * material.elastic_modulus_05 / (3.0_f64 / section.radius_y).powi(2);
    let lambda = (material.compression_strength / critical).sqrt();
    let k = 0.5 * (1.0 + 0.2 * (lambda - 0.3) + lambda.powi(2));
    let reduction = 1.0 / (k + (k.powi(2) - lambda.powi(2)).sqrt());
    let capacity = reduction * 0.6 * material.compression_strength / material.safety_factor * section.area;
    let check =
        check_timber_column(&section, &material, TimberServiceClass::Class1, LoadDuration::Permanent, TimberColumnType::Solid, [3.0, 3.0], capacity, &Ntc2018)
            .expect("valid solid column");
    assert!((check.critical_stress_y - critical).abs() < 1.0e-3);
    assert!((check.relative_slenderness_y - lambda).abs() < 1.0e-12);
    assert!((check.reduction_factor - reduction).abs() < 1.0e-12);
    assert!((check.utilization - 1.0).abs() < 1.0e-12);
    assert!(check.required && check.satisfied);
}

#[test]
fn glulam_column_uses_beta_and_the_weakest_plane() {
    let material = TimberMaterial::of(&material::data());
    let section = TimberColumnSection::default();
    let critical_z = std::f64::consts::PI.powi(2) * material.elastic_modulus_05 / (4.0_f64 / section.radius_z).powi(2);
    let lambda_z = (material.compression_strength / critical_z).sqrt();
    let k = 0.5 * (1.0 + 0.1 * (lambda_z - 0.3) + lambda_z.powi(2));
    let reduction_z = 1.0 / (k + (k.powi(2) - lambda_z.powi(2)).sqrt());
    let check =
        check_timber_column(&section, &material, TimberServiceClass::Class1, LoadDuration::Permanent, TimberColumnType::Glulam, [1.0, 4.0], 0.0, &Ntc2018)
            .expect("valid biaxial column");
    assert!(check.reduction_z < check.reduction_y);
    assert!((check.reduction_z - reduction_z).abs() < 1.0e-12);
    assert_eq!(check.reduction_factor, check.reduction_z);
}

#[test]
fn invalid_timber_column_data_returns_typed_errors() {
    let material = TimberMaterial::of(&material::data());
    assert!(matches!(
        check_timber_column(
            &TimberColumnSection { radius_y: 0.0, ..Default::default() },
            &material,
            TimberServiceClass::Class1,
            LoadDuration::Permanent,
            TimberColumnType::Glulam,
            [3.0, 3.0],
            0.0,
            &Ntc2018
        ),
        Err(bimopen_structure::AnalysisError::InvalidProperties { .. })
    ));
    assert!(matches!(
        check_timber_column(
            &TimberColumnSection::default(),
            &material,
            TimberServiceClass::Class1,
            LoadDuration::Permanent,
            TimberColumnType::Solid,
            [3.0, 3.0],
            -1.0,
            &Ntc2018
        ),
        Err(bimopen_structure::AnalysisError::InvalidProperties { .. })
    ));
}

#[test]
fn stocky_timber_beam_does_not_reduce_bending_capacity() {
    let material = TimberMaterial::of(&material::data());
    let section = TimberBeamSection::default();
    let check =
        check_timber_beam_stability(&section, &material, TimberServiceClass::Class1, LoadDuration::Permanent, 3.0, 0.0, &Ntc2018).expect("valid stocky beam");
    assert!(check.relative_slenderness < 0.75);
    assert_eq!(check.reduction_factor, 1.0);
    assert!(!check.required);
    assert!((check.capacity - 0.6 * material.bending_strength / material.safety_factor * section.section_modulus).abs() < 1.0e-8);
}

#[test]
fn timber_beam_reduction_matches_all_hand_calculated_thresholds() {
    let material = TimberMaterial::of(&material::data());
    let section = TimberBeamSection::default();
    for (lambda, expected) in [(0.75_f64, 1.0), (1.0, 0.81), (1.4, 0.51), (1.5, 1.0 / 2.25)] {
        let critical = material.bending_strength / lambda.powi(2);
        let effective_length = 0.78 * section.width.powi(2) * material.elastic_modulus_05 / (section.depth * critical);
        let check = check_timber_beam_stability(&section, &material, TimberServiceClass::Class1, LoadDuration::Permanent, effective_length, 0.0, &Ntc2018)
            .expect("valid threshold beam");
        assert!((check.relative_slenderness - lambda).abs() < 1.0e-12);
        assert!((check.reduction_factor - expected).abs() < 1.0e-12, "lambda={lambda}");
    }
}

#[test]
fn timber_beam_capacity_matches_hand_calculation() {
    let material = TimberMaterial::of(&material::data());
    let section = TimberBeamSection::default();
    let critical = 0.78 * section.width.powi(2) * material.elastic_modulus_05 / (section.depth * 40.0);
    let lambda = (material.bending_strength / critical).sqrt();
    let reduction = 1.56 - 0.75 * lambda;
    let capacity = reduction * 0.6 * material.bending_strength / material.safety_factor * section.section_modulus;
    let check = check_timber_beam_stability(&section, &material, TimberServiceClass::Class1, LoadDuration::Permanent, 40.0, capacity, &Ntc2018)
        .expect("valid beam capacity");
    assert!((check.critical_stress - critical).abs() < 1.0e-3);
    assert!((check.relative_slenderness - lambda).abs() < 1.0e-12);
    assert!((check.reduction_factor - reduction).abs() < 1.0e-12);
    assert!((check.utilization - 1.0).abs() < 1.0e-12);
    assert!(check.required && check.satisfied);
}

#[test]
fn invalid_timber_beam_data_returns_typed_error() {
    assert!(matches!(
        check_timber_beam_stability(
            &TimberBeamSection { width: 0.0, ..Default::default() },
            &TimberMaterial::of(&material::data()),
            TimberServiceClass::Class1,
            LoadDuration::Permanent,
            3.0,
            0.0,
            &Ntc2018
        ),
        Err(bimopen_structure::AnalysisError::InvalidProperties { .. })
    ));
}

#[test]
fn timber_kdef_matches_service_classes() {
    assert_eq!(Ntc2018.timber_creep_factor(&TimberServiceClass::Class1.id()), Ok(0.6));
    assert_eq!(Ntc2018.timber_creep_factor(&TimberServiceClass::Class2.id()), Ok(0.8));
    assert_eq!(Ntc2018.timber_creep_factor(&TimberServiceClass::Class3.id()), Ok(2.0));
}

#[test]
fn timber_serviceability_matches_simply_supported_beam_hand_calculation() {
    let span = 6.0_f64;
    let elastic_modulus = 11.0e9;
    let inertia = 0.2 * 0.4_f64.powi(3) / 12.0;
    let permanent = 5.0 * 5_000.0 * span.powi(4) / (384.0 * elastic_modulus * inertia);
    let variable = 5.0 * 3_000.0 * span.powi(4) / (384.0 * elastic_modulus * inertia);
    let camber = 0.001;
    let check = check_timber_serviceability(
        &TimberServiceabilityInput {
            span,
            permanent_deflection: permanent,
            variable_deflection: variable,
            camber,
            variable_psi2: Some(0.3),
            ..Default::default()
        },
        TimberServiceClass::Class2,
        &Ntc2018,
    )
    .expect("valid serviceability check");
    assert_eq!(check.kdef, 0.8);
    assert_eq!(check.instantaneous_deflection, variable);
    // Circolare [C4.4.3] with ψ2=0.3: u_fin = u_G·(1 + 0.8) + u_Q·(1 + 0.3·0.8) = 1.8·u_G + 1.24·u_Q.
    assert!((check.final_deflection - (permanent * 1.8 + variable * 1.24)).abs() < 1.0e-15);
    assert!((check.net_final_deflection - (permanent * 1.8 + variable * 1.24 - camber)).abs() < 1.0e-15);
    assert!((check.instantaneous_limit - 6.0 / 300.0).abs() < 1.0e-12);
    assert!((check.final_limit - 6.0 / 200.0).abs() < 1.0e-12);
    assert!((check.net_final_limit - 6.0 / 250.0).abs() < 1.0e-12);
}

#[test]
fn timber_final_deflection_includes_the_creep_of_the_quasi_permanent_variable_share() {
    // Service class 2 (kdef=0.8), u_G=5 mm, u_Q=3 mm, ψ2=0.3, L=6 m:
    // u_fin = 5·(1 + 0.8) + 3·(1 + 0.3·0.8) = 9 + 3.72 = 12.72 mm (without ψ2·kdef: 12.00 mm).
    let given = TimberServiceabilityInput { span: 6.0, permanent_deflection: 0.005, variable_deflection: 0.003, camber: 0.0, ..Default::default() };
    let missing = check_timber_serviceability(&given, TimberServiceClass::Class2, &Ntc2018);
    assert!(matches!(missing, Err(bimopen_structure::AnalysisError::Norm { .. })), "{missing:?}");
    let input = TimberServiceabilityInput { variable_psi2: Some(0.3), ..given };
    let check = check_timber_serviceability(&input, TimberServiceClass::Class2, &Ntc2018).expect("class 2 final deflection");
    assert!((check.final_deflection - 0.012_72).abs() < 1.0e-15);
    // ψ2=0.6 (category C): u_fin = 9 + 3·(1 + 0.6·0.8) = 13.44 mm.
    let check =
        check_timber_serviceability(&TimberServiceabilityInput { variable_psi2: Some(0.6), ..input }, TimberServiceClass::Class2, &Ntc2018).expect("ψ2=0.6");
    assert!((check.final_deflection - 0.013_44).abs() < 1.0e-15);
    assert!(check_timber_serviceability(&TimberServiceabilityInput { variable_psi2: Some(1.5), ..input }, TimberServiceClass::Class2, &Ntc2018).is_err());
}

/// By the sample code 5 + 3 = 8 mm at once, 16 mm with its creep of 1 and 16 − 4/2 = 14 mm less half of the camber.
#[test]
fn another_code_has_its_own_deflections() {
    let given = TimberServiceabilityInput {
        span: 6.0,
        permanent_deflection: 0.005,
        variable_deflection: 0.003,
        camber: 0.004,
        variable_psi2: Some(0.3),
        limit_ratios: Some([300.0, 200.0, 250.0]),
    };
    let check = check_timber_serviceability(&given, TimberServiceClass::Class2, &bimopen_structure_norm_sample::SampleCode).expect("covered");
    for (value, expected) in [(check.instantaneous_deflection, 0.008), (check.final_deflection, 0.016), (check.net_final_deflection, 0.014)] {
        assert!((value - expected).abs() < 1.0e-15, "{value}");
    }
    assert!(check_timber_serviceability(&given, TimberServiceClass::Class2, &bimopen_structure_norm_eurocode::Eurocode::default()).is_err());
}

#[test]
fn timber_serviceability_enforces_all_three_limits() {
    let check = check_timber_serviceability(
        &TimberServiceabilityInput {
            span: 6.0,
            permanent_deflection: 0.010,
            variable_deflection: 0.025,
            camber: 0.0,
            variable_psi2: Some(0.3),
            ..Default::default()
        },
        TimberServiceClass::Class1,
        &Ntc2018,
    )
    .expect("valid excessive deflections");
    assert!(check.instantaneous_utilization > 1.0);
    assert!(check.final_utilization > 1.0);
    assert!(check.net_final_utilization > 1.0);
    assert!(!check.satisfied);
}

#[test]
fn invalid_timber_serviceability_data_returns_typed_error() {
    assert!(matches!(
        check_timber_serviceability(&TimberServiceabilityInput { span: 0.0, ..Default::default() }, TimberServiceClass::Class1, &Ntc2018),
        Err(bimopen_structure::AnalysisError::InvalidProperties { .. })
    ));
    assert!(matches!(
        check_timber_serviceability(
            &TimberServiceabilityInput { limit_ratios: Some([300.0, 0.0, 250.0]), ..Default::default() },
            TimberServiceClass::Class1,
            &Ntc2018
        ),
        Err(bimopen_structure::AnalysisError::InvalidProperties { .. })
    ));
}

#[test]
fn timber_checks_match_independent_numeric_examples() {
    let material = TimberMaterial::of(&material::data());
    let section = TimberSection::default();
    let tension = check_timber_section(
        &section,
        &material,
        TimberServiceClass::Class1,
        LoadDuration::Permanent,
        TimberDemand { axial: 200_000.0, moment: 0.0 },
        &Ntc2018,
    )
    .expect("tension example");
    assert!((tension.tension_capacity - 224_000.0).abs() < 1.0e-6);
    assert!(tension.satisfied);
    let compression =
        check_timber_section(&section, &material, TimberServiceClass::Class2, LoadDuration::Long, TimberDemand { axial: -300_000.0, moment: 0.0 }, &Ntc2018)
            .expect("compression example");
    assert!((compression.compression_capacity - 298_666.666666667).abs() < 1.0e-6);
    assert!(!compression.satisfied);
    let bending =
        check_timber_section(&section, &material, TimberServiceClass::Class3, LoadDuration::Medium, TimberDemand { axial: 0.0, moment: 10_000.0 }, &Ntc2018)
            .expect("bending example");
    assert!((bending.moment_capacity - 13_866.666666667).abs() < 1.0e-9);
    assert!(bending.satisfied);

    let column = check_timber_column(
        &TimberColumnSection::default(),
        &material,
        TimberServiceClass::Class1,
        LoadDuration::Permanent,
        TimberColumnType::Solid,
        [3.0, 3.0],
        200_000.0,
        &Ntc2018,
    )
    .expect("solid column example");
    assert!((column.critical_stress_y - 37_109_712.548096).abs() < 1.0e-6);
    assert!((column.relative_slenderness_y - 0.656623159008).abs() < 1.0e-12);
    assert!((column.reduction_factor - 0.895885570754).abs() < 1.0e-12);
    assert!((column.capacity - 229_346.706112970).abs() < 1.0e-6);
    assert!(column.satisfied);
}

#[test]
fn a_material_without_values_is_refused() {
    let refused = |material: TimberMaterial| {
        let demand = TimberDemand { axial: 1.0e3, moment: 0.0 };
        check_timber_section(&TimberSection::default(), &material, TimberServiceClass::Class1, LoadDuration::Medium, demand, &Ntc2018).is_err()
    };
    assert!(refused(TimberMaterial::default()));
    assert!(refused(TimberMaterial { safety_factor: 0.0, ..TimberMaterial::of(&material::data()) }));
    assert!(!refused(TimberMaterial::of(&material::data())));
}
