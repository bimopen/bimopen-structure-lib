// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! NTC 2018 §4.4 and §11.7: timber members.

use bimopen_structure_norm_api::{
    Answer, Choice, ChoiceId, Refusal, TimberColumnType, TimberInteraction, TimberReduction, TimberSectionShape, TimberStressRatios,
};

/// Rows of tab. 4.4.IV and 4.4.V for solid timber, glued laminated timber and LVL: kmod by load duration, then kdef.
const SERVICE_CLASSES: [(&str, &str, [f64; 5], f64); 3] = [
    ("Class1", "Classe di servizio 1", [0.60, 0.70, 0.80, 0.90, 1.10], 0.6),
    ("Class2", "Classe di servizio 2", [0.60, 0.70, 0.80, 0.90, 1.10], 0.8),
    ("Class3", "Classe di servizio 3", [0.50, 0.55, 0.65, 0.70, 0.90], 2.0),
];

/// Tab. 4.4.I, in the order of the columns of tab. 4.4.IV.
const LOAD_DURATIONS: [(&str, &str); 5] =
    [("Permanent", "Permanente"), ("Long", "Lunga durata"), ("Medium", "Media durata"), ("Short", "Breve durata"), ("Instantaneous", "Istantaneo")];

pub fn service_classes() -> Vec<Choice> {
    SERVICE_CLASSES.iter().map(|(id, name, _, _)| Choice::new(id, name)).collect()
}

pub fn load_durations() -> Vec<Choice> {
    LOAD_DURATIONS.iter().map(|(id, name)| Choice::new(id, name)).collect()
}

fn service_class(service: &ChoiceId) -> Answer<&'static (&'static str, &'static str, [f64; 5], f64)> {
    SERVICE_CLASSES.iter().find(|row| row.0 == service.as_str()).ok_or_else(|| Refusal::invalid(format!("service class {service}")))
}

pub fn strength_factor(service: &ChoiceId, duration: &ChoiceId) -> Answer<f64> {
    let column = LOAD_DURATIONS.iter().position(|(id, _)| *id == duration.as_str()).ok_or_else(|| Refusal::invalid(format!("load duration {duration}")))?;
    Ok(service_class(service)?.2[column])
}

pub fn creep_factor(service: &ChoiceId) -> Answer<f64> {
    Ok(service_class(service)?.3)
}

/// §11.7.1.1 [11.7.1]-[11.7.2]: an increase below 150 mm of solid timber and 600 mm of glued laminated, 1 above.
pub fn size_factor(depth: f64, kind: TimberColumnType) -> Answer<f64> {
    if !depth.is_finite() || depth <= 0.0 {
        return Err(Refusal::invalid("depth of the timber section"));
    }
    let depth_mm = depth * 1_000.0;
    Ok(match kind {
        TimberColumnType::Solid => (150.0 / depth_mm).powf(0.2).clamp(1.0, 1.3),
        TimberColumnType::Glulam => (600.0 / depth_mm).powf(0.1).clamp(1.0, 1.1),
    })
}

/// km of §4.4.8.1.6.
fn bending_factor(shape: TimberSectionShape) -> f64 {
    match shape {
        TimberSectionShape::Rectangular => 0.7,
        TimberSectionShape::Circular | TimberSectionShape::Other => 1.0,
    }
}

/// [4.4.6] in tension; [4.4.7] in compression, with the square of the axial ratio.
pub fn interaction(ratios: TimberStressRatios, shape: TimberSectionShape) -> TimberInteraction {
    let axial_term = if ratios.axial >= 0.0 { ratios.axial } else { ratios.axial.powi(2) };
    let bending_factor = bending_factor(shape);
    let [y, z] = ratios.bending;
    TimberInteraction { bending_factor, axial_term, expressions: [axial_term + y + bending_factor * z, axial_term + bending_factor * y + z] }
}

/// ksh of §4.4.8.1.10.
pub fn torsion_factor(shape: TimberSectionShape, width: f64, depth: f64) -> f64 {
    match shape {
        TimberSectionShape::Circular => 1.2,
        TimberSectionShape::Rectangular => (1.0 + 0.15 * depth / width).min(2.0),
        TimberSectionShape::Other => 1.0,
    }
}

/// Circolare 2019 §C4.4.8.1.9: 2.0/fv,k of solid timber and 2.5/fv,k of glued laminated, fv,k in MPa, at most 1.
pub fn crack_factor(shear_strength: f64, kind: TimberColumnType) -> f64 {
    let strength_mpa = shear_strength / 1.0e6;
    match kind {
        TimberColumnType::Solid => 2.0 / strength_mpa,
        TimberColumnType::Glulam => 2.5 / strength_mpa,
    }
    .min(1.0)
}

/// [4.4.10].
pub fn shear_torsion(shear: f64, torsion: f64) -> f64 {
    torsion + shear.powi(2)
}

/// §4.4.8.2.2 [4.4.14]-[4.4.16].
pub fn column_reduction(relative_slenderness: f64, kind: TimberColumnType) -> TimberReduction {
    let beta = match kind {
        TimberColumnType::Solid => 0.2,
        TimberColumnType::Glulam => 0.1,
    };
    let factor = if relative_slenderness <= 0.3 {
        1.0
    } else {
        let k = 0.5 * (1.0 + beta * (relative_slenderness - 0.3) + relative_slenderness.powi(2));
        1.0 / (k + (k.powi(2) - relative_slenderness.powi(2)).sqrt())
    };
    TimberReduction { factor, required: relative_slenderness > 0.3 }
}

