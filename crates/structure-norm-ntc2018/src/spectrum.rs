// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! NTC 2018 §3.2.3: response spectra of the three components, and the behaviour factors of table 7.3.I.

use crate::site::subsoil;
use bimopen_structure_norm_api::{
    Answer, Choice, ChoiceId, Clause, ComponentInput, LimitStateSpectra, Refusal, SeismicLimitState, SiteHazard, SpectrumKind, SpectrumShape,
};

const GRAVITY: f64 = 9.81;
const CONVENTIONAL_DAMPING: f64 = 0.05;
/// §3.2.3.2: for fundamental periods up to 4 s; beyond, the spectrum asks for analyses of its own.
const LONGEST_PERIOD: f64 = 4.0;

fn checked(hazard: SiteHazard, topographic: f64) -> Answer<()> {
    let data = [("ag", hazard.ag), ("F0", hazard.f0), ("TC*", hazard.tc_star), ("ST", topographic)];
    match data.into_iter().find(|(_, value)| !(value.is_finite() && *value > 0.0)) {
        Some((name, _)) => Err(Refusal::invalid(name)),
        None => Ok(()),
    }
}

/// SS, Tab. 3.2.IV.
pub fn stratigraphic_factor(hazard: SiteHazard, soil: &ChoiceId) -> Answer<f64> {
    checked(hazard, 1.0)?;
    Ok(subsoil(soil)?.amplification(hazard.f0 * hazard.ag / GRAVITY))
}

/// §3.2.3.2.1.
pub fn horizontal_shape(hazard: SiteHazard, soil: &ChoiceId, topographic: f64) -> Answer<SpectrumShape> {
    checked(hazard, topographic)?;
    let soil_factor = stratigraphic_factor(hazard, soil)? * topographic;
    let tc = subsoil(soil)?.period_factor(hazard.tc_star) * hazard.tc_star;
    Ok(SpectrumShape {
        soil_factor,
        tb: tc / 3.0,
        tc,
        td: 4.0 * hazard.ag / GRAVITY + 1.6,
        plateau: hazard.ag * soil_factor * hazard.f0,
        longest_period: LONGEST_PERIOD,
    })
}

/// [3.2.8], [3.2.9] and Tab. 3.2.VI: SS = 1 on the five subsoils.
pub fn vertical_shape(hazard: SiteHazard, soil: &ChoiceId, topographic: f64) -> Answer<SpectrumShape> {
    checked(hazard, topographic)?;
    subsoil(soil)?;
    let amplification = 1.35 * hazard.f0 * (hazard.ag / GRAVITY).sqrt();
    Ok(SpectrumShape {
        soil_factor: topographic,
        tb: 0.05,
        tc: 0.15,
        td: 1.0,
        plateau: hazard.ag * topographic * amplification,
        longest_period: LONGEST_PERIOD,
    })
}

/// [3.2.2], and §3.2.3.5 for the design spectrum.
pub fn acceleration(shape: &SpectrumShape, hazard: SiteHazard, kind: SpectrumKind, period: f64) -> Answer<f64> {
    if !(period.is_finite() && period >= 0.0) {
        return Err(Refusal::invalid("period of the spectrum"));
    }
    // η of the elastic spectrum, 1/q of the design one.
    let (eta, floor) = match kind {
        SpectrumKind::Elastic { damping_ratio } if damping_ratio.is_finite() && damping_ratio >= 0.0 => {
            ((10.0 / (5.0 + damping_ratio * 100.0)).sqrt().max(0.55), 0.0)
        }
        SpectrumKind::Elastic { .. } => return Err(Refusal::invalid("damping ratio")),
        SpectrumKind::Design { q } if q.is_finite() && q > 0.0 => (1.0 / q, 0.2 * hazard.ag),
        SpectrumKind::Design { .. } => return Err(Refusal::invalid("behaviour factor")),
    };
    let top = shape.plateau * eta;
    let value = if period < shape.tb {
        let rise = period / shape.tb;
        top * (rise + (1.0 - rise) / (eta * hazard.f0))
    } else if period <= shape.tc {
        top
    } else if period <= shape.td {
        top * shape.tc / period
    } else {
        top * shape.tc * shape.td / period.powi(2)
    };
    Ok(value.max(floor))
}

