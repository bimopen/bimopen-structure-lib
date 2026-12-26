// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, InfillSeismicActionInput, InfillSeismicActionResult, SiteHazard};
use bimopen_structure_norm_api::SeismicRules;
use bimopen_structure_norm_ntc2018::Ntc2018;

fn check_infill_seismic_action(input: &InfillSeismicActionInput) -> Result<InfillSeismicActionResult, AnalysisError> {
    bimopen_structure::check_infill_seismic_action(input, &Ntc2018)
}

/// SS of subsoil B for F0 = 2.5.
fn subsoil_b(ground_acceleration_ratio: f64) -> f64 {
    let hazard = SiteHazard { ag: ground_acceleration_ratio * 9.81, f0: 2.5, tc_star: 0.3 };
    Ntc2018.stratigraphic_factor(hazard, &"B".into()).expect("SS")
}

fn input() -> InfillSeismicActionInput {
    InfillSeismicActionInput {
        ground_acceleration_ratio: 0.25,
        soil_factor: 1.0,
        topographic_factor: 1.0,
        element_period: 0.2,
        building_period: 0.5,
        centre_height: 6.0,
        building_height: 12.0,
        weight: 20_000.0,
        behaviour_factor: 2.0,
        isolated_structure: false,
    }
}

#[test]
fn infill_action_matches_two_independent_hand_calculations() {
    let first = check_infill_seismic_action(&input()).expect("first infill example");
    assert!((first.soil_factor - 1.0).abs() < 1.0e-12);
    assert!((first.topographic_factor - 1.0).abs() < 1.0e-12);
    assert!((first.acceleration_ratio - 0.7022058823529412).abs() < 1.0e-12);
    assert!((first.force - 7_022.058823529412).abs() < 1.0e-9);

    let second = check_infill_seismic_action(&InfillSeismicActionInput {
        ground_acceleration_ratio: 0.3,
        soil_factor: subsoil_b(0.3),
        topographic_factor: Ntc2018.topographic_factor(&"T4".into()).expect("T4"),
        element_period: 0.5,
        centre_height: 12.0,
        weight: 10_000.0,
        ..input()
    })
    .expect("resonance and site amplification example");
    assert!((second.soil_factor - 1.1).abs() < 1.0e-12);
    assert!((second.topographic_factor - 1.4).abs() < 1.0e-12);
    assert!((second.acceleration_ratio - 2.541).abs() < 1.0e-12);
    assert!((second.force - 12_705.0).abs() < 1.0e-9);
}

#[test]
fn infill_action_enforces_lower_bound_and_isolated_height() {
    let lower_bound = check_infill_seismic_action(&InfillSeismicActionInput {
        ground_acceleration_ratio: 0.3,
        soil_factor: subsoil_b(0.3),
        topographic_factor: Ntc2018.topographic_factor(&"T4".into()).expect("T4"),
        element_period: 3.0,
        ..input()
    })
    .expect("lower-bound example");
    assert!((lower_bound.acceleration_ratio - 0.462).abs() < 1.0e-12);
    assert!((lower_bound.force - 4_620.0).abs() < 1.0e-9);

    let isolated = check_infill_seismic_action(&InfillSeismicActionInput { isolated_structure: true, ..input() }).expect("isolated-structure example");
    assert!((isolated.acceleration_ratio - 0.4264705882352941).abs() < 1.0e-12);
}

#[test]
fn infill_action_rejects_invalid_or_unsupported_data() {
    assert!(matches!(
        check_infill_seismic_action(&InfillSeismicActionInput { behaviour_factor: 0.0, ..input() }),
        Err(AnalysisError::InvalidProperties { .. })
    ));
    assert!(check_infill_seismic_action(&InfillSeismicActionInput { centre_height: 13.0, ..input() }).is_err());
    assert!(check_infill_seismic_action(&InfillSeismicActionInput { soil_factor: f64::NAN, ..input() }).is_err());
    assert!(check_infill_seismic_action(&InfillSeismicActionInput { topographic_factor: 0.0, ..input() }).is_err());
}
