// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Linear modal time-history analysis with constant-average-acceleration Newmark integration.

use crate::i18n::tr;
use crate::{AnalysisError, AnalysisModel, EntityKind, Settings, member_forces_from_displacements, shell_forces_from_displacements, solve_modal};
use serde::{Deserialize, Serialize};

const DOFS: usize = 6;

/// Zero means not given: the analysis refuses it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimeHistoryInput {
    pub time_step: f64,
    pub acceleration: [Vec<f64>; 3],
    pub damping_ratio: Option<f64>,
    pub mode_count: usize,
}

impl TimeHistoryInput {
    pub(crate) fn damping(&self) -> Result<f64, AnalysisError> {
        let missing = || AnalysisError::MissingVerificationData { element: tr("Analisi nel tempo").into(), data: "smorzamento" };
        self.damping_ratio.ok_or_else(missing)
    }
}

impl Default for TimeHistoryInput {
    fn default() -> Self {
        Self { time_step: 0.0, acceleration: std::array::from_fn(|_| Vec::new()), damping_ratio: None, mode_count: 0 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModalNewmarkState {
    pub displacement: f64,
    pub velocity: f64,
    pub acceleration: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimeHistorySample {
    pub time: f64,
    pub displacements: [Vec<[f64; DOFS]>; 3],
    pub members: [Vec<([f64; DOFS * 2], [f64; DOFS * 2])>; 3],
    pub shells: [Vec<crate::ShellResult>; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimeHistoryResult {
    pub samples: Vec<TimeHistorySample>,
    pub peaks: [Vec<[f64; DOFS]>; 3],
    pub member_peaks: [Vec<[f64; DOFS * 2]>; 3],
}

pub fn newmark_modal_step(
    state: ModalNewmarkState,
    angular_frequency: f64,
    damping_ratio: f64,
    time_step: f64,
    load: f64,
) -> Result<ModalNewmarkState, AnalysisError> {
    let values = [state.displacement, state.velocity, state.acceleration, angular_frequency, damping_ratio, time_step, load];
    if !values.iter().all(|value| value.is_finite()) || angular_frequency < 0.0 || damping_ratio < 0.0 || time_step <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let displacement_predictor = state.displacement + time_step * state.velocity + time_step * time_step * state.acceleration / 4.0;
    let velocity_predictor = state.velocity + time_step * state.acceleration / 2.0;
    let denominator = 1.0 + damping_ratio * angular_frequency * time_step + angular_frequency.powi(2) * time_step * time_step / 4.0;
    let acceleration = (load - 2.0 * damping_ratio * angular_frequency * velocity_predictor - angular_frequency.powi(2) * displacement_predictor) / denominator;
    Ok(ModalNewmarkState {
        displacement: displacement_predictor + time_step * time_step * acceleration / 4.0,
        velocity: velocity_predictor + time_step * acceleration / 2.0,
        acceleration,
    })
}

pub fn solve_time_history(model: &AnalysisModel, input: &TimeHistoryInput, settings: &Settings) -> Result<TimeHistoryResult, AnalysisError> {
    let damping_ratio = input.damping()?;
    let sample_count = input.acceleration[0].len();
    let valid = input.time_step.is_finite()
        && input.time_step > 0.0
        && damping_ratio.is_finite()
        && damping_ratio >= 0.0
        && input.mode_count > 0
        && sample_count >= 2
        && input.acceleration.iter().all(|axis| axis.len() == sample_count && axis.iter().all(|value| value.is_finite()));
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let modal = solve_modal(model, input.mode_count, settings)?;
    let mut states = modal
        .modes
        .iter()
        .map(|mode| {
            std::array::from_fn::<_, 3, _>(|axis| ModalNewmarkState {
                acceleration: -mode.participation_factor[axis] * input.acceleration[axis][0],
                ..Default::default()
            })
        })
        .collect::<Vec<_>>();
    let zero = vec![[0.0; DOFS]; model.nodes.len()];
    let mut samples = Vec::with_capacity(sample_count);
    let mut peaks = std::array::from_fn(|_| zero.clone());
    let mut member_peaks: [Vec<[f64; DOFS * 2]>; 3] = std::array::from_fn(|_| vec![[0.0; DOFS * 2]; model.members.len()]);
    let initial_displacements = std::array::from_fn(|_| zero.clone());
    let (initial_members, initial_shells) = recover_forces(model, &initial_displacements)?;
    samples.push(TimeHistorySample { time: 0.0, displacements: initial_displacements, members: initial_members, shells: initial_shells });
    for step in 1..sample_count {
        let mut displacements = std::array::from_fn(|_| zero.clone());
        for (mode_index, mode) in modal.modes.iter().enumerate() {
            for axis in 0..3 {
                let load = -mode.participation_factor[axis] * input.acceleration[axis][step];
                states[mode_index][axis] = newmark_modal_step(states[mode_index][axis], mode.angular_frequency, damping_ratio, input.time_step, load)?;
                let displacement = states[mode_index][axis].displacement;
                for (node, output) in displacements[axis].iter_mut().enumerate() {
                    for (dof, value) in output.iter_mut().enumerate() {
                        *value += mode.shape[node][dof] * displacement;
                    }
                }
            }
        }
        for axis in 0..3 {
            for node in 0..model.nodes.len() {
                for dof in 0..DOFS {
                    let value = displacements[axis][node][dof];
                    if value.abs() > peaks[axis][node][dof].abs() {
                        peaks[axis][node][dof] = value;
                    }
                }
            }
        }
        let (members, shells) = recover_forces(model, &displacements)?;
        for axis in 0..3 {
            for (member, forces) in members[axis].iter().enumerate() {
                for (dof, peak) in member_peaks[axis][member].iter_mut().enumerate() {
                    if forces.0[dof].abs() > peak.abs() {
                        *peak = forces.0[dof];
                    }
                }
            }
        }
        samples.push(TimeHistorySample { time: step as f64 * input.time_step, displacements, members, shells });
    }
    Ok(TimeHistoryResult { samples, peaks, member_peaks })
}

pub(crate) fn recover_forces(
    model: &AnalysisModel,
    displacements: &[Vec<[f64; DOFS]>; 3],
) -> Result<([Vec<([f64; DOFS * 2], [f64; DOFS * 2])>; 3], [Vec<crate::ShellResult>; 3]), AnalysisError> {
    let members = [
        member_forces_from_displacements(model, &displacements[0])?,
        member_forces_from_displacements(model, &displacements[1])?,
        member_forces_from_displacements(model, &displacements[2])?,
    ];
    let shells = [
        shell_forces_from_displacements(model, &displacements[0])?,
        shell_forces_from_displacements(model, &displacements[1])?,
        shell_forces_from_displacements(model, &displacements[2])?,
    ];
    Ok((members, shells))
}
