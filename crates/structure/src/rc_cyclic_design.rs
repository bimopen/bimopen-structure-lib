// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Transverse reinforcement redesign for cyclic shear in SI units.

use crate::i18n::tr;
use crate::rc_cyclic::cyclic_shear;
use crate::rc_detailing::STIRRUP_DIAMETERS;
use crate::{AnalysisError, RcCyclicCheck, RcCyclicDemand, RcCyclicSection, RcElementImportance, RcMaterials, RcShearReinforcement, check_rc_cyclic_shear};
use bimopen_structure_norm_api::NormPlugin;
use std::fmt::{Display, Formatter};

#[derive(Clone, Debug, PartialEq)]
pub struct RcCyclicDesignResult {
    pub initial_utilization: f64,
    pub required_area_per_length: f64,
    pub iterations: usize,
    pub reinforcement: RcShearReinforcement,
    pub check: RcCyclicCheck,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RcCyclicDesignError {
    InvalidInput,
    /// By the code of the project, with its reason.
    Refused(String),
    NoValidLayout,
}

impl RcCyclicDesignError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidInput => tr("Riprogettazione taglio ciclico: dati di sezione o armatura non validi").into(),
            Self::Refused(reason) => reason.clone(),
            Self::NoValidLayout => tr("Riprogettazione taglio ciclico: nessun layout di staffe disponibile soddisfa la verifica").into(),
        }
    }
}

impl Display for RcCyclicDesignError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for RcCyclicDesignError {}

impl From<AnalysisError> for RcCyclicDesignError {
    fn from(error: AnalysisError) -> Self {
        if let AnalysisError::Norm { refusal } = error { Self::Refused(refusal) } else { Self::InvalidInput }
    }
}

pub fn redesign_rc_cyclic_stirrups(
    section: &RcCyclicSection,
    materials: &RcMaterials,
    importance: RcElementImportance,
    demand: RcCyclicDemand,
    reinforcement: &RcShearReinforcement,
    effective_depth: f64,
    norm: &dyn NormPlugin,
) -> Result<RcCyclicDesignResult, RcCyclicDesignError> {
    if reinforcement.stirrup_legs_x == 0
        || reinforcement.stirrup_legs_y == 0
        || !reinforcement.stirrup_diameter.is_finite()
        || reinforcement.stirrup_diameter <= 0.0
        || !effective_depth.is_finite()
        || effective_depth <= 0.0
    {
        return Err(RcCyclicDesignError::InvalidInput);
    }
    let initial = check_rc_cyclic_shear(section, materials, importance, demand, norm)?;
    if initial.satisfied {
        return Ok(RcCyclicDesignResult {
            initial_utilization: initial.utilization,
            required_area_per_length: reinforcement.area / reinforcement.spacing,
            iterations: 0,
            reinforcement: *reinforcement,
            check: initial,
        });
    }
    let resistance = norm.concrete_cyclic_shear(&cyclic_shear(section, materials, importance, demand)).map_err(AnalysisError::from)?;
    let required_transverse = (demand.shear.abs() * resistance.safety_factor - initial.axial_capacity) / initial.ductility_factor - initial.concrete_capacity;
    let lever_arm = norm.concrete_truss().map_err(AnalysisError::from)?.lever_arm * effective_depth;
    let required_area_per_length = required_transverse / (lever_arm * materials.steel_design_strength);
    if !required_area_per_length.is_finite() || required_area_per_length <= 0.0 {
        return Err(RcCyclicDesignError::InvalidInput);
    }
    let mut diameters = vec![reinforcement.stirrup_diameter];
    for diameter in STIRRUP_DIAMETERS {
        if !diameters.contains(&diameter) {
            diameters.push(diameter);
        }
    }
    // The legs parallel to the shear alone count; one area is
    // used for the resultant shear, so the legs of the weaker direction govern.
    let legs = reinforcement.stirrup_legs_x.min(reinforcement.stirrup_legs_y);
    let mut iterations = 0;
    for diameter in diameters {
        let area = f64::from(legs) * std::f64::consts::PI * diameter.powi(2) / 4.0;
        for millimetres in (25..=300).rev() {
            let mut candidate = *reinforcement;
            candidate.stirrup_diameter = diameter;
            candidate.area = area;
            candidate.spacing = f64::from(millimetres) / 1000.0;
            iterations += 1;
            let transverse_capacity = candidate.area / candidate.spacing * lever_arm * materials.steel_design_strength;
            let check = check_rc_cyclic_shear(section, materials, importance, RcCyclicDemand { transverse_capacity, ..demand }, norm)?;
            if check.satisfied {
                return Ok(RcCyclicDesignResult {
                    initial_utilization: initial.utilization,
                    required_area_per_length,
                    iterations,
                    reinforcement: candidate,
                    check,
                });
            }
        }
    }
    Err(RcCyclicDesignError::NoValidLayout)
}

