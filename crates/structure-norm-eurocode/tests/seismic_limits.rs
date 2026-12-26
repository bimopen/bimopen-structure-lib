// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Limits of the seismic analyses in EN 1998-1, by hand.
use bimopen_structure_norm_api::SecondOrderLevel::{Amplified, Neglected, Nonlinear, NotAdmitted};
use bimopen_structure_norm_api::{PushoverBuilding, PushoverMode, SeismicLimitState, SeismicRules, UsageClass};
use bimopen_structure_norm_eurocode::Eurocode;

#[test]
fn the_limits_of_the_analyses_are_those_of_the_text() {
    let code = Eurocode::default();
    let mass = code.modal_mass().expect("§4.3.3.3.1(3)");
    assert_eq!((mass.total, mass.mode), (0.90, None));
    // (4.4): 4·0.4 = 1.6 s; 4·0.6 = 2.4 s, over 2.0 s.
    let admitted = |period, corner, regular| code.admits_lateral_forces(period, [corner, 2.0], regular).expect("(4.4)");
    assert!(admitted(1.6, 0.4, true) && !admitted(1.61, 0.4, true) && !admitted(1.6, 0.4, false));
    assert!(admitted(2.0, 0.6, true) && !admitted(2.1, 0.6, true));
    // (4.9): 2·√0.25 = 1 s.
    assert_eq!(code.approximate_period(0.25), Ok(1.0));
    // §4.4.2.2: 0.1 is still negligible, 0.2 still amplified by 1/0.8, 0.3 still admitted.
    let level = |theta| code.second_order(theta).expect("§4.4.2.2").level;
    assert_eq!([0.1, 0.2, 0.3, 0.31].map(level), [Neglected, Amplified, Nonlinear, NotAdmitted]);
    assert!((code.second_order(0.2).expect("θ").amplification - 1.25).abs() < 1.0e-12);
    // (4.23): q beyond TC; (B.10) with q = 3: 1 + 2·0.5/0.4 = 3.5, and 1 + 2·0.5/0.1 = 11 held to 9.
    for (period, expected) in [(0.5, 3.0), (0.4, 3.5), (0.1, 9.0)] {
        assert!((code.displacement_ductility(3.0, period, 0.5).expect("μd") - expected).abs() < 1.0e-12, "{period}");
    }
    // The period not known, between 3 and 9; along X and Y, 2 and 9.
    assert_eq!(code.displacement_ductility_range(SeismicLimitState::LifeSafety, [3.0, 2.0]), Ok([2.0, 9.0]));
    assert!(code.displacement_ductility_range(SeismicLimitState::Damage, [3.0; 2]).is_err());
    assert!(code.pushover_forces(&PushoverMode { building: PushoverBuilding::Other, mass: 0.8, period: 0.5, corner_period: 0.5 }).is_err());
}

/// §4.4.2.1(1): resistance under the design action. §4.4.3.1: drifts alone at the damage limitation, and perhaps more for civil protection.
#[test]
fn the_strength_is_checked_at_the_ultimate_limit_state_alone() {
    let due = |usage, state| Eurocode::default().strength_due(usage, state).ok();
    assert_eq!((due(UsageClass::III, SeismicLimitState::LifeSafety), due(UsageClass::III, SeismicLimitState::Damage)), (Some(true), Some(false)));
    assert_eq!((due(UsageClass::IV, SeismicLimitState::Damage), due(UsageClass::II, SeismicLimitState::Collapse)), (None, None));
}
