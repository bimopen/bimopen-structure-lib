// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{
    RcBondType, RcCrackCombination, RcDemand, RcEnvironment, RcReinforcementSensitivity, RcServiceCombination, RebarLayer, RectangularRcSection,
    ShellBaseFlexureInput, ShellBaseServiceInput, ShellFace, ShellFaceReinforcementData, check_rc_deformation, check_rc_service, check_rc_service_nm,
    check_shell_base_deformation, check_shell_base_service,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> ShellBaseServiceInput {
    ShellBaseServiceInput {
        base: ShellBaseFlexureInput {
            thickness: 0.20,
            cover: 0.025,
            diameter: 0.012,
            spacing: [0.25, 0.20],
            top: Some(ShellFaceReinforcementData { diameter: 0.016, spacing: [0.20, 0.25] }),
            moments: [20_000.0, -15_000.0, 0.0],
            membrane_forces: [0.0; 3],
            angle: 0.0,
            materials: rc::materials(),
            additional: Default::default(),
        },
        materials: rc::service_materials(),
        combination: RcServiceCombination::Characteristic,
        cracking: rc::cracking(),
        deformation: rc::deformation(),
        bond: RcBondType::HighBond,
        environment: RcEnvironment::Ordinary,
        sensitivity: RcReinforcementSensitivity::Sensitive,
        crack_combination: RcCrackCombination::Frequent,
    }
}

fn section() -> RectangularRcSection {
    let area = std::f64::consts::PI * 0.012_f64.powi(2) / 4.0 / 0.25;
    let top_area = std::f64::consts::PI * 0.016_f64.powi(2) / 4.0 / 0.20;
    RectangularRcSection { width: 1.0, height: 0.20, reinforcement: vec![RebarLayer { area: top_area, depth: 0.033 }, RebarLayer { area, depth: 0.169 }] }
}

#[test]
fn shell_service_matches_the_equivalent_member_strip() {
    let input = input();
    let result = check_shell_base_service(&input, &Ntc2018).expect("shell service");
    let section = section();
    let expected = check_rc_service(&section, &rc::service_materials(), RcServiceCombination::Characteristic, 20_000.0, &Ntc2018).expect("member service");
    let actual = result.bottom_directions[0].expect("bottom service");
    assert!((actual.service.neutral_axis - expected.neutral_axis).abs() < 1.0e-12);
    assert!((actual.service.concrete_stress - expected.concrete_stress).abs() < 1.0e-6);
    assert!((actual.service.maximum_steel_stress - expected.maximum_steel_stress).abs() < 1.0e-6);
    assert!(actual.cracking.expect("cracking").crack_width > 0.0);
    assert!(actual.cracking.expect("cracking").satisfied);
    assert!(result.bottom_directions[1].is_none());
    let top = result.top_directions[1].expect("top service");
    assert!(top.service.maximum_steel_stress > 0.0);
    assert!(top.cracking.expect("cracking").crack_width > 0.0);
    assert!(result.top_directions[0].is_none());
}

#[test]
fn pure_torsion_checks_both_faces_at_service() {
    let mut input = input();
    input.base.moments = [0.0, 0.0, 5_000.0];
    let result = check_shell_base_service(&input, &Ntc2018).expect("torsional service");
    assert!(result.bottom_directions.iter().all(Option::is_some));
    assert!(result.top_directions.iter().all(Option::is_some));
}

#[test]
fn shell_deformation_matches_the_equivalent_rc_strip() {
    let strip = input();
    let result = check_shell_base_deformation(&strip, &Ntc2018).expect("shell deformation");
    let mut deformation = rc::deformation();
    deformation.moments.fill(20_000.0);
    let expected = check_rc_deformation(&section(), &rc::service_materials(), &deformation, &Ntc2018).expect("member deformation");
    let actual = result.bottom_directions[0].as_ref().expect("bottom deformation");
    assert!((actual.maximum_absolute_deflection - expected.maximum_absolute_deflection).abs() < 1.0e-12);
    assert_eq!(actual.stations, expected.stations);
    assert!(result.top_directions[1].is_some());
    let mut axial = input();
    axial.base.membrane_forces[0] = 100.0;
    assert!(check_shell_base_deformation(&axial, &Ntc2018).is_err());
}

