// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! NTC 2018 §6.4, §6.5 and §7.11: foundations.

use bimopen_structure_norm_api::{
    Answer, Choice, ChoiceId, FoundationBearingFactors, FoundationResistanceFactors, GeotechnicalFactors, InclinedFootingLoad, PileCorrelationFactors,
    PileFactorSet, PileResistanceFactors, Refusal, SoilFactorSet,
};

/// γR 2.3 on the bearing resistance (§6.4.2.1, tab. 6.4.I), 1.1 on the base (tab. 6.4.I and 7.11.II) and 1.3 on the lateral surfaces (tab. 7.11.II), half of the passive resistance
/// (§6.5.3.1.1 and §7.11.5.3.1); overturning as an equilibrium limit state (§2.6.1).
pub const RESISTANCE_FACTORS: FoundationResistanceFactors =
    FoundationResistanceFactors { bearing: 2.3, sliding: 1.1, lateral_surfaces: 1.3, passive_share: 0.5, overturning: 1.0 };

/// The three factors of set R3 for bored piles, and those of the sets without a reduction.
const BORED: PileResistanceFactors = PileResistanceFactors { base: 1.35, shaft_in_compression: 1.15, shaft_in_tension: 1.25 };
const PLAIN_PILE: PileFactorSet =
    PileFactorSet { calculated: PileResistanceFactors { base: 1.0, shaft_in_compression: 1.0, shaft_in_tension: 1.0 }, total_in_compression: 1.0 };

/// M1 and M2 of tab. 6.2.II with γQ of A2 (tab. 6.2.I) beside M2, and R3 of tab. 6.4.II for bored piles, 1.30 on the total resistance.
pub const GEOTECHNICAL_FACTORS: GeotechnicalFactors = GeotechnicalFactors {
    soil: [SoilFactorSet { friction: 1.0, cohesion: 1.0, variable_actions: 1.0 }, SoilFactorSet { friction: 1.25, cohesion: 1.25, variable_actions: 1.3 }],
    piles: [PLAIN_PILE, PLAIN_PILE, PileFactorSet { calculated: BORED, total_in_compression: 1.30 }, PLAIN_PILE],
};

/// γT of tab. 6.4.VI (R3, §6.4.3.1.2); a calculated resistance also takes ξ of tab. 6.4.IV.
pub const PILE_LATERAL_FACTOR: f64 = 1.3;

/// Tab. 6.4.II (R3): γb by the way of making the pile; γs and γst are the same for all.
const PILES: [(&str, &str, f64); 3] =
    [("Driven", "Pali infissi", 1.15), ("Bored", "Pali trivellati", BORED.base), ("ContinuousFlightAuger", "Pali ad elica continua", 1.3)];

pub fn pile_installations() -> Vec<Choice> {
    PILES.iter().map(|(id, name, _)| Choice::new(id, name)).collect()
}

pub fn pile_resistance_factors(installation: &ChoiceId) -> Answer<PileResistanceFactors> {
    let row = PILES.iter().find(|(id, _, _)| *id == installation.as_str());
    let base = row.ok_or_else(|| Refusal::invalid(format!("pile installation {installation}")))?.2;
    Ok(PileResistanceFactors { base, ..BORED })
}

/// ξ3 and ξ4 of tab. 6.4.IV; none investigated is read as one, and a number between two of the table takes the lower one.
pub fn pile_correlation_factors(verticals: u32) -> PileCorrelationFactors {
    let (mean, least) = match verticals {
        0 | 1 => (1.70, 1.70),
        2 => (1.65, 1.55),
        3 => (1.60, 1.48),
        4 => (1.55, 1.42),
        5 | 6 => (1.50, 1.34),
        7..=9 => (1.45, 1.28),
        _ => (1.40, 1.21),
    };
    PileCorrelationFactors { mean, least }
}

