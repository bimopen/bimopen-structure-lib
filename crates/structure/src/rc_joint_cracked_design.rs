// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Discrete stirrup redesign for cracked beam-column joints in SI units.

use crate::i18n::tr;
use crate::rc_detailing::BAR_DIAMETERS;
use crate::{AnalysisError, RcJointCrackedCheck, RcJointCrackedInput, RcJointStirrupLayout, check_rc_joint_cracked};
use bimopen_structure_norm_api::NormPlugin;
use std::fmt::{Display, Formatter};

#[derive(Clone, Debug, PartialEq)]
pub struct RcJointCrackedDesignResult {
    pub initial_utilization: f64,
    pub required_area: f64,
    pub iterations: usize,
    pub layout: RcJointStirrupLayout,
    pub input: RcJointCrackedInput,
    pub check: RcJointCrackedCheck,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RcJointCrackedDesignError {
    InvalidInput,
    /// The code of the project does not give the check.
    Refused(String),
    NoValidLayout,
}

impl RcJointCrackedDesignError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidInput => tr("Riprogettazione nodo fessurato: dati geometrici o materiali non validi").into(),
            Self::Refused(reason) => reason.clone(),
            Self::NoValidLayout => tr("Riprogettazione nodo fessurato: nessun layout di staffe disponibile soddisfa la verifica").into(),
        }
    }
}

impl Display for RcJointCrackedDesignError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for RcJointCrackedDesignError {}

impl From<AnalysisError> for RcJointCrackedDesignError {
    fn from(error: AnalysisError) -> Self {
        if matches!(error, AnalysisError::Norm { .. }) { Self::Refused(error.message()) } else { Self::InvalidInput }
    }
}

pub fn redesign_rc_joint_cracked(
    input: &RcJointCrackedInput,
    layout: RcJointStirrupLayout,
    norm: &dyn NormPlugin,
) -> Result<RcJointCrackedDesignResult, RcJointCrackedDesignError> {
    if !layout.diameter.is_finite() || layout.diameter <= 0.0 || layout.count == 0 {
        return Err(RcJointCrackedDesignError::InvalidInput);
    }
    let initial = check_rc_joint_cracked(input, norm)?;
    let required_area = initial.required_stress * input.effective_width * input.joint_depth / input.stirrup_strength;
    if initial.satisfied {
        return Ok(RcJointCrackedDesignResult {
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
            let check = check_rc_joint_cracked(&candidate, norm)?;
            if check.satisfied {
                return Ok(RcJointCrackedDesignResult {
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
    Err(RcJointCrackedDesignError::NoValidLayout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bimopen_structure_norm_ntc2018::Ntc2018;

    fn input() -> RcJointCrackedInput {
        RcJointCrackedInput {
            shear_demand: 800_000.0,
            effective_width: 0.30,
            reinforcement_depth: 0.40,
            joint_depth: 0.50,
            concrete_tensile_strength: 2.0e6,
            concrete_design_strength: 14.0e6,
            normalized_axial_force: 0.2,
            stirrup_area: std::f64::consts::PI * 0.016_f64.powi(2) / 4.0,
            stirrup_strength: 400.0e6,
        }
    }

    #[test]
    fn cracked_joint_redesign_matches_hand_required_stress_and_discrete_stirrups() {
        let result = redesign_rc_joint_cracked(&input(), RcJointStirrupLayout { diameter: 0.016, count: 1 }, &Ntc2018).expect("cracked joint redesign");
        assert!((result.check.required_stress - 7_259_259.259_259_259).abs() < 1.0e-6);
        assert!((result.required_area - 0.002_722_222_222_222_222).abs() < 1.0e-15);
        assert_eq!(result.layout, RcJointStirrupLayout { diameter: 0.016, count: 14 });
        assert!(result.initial_utilization > 1.0);
        assert!(result.check.satisfied);
    }

    #[test]
    fn cracked_joint_redesign_keeps_satisfied_layout_and_validates_input() {
        let adequate = RcJointCrackedInput { stirrup_area: 0.004, ..input() };
        let layout = RcJointStirrupLayout { diameter: 0.016, count: 20 };
        let unchanged = redesign_rc_joint_cracked(&adequate, layout, &Ntc2018).expect("already satisfied");
        assert_eq!(unchanged.layout, layout);
        assert_eq!(unchanged.iterations, 0);
        assert_eq!(
            redesign_rc_joint_cracked(&input(), RcJointStirrupLayout { diameter: 0.0, count: 1 }, &Ntc2018),
            Err(RcJointCrackedDesignError::InvalidInput)
        );
        assert_eq!(
            redesign_rc_joint_cracked(&RcJointCrackedInput { shear_demand: 1.0e150, ..input() }, layout, &Ntc2018),
            Err(RcJointCrackedDesignError::NoValidLayout)
        );
    }
}
