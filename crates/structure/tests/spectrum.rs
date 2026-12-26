// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{
    AnalysisError, AnalysisModel, LinkElement, Material, ResponseSpectrum, Section, Settings, SpectrumPoint, Support, UniaxialKind, UniaxialMaterial,
    cqc_correlation, cqc_sum, modal_response, solve_modal, solve_response_spectrum,
};
use common::{member, node};

fn spectrum() -> ResponseSpectrum {
    ResponseSpectrum {
        points: vec![SpectrumPoint { period: 1.0, pseudo_acceleration: 100.0 }, SpectrumPoint { period: 2.0, pseudo_acceleration: 300.0 }],
        damping_ratio: 0.05,
    }
}

fn axial_model() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.materials.push(Material::steel("Steel"));
    model.sections.push(Section { name: "Axial section".into(), area: 0.01, iy: 1.0e-4, iz: 1.0e-4, it: 1.0e-4, ..Default::default() });
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [0.0, 0.0, 3.0], Support { ux: true, uy: true, uz: false, rx: true, ry: true, rz: true });
    member(&mut model, 0, 1, 0);
    model
}

#[test]
fn spectrum_interpolates_and_uses_endpoint_values() {
    let spectrum = spectrum();
    assert_eq!(spectrum.evaluate(1.5).expect("interpolated spectrum"), 200.0);
    assert_eq!(spectrum.evaluate(0.5).expect("lower endpoint"), 100.0);
    assert_eq!(spectrum.evaluate(3.0).expect("upper endpoint"), 300.0);
}

#[test]
fn single_mode_response_matches_hand_calculation() {
    // One free axial degree of freedom with a lumped nodal mass and a massless bar.
    // k = E·A/L = 210e9 Pa · 0.01 m² / 3 m = 7.0e8 N/m; m = 4.0e7 kg.
    // ω² = k/m = 17.5 s⁻²; T = 2π/√17.5 = 1.50197 s.
    // Sa(T) = 100 + (T − 1)·200 = 200.394 m/s² (linear branch of the test spectrum).
    // A single free DOF has Γ·φ = 1, so u = Sa/ω² = 200.394 / 17.5 = 11.4511 m.
    let mut model = axial_model();
    model.materials[0].density = 0.0;
    model.nodes[1].mass[2] = 4.0e7;
    let result = solve_response_spectrum(&model, 1, &spectrum(), 0.05, &Settings::default()).expect("one spectral response");
    let omega2: f64 = 210.0e9 * 0.01 / 3.0 / 4.0e7;
    let period = 2.0 * std::f64::consts::PI / omega2.sqrt();
    let expected = (100.0 + (period - 1.0) * 200.0) / omega2;
    assert!((expected - 11.4511).abs() < 1.0e-3);
    assert!((result.combined[2][1][2] - expected).abs() / expected < 1.0e-6);
    assert_eq!(result.combined[0][1][2], 0.0);
    // Axial force N = k·u = 7.0e8 · 11.4511 = 8.0158e9 N, at both ends of the bar.
    let axial = result.member_responses[2][0].0;
    assert!((axial[0].abs() - 7.0e8 * expected).abs() / (7.0e8 * expected) < 1.0e-6);
    assert!((axial[6].abs() - 7.0e8 * expected).abs() / (7.0e8 * expected) < 1.0e-6);
}

/// Two lumped masses on two axial springs along X (a two-storey shear chain), NTC 2018 §7.3.3.1.
fn two_mode_chain() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.materials.push(Material { density: 0.0, ..Material::steel("Steel") });
    model.sections.push(Section { name: "Axial section".into(), area: 0.01, iy: 1.0e-4, iz: 1.0e-4, it: 1.0e-4, ..Default::default() });
    let free_x = Support { ux: false, uy: true, uz: true, rx: true, ry: true, rz: true };
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [3.0, 0.0, 0.0], free_x);
    node(&mut model, [6.0, 0.0, 0.0], free_x);
    // An isolated restrained node that only widens the plan to 4 m along Y.
    node(&mut model, [0.0, 4.0, 0.0], Support::FIXED);
    member(&mut model, 0, 1, 0);
    member(&mut model, 1, 2, 0);
    model.nodes[1].mass[0] = 4.0e7;
    model.nodes[2].mass[0] = 4.0e7;
    model
}

