// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Discrete diagonal reinforcement redesign for cyclic shear in SI units.

use crate::i18n::tr;
use crate::rc_detailing::BAR_DIAMETERS;
use crate::{AnalysisError, RcBeamDiagonalCheck, RcBeamDiagonalInput, check_rc_beam_diagonal};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcBeamDiagonalBarLayout {
    pub diameter: f64,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RcBeamDiagonalDesignResult {
    pub initial_utilization: f64,
    pub iterations: usize,
    pub layout: RcBeamDiagonalBarLayout,
    pub input: RcBeamDiagonalInput,
    pub check: RcBeamDiagonalCheck,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RcBeamDiagonalDesignError {
    InvalidInput,
    /// The code of the project does not give the check.
    Refused(String),
    NoValidLayout,
}

impl RcBeamDiagonalDesignError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidInput => tr("Riprogettazione diagonali cicliche: dati di sezione o armatura non validi").into(),
            Self::Refused(reason) => reason.clone(),
            Self::NoValidLayout => tr("Riprogettazione diagonali cicliche: nessun layout di barre disponibile soddisfa la verifica").into(),
        }
    }
}

impl Display for RcBeamDiagonalDesignError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for RcBeamDiagonalDesignError {}

impl From<AnalysisError> for RcBeamDiagonalDesignError {
    fn from(error: AnalysisError) -> Self {
        if matches!(error, AnalysisError::Norm { .. }) { Self::Refused(error.message()) } else { Self::InvalidInput }
    }
}

pub fn redesign_rc_beam_diagonal(
    input: &RcBeamDiagonalInput,
    layout: RcBeamDiagonalBarLayout,
    norm: &dyn NormPlugin,
) -> Result<RcBeamDiagonalDesignResult, RcBeamDiagonalDesignError> {
    if !layout.diameter.is_finite() || layout.diameter <= 0.0 || layout.count == 0 {
        return Err(RcBeamDiagonalDesignError::InvalidInput);
    }
    let initial = check_rc_beam_diagonal(input, norm)?;
    if initial.satisfied {
        return Ok(RcBeamDiagonalDesignResult { initial_utilization: initial.utilization, iterations: 0, layout, input: *input, check: initial });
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
            let candidate_layout = RcBeamDiagonalBarLayout { diameter, count };
            let mut candidate = *input;
            candidate.diagonal_area = f64::from(count) * std::f64::consts::PI * diameter.powi(2) / 4.0;
            iterations += 1;
            let check = check_rc_beam_diagonal(&candidate, norm)?;
            if check.satisfied {
                return Ok(RcBeamDiagonalDesignResult {
                    initial_utilization: initial.utilization,
                    iterations,
                    layout: candidate_layout,
                    input: candidate,
                    check,
                });
            }
        }
    }
    Err(RcBeamDiagonalDesignError::NoValidLayout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RcDuctilityClass;
    use bimopen_structure_norm_ntc2018::Ntc2018;

    fn input() -> RcBeamDiagonalInput {
        RcBeamDiagonalInput {
            minimum_shear: -360_000.0,
            maximum_shear: 600_000.0,
            concrete_tensile_strength: 2.0e6,
            web_width: 0.3,
            effective_depth: 0.36,
            diagonal_area: std::f64::consts::PI * 0.016_f64.powi(2) / 4.0,
            longitudinal_strength: 450.0e6,
            ductility_class: RcDuctilityClass::High,
        }
    }

    #[test]
    fn diagonal_redesign_matches_hand_required_area_with_discrete_bars() {
        let result = redesign_rc_beam_diagonal(&input(), RcBeamDiagonalBarLayout { diameter: 0.016, count: 1 }, &Ntc2018).expect("diagonal redesign");
        let required_area = 600_000.0 * 2.0_f64.sqrt() / 450.0e6;
        assert!((required_area - 0.001_885_618_083_164_126).abs() < 1.0e-15);
        assert_eq!(result.layout, RcBeamDiagonalBarLayout { diameter: 0.016, count: 10 });
        assert!(result.check.satisfied);
        assert!(result.initial_utilization > 1.0);
        assert_eq!(result.input.diagonal_area, 10.0 * std::f64::consts::PI * 0.016_f64.powi(2) / 4.0);
    }

    #[test]
    fn diagonal_redesign_keeps_satisfied_layout_and_validates_input() {
        let adequate = RcBeamDiagonalInput { diagonal_area: 0.002, ..input() };
        let layout = RcBeamDiagonalBarLayout { diameter: 0.016, count: 10 };
        let unchanged = redesign_rc_beam_diagonal(&adequate, layout, &Ntc2018).expect("already satisfied");
        assert_eq!(unchanged.layout, layout);
        assert_eq!(unchanged.iterations, 0);
        assert_eq!(
            redesign_rc_beam_diagonal(&input(), RcBeamDiagonalBarLayout { diameter: 0.0, count: 1 }, &Ntc2018),
            Err(RcBeamDiagonalDesignError::InvalidInput)
        );
        assert_eq!(
            redesign_rc_beam_diagonal(&RcBeamDiagonalInput { minimum_shear: -1.0e300, maximum_shear: 1.0e300, ..input() }, layout, &Ntc2018),
            Err(RcBeamDiagonalDesignError::NoValidLayout)
        );
    }
}
