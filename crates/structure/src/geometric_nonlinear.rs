// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::i18n::trf;
use crate::{AnalysisError, AnalysisModel, EntityKind, MemberResult};
use bimopen_structure_norm_api::{Answer, NormPlugin, SecondOrder, SecondOrderLevel};
use std::fmt::{Display, Formatter};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeometricThetaLevel {
    None,
    Amplify,
    NonlinearRequired,
    ReviewDesign,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GeometricThetaCheck {
    pub member: usize,
    pub compression: f64,
    pub drift: f64,
    pub shear: f64,
    pub height: f64,
    pub theta: f64,
    pub level: GeometricThetaLevel,
    pub amplification: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GeometricThetaError {
    InvalidMember {
        index: usize,
    },
    InvalidGeometry {
        index: usize,
    },
    MissingShear {
        index: usize,
    },
    InvalidResults {
        index: usize,
    },
    /// The code of the project says nothing of the second order.
    Refused(String),
}

impl GeometricThetaError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidMember { index } => trf("Theta geometrico: asta {index} non valida", &[("index", &(index + 1))]),
            Self::InvalidGeometry { index } => trf("Asta {index}: altezza geometrica non valida per theta", &[("index", &(index + 1))]),
            Self::MissingShear { index } => trf("Asta {index}: taglio orizzontale nullo, theta non definito", &[("index", &(index + 1))]),
            Self::Refused(reason) => reason.clone(),
            Self::InvalidResults { index } => trf("Asta {index}: spostamenti o sollecitazioni non validi per theta", &[("index", &(index + 1))]),
        }
    }
}

impl Display for GeometricThetaError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for GeometricThetaError {}

pub fn evaluate_geometric_theta(
    model: &AnalysisModel,
    member: usize,
    displacements: &[[f64; 6]],
    results: &[MemberResult],
    norm: &dyn NormPlugin,
) -> Result<GeometricThetaCheck, GeometricThetaError> {
    let data = model.members.get(member).ok_or(GeometricThetaError::InvalidMember { index: member })?;
    let result = results.get(member).ok_or(GeometricThetaError::InvalidResults { index: member })?;
    let start = model.nodes.get(data.start).ok_or(GeometricThetaError::InvalidGeometry { index: member })?;
    let end = model.nodes.get(data.end).ok_or(GeometricThetaError::InvalidGeometry { index: member })?;
    let start_displacement = displacements.get(data.start).ok_or(GeometricThetaError::InvalidResults { index: member })?;
    let end_displacement = displacements.get(data.end).ok_or(GeometricThetaError::InvalidResults { index: member })?;
    let forces = &result.local_end_forces;
    if forces.iter().any(|value| !value.is_finite()) || start_displacement.iter().chain(end_displacement.iter()).any(|value| !value.is_finite()) {
        return Err(GeometricThetaError::InvalidResults { index: member });
    }
    let direction = end.position - start.position;
    let height = direction.z.abs();
    let length = direction.len();
    if !height.is_finite() || !length.is_finite() || height <= 1.0e-8 || length <= 1.0e-8 {
        return Err(GeometricThetaError::InvalidGeometry { index: member });
    }
    let [_, y_axis, z_axis] = crate::solver::member_axes(model, data);
    let start_shear = y_axis * forces[1] + z_axis * forces[2];
    let end_shear = y_axis * forces[7] + z_axis * forces[8];
    let shear_vector = if start_shear.len() >= end_shear.len() { start_shear } else { end_shear };
    let shear = shear_vector.x.hypot(shear_vector.y);
    if !shear.is_finite() || shear <= 1.0e-12 {
        return Err(GeometricThetaError::MissingShear { index: member });
    }
    let drift = ((end_displacement[0] - start_displacement[0]) * shear_vector.x + (end_displacement[1] - start_displacement[1]) * shear_vector.y) / shear;
    // Element end forces: a compressed member is pushed along +x at its start and along −x at its end.
    let compression = forces[0].max(-forces[6]).max(0.0);
    let theta = theta_ratio(compression, drift, shear, height);
    if !drift.is_finite() || !theta.is_finite() {
        return Err(GeometricThetaError::InvalidResults { index: member });
    }
    let (level, amplification) = theta_level(theta, norm).map_err(|error| GeometricThetaError::Refused(AnalysisError::from(error).message()))?;
    Ok(GeometricThetaCheck { member, compression, drift, shear, height, theta, level, amplification })
}

/// θ: the moment that a vertical load has by a drift, over that of the shear in the same height.
pub(crate) fn theta_ratio(vertical_load: f64, drift: f64, shear: f64, height: f64) -> f64 {
    vertical_load * drift / (shear * height)
}