/// §4.4.8.2.1 asks for the classical theory of stability: this is its form for a rectangle of softwood, EN 1995-1-1 (6.32).
pub fn beam_critical_stress(width: f64, depth: f64, elastic_modulus: f64, effective_length: f64) -> f64 {
    0.78 * width.powi(2) * elastic_modulus / (depth * effective_length)
}

/// [4.4.12].
pub fn beam_reduction(relative_slenderness: f64) -> TimberReduction {
    let factor = if relative_slenderness <= 0.75 {
        1.0
    } else if relative_slenderness <= 1.4 {
        1.56 - 0.75 * relative_slenderness
    } else {
        1.0 / relative_slenderness.powi(2)
    };
    TimberReduction { factor, required: relative_slenderness > 0.75 }
}

/// §4.4.8.2 gives column buckling [4.4.13] and beam buckling [4.4.11] one at a time and leaves their combination to other codes.
/// A choice of this module: the two ratios added in the pair of expressions of [4.4.7], the axial one not squared. With a single
/// action it is [4.4.13], [4.4.11] or [4.4.5], and in between a straight line.
pub fn buckling_interaction(axial: f64, bending: [f64; 2], shape: TimberSectionShape) -> f64 {
    let km = bending_factor(shape);
    axial + (bending[0] + km * bending[1]).max(km * bending[0] + bending[1])
}

/// §4.4.7: L/300 instantaneous and L/200 final. The law has no limit for the net deflection: L/250 is a choice of the module.
pub const DEFLECTION_LIMITS: [f64; 3] = [300.0, 200.0, 250.0];

/// Circolare 2019 [C4.4.3]: u1,inst·(1 + kdef) + u21,inst·(1 + ψ21·kdef).
pub fn final_deflection(permanent: f64, variable: f64, psi2: f64, creep_factor: f64) -> f64 {
    permanent * (1.0 + creep_factor) + variable * (1.0 + psi2 * creep_factor)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// fv,k = 4 MPa: 0.5 and 0.625; 1.5 MPa would give more than 1. Ratios 0.2, 0.3, 0.1: 0.2 + max(0.3 + 0.07; 0.21 + 0.1) = 0.57.
    #[test]
    fn cracks_and_combined_buckling_match_the_hand_calculation() {
        assert_eq!([TimberColumnType::Solid, TimberColumnType::Glulam].map(|kind| crack_factor(4.0e6, kind)), [0.5, 0.625]);
        assert_eq!(crack_factor(1.5e6, TimberColumnType::Solid), 1.0);
        assert!((buckling_interaction(0.2, [0.3, 0.1], TimberSectionShape::Rectangular) - 0.57).abs() < 1.0e-12);
    }

    #[test]
    fn classes_and_durations_are_read_by_their_ids() {
        let table = service_classes()
            .iter()
            .map(|service| load_durations().iter().map(|duration| strength_factor(&service.id, &duration.id).expect("listed")).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        assert_eq!(table, [[0.6, 0.7, 0.8, 0.9, 1.1], [0.6, 0.7, 0.8, 0.9, 1.1], [0.5, 0.55, 0.65, 0.7, 0.9]]);
        assert_eq!(service_classes().iter().map(|service| creep_factor(&service.id)).collect::<Vec<_>>(), [Ok(0.6), Ok(0.8), Ok(2.0)]);
        assert_eq!(creep_factor(&"Class4".into()), Err(Refusal::invalid("service class Class4")));
        assert_eq!(strength_factor(&"Class1".into(), &"Weekly".into()), Err(Refusal::invalid("load duration Weekly")));
    }

    /// λrel = 1, solid: k = 0.5·(1 + 0.2·0.7 + 1) = 1.07; kcrit,c = 1/(1.07 + √(1.1449 − 1)) = 1/1.450657 = 0.689343.
    /// λrel = 1 of a beam: 1.56 − 0.75 = 0.81; λrel = 2: 1/4.
    #[test]
    fn buckling_reductions_match_the_hand_calculation() {
        assert!((column_reduction(1.0, TimberColumnType::Solid).factor - 0.689343).abs() < 1.0e-6);
        assert_eq!(column_reduction(0.3, TimberColumnType::Solid), TimberReduction { factor: 1.0, required: false });
        assert!((beam_reduction(1.0).factor - 0.81).abs() < 1.0e-12);
        assert_eq!(beam_reduction(2.0), TimberReduction { factor: 0.25, required: true });
        assert_eq!(beam_reduction(0.75), TimberReduction { factor: 1.0, required: false });
    }

    /// −0.5 enters as 0.25: 0.25 + 0.4 + 0.7·0.2 = 0.79 and 0.25 + 0.7·0.4 + 0.2 = 0.73.
    #[test]
    fn compression_is_squared_and_tension_is_not() {
        let ratios = TimberStressRatios { axial: -0.5, bending: [0.4, 0.2] };
        let compressed = interaction(ratios, TimberSectionShape::Rectangular);
        assert!((compressed.expressions[0] - 0.79).abs() < 1.0e-12 && (compressed.expressions[1] - 0.73).abs() < 1.0e-12);
        let stretched = interaction(TimberStressRatios { axial: 0.5, ..ratios }, TimberSectionShape::Circular);
        assert!(stretched.expressions.iter().all(|value| (value - 1.1).abs() < 1.0e-12));
    }
}
