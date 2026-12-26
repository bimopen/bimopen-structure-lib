// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! NTC 2018 §4.1.2.2 and Circolare 2019 §C4.1.2.2: reinforced concrete in service.

use bimopen_structure_norm_api::{
    Answer, Choice, RcBondType, RcCrackCombination, RcCrackDemand, RcCrackLimit, RcCrackVerdict, RcCrackWidth, RcCrackedTie, RcReinforcementSensitivity,
    RcServiceCombination, RcServiceStressLimits, RcStrainDistribution, Refusal,
};

pub const ORDINARY: &str = "Ordinary";
pub const AGGRESSIVE: &str = "Aggressive";
pub const VERY_AGGRESSIVE: &str = "VeryAggressive";

/// Tab. 4.1.III.
pub fn environments() -> Vec<Choice> {
    vec![Choice::new(ORDINARY, "Ordinarie"), Choice::new(AGGRESSIVE, "Aggressive"), Choice::new(VERY_AGGRESSIVE, "Molto aggressive")]
}

/// §4.1.2.2.5, [4.1.15]–[4.1.17].
pub fn stress_limits(combination: RcServiceCombination) -> RcServiceStressLimits {
    match combination {
        RcServiceCombination::Characteristic => RcServiceStressLimits { concrete: 0.60, steel: Some(0.80) },
        RcServiceCombination::QuasiPermanent => RcServiceStressLimits { concrete: 0.45, steel: None },
    }
}

/// hc,eff, Circolare 2019 §C4.1.2.2.4.5.
pub fn effective_tension_depth(height: f64, effective_depth: f64, neutral_axis: f64) -> f64 {
    (2.5 * (height - effective_depth)).min((height - neutral_axis) / 3.0).min(height / 2.0)
}

/// Circolare 2019 §C4.1.2.2.4.5, under loads that last (kt = 0.4).
pub fn crack_width(tie: &RcCrackedTie) -> RcCrackWidth {
    let k1 = match tie.bond {
        RcBondType::HighBond => 0.8,
        RcBondType::Plain => 1.6,
    };
    let k2 = match tie.distribution {
        RcStrainDistribution::Bending => 0.5,
        RcStrainDistribution::PureTension => 1.0,
    };
    let ratio = tie.effective_ratio;
    let maximum_spacing = 3.4 * tie.cover + k1 * k2 * 0.425 * tie.bar_diameter / ratio;
    let strain_difference = ((tie.steel_stress - 0.4 * tie.concrete_mean_tensile_strength / ratio * (1.0 + tie.modular_ratio * ratio))
        / tie.steel_elastic_modulus)
        .max(0.6 * tie.steel_stress / tie.steel_elastic_modulus);
    RcCrackWidth { maximum_spacing, strain_difference, width: maximum_spacing * strain_difference }
}

/// Tab. 4.1.IV.
fn crack_limit(demand: &RcCrackDemand) -> Answer<RcCrackLimit> {
    use RcCrackCombination::{Frequent, QuasiPermanent};
    use RcReinforcementSensitivity::{LessSensitive, Sensitive};
    let width = |millimetres| RcCrackLimit::Width(millimetres * 0.001);
    Ok(match (demand.environment.as_str(), demand.sensitivity, demand.combination) {
        (ORDINARY, Sensitive, Frequent) => width(0.3),
        (ORDINARY, Sensitive, QuasiPermanent) | (AGGRESSIVE, LessSensitive, QuasiPermanent) | (VERY_AGGRESSIVE, LessSensitive, Frequent | QuasiPermanent) => {
            width(0.2)
        }
        (ORDINARY, LessSensitive, Frequent) => width(0.4),
        (ORDINARY, LessSensitive, QuasiPermanent) | (AGGRESSIVE, LessSensitive, Frequent) => width(0.3),
        (AGGRESSIVE, Sensitive, Frequent) => width(0.2),
        (AGGRESSIVE | VERY_AGGRESSIVE, Sensitive, QuasiPermanent) => RcCrackLimit::Decompression,
        (VERY_AGGRESSIVE, Sensitive, Frequent) => RcCrackLimit::CrackFormation,
        _ => return Err(Refusal::invalid(format!("environment {}", demand.environment))),
    })
}

/// §4.1.2.2.4: w ≤ w1, w2 or w3; σt ≤ 0; or σt ≤ fctm/1.2 [4.1.13].
pub fn crack_verdict(demand: &RcCrackDemand) -> Answer<RcCrackVerdict> {
    let limit = crack_limit(demand)?;
    let (stress, strength) = (demand.concrete_tensile_stress, demand.concrete_mean_tensile_strength);
    let (utilization, satisfied) = match limit {
        RcCrackLimit::Width(maximum) => (demand.width / maximum, demand.width <= maximum),
        RcCrackLimit::Decompression => ((stress / strength).max(0.0), stress <= 0.0),
        RcCrackLimit::CrackFormation => ((stress / (strength / 1.2)).max(0.0), stress <= strength / 1.2),
    };
    Ok(RcCrackVerdict { limit, utilization, satisfied })
}

/// ζ = 1 − c·(Mcr/M)², Circolare 2019 [C4.1.2]–[C4.1.3]; 0 up to the cracking moment.
pub fn cracked_share(coefficient: f64, cracking_moment: f64, moment: f64) -> f64 {
    if moment.abs() <= cracking_moment { 0.0 } else { 1.0 - coefficient * (cracking_moment / moment.abs()).powi(2) }
}

/// Circolare 2019 [C4.1.2], of the curvatures.
pub fn effective_curvature(uncracked: f64, cracked: f64, share: f64) -> f64 {
    (1.0 - share) * uncracked + share * cracked
}

/// Circolare 2019 §C4.1.2.2.2, under the quasi-permanent combination.
pub fn deflection_limit(span: f64) -> f64 {
    span / 250.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_environment_that_is_not_of_the_table_is_refused() {
        let demand = |environment: &str| RcCrackDemand {
            width: 0.15e-3,
            concrete_tensile_stress: 1.0e6,
            concrete_mean_tensile_strength: 2.4e6,
            environment: environment.into(),
            sensitivity: RcReinforcementSensitivity::Sensitive,
            combination: RcCrackCombination::Frequent,
        };
        // Tab. 4.1.IV: w1 = 0.2 mm, w2 = 0.3 mm, and fctm/1.2 = 2.0 MPa.
        let found = environments().iter().map(|choice| crack_verdict(&demand(choice.id.as_str())).expect("listed").utilization).collect::<Vec<_>>();
        for (found, expected) in found.iter().zip([0.5, 0.75, 0.5]) {
            assert!((found - expected).abs() < 1.0e-12, "{found} {expected}");
        }
        assert!(matches!(crack_verdict(&demand("dry")), Err(Refusal::InvalidDatum { .. })));
    }
}
