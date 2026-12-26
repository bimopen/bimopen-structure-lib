// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::i18n::tr;
use crate::rc_detailing::STIRRUP_DIAMETERS;
use crate::{AnalysisError, RcMaterials, RcShearReinforcement, RcTorsionCheck, RcTorsionReinforcement, RectangularRcSection, check_rc_torsion};
use bimopen_structure_norm_api::{Answer, NormPlugin};
use std::fmt::{Display, Formatter};

#[derive(Clone, Debug, PartialEq)]
pub struct RcTorsionDesignResult {
    pub initial_utilization: f64,
    pub required_area_per_length: f64,
    pub iterations: usize,
    pub stirrup_diameter: f64,
    pub reinforcement: RcTorsionReinforcement,
    pub check: RcTorsionCheck,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RcTorsionLongitudinalDesignResult {
    pub initial_utilization: f64,
    pub longitudinal_area: f64,
    pub reinforcement: RcTorsionReinforcement,
    pub check: RcTorsionCheck,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RcTorsionDesignError {
    InvalidInput,
    /// By the code of the project, with its reason.
    Refused(String),
    ConcreteGoverning,
    LongitudinalGoverning,
    StirrupsGoverning,
    NoValidLayout,
    NoValidLongitudinalArea,
}

impl RcTorsionDesignError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidInput => tr("Riprogettazione torsione: dati di sezione o armatura non validi").into(),
            Self::Refused(reason) => reason.clone(),
            Self::ConcreteGoverning => tr("Riprogettazione torsione: il calcestruzzo non è sufficiente; aumentare le armature non basta").into(),
            Self::LongitudinalGoverning => tr("Riprogettazione torsione: aumentare prima l'armatura longitudinale; le staffe non governano").into(),
            Self::StirrupsGoverning => tr("Riprogettazione torsione: aumentare prima le staffe; l'armatura longitudinale non governa").into(),
            Self::NoValidLayout => tr("Riprogettazione torsione: nessun layout di staffe disponibile soddisfa la verifica").into(),
            Self::NoValidLongitudinalArea => tr("Riprogettazione torsione: nessuna area longitudinale disponibile soddisfa la verifica").into(),
        }
    }
}

impl Display for RcTorsionDesignError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for RcTorsionDesignError {}

impl From<AnalysisError> for RcTorsionDesignError {
    fn from(error: AnalysisError) -> Self {
        if let AnalysisError::Norm { refusal } = error { Self::Refused(refusal) } else { Self::InvalidInput }
    }
}

/// Stirrups that carry shear and torsion together, by the code: each leg parallel to the shear has its share of `shear`, each wall leg the
/// area per length `torsion.stirrup_area / torsion.spacing`. The spacing is rounded down to the millimetre.
pub fn combine_shear_and_torsion_stirrups(
    shear: &RcShearReinforcement,
    torsion: &RcTorsionReinforcement,
    stirrup_diameter: f64,
    norm: &dyn NormPlugin,
) -> Answer<RcShearReinforcement> {
    let legs = shear.stirrup_legs_x.min(shear.stirrup_legs_y).max(1);
    let leg_area = std::f64::consts::PI * stirrup_diameter.powi(2) / 4.0;
    let per_leg = norm.shear_torsion_stirrups(shear.area / (f64::from(legs) * shear.spacing), torsion.stirrup_area / torsion.spacing)?;
    let spacing = ((leg_area / per_leg) * 1000.0).floor().max(1.0) / 1000.0;
    Ok(RcShearReinforcement { stirrup_diameter, area: f64::from(legs) * leg_area, spacing, ..*shear })
}

