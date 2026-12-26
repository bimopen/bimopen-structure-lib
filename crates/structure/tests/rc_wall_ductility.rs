// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, RcWallDuctilityInput, check_rc_wall_ductility};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> RcWallDuctilityInput {
    RcWallDuctilityInput { period: 2.0, characteristic_period: 1.0, behaviour_factor: 4.0, base_moment: 0.5e6, base_moment_capacity: 1.0e6 }
}

#[test]
fn wall_ductility_matches_hand_calculated_long_and_short_period_examples() {
    let long_period = check_rc_wall_ductility(&input(), &Ntc2018).expect("long-period example");
    assert!((long_period.q0 - 2.0).abs() < 1.0e-12);
    assert!((long_period.period_ratio - 0.5).abs() < 1.0e-12);
    assert!((long_period.curvature_demand - 3.6).abs() < 1.0e-12);

    let short_period = check_rc_wall_ductility(&RcWallDuctilityInput { period: 0.5, ..input() }, &Ntc2018).expect("short-period example");
    assert!((short_period.q0 - 2.0).abs() < 1.0e-12);
    assert!((short_period.period_ratio - 2.0).abs() < 1.0e-12);
    assert!((short_period.curvature_demand - 6.0).abs() < 1.0e-12);

    let unit_q0_long = check_rc_wall_ductility(&RcWallDuctilityInput { base_moment: 0.25e6, ..input() }, &Ntc2018).expect("unit q0, long-period example");
    let unit_q0_short =
        check_rc_wall_ductility(&RcWallDuctilityInput { period: 0.5, base_moment: 0.25e6, ..input() }, &Ntc2018).expect("unit q0, short-period example");
    assert!((unit_q0_long.curvature_demand - 1.2).abs() < 1.0e-12);
    assert!((unit_q0_short.curvature_demand - 1.2).abs() < 1.0e-12);
}

#[test]
fn wall_ductility_multiplies_behaviour_factor_by_moment_ratio() {
    let long_period = check_rc_wall_ductility(&RcWallDuctilityInput { base_moment: 2.0e6, ..input() }, &Ntc2018).expect("q0=8, long period");
    assert!((long_period.q0 - 8.0).abs() < 1.0e-12);
    assert!((long_period.curvature_demand - 18.0).abs() < 1.0e-12);

    let short_period = check_rc_wall_ductility(&RcWallDuctilityInput { period: 0.5, base_moment: 2.0e6, ..input() }, &Ntc2018).expect("q0=8, short period");
    assert!((short_period.q0 - 8.0).abs() < 1.0e-12);
    assert!((short_period.curvature_demand - 34.8).abs() < 1.0e-12);
}

#[test]
fn wall_ductility_rejects_invalid_data() {
    assert!(matches!(
        check_rc_wall_ductility(&RcWallDuctilityInput { base_moment_capacity: 0.0, ..input() }, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(check_rc_wall_ductility(&RcWallDuctilityInput { behaviour_factor: 0.0, ..input() }, &Ntc2018).is_err());
    assert!(check_rc_wall_ductility(&RcWallDuctilityInput { period: 0.0, ..input() }, &Ntc2018).is_err());
    assert!(check_rc_wall_ductility(&RcWallDuctilityInput { characteristic_period: f64::NAN, ..input() }, &Ntc2018).is_err());
    assert!(check_rc_wall_ductility(&RcWallDuctilityInput { base_moment: f64::INFINITY, ..input() }, &Ntc2018).is_err());
}
