// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{
    AnalysisError, PileBromsCheck, PileBromsCohesiveInput, PileBromsMechanism as Mechanism, PileHead, PilePressure, check_pile_broms_cohesive,
};

/// Of the ground, 9·50·0.5 kN/m from 0.75 m down to 3 m: 506.25 kN over 2.25 m.
const PRESSURE: f64 = 225.0e3;

fn input() -> PileBromsCohesiveInput {
    let (undrained_shear_strength, diameter, length) = (50.0e3, 0.5, 3.0);
    PileBromsCohesiveInput {
        undrained_shear_strength,
        pressure: PilePressure { strength_factor: 9.0, unloaded_diameters: 1.5 },
        diameter,
        length,
        plastic_moment: 200.0e3,
        head: PileHead::Restrained,
        arm: 0.0,
        demand: 250.0e3,
    }
}

fn check(input: PileBromsCohesiveInput) -> PileBromsCheck {
    check_pile_broms_cohesive(&input).expect("pile")
}

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() <= 1.0e-9 * expected.abs(), "{actual} against {expected}");
}

/// Moment, less that of the head, where the force is balanced, and the moment that the ground under there holds.
fn moments(force: f64, arm: f64) -> [f64; 2] {
    let depth = force / PRESSURE;
    [force * (arm + 0.75 + depth / 2.0), PRESSURE * (2.25 - depth).powi(2) / 4.0]
}

/// 6 m long, H·(0.75 + H/450) = 2·200: H = 287.842 kN. 3 m long, a greater capacity, 2000 kNm, leaves the ground alone: 506.25 kN, that need 949 kNm at the head.
#[test]
fn a_restrained_pile_fails_with_two_hinges_or_with_none() {
    let long = check(PileBromsCohesiveInput { length: 6.0, ..input() });
    assert_eq!(long.mechanism, Mechanism::Long);
    close(long.short_capacity, 225.0e3 * 5.25);
    close(long.capacity, 287_842.337320722);
    close(moments(long.capacity, 0.0)[0], 400.0e3);
    close(long.utilization, 250.0e3 / 287_842.337320722);
    assert!(long.satisfied);

    let short = check(PileBromsCohesiveInput { plastic_moment: 2.0e6, demand: 600.0e3, ..input() });
    assert_eq!(short.mechanism, Mechanism::Short);
    close(short.capacity, 506.25e3);
    assert!(!short.satisfied);
}

/// My = 600 kNm holds at the head and not the 949 of the pile that only moves: H = 384.339 kN balanced at 1.70817 m under 0.75, where
/// 384.339·1.60409 − 600 = 16.514 kNm = 225·0.54183²/4, less than My.
#[test]
fn a_restrained_pile_turns_about_the_hinge_at_its_head() {
    let check = check(PileBromsCohesiveInput { plastic_moment: 600.0e3, ..input() });
    assert_eq!(check.mechanism, Mechanism::Intermediate);
    assert_eq!(Some(check.capacity), check.intermediate_capacity);
    close(check.capacity, 384_339.217036);
    let [above, below] = moments(check.capacity, 0.0);
    close(above - 600.0e3, below);
    assert!(below < 600.0e3 && check.capacity < check.short_capacity && check.capacity < check.long_capacity);
}

/// A force 1 m over the ground. The ground alone: H·(1.75 + H/450) = 225·(2.25 − H/225)²/4, H = 95.523 kN with 187.441 kNm at 0.42454 m.
/// With 100 kNm: H·(1.75 + H/450) = 100, H = 53.507 kN.
#[test]
fn a_free_pile_turns_in_the_ground_or_yields_in_it() {
    let free = PileBromsCohesiveInput { head: PileHead::Free, arm: 1.0, ..input() };
    let short = check(free);
    assert_eq!((short.mechanism, short.intermediate_capacity), (Mechanism::Short, None));
    let [above, below] = moments(short.capacity, 1.0);
    close(above, below);
    close(short.capacity, 95_522.516463);
    assert!(above < 200.0e3);

    let long = check(PileBromsCohesiveInput { plastic_moment: 100.0e3, ..free });
    assert_eq!(long.mechanism, Mechanism::Long);
    close(long.capacity, 53_507.266570);
    close(moments(long.capacity, 1.0)[0], 100.0e3);
    // The nearer the force to the ground, the more the pile carries.
    assert!(check(PileBromsCohesiveInput { arm: 0.0, ..free }).capacity > short.capacity);
}

#[test]
fn a_pile_without_ground_or_strength_is_refused() {
    for wrong in [
        PileBromsCohesiveInput { length: 0.75, ..input() },
        PileBromsCohesiveInput { pressure: PilePressure { strength_factor: 0.0, unloaded_diameters: 1.5 }, ..input() },
        PileBromsCohesiveInput { pressure: PilePressure { strength_factor: 9.0, unloaded_diameters: -1.0 }, ..input() },
        PileBromsCohesiveInput { plastic_moment: 0.0, ..input() },
        PileBromsCohesiveInput { arm: f64::INFINITY, ..input() },
    ] {
        assert!(matches!(check_pile_broms_cohesive(&wrong), Err(AnalysisError::InvalidProperties { .. })));
    }
}
