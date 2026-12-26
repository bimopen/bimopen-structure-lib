// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, DriftInput, DriftLimit, DriftLimitKind, SeismicLimitState, UsageClass, check_drift};
use bimopen_structure_norm_api::SeismicRules;
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn drift_limits_cover_all_types_and_usage_classes() {
    let cases = [
        (DriftLimitKind::FragileRigid, 0.005),
        (DriftLimitKind::DuctileRigid, 0.0075),
        (DriftLimitKind::DamageTolerant, 0.01),
        (DriftLimitKind::OrdinaryMasonry, 0.002),
        (DriftLimitKind::ReinforcedMasonry, 0.003),
        (DriftLimitKind::ConfinedMasonry, 0.0025),
    ];
    for (kind, ratio) in cases {
        for (usage, limit_state, share) in [
            (UsageClass::I, SeismicLimitState::Damage, 1.0),
            (UsageClass::II, SeismicLimitState::Damage, 1.0),
            (UsageClass::III, SeismicLimitState::Operational, 2.0 / 3.0),
            (UsageClass::IV, SeismicLimitState::Operational, 2.0 / 3.0),
        ] {
            let limit = Ntc2018.drift_limit(kind, usage).expect("limit");
            assert_eq!(limit.limit_state, limit_state);
            assert!((limit.ratio - share * ratio).abs() < 1.0e-12);
        }
    }
}

#[test]
fn the_drift_is_over_the_height_of_the_storey() {
    let input = DriftInput { lower: [0.001, 0.002, 0.003], upper: [0.004, 0.006, 0.003], story_height: 1.0, limit: 0.005 };
    let result = check_drift(&input).expect("valid drift check");
    assert_eq!((result.drift, result.limit, result.satisfied), ([0.003, 0.004, 0.0], 0.005, true));
    assert!((result.utilization - 0.8).abs() < 1.0e-12);
    assert!(!check_drift(&DriftInput { limit: 0.003, ..input }).expect("valid drift check").satisfied);
}

#[test]
fn an_invalid_height_or_limit_returns_a_typed_error() {
    let input = DriftInput { lower: [0.0; 3], upper: [0.0; 3], story_height: 3.0, limit: 0.01 };
    for input in [DriftInput { story_height: 0.0, ..input }, DriftInput { limit: 0.0, ..input }] {
        assert!(matches!(check_drift(&input), Err(AnalysisError::InvalidProperties { .. })));
    }
}

#[test]
fn a_vertical_shortening_is_not_a_drift() {
    // 6 mm down and 3 mm sideways on 1 m: only 0.003/0.005 counts (NTC 2018 [7.3.11a]).
    let DriftLimit { ratio, .. } = Ntc2018.drift_limit(DriftLimitKind::FragileRigid, UsageClass::II).expect("limit");
    let input = DriftInput { lower: [0.0; 3], upper: [0.003, 0.0, -0.006], story_height: 1.0, limit: ratio };
    assert!((check_drift(&input).expect("drift").utilization - 0.6).abs() < 1.0e-12);
}
