// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{AnalysisError, InfillArchInput, check_infill_arch_mechanism};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn input() -> InfillArchInput {
    InfillArchInput { height: 3.0, length: 2.0, connected_thickness: 0.2, weight: 100_000.0, masonry_strength: 5.0e6, seismic_force: 20_000.0 }
}

#[test]
fn arch_mechanism_matches_two_independent_hand_calculations() {
    let first = check_infill_arch_mechanism(&input(), &Ntc2018).expect("first arch example");
    assert!((first.base_stress - 250_000.0).abs() < 1.0e-9);
    assert!((first.middle_stress - 125_000.0).abs() < 1.0e-9);
    assert!((first.base_moment - 9_411.764705882355).abs() < 1.0e-9);
    assert!((first.middle_moment - 4_852.941176470589).abs() < 1.0e-9);
    assert!((first.distributed_capacity - 8_496.73202614379).abs() < 1.0e-9);
    assert!((first.force_capacity - 25_490.19607843137).abs() < 1.0e-9);
    assert!((first.utilization - 0.7846153846153846).abs() < 1.0e-12);
    assert!(first.satisfied);

    let second = check_infill_arch_mechanism(&InfillArchInput { weight: 50_000.0, ..input() }, &Ntc2018).expect("reduced-weight arch example");
    assert!((second.base_moment - 4_852.941176470589).abs() < 1.0e-9);
    assert!((second.middle_moment - 2_463.235294117648).abs() < 1.0e-9);
    assert!((second.distributed_capacity - 4_346.405228758171).abs() < 1.0e-9);
    assert!((second.force_capacity - 13_039.215686274512).abs() < 1.0e-9);
    assert!((second.utilization - 1.5338345864661654).abs() < 1.0e-12);
    assert!(!second.satisfied);
}

#[test]
fn arch_mechanism_handles_zero_capacity_and_invalid_data() {
    let zero = check_infill_arch_mechanism(&InfillArchInput { weight: 0.0, seismic_force: 1_000.0, ..input() }, &Ntc2018).expect("zero-weight example");
    assert_eq!(zero.force_capacity, 0.0);
    assert!(zero.utilization.is_infinite());
    assert!(!zero.satisfied);

    assert!(matches!(check_infill_arch_mechanism(&InfillArchInput { weight: 2_000_000.0, ..input() }, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
    assert!(check_infill_arch_mechanism(&InfillArchInput { height: 0.0, ..input() }, &Ntc2018).is_err());
    assert!(check_infill_arch_mechanism(&InfillArchInput { seismic_force: f64::NAN, ..input() }, &Ntc2018).is_err());
}
