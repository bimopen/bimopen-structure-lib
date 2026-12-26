// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, RcBeamDiagonalInput, RcDuctilityClass, check_rc_beam_diagonal};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> RcBeamDiagonalInput {
    RcBeamDiagonalInput {
        minimum_shear: -360_000.0,
        maximum_shear: 600_000.0,
        concrete_tensile_strength: 2.0e6,
        web_width: 0.3,
        effective_depth: 0.36,
        diagonal_area: 0.001,
        longitudinal_strength: 450.0e6,
        ductility_class: RcDuctilityClass::High,
    }
}

#[test]
fn rc_beam_diagonal_matches_threshold_and_two_capacity_examples() {
    let insufficient = check_rc_beam_diagonal(&input(), &Ntc2018).expect("required diagonal reinforcement");
    assert!((insufficient.shear_ratio + 0.6).abs() < 1.0e-12);
    assert!((insufficient.threshold - 561_600.0).abs() < 1.0e-8);
    assert!((insufficient.demand - 600_000.0).abs() < 1.0e-8);
    assert!(insufficient.diagonal_required);
    assert!((insufficient.capacity - 318_198.051533946).abs() < 1.0e-6);
    assert!((insufficient.utilization - 1.885618083164).abs() < 1.0e-12);
    assert!(!insufficient.satisfied);

    let adequate = check_rc_beam_diagonal(&RcBeamDiagonalInput { diagonal_area: 0.002, ..input() }, &Ntc2018).expect("adequate diagonal reinforcement");
    assert!((adequate.capacity - 636_396.103068).abs() < 1.0e-6);
    assert!((adequate.utilization - 0.942809041582).abs() < 1.0e-12);
    assert!(adequate.satisfied);
}

#[test]
fn rc_beam_diagonal_applies_only_under_the_ntc_conditions() {
    let below_threshold =
        check_rc_beam_diagonal(&RcBeamDiagonalInput { minimum_shear: -100_000.0, maximum_shear: 150_000.0, diagonal_area: 0.0, ..input() }, &Ntc2018)
            .expect("diagonal reinforcement not required");
    assert!((below_threshold.shear_ratio + 2.0 / 3.0).abs() < 1.0e-12);
    assert!((below_threshold.threshold - 576_000.0).abs() < 1.0e-8);
    assert!(!below_threshold.diagonal_required);
    assert_eq!(below_threshold.utilization, 0.0);
    assert!(below_threshold.satisfied);

    let medium = check_rc_beam_diagonal(&RcBeamDiagonalInput { diagonal_area: 0.0, ductility_class: RcDuctilityClass::Medium, ..input() }, &Ntc2018)
        .expect("class B does not activate the detailing rule");
    assert!(!medium.diagonal_required);
    assert!(medium.satisfied);

    let zero = check_rc_beam_diagonal(&RcBeamDiagonalInput { diagonal_area: 0.0, ..input() }, &Ntc2018).expect("zero capacity with required reinforcement");
    assert!(zero.utilization.is_infinite());
    assert!(!zero.satisfied);
    assert!(matches!(
        check_rc_beam_diagonal(&RcBeamDiagonalInput { diagonal_area: -0.001, ..input() }, &Ntc2018),
        Err(AnalysisError::InvalidProperties { .. })
    ));
}
