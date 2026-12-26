// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Expected values by hand from NTC 2018 [7.4.29]–[7.4.33].
use bimopen_structure::{AnalysisError, RcConfinedCore, RcConfinement, RcConfinementDuctilityInput, check_rc_confinement_ductility};
use bimopen_structure_norm_api::RcDetailRule;
use bimopen_structure_norm_eurocode::Eurocode;
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() <= 2.0e-5 * expected.abs(), "{actual} instead of {expected}");
}

/// 300×300, core 240×240 in Φ8/100 with two legs each way, eight tied bars 108 mm apart.
fn square() -> RcConfinement {
    RcConfinement {
        core: RcConfinedCore::Rectangular { sides: [0.24, 0.24], legs: [2, 2], tied_distances: vec![0.108; 8] },
        stirrup_diameter: 0.008,
        spacing: 0.10,
    }
}

fn input(curvature_demand: f64) -> RcConfinementDuctilityInput {
    RcConfinementDuctilityInput {
        confinement: square(),
        gross_width: 0.30,
        curvature_demand,
        normalized_axial: 0.2,
        web_mechanical_ratio: None,
        yield_strain: 0.00196,
        stirrup_strength: 391.3e6,
        concrete_strength: 14.17e6,
    }
}

#[test]
fn stirrups_of_a_column_base() {
    // α = 0.73·0.626736 = 0.457517; ωwd = 4·240·50.2655/(240²·100)·391.3/14.17 = 0.00837758·27.61468 = 0.231344.
    close(square().effectiveness(&Ntc2018).expect("share"), 0.457_517);
    close(square().mechanical_ratio(391.3e6, 14.17e6), 0.231_344);
    // μφ = 6: 30·6·0.2·0.00196·300/240 − 0.035 = 0.0532 against α·ωwd = 0.105844.
    let check = check_rc_confinement_ductility(&input(6.0), &Ntc2018).expect("column");
    assert_eq!(check.rule, RcDetailRule::SeismicColumnDuctility);
    close(check.limit, 0.0532);
    close(check.provided, 0.105_844);
    assert!(check.satisfied);
    // μφ = 12: 0.1764 − 0.035 = 0.1414.
    let severe = check_rc_confinement_ductility(&input(12.0), &Ntc2018).expect("column");
    close(severe.utilization, 0.1414 / 0.105_844);
    assert!(!severe.satisfied);
    // μφ = 1: 0.0147 − 0.035 < 0 asks for nothing.
    assert_eq!(check_rc_confinement_ductility(&input(1.0), &Ntc2018).expect("column").utilization, 0.0);
}

#[test]
fn edge_of_a_wall_adds_the_web_bars() {
    // ωv = 0.1: 30·6·0.3·0.00196·1.25 − 0.035 = 0.0973.
    let check = check_rc_confinement_ductility(&RcConfinementDuctilityInput { web_mechanical_ratio: Some(0.1), ..input(6.0) }, &Ntc2018).expect("wall edge");
    assert_eq!(check.rule, RcDetailRule::SeismicWallDuctility);
    close(check.limit, 0.0973);
}

#[test]
fn round_core() {
    // D0 = 400, Φ10/80: 4·78.5398/(400·80) = 0.00981748, ·27.61468 = 0.271107; hoops (1 − 80/800)² = 0.81, spiral 0.9.
    let round = |spiral| RcConfinement { core: RcConfinedCore::Circular { diameter: 0.40, spiral }, stirrup_diameter: 0.010, spacing: 0.08 };
    close(round(false).mechanical_ratio(391.3e6, 14.17e6), 0.271_107);
    close(round(false).effectiveness(&Ntc2018).expect("share"), 0.81);
    close(round(true).effectiveness(&Ntc2018).expect("share"), 0.9);
    assert_eq!(round(true).width(), 0.40);
}

#[test]
fn broken_data_are_refused() {
    let few = RcConfinement { core: RcConfinedCore::Rectangular { sides: [0.24, 0.24], legs: [2, 2], tied_distances: vec![0.2] }, ..square() };
    for wrong in [
        RcConfinementDuctilityInput { confinement: few, ..input(6.0) },
        RcConfinementDuctilityInput { gross_width: 0.20, ..input(6.0) },
        RcConfinementDuctilityInput { curvature_demand: f64::NAN, ..input(6.0) },
        RcConfinementDuctilityInput { concrete_strength: 0.0, ..input(6.0) },
    ] {
        assert!(check_rc_confinement_ductility(&wrong, &Ntc2018).is_err());
    }
}

#[test]
fn the_share_of_the_core_that_is_confined_is_of_the_code() {
    // Half of ωwd = 0.231344, whatever the distances.
    let check = check_rc_confinement_ductility(&input(6.0), &SampleCode).expect("column");
    close(check.provided, 0.115_672);
    assert_eq!(check.limit, 0.1);
    let hoops = RcConfinement { core: RcConfinedCore::Circular { diameter: 0.40, spiral: false }, stirrup_diameter: 0.010, spacing: 0.08 };
    // 0.3·0.271107.
    let round = check_rc_confinement_ductility(&RcConfinementDuctilityInput { confinement: hoops, gross_width: 0.45, ..input(6.0) }, &SampleCode);
    close(round.expect("round column").provided, 0.081_332);
    assert!(matches!(check_rc_confinement_ductility(&input(6.0), &Eurocode::default()), Err(AnalysisError::Norm { .. })));
}
