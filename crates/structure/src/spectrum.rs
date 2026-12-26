// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Response-spectrum displacements and member/shell resultant recovery in SI units.

use crate::{
    AnalysisError, AnalysisModel, EntityKind, MemberResult, ModalResult, Results, Settings, elastic_support_forces_from_displacements, member_deformation_at,
    member_forces_from_displacements, shell_forces_from_displacements, shell_nodal_forces_from_displacements, solve_modal,
};
use serde::{Deserialize, Serialize};

const DOFS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpectrumPoint {
    pub period: f64,
    pub pseudo_acceleration: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResponseSpectrum {
    pub points: Vec<SpectrumPoint>,
    pub damping_ratio: f64,
}

impl ResponseSpectrum {
    pub fn evaluate(&self, period: f64) -> Result<f64, AnalysisError> {
        if self.damping_ratio == 0.0 && !self.points.is_empty() {
            return Err(AnalysisError::MissingVerificationData { element: crate::i18n::tr("spettro di risposta").into(), data: "smorzamento" });
        }
        if self.points.len() < 2
            || !period.is_finite()
            || period <= 0.0
            || !self.damping_ratio.is_finite()
            || self.damping_ratio <= 0.0
            || self.points.iter().any(|point| !point.period.is_finite() || point.period <= 0.0 || !point.pseudo_acceleration.is_finite())
            || self.points.windows(2).any(|pair| pair[0].period >= pair[1].period)
        {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
        }
        if period <= self.points[0].period {
            return Ok(self.points[0].pseudo_acceleration);
        }
        if period >= self.points[self.points.len() - 1].period {
            return Ok(self.points[self.points.len() - 1].pseudo_acceleration);
        }
        for pair in self.points.windows(2) {
            if period <= pair[1].period {
                let ratio = (period - pair[0].period) / (pair[1].period - pair[0].period);
                return Ok(pair[0].pseudo_acceleration + ratio * (pair[1].pseudo_acceleration - pair[0].pseudo_acceleration));
            }
        }
        Ok(self.points[self.points.len() - 1].pseudo_acceleration)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModalNodalResponse {
    pub frequency: f64,
    pub responses: [Vec<[f64; DOFS]>; 3],
}

/// The response of every mode to one direction of the ground motion, with its signs, and the correlation of the modes.
#[derive(Clone, Debug, PartialEq)]
pub struct DirectionalModes {
    pub modes: Vec<Results>,
    /// ρij by rows.
    pub correlation: Vec<f64>,
}

impl DirectionalModes {
    /// ΣiΣj ρij·Ai·Bj: the square of a combined effect when `a` and `b` are the same quantity.
    pub fn product(&self, a: impl Fn(&Results) -> f64, b: impl Fn(&Results) -> f64) -> f64 {
        self.product_of(&self.modes.iter().map(a).collect::<Vec<_>>(), &self.modes.iter().map(b).collect::<Vec<_>>())
    }

    /// The same sum for one value of each quantity for each mode.
    pub fn product_of(&self, a: &[f64], b: &[f64]) -> f64 {
        let rows = self.correlation.chunks(b.len().max(1));
        rows.zip(a).map(|(row, first)| first * row.iter().zip(b).map(|(rho, second)| rho * second).sum::<f64>()).sum()
    }

    /// The combined effect of one signed value for each mode.
    pub fn magnitude(&self, values: &[f64]) -> f64 {
        self.product_of(values, values).max(0.0).sqrt()
    }

    /// The combined effect of the modes: a magnitude, without a sign.
    pub fn combined(&self, value: impl Fn(&Results) -> f64 + Copy) -> f64 {
        self.product(value, value).max(0.0).sqrt()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResponseSpectrumResult {
    pub modal: Vec<ModalNodalResponse>,
    pub combined: [Vec<[f64; DOFS]>; 3],
    pub member_responses: [Vec<([f64; DOFS * 2], [f64; DOFS * 2])>; 3],
    pub shell_responses: [Vec<crate::ShellResult>; 3],
    pub accidental_torsion: [f64; 2],
}

/// `eccentricity` is the accidental one over the dimension of the building, `SeismicRules::accidental_eccentricity`.
pub fn solve_response_spectrum(
    model: &AnalysisModel,
    mode_count: usize,
    spectrum: &ResponseSpectrum,
    eccentricity: f64,
    settings: &Settings,
) -> Result<ResponseSpectrumResult, AnalysisError> {
    spectrum.evaluate(1.0)?;
    let modal = solve_modal(model, mode_count, settings)?;
    let directions = [
        modal_response(model, &modal, spectrum, 0, settings.load_case)?,
        modal_response(model, &modal, spectrum, 1, settings.load_case)?,
        modal_response(model, &modal, spectrum, 2, settings.load_case)?,
    ];
    // Every response quantity E (displacement, member force, shell
    // resultant, base shear) is computed mode by mode with its sign and only then combined,
    // E = (Σj Σi ρij·Ei·Ej)^½. Combining the displacements first and recovering forces from those
    // unsigned envelopes loses the relative sign of the modes and is not allowed.
    let combined: [Vec<[f64; DOFS]>; 3] = std::array::from_fn(|axis| {
        (0..model.nodes.len()).map(|node| std::array::from_fn(|dof| directions[axis].combined(|mode| mode.displacements[node][dof]))).collect()
    });
    if !combined.iter().flatten().flatten().all(|value: &f64| value.is_finite()) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let mut global: [Vec<Vec<[f64; DOFS * 2]>>; 3] = Default::default();
    for (axis, direction) in directions.iter().enumerate() {
        for mode in &direction.modes {
            global[axis].push(member_forces_from_displacements(model, &mode.displacements)?.into_iter().map(|(_, global)| global).collect());
        }
    }
    let member_responses = std::array::from_fn(|axis| {
        let direction: &DirectionalModes = &directions[axis];
        (0..model.members.len())
            .map(|member| {
                let local = std::array::from_fn(|index| direction.combined(|mode| mode.members[member].local_end_forces[index]));
                let turned = std::array::from_fn(|index| {
                    let values: Vec<f64> = global[axis].iter().map(|mode| mode[member][index]).collect();
                    direction.magnitude(&values)
                });
                (local, turned)
            })
            .collect()
    });
    let shell_responses = std::array::from_fn(|axis| {
        let direction: &DirectionalModes = &directions[axis];
        (0..model.shells.len())
            .map(|shell| crate::ShellResult {
                membrane_forces: std::array::from_fn(|index| direction.combined(|mode| mode.shells[shell].membrane_forces[index])),
                membrane_moments: std::array::from_fn(|axis| {
                    std::array::from_fn(|index| direction.combined(|mode| mode.shells[shell].membrane_moments[axis][index]))
                }),
                plate_moments: std::array::from_fn(|index| direction.combined(|mode| mode.shells[shell].plate_moments[index])),
                transverse_shear: std::array::from_fn(|index| direction.combined(|mode| mode.shells[shell].transverse_shear[index])),
                soil_pressure: std::array::from_fn(|index| direction.combined(|mode| mode.shells[shell].soil_pressure[index])),
            })
            .collect()
    });
    let dimensions = plan_dimensions(model);
    // The base shear of a mode is the sum of its inertia forces, Γ²·Sa for a mode of unit modal mass: whatever carries it to the ground.
    let accelerations = modal.modes.iter().map(|mode| spectrum.evaluate(mode.period)).collect::<Result<Vec<_>, _>>()?;
    let shear: [f64; 2] = std::array::from_fn(|axis| {
        let modes: Vec<f64> = modal.modes.iter().zip(&accelerations).map(|(mode, value)| mode.participation_factor[axis].powi(2) * value).collect();
        directions[axis].magnitude(&modes)
    });
    let accidental_torsion = [eccentricity * dimensions[1] * shear[0], eccentricity * dimensions[0] * shear[1]];
    let modal = modal
        .modes
        .iter()
        .enumerate()
        .map(|(index, mode)| ModalNodalResponse {
            frequency: mode.frequency,
            responses: std::array::from_fn(|axis| directions[axis].modes[index].displacements.clone()),
        })
        .collect();
    Ok(ResponseSpectrumResult { modal, combined, member_responses, shell_responses, accidental_torsion })
}

/// The signed response of every mode to the spectrum acting along one axis; the results carry the number of `case`.
pub fn modal_response(
    model: &AnalysisModel,
    modal: &ModalResult,
    spectrum: &ResponseSpectrum,
    axis: usize,
    case: usize,
) -> Result<DirectionalModes, AnalysisError> {
    let mut modes = Vec::with_capacity(modal.modes.len());
    for mode in &modal.modes {
        mode.held()?;
        let scale = mode.participation_factor[axis] * spectrum.evaluate(mode.period)? / mode.angular_frequency.powi(2);
        let displacements: Vec<[f64; DOFS]> = mode.shape.iter().map(|node| node.map(|value| value * scale)).collect();
        modes.push(results_from_displacements(model, displacements, case)?);
    }
    let count = modal.modes.len();
    let mut correlation = vec![0.0; count * count];
    for i in 0..count {
        for j in 0..count {
            correlation[i * count + j] = cqc_correlation(modal.modes[i].frequency, modal.modes[j].frequency, spectrum.damping_ratio)?;
        }
    }
    Ok(DirectionalModes { modes, correlation })
}

/// The full results of a mode: forces, shell resultants and support reactions of a displaced shape without loads on the elements.
fn results_from_displacements(model: &AnalysisModel, displacements: Vec<[f64; DOFS]>, case: usize) -> Result<Results, AnalysisError> {
    let forces = member_forces_from_displacements(model, &displacements)?;
    let shells = shell_forces_from_displacements(model, &displacements)?;
    let mut internal = shell_nodal_forces_from_displacements(model, &displacements)?;
    let links = crate::solver::link_forces_from_displacements(model, &displacements)?;
    internal.iter_mut().zip(&links).for_each(|(node, held)| node.iter_mut().zip(held).for_each(|(value, held)| *value += held));
    for (member, (_, global)) in model.members.iter().zip(&forces) {
        for (end, node) in [member.start, member.end].into_iter().enumerate() {
            for dof in 0..DOFS {
                internal[node][dof] += global[end * DOFS + dof];
            }
        }
    }
    let mut members = Vec::with_capacity(forces.len());
    for (index, (local_end_forces, _)) in forces.into_iter().enumerate() {
        let member = &model.members[index];
        let mut soil_pressure = [[0.0; 3]; 2];
        if let Some(foundation) = member.foundation {
            let moduli = [foundation.tangent_modulus, foundation.normal_modulus, foundation.normal_modulus];
            let length = (model.nodes[member.end].position - model.nodes[member.start].position).len();
            for (pressure, station) in soil_pressure.iter_mut().zip([0.0, length]) {
                let moved = member_deformation_at(model, &displacements, index, station)?.translation;
                *pressure = std::array::from_fn(|axis| -moduli[axis] * moved[axis]);
            }
        }
        members.push(MemberResult { local_end_forces, soil_pressure });
    }
    let elastic = elastic_support_forces_from_displacements(model, &displacements)?;
    internal.iter_mut().zip(&elastic).for_each(|(node, held)| node.iter_mut().zip(held).for_each(|(value, held)| *value += held));
    let reactions = crate::solver::reactions_from_internal(model, &internal, &displacements)?;
    Ok(Results { case, displacements, reactions, members, shells, relative_residual: 0.0 })
}

/// The plan of the bounding box of the model (m): at least the mean dimension of the building across the action.
pub(crate) fn plan_dimensions(model: &AnalysisModel) -> [f64; 2] {
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for node in &model.nodes {
        for (axis, value) in [node.position.x, node.position.y].into_iter().enumerate() {
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
    if min.iter().all(|value| value.is_finite()) && max.iter().all(|value| value.is_finite()) { [max[0] - min[0], max[1] - min[1]] } else { [0.0, 0.0] }
}

pub fn cqc_correlation(first: f64, second: f64, damping_ratio: f64) -> Result<f64, AnalysisError> {
    if !first.is_finite() || first <= 0.0 || !second.is_finite() || second <= 0.0 || !damping_ratio.is_finite() || damping_ratio <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let beta = first / second;
    let xi2 = damping_ratio.powi(2);
    let numerator = 8.0 * xi2 * (1.0 + beta) * beta.powf(1.5);
    let denominator = (1.0 - beta * beta).powi(2) + 4.0 * xi2 * beta * (1.0 + beta * beta) + 8.0 * xi2 * beta * beta;
    Ok(numerator / denominator)
}

pub fn cqc_sum(values: &[f64], frequencies: &[f64], damping_ratio: f64) -> Result<f64, AnalysisError> {
    if values.is_empty() || values.len() != frequencies.len() || !values.iter().all(|value| value.is_finite()) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    let mut sum = 0.0;
    for (i, first) in values.iter().enumerate() {
        for (j, second) in values.iter().enumerate() {
            sum += cqc_correlation(frequencies[i], frequencies[j], damping_ratio)? * first * second;
        }
    }
    Ok(sum.max(0.0).sqrt())
}
