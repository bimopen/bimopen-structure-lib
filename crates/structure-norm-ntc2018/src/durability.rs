// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Environment and concrete cover: NTC 2018 §4.1.2.2.4.2, Circolare 2019 §C4.1.6.1.3.

use crate::concrete_service::{AGGRESSIVE, ORDINARY, VERY_AGGRESSIVE};
use bimopen_structure_norm_api::{Answer, ChoiceId, ConstructionType, Refusal};

/// The condition of an exposure class, NTC 2018 Tab. 4.1.III.
pub fn environment(exposure: &ChoiceId) -> Answer<ChoiceId> {
    Ok(match exposure.as_str() {
        "X0" | "XC1" | "XC2" | "XC3" | "XF1" => ORDINARY,
        "XC4" | "XD1" | "XS1" | "XA1" | "XA2" | "XF2" | "XF3" => AGGRESSIVE,
        "XD2" | "XD3" | "XS2" | "XS3" | "XA3" | "XF4" => VERY_AGGRESSIVE,
        _ => return Err(Refusal::invalid(format!("exposure class {exposure}"))),
    }
    .into())
}

/// The least of NTC 2018 Tab. 2.4.I, years.
pub fn nominal_life(construction: ConstructionType) -> f64 {
    match construction {
        ConstructionType::Temporary => 10.0,
        ConstructionType::Ordinary => 50.0,
        ConstructionType::Grand => 100.0,
    }
}

/// Nominal cover (m) of ordinary bars, Circolare 2019 Tab. C4.1.IV plus the 10 mm placing tolerance; `strength` is fck (Pa), `plate` a slab or a wall.
/// 10 mm more above 50 years of nominal life, 5 mm more below the minimum class of the environment (§C4.1.6.1.3).
pub fn nominal_cover(environment: &ChoiceId, strength: f64, plate: bool, nominal_life: f64) -> Answer<f64> {
    // Cmin, C0 (N/mm²); minimum covers (mm) of plates and of other elements from C0 up; 5 mm more between Cmin and C0.
    let (minimum_class, high_class, [plates, others]) = match environment.as_str() {
        ORDINARY => (25.0, 35.0, [15.0, 20.0]),
        AGGRESSIVE => (30.0, 40.0, [25.0, 30.0]),
        VERY_AGGRESSIVE => (35.0, 45.0, [35.0, 40.0]),
        _ => return Err(Refusal::invalid(format!("environment {environment}"))),
    };
    let class = strength / 1.0e6 + 1.0e-6;
    let mut cover = if plate { plates } else { others } + 10.0;
    cover += if class < high_class { 5.0 } else { 0.0 } + if class < minimum_class { 5.0 } else { 0.0 };
    cover += if nominal_life > 50.0 { 10.0 } else { 0.0 };
    Ok(cover / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nominal_covers_are_those_of_the_table_plus_the_tolerance() {
        let cover = |environment: &str, class: f64, plate, life| nominal_cover(&environment.into(), class * 1.0e6, plate, life).expect("listed");
        // Tab. C4.1.IV + 10 mm: plates C ≥ C0, plates C < C0, others C ≥ C0, others C < C0.
        let table = [(ORDINARY, 35.0, 25.0, [25, 30, 30, 35]), (AGGRESSIVE, 40.0, 30.0, [35, 40, 40, 45]), (VERY_AGGRESSIVE, 45.0, 35.0, [45, 50, 50, 55])];
        for (environment, high, low, expected) in table {
            let found =
                [(high, true), (low, true), (high, false), (low, false)].map(|(class, plate)| (cover(environment, class, plate, 50.0) * 1000.0).round() as i32);
            assert_eq!(found, expected, "{environment}");
        }
        // C20/25 below Cmin: 25 + 10 + 5; 100 years: 10 mm more.
        assert!((cover(ORDINARY, 20.0, false, 50.0) - 0.040).abs() < 1.0e-12);
        assert!((cover(ORDINARY, 25.0, false, 100.0) - 0.045).abs() < 1.0e-12);
    }
}