/// `stirrup_legs` is the number of legs on one wall of the closed stirrup: As of the torsion
/// is the area of a single leg, so a perimeter stirrup counts 1.
pub fn redesign_rc_torsion_stirrups(
    section: &RectangularRcSection,
    materials: &RcMaterials,
    reinforcement: &RcTorsionReinforcement,
    stirrup_diameter: f64,
    stirrup_legs: u32,
    torsion_demand: f64,
    norm: &dyn NormPlugin,
) -> Result<RcTorsionDesignResult, RcTorsionDesignError> {
    if stirrup_legs == 0 || !stirrup_diameter.is_finite() || stirrup_diameter <= 0.0 {
        return Err(RcTorsionDesignError::InvalidInput);
    }
    let initial = check_rc_torsion(section, materials, reinforcement, torsion_demand, norm)?;
    if initial.satisfied {
        return Ok(RcTorsionDesignResult {
            initial_utilization: initial.utilization,
            required_area_per_length: reinforcement.stirrup_area / reinforcement.spacing,
            iterations: 0,
            stirrup_diameter,
            reinforcement: *reinforcement,
            check: initial,
        });
    }
    if torsion_demand.abs() > initial.concrete_capacity {
        return Err(RcTorsionDesignError::ConcreteGoverning);
    }
    if torsion_demand.abs() > initial.longitudinal_capacity {
        return Err(RcTorsionDesignError::LongitudinalGoverning);
    }
    let mut diameters = vec![stirrup_diameter];
    for diameter in STIRRUP_DIAMETERS {
        if !diameters.contains(&diameter) {
            diameters.push(diameter);
        }
    }
    let mut iterations = 0;
    for diameter in diameters {
        let area = f64::from(stirrup_legs) * std::f64::consts::PI * diameter.powi(2) / 4.0;
        for millimetres in (25..=300).rev() {
            let mut candidate = *reinforcement;
            candidate.stirrup_area = area;
            candidate.spacing = f64::from(millimetres) / 1000.0;
            iterations += 1;
            let check = check_rc_torsion(section, materials, &candidate, torsion_demand, norm)?;
            if check.satisfied {
                return Ok(RcTorsionDesignResult {
                    initial_utilization: initial.utilization,
                    required_area_per_length: area / candidate.spacing,
                    iterations,
                    stirrup_diameter: diameter,
                    reinforcement: candidate,
                    check,
                });
            }
        }
    }
    Err(RcTorsionDesignError::NoValidLayout)
}

pub fn redesign_rc_torsion_longitudinal(
    section: &RectangularRcSection,
    materials: &RcMaterials,
    reinforcement: &RcTorsionReinforcement,
    torsion_demand: f64,
    norm: &dyn NormPlugin,
) -> Result<RcTorsionLongitudinalDesignResult, RcTorsionDesignError> {
    let initial = check_rc_torsion(section, materials, reinforcement, torsion_demand, norm)?;
    if initial.satisfied {
        return Ok(RcTorsionLongitudinalDesignResult {
            initial_utilization: initial.utilization,
            longitudinal_area: reinforcement.longitudinal_area,
            reinforcement: *reinforcement,
            check: initial,
        });
    }
    if torsion_demand.abs() > initial.concrete_capacity {
        return Err(RcTorsionDesignError::ConcreteGoverning);
    }
    if torsion_demand.abs() > initial.stirrup_capacity {
        return Err(RcTorsionDesignError::StirrupsGoverning);
    }
    let mut candidate = *reinforcement;
    candidate.longitudinal_area = initial.required_longitudinal_area;
    for _ in 0..4 {
        let check = check_rc_torsion(section, materials, &candidate, torsion_demand, norm)?;
        if check.satisfied {
            return Ok(RcTorsionLongitudinalDesignResult {
                initial_utilization: initial.utilization,
                longitudinal_area: candidate.longitudinal_area,
                reinforcement: candidate,
                check,
            });
        }
        candidate.longitudinal_area = f64::from_bits(candidate.longitudinal_area.to_bits() + 1);
    }
    Err(RcTorsionDesignError::NoValidLongitudinalArea)
}

