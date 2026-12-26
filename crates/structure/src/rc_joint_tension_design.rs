// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Discrete horizontal stirrup redesign for beam-column joint tension in SI units.

use crate::i18n::tr;
use crate::rc_detailing::BAR_DIAMETERS;
use crate::{AnalysisError, RcJointTensionCheck, RcJointTensionInput, check_rc_joint_tension};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcJointStirrupLayout {
    pub diameter: f64,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RcJointTensionDesignResult {
    pub initial_utilization: f64,
    pub required_area: f64,
    pub iterations: usize,
    pub layout: RcJointStirrupLayout,
    pub input: RcJointTensionInput,
    pub check: RcJointTensionCheck,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RcJointTensionDesignError {
    InvalidInput,
    /// The code of the project does not give the check.
    Refused(String),
    NoValidLayout,
}

impl RcJointTensionDesignError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidInput => tr("Riprogettazione nodo: dati geometrici o materiali non validi").into(),
            Self::Refused(reason) => reason.clone(),
            Self::NoValidLayout => tr("Riprogettazione nodo: nessun layout di staffe orizzontali disponibile soddisfa la verifica").into(),
        }
    }
}

impl Display for RcJointTensionDesignError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for RcJointTensionDesignError {}

impl From<AnalysisError> for RcJointTensionDesignError {
    fn from(error: AnalysisError) -> Self {
        if matches!(error, AnalysisError::Norm { .. }) { Self::Refused(error.message()) } else { Self::InvalidInput }
    }
}

pub fn redesign_rc_joint_tension(
    input: &RcJointTensionInput,
    layout: RcJointStirrupLayout,
    norm: &dyn NormPlugin,
) -> Result<RcJointTensionDesignResult, RcJointTensionDesignError> {
    if !layout.diameter.is_finite() || layout.diameter <= 0.0 || layout.count == 0 {
        return Err(RcJointTensionDesignError::InvalidInput);
    }
    let initial = check_rc_joint_tension(input, norm)?;
    let required_area = initial.required / input.stirrup_strength;
    if initial.satisfied {
        return Ok(RcJointTensionDesignResult {
            initial_utilization: initial.utilization,
            required_area,
            iterations: 0,
            layout,
            input: *input,
            check: initial,
        });
    }
    let mut diameters = vec![layout.diameter];
    for diameter in BAR_DIAMETERS {
        if !diameters.contains(&diameter) {
            diameters.push(diameter);
        }
    }
    let mut iterations = 0;
    for diameter in diameters {
        for count in 1..=100 {
            let candidate_layout = RcJointStirrupLayout { diameter, count };
            let mut candidate = *input;
            candidate.stirrup_area = f64::from(count) * std::f64::consts::PI * diameter.powi(2) / 4.0;
            iterations += 1;
            let check = check_rc_joint_tension(&candidate, norm)?;
            if check.satisfied {
                return Ok(RcJointTensionDesignResult {
                    initial_utilization: initial.utilization,
                    required_area,
                    iterations,
                    layout: candidate_layout,
                    input: candidate,
                    check,
                });
            }
        }
    }
    Err(RcJointTensionDesignError::NoValidLayout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RcDuctilityClass, RcJointLocation};
    use bimopen_structure_norm_ntc2018::Ntc2018;

    fn input() -> RcJointTensionInput {
        RcJointTensionInput {
            stirrup_area: 2.0 * std::f64::consts::PI * 0.008_f64.powi(2) / 4.0,
            stirrup_strength: 400.0e6,
            upper_beam_area: 300.0e-6,
            lower_beam_area: 200.0e-6,
            longitudinal_strength: 450.0e6,
            normalized_axial_force: 0.2,
            location: RcJointLocation::Exterior,
            ductility_class: RcDuctilityClass::Medium,
        }
    }

    #[test]
    fn joint_tension_redesign_matches_hand_required_area_with_discrete_stirrups() {
        let result = redesign_rc_joint_tension(&input(), RcJointStirrupLayout { diameter: 0.008, count: 2 }, &Ntc2018).expect("joint redesign");
        // Exterior joint, medium ductility, γRd = 1.10:
        //   1.10 · 200e-6 m² · 450e6 Pa · (1 - 0.8 · 0.2) = 83 160 N; Ash = 83 160 / 400e6 = 207.9 mm²
        //   φ8 = 50.27 mm²: 4 bars = 201.1 mm² < 207.9 -> 5 bars = 251.3 mm²
        assert!((result.check.required - 83_160.0).abs() < 1.0e-8);
        assert!((result.required_area - 0.0002079).abs() < 1.0e-12);
        assert_eq!(result.layout, RcJointStirrupLayout { diameter: 0.008, count: 5 });
        assert!(result.initial_utilization > 1.0);
        assert!(result.check.satisfied);
        assert_eq!(result.input.stirrup_area, 5.0 * std::f64::consts::PI * 0.008_f64.powi(2) / 4.0);
    }

    #[test]
    fn joint_tension_redesign_keeps_satisfied_layout_and_validates_input() {
        let adequate = RcJointTensionInput { stirrup_area: 800.0e-6, location: RcJointLocation::Interior, ..input() };
        let layout = RcJointStirrupLayout { diameter: 0.008, count: 16 };
        let unchanged = redesign_rc_joint_tension(&adequate, layout, &Ntc2018).expect("already satisfied");
        assert_eq!(unchanged.layout, layout);
        assert_eq!(unchanged.iterations, 0);
        assert_eq!(
            redesign_rc_joint_tension(&input(), RcJointStirrupLayout { diameter: 0.0, count: 2 }, &Ntc2018),
            Err(RcJointTensionDesignError::InvalidInput)
        );
        assert_eq!(
            redesign_rc_joint_tension(&RcJointTensionInput { lower_beam_area: 1.0e300, ..input() }, layout, &Ntc2018),
            Err(RcJointTensionDesignError::NoValidLayout)
        );
    }
}
