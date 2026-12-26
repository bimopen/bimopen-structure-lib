// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Discrete bent-bar redesign for reinforced-concrete shear in SI units.

use crate::i18n::tr;
use crate::rc_detailing::BAR_DIAMETERS;
use crate::rc_shear::struts;
use crate::{AnalysisError, RcBentBars, RcMaterials, RcShearCheck, RcShearReinforcement, RectangularRcSection, check_rc_shear};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RcBentBarLayout {
    pub diameter: f64,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RcBentBarDesignResult {
    pub initial_utilization: f64,
    pub required_area_per_length: f64,
    pub iterations: usize,
    pub layout: RcBentBarLayout,
    pub reinforcement: RcShearReinforcement,
    pub check: RcShearCheck,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RcBentBarDesignError {
    InvalidInput,
    /// By the code of the project, with its reason.
    Refused(String),
    ConcreteGoverning,
    NoValidLayout,
}

impl RcBentBarDesignError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidInput => tr("Riprogettazione barre piegate: dati di sezione o armatura non validi").into(),
            Self::Refused(reason) => reason.clone(),
            Self::ConcreteGoverning => tr("Riprogettazione barre piegate: il puntone di calcestruzzo non è sufficiente; aumentare l'armatura non basta").into(),
            Self::NoValidLayout => tr("Riprogettazione barre piegate: nessun layout disponibile soddisfa la verifica").into(),
        }
    }
}

impl Display for RcBentBarDesignError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for RcBentBarDesignError {}

impl From<AnalysisError> for RcBentBarDesignError {
    fn from(error: AnalysisError) -> Self {
        if let AnalysisError::Norm { refusal } = error { Self::Refused(refusal) } else { Self::InvalidInput }
    }
}

pub fn redesign_rc_bent_bars(
    section: &RectangularRcSection,
    materials: &RcMaterials,
    reinforcement: &RcShearReinforcement,
    axial_compression: f64,
    shear_demand: f64,
    layout: RcBentBarLayout,
    norm: &dyn NormPlugin,
) -> Result<RcBentBarDesignResult, RcBentBarDesignError> {
    let Some(bent) = reinforcement.bent_bars else { return Err(RcBentBarDesignError::InvalidInput) };
    if !layout.diameter.is_finite() || layout.diameter <= 0.0 || layout.count == 0 {
        return Err(RcBentBarDesignError::InvalidInput);
    }
    let initial = check_rc_shear(section, materials, reinforcement, axial_compression, shear_demand, norm)?;
    if initial.satisfied {
        return Ok(RcBentBarDesignResult {
            initial_utilization: initial.utilization,
            required_area_per_length: bent.area / bent.spacing,
            iterations: 0,
            layout,
            reinforcement: *reinforcement,
            check: initial,
        });
    }
    if shear_demand.abs() > initial.concrete_capacity {
        return Err(RcBentBarDesignError::ConcreteGoverning);
    }
    let depth = section.reinforcement.iter().map(|layer| layer.depth).fold(0.0_f64, f64::max);
    let angle = bent.angle_degrees.to_radians();
    let required_bent = shear_demand.abs() - initial.stirrup_capacity;
    let truss = norm.concrete_truss().map_err(AnalysisError::from)?;
    let [cot_theta, _] = struts(reinforcement.cot_theta, reinforcement.strut_strength_factor, &truss);
    let coefficient = truss.lever_arm * depth * materials.steel_design_strength * (angle.cos() + cot_theta * angle.sin());
    let required_area_per_length = required_bent / coefficient;
    if !required_area_per_length.is_finite() || required_area_per_length <= 0.0 {
        return Err(RcBentBarDesignError::InvalidInput);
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
                let candidate_layout = RcBentBarLayout { diameter, count };
                let mut candidate = *reinforcement;
                candidate.bent_bars = Some(RcBentBars { area, spacing: f64::from(millimetres) / 1000.0, ..bent });
                iterations += 1;
                let check = check_rc_shear(section, materials, &candidate, axial_compression, shear_demand, norm)?;
                if check.satisfied {
                    return Ok(RcBentBarDesignResult {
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
    Err(RcBentBarDesignError::NoValidLayout)
}

#[cfg(test)]
mod tests {
    use bimopen_structure_norm_ntc2018::Ntc2018;

    use super::*;
    use crate::RebarLayer;
    use crate::SampleMaterials;

    fn section() -> RectangularRcSection {
        RectangularRcSection { width: 0.30, height: 0.40, reinforcement: vec![RebarLayer { area: 0.0004, depth: 0.36 }] }
    }

    fn reinforcement() -> RcShearReinforcement {
        RcShearReinforcement {
            bent_bars: Some(RcBentBars { area: std::f64::consts::PI * 0.008_f64.powi(2) / 4.0, spacing: 0.10, angle_degrees: 45.0 }),
            ..RcShearReinforcement::sample()
        }
    }

    #[test]
    fn bent_bar_redesign_matches_hand_required_area_and_discrete_spacing() {
        let result = redesign_rc_bent_bars(
            &section(),
            &RcMaterials::sample(),
            &reinforcement(),
            0.0,
            330_000.0,
            RcBentBarLayout { diameter: 0.008, count: 1 },
            &Ntc2018,
        )
        .expect("bent-bar redesign");
        assert!((result.required_area_per_length - 0.000_730_377_368_125_724_2).abs() < 1.0e-15);
        assert_eq!(result.layout, RcBentBarLayout { diameter: 0.008, count: 1 });
        assert_eq!(result.reinforcement.bent_bars.expect("bent bars").spacing, 0.068);
        assert!(result.initial_utilization > 1.0);
        assert!(result.check.satisfied);
        assert!(result.check.bent_bar_capacity <= 165_000.0);
    }

    #[test]
    fn bent_bar_redesign_keeps_satisfied_layout_and_detects_concrete_governing() {
        let unchanged = redesign_rc_bent_bars(
            &section(),
            &RcMaterials::sample(),
            &reinforcement(),
            0.0,
            100_000.0,
            RcBentBarLayout { diameter: 0.008, count: 1 },
            &Ntc2018,
        )
        .expect("already satisfied");
        assert_eq!(unchanged.layout, RcBentBarLayout { diameter: 0.008, count: 1 });
        assert_eq!(unchanged.reinforcement, reinforcement());
        assert_eq!(unchanged.iterations, 0);
        assert_eq!(
            redesign_rc_bent_bars(
                &section(),
                &RcMaterials::sample(),
                &reinforcement(),
                0.0,
                500_000.0,
                RcBentBarLayout { diameter: 0.008, count: 1 },
                &Ntc2018
            ),
            Err(RcBentBarDesignError::ConcreteGoverning)
        );
        assert_eq!(
            redesign_rc_bent_bars(&section(), &RcMaterials::sample(), &reinforcement(), 0.0, 330_000.0, RcBentBarLayout { diameter: 0.0, count: 1 }, &Ntc2018),
            Err(RcBentBarDesignError::InvalidInput)
        );
    }
}