/// The level of θ and what amplifies the effects of the action, where that is enough.
pub(crate) fn theta_level(theta: f64, norm: &dyn NormPlugin) -> Answer<(GeometricThetaLevel, Option<f64>)> {
    let SecondOrder { level, amplification } = norm.second_order(theta)?;
    Ok(match level {
        SecondOrderLevel::Neglected => (GeometricThetaLevel::None, None),
        SecondOrderLevel::Amplified => (GeometricThetaLevel::Amplify, Some(amplification)),
        SecondOrderLevel::Nonlinear => (GeometricThetaLevel::NonlinearRequired, None),
        SecondOrderLevel::NotAdmitted => (GeometricThetaLevel::ReviewDesign, None),
    })
}

/// Displacement ductility factor μd: the displacements over those of the design spectrum.
pub fn displacement_ductility(behaviour_factor: f64, period: f64, corner_period: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    let valid = [behaviour_factor, period, corner_period].into_iter().all(f64::is_finite) && behaviour_factor >= 1.0 && period > 0.0 && corner_period > 0.0;
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    Ok(norm.displacement_ductility(behaviour_factor, period, corner_period)?)
}

/// θ = P·dEr/(V·h) of one storey.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StoreyTheta {
    pub lower: f64,
    pub upper: f64,
    /// Total vertical load carried by the storey.
    pub vertical_load: f64,
    pub shear: f64,
    /// Mean drift along the shear, already multiplied by the displacement ductility.
    pub drift: f64,
    pub theta: f64,
    pub level: GeometricThetaLevel,
    pub amplification: Option<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Results, solve};
    use bimopen_structure_norm_ntc2018::Ntc2018;

    fn hand_case(drift: f64) -> GeometricThetaCheck {
        let model = AnalysisModel::demo();
        let mut displacements = vec![[0.0; 6]; model.nodes.len()];
        displacements[4][0] = drift;
        let mut results = vec![MemberResult::default(); model.members.len()];
        results[0].local_end_forces[0] = -100_000.0;
        results[0].local_end_forces[1] = 1000.0;
        results[0].local_end_forces[6] = -120_000.0;
        results[0].local_end_forces[7] = 1000.0;
        evaluate_geometric_theta(&model, 0, &displacements, &results, &Ntc2018).expect("theta check")
    }

    #[test]
    fn theta_matches_hand_calculated_compression_drift_shear_and_height() {
        let check = hand_case(0.003);
        assert!((check.compression - 120_000.0).abs() < 1.0e-9);
        assert!((check.drift - 0.003).abs() < 1.0e-12);
        assert!((check.shear - 1000.0).abs() < 1.0e-9);
        assert!((check.height - 3.0).abs() < 1.0e-12);
        assert!((check.theta - 0.12).abs() < 1.0e-12);
        assert_eq!(check.level, GeometricThetaLevel::Amplify);
        assert!((check.amplification.expect("amplification") - 1.0 / 0.88).abs() < 1.0e-12);
        assert_eq!(hand_case(0.002).level, GeometricThetaLevel::None);
        assert_eq!(hand_case(0.006).level, GeometricThetaLevel::NonlinearRequired);
        assert_eq!(hand_case(0.009).level, GeometricThetaLevel::ReviewDesign);
        // theta = 120 kN x 7.5 mm / (1 kN x 3 m) = 0.300 exactly: still admitted, nonlinear analysis.
        let limit = hand_case(0.0075);
        assert!((limit.theta - 0.3).abs() < 1.0e-15);
        assert_eq!(limit.level, GeometricThetaLevel::NonlinearRequired);
    }

    #[test]
    fn theta_validates_geometry_and_zero_shear_and_works_with_solver_results() {
        let mut model = AnalysisModel::demo();
        let displacements = vec![[0.0; 6]; model.nodes.len()];
        let results = vec![MemberResult::default(); model.members.len()];
        assert_eq!(evaluate_geometric_theta(&model, 0, &displacements, &results, &Ntc2018), Err(GeometricThetaError::MissingShear { index: 0 }));
        model.nodes[4].position.z = 0.0;
        assert_eq!(evaluate_geometric_theta(&model, 0, &displacements, &results, &Ntc2018), Err(GeometricThetaError::InvalidGeometry { index: 0 }));
        let model = AnalysisModel::demo();
        let Results { displacements, members, .. } = solve(&model, &crate::Settings::default()).expect("demo solution");
        assert!(evaluate_geometric_theta(&model, 0, &displacements, &members, &Ntc2018).is_ok());
    }
}