pub fn redesign_rc_torsion_combined(
    section: &RectangularRcSection,
    materials: &RcMaterials,
    reinforcement: &RcTorsionReinforcement,
    stirrup_diameter: f64,
    stirrup_legs: u32,
    torsion_demand: f64,
    norm: &dyn NormPlugin,
) -> Result<RcTorsionDesignResult, RcTorsionDesignError> {
    if stirrup_legs == 0 || !stirrup_diameter.is_finite() || stirrup_diameter <= 0.0 {
        return Err(RcTorsionDesignError::InvalidInput);
    }
    let initial = check_rc_torsion(section, materials, reinforcement, torsion_demand, norm)?;
    if initial.satisfied {
        return Ok(RcTorsionDesignResult {
            initial_utilization: initial.utilization,
            required_area_per_length: reinforcement.stirrup_area / reinforcement.spacing,
            iterations: 0,
            stirrup_diameter,
            reinforcement: *reinforcement,
            check: initial,
        });
    }
    if torsion_demand.abs() > initial.concrete_capacity {
        return Err(RcTorsionDesignError::ConcreteGoverning);
    }
    if torsion_demand.abs() <= initial.stirrup_capacity {
        let result = redesign_rc_torsion_longitudinal(section, materials, reinforcement, torsion_demand, norm)?;
        return Ok(RcTorsionDesignResult {
            initial_utilization: result.initial_utilization,
            required_area_per_length: reinforcement.stirrup_area / reinforcement.spacing,
            iterations: 1,
            stirrup_diameter,
            reinforcement: result.reinforcement,
            check: result.check,
        });
    }
    let mut diameters = vec![stirrup_diameter];
    for diameter in STIRRUP_DIAMETERS {
        if !diameters.contains(&diameter) {
            diameters.push(diameter);
        }
    }
    let mut iterations = 0;
    for diameter in diameters {
        let area = f64::from(stirrup_legs) * std::f64::consts::PI * diameter.powi(2) / 4.0;
        for millimetres in (25..=300).rev() {
            let mut candidate = *reinforcement;
            candidate.stirrup_area = area;
            candidate.spacing = f64::from(millimetres) / 1000.0;
            iterations += 1;
            let stirrup_check = check_rc_torsion(section, materials, &candidate, torsion_demand, norm)?;
            if torsion_demand.abs() > stirrup_check.stirrup_capacity {
                continue;
            }
            candidate.longitudinal_area = candidate.longitudinal_area.max(initial.required_longitudinal_area);
            for _ in 0..4 {
                let check = check_rc_torsion(section, materials, &candidate, torsion_demand, norm)?;
                if check.satisfied {
                    return Ok(RcTorsionDesignResult {
                        initial_utilization: initial.utilization,
                        required_area_per_length: area / candidate.spacing,
                        iterations,
                        stirrup_diameter: diameter,
                        reinforcement: candidate,
                        check,
                    });
                }
                candidate.longitudinal_area = f64::from_bits(candidate.longitudinal_area.to_bits() + 1);
            }
        }
    }
    Err(RcTorsionDesignError::NoValidLayout)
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

    fn materials() -> RcMaterials {
        RcMaterials { concrete_design_strength: 40.0e6, ..RcMaterials::sample() }
    }

    #[test]
    fn torsion_redesign_finds_expected_stirrups_without_changing_longitudinal_area() {
        let reinforcement = RcTorsionReinforcement { longitudinal_area: 0.003, ..RcTorsionReinforcement::sample() };
        let result = redesign_rc_torsion_stirrups(&section(), &materials(), &reinforcement, 0.008, 1, 110_000.0, &Ntc2018).expect("torsion redesign");
        // As = area of ONE leg (Ø8 = 50.265 mm²), A = (0.30-t)(0.50-t) = 0.0837890625 m²:
        // As/s >= 110 000 / (2·0.0837890625·391.3e6·1) = 1.67762e-3 m²/m -> s <= 5.0265e-5 / 1.67762e-3 = 0.02996 m
        // -> s = 29 mm, TRsd = 2·0.0837890625·5.0265e-5/0.029·391.3e6 = 113 656 N >= 110 000 N.
        // (Counting the 4 legs of a 2+2 stirrup gave s = 119 mm and TRsd four times too large.)
        assert!((result.reinforcement.stirrup_area - std::f64::consts::PI * 0.008 * 0.008 / 4.0).abs() < 1.0e-15);
        assert!((result.reinforcement.spacing - 0.029).abs() < 1.0e-12);
        assert!((result.check.stirrup_capacity - 113_656.0).abs() < 5.0);
        assert!((result.reinforcement.longitudinal_area - 0.003).abs() < 1.0e-12);
        assert!(result.check.satisfied);
        assert!(result.initial_utilization > 1.0);
        assert!(result.check.utilization <= 1.0);
    }

    #[test]
    fn torsion_stops_for_concrete_or_longitudinal_governing() {
        let reinforcement = RcTorsionReinforcement::sample();
        assert_eq!(
            redesign_rc_torsion_stirrups(&section(), &materials(), &reinforcement, 0.008, 1, 200_000.0, &Ntc2018),
            Err(RcTorsionDesignError::ConcreteGoverning)
        );
        assert_eq!(
            redesign_rc_torsion_stirrups(&section(), &materials(), &reinforcement, 0.008, 1, 80_000.0, &Ntc2018),
            Err(RcTorsionDesignError::LongitudinalGoverning)
        );
        let reinforcement = RcTorsionReinforcement { longitudinal_area: 0.003, ..RcTorsionReinforcement::sample() };
        let unchanged = redesign_rc_torsion_stirrups(&section(), &materials(), &reinforcement, 0.008, 1, 50_000.0, &Ntc2018).expect("already satisfied");
        assert_eq!(unchanged.reinforcement, reinforcement);
        assert_eq!(unchanged.iterations, 0);
    }

    #[test]
    fn torsion_longitudinal_redesign_uses_hand_calculated_area_and_preserves_stirrups() {
        let reinforcement = RcTorsionReinforcement::sample();
        let result = redesign_rc_torsion_longitudinal(&section(), &materials(), &reinforcement, 80_000.0, &Ntc2018).expect("longitudinal redesign");
        let expected = 80_000.0 * 1.225 / (2.0 * 0.0837890625 * 391.3e6);
        assert!((result.longitudinal_area - expected).abs() <= expected * 1.0e-12);
        assert!((result.reinforcement.stirrup_area - reinforcement.stirrup_area).abs() < 1.0e-15);
        assert!((result.reinforcement.spacing - reinforcement.spacing).abs() < 1.0e-15);
        assert!(result.initial_utilization > 1.0);
        assert!(result.check.satisfied);
        assert!(result.check.utilization <= 1.0);
    }

    #[test]
    fn torsion_longitudinal_stops_for_concrete_or_stirrups_and_keeps_satisfied_layout() {
        let reinforcement = RcTorsionReinforcement::sample();
        assert_eq!(
            redesign_rc_torsion_longitudinal(&section(), &materials(), &reinforcement, 200_000.0, &Ntc2018),
            Err(RcTorsionDesignError::ConcreteGoverning)
        );
        assert_eq!(
            redesign_rc_torsion_longitudinal(&section(), &materials(), &reinforcement, 110_000.0, &Ntc2018),
            Err(RcTorsionDesignError::StirrupsGoverning)
        );
        let reinforcement = RcTorsionReinforcement { longitudinal_area: 0.003, ..RcTorsionReinforcement::sample() };
        let unchanged = redesign_rc_torsion_longitudinal(&section(), &materials(), &reinforcement, 50_000.0, &Ntc2018).expect("already satisfied");
        assert_eq!(unchanged.reinforcement, reinforcement);
        assert_eq!(unchanged.longitudinal_area, reinforcement.longitudinal_area);
    }
}

