// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Confinement stirrup redesign for boundary elements of reinforced-concrete walls in SI units.

use crate::i18n::tr;
use crate::{AnalysisError, RcWallConfinementCheck, RcWallConfinementInput, check_rc_wall_confinement};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcConfinementGeometry {
    pub core_area: f64,
    pub core_perimeter: f64,
    pub stirrup_area: f64,
    pub spacing: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RcConfinementDesignResult {
    pub initial_utilization: f64,
    pub required_volumetric_ratio: f64,
    pub iterations: usize,
    pub geometry: RcConfinementGeometry,
    pub check: RcWallConfinementCheck,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RcConfinementDesignError {
    InvalidInput,
    /// By the code of the project, with its reason.
    Refused(String),
    NoValidLayout,
}

impl RcConfinementDesignError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidInput => tr("Riprogettazione confinamento: dati geometrici o materiali non validi").into(),
            Self::Refused(reason) => reason.clone(),
            Self::NoValidLayout => tr("Riprogettazione confinamento: nessun passo delle staffe disponibile soddisfa la verifica").into(),
        }
    }
}

impl Display for RcConfinementDesignError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for RcConfinementDesignError {}

impl From<AnalysisError> for RcConfinementDesignError {
    fn from(error: AnalysisError) -> Self {
        if let AnalysisError::Norm { refusal } = error { Self::Refused(refusal) } else { Self::InvalidInput }
    }
}

pub fn redesign_rc_wall_confinement(
    input: &RcWallConfinementInput,
    geometry: &RcConfinementGeometry,
    norm: &dyn NormPlugin,
) -> Result<RcConfinementDesignResult, RcConfinementDesignError> {
    if !geometry.core_area.is_finite()
        || geometry.core_area <= 0.0
        || !geometry.core_perimeter.is_finite()
        || geometry.core_perimeter <= 0.0
        || !geometry.stirrup_area.is_finite()
        || geometry.stirrup_area <= 0.0
        || !geometry.spacing.is_finite()
        || geometry.spacing <= 0.0
    {
        return Err(RcConfinementDesignError::InvalidInput);
    }
    let initial = check_rc_wall_confinement(input, norm)?;
    if initial.satisfied {
        return Ok(RcConfinementDesignResult {
            initial_utilization: initial.utilization,
            required_volumetric_ratio: geometry.stirrup_area * geometry.core_perimeter / (geometry.core_area * geometry.spacing),
            iterations: 0,
            geometry: *geometry,
            check: initial,
        });
    }
    let required_volumetric_ratio =
        initial.governing_required_ratio / input.confinement_effectiveness * input.concrete_design_strength / input.transverse_strength;
    if !required_volumetric_ratio.is_finite() || required_volumetric_ratio < 0.0 {
        return Err(RcConfinementDesignError::InvalidInput);
    }
    for (iteration, millimetres) in (25..=300).rev().enumerate() {
        let iterations = iteration + 1;
        let mut candidate = *geometry;
        candidate.spacing = f64::from(millimetres) / 1000.0;
        let volumetric_ratio = candidate.stirrup_area * candidate.core_perimeter / (candidate.core_area * candidate.spacing);
        let mut candidate_input = *input;
        candidate_input.mechanical_ratio = volumetric_ratio * input.transverse_strength / input.concrete_design_strength;
        let check = check_rc_wall_confinement(&candidate_input, norm)?;
        if check.satisfied {
            return Ok(RcConfinementDesignResult {
                initial_utilization: initial.utilization,
                required_volumetric_ratio,
                iterations,
                geometry: candidate,
                check,
            });
        }
    }
    Err(RcConfinementDesignError::NoValidLayout)
}

#[cfg(test)]
mod tests {
    use bimopen_structure_norm_ntc2018::Ntc2018;

    use super::*;

    fn input() -> RcWallConfinementInput {
        RcWallConfinementInput {
            curvature_demand: 3.0,
            normalized_axial_force: 0.20,
            vertical_ratio: 0.010,
            vertical_strength: 391.3e6,
            transverse_strength: 391.3e6,
            concrete_design_strength: 14.17e6,
            gross_width: 0.24,
            core_width: 0.20,
            yield_strain: 0.002,
            confinement_effectiveness: 0.80,
            mechanical_ratio: 0.001,
            ductility_class: crate::RcDuctilityClass::Medium,
        }
    }

    fn geometry() -> RcConfinementGeometry {
        RcConfinementGeometry { core_area: 0.010, core_perimeter: 1.20, stirrup_area: 0.000157, spacing: 0.10 }
    }

    #[test]
    fn confinement_redesign_finds_spacing_from_real_core_geometry() {
        let result = redesign_rc_wall_confinement(&input(), &geometry(), &Ntc2018).expect("confinement redesign");
        assert!((result.geometry.spacing - 0.300).abs() < 1.0e-12, "{:?}", result.geometry);
        assert!(result.check.satisfied);
        assert!(result.initial_utilization > 1.0);
        assert!(result.required_volumetric_ratio > 0.0);
        let candidate = result.geometry;
        let volumetric = candidate.stirrup_area * candidate.core_perimeter / (candidate.core_area * candidate.spacing);
        assert!(volumetric >= result.required_volumetric_ratio);
    }

    #[test]
    fn confinement_redesign_keeps_satisfied_layout_and_validates_geometry() {
        let mut satisfied_input = input();
        satisfied_input.mechanical_ratio = 0.10;
        let unchanged = redesign_rc_wall_confinement(&satisfied_input, &geometry(), &Ntc2018).expect("already satisfied");
        assert_eq!(unchanged.geometry, geometry());
        assert_eq!(unchanged.iterations, 0);
        let invalid = RcConfinementGeometry { core_area: 0.0, ..geometry() };
        assert_eq!(redesign_rc_wall_confinement(&input(), &invalid, &Ntc2018), Err(RcConfinementDesignError::InvalidInput));
    }
}
