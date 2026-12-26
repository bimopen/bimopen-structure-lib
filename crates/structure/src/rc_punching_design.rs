// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Discrete punching reinforcement redesign in SI units.

use crate::i18n::tr;
use crate::rc_detailing::BAR_DIAMETERS;
use crate::{
    AnalysisError, RcMaterials, RcPunchingInput, RcPunchingReinforcedCheck, RcPunchingReinforcement, check_rc_punching_column_face, check_rc_punching_interior,
    check_rc_punching_reinforced,
};
use bimopen_structure_norm_api::{NormPlugin, RcPunchingBars};
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcPunchingStirrupLayout {
    pub diameter: f64,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RcPunchingDesignResult {
    pub initial_utilization: f64,
    pub required_area_per_length: f64,
    pub iterations: usize,
    pub layout: RcPunchingStirrupLayout,
    pub reinforcement: RcPunchingReinforcement,
    pub check: RcPunchingReinforcedCheck,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RcPunchingDesignError {
    InvalidInput,
    /// By the code of the project, with its reason.
    Refused(String),
    ColumnFaceGoverning,
    NoValidLayout,
}

impl RcPunchingDesignError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidInput => tr("Riprogettazione punzonamento: dati di sezione o armatura non validi").into(),
            Self::Refused(reason) => reason.clone(),
            Self::ColumnFaceGoverning => tr("Riprogettazione punzonamento: la faccia colonna non è sufficiente; aumentare le staffe non basta").into(),
            Self::NoValidLayout => tr("Riprogettazione punzonamento: nessun layout di staffe disponibile soddisfa la verifica").into(),
        }
    }
}

impl Display for RcPunchingDesignError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for RcPunchingDesignError {}

impl From<AnalysisError> for RcPunchingDesignError {
    fn from(error: AnalysisError) -> Self {
        if let AnalysisError::Norm { refusal } = error { Self::Refused(refusal) } else { Self::InvalidInput }
    }
}

pub fn redesign_rc_punching_stirrups(
    input: &RcPunchingInput,
    reinforcement: &RcPunchingReinforcement,
    materials: &RcMaterials,
    concrete_characteristic_strength: f64,
    concrete_safety_factor: f64,
    layout: RcPunchingStirrupLayout,
    norm: &dyn NormPlugin,
) -> Result<RcPunchingDesignResult, RcPunchingDesignError> {
    if !layout.diameter.is_finite() || layout.diameter <= 0.0 || layout.count == 0 {
        return Err(RcPunchingDesignError::InvalidInput);
    }
    let face = check_rc_punching_column_face(input, materials, concrete_characteristic_strength, norm)?;
    if !face.satisfied {
        return Err(RcPunchingDesignError::ColumnFaceGoverning);
    }
    let initial = check_rc_punching_reinforced(input, reinforcement, materials, concrete_characteristic_strength, concrete_safety_factor, norm)?;
    let base = check_rc_punching_interior(input, materials, concrete_characteristic_strength, concrete_safety_factor, norm)?;
    let RcPunchingBars { concrete_share, row_factor, steel_strength } =
        norm.concrete_punching_bars(input.effective_depth, materials.steel_design_strength).map_err(AnalysisError::from)?;
    let required_steel = base.demand_stress - concrete_share * base.capacity;
    let angle = reinforcement.angle_degrees.to_radians();
    // The steel stress times perimeter and depth is the force to carry.
    let required_area_per_length =
        required_steel * base.critical_perimeter * input.effective_depth / (row_factor * input.effective_depth * steel_strength * angle.sin());
    if initial.satisfied {
        return Ok(RcPunchingDesignResult {
            initial_utilization: initial.utilization,
            required_area_per_length: reinforcement.area / reinforcement.radial_spacing,
            iterations: 0,
            layout,
            reinforcement: *reinforcement,
            check: initial,
        });
    }
    if !required_area_per_length.is_finite() || required_area_per_length <= 0.0 {
        return Err(RcPunchingDesignError::InvalidInput);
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
            let area = f64::from(count) * std::f64::consts::PI * diameter.powi(2) / 4.0;
            for millimetres in (25..=300).rev() {
                let candidate_layout = RcPunchingStirrupLayout { diameter, count };
                let candidate = RcPunchingReinforcement { area, radial_spacing: f64::from(millimetres) / 1000.0, ..*reinforcement };
                iterations += 1;
                let check = check_rc_punching_reinforced(input, &candidate, materials, concrete_characteristic_strength, concrete_safety_factor, norm)?;
                if check.satisfied {
                    return Ok(RcPunchingDesignResult {
                        initial_utilization: initial.utilization,
                        required_area_per_length,
                        iterations,
                        layout: candidate_layout,
                        reinforcement: candidate,
                        check,
                    });
                }
            }
        }
    }
    Err(RcPunchingDesignError::NoValidLayout)
}

