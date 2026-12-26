// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Discrete normal-reinforcement redesign for existing beam-column joints in SI units.

use crate::i18n::tr;
use crate::rc_detailing::BAR_DIAMETERS;
use crate::{AnalysisError, RcJointExistingCheck, RcJointExistingInput, check_rc_joint_existing};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcJointNormalBarLayout {
    pub diameter: f64,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RcJointExistingDesignResult {
    pub initial_utilization: f64,
    pub required_area: f64,
    pub iterations: usize,
    pub layout: RcJointNormalBarLayout,
    pub input: RcJointExistingInput,
    pub check: RcJointExistingCheck,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RcJointExistingDesignError {
    InvalidInput,
    /// By the code of the project, with its reason.
    Refused(String),
    NoValidLayout,
}

impl RcJointExistingDesignError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidInput => tr("Riprogettazione nodo esistente: dati geometrici o materiali non validi").into(),
            Self::Refused(reason) => reason.clone(),
            Self::NoValidLayout => tr("Riprogettazione nodo esistente: nessun layout di barre normali disponibile soddisfa la verifica").into(),
        }
    }
}

impl Display for RcJointExistingDesignError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for RcJointExistingDesignError {}

impl From<AnalysisError> for RcJointExistingDesignError {
    fn from(error: AnalysisError) -> Self {
        if let AnalysisError::Norm { refusal } = error { Self::Refused(refusal) } else { Self::InvalidInput }
    }
}

pub fn redesign_rc_joint_existing(
    input: &RcJointExistingInput,
    normal_strength: f64,
    layout: RcJointNormalBarLayout,
    norm: &dyn NormPlugin,
) -> Result<RcJointExistingDesignResult, RcJointExistingDesignError> {
    if !layout.diameter.is_finite() || layout.diameter <= 0.0 || layout.count == 0 || !normal_strength.is_finite() || normal_strength <= 0.0 {
        return Err(RcJointExistingDesignError::InvalidInput);
    }
    let initial = check_rc_joint_existing(input, norm)?;
    let axial_stress = input.concrete_tensile_strength + input.normalized_axial_force * input.concrete_design_strength;
    let required_force = input.effective_width
        * input.joint_depth
        * ((input.shear_demand / (input.effective_width * input.reinforcement_depth)).powi(2) / axial_stress - input.concrete_tensile_strength);
    let required_area = required_force / normal_strength;
    if initial.satisfied {
        return Ok(RcJointExistingDesignResult {
            initial_utilization: initial.utilization,
            required_area: required_area.max(0.0),
            iterations: 0,
            layout,
            input: *input,
            check: initial,
        });
    }
    if !required_area.is_finite() || required_area <= 0.0 {
        return Err(RcJointExistingDesignError::InvalidInput);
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
            let candidate_layout = RcJointNormalBarLayout { diameter, count };
            let area = f64::from(count) * std::f64::consts::PI * diameter.powi(2) / 4.0;
            let mut candidate = *input;
            candidate.normal_reinforcement_force = area * normal_strength;
            iterations += 1;
            let check = check_rc_joint_existing(&candidate, norm)?;
            if check.satisfied {
                return Ok(RcJointExistingDesignResult {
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
    Err(RcJointExistingDesignError::NoValidLayout)
}

#[cfg(test)]
mod tests {
    use bimopen_structure_norm_ntc2018::Ntc2018;

    use super::*;

    fn input() -> RcJointExistingInput {
        RcJointExistingInput {
            effective_width: 0.30,
            reinforcement_depth: 0.40,
            joint_depth: 0.50,
            concrete_tensile_strength: 2.0e6,
            concrete_design_strength: 14.0e6,
            normalized_axial_force: 0.2,
            normal_reinforcement_force: 50_000.0,
            shear_demand: 600_000.0,
        }
    }

    #[test]
    fn existing_joint_redesign_matches_hand_required_force_and_discrete_bars() {
        let result =
            redesign_rc_joint_existing(&input(), 400.0e6, RcJointNormalBarLayout { diameter: 0.016, count: 1 }, &Ntc2018).expect("existing joint redesign");
        // [(0.6/0.12)²/(2 + 0.2·14) − 2] MPa · 0.15 m² = 481.25 kN, over 400 MPa.
        assert!((result.required_area - 0.001_203_125).abs() < 1.0e-15);
        assert_eq!(result.layout, RcJointNormalBarLayout { diameter: 0.016, count: 6 });
        assert!((result.input.normal_reinforcement_force - 6.0 * std::f64::consts::PI * 0.016_f64.powi(2) / 4.0 * 400.0e6).abs() < 1.0e-6);
        assert!(result.initial_utilization > 1.0);
        assert!(result.check.satisfied);
    }

    #[test]
    fn existing_joint_redesign_keeps_satisfied_layout_and_validates_input() {
        let adequate = RcJointExistingInput { normal_reinforcement_force: 1_200_000.0, ..input() };
        let layout = RcJointNormalBarLayout { diameter: 0.016, count: 15 };
        let unchanged = redesign_rc_joint_existing(&adequate, 400.0e6, layout, &Ntc2018).expect("already satisfied");
        assert_eq!(unchanged.layout, layout);
        assert_eq!(unchanged.iterations, 0);
        assert_eq!(
            redesign_rc_joint_existing(&input(), 400.0e6, RcJointNormalBarLayout { diameter: 0.0, count: 1 }, &Ntc2018),
            Err(RcJointExistingDesignError::InvalidInput)
        );
        assert_eq!(
            redesign_rc_joint_existing(&RcJointExistingInput { shear_demand: 1.0e150, ..input() }, 400.0e6, layout, &Ntc2018),
            Err(RcJointExistingDesignError::NoValidLayout)
        );
    }

    #[test]
    fn no_bars_help_a_joint_whose_strut_is_too_weak() {
        // 0.12 m² · √(7·(7 − 2.8)) MPa = 650.6 kN whatever the bars.
        let demand = RcJointExistingInput { shear_demand: 800_000.0, ..input() };
        let layout = RcJointNormalBarLayout { diameter: 0.016, count: 1 };
        assert_eq!(redesign_rc_joint_existing(&demand, 400.0e6, layout, &Ntc2018), Err(RcJointExistingDesignError::NoValidLayout));
    }
}
