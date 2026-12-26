// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{
    AnalysisError, RcCouplingBeamRedistributionInput, RcWallRedistributionInput, check_rc_coupling_beam_redistribution, check_rc_wall_redistribution,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> RcWallRedistributionInput {
    RcWallRedistributionInput {
        original_action: 100_000.0,
        redistributed_action: 70_000.0,
        original_total_action: 1_000_000.0,
        redistributed_total_action: 1_000_000.0,
    }
}

#[test]
fn rc_wall_redistribution_matches_limit_and_failure_examples() {
    let at_limit = check_rc_wall_redistribution(&input(), &Ntc2018).expect("30 percent redistribution");
    assert!((at_limit.variation - 0.3).abs() < 1.0e-12);
    assert!((at_limit.total_ratio - 1.0).abs() < 1.0e-12);
    assert!(at_limit.satisfied);

    let negative =
        check_rc_wall_redistribution(&RcWallRedistributionInput { original_action: -100_000.0, redistributed_action: -70_000.0, ..input() }, &Ntc2018)
            .expect("signed actions");
    assert!((negative.variation - 0.3).abs() < 1.0e-12);
    assert!(negative.satisfied);

    let excessive = check_rc_wall_redistribution(&RcWallRedistributionInput { redistributed_action: 69_000.0, ..input() }, &Ntc2018).expect("above 30 percent");
    assert!((excessive.variation - 0.31).abs() < 1.0e-12);
    assert!(!excessive.satisfied);

    let reduced_total =
        check_rc_wall_redistribution(&RcWallRedistributionInput { redistributed_total_action: 999_000.0, ..input() }, &Ntc2018).expect("reduced total");
    assert!((reduced_total.total_ratio - 0.999).abs() < 1.0e-12);
    assert!(!reduced_total.satisfied);

    assert!(matches!(
        check_rc_wall_redistribution(&RcWallRedistributionInput { original_action: 0.0, ..input() }, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(check_rc_wall_redistribution(&RcWallRedistributionInput { original_total_action: 0.0, ..input() }, &Ntc2018).is_err());
}

#[test]
fn rc_coupling_beam_redistribution_matches_limit_and_axial_examples() {
    let input = RcCouplingBeamRedistributionInput {
        original_action: 100_000.0,
        redistributed_action: 80_000.0,
        original_base_axial: 500_000.0,
        redistributed_base_axial: 500_000.0,
    };
    let at_limit = check_rc_coupling_beam_redistribution(&input, &Ntc2018).expect("20 percent redistribution");
    assert!((at_limit.variation - 0.2).abs() < 1.0e-12);
    assert!(at_limit.base_axial_unchanged);
    assert!(at_limit.satisfied);

    let excessive = check_rc_coupling_beam_redistribution(&RcCouplingBeamRedistributionInput { redistributed_action: 79_000.0, ..input }, &Ntc2018)
        .expect("above 20 percent");
    assert!((excessive.variation - 0.21).abs() < 1.0e-12);
    assert!(!excessive.satisfied);

    let changed_axial = check_rc_coupling_beam_redistribution(&RcCouplingBeamRedistributionInput { redistributed_base_axial: 501_000.0, ..input }, &Ntc2018)
        .expect("changed base axial");
    assert!(!changed_axial.base_axial_unchanged);
    assert!(!changed_axial.satisfied);

    assert!(matches!(
        check_rc_coupling_beam_redistribution(&RcCouplingBeamRedistributionInput { original_action: 0.0, ..input }, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(check_rc_coupling_beam_redistribution(&RcCouplingBeamRedistributionInput { original_base_axial: f64::NAN, ..input }, &Ntc2018).is_err());
}