/// §7.2.2.
const DISSIPATIVE: &str = "dissipative";
const NON_DISSIPATIVE: &str = "non-dissipative";

pub fn structural_behaviours() -> Vec<Choice> {
    vec![Choice::new(DISSIPATIVE, "Comportamento strutturale dissipativo"), Choice::new(NON_DISSIPATIVE, "Comportamento strutturale non dissipativo")]
}

pub fn dissipates(structural: &ChoiceId) -> Answer<bool> {
    match structural.as_str() {
        DISSIPATIVE => Ok(true),
        NON_DISSIPATIVE => Ok(false),
        _ => Err(Refusal::invalid(format!("structural behaviour {structural}"))),
    }
}

/// Tab. 7.3.I. The upper limit of q at the SLV depends on the structure (§7.3.1); no linear analysis reads the SLC.
pub fn limit_state_spectra(limit_state: SeismicLimitState, structural: Option<&ChoiceId>, behaviour: [f64; 2]) -> Answer<LimitStateSpectra> {
    let dissipates = structural.map(dissipates).transpose()?;
    let name = || format!("q ({})", limit_state.code());
    for q in behaviour {
        if !q.is_finite() {
            return Err(Refusal::invalid(name()));
        }
        let highest = match limit_state {
            SeismicLimitState::Operational | SeismicLimitState::Collapse => 1.0,
            SeismicLimitState::Damage => 1.5,
            // [7.3.2]: 1 ≤ qND ≤ 1.5.
            SeismicLimitState::LifeSafety if dissipates == Some(false) => 1.5,
            SeismicLimitState::LifeSafety => {
                let (least, clause) = if dissipates == Some(true) { (1.5, "NTC 2018 Tab. 7.3.I") } else { (1.0, "NTC 2018 §7.3.1") };
                if q < least {
                    return Err(Refusal::NotAdmitted { clause: Clause::new(clause), why: format!("{} = {q}, below {least}", name()) });
                }
                continue;
            }
        };
        if !(1.0..=highest).contains(&q) {
            return Err(Refusal::out_of_range(name(), q, [1.0, highest], "NTC 2018 Tab. 7.3.I"));
        }
    }
    // §7.3.1: q = 1.5 for the vertical component at the SLV; at the SLD never more than the horizontal one.
    let vertical = if limit_state == SeismicLimitState::LifeSafety { 1.5 } else { behaviour[0].min(behaviour[1]) };
    let behaviour = [behaviour[0], behaviour[1], vertical];
    let kinds = behaviour.map(|q| match limit_state {
        // §3.2.3.4: the elastic spectrum.
        SeismicLimitState::Operational | SeismicLimitState::Collapse => SpectrumKind::Elastic { damping_ratio: CONVENTIONAL_DAMPING },
        SeismicLimitState::Damage | SeismicLimitState::LifeSafety => SpectrumKind::Design { q },
    });
    Ok(LimitStateSpectra { kinds, behaviour, damping_ratio: CONVENTIONAL_DAMPING })
}

