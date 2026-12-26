// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{AnalysisError, RcMaterials, RcWallCompressionInput, check_rc_wall_compression};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> RcWallCompressionInput {
    RcWallCompressionInput { wall_length: 2.0, wall_thickness: 0.2, axial_compression: 1.0e6, shear_demand: 1.5e6, critical_region: false }
}

fn materials() -> RcMaterials {
    RcMaterials { concrete_design_strength: 20.0e6, ..rc::materials() }
}

#[test]
fn rc_wall_compression_matches_outside_and_critical_region_examples() {
    let outside = check_rc_wall_compression(&input(), &materials(), &Ntc2018).expect("outside critical region");
    assert!((outside.axial_coefficient - 1.125).abs() < 1.0e-12);
    assert!((outside.base_capacity - 1.8e6).abs() < 1.0e-8);
    assert!((outside.capacity - 1.8e6).abs() < 1.0e-8);
    assert!((outside.utilization - 0.8333333333333334).abs() < 1.0e-12);
    assert!(outside.satisfied);

    let critical = check_rc_wall_compression(&RcWallCompressionInput { shear_demand: 800_000.0, critical_region: true, ..input() }, &materials(), &Ntc2018)
        .expect("critical region");
    assert!((critical.capacity - 720_000.0).abs() < 1.0e-8);
    assert!((critical.utilization - 1.1111111111111112).abs() < 1.0e-12);
    assert!(!critical.satisfied);
}

#[test]
fn rc_wall_compression_rejects_excess_axial_force_and_invalid_data() {
    assert!(matches!(
        check_rc_wall_compression(&RcWallCompressionInput { axial_compression: 9.0e6, ..input() }, &materials(), &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(check_rc_wall_compression(&RcWallCompressionInput { wall_length: 0.0, ..input() }, &materials(), &Ntc2018).is_err());
}
