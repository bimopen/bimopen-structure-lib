// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{AnalysisError, FoundationPressureInput, foundation_contact_pressure};
use common::close;

fn input() -> FoundationPressureInput {
    FoundationPressureInput { axial_force: 1.0e6, width: 2.0, length: 4.0, moment_width: 100_000.0, moment_length: 0.0 }
}

/// The pressure p·(1 − x/a − y/b)⁺ on a footing, x and y from its most pressed corner: the greatest pressure and the
/// eccentricities for a resultant of 1 MN. A pyramid of volume p·a·b/6, centroid a/4 and b/4, less the two like it
/// beyond the far edges.
fn corner_field(width: f64, length: f64, a: f64, b: f64) -> (f64, [f64; 2]) {
    let (beyond_width, beyond_length) = ((1.0 - width / a).max(0.0), (1.0 - length / b).max(0.0));
    let (first, second) = (beyond_width.powi(3), beyond_length.powi(3));
    let volume = 1.0 - first - second;
    let x = (a / 4.0 - first * (width + (a - width) / 4.0) - second * a * beyond_length / 4.0) / volume;
    let y = (b / 4.0 - first * b * beyond_width / 4.0 - second * (length + (b - length) / 4.0)) / volume;
    (6.0e6 / (a * b * volume), [width / 2.0 - x, length / 2.0 - y])
}

#[test]
fn contact_pressure_matches_two_independent_hand_calculations() {
    let first = foundation_contact_pressure(&input()).expect("single-axis eccentricity example");
    assert!((first.eccentricity_width - 0.1).abs() < 1.0e-12);
    assert_eq!(first.eccentricity_length, 0.0);
    assert!((first.average_pressure - 125_000.0).abs() < 1.0e-8);
    assert!((first.maximum_pressure - 162_500.0).abs() < 1.0e-8);
    assert!((first.minimum_pressure - 87_500.0).abs() < 1.0e-8);
    assert!(!first.uplift);

    let second = foundation_contact_pressure(&FoundationPressureInput { moment_width: 200_000.0, moment_length: 100_000.0, ..input() })
        .expect("biaxial eccentricity example");
    assert!((second.maximum_pressure - 218_750.0).abs() < 1.0e-8);
    assert!((second.minimum_pressure - 31_250.0).abs() < 1.0e-8);
    assert!(!second.uplift);
}

#[test]
fn contact_pressure_lifts_the_far_corner_and_rejects_invalid_data() {
    let uplift =
        foundation_contact_pressure(&FoundationPressureInput { moment_width: 300_000.0, moment_length: 200_000.0, ..input() }).expect("uplift example");
    // The ground does not pull: the corner that σ = N/A·(1 − 0.9 − 0.3) would give −25 kPa is lifted. The field
    // that carries the same resultant is zero at 2.44047 m and 14.5401 m along the two sides from the full corner.
    close(uplift.maximum_pressure, corner_field(2.0, 4.0, 2.440_472_742, 14.540_062_575).0, 1.0e-8);
    close(uplift.maximum_pressure, 275_744.322, 1.0e-8);
    assert_eq!(uplift.minimum_pressure, 0.0);
    assert!(uplift.uplift);

    assert!(matches!(foundation_contact_pressure(&FoundationPressureInput { axial_force: 0.0, ..input() }), Err(AnalysisError::InvalidProperties { .. })));
}

#[test]
fn contact_pressure_uses_absolute_corner_factors_for_every_moment_sign() {
    let negative = foundation_contact_pressure(&FoundationPressureInput { moment_width: -100_000.0, ..input() }).expect("negative moment");
    assert!((negative.eccentricity_width + 0.1).abs() < 1.0e-12);
    assert!((negative.maximum_pressure - 162_500.0).abs() < 1.0e-8);
    assert!((negative.minimum_pressure - 87_500.0).abs() < 1.0e-8);
    assert!(!negative.uplift);

    for (moment_width, moment_length) in [(-300_000.0, 200_000.0), (300_000.0, -200_000.0), (-300_000.0, -200_000.0)] {
        let check = foundation_contact_pressure(&FoundationPressureInput { moment_width, moment_length, ..input() }).expect("signed biaxial moments");
        close(check.maximum_pressure, 275_744.322, 1.0e-8);
        assert_eq!(check.minimum_pressure, 0.0);
        assert!(check.uplift);
    }
}

#[test]
fn partial_contact_along_one_side_is_a_triangle() {
    // e = 0.5 m > B/6: the triangle is 3·(B/2 − e) = 1.5 m wide, p = 2N/(3·L·(B/2 − e)) = 2·10⁶/(4·1.5) Pa.
    let check = foundation_contact_pressure(&FoundationPressureInput { moment_width: 500_000.0, ..input() }).expect("partial contact");
    close(check.maximum_pressure, 2.0e6 / 6.0, 1.0e-9);
    assert_eq!(check.minimum_pressure, 0.0);
    assert!(check.uplift);
    // The same along the length: e = 1.5 m, 3·(2 − 1.5) = 1.5 m, p = 2·10⁶/(2·1.5) Pa.
    let check = foundation_contact_pressure(&FoundationPressureInput { moment_width: 0.0, moment_length: 1.5e6, ..input() }).expect("partial contact");
    close(check.maximum_pressure, 2.0e6 / 3.0, 1.0e-9);
}

#[test]
fn partial_contact_along_both_sides_holds_the_resultant() {
    // One corner pressed, two and three of them, the field spread almost to the full contact, and a narrow strip.
    for (a, b) in [(1.6, 3.2), (1.0, 7.0), (5.0, 2.0), (2.5, 8.0), (3.9, 8.1), (0.02, 0.05)] {
        let (pressure, [width, length]) = corner_field(2.0, 4.0, a, b);
        let moments = FoundationPressureInput { moment_width: -width * 1.0e6, moment_length: length * 1.0e6, ..input() };
        let check = foundation_contact_pressure(&moments).expect("partial contact");
        close(check.maximum_pressure, pressure, 1.0e-8);
        assert_eq!(check.minimum_pressure, 0.0, "a={a}, b={b}");
        assert!(check.uplift);
    }
}

#[test]
fn a_resultant_out_of_the_footing_has_no_pressure_that_holds_it() {
    let check = foundation_contact_pressure(&FoundationPressureInput { moment_width: 1.0e6, ..input() }).expect("overturned");
    assert!(check.uplift && check.maximum_pressure.is_infinite());
}
