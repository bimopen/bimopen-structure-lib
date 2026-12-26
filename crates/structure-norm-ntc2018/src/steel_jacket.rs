// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Circolare 7/2019 §C8.7.4.2.2: steel jackets round rectangular members of existing concrete.

use bimopen_structure_norm_api::{Answer, JacketedConcrete, Refusal, SteelJacket, SteelJacketLap};

const CLAUSE: &str = "Circolare 7/2019 §C8.7.4.2.2";
/// The steel stays elastic: half of its strength.
const STRESS_SHARE: f64 = 0.5;

/// Share of the member under the bands.
fn covered(jacket: &SteelJacket) -> Answer<f64> {
    let given = [jacket.sides[0], jacket.sides[1], jacket.thickness, jacket.band_height, jacket.spacing, jacket.yield_strength];
    if !given.into_iter().all(|value| value.is_finite() && value > 0.0) {
        return Err(Refusal::missing("sides, thickness, bands or strength of the steel jacket"));
    }
    let covered = jacket.band_height / jacket.spacing;
    if covered <= 1.0 { Ok(covered) } else { Err(Refusal::out_of_range("height of the bands over their spacing", covered, [0.0, 1.0], CLAUSE)) }
}

/// 0.5·αn·αs·ρs·fy/fc, with αn and αs of [C8.7.4.7].
fn pressure(jacket: &SteelJacket, concrete_strength: f64) -> Answer<f64> {
    let covered = covered(jacket)?;
    if !(concrete_strength.is_finite() && concrete_strength > 0.0) {
        return Err(Refusal::missing("strength of the existing concrete"));
    }
    let [width, height] = jacket.sides;
    let [leg, angle_thickness] = jacket.angle;
    let radius = if leg > 0.0 { leg.min(5.0 * angle_thickness) } else { jacket.corner_radius };
    if !(radius >= 0.0 && 2.0 * radius <= width.min(height)) {
        return Err(Refusal::out_of_range("radius of the corners in the steel jacket", radius, [0.0, width.min(height) / 2.0], CLAUSE));
    }
    let across = 1.0 - ((width - 2.0 * radius).powi(2) + (height - 2.0 * radius).powi(2)) / (3.0 * width * height);
    let gap = jacket.spacing - jacket.band_height;
    let along = [width, height].map(|side| (1.0 - gap / (2.0 * side)).max(0.0)).into_iter().product::<f64>();
    let least = across.min(along);
    if least <= 0.0 {
        return Err(Refusal::out_of_range("efficiency of the confinement of the steel jacket", least, [0.0, 1.0], CLAUSE));
    }
    let ratio = 2.0 * (width + height) * jacket.thickness * covered / (width * height);
    Ok(0.5 * across * along * ratio * jacket.yield_strength / concrete_strength)
}

/// [C8.7.4.6].
pub fn confinement(jacket: &SteelJacket, concrete_strength: f64) -> Answer<f64> {
    Ok(1.0 + 3.7 * pressure(jacket, concrete_strength)?.powf(0.86))
}

/// [C8.7.4.8]; the strain where the stress stops growing by NTC 2018 [4.1.10], and 4 % for the bars as in Circolare §C8.7.2.3.2.
pub fn concrete(jacket: &SteelJacket, concrete_strength: f64, yield_strain: f64) -> Answer<JacketedConcrete> {
    let ratio = confinement(jacket, concrete_strength)?;
    let ultimate_strain = 0.0035 + 0.5 * pressure(jacket, concrete_strength)? / ratio;
    let yield_strain = (yield_strain * ratio.powi(2)).min(ultimate_strain);
    Ok(JacketedConcrete { strength: ratio * concrete_strength, yield_strain, ultimate_strain, rebar_ultimate_strain: 0.04 })
}

/// The jacket goes past the lap by half of it, with two rows of bolts at least within it; at the base of a column one row at the top of
/// the lap and one at a third of it.
pub fn holds_lap(input: &SteelJacketLap) -> Answer<bool> {
    let SteelJacketLap { lap, jacket_length, bolt_rows, column_base } = input;
    if ![*lap, *jacket_length].iter().chain(bolt_rows).all(|value| value.is_finite() && *value >= 0.0) || *lap <= 0.0 {
        return Err(Refusal::invalid("lap under a steel jacket"));
    }
    let long = *jacket_length >= 1.5 * lap * (1.0 - 1.0e-9);
    let bolted = bolt_rows.iter().filter(|row| **row <= lap * (1.0 + 1.0e-9)).count() >= 2;
    // The text gives no tolerance: a twentieth of the lap is ours.
    let near = |place: f64| bolt_rows.iter().any(|row| (row - place).abs() <= 0.05 * lap);
    Ok(long && bolted && (!column_base || near(*lap) && near(lap / 3.0)))
}

