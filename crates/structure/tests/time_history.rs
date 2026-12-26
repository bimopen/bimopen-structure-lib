// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::{
    AnalysisError, AnalysisModel, Material, ModalNewmarkState, NonlinearTimeHistorySettings, ProjectData, Section, Settings, Support, TimeHistoryInput,
    UncarriedAnalysis, member_forces_from_displacements, newmark_modal_step, solve_modal, solve_nonlinear_time_history, solve_time_history, uncarried_analyses,
};
use common::{member, node};

#[test]
fn newmark_matches_constant_acceleration_kinematics() {
    let mut state = ModalNewmarkState { acceleration: 2.0, ..Default::default() };
    for _ in 0..10 {
        state = newmark_modal_step(state, 0.0, 0.0, 0.1, 2.0).expect("zero-frequency Newmark");
    }
    assert!((state.displacement - 1.0).abs() < 1.0e-12);
    assert!((state.velocity - 2.0).abs() < 1.0e-12);
    assert!((state.acceleration - 2.0).abs() < 1.0e-12);
}

#[test]
fn newmark_preserves_undamped_free_vibration_over_one_period() {
    let omega = 2.0 * std::f64::consts::PI;
    let mut state = ModalNewmarkState { displacement: 1.0, velocity: 0.0, acceleration: -omega * omega };
    for _ in 0..1_000 {
        state = newmark_modal_step(state, omega, 0.0, 0.001, 0.0).expect("free-vibration Newmark");
    }
    assert!((state.displacement - 1.0).abs() < 1.0e-4, "displacement={}", state.displacement);
    assert!(state.velocity.abs() < 1.0e-3, "velocity={}", state.velocity);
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
fn modal_history_combines_shape_participation_and_newmark_response() {
    let model = axial_model();
    let mode = solve_modal(&model, 1, &Settings::default()).expect("modal").modes.remove(0);
    let input =
        TimeHistoryInput { time_step: 0.0005, acceleration: [vec![0.0; 201], vec![0.0; 201], vec![1.0; 201]], damping_ratio: Some(0.05), mode_count: 1 };
    let result = solve_time_history(&model, &input, &Settings::default()).expect("time history");
    let mut state = ModalNewmarkState { acceleration: -mode.participation_factor[2], ..Default::default() };
    let mut expected_peak = 0.0_f64;
    for _ in 1..201 {
        state = newmark_modal_step(state, mode.angular_frequency, 0.05, 0.0005, -mode.participation_factor[2]).expect("expected modal response");
        expected_peak = expected_peak.max((mode.shape[1][2] * state.displacement).abs());
    }
    let expected = mode.shape[1][2] * state.displacement;
    let actual = result.samples.last().expect("last sample").displacements[2][1][2];
    assert!((actual - expected).abs() < 1.0e-12);
    let last = result.samples.last().expect("last sample");
    let expected_force = member_forces_from_displacements(&model, &last.displacements[2]).expect("member force recovery").remove(0).0;
    assert_eq!(last.members[2][0].0, expected_force);
    assert!(result.member_peaks[2][0].iter().any(|value| value.abs() > 0.0));
    assert_eq!(result.samples.len(), 201);
    assert!((result.peaks[2][1][2].abs() - expected_peak).abs() < 1.0e-12);
    assert_eq!(result.samples[0].displacements[2][1][2], 0.0);
}

#[test]
fn a_damping_that_nobody_gave_is_refused() {
    let input = TimeHistoryInput { time_step: 0.01, acceleration: std::array::from_fn(|_| vec![0.0; 2]), mode_count: 1, ..Default::default() };
    let linear = solve_time_history(&axial_model(), &input, &Settings::default()).err();
    let nonlinear = solve_nonlinear_time_history(&axial_model(), &input, &NonlinearTimeHistorySettings::default(), &Settings::default()).err();
    for refusal in [linear, nonlinear] {
        assert!(matches!(refusal, Some(AnalysisError::MissingVerificationData { .. })), "{refusal:?}");
    }
    let project = ProjectData::default();
    assert_eq!(project.spectrum.damping_ratio, 0.0);
    // The damping alone asks for no analysis in time.
    let mut model = axial_model();
    model.project.time_history.damping_ratio = Some(0.05);
    assert!(!uncarried_analyses(&model).contains(&UncarriedAnalysis::TimeHistory));
    model.project.time_history.time_step = 0.01;
    assert!(uncarried_analyses(&model).contains(&UncarriedAnalysis::TimeHistory));
}

#[test]
fn time_history_validates_sampling_and_newmark_parameters() {
    let model = axial_model();
    let invalid = TimeHistoryInput { time_step: 0.01, acceleration: [vec![0.0], vec![0.0, 0.0], vec![0.0, 0.0]], damping_ratio: Some(0.05), mode_count: 1 };
    assert!(matches!(solve_time_history(&model, &invalid, &Settings::default()), Err(AnalysisError::InvalidProperties { .. })));
    assert!(newmark_modal_step(ModalNewmarkState::default(), 1.0, 0.05, 0.0, 0.0).is_err());
}
