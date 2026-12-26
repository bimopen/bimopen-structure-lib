// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{RcDemand, RcServiceCombination, RebarLayer, RectangularRcSection, check_rc_service, check_rc_service_nm};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn section() -> RectangularRcSection {
    RectangularRcSection { width: 0.30, height: 0.40, reinforcement: vec![RebarLayer { area: 0.0004, depth: 0.36 }, RebarLayer { area: 0.0002, depth: 0.04 }] }
}

#[test]
fn zero_axial_service_nm_matches_the_validated_bending_check() {
    for moment in [50_000.0, -50_000.0] {
        let expected = check_rc_service(&section(), &rc::service_materials(), RcServiceCombination::Characteristic, moment, &Ntc2018).expect("bending");
        let actual = check_rc_service_nm(
            &section(),
            &rc::service_materials(),
            RcServiceCombination::Characteristic,
            RcDemand { axial_compression: 0.0, moment },
            &Ntc2018,
        )
        .expect("N-M bending");
        assert_eq!(actual, expected);
    }
}

#[test]
fn cracked_service_nm_satisfies_both_equilibrium_equations() {
    for axial_compression in [200_000.0, -100_000.0] {
        for moment in [50_000.0, -50_000.0] {
            let result = check_rc_service_nm(
                &section(),
                &rc::service_materials(),
                RcServiceCombination::Characteristic,
                RcDemand { axial_compression, moment },
                &Ntc2018,
            )
            .expect("cracked N-M");
            let section = section();
            let x = result.neutral_axis;
            let scale = result.concrete_stress / x;
            let mut axial = section.width * scale * x * x / 2.0;
            let mut calculated_moment = section.width * scale * (x * x * section.height / 4.0 - x.powi(3) / 6.0);
            for layer in &section.reinforcement {
                let depth = if moment > 0.0 { layer.depth } else { section.height - layer.depth };
                let stress = 15.0 * scale * (depth - x);
                axial -= stress * layer.area;
                calculated_moment -= stress * layer.area * (section.height * 0.5 - depth);
            }
            assert!((axial - axial_compression).abs() < 1.0e-6, "axial={axial}, expected={axial_compression}");
            assert!((calculated_moment - moment.abs()).abs() < 1.0e-6, "moment={calculated_moment}, expected={}", moment.abs());
            assert!(result.maximum_steel_stress >= 0.0);
        }
    }
}

#[test]
fn service_nm_covers_fully_compressed_and_tension_only_states() {
    let compressed = check_rc_service_nm(
        &section(),
        &rc::service_materials(),
        RcServiceCombination::Characteristic,
        RcDemand { axial_compression: 200_000.0, moment: 10_000.0 },
        &Ntc2018,
    )
    .expect("fully compressed");
    assert!(compressed.neutral_axis > 0.40);
    assert!(compressed.concrete_stress > 0.0);
    let tension = check_rc_service_nm(
        &section(),
        &rc::service_materials(),
        RcServiceCombination::Characteristic,
        RcDemand { axial_compression: -100_000.0, moment: 10_000.0 },
        &Ntc2018,
    )
    .expect("tension only");
    assert!(tension.neutral_axis < 0.0);
    assert_eq!(tension.concrete_stress, 0.0);
    assert!(tension.maximum_tensile_steel_stress > 0.0);
}

#[test]
fn pure_axial_service_uses_transformed_compression_and_steel_only_tension() {
    let compression = check_rc_service_nm(
        &section(),
        &rc::service_materials(),
        RcServiceCombination::Characteristic,
        RcDemand { axial_compression: 100_000.0, moment: 0.0 },
        &Ntc2018,
    )
    .expect("pure compression");
    let steel_area = 0.0004 + 0.0002;
    let transformed_area = 0.30 * 0.40 + 14.0 * steel_area;
    let concrete_stress = 100_000.0 / transformed_area;
    assert_eq!(compression.neutral_axis, 0.40);
    assert!((compression.concrete_stress - concrete_stress).abs() < 1.0e-9);
    assert!((compression.maximum_steel_stress - 15.0 * concrete_stress).abs() < 1.0e-9);
    assert_eq!(compression.maximum_tensile_steel_stress, 0.0);
    let tension = check_rc_service_nm(
        &section(),
        &rc::service_materials(),
        RcServiceCombination::Characteristic,
        RcDemand { axial_compression: -100_000.0, moment: 0.0 },
        &Ntc2018,
    )
    .expect("pure tension");
    assert_eq!(tension.neutral_axis, 0.0);
    assert_eq!(tension.concrete_stress, 0.0);
    assert!((tension.maximum_steel_stress - 100_000.0 / steel_area).abs() < 1.0e-6);
    assert!(
        check_rc_service_nm(
            &section(),
            &rc::service_materials(),
            RcServiceCombination::Characteristic,
            RcDemand { axial_compression: f64::NAN, moment: 50_000.0 },
            &Ntc2018
        )
        .is_err()
    );
}