#[test]
fn forces_are_combined_mode_by_mode_not_recovered_from_combined_displacements() {
    // k = 7.0e8 N/m per spring, m = 4.0e7 kg per node; K = k·[[2, −1], [−1, 1]], M = m·I.
    // λ = (k/m)·(3 ∓ √5)/2 = 17.5·0.381966 = 6.68441 s⁻² and 17.5·2.618034 = 45.8156 s⁻².
    // T1 = 2π/√6.68441 = 2.430 s → Sa = 300 m/s²; T2 = 2π/√45.8156 = 0.928 s → Sa = 100 m/s².
    // φ1 = (1, 1.618034), φ2 = (1, −0.618034); Γi = Σφ/Σφ²: Γ1 = 0.723607, Γ2 = 0.276393.
    // ui = Γi·φi·Sai/λi: u(1) = 32.4764·(1, 1.618034) m, u(2) = 0.603275·(1, −0.618034) m.
    // Upper spring elongation per mode: 32.4764·0.618034 = 20.0716 m and 0.603275·(−1.618034) = −0.976118 m.
    // Base spring elongation per mode: 32.4764 m and 0.603275 m.
    // ρ12 = ρ(β = ω1/ω2 = 0.381966, ξ = 0.05) from eq. 7.3.4; E = (ΣΣ ρij·Ei·Ej)^½ (eq. 7.3.3).
    let model = two_mode_chain();
    let result = solve_response_spectrum(&model, 2, &spectrum(), 0.05, &Settings::default()).expect("two-mode response");
    let k = 210.0e9 * 0.01 / 3.0;
    let ratio = k / 4.0e7;
    let root5 = 5.0_f64.sqrt();
    let lambda = [ratio * (3.0 - root5) / 2.0, ratio * (3.0 + root5) / 2.0];
    let shape = [(1.0 + root5) / 2.0, (1.0 - root5) / 2.0];
    let sa = [300.0, 100.0];
    let scale: Vec<f64> = (0..2).map(|i| (1.0 + shape[i]) / (1.0 + shape[i] * shape[i]) * sa[i] / lambda[i]).collect();
    assert!((scale[0] - 32.4764).abs() < 1.0e-3 && (scale[1] - 0.603275).abs() < 1.0e-5);
    let rho = cqc_correlation(lambda[0].sqrt(), lambda[1].sqrt(), 0.05).expect("correlation");
    let combine = |a: f64, b: f64| (a * a + b * b + 2.0 * rho * a * b).sqrt();
    let upper = k * combine(scale[0] * (shape[0] - 1.0), scale[1] * (shape[1] - 1.0));
    let base = k * combine(scale[0], scale[1]);
    let top = combine(scale[0] * shape[0], scale[1] * shape[1]);
    assert!((result.combined[0][2][0] - top).abs() / top < 1.0e-5);
    assert!((result.member_responses[0][1].0[0] - upper).abs() / upper < 1.0e-5, "{} vs {upper}", result.member_responses[0][1].0[0]);
    assert!((result.member_responses[0][0].0[0] - base).abs() / base < 1.0e-5, "{:?} vs {base}", result.member_responses[0][0]);
    // The old recovery k·(|u2| − |u1|) from the combined displacements gives a smaller upper force.
    let recovered = k * (result.combined[0][2][0] - result.combined[0][1][0]);
    assert!(recovered < 0.999 * upper);
    // Base shear Vx = the base spring force; accidental torsion 0.05·Ly·Vx with Ly = 4 m (§7.2.6).
    assert!((result.accidental_torsion[0] - 0.05 * 4.0 * base).abs() / base < 1.0e-5);
    assert!(result.accidental_torsion[1].abs() < 1.0e-9);
}

