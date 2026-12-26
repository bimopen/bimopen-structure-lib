// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/material.rs"]
mod material;

use bimopen_structure::{
    AnalysisError, LoadDuration, TimberColumnType, TimberCombinedDemand, TimberCombinedSection, TimberMaterial, TimberSectionShape, TimberServiceClass,
    check_timber_combined_with_size_factor, timber_size_factor,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn timber_size_factor_matches_hand_calculated_examples() {
    let solid = timber_size_factor(0.075, TimberColumnType::Solid, &Ntc2018).expect("solid timber example");
    let glulam = timber_size_factor(0.3, TimberColumnType::Glulam, &Ntc2018).expect("glulam example");
    assert!((solid - 2.0_f64.powf(0.2)).abs() < 1.0e-12);
    assert!((glulam - 2.0_f64.powf(0.1)).abs() < 1.0e-12);

    assert_eq!(timber_size_factor(0.15, TimberColumnType::Solid, &Ntc2018).expect("standard solid depth"), 1.0);
    assert_eq!(timber_size_factor(0.6, TimberColumnType::Glulam, &Ntc2018).expect("standard glulam depth"), 1.0);
}

#[test]
fn timber_size_factor_is_never_a_reduction_for_deep_members() {
    // NTC 2018 §11.7.1.1: kh increases fm,k only for h < 150 mm (solid) or h < 600 mm (glulam).
    // Solid h=300 mm: (150/300)^0.2=0.871 → kh=1; glulam h=1200 mm: (600/1200)^0.1=0.933 → kh=1.
    assert_eq!(timber_size_factor(0.3, TimberColumnType::Solid, &Ntc2018).expect("deep solid"), 1.0);
    assert_eq!(timber_size_factor(1.2, TimberColumnType::Glulam, &Ntc2018).expect("deep glulam"), 1.0);
}

#[test]
fn timber_size_factor_applies_caps_and_rejects_invalid_depth() {
    assert_eq!(timber_size_factor(0.01, TimberColumnType::Solid, &Ntc2018).expect("solid cap"), 1.3);
    assert_eq!(timber_size_factor(0.01, TimberColumnType::Glulam, &Ntc2018).expect("glulam cap"), 1.1);
    assert!(matches!(timber_size_factor(0.0, TimberColumnType::Solid, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
    assert!(timber_size_factor(f64::NAN, TimberColumnType::Glulam, &Ntc2018).is_err());
}

#[test]
fn combined_check_takes_the_depth_of_each_plane_of_bending() {
    // Solid 120×300: kh = 1 about y (300 mm), (150/120)^0.2 = 1.045640 about z (120 mm = 6·Wz/A).
    // fmd = 0.8·24/1.5 = 12.8 MPa: 5.55556/12.8 = 0.434028; 1.38889/12.8/1.045640 = 0.103771.
    let section = TimberCombinedSection { area: 0.036, section_modulus_y: 1.8e-3, section_modulus_z: 0.72e-3 };
    let demand = TimberCombinedDemand { axial: 0.0, moment_y: 10.0e3, moment_z: 1.0e3 };
    let check = |shape| {
        let (service, duration, kind) = (TimberServiceClass::Class1, LoadDuration::Medium, TimberColumnType::Solid);
        check_timber_combined_with_size_factor(&section, &TimberMaterial::of(&material::data()), service, duration, shape, demand, 0.30, kind, &Ntc2018)
            .expect("combined")
    };
    let rectangle = check(TimberSectionShape::Rectangular);
    assert!((rectangle.moment_utilization_y - 0.434_028).abs() < 1.0e-6);
    assert!((rectangle.moment_utilization_z - 0.103_771).abs() < 1.0e-6);
    assert_eq!(check(TimberSectionShape::Other).size_factor_z, 1.0);
}
