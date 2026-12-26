// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::i18n::tr;
use crate::rc_detailing::STIRRUP_DIAMETERS;
use crate::{AnalysisError, RcMaterials, RcShearCheck, RcShearReinforcement, RectangularRcSection, check_rc_shear};
use bimopen_structure_norm_api::NormPlugin;
use std::fmt::{Display, Formatter};

#[derive(Clone, Debug, PartialEq)]
pub struct RcShearDesignResult {
    pub initial_utilization: f64,
    pub required_area_per_length: f64,
    pub iterations: usize,
    pub reinforcement: RcShearReinforcement,
    pub check: RcShearCheck,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RcShearDesignError {
    InvalidInput,
    /// By the code of the project, with its reason.
    Refused(String),
    ConcreteGoverning,
    NoValidLayout,
}

impl RcShearDesignError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidInput => tr("Riprogettazione taglio: dati di sezione o armatura non validi").into(),
            Self::Refused(reason) => reason.clone(),
            Self::ConcreteGoverning => tr("Riprogettazione taglio: il puntone di calcestruzzo non è sufficiente; aumentare le staffe non basta").into(),
            Self::NoValidLayout => tr("Riprogettazione taglio: nessun layout di staffe disponibile soddisfa la verifica").into(),
        }
    }
}

impl Display for RcShearDesignError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for RcShearDesignError {}

impl From<AnalysisError> for RcShearDesignError {
    fn from(error: AnalysisError) -> Self {
        if let AnalysisError::Norm { refusal } = error { Self::Refused(refusal) } else { Self::InvalidInput }
    }
}

pub fn redesign_rc_shear(
    section: &RectangularRcSection,
    materials: &RcMaterials,
    reinforcement: &RcShearReinforcement,
    axial_compression: f64,
    shear_demand: f64,
    norm: &dyn NormPlugin,
) -> Result<RcShearDesignResult, RcShearDesignError> {
    if reinforcement.stirrup_legs_x == 0
        || reinforcement.stirrup_legs_y == 0
        || !reinforcement.stirrup_diameter.is_finite()
        || reinforcement.stirrup_diameter <= 0.0
    {
        return Err(RcShearDesignError::InvalidInput);
    }
    let initial = check_rc_shear(section, materials, reinforcement, axial_compression, shear_demand, norm)?;
    if initial.satisfied {
        return Ok(RcShearDesignResult {
            initial_utilization: initial.utilization,
            required_area_per_length: reinforcement.area / reinforcement.spacing,
            iterations: 0,
            reinforcement: *reinforcement,
            check: initial,
        });
    }
    if shear_demand.abs() > initial.concrete_capacity {
        return Err(RcShearDesignError::ConcreteGoverning);
    }
    let mut diameters = vec![reinforcement.stirrup_diameter];
    for diameter in STIRRUP_DIAMETERS {
        if !diameters.contains(&diameter) {
            diameters.push(diameter);
        }
    }
    // Asw is the area of the legs parallel to VEd only. The
    // check takes one area for the resultant shear, so the legs of the weaker direction govern.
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
            let check = check_rc_shear(section, materials, &candidate, axial_compression, shear_demand, norm)?;
            if check.satisfied {
                return Ok(RcShearDesignResult {
                    initial_utilization: initial.utilization,
                    required_area_per_length: area / candidate.spacing,
                    iterations,
                    reinforcement: candidate,
                    check,
                });
            }
        }
    }
    Err(RcShearDesignError::NoValidLayout)
}

#[cfg(test)]
mod tests {
    use bimopen_structure_norm_ntc2018::Ntc2018;

    use super::*;
    use crate::RebarLayer;
    use crate::SampleMaterials;

    fn section() -> RectangularRcSection {
        RectangularRcSection {
            width: 0.30,
            height: 0.50,
            reinforcement: vec![RebarLayer { area: 0.0004, depth: 0.06 }, RebarLayer { area: 0.0004, depth: 0.44 }],
        }
    }

    #[test]
    fn redesign_finds_expected_8mm_stirrups_at_38mm() {
        let reinforcement = RcShearReinforcement::sample();
        let initial = check_rc_shear(&section(), &RcMaterials::sample(), &reinforcement, 0.0, 400_000.0, &Ntc2018).expect("initial check");
        assert!(!initial.satisfied);
        assert!((initial.concrete_capacity - 420_849.0).abs() < 1.0);
        let result = redesign_rc_shear(&section(), &RcMaterials::sample(), &reinforcement, 0.0, 400_000.0, &Ntc2018).expect("redesign");
        // Hand calculation with alpha = 90°, cot(theta) = 1, d = 0.44 m:
        // default stirrups 2+2 legs: only the 2 legs parallel to VEd count, Asw = 2·π·8²/4 = 100.53 mm²
        // VRsd = 0.9·d·Asw/s·fyd >= 400 000 N -> s <= 0.9·0.44·1.0053e-4·391.3e6 / 400 000 = 0.03894 m
        // s = 38 mm gives VRsd = 409 941 N, s = 39 mm gives 399 430 N < 400 000 N.
        assert!((result.reinforcement.stirrup_diameter - 0.008).abs() < 1.0e-12);
        assert!((result.reinforcement.spacing - 0.038).abs() < 1.0e-12);
        assert!((result.reinforcement.area - 0.000_100_530_964_914_873_4).abs() < 1.0e-12);
        assert!((result.check.stirrup_capacity - 409_940.936).abs() < 1.0);
        assert!(result.check.satisfied);
        assert!(result.initial_utilization > 1.0);
        assert!(result.check.utilization <= 1.0);
    }

    #[test]
    fn satisfied_layout_is_unchanged_and_concrete_governing_stops_redesign() {
        let reinforcement = RcShearReinforcement::sample();
        let unchanged = redesign_rc_shear(&section(), &RcMaterials::sample(), &reinforcement, 0.0, 100_000.0, &Ntc2018).expect("already satisfied");
        assert_eq!(unchanged.reinforcement, reinforcement);
        assert_eq!(unchanged.iterations, 0);
        assert_eq!(redesign_rc_shear(&section(), &RcMaterials::sample(), &reinforcement, 0.0, 500_000.0, &Ntc2018), Err(RcShearDesignError::ConcreteGoverning));
    }
}