#[cfg(test)]
mod tests {
    use bimopen_structure_norm_ntc2018::Ntc2018;

    use super::*;
    use crate::SampleMaterials;

    fn materials() -> RcMaterials {
        RcMaterials { concrete_design_strength: 17.0e6, steel_design_strength: 450.0e6 / 1.15, ..RcMaterials::sample() }
    }

    fn demand() -> RcCyclicDemand {
        RcCyclicDemand { axial_compression: 1.0e6, plastic_ductility: 1.5, transverse_capacity: 0.0, shear: 500_000.0 }
    }

    #[test]
    fn cyclic_redesign_matches_hand_required_area_and_discrete_spacing() {
        let result = redesign_rc_cyclic_stirrups(
            &RcCyclicSection::sample(),
            &materials(),
            RcElementImportance::Primary,
            demand(),
            &RcShearReinforcement::sample(),
            0.36,
            &Ntc2018,
        )
        .expect("cyclic redesign");
        // Hand calculation (MN, m):
        // axial  = (0.40 - 0.04) / (2·1.0) · min(1.0; 0.55·0.12·17) MN = 0.18 · 1.0 = 0.180 MN = 180 000 N
        // concrete = 0.16 · max(0.5; 1.0) · (1 - 0.16·min(5; 2.5)) · sqrt(17 MPa) · 0.12 m²
        //          = 0.16 · 0.6 · 4.1231056 · 0.12 = 0.04749818 MN = 47 498.18 N
        // Vw,req = (500 000·1.15 - 180 000) / 0.975 - 47 498.18 = 357 630.03 N
        // Asw/s  = 357 630.03 / (0.9·0.36 m · 391.304 MPa) = 2.82081e-3 m²/m
        // 2+2 legs Ø8: only the 2 legs parallel to the shear count, 100.53 mm²
        //   -> s <= 1.0053e-4 / 2.82081e-3 = 0.0356 m -> 35 mm
        assert!((result.check.axial_capacity - 180_000.0).abs() < 1.0e-6);
        assert!((result.check.concrete_capacity - 47_498.176_807).abs() < 1.0e-3);
        assert!((result.required_area_per_length - 2.820_812_98e-3).abs() < 1.0e-11);
        assert_eq!(result.reinforcement.stirrup_diameter, 0.008);
        assert_eq!(result.reinforcement.spacing, 0.035);
        assert!((result.reinforcement.area - 2.0 * std::f64::consts::PI * 0.008 * 0.008 / 4.0).abs() < 1.0e-15);
        assert!(result.initial_utilization > 1.0);
        assert!(result.check.satisfied);
    }

    #[test]
    fn cyclic_redesign_keeps_satisfied_layout_and_validates_input() {
        let reinforcement = RcShearReinforcement::sample();
        let unchanged = redesign_rc_cyclic_stirrups(
            &RcCyclicSection::sample(),
            &materials(),
            RcElementImportance::Primary,
            RcCyclicDemand { shear: 100_000.0, ..demand() },
            &reinforcement,
            0.36,
            &Ntc2018,
        )
        .expect("already satisfied");
        assert_eq!(unchanged.reinforcement, reinforcement);
        assert_eq!(unchanged.iterations, 0);
        assert_eq!(
            redesign_rc_cyclic_stirrups(
                &RcCyclicSection::sample(),
                &materials(),
                RcElementImportance::Primary,
                demand(),
                &RcShearReinforcement { stirrup_diameter: 0.0, ..reinforcement },
                0.36,
                &Ntc2018
            ),
            Err(RcCyclicDesignError::InvalidInput)
        );
        assert_eq!(
            redesign_rc_cyclic_stirrups(
                &RcCyclicSection::sample(),
                &materials(),
                RcElementImportance::Primary,
                RcCyclicDemand { shear: 1.0e300, ..demand() },
                &reinforcement,
                0.36,
                &Ntc2018
            ),
            Err(RcCyclicDesignError::NoValidLayout)
        );
    }
}
