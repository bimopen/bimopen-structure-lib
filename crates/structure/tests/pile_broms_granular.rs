// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, PileBromsCheck, PileBromsGranularInput, PileBromsMechanism as Mechanism, PileHead, check_pile_broms_granular};

/// Of the ground, 3·3·20·0.5 kN/m for each metre of depth: 405 kN over 3 m.
const SLOPE: f64 = 90.0e3;

fn input() -> PileBromsGranularInput {
    PileBromsGranularInput {
        passive_coefficient: 3.0,
        pressure_factor: 3.0,
        unit_weight: 20.0e3,
        diameter: 0.5,
        length: 3.0,
        plastic_moment: 200.0e3,
        head: PileHead::Restrained,
        arm: 0.0,
        demand: 250.0e3,
    }
}

fn check(input: PileBromsGranularInput) -> PileBromsCheck {
    check_pile_broms_granular(&input).expect("pile")
}

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() <= 1.0e-9 * expected.abs(), "{actual} against {expected}");
}

/// Moment, less that of the head, where the force is balanced.
fn greatest_moment(force: f64, arm: f64) -> f64 {
    force * (arm + 2.0 / 3.0 * (2.0 * force / SLOPE).sqrt())
}

/// Two hinges of 50 kNm: 90·f³/3 = 100, f = 1.49380 m, H = 45·f² = 100.415 kN. With 2000 kNm the ground alone: 45·3² = 405 kN, that
/// need 405·2 = 810 kNm at the head.
#[test]
fn a_restrained_pile_fails_with_two_hinges_or_with_none() {
    let long = check(PileBromsGranularInput { plastic_moment: 50.0e3, demand: 100.0e3, ..input() });
    assert_eq!(long.mechanism, Mechanism::Long);
    close(long.capacity, 100_414.942512);
    close(greatest_moment(long.capacity, 0.0), 100.0e3);
    assert!(long.satisfied);

    let short = check(PileBromsGranularInput { plastic_moment: 2.0e6, demand: 500.0e3, ..input() });
    assert_eq!(short.mechanism, Mechanism::Short);
    close(short.capacity, 405.0e3);
    close(short.utilization, 500.0 / 405.0);
    assert!(!short.satisfied);
}

/// Moments about the foot: H·3 = 200 + 405·1, H = 201.667 kN against the 253.0 of two hinges; balanced at 2.11695 m the pile has there
/// 201.667·1.41130 − 200 = 84.61 kNm, less than its 200.
#[test]
fn a_restrained_pile_turns_about_the_hinge_at_its_head() {
    let check = check(input());
    assert_eq!(check.mechanism, Mechanism::Intermediate);
    close(check.capacity, 605.0e3 / 3.0);
    assert!(greatest_moment(check.capacity, 0.0) - 200.0e3 < 200.0e3 && check.long_capacity > 253.0e3);
    assert!(!check.satisfied);
}

/// A force 1 m over the ground. The ground alone, about the foot: H·4 = 405·1, H = 101.25 kN, with 202.5 kNm at 1.5 m. With 50 kNm:
/// 45·f²·(1 + 2f/3) = 50.
#[test]
fn a_free_pile_turns_in_the_ground_or_yields_in_it() {
    let free = PileBromsGranularInput { head: PileHead::Free, arm: 1.0, plastic_moment: 210.0e3, ..input() };
    let short = check(free);
    assert_eq!((short.mechanism, short.intermediate_capacity), (Mechanism::Short, None));
    close(short.capacity, 101.25e3);
    close(greatest_moment(short.capacity, 1.0), 202.5e3);

    let long = check(PileBromsGranularInput { plastic_moment: 50.0e3, ..free });
    assert_eq!(long.mechanism, Mechanism::Long);
    close(long.capacity, 32_005.508435);
    close(greatest_moment(long.capacity, 1.0), 50.0e3);
}

#[test]
fn a_pile_without_ground_or_strength_is_refused() {
    for wrong in [PileBromsGranularInput { passive_coefficient: 0.0, ..input() }, PileBromsGranularInput { plastic_moment: 0.0, ..input() }] {
        assert!(matches!(check_pile_broms_granular(&wrong), Err(AnalysisError::InvalidProperties { .. })));
    }
}