#[cfg(test)]
mod sum_tests {
    use super::*;
    use bimopen_structure_norm_ntc2018::Ntc2018;
    use bimopen_structure_norm_sample::SampleCode;

    #[test]
    fn shear_and_torsion_stirrups_are_summed_per_leg() {
        // Shear: 2+2 legs Ø8 at 100 mm -> Asw/s = 2·50.265e-6/0.10 = 1.00531e-3 m²/m, i.e. 5.0265e-4 per leg.
        // Torsion: one leg Ø8 at 150 mm -> As/s = 5.0265e-5/0.15 = 3.3510e-4 m²/m per leg.
        // Sum per leg = 8.3776e-4 m²/m; with Ø10 (78.540 mm²):
        // s <= 7.8540e-5 / 8.3776e-4 = 0.09375 m -> 93 mm; Asw = 2·78.540 = 157.08 mm².
        let leg8 = std::f64::consts::PI * 0.008 * 0.008 / 4.0;
        let shear = RcShearReinforcement { area: 2.0 * leg8, spacing: 0.10, ..RcShearReinforcement::sample() };
        let torsion = RcTorsionReinforcement { stirrup_area: leg8, spacing: 0.15, ..RcTorsionReinforcement::sample() };
        let combined = combine_shear_and_torsion_stirrups(&shear, &torsion, 0.010, &Ntc2018).expect("covered");
        assert_eq!(combined.spacing, 0.093);
        assert!((combined.area - 2.0 * std::f64::consts::PI * 0.010 * 0.010 / 4.0).abs() < 1.0e-15);
        assert_eq!(combined.stirrup_diameter, 0.010);
        assert_eq!(combined.stirrup_legs_x, 2);
        // The shear capacity per length never drops below the original one.
        assert!(combined.area / combined.spacing > shear.area / shear.spacing);
        // The sample code takes the greater: 78.540/0.50265 = 156.25 mm.
        assert_eq!(combine_shear_and_torsion_stirrups(&shear, &torsion, 0.010, &SampleCode).expect("covered").spacing, 0.156);
        // A code that does not say leaves them undone.
        assert!(combine_shear_and_torsion_stirrups(&shear, &torsion, 0.010, &bimopen_structure_norm_eurocode::Eurocode::default()).is_err());
    }
}

