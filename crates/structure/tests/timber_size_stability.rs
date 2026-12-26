// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/material.rs"]
mod material;

use bimopen_structure::{
    LoadDuration, TimberBeamSection, TimberColumnType, TimberMaterial, TimberServiceClass, check_timber_beam_stability,
    check_timber_beam_stability_with_size_factor,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn timber_beam_size_factor_scales_capacity_and_utilization_as_calculated_by_hand() {
    let section = TimberBeamSection::default();
    let material = TimberMaterial::of(&material::data());
    let base =
        check_timber_beam_stability(&section, &material, TimberServiceClass::Class1, LoadDuration::Permanent, 40.0, 1.0, &Ntc2018).expect("base beam example");

    let solid = check_timber_beam_stability_with_size_factor(
        &section,
        &material,
        TimberServiceClass::Class1,
        LoadDuration::Permanent,
        40.0,
        1.0,
        TimberColumnType::Solid,
        &Ntc2018,
    )
    .expect("solid beam example");
    // Default depth h=200 mm ≥ 150 mm: NTC [11.7.1] gives no increase, kh=1 (never a reduction;
    // the old (150/200)^0.2=0.944 reduced the capacity).
    let solid_factor = 1.0;
    assert!((solid.size_factor - solid_factor).abs() < 1.0e-12);
    assert!((solid.capacity - base.capacity * solid_factor).abs() < 1.0e-8);
    assert!((solid.utilization - base.utilization / solid_factor).abs() < 1.0e-12);

    let glulam = check_timber_beam_stability_with_size_factor(
        &section,
        &material,
        TimberServiceClass::Class1,
        LoadDuration::Permanent,
        40.0,
        1.0,
        TimberColumnType::Glulam,
        &Ntc2018,
    )
    .expect("glulam beam example");
    assert!((glulam.size_factor - 1.1).abs() < 1.0e-12);
    assert!((glulam.capacity - base.capacity * 1.1).abs() < 1.0e-8);
    assert!((glulam.utilization - base.utilization / 1.1).abs() < 1.0e-12);
}
