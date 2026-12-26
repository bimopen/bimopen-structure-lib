// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/material.rs"]
mod material;

use bimopen_structure::{
    LoadDuration, TimberColumnType, TimberCombinedDemand, TimberCombinedSection, TimberMaterial, TimberSectionShape, TimberServiceClass, check_timber_combined,
    check_timber_combined_with_size_factor,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn timber_combined_size_factor_scales_only_flexural_interactions() {
    let section = TimberCombinedSection::default();
    let material = TimberMaterial::of(&material::data());
    let demand = TimberCombinedDemand { axial: 0.0, moment_y: 1.0, moment_z: 1.0 };
    let base =
        check_timber_combined(&section, &material, TimberServiceClass::Class1, LoadDuration::Permanent, TimberSectionShape::Rectangular, demand, &Ntc2018)
            .expect("base combined example");

    let solid = check_timber_combined_with_size_factor(
        &section,
        &material,
        TimberServiceClass::Class1,
        LoadDuration::Permanent,
        TimberSectionShape::Rectangular,
        demand,
        0.2,
        TimberColumnType::Solid,
        &Ntc2018,
    )
    .expect("solid combined example");
    // h=200 mm ≥ 150 mm: NTC [11.7.1] gives kh=1 (no reduction below 1).
    let solid_factor = 1.0;
    assert!((solid.moment_utilization_y - base.moment_utilization_y / solid_factor).abs() < 1.0e-12);
    assert!((solid.moment_utilization_z - base.moment_utilization_z / solid_factor).abs() < 1.0e-12);
    assert!((solid.interaction_y - base.interaction_y / solid_factor).abs() < 1.0e-12);
    assert!((solid.interaction_z - base.interaction_z / solid_factor).abs() < 1.0e-12);
    assert_eq!(solid.base.axial_interaction, base.axial_interaction);

    let glulam = check_timber_combined_with_size_factor(
        &section,
        &material,
        TimberServiceClass::Class1,
        LoadDuration::Permanent,
        TimberSectionShape::Rectangular,
        demand,
        0.2,
        TimberColumnType::Glulam,
        &Ntc2018,
    )
    .expect("glulam combined example");
    assert!((glulam.interaction_y - base.interaction_y / 1.1).abs() < 1.0e-12);
    assert!((glulam.interaction_z - base.interaction_z / 1.1).abs() < 1.0e-12);
}