/// [C8.7.4.5].
pub fn shear(jacket: &SteelJacket, effective_depth: f64, cot_theta: f64) -> Answer<f64> {
    let covered = covered(jacket)?;
    if ![effective_depth, cot_theta].into_iter().all(|value| value.is_finite() && value > 0.0) {
        return Err(Refusal::invalid("effective depth or struts of the jacketed section"));
    }
    Ok(STRESS_SHARE * 2.0 * jacket.thickness * covered * jacket.yield_strength * 0.9 * effective_depth * cot_theta)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BANDS: SteelJacket = SteelJacket {
        sides: [0.30, 0.30],
        thickness: 0.005,
        band_height: 0.05,
        spacing: 0.20,
        corner_radius: 0.0,
        angle: [0.05, 0.005],
        yield_strength: 250.0e6,
    };

    fn close(found: f64, expected: f64) {
        assert!((found / expected - 1.0).abs() < 1.0e-9, "{found} {expected}");
    }

    /// R = min(50, 25) mm: αn = 1 − 2·0.25²/0.27 = 0.537037; αs = 0.75² = 0.5625; ρs = 4·0.005·0.25/0.30 = 0.0166667.
    #[test]
    fn bands_on_angles_confine_the_column() {
        let pressure: f64 = 0.5 * 0.537_037_037_037 * 0.5625 * 0.016_666_666_666_7 * 250.0 / 20.0;
        close(confinement(&BANDS, 20.0e6).expect("confined"), 1.0 + 3.7 * pressure.powf(0.86));
        let whole = SteelJacket { band_height: 0.20, ..BANDS };
        close(confinement(&whole, 20.0e6).expect("confined"), 1.0 + 3.7 * (0.5_f64 * 0.537_037_037_037 * 0.066_666_666_666_7 * 12.5).powf(0.86));
    }

    /// εcu = 0.0035 + 0.5·p/(1 + 3.7·p^0.86), p = 0.5·0.537037·0.5625·0.0166667·12.5 = 0.0314670 with fc = 20 MPa.
    #[test]
    fn the_jacketed_concrete_shortens_more() {
        let found = concrete(&BANDS, 20.0e6, 0.002).expect("concrete");
        let ratio = 1.0 + 3.7 * 0.031_467_0_f64.powf(0.86);
        assert!((found.strength / (20.0e6 * ratio) - 1.0).abs() < 1.0e-6);
        assert!((found.ultimate_strain / (0.0035 + 0.5 * 0.031_467_0 / ratio) - 1.0).abs() < 1.0e-6);
        assert!((found.yield_strain / (0.002 * ratio * ratio) - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn a_lap_is_held_by_its_length_and_its_bolts() {
        let base = SteelJacketLap { lap: 0.60, jacket_length: 0.90, bolt_rows: vec![0.20, 0.60], column_base: true };
        assert_eq!(holds_lap(&base), Ok(true));
        let elsewhere = SteelJacketLap { bolt_rows: vec![0.30, 0.45], column_base: false, ..base.clone() };
        assert_eq!(holds_lap(&elsewhere), Ok(true));
        for wrong in [
            SteelJacketLap { jacket_length: 0.85, ..base.clone() },
            SteelJacketLap { bolt_rows: vec![0.20], ..base.clone() },
            SteelJacketLap { bolt_rows: vec![0.20, 0.80], column_base: false, ..base.clone() },
            SteelJacketLap { column_base: true, ..elsewhere },
        ] {
            assert_eq!(holds_lap(&wrong), Ok(false), "{wrong:?}");
        }
    }

    /// 0.5·2·0.005·0.25·250·0.9·0.25 = 70.3125 kN.
    #[test]
    fn half_the_strength_of_the_bands_carries_shear() {
        close(shear(&BANDS, 0.25, 1.0).expect("shear"), 70_312.5);
    }

    #[test]
    fn bands_too_far_apart_and_long_sections_are_not_confined() {
        for jacket in [SteelJacket { spacing: 0.70, ..BANDS }, SteelJacket { sides: [0.30, 1.20], ..BANDS }, SteelJacket { spacing: 0.04, ..BANDS }] {
            assert!(matches!(confinement(&jacket, 20.0e6), Err(Refusal::OutOfRange { .. })));
        }
        assert!(matches!(shear(&SteelJacket { thickness: 0.0, ..BANDS }, 0.25, 1.0), Err(Refusal::MissingDatum { .. })));
    }
}
