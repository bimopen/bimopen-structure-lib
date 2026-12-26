// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[path = "common/material.rs"]
mod material;

use bimopen_structure::{AnalysisError, MaterialData, check_fibre, check_frcm};
use bimopen_structure_norm_ntc2018::Ntc2018;

#[test]
fn fibre_design_values_follow_environment_and_gamma() {
    let data = MaterialData {
        fibre_elastic_modulus: 230.0e9,
        fibre_environment_factor: 0.8,
        fibre_gamma: 1.6,
        fibre_strength: 3200.0e6,
        fibre_strain: 0.014,
        ..material::data()
    };
    // CNR-DT 200 R1/2013: the modulus is the mean one, without factors (§3.3.3(4)); strength and strain are
    // ηa·Xk/γf (3.2): 0.8·3200/1.6 = 1600 MPa and 0.8·0.014/1.6 = 0.007.
    let check = check_fibre(&data, 1500.0e6, 0.0069, &Ntc2018).expect("valid fibre check");
    assert_eq!(check.design_elastic_modulus, 230.0e9);
    assert_eq!(check.design_strength, 1600.0e6);
    assert!(check.satisfied);
    assert!(!check_fibre(&data, 1700.0e6, 0.0069, &Ntc2018).expect("excess stress").satisfied);
    assert!(!check_fibre(&data, 1500.0e6, 0.0071, &Ntc2018).expect("excess strain").satisfied);
}

#[test]
fn fibre_rejects_invalid_gamma_and_environment_factor() {
    for (gamma, environment) in [(0.0, 0.95), (0.9, 0.95), (1.1, 0.4), (1.1, 1.01)] {
        let data = MaterialData { fibre_gamma: gamma, fibre_environment_factor: environment, ..material::data() };
        assert!(matches!(check_fibre(&data, 0.0, 0.0, &Ntc2018), Err(AnalysisError::InvalidProperties { .. })));
    }
    // A proven protection can bring ηa to 1 (§3.5.1(7)).
    let data = MaterialData { fibre_environment_factor: 1.0, ..material::data() };
    assert!(check_fibre(&data, 0.0, 0.0, &Ntc2018).is_ok());
}

#[test]
fn frcm_design_strength_and_ultimate_limit_are_checked() {
    let data = MaterialData {
        fibre_elastic_modulus: 200.0e9,
        fibre_environment_factor: 0.8,
        fibre_gamma: 1.6,
        frcm_conventional_limit: 1200.0e6,
        frcm_ultimate_stress: 550.0e6,
        fibre_strain: 0.01,
        ..material::data()
    };
    // CNR-DT 215/2018 §3.1: the conventional limit is held to σu, then (3.1) takes ηa/γm of it: 0.5·550 = 275 MPa, and
    // the strain is that stress over the modulus of the dry fabric, 275/200000 = 0.001375.
    let check = check_frcm(&data, 270.0e6, 0.00137, &Ntc2018).expect("valid FRCM check");
    assert_eq!(check.design_elastic_modulus, 200.0e9);
    assert_eq!(check.design_strength, 275.0e6);
    assert!(check.satisfied);
    assert!(!check_frcm(&data, 280.0e6, 0.00137, &Ntc2018).expect("stress exceeded").satisfied);
    assert!(!check_frcm(&data, 270.0e6, 0.00138, &Ntc2018).expect("strain exceeded").satisfied);
    // With σu = 2000 MPa the conventional limit governs: 0.5·1200 = 600 MPa; ηa can reach 1 (§3.2).
    let data = MaterialData { frcm_ultimate_stress: 2000.0e6, ..data };
    assert_eq!(check_frcm(&data, 0.0, 0.0, &Ntc2018).expect("conventional limit").design_strength, 600.0e6);
    assert!(check_frcm(&MaterialData { fibre_environment_factor: 1.0, ..data }, 0.0, 0.0, &Ntc2018).is_ok());
    assert!(check_frcm(&MaterialData { fibre_gamma: 0.9, ..data }, 0.0, 0.0, &Ntc2018).is_err());
}
