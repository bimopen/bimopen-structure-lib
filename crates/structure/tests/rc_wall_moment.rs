// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, RcWallMomentDiagramInput, rc_wall_shifted_moment_at};

fn input() -> RcWallMomentDiagramInput {
    RcWallMomentDiagramInput { wall_height: 9.0, critical_height: 1.5, base_moment: 300_000.0, top_moment: 100_000.0 }
}

#[test]
fn rc_wall_moment_matches_hand_calculated_shifted_points() {
    for (height, source_height, expected) in
        [(0.0, 0.0, 300_000.0), (1.5, 0.0, 300_000.0), (4.5, 3.0, 233_333.333333333), (7.5, 6.0, 166_666.666666667), (9.0, 7.5, 133_333.333333333)]
    {
        let point = rc_wall_shifted_moment_at(&input(), height).expect("valid shifted moment");
        assert!((point.source_height - source_height).abs() < 1.0e-12, "height={height}");
        assert!((point.moment - expected).abs() < 1.0e-8, "height={height}");
    }
}

#[test]
fn rc_wall_moment_preserves_sign_and_validates_data() {
    let negative = RcWallMomentDiagramInput { base_moment: -300_000.0, top_moment: -100_000.0, ..input() };
    let point = rc_wall_shifted_moment_at(&negative, 4.5).expect("negative moment envelope");
    assert!((point.moment + 233_333.333333333).abs() < 1.0e-8);

    assert!(matches!(rc_wall_shifted_moment_at(&input(), 10.0), Err(AnalysisError::InvalidProperties { .. })));
    assert!(rc_wall_shifted_moment_at(&RcWallMomentDiagramInput { critical_height: -0.1, ..input() }, 0.0).is_err());
    assert!(rc_wall_shifted_moment_at(&RcWallMomentDiagramInput { wall_height: 0.0, ..input() }, 0.0).is_err());
    assert!(rc_wall_shifted_moment_at(&input(), f64::NAN).is_err());
}
