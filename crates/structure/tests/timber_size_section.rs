// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/material.rs"]
mod material;

use bimopen_structure::{
    LoadDuration, TimberColumnType, TimberDemand, TimberMaterial, TimberSection, TimberServiceClass, check_timber_section,
    check_timber_section_with_size_factor,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn timber_section_size_factor_changes_only_bending_results() {
    let section = TimberSection::default();
    let material = TimberMaterial::of(&material::data());
    let demand = TimberDemand { axial: 0.0, moment: 1.0 };
    let base = check_timber_section(&section, &material, TimberServiceClass::Class1, LoadDuration::Permanent, demand, &Ntc2018).expect("base section example");

    let solid = check_timber_section_with_size_factor(
        &section,
        &material,
        TimberServiceClass::Class1,
        LoadDuration::Permanent,
        demand,
        0.2,
        TimberColumnType::Solid,
        &Ntc2018,
    )
    .expect("solid section example");
    // h=200 mm ≥ 150 mm: NTC [11.7.1] gives kh=1 (no reduction below 1).
    let solid_factor = 1.0;
    assert!((solid.moment_capacity - base.moment_capacity * solid_factor).abs() < 1.0e-8);
    assert!((solid.moment_utilization - base.moment_utilization / solid_factor).abs() < 1.0e-12);
    assert_eq!(solid.base.tension_capacity, base.tension_capacity);
    assert_eq!(solid.base.compression_capacity, base.compression_capacity);

    let glulam = check_timber_section_with_size_factor(
        &section,
        &material,
        TimberServiceClass::Class1,
        LoadDuration::Permanent,
        demand,
        0.2,
        TimberColumnType::Glulam,
        &Ntc2018,
    )
    .expect("glulam section example");
    assert!((glulam.moment_capacity - base.moment_capacity * 1.1).abs() < 1.0e-8);
    assert!((glulam.moment_utilization - base.moment_utilization / 1.1).abs() < 1.0e-12);
}
