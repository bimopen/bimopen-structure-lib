// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, SteelLinkKind, SteelLinkRotationInput, check_steel_link_homogeneity, check_steel_link_rotation};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> SteelLinkRotationInput {
    SteelLinkRotationInput { length: 1.6, plastic_moment_capacity: 200_000.0, plastic_shear_capacity: 250_000.0, end_moment_ratio: 1.0, rotation_demand: 0.05 }
}

#[test]
fn steel_link_rotation_matches_all_classes_and_interpolation() {
    let short = check_steel_link_rotation(&SteelLinkRotationInput { length: 1.0, rotation_demand: -0.06, ..input() }, &Ntc2018).expect("short link");
    assert_eq!(short.kind, SteelLinkKind::Short);
    assert!((short.short_length - 1.28).abs() < 1.0e-12);
    assert!((short.long_length - 2.4).abs() < 1.0e-12);
    assert!((short.demand - 0.06).abs() < 1.0e-12);
    assert!((short.limit - 0.08).abs() < 1.0e-12);
    assert!((short.utilization - 0.75).abs() < 1.0e-12);
    assert!(short.satisfied);

    let intermediate = check_steel_link_rotation(&input(), &Ntc2018).expect("intermediate link");
    assert_eq!(intermediate.kind, SteelLinkKind::Intermediate);
    assert!((intermediate.limit - 0.06285714285714285).abs() < 1.0e-12);
    assert!((intermediate.utilization - 0.7954545454545454).abs() < 1.0e-12);
    assert!(intermediate.satisfied);

    let long = check_steel_link_rotation(&SteelLinkRotationInput { length: 2.6, rotation_demand: 0.025, ..input() }, &Ntc2018).expect("long link");
    assert_eq!(long.kind, SteelLinkKind::Long);
    assert!((long.limit - 0.02).abs() < 1.0e-12);
    assert!((long.utilization - 1.25).abs() < 1.0e-12);
    assert!(!long.satisfied);

    let zero_alpha = check_steel_link_rotation(&SteelLinkRotationInput { length: 1.0, end_moment_ratio: 0.0, ..input() }, &Ntc2018).expect("zero alpha");
    assert_eq!(zero_alpha.kind, SteelLinkKind::Intermediate);
    assert!((zero_alpha.short_length - 0.64).abs() < 1.0e-12);
    assert!((zero_alpha.long_length - 1.2).abs() < 1.0e-12);
    assert!((zero_alpha.limit - 0.04142857142857143).abs() < 1.0e-12);
}

#[test]
fn steel_link_rotation_rejects_invalid_data() {
    assert!(matches!(
        check_steel_link_rotation(&SteelLinkRotationInput { plastic_shear_capacity: 0.0, ..input() }, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(check_steel_link_rotation(&SteelLinkRotationInput { length: 0.0, ..input() }, &Ntc2018).is_err());
    assert!(check_steel_link_rotation(&SteelLinkRotationInput { end_moment_ratio: 1.1, ..input() }, &Ntc2018).is_err());
    assert!(check_steel_link_rotation(&SteelLinkRotationInput { rotation_demand: f64::NAN, ..input() }, &Ntc2018).is_err());
}

#[test]
fn steel_link_homogeneity_matches_limit_and_failure_examples() {
    let at_limit = check_steel_link_homogeneity(&[1.2, 1.4, 1.5], &Ntc2018).expect("25 percent limit");
    assert!((at_limit.minimum - 1.2).abs() < 1.0e-12);
    assert!((at_limit.maximum - 1.5).abs() < 1.0e-12);
    assert!((at_limit.ratio - 1.25).abs() < 1.0e-12);
    assert!((at_limit.utilization - 1.0).abs() < 1.0e-12);
    assert!(at_limit.satisfied);

    let beyond = check_steel_link_homogeneity(&[1.0, 1.3], &Ntc2018).expect("beyond 25 percent");
    assert!((beyond.ratio - 1.3).abs() < 1.0e-12);
    assert!((beyond.utilization - 1.04).abs() < 1.0e-12);
    assert!(!beyond.satisfied);

    assert!(check_steel_link_homogeneity(&[], &Ntc2018).is_err());
    assert!(check_steel_link_homogeneity(&[1.0, 0.0], &Ntc2018).is_err());
    assert!(check_steel_link_homogeneity(&[1.0, f64::NAN], &Ntc2018).is_err());
}