#[test]
fn shell_service_covers_pure_axial_compression_and_tension() {
    let mut tension = input();
    tension.base.moments = [0.0; 3];
    tension.base.membrane_forces = [100_000.0, 0.0, 0.0];
    let result = check_shell_base_service(&tension, &Ntc2018).expect("pure tension service");
    let check = result.bottom_directions[0].expect("tension check");
    assert_eq!(check.service.neutral_axis, 0.0);
    assert!(check.service.maximum_tensile_steel_stress > 0.0);
    assert!(check.cracking.expect("pure tension cracking").crack_width > 0.0);
    let mut compression = input();
    compression.base.moments = [0.0; 3];
    compression.base.membrane_forces = [-100_000.0, 0.0, 0.0];
    let result = check_shell_base_service(&compression, &Ntc2018).expect("pure compression service");
    let check = result.bottom_directions[0].expect("compression check");
    assert_eq!(check.service.neutral_axis, 0.20);
    assert!(check.service.concrete_stress > 0.0);
    assert!(check.cracking.is_none());
}

#[test]
fn shell_service_combines_membrane_tension_with_flexure() {
    let mut combined = input();
    combined.base.membrane_forces[0] = 100_000.0;
    let result = check_shell_base_service(&combined, &Ntc2018).expect("combined service");
    let expected = check_rc_service_nm(
        &section(),
        &rc::service_materials(),
        RcServiceCombination::Characteristic,
        RcDemand { axial_compression: -100_000.0, moment: 20_000.0 },
        &Ntc2018,
    )
    .expect("member N-M service");
    let actual = result.bottom_directions[0].expect("combined bottom service");
    assert!((actual.service.neutral_axis - expected.neutral_axis).abs() < 1.0e-12);
    assert!((actual.service.concrete_stress - expected.concrete_stress).abs() < 1.0e-6);
    assert!(actual.cracking.expect("cracking").crack_width > 0.0);
    let mut invalid = input();
    invalid.materials.modular_ratio = f64::NAN;
    assert!(check_shell_base_service(&invalid, &Ntc2018).is_err());
}

#[test]
fn hogging_without_top_bars_fails_at_service() {
    let mut bare = input();
    bare.base.top = None;
    let result = check_shell_base_service(&bare, &Ntc2018).expect("service");
    assert!(result.top_directions[0].is_none());
    let top = result.top_directions[1].expect("hogging without top bars");
    assert!(!top.service.satisfied && top.service.utilization.is_infinite());
    assert!(result.bottom_directions[0].expect("bottom").service.satisfied);
    // The deflection has no limit of its own to fail: without top bars it is left out.
    assert!(check_shell_base_deformation(&bare, &Ntc2018).expect("deformation").top_directions[1].is_none());
}

#[test]
fn additional_bars_equal_to_the_mesh_are_a_mesh_twice_as_close() {
    let mut added = input();
    let bars = std::f64::consts::PI * 0.012;
    added.base.additional.perimeter[ShellFace::Bottom as usize] = [bars / 0.25, bars / 0.20];
    added.base.additional.area[ShellFace::Bottom as usize] = [bars * 0.003 / 0.25, bars * 0.003 / 0.20];
    let mut closer = input();
    closer.base.spacing = [0.125, 0.10];
    let strips = [added, closer].map(|input| check_shell_base_service(&input, &Ntc2018).expect("service").bottom_directions[0].expect("bottom"));
    let widths = strips.map(|strip| strip.cracking.expect("cracking").crack_width);
    assert!((strips[0].service.maximum_steel_stress - strips[1].service.maximum_steel_stress).abs() < 1.0e-3);
    assert!((widths[0] - widths[1]).abs() < 1.0e-12 && widths[0] > 0.0);
}