#[test]
fn a_two_storey_chain_follows_the_complete_quadratic_combination_by_hand() {
    // Same chain, k = 7.0e8 N/m, m = 4.0e7 kg, k/m = 17.5 s⁻². [7.3.5b] with β = ω1/ω2 = (3 − √5)/2 = 0.381966, ξ = 0.05:
    // ρ = 8·0.0025·0.236068/(1.381966·(0.618034² + 4·0.0025·0.381966)) = 0.00472136/0.533142 = 0.0088557.
    // Γ²·Sa of the modes: 1.894427·4.0e7·300 = 2.273313e10 N and 0.105573·4.0e7·100 = 4.22291e8 N;
    // V = √(2.273313² + 0.0422291² + 2·0.0088557·2.273313·0.0422291)·1e10 = 2.274079e10 N.
    let model = two_mode_chain();
    let modal = solve_modal(&model, 2, &Settings::default()).expect("modes");
    // Shares of the 8.0e7 kg: 0.947214 and 0.052786, the whole mass.
    assert!((modal.modes[0].participation[0] - 0.947214).abs() < 1.0e-6 && (modal.modes[1].participation[0] - 0.052786).abs() < 1.0e-6);
    let response = modal_response(&model, &modal, &spectrum(), 0, 0).expect("modes along x");
    assert!((response.correlation[1] - 0.0088557).abs() < 1.0e-6 && (response.correlation[0] - 1.0).abs() < 1.0e-12);
    let shear = response.combined(|mode| mode.reactions[0][0]);
    assert!((shear - 2.274079e10).abs() / shear < 1.0e-5, "{shear}");
    // Every mode is in equilibrium: the reaction is the opposite of k·u of the first mass.
    for mode in &response.modes {
        assert!((mode.reactions[0][0] + 7.0e8 * mode.displacements[1][0]).abs() / shear < 1.0e-9);
    }
}

#[test]
fn cqc_correlation_and_sum_match_hand_calculation() {
    let beta = 0.5;
    let xi2 = 0.05_f64.powi(2);
    let expected = 8.0 * xi2 * (1.0 + beta) * beta.powf(1.5) / ((1.0 - beta * beta).powi(2) + 4.0 * xi2 * beta * (1.0 + beta * beta) + 8.0 * xi2 * beta * beta);
    assert!((cqc_correlation(1.0, 2.0, 0.05).expect("correlation") - expected).abs() < 1.0e-12);
    assert!((cqc_sum(&[1.0, 2.0], &[1.0, 2.0], 0.05).expect("CQC sum") - (5.0 + 4.0 * expected).sqrt()).abs() < 1.0e-12);
    assert!(matches!(cqc_sum(&[1.0], &[0.0], 0.05), Err(AnalysisError::InvalidProperties { .. })));
}

#[test]
fn member_response_and_accidental_torsion_match_base_shear_formula() {
    let mut model = axial_model();
    model.nodes[1].position.x = 1.0;
    model.nodes[1].position.y = 2.0;
    let result = solve_response_spectrum(&model, 1, &spectrum(), 0.05, &Settings::default()).expect("member spectral response");
    assert_eq!(result.member_responses.len(), 3);
    let base = result.member_responses[0][0].1;
    assert!((result.accidental_torsion[0] - 0.05 * 2.0 * base[1]).abs() < 1.0e-9);
    assert!((result.accidental_torsion[1] - 0.05 * base[0]).abs() < 1.0e-9);
}