/// The law gives no factors: those of EN 1997-1 annex D.
pub fn bearing_factors(friction_angle: f64) -> FoundationBearingFactors {
    let (sin, cos) = friction_angle.sin_cos();
    let tan = sin / cos;
    let nq = (std::f64::consts::PI * tan).exp() * (std::f64::consts::FRAC_PI_4 + friction_angle / 2.0).tan().powi(2);
    let nc = if friction_angle == 0.0 { std::f64::consts::PI + 2.0 } else { (nq - 1.0) / tan };
    // D.4 (drained): Ngamma = 2 (Nq - 1) tan(phi). The Vesic form 2 (Nq + 1) tan(phi)
    // is about 11% higher at phi = 30°; the Eurocode form is adopted as the documented reference.
    let n_gamma = 2.0 * (nq - 1.0) * tan;
    FoundationBearingFactors { nq, nc, n_gamma }
}

/// [i_c, i_q, i_gamma] of EN 1997-1 annex D (D.3 undrained for phi = 0, D.4 drained otherwise), with
/// m = m_B sin² + m_L cos².
pub fn inclination_factors(load: &InclinedFootingLoad) -> [f64; 3] {
    let InclinedFootingLoad {
        vertical,
        horizontal: [horizontal_width, horizontal_length],
        sides: [effective_width, effective_length],
        cohesion,
        friction_angle,
        cohesion_factor,
    } = *load;
    let horizontal = horizontal_width.hypot(horizontal_length);
    let area = effective_width * effective_length;
    if friction_angle == 0.0 {
        // D.3: i_c = 0.5 (1 + sqrt(1 - H / (A' c_u))), H <= A' c_u.
        let ratio = if cohesion > 0.0 { horizontal / (area * cohesion) } else { f64::INFINITY };
        let ic = if ratio >= 1.0 { 0.0 } else { 0.5 * (1.0 + (1.0 - ratio).sqrt()) };
        return [ic, 1.0, 1.0];
    }
    let ratio_width = effective_width / effective_length;
    let m_width = (2.0 + ratio_width) / (1.0 + ratio_width);
    let m_length = (2.0 + 1.0 / ratio_width) / (1.0 + 1.0 / ratio_width);
    let m = m_width * (horizontal_width / horizontal).powi(2) + m_length * (horizontal_length / horizontal).powi(2);
    let tan = friction_angle.tan();
    let base = (1.0 - horizontal / (vertical + area * cohesion / tan)).max(0.0);
    let iq = base.powf(m);
    let i_gamma = base.powf(m + 1.0);
    let ic = (iq - (1.0 - iq) / (cohesion_factor * tan)).max(0.0);
    [ic, iq, i_gamma]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pile_out_of_the_table_is_refused_by_name() {
        assert!(pile_installations().iter().all(|pile| pile_resistance_factors(&pile.id).is_ok()));
        assert_eq!(pile_resistance_factors(&"Vibrated".into()), Err(Refusal::invalid("pile installation Vibrated")));
    }

    /// φ = 30°: Nq = e^(π·0.57735)·tan²60° = 6.13370·3 = 18.4011; Nc = 17.4011/0.57735 = 30.1396; Nγ = 2·17.4011·0.57735 = 20.0931.
    #[test]
    fn bearing_factors_match_the_hand_calculation() {
        let factors = bearing_factors(30.0_f64.to_radians());
        assert!((factors.nq - 18.4011).abs() < 1.0e-3 && (factors.nc - 30.1396).abs() < 1.0e-3 && (factors.n_gamma - 20.0931).abs() < 1.0e-3);
    }

    /// Undrained, H = 60 kN on 2 m² with cu = 40 kPa: ic = 0.5·(1 + √(1 − 0.75)) = 0.75.
    #[test]
    fn undrained_inclination_matches_the_hand_calculation() {
        let load = InclinedFootingLoad {
            vertical: 200.0e3,
            horizontal: [60.0e3, 0.0],
            sides: [1.0, 2.0],
            cohesion: 40.0e3,
            friction_angle: 0.0,
            cohesion_factor: 5.14,
        };
        assert_eq!(inclination_factors(&load), [0.75, 1.0, 1.0]);
    }
}
