// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, RcWallShearDemandInput, rc_wall_shear_demand, rc_weak_wall_shear_demand};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> RcWallShearDemandInput {
    RcWallShearDemandInput {
        analysis_shear: 100_000.0,
        behaviour_factor: 4.0,
        overstrength_factor: 1.2,
        moment_capacity: 2.0e6,
        moment_demand: 1.0e6,
        spectrum_at_t1: 1.0,
        spectrum_at_tc: 0.5,
        slender: true,
    }
}

#[test]
fn rc_wall_demand_matches_slender_and_stocky_hand_calculations() {
    let slender = rc_wall_shear_demand(&input(), &Ntc2018).expect("slender-wall example");
    assert!((slender.amplification - 2.481934729198171).abs() < 1.0e-12);
    assert!((slender.design_shear - 248_193.472919817).abs() < 1.0e-8);

    let stocky = rc_wall_shear_demand(&RcWallShearDemandInput { slender: false, ..input() }, &Ntc2018).expect("stocky-wall example");
    assert!((stocky.amplification - 2.4).abs() < 1.0e-12);
    assert!((stocky.design_shear - 240_000.0).abs() < 1.0e-8);
}

#[test]
fn rc_wall_demand_enforces_lower_and_upper_bounds() {
    let lower = rc_wall_shear_demand(&RcWallShearDemandInput { moment_capacity: 100_000.0, ..input() }, &Ntc2018).expect("lower-bound example");
    assert_eq!(lower.amplification, 1.5);

    let upper =
        rc_wall_shear_demand(&RcWallShearDemandInput { moment_capacity: 10.0e6, spectrum_at_tc: 1.0, ..input() }, &Ntc2018).expect("upper-bound example");
    assert_eq!(upper.amplification, 4.0);

    assert!(matches!(rc_wall_shear_demand(&RcWallShearDemandInput { moment_demand: 0.0, ..input() }, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
}

#[test]
fn rc_slender_wall_rejects_incompatible_amplification_bounds() {
    let slender = RcWallShearDemandInput { behaviour_factor: 1.4, ..input() };
    assert!(matches!(rc_wall_shear_demand(&slender, &Ntc2018), Err(AnalysisError::Norm { .. })));

    let stocky = rc_wall_shear_demand(&RcWallShearDemandInput { behaviour_factor: 1.4, slender: false, ..input() }, &Ntc2018).expect("stocky q below 1.5");
    assert!((stocky.amplification - 1.4).abs() < 1.0e-12);
    assert!((stocky.design_shear - 140_000.0).abs() < 1.0e-8);
}

#[test]
fn rc_weak_wall_demand_matches_two_hand_calculations_and_validates_data() {
    let first = rc_weak_wall_shear_demand(120_000.0, 3.0, &Ntc2018).expect("q=3 weak wall");
    assert_eq!(first.amplification, 2.0);
    assert_eq!(first.design_shear, 240_000.0);

    let second = rc_weak_wall_shear_demand(80_000.0, 4.5, &Ntc2018).expect("q=4.5 weak wall");
    assert_eq!(second.amplification, 2.75);
    assert_eq!(second.design_shear, 220_000.0);

    assert!(rc_weak_wall_shear_demand(-1.0, 3.0, &Ntc2018).is_err());
    assert!(rc_weak_wall_shear_demand(100_000.0, 0.99, &Ntc2018).is_err());
    assert!(rc_weak_wall_shear_demand(100_000.0, f64::NAN, &Ntc2018).is_err());
}