#[cfg(test)]
mod combined_tests {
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

    fn materials() -> RcMaterials {
        RcMaterials { concrete_design_strength: 40.0e6, ..RcMaterials::sample() }
    }

    #[test]
    fn combined_torsion_redesign_resolves_both_governing_mechanisms() {
        let reinforcement = RcTorsionReinforcement::sample();
        let initial = check_rc_torsion(&section(), &materials(), &reinforcement, 110_000.0, &Ntc2018).expect("initial check");
        assert!(110_000.0 > initial.stirrup_capacity && 110_000.0 > initial.longitudinal_capacity);
        let result = redesign_rc_torsion_combined(&section(), &materials(), &reinforcement, 0.008, 1, 110_000.0, &Ntc2018).expect("combined redesign");
        let expected_area = 110_000.0 * 1.225 / (2.0 * 0.0837890625 * 391.3e6);
        // One leg Ø8 per wall (eq. 4.1.36): s = 29 mm, see the stirrup-only test above.
        assert!((result.reinforcement.spacing - 0.029).abs() < 1.0e-12);
        assert!((result.reinforcement.longitudinal_area - expected_area).abs() <= expected_area * 1.0e-12);
        assert!(result.check.satisfied);
        assert!(result.check.stirrup_capacity >= 110_000.0);
        assert!(result.check.longitudinal_capacity >= 110_000.0);
    }

    #[test]
    fn combined_torsion_preserves_stirrups_when_only_longitudinal_governs() {
        let reinforcement = RcTorsionReinforcement::sample();
        let result = redesign_rc_torsion_combined(&section(), &materials(), &reinforcement, 0.008, 1, 80_000.0, &Ntc2018).expect("longitudinal redesign");
        assert_eq!(result.reinforcement.stirrup_area, reinforcement.stirrup_area);
        assert_eq!(result.reinforcement.spacing, reinforcement.spacing);
        assert!(result.reinforcement.longitudinal_area > reinforcement.longitudinal_area);
        let satisfied = RcTorsionReinforcement { longitudinal_area: 0.003, ..RcTorsionReinforcement::sample() };
        let unchanged = redesign_rc_torsion_combined(&section(), &materials(), &satisfied, 0.008, 1, 50_000.0, &Ntc2018).expect("already satisfied");
        assert_eq!(unchanged.reinforcement, satisfied);
        assert_eq!(unchanged.iterations, 0);
        assert_eq!(
            redesign_rc_torsion_combined(&section(), &materials(), &reinforcement, 0.008, 1, 200_000.0, &Ntc2018),
            Err(RcTorsionDesignError::ConcreteGoverning)
        );
    }
}