/// Sa of [7.2.1], for which §7.2.3 refers to documents of proven validity: EN 1998-1 (4.25), never below the acceleration of the ground.
pub fn component_acceleration(input: &ComponentInput) -> Answer<f64> {
    let positive = [
        ("ground acceleration", input.ground_acceleration_ratio),
        ("period of the component", input.element_period),
        ("period of the building", input.building_period),
        ("height of the building", input.building_height),
    ];
    if let Some((name, _)) = positive.into_iter().find(|(_, value)| !(value.is_finite() && *value > 0.0)) {
        return Err(Refusal::invalid(name));
    }
    if !(0.0..=input.building_height).contains(&input.centre_height) {
        return Err(Refusal::invalid("height of the component"));
    }
    let period_term = 1.0 - input.element_period / input.building_period;
    let amplification = 3.0 * (1.0 + input.centre_height / input.building_height) / (1.0 + period_term * period_term) - 0.5;
    Ok((input.ground_acceleration_ratio * amplification).max(input.ground_acceleration_ratio))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HAZARD: SiteHazard = SiteHazard { ag: 0.25 * GRAVITY, f0: 2.5, tc_star: 0.3 };
    const ELASTIC: SpectrumKind = SpectrumKind::Elastic { damping_ratio: 0.05 };

    fn soil_c() -> SpectrumShape {
        horizontal_shape(HAZARD, &"C".into(), 1.0).expect("shape")
    }

    #[test]
    fn the_shape_on_soil_c_matches_the_hand_calculation() {
        let shape = soil_c();
        // Ss = 1.70 − 0.60·2.5·0.25 = 1.325; Cc = 1.05·0.3^−0.33 = 1.5622.
        assert!((shape.soil_factor - 1.325).abs() < 1.0e-12);
        assert!((shape.tc - 0.46866).abs() < 1.0e-4, "{}", shape.tc);
        assert!((shape.tb - shape.tc / 3.0).abs() < 1.0e-12);
        assert!((shape.td - 2.6).abs() < 1.0e-12);
        assert!((shape.plateau - 0.25 * GRAVITY * 1.325 * 2.5).abs() < 1.0e-9);
    }

    #[test]
    fn the_branches_join_and_follow_their_laws() {
        let shape = soil_c();
        let at = |period| acceleration(&shape, HAZARD, ELASTIC, period).expect("ordinate");
        assert!((at(0.0) - HAZARD.ag * 1.325).abs() < 1.0e-9, "ag·S at zero period");
        assert!((at(shape.tb) - shape.plateau).abs() < 1.0e-9);
        assert!((at(0.3) - shape.plateau).abs() < 1.0e-9);
        assert!((at(1.0) - shape.plateau * shape.tc).abs() < 1.0e-9);
        assert!((at(shape.td) - shape.plateau * shape.tc / shape.td).abs() < 1.0e-9);
        assert!((at(3.0) - shape.plateau * shape.tc * shape.td / 9.0).abs() < 1.0e-9);
        // 10 % damping lowers the plateau by η = √(10/15).
        let damped = acceleration(&shape, HAZARD, SpectrumKind::Elastic { damping_ratio: 0.10 }, 0.3).expect("ordinate");
        assert!((damped - shape.plateau * (10.0f64 / 15.0).sqrt()).abs() < 1.0e-9);
        assert_eq!(acceleration(&shape, HAZARD, ELASTIC, -1.0), Err(Refusal::invalid("period of the spectrum")));
        assert_eq!(acceleration(&shape, HAZARD, SpectrumKind::Design { q: 0.0 }, 1.0), Err(Refusal::invalid("behaviour factor")));
    }

    #[test]
    fn the_design_spectrum_divides_by_q_and_keeps_its_floor() {
        let shape = soil_c();
        let at = |period| acceleration(&shape, HAZARD, SpectrumKind::Design { q: 3.0 }, period).expect("ordinate");
        assert!((at(0.3) - shape.plateau / 3.0).abs() < 1.0e-9);
        assert!((at(4.0) - 0.2 * HAZARD.ag).abs() < 1.0e-9);
        assert!((at(0.0) - HAZARD.ag * 1.325).abs() < 1.0e-9);
    }

    #[test]
    fn soils_follow_the_table() {
        let rock = horizontal_shape(HAZARD, &"A".into(), 1.0).expect("shape");
        assert_eq!((rock.soil_factor, rock.tc), (1.0, 0.3));
        let weak = SiteHazard { ag: 0.05 * GRAVITY, ..HAZARD };
        assert_eq!(stratigraphic_factor(weak, &"B".into()), Ok(1.20));
        assert_eq!(stratigraphic_factor(weak, &"D".into()), Ok(1.80));
        assert_eq!(horizontal_shape(HAZARD, &"A".into(), 1.4).expect("shape").soil_factor, 1.4);
        // The subsoils that need a study of their own are refused.
        for refused in [horizontal_shape(HAZARD, &"S1".into(), 1.0), vertical_shape(HAZARD, &"S1".into(), 1.0)] {
            assert_eq!(refused, Err(Refusal::invalid("soil category S1")));
        }
        assert_eq!(horizontal_shape(SiteHazard { ag: 0.0, ..HAZARD }, &"A".into(), 1.0), Err(Refusal::invalid("ag")));
    }

    #[test]
    fn behaviour_factors_follow_the_table() {
        let limits = |limit_state, q| limit_state_spectra(limit_state, None, q);
        assert_eq!(limits(SeismicLimitState::Damage, [1.6, 1.0]), Err(Refusal::out_of_range("q (SLD)", 1.6, [1.0, 1.5], "NTC 2018 Tab. 7.3.I")));
        assert!(matches!(limits(SeismicLimitState::Operational, [1.0, 1.5]), Err(Refusal::OutOfRange { .. })));
        assert!(matches!(limits(SeismicLimitState::LifeSafety, [0.9, 3.0]), Err(Refusal::NotAdmitted { .. })));
        assert!(matches!(limits(SeismicLimitState::LifeSafety, [f64::NAN, 3.0]), Err(Refusal::InvalidDatum { .. })));
        assert_eq!(limits(SeismicLimitState::LifeSafety, [3.0, 2.0]).expect("SLV").behaviour, [3.0, 2.0, 1.5]);
        assert_eq!(limits(SeismicLimitState::Damage, [1.5, 1.2]).expect("SLD").behaviour, [1.5, 1.2, 1.2]);
        assert_eq!(limits(SeismicLimitState::Collapse, [1.0; 2]).expect("SLC").kinds, [ELASTIC; 3]);
    }

    #[test]
    fn the_structural_behaviour_bounds_q_at_the_limit_state_of_life_safety() {
        let ids = structural_behaviours().into_iter().map(|choice| choice.id).collect::<Vec<_>>();
        assert_eq!(ids.iter().map(dissipates).collect::<Vec<_>>(), [Ok(true), Ok(false)]);
        let admitted = |structural: &ChoiceId, limit_state, q| limit_state_spectra(limit_state, Some(structural), [q, q]);
        // Table 7.3.I at the SLV: q ≥ 1.5, or q ≤ 1.5.
        assert!(matches!(admitted(&ids[0], SeismicLimitState::LifeSafety, 1.4), Err(Refusal::NotAdmitted { .. })));
        assert!(admitted(&ids[0], SeismicLimitState::LifeSafety, 1.5).is_ok() && admitted(&ids[0], SeismicLimitState::LifeSafety, 5.85).is_ok());
        assert_eq!(admitted(&ids[1], SeismicLimitState::LifeSafety, 1.6), Err(Refusal::out_of_range("q (SLV)", 1.6, [1.0, 1.5], "NTC 2018 Tab. 7.3.I")));
        assert!(admitted(&ids[1], SeismicLimitState::LifeSafety, 1.5).is_ok() && admitted(&ids[1], SeismicLimitState::LifeSafety, 1.0).is_ok());
        // The other limit states make no difference.
        for structural in &ids {
            assert!(admitted(structural, SeismicLimitState::Damage, 1.0).is_ok() && admitted(structural, SeismicLimitState::Damage, 1.6).is_err());
        }
        assert_eq!(admitted(&"brittle".into(), SeismicLimitState::Damage, 1.0), Err(Refusal::invalid("structural behaviour brittle")));
    }

    #[test]
    fn a_component_is_shaken_by_the_height_and_by_the_ratio_of_the_periods() {
        let input = ComponentInput { ground_acceleration_ratio: 0.2, element_period: 0.5, building_period: 0.5, centre_height: 6.0, building_height: 12.0 };
        // In resonance 0.2·(3·1.5 − 0.5) = 0.8; a very slow one at the base stays at the ground: 3/(1 + 9²) − 0.5 < 1.
        assert!((component_acceleration(&input).expect("Sa") - 0.8).abs() < 1.0e-12);
        assert_eq!(component_acceleration(&ComponentInput { element_period: 5.0, centre_height: 0.0, ..input }), Ok(0.2));
        assert_eq!(component_acceleration(&ComponentInput { centre_height: 13.0, ..input }), Err(Refusal::invalid("height of the component")));
    }
}
