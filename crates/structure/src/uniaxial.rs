// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::i18n::tr;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UniaxialKind {
    #[default]
    Elastic,
    Gap,
    Bilinear,
}

/// Zero means not given: `response` is `None` until the values its kind needs are positive.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UniaxialMaterial {
    pub name: String,
    pub kind: UniaxialKind,
    pub stiffness: f64,
    pub closing_gap: f64,
    pub opening_gap: f64,
    pub yield_deformation: f64,
    pub yield_force: f64,
    pub end_deformation: f64,
    pub end_force: f64,
    /// Set for a hinge whose law comes from the section of its member.
    pub chord: Option<crate::ChordRotation>,
}

impl Default for UniaxialMaterial {
    fn default() -> Self {
        Self {
            name: tr("Materiale uniassiale 1").into(),
            kind: UniaxialKind::Elastic,
            stiffness: 0.0,
            closing_gap: 0.0,
            opening_gap: 0.0,
            yield_deformation: 0.0,
            yield_force: 0.0,
            end_deformation: 0.0,
            end_force: 0.0,
            chord: None,
        }
    }
}

impl UniaxialMaterial {
    pub fn response(&self, deformation: f64) -> Option<f64> {
        if !deformation.is_finite() {
            return None;
        }
        let response = match self.kind {
            UniaxialKind::Elastic => {
                if !self.stiffness.is_finite() || self.stiffness <= 0.0 {
                    return None;
                }
                self.stiffness * deformation
            }
            UniaxialKind::Gap => {
                if !self.stiffness.is_finite()
                    || self.stiffness <= 0.0
                    || !self.closing_gap.is_finite()
                    || self.closing_gap < 0.0
                    || !self.opening_gap.is_finite()
                    || self.opening_gap < 0.0
                {
                    return None;
                }
                if deformation < -self.closing_gap {
                    self.stiffness * (deformation + self.closing_gap)
                } else if deformation > self.opening_gap {
                    self.stiffness * (deformation - self.opening_gap)
                } else {
                    0.0
                }
            }
            UniaxialKind::Bilinear => {
                if !self.yield_deformation.is_finite()
                    || self.yield_deformation <= 0.0
                    || !self.end_deformation.is_finite()
                    || self.end_deformation <= self.yield_deformation
                    || !self.yield_force.is_finite()
                    || self.yield_force <= 0.0
                    || !self.end_force.is_finite()
                    || self.end_force <= 0.0
                {
                    return None;
                }
                let magnitude = deformation.abs();
                let force = if magnitude <= self.yield_deformation {
                    self.yield_force * magnitude / self.yield_deformation
                } else {
                    self.yield_force
                        + (self.end_force - self.yield_force) * (magnitude - self.yield_deformation) / (self.end_deformation - self.yield_deformation)
                };
                force.copysign(deformation)
            }
        };
        response.is_finite().then_some(response)
    }
    pub fn tangent(&self, deformation: f64) -> Option<f64> {
        self.response(deformation)?;
        let tangent = match self.kind {
            UniaxialKind::Elastic => self.stiffness,
            UniaxialKind::Gap => {
                if deformation < -self.closing_gap || deformation > self.opening_gap {
                    self.stiffness
                } else {
                    0.0
                }
            }
            UniaxialKind::Bilinear => {
                if deformation.abs() <= self.yield_deformation {
                    self.yield_force / self.yield_deformation
                } else {
                    (self.end_force - self.yield_force) / (self.end_deformation - self.yield_deformation)
                }
            }
        };
        tangent.is_finite().then_some(tangent)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CyclicResponsePoint {
    pub deformation: f64,
    pub response: f64,
    pub plastic_deformation: f64,
}

pub fn cyclic_bilinear_response(material: &UniaxialMaterial, history: &[f64]) -> Result<Vec<CyclicResponsePoint>, crate::AnalysisError> {
    let invalid = || crate::AnalysisError::InvalidProperties { entity: crate::EntityKind::RigidLink, index: 0 };
    if history.is_empty() || history.iter().any(|value| !value.is_finite()) {
        return Err(invalid());
    }
    let mut plastic = 0.0;
    let mut response = Vec::with_capacity(history.len());
    for deformation in history {
        let point = cyclic_bilinear_step(material, *deformation, plastic).ok_or_else(invalid)?.0;
        plastic = point.plastic_deformation;
        response.push(point);
    }
    Ok(response)
}

pub(crate) fn cyclic_bilinear_step(material: &UniaxialMaterial, deformation: f64, plastic: f64) -> Option<(CyclicResponsePoint, f64)> {
    let (elastic, hardening) = cyclic_parameters(material)?;
    if !deformation.is_finite() || !plastic.is_finite() {
        return None;
    }
    let trial = elastic * (deformation - plastic);
    let centered = trial - hardening * plastic;
    let excess = centered.abs() - material.yield_force;
    let yielded = excess > 0.0;
    let plastic = if yielded { plastic + excess / (elastic + hardening) * centered.signum() } else { plastic };
    let point = CyclicResponsePoint { deformation, response: elastic * (deformation - plastic), plastic_deformation: plastic };
    let tangent = if yielded { hardening * elastic / (elastic + hardening) } else { elastic };
    Some((point, tangent))
}

fn cyclic_parameters(material: &UniaxialMaterial) -> Option<(f64, f64)> {
    if material.kind != UniaxialKind::Bilinear
        || !material.yield_deformation.is_finite()
        || material.yield_deformation <= 0.0
        || !material.end_deformation.is_finite()
        || material.end_deformation <= material.yield_deformation
        || !material.yield_force.is_finite()
        || material.yield_force <= 0.0
        || !material.end_force.is_finite()
        || material.end_force < material.yield_force
    {
        return None;
    }
    let elastic = material.yield_force / material.yield_deformation;
    let post_yield = (material.end_force - material.yield_force) / (material.end_deformation - material.yield_deformation);
    if post_yield >= elastic {
        return None;
    }
    let hardening = elastic * post_yield / (elastic - post_yield);
    Some((elastic, hardening))
}

#[cfg(test)]
mod tests {
    use super::{UniaxialKind, UniaxialMaterial};

    #[test]
    fn elastic_and_gap_responses_follow_the_expected_diagrams() {
        for kind in [UniaxialKind::Elastic, UniaxialKind::Gap, UniaxialKind::Bilinear] {
            assert_eq!(UniaxialMaterial { kind, ..UniaxialMaterial::default() }.response(0.01), None);
        }
        let elastic = UniaxialMaterial { stiffness: 200.0, ..UniaxialMaterial::default() };
        assert_eq!(elastic.response(-2.0), Some(-400.0));
        assert_eq!(elastic.response(3.0), Some(600.0));
        let gap = UniaxialMaterial { kind: UniaxialKind::Gap, stiffness: 100.0, closing_gap: 0.2, opening_gap: 0.1, ..UniaxialMaterial::default() };
        assert_eq!(gap.response(-0.2), Some(0.0));
        assert_eq!(gap.response(0.1), Some(0.0));
        assert_eq!(gap.response(0.0), Some(0.0));
        assert!((gap.response(-0.5).expect("compression response") + 30.0).abs() < 1.0e-12);
        assert!((gap.response(0.4).expect("tension response") - 30.0).abs() < 1.0e-12);
    }

    #[test]
    fn bilinear_response_is_symmetric_and_extrapolates_the_second_branch() {
        let material = UniaxialMaterial {
            kind: UniaxialKind::Bilinear,
            yield_deformation: 0.01,
            yield_force: 100.0,
            end_deformation: 0.03,
            end_force: 160.0,
            ..UniaxialMaterial::default()
        };
        assert_eq!(material.response(0.005), Some(50.0));
        assert_eq!(material.response(0.02), Some(130.0));
        assert_eq!(material.response(-0.02), Some(-130.0));
        assert_eq!(material.response(0.05), Some(220.0));
    }

    #[test]
    fn cyclic_bilinear_response_follows_yield_unloading_and_reload() {
        let material = UniaxialMaterial {
            kind: UniaxialKind::Bilinear,
            yield_deformation: 0.01,
            yield_force: 100.0,
            end_deformation: 0.03,
            end_force: 160.0,
            ..UniaxialMaterial::default()
        };
        let response = super::cyclic_bilinear_response(&material, &[0.0, 0.02, 0.03, 0.0, -0.03, 0.0, 0.03]).expect("cyclic response");
        assert!((response[1].response - 130.0).abs() < 1.0e-10);
        assert!((response[2].response - 160.0).abs() < 1.0e-10);
        assert!((response[3].response + 70.0).abs() < 1.0e-9);
        assert!((response[4].response + 160.0).abs() < 1.0e-9);
        assert!((response[5].response - 70.0).abs() < 1.0e-9);
        assert!((response[6].response - 160.0).abs() < 1.0e-9);
        assert!(response[2].plastic_deformation > 0.0);
        assert!(response[4].plastic_deformation < 0.0);
    }

    #[test]
    fn cyclic_bilinear_rejects_softening_and_nonfinite_history() {
        let mut material = UniaxialMaterial {
            kind: UniaxialKind::Bilinear,
            yield_deformation: 0.01,
            yield_force: 100.0,
            end_deformation: 0.03,
            end_force: 160.0,
            ..UniaxialMaterial::default()
        };
        material.end_force = 90.0;
        assert!(super::cyclic_bilinear_response(&material, &[0.0, 0.02]).is_err());
        material.end_force = 160.0;
        assert!(super::cyclic_bilinear_response(&material, &[0.0, f64::NAN]).is_err());
    }

    #[test]
    fn invalid_parameters_and_deformation_are_rejected() {
        let mut material = UniaxialMaterial { kind: UniaxialKind::Bilinear, ..UniaxialMaterial::default() };
        material.end_deformation = material.yield_deformation;
        assert_eq!(material.response(0.01), None);
        material.end_deformation = 0.02;
        assert_eq!(material.response(f64::NAN), None);
        material.kind = UniaxialKind::Gap;
        material.closing_gap = -0.1;
        assert_eq!(material.response(0.0), None);
        material.kind = UniaxialKind::Elastic;
        material.stiffness = -1.0;
        assert_eq!(material.response(0.0), None);
    }
}