#[test]
fn nodal_spring_base_shear_is_included() {
    // One free DOF (ux of the top node) restrained by the bent bar and by a 1000 N/m nodal spring,
    // with a massless bar and a lumped mass m = 1.0e6 kg.
    // Bar stiffness k_b = 12·E·I/L³ = 12·210e9·1e-4/√13³ = 5.376e6 N/m, k = k_b + 1000 N/m.
    // ω² = k/m = 5.377 s⁻², T = 2.71 s > 2 s → Sa = 300 m/s² (upper endpoint of the spectrum).
    // Base shear = k·u = k·Sa/ω² = m·Sa = 1.0e6 · 300 = 3.0e8 N: the bar and the spring both
    // push back, so their contributions add (the spring force enters with the reaction sign).
    // Accidental torsion 0.05·Ly·Vx with Ly = 2 m: 0.05 · 2 · 3.0e8 = 3.0e7 N·m.
    let mut model = axial_model();
    model.materials[0].density = 0.0;
    model.nodes[0].position.y = 2.0;
    model.nodes[1].support = Support { ux: false, uy: true, uz: true, rx: true, ry: true, rz: true };
    model.nodes[1].springs[0] = 1000.0;
    model.nodes[1].mass[0] = 1.0e6;
    let result = solve_response_spectrum(&model, 1, &spectrum(), 0.05, &Settings::default()).expect("nodal spring spectral response");
    let stiffness = 12.0 * 210.0e9 * 1.0e-4 / 13.0_f64.powf(1.5) + 1000.0;
    assert!(2.0 * std::f64::consts::PI * (1.0e6 / stiffness).sqrt() > 2.0);
    let displacement = result.combined[0][1][0];
    assert!((displacement - 300.0 * 1.0e6 / stiffness).abs() / displacement < 1.0e-6);
    let expected = 0.05 * 2.0 * 3.0e8;
    assert!((result.accidental_torsion[0] - expected).abs() / expected < 1.0e-6, "{} vs {expected}", result.accidental_torsion[0]);
}

#[test]
fn an_elastic_link_to_the_ground_has_its_share_of_the_reactions() {
    // One mass on a cantilever (3EI/L³) and a link to a fixed node 2 m away along Y: V = m·Sa, torsion 0.05·2·V.
    let mut model = AnalysisModel::default();
    model.materials.push(Material { density: 0.0, ..Material::steel("Steel") });
    model.sections.push(Section { name: "Column".into(), area: 0.01, iy: 1.0e-4, iz: 1.0e-4, it: 1.0e-4, ..Default::default() });
    let plane = Support { uy: true, uz: true, rx: true, rz: true, ..Support::FREE };
    let foot = node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    let head = node(&mut model, [0.0, 0.0, 3.0], plane);
    let ground = node(&mut model, [0.0, 2.0, 3.0], Support::FIXED);
    member(&mut model, foot, head, 0);
    model.nodes[head].mass[0] = 1.0e4;
    model.project.uniaxial_materials = vec![UniaxialMaterial { kind: UniaxialKind::Elastic, stiffness: 5.0e6, ..UniaxialMaterial::default() }];
    model.links = vec![LinkElement { start: head, end: ground, materials: [Some(0), None, None, None, None, None], ..LinkElement::default() }];
    let flat = ResponseSpectrum {
        points: vec![SpectrumPoint { period: 0.1, pseudo_acceleration: 2.0 }, SpectrumPoint { period: 9.0, pseudo_acceleration: 2.0 }],
        damping_ratio: 0.05,
    };
    let result = solve_response_spectrum(&model, 1, &flat, 0.05, &Settings::default()).expect("response");
    let total = 3.0 * 210.0e9 * 1.0e-4 / 27.0 + 5.0e6;
    assert!((result.combined[0][head][0] - 2.0e4 / total).abs() < 1.0e-6 * 2.0e4 / total);
    assert!((result.accidental_torsion[0] - 0.05 * 2.0 * 2.0e4).abs() < 1.0e-3, "{:?}", result.accidental_torsion);
    // The fixed node takes the share of the link, the foot the rest.
    let modal = solve_modal(&model, 1, &Settings::default()).expect("modes");
    let response = modal_response(&model, &modal, &flat, 0, 0).expect("along x");
    let share = 5.0e6 / total * 2.0e4;
    for (node, expected) in [(ground, share), (foot, 2.0e4 - share)] {
        assert!((response.combined(|mode| mode.reactions[node][0]) - expected).abs() < 1.0e-6 * expected);
    }
}