#[cfg(test)]
mod tests {
    use bimopen_structure_norm_ntc2018::Ntc2018;

    use super::*;
    use crate::SampleMaterials;

    fn input() -> RcPunchingInput {
        RcPunchingInput {
            column_width: 0.30,
            column_height: 0.30,
            effective_depth: 0.20,
            reinforcement_ratio_x: 0.005,
            reinforcement_ratio_y: 0.005,
            average_compression: 0.0,
            shear_force: 750_000.0,
        }
    }

    #[test]
    fn punching_redesign_matches_hand_required_area_and_discrete_layout() {
        let reinforcement = RcPunchingReinforcement { area: 0.0002, radial_spacing: 0.05, angle_degrees: 90.0 };
        let result = redesign_rc_punching_stirrups(
            &input(),
            &reinforcement,
            &RcMaterials::sample(),
            30.0e6,
            1.5,
            RcPunchingStirrupLayout { diameter: 0.016, count: 4 },
            &Ntc2018,
        )
        .expect("punching redesign");
        // Hand calculation (c1 = c2 = 0.30 m, d = 0.20 m, fck = 30 MPa, gamma_c = 1.5):
        // u1 = 2(0.30+0.30) + 4π·0.20 = 3.713274 m, u1·d = 0.742655 m²
        // vEd = 1.15·750 000 / 0.742655 = 1 161 373 Pa; vRd,c = 591 890.9 Pa
        // fywd,ef = 250 + 0.25·200 = 300 MPa
        // Asw/sr = (1 161 373 - 0.75·591 890.9)·0.742655 / (1.5·0.20·300e6) = 5.92024e-3 m²/m
        // 1 Ø16 = 201.06 mm² -> sr <= 2.0106e-4 / 5.92024e-3 = 0.03396 m -> 33 mm
        assert!((result.required_area_per_length - 5.920_244_742_485e-3).abs() < 1.0e-12);
        assert_eq!(result.layout, RcPunchingStirrupLayout { diameter: 0.016, count: 1 });
        assert_eq!(result.reinforcement.radial_spacing, 0.033);
        assert!(result.initial_utilization > 1.0);
        assert!(result.check.satisfied);
    }

    #[test]
    fn punching_redesign_stops_for_column_face_and_validates_layout() {
        let reinforcement = RcPunchingReinforcement { area: 0.0002, radial_spacing: 0.05, angle_degrees: 90.0 };
        let layout = RcPunchingStirrupLayout { diameter: 0.016, count: 4 };
        assert_eq!(
            redesign_rc_punching_stirrups(
                &RcPunchingInput { shear_force: 1.0e6, ..input() },
                &reinforcement,
                &RcMaterials::sample(),
                30.0e6,
                1.5,
                layout,
                &Ntc2018
            ),
            Err(RcPunchingDesignError::ColumnFaceGoverning)
        );
        assert_eq!(
            redesign_rc_punching_stirrups(
                &input(),
                &reinforcement,
                &RcMaterials::sample(),
                30.0e6,
                1.5,
                RcPunchingStirrupLayout { diameter: 0.0, count: 4 },
                &Ntc2018
            ),
            Err(RcPunchingDesignError::InvalidInput)
        );
        let adequate = RcPunchingInput { shear_force: 250_000.0, ..input() };
        let unchanged =
            redesign_rc_punching_stirrups(&adequate, &reinforcement, &RcMaterials::sample(), 30.0e6, 1.5, layout, &Ntc2018).expect("already satisfied");
        assert_eq!(unchanged.layout, layout);
        assert_eq!(unchanged.reinforcement, reinforcement);
        assert_eq!(unchanged.iterations, 0);
    }
}
