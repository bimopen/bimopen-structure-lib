// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Inclined reinforcement redesign for sliding shear on construction joints in SI units.

use crate::i18n::tr;
use crate::rc_detailing::BAR_DIAMETERS;
use crate::{AnalysisError, RcMaterials, RcSlidingCheck, RcSlidingInput, check_rc_sliding};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcSlidingBarLayout {
    pub diameter: f64,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RcSlidingDesignResult {
    pub initial_utilization: f64,
    pub iterations: usize,
    pub layout: RcSlidingBarLayout,
    pub input: RcSlidingInput,
    pub check: RcSlidingCheck,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RcSlidingDesignError {
    InvalidInput,
    /// The code of the project does not give the check.
    Refused(String),
    NoValidLayout,
}

impl RcSlidingDesignError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidInput => tr("Riprogettazione scorrimento: dati di sezione o armatura non validi").into(),
            Self::Refused(reason) => reason.clone(),
            Self::NoValidLayout => tr("Riprogettazione scorrimento: nessun layout di barre inclinate disponibile soddisfa la verifica").into(),
        }
    }
}

impl Display for RcSlidingDesignError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for RcSlidingDesignError {}

impl From<AnalysisError> for RcSlidingDesignError {
    fn from(error: AnalysisError) -> Self {
        if matches!(error, AnalysisError::Norm { .. }) { Self::Refused(error.message()) } else { Self::InvalidInput }
    }
}

pub fn redesign_rc_sliding_inclined(
    input: &RcSlidingInput,
    materials: &RcMaterials,
    concrete_characteristic_strength: f64,
    layout: RcSlidingBarLayout,
    norm: &dyn NormPlugin,
) -> Result<RcSlidingDesignResult, RcSlidingDesignError> {
    if !layout.diameter.is_finite() || layout.diameter <= 0.0 || layout.count == 0 {
        return Err(RcSlidingDesignError::InvalidInput);
    }
    let initial = check_rc_sliding(input, materials, concrete_characteristic_strength, norm)?;
    if initial.satisfied {
        return Ok(RcSlidingDesignResult { initial_utilization: initial.utilization, iterations: 0, layout, input: *input, check: initial });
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
            let candidate_layout = RcSlidingBarLayout { diameter, count };
            let mut candidate = *input;
            candidate.inclined_area = f64::from(count) * std::f64::consts::PI * diameter.powi(2) / 4.0;
            iterations += 1;
            let check = check_rc_sliding(&candidate, materials, concrete_characteristic_strength, norm)?;
            if check.satisfied {
                return Ok(RcSlidingDesignResult { initial_utilization: initial.utilization, iterations, layout: candidate_layout, input: candidate, check });
            }
        }
    }
    Err(RcSlidingDesignError::NoValidLayout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SampleMaterials;
    use bimopen_structure_norm_ntc2018::Ntc2018;

    fn input() -> RcSlidingInput {
        RcSlidingInput {
            vertical_area: 0.002,
            inclined_area: 0.00005,
            inclined_angle_degrees: 45.0,
            wall_length: 2.0,
            wall_thickness: 0.20,
            neutral_axis_ratio: 0.5,
            axial_compression: 0.0,
            moment: 4.0e6,
            shear: 4.0e6,
            wall_height: Some(3.0),
        }
    }

    #[test]
    fn sliding_redesign_finds_discrete_inclined_bars() {
        let layout = RcSlidingBarLayout { diameter: 0.016, count: 1 };
        let result = redesign_rc_sliding_inclined(&input(), &RcMaterials::sample(), 30.0e6, layout, &Ntc2018).expect("sliding redesign");
        assert_eq!(result.layout.diameter, 0.016);
        // Vdd = min(1.3·2e-3·sqrt(14.17e6·391.3e6), 0.25·391.3e6·2e-3) = 193 603.50 N,
        // Vfd = min(0.6·(2e-3·391.3e6·0.5 + 4e6/1.6), 0.5·0.528·14.17e6·0.5·2·0.2) = 748 176 N
        // Vid >= 4e6 - 193 603.50 - 748 176 = 3 058 220.50 N (also > VEd/2 = 2e6 N)
        // ΣAsi >= 3 058 220.50/(391.3e6·cos 45°) = 0.0110527 m² -> 0.0110527/2.0106e-4 = 54.97 -> 55 Ø16
        assert_eq!(result.layout.count, 55);
        assert!(result.check.satisfied);
        assert!(result.check.inclined_satisfied);
        assert!(result.initial_utilization > 1.0);
        assert!((result.input.inclined_area - 55.0 * std::f64::consts::PI * 0.016_f64.powi(2) / 4.0).abs() < 1.0e-12);
    }

    #[test]
    fn sliding_redesign_keeps_satisfied_layout_and_validates_input() {
        let mut input = input();
        input.inclined_area = 0.020;
        let layout = RcSlidingBarLayout { diameter: 0.016, count: 100 };
        let unchanged = redesign_rc_sliding_inclined(&input, &RcMaterials::sample(), 30.0e6, layout, &Ntc2018).expect("already satisfied");
        assert_eq!(unchanged.layout, layout);
        assert_eq!(unchanged.iterations, 0);
        assert_eq!(
            redesign_rc_sliding_inclined(&input, &RcMaterials::sample(), 30.0e6, RcSlidingBarLayout { diameter: 0.0, count: 1 }, &Ntc2018),
            Err(RcSlidingDesignError::InvalidInput)
        );
    }
}
