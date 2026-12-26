// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! NTC 2018 wind pressure rules in SI units.

use bimopen_structure_norm_api::{
    Answer, Refusal, WindCanopy, WindCanopyPitches, WindCanopyZone, WindDirection, WindDome, WindInput, WindPitch, WindPitchRow, WindPitchZone, WindRise,
    WindRoofPressure, WindRound, WindSide, WindTerrain, WindVault, WindVaultZone, WindVelocityTable, WindZoneData, given_wind_coefficient, wind_exposure,
    wind_friction, wind_net_pressure,
};

/// NTC 2018 Tab. 3.3.I.
pub const WIND_VELOCITY: WindVelocityTable = WindVelocityTable {
    zones: &[
        WindZoneData { id: "Zone1", name: "Zona 1", velocity: 25.0, reference_altitude: 1000.0, rise: WindRise::Ratio(0.40) },
        WindZoneData { id: "Zone2", name: "Zona 2", velocity: 25.0, reference_altitude: 750.0, rise: WindRise::Ratio(0.45) },
        WindZoneData { id: "Zone3", name: "Zona 3", velocity: 27.0, reference_altitude: 500.0, rise: WindRise::Ratio(0.37) },
        WindZoneData { id: "Zone4", name: "Zona 4", velocity: 28.0, reference_altitude: 500.0, rise: WindRise::Ratio(0.36) },
        WindZoneData { id: "Zone5", name: "Zona 5", velocity: 28.0, reference_altitude: 750.0, rise: WindRise::Ratio(0.40) },
        WindZoneData { id: "Zone6", name: "Zona 6", velocity: 28.0, reference_altitude: 500.0, rise: WindRise::Ratio(0.36) },
        WindZoneData { id: "Zone7", name: "Zona 7", velocity: 28.0, reference_altitude: 1000.0, rise: WindRise::Ratio(0.54) },
        WindZoneData { id: "Zone8", name: "Zona 8", velocity: 30.0, reference_altitude: 1500.0, rise: WindRise::Ratio(0.50) },
        WindZoneData { id: "Zone9", name: "Zona 9", velocity: 31.0, reference_altitude: 500.0, rise: WindRise::Ratio(0.32) },
    ],
    highest_altitude: 1500.0,
    clause: "NTC 2018 §3.3.1",
};

/// NTC 2018 Tab. 3.3.II.
pub const WIND_TERRAINS: [WindTerrain; 5] = [
    WindTerrain { id: "I", name: "Categoria di esposizione I", factor: 0.17, roughness: 0.01, least_height: 2.0 },
    WindTerrain { id: "II", name: "Categoria di esposizione II", factor: 0.19, roughness: 0.05, least_height: 4.0 },
    WindTerrain { id: "III", name: "Categoria di esposizione III", factor: 0.20, roughness: 0.10, least_height: 5.0 },
    WindTerrain { id: "IV", name: "Categoria di esposizione IV", factor: 0.22, roughness: 0.30, least_height: 8.0 },
    WindTerrain { id: "V", name: "Categoria di esposizione V", factor: 0.23, roughness: 0.70, least_height: 12.0 },
];

pub fn wind_return_coefficient(return_period: f64) -> Answer<f64> {
    if !return_period.is_finite() || return_period <= 1.0 {
        return Err(Refusal::invalid("wind return period"));
    }
    let probability = 1.0 - 1.0 / return_period;
    let coefficient = 0.75 * (1.0 - 0.2 * (-probability.ln()).ln()).sqrt();
    if !coefficient.is_finite() || coefficient <= 0.0 { Err(Refusal::invalid("wind return coefficient")) } else { Ok(coefficient) }
}

pub fn wind_reference_velocity(input: &WindInput) -> Answer<f64> {
    Ok(WIND_VELOCITY.velocity(&input.zone, input.altitude)? * wind_return_coefficient(input.return_period)?)
}

/// NTC 2018 [3.3.7].
pub fn wind_exposure_coefficient(input: &WindInput) -> Answer<f64> {
    wind_exposure(input, &WIND_TERRAINS)
}

pub fn wind_kinetic_pressure(input: &WindInput) -> Answer<f64> {
    Ok(0.625 * wind_reference_velocity(input)?.powi(2))
}

/// Global external coefficient of a rectangular building, positive towards the inside: Circolare 2019
/// Tab. C3.3.I for the walls, Tab. C3.3.III for a flat roof, Tab. C3.3.V, VI, IX, X and XIII for the pitches.
pub fn wind_pressure_coefficient(input: &WindInput, side: WindSide) -> Answer<f64> {
    match side {
        WindSide::None => return Ok(0.0),
        WindSide::RoofWindward => return Ok(-0.8),
        WindSide::Roof => {
            return Ok(match input.roof_pressure {
                WindRoofPressure::Suction => -0.2,
                WindRoofPressure::Pressure => 0.2,
            });
        }
        WindSide::Pitch(pitch) => return Ok(row_coefficient(pitch.row, wind_pitch_coefficient(input, pitch)?)),
        WindSide::Canopy(canopy) => return wind_canopy_coefficient(input, canopy),
        WindSide::Vault(vault) => return wind_vault_coefficient(input, vault),
        WindSide::Dome(dome) => return wind_dome_coefficient(input, dome),
        WindSide::Round(round) => {
            // §C3.3.8.3: slender buildings need specific studies.
            if !(round.diameter.is_finite() && round.diameter > 0.0 && input.height <= 5.0 * round.diameter) {
                return Err(Refusal::out_of_range(
                    "height over diameter of a round building",
                    input.height / round.diameter,
                    [0.0, 5.0],
                    "Circolare 2019 §C3.3.8.3",
                ));
            }
            return wind_round_coefficient(wind_reynolds(input, round)?, round.degrees);
        }
        WindSide::Windward | WindSide::Leeward | WindSide::Parallel => {}
    }
    if ![input.height, input.depth].into_iter().all(|value| value.is_finite() && value > 0.0) {
        return Err(Refusal::invalid("wind building height and depth"));
    }
    let ratio = input.height / input.depth;
    // §C3.3.8.1.1.1: slender buildings need specific studies.
    if ratio > 5.0 {
        return Err(Refusal::out_of_range("height over depth of the building", ratio, [0.0, 5.0], "Circolare 2019 §C3.3.8.1.1.1"));
    }
    Ok(match side {
        WindSide::Windward => 0.7 + 0.1 * ratio.min(1.0),
        WindSide::Leeward if ratio <= 1.0 => -0.3 - 0.2 * ratio,
        WindSide::Leeward => -0.5 - 0.05 * (ratio - 1.0),
        _ => -0.5 - 0.8 * ratio.min(0.5),
    })
}

fn wind_pitch_coefficient(input: &WindInput, pitch: WindPitch) -> Answer<f64> {
    let a = pitch.degrees;
    // Below 5° the roof is flat, §C3.3.8.1.3; the tables end at 75°, and Tab. C3.3.X at -45° for a valley.
    let downwards = match pitch.zone {
        WindPitchZone::Windward | WindPitchZone::Leeward => -75.0,
        WindPitchZone::DoubleStrip | WindPitchZone::DoubleRest => -45.0,
        WindPitchZone::SingleStrip | WindPitchZone::SingleRest | WindPitchZone::HipSide => 5.0,
    };
    if !(downwards..=75.0).contains(&a) || a.abs() < 5.0 {
        return Err(Refusal::not_covered("wind roof slope outside the tables"));
    }
    Ok(match pitch.zone {
        WindPitchZone::Windward if a > 45.0 => 0.6 + (a - 45.0) / 150.0,
        WindPitchZone::Windward if a > 0.0 && input.roof_pressure == WindRoofPressure::Pressure => a / 75.0,
        WindPitchZone::Windward if a <= -60.0 => -0.5,
        WindPitchZone::Windward if a <= -15.0 => -0.5 - (a + 60.0) / 90.0,
        WindPitchZone::Windward if a <= 30.0 => -1.0 + (a + 15.0) / 75.0,
        WindPitchZone::Windward => -0.4 + (a - 30.0) / 37.5,
        WindPitchZone::Leeward if a <= -15.0 => -0.85 + (a + 60.0) / 180.0,
        WindPitchZone::Leeward => -0.6 + (a.clamp(15.0, 45.0) - 15.0) / 100.0,
        WindPitchZone::SingleStrip => -0.8 - a.min(15.0) / 50.0,
        WindPitchZone::SingleRest if a <= 15.0 => -0.2 - a / 30.0,
        WindPitchZone::SingleRest if a <= 45.0 => -0.7 - (a - 15.0) / 150.0,
        WindPitchZone::SingleRest => -0.9 + (a - 45.0) / 75.0,
        WindPitchZone::DoubleStrip => -0.8 - a.abs().min(30.0) / 150.0,
        WindPitchZone::DoubleRest => -0.9 + (a.clamp(-30.0, 10.0) + 30.0) / 100.0,
        WindPitchZone::HipSide if a <= 45.0 => -0.6 - a.min(30.0) / 75.0,
        WindPitchZone::HipSide => -1.0 + (a.min(60.0) - 45.0) / 37.5,
    })
}

/// Circolare 2019 §C3.3.8.1.6 and Fig. C3.3.18: roofs side by side, wind across the ridges.
fn row_coefficient(row: WindPitchRow, coefficient: f64) -> f64 {
    let later = |stretch: u32, factors: [f64; 3]| coefficient * factors[stretch.min(2) as usize];
    match row {
        WindPitchRow::Alone => coefficient,
        WindPitchRow::Sawtooth(stretch) if stretch > 0 && coefficient > 0.0 => -0.4,
        WindPitchRow::Sawtooth(stretch) | WindPitchRow::Valleys(stretch) => later(stretch, [1.0, 0.8, 0.6]),
        WindPitchRow::Gables(stretch) => later(stretch, [1.0, 1.0, 0.6]),
    }
}

/// Force coefficient of a roof without walls below, both faces together: Circolare 2019 §C3.3.8.2, Tab. C3.3.XV–XVII.
fn wind_canopy_coefficient(input: &WindInput, canopy: WindCanopy) -> Answer<f64> {
    let Some(blockage) = input.canopy_blockage.filter(|blockage| (0.0..=1.0).contains(blockage)) else {
        return Err(Refusal::invalid("wind canopy blockage"));
    };
    let a = canopy.degrees;
    let single = matches!(canopy.zone, WindCanopyZone::SingleWindwardHalf | WindCanopyZone::SingleLeewardHalf);
    if !(if single { 0.0..=30.0 } else { -20.0..=30.0 }).contains(&a) {
        return Err(Refusal::not_covered("wind canopy slope outside the tables"));
    }
    let pushed = input.roof_pressure == WindRoofPressure::Pressure;
    let whole = match (pushed, single) {
        (true, true) => 0.2 + a / 30.0,
        (true, false) => 0.2 + 0.7 * a.abs() / 30.0,
        (false, _) => {
            let free = match single {
                true => -0.5 - 1.3 * a / 30.0,
                false if a <= 0.0 => -0.5 + 0.1 * a / 10.0,
                false => -0.5 - 0.2 * a / 10.0,
            };
            free + (-1.4 - free) * blockage
        }
    };
    let place = match canopy.place {
        None => 1.0,
        Some(0) => return Err(Refusal::invalid("wind canopy place")),
        Some(1) => {
            if pushed {
                1.0
            } else {
                0.8
            }
        }
        Some(2) => {
            if pushed {
                0.9
            } else {
                0.7
            }
        }
        Some(_) => 0.7,
    };
    let share = match canopy.zone {
        WindCanopyZone::SingleWindwardHalf => 2.0,
        WindCanopyZone::SingleLeewardHalf => 0.0,
        WindCanopyZone::DoubleWindward => {
            if input.canopy_pitches == WindCanopyPitches::Leeward {
                0.0
            } else {
                1.0
            }
        }
        WindCanopyZone::DoubleLeeward => {
            if input.canopy_pitches == WindCanopyPitches::Windward {
                0.0
            } else {
                1.0
            }
        }
    };
    Ok(whole * place * share)
}

/// Height of the springings and rise of a vault or of a dome over its width, within the figures of the Circolare.
fn curved_roof(input: &WindInput, rise: f64, width: f64, clause: &str) -> Answer<(f64, f64)> {
    if ![input.height, rise, width].into_iter().all(|value| value.is_finite() && value > 0.0) {
        return Err(Refusal::invalid("wind building height, rise and width of the roof"));
    }
    if rise > 0.6 * width {
        return Err(Refusal::out_of_range("rise over width of the roof", rise / width, [0.0, 0.6], clause));
    }
    if rise > input.height + 1.0e-9 * width {
        return Err(Refusal::out_of_range("rise of the roof within the height of the building", rise, [0.0, input.height], clause));
    }
    Ok(((input.height - rise) / width, rise / width))
}

/// Circolare 2019 §C3.3.8.1.7, Fig. C3.3.19 (c). Where the windward quarter has two values, the sign of the roof chooses.
fn wind_vault_coefficient(input: &WindInput, vault: WindVault) -> Answer<f64> {
    // Beyond a semicircle, 0.5, the figure is constant up to its end.
    let (springing, x) = curved_roof(input, vault.rise, vault.span, "Circolare 2019 §C3.3.8.1.7, Fig. C3.3.19")?;
    Ok(match vault.zone {
        WindVaultZone::Windward => {
            let low = 1.6 * x.min(0.5);
            let pushed = (x.min(0.5) - 0.2) * 0.8 / 0.3;
            let high = match x {
                _ if x <= 0.1 => -0.7 - 5.0 * x,
                _ if x < 0.2 => -1.2,
                _ if x <= 0.3 && input.roof_pressure == WindRoofPressure::Suction => -1.2 + 9.0 * (x - 0.2),
                _ => pushed,
            };
            low + (high - low) * (springing.max(0.0) / 0.5).min(1.0)
        }
        WindVaultZone::Middle => -0.7 - x.min(0.5),
        WindVaultZone::Leeward => -0.7 + 3.0 * x.min(0.1),
    })
}

/// Value at `x` of a broken line, constant beyond its ends.
fn broken_line(points: &[(f64, f64)], x: f64) -> f64 {
    let last = points[points.len() - 1];
    let pair = points.windows(2).find(|pair| x <= pair[1].0);
    pair.map_or(last.1, |pair| pair[0].1 + (pair[1].1 - pair[0].1) * ((x - pair[0].0) / (pair[1].0 - pair[0].0)).max(0.0))
}

/// Circolare 2019 §C3.3.8.4, Fig. C3.3.27, linear in h/d and along the development.
fn wind_dome_coefficient(input: &WindInput, dome: WindDome) -> Answer<f64> {
    if !(-1.0..=1.0).contains(&dome.place) {
        return Err(Refusal::invalid("place along a dome"));
    }
    let (springing, x) = curved_roof(input, dome.rise, dome.diameter, "Circolare 2019 §C3.3.8.4, Fig. C3.3.27")?;
    let crown = [(0.0, broken_line(&[(0.0, -0.1), (0.5, -1.2)], x)), (0.5, broken_line(&[(0.0, -0.2), (0.1, -0.8), (0.25, -1.2), (0.5, -1.3)], x))];
    let edge = if dome.place < 0.0 {
        let windward = [
            (0.0, broken_line(&[(0.0, 0.0), (0.5, 0.8)], x)),
            // Straight through -1.4 at 0.05.
            (0.25, broken_line(&[(0.0, -1.4 - 0.05 * 2.2 / 0.45), (0.5, 0.8)], x)),
            (1.0, broken_line(&[(0.0, -1.1), (0.1, -1.7), (0.35, -1.4), (0.5, 0.8)], x)),
        ];
        broken_line(&windward, springing)
    } else {
        broken_line(&[(0.0, 0.0), (0.5, -0.5)], springing)
    };
    let crown = broken_line(&crown, springing);
    Ok(crown + (edge - crown) * dome.place.abs())
}

/// The Circolare gives neither the speed nor the viscosity: EN 1991-1-4 §7.9.1, which has the same table, takes the peak speed at
/// the reference height and 15·10⁻⁶ m²/s.
fn wind_reynolds(input: &WindInput, round: WindRound) -> Answer<f64> {
    let at = WindInput { height: reference_height(input, WindSide::Round(round)), ..input.clone() };
    let peak = (wind_kinetic_pressure(input)? * wind_exposure_coefficient(&at)? / 0.625).sqrt();
    Ok(round.diameter * peak / 15.0e-6)
}

/// Circolare 2019 [C3.3.4]–[C3.3.6] with Tab. C3.3.XVIII, linear between its rows; the last one holds beyond 10⁷.
fn wind_round_coefficient(reynolds: f64, degrees: f64) -> Answer<f64> {
    const ROWS: [(f64, [f64; 4]); 3] = [(5.0e5, [-2.2, -0.4, 85.0, 135.0]), (2.0e6, [-1.9, -0.7, 80.0, 120.0]), (1.0e7, [-1.5, -0.8, 75.0, 105.0])];
    if !(reynolds.is_finite() && reynolds >= ROWS[0].0 && (0.0..=180.0).contains(&degrees)) {
        return Err(Refusal::not_covered("wind on a round building outside the table"));
    }
    let reynolds = reynolds.min(ROWS[2].0);
    let [low, high] = if reynolds <= ROWS[1].0 { [ROWS[0], ROWS[1]] } else { [ROWS[1], ROWS[2]] };
    let share = (reynolds - low.0) / (high.0 - low.0);
    let [least, base, at_least, at_base]: [f64; 4] = std::array::from_fn(|index| low.1[index] + share * (high.1[index] - low.1[index]));
    const SLENDERNESS: f64 = 2.0 / 3.0;
    let quarter = std::f64::consts::FRAC_PI_2;
    Ok(if degrees <= at_least {
        1.0 - (1.0 - least) * (quarter * degrees / at_least).sin().powi(2)
    } else if degrees <= at_base {
        let cos = (quarter * (degrees - at_least) / (at_base - at_least)).cos();
        (base - (base - least) * cos.powi(2)) * (SLENDERNESS + (1.0 - SLENDERNESS) * cos)
    } else {
        base * SLENDERNESS
    })
}

/// Height at which the pressure is read: half of the rise below the crown of a vault or of a dome, and in the lower part of a round building
/// its diameter.
fn reference_height(input: &WindInput, side: WindSide) -> f64 {
    match side {
        WindSide::Vault(vault) => input.height - vault.rise / 2.0,
        WindSide::Dome(dome) => input.height - dome.rise / 2.0,
        WindSide::Round(round) if round.lower => input.height.min(round.diameter),
        _ => input.height,
    }
}

/// The given coefficient of a wall, or that of the code of practice.
fn external_coefficient(input: &WindInput, side: WindSide) -> Answer<f64> {
    given_wind_coefficient(input, side).map_or_else(|| wind_pressure_coefficient(input, side), Ok)
}

/// Circolare 2019 §C3.3.8.5: a face with at least twice the openings of all the others gives 0.75 cpe, three times 0.90 cpe;
/// otherwise the porosity is taken as uniform, +0.2 and -0.3. The reference height is that of the building in every case.
pub fn wind_internal_coefficients(input: &WindInput) -> Answer<Vec<f64>> {
    internal_coefficients(input, |side| external_coefficient(input, side))
}

/// The same on a circular plan: the faces look at 0°, 90° and 180° from the wind.
pub fn wind_round_internal_coefficients(input: &WindInput, diameter: f64) -> Answer<Vec<f64>> {
    internal_coefficients(input, |side| {
        let degrees = match side {
            WindSide::Windward => 0.0,
            WindSide::Leeward => 180.0,
            _ => 90.0,
        };
        wind_pressure_coefficient(input, WindSide::Round(WindRound { degrees, diameter, lower: false }))
    })
}

/// Circolare 2019 §C3.3.8.5, case 2, with the largest openings in the roof: the share of the coefficient of the side they are in, read at
/// the height of that side. The openings are given for the whole roof, so the least and the greatest pressure of its sides are
/// both considered: any place of theirs is between the two.
pub fn wind_roof_internal_coefficients(input: &WindInput, roof: &[WindSide]) -> Answer<Option<Vec<f64>>> {
    let Some((ROOF, share)) = dominant_face(input)? else { return Ok(None) };
    let top = wind_exposure_coefficient(input)?;
    let of_side = |side: &WindSide| {
        let at = WindInput { height: reference_height(input, *side), ..input.clone() };
        Ok(share * external_coefficient(input, *side)? * wind_exposure_coefficient(&at)? / top)
    };
    let found = roof.iter().map(of_side).collect::<Answer<Vec<f64>>>()?;
    let least = found.iter().copied().min_by(f64::total_cmp);
    let greatest = found.iter().copied().max_by(f64::total_cmp);
    let (Some(least), Some(greatest)) = (least, greatest) else {
        return Err(Refusal::not_covered("wind internal pressure with the largest openings in a roof without coefficients"));
    };
    Ok(Some(if least == greatest { vec![least] } else { vec![least, greatest] }))
}

/// Place of the roof among the faces with openings.
const ROOF: usize = 4;

/// The face with at least twice the openings of all the others, and the share of its coefficient.
fn dominant_face(input: &WindInput) -> Answer<Option<(usize, f64)>> {
    let Some(openings) = input.openings else { return Err(Refusal::missing("wind openings of the faces")) };
    let faces = [openings.negative_x, openings.positive_x, openings.negative_y, openings.positive_y, openings.roof];
    if !faces.iter().all(|face| face.area.is_finite() && face.area > 0.0 && (0.0..=face.area).contains(&face.openings)) {
        return Err(Refusal::invalid("wind openings of the faces"));
    }
    if faces.iter().filter(|face| face.openings > 0.30 * face.area).count() >= 2 {
        return Err(Refusal::not_covered("wind on a building open on two faces: give the blockage of a canopy"));
    }
    let total: f64 = faces.iter().map(|face| face.openings).sum();
    let dominant = faces.iter().position(|face| face.openings > 0.0 && face.openings >= 2.0 * (total - face.openings));
    Ok(dominant.map(|face| (face, if faces[face].openings >= 3.0 * (total - faces[face].openings) { 0.90 } else { 0.75 })))
}

fn internal_coefficients(input: &WindInput, external: impl Fn(WindSide) -> Answer<f64>) -> Answer<Vec<f64>> {
    let Some((face, share)) = dominant_face(input)? else { return Ok(vec![0.2, -0.3]) };
    let (windward, leeward) = match input.direction {
        WindDirection::PositiveX => (0, 1),
        WindDirection::NegativeX => (1, 0),
        WindDirection::PositiveY => (2, 3),
        WindDirection::NegativeY => (3, 2),
    };
    let side = match face {
        ROOF => return Err(Refusal::not_covered("wind internal pressure with the largest openings in the roof, without its sides")),
        _ if face == windward => WindSide::Windward,
        _ if face == leeward => WindSide::Leeward,
        _ => WindSide::Parallel,
    };
    Ok(vec![share * external(side)?])
}

/// Pressure on a surface, positive towards the inside, less the internal one when it is given.
pub fn wind_normal_pressure(input: &WindInput, side: WindSide) -> Answer<f64> {
    let peak = |height| Ok(wind_kinetic_pressure(input)? * wind_exposure_coefficient(&WindInput { height, ..input.clone() })?);
    wind_net_pressure(input, side, reference_height(input, side), || external_coefficient(input, side), peak)
}

pub fn wind_tangential_pressure(input: &WindInput) -> Answer<f64> {
    wind_friction(input, || Ok(wind_kinetic_pressure(input)? * wind_exposure_coefficient(input)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn altitude_return_and_exposure_match_previous_engine_results() {
        let velocity = |altitude| WIND_VELOCITY.velocity(&"Zone3".into(), altitude);
        assert_eq!(velocity(0.0), Ok(27.0));
        assert!((velocity(1000.0).expect("1000 m") - 27.0 * 1.37).abs() < 1.0e-12);
        // Zone 3 at 1500 m: ca = 1 + 0.37·(1500/500 − 1) = 1.74.
        assert!((velocity(1500.0).expect("1500 m") - 27.0 * 1.74).abs() < 1.0e-12);
        assert!(matches!(velocity(2000.0), Err(Refusal::OutOfRange { .. })));
        assert!((wind_return_coefficient(50.0).expect("50 years") - 1.0).abs() < 0.001);
        let ten_years = 0.75 * (1.0 - 0.2 * (-0.9_f64.ln()).ln()).sqrt();
        assert!((wind_return_coefficient(10.0).expect("10 years") - ten_years).abs() < 1.0e-12);
        let input = WindInput { height: 10.0, ..Default::default() };
        let logarithm = 100.0_f64.ln();
        let expected = 0.04 * logarithm * (7.0 + logarithm);
        assert!((wind_exposure_coefficient(&input).expect("exposure") - expected).abs() < 1.0e-12);
        let low = WindInput { height: 1.0, ..input.clone() };
        let minimum = WindInput { height: 5.0, ..input };
        assert_eq!(wind_exposure_coefficient(&low).expect("below zmin"), wind_exposure_coefficient(&minimum).expect("zmin"));
    }

    #[test]
    fn pressure_matches_previous_ntc_formula() {
        let input = WindInput {
            zone: "Zone3".into(),
            height: 10.0,
            windward_pressure_coefficient: Some(0.8),
            leeward_pressure_coefficient: Some(-0.5),
            ..Default::default()
        };
        let velocity = 27.0 * wind_return_coefficient(50.0).expect("return");
        let logarithm = 100.0_f64.ln();
        let expected = 0.625 * velocity.powi(2) * 0.04 * logarithm * (7.0 + logarithm) * 0.8;
        assert!((wind_normal_pressure(&input, WindSide::Windward).expect("windward") - expected).abs() < 1.0e-9);
        assert!((wind_normal_pressure(&input, WindSide::Leeward).expect("leeward") + expected * 0.625).abs() < 1.0e-9);
    }

    #[test]
    fn coefficients_follow_the_height_to_depth_ratio() {
        // h = 10 m. d = 40: 0.7 + 0.025, -0.3 - 0.05, -0.5 - 0.2; d = 20: 0.7 + 0.05, -0.3 - 0.1, -0.9;
        // d = 10: 0.8, -0.5, -0.9; d = 5: 0.8, -0.5 - 0.05, -0.9; d = 2: 0.8, -0.5 - 0.2, -0.9.
        for (depth, expected) in
            [(40.0, [0.725, -0.35, -0.7]), (20.0, [0.75, -0.4, -0.9]), (10.0, [0.8, -0.5, -0.9]), (5.0, [0.8, -0.55, -0.9]), (2.0, [0.8, -0.7, -0.9])]
        {
            let input = WindInput { height: 10.0, depth, ..Default::default() };
            for (side, value) in [WindSide::Windward, WindSide::Leeward, WindSide::Parallel].into_iter().zip(expected) {
                let found = wind_pressure_coefficient(&input, side).expect("coefficient");
                assert!((found - value).abs() < 1.0e-12, "{side:?} at d = {depth}: {found}");
            }
        }
        let slender = WindInput { height: 10.0, depth: 1.9, ..Default::default() };
        assert!(wind_pressure_coefficient(&slender, WindSide::Leeward).is_err());
        assert!(wind_pressure_coefficient(&WindInput { height: 10.0, ..Default::default() }, WindSide::Parallel).is_err());
        assert!(wind_exposure_coefficient(&WindInput::default()).is_err());
    }

    #[test]
    fn side_and_roof_pressures_by_hand() {
        // Zone 1 at sea level, 50 years: cr = 0.75 √(1 - 0.2 ln(-ln 0.98)) = 1.000734, qr = 0.625 (25 cr)² = 391.199 Pa;
        // class III at 10 m: ce = 0.2² ln 100 (7 + ln 100) = 2.137751; q = 836.2851 Pa.
        let suction = WindInput { height: 10.0, depth: 40.0, ..Default::default() };
        let pressure = WindInput { roof_pressure: WindRoofPressure::Pressure, ..suction.clone() };
        for (input, side, expected) in [
            (&suction, WindSide::Parallel, -585.399_5),
            (&suction, WindSide::RoofWindward, -669.028_1),
            (&suction, WindSide::Roof, -167.257_0),
            (&pressure, WindSide::Roof, 167.257_0),
        ] {
            let found = wind_normal_pressure(input, side).expect("pressure");
            assert!((found - expected).abs() < 1.0e-3, "{side:?}: {found}");
        }
        let given = WindInput { side_pressure_coefficient: Some(-1.0), ..suction.clone() };
        assert!((wind_normal_pressure(&given, WindSide::Parallel).expect("given") + 836.285_1).abs() < 1.0e-3);
    }

    #[test]
    fn pitched_roofs_follow_the_tables() {
        use WindPitchZone::*;
        // Suction and pressure at each slope, by hand from Tab. C3.3.V, IX, VI, X and XIII.
        for (zone, degrees, suction, pressure) in [
            (Windward, -70.0, -0.5, -0.5),
            (Windward, -30.0, -0.833_333, -0.833_333),
            (Windward, -10.0, -0.933_333, -0.933_333),
            (Windward, 15.0, -0.6, 0.2),
            (Windward, 30.0, -0.4, 0.4),
            (Windward, 37.5, -0.2, 0.5),
            (Windward, 60.0, 0.7, 0.7),
            (Leeward, -60.0, -0.85, -0.85),
            (Leeward, -10.0, -0.6, -0.6),
            (Leeward, 10.0, -0.6, -0.6),
            (Leeward, 30.0, -0.45, -0.45),
            (Leeward, 60.0, -0.3, -0.3),
            (SingleStrip, 10.0, -1.0, -1.0),
            (SingleStrip, 40.0, -1.1, -1.1),
            (SingleRest, 12.0, -0.6, -0.6),
            (SingleRest, 30.0, -0.8, -0.8),
            (SingleRest, 60.0, -0.7, -0.7),
            (DoubleStrip, 15.0, -0.9, -0.9),
            (DoubleStrip, -40.0, -1.0, -1.0),
            (DoubleRest, 30.0, -0.5, -0.5),
            (DoubleRest, -10.0, -0.7, -0.7),
            (HipSide, 15.0, -0.8, -0.8),
            (HipSide, 40.0, -1.0, -1.0),
            (HipSide, 52.5, -0.8, -0.8),
            (HipSide, 70.0, -0.6, -0.6),
        ] {
            for (roof_pressure, expected) in [(WindRoofPressure::Suction, suction), (WindRoofPressure::Pressure, pressure)] {
                let input = WindInput { roof_pressure, ..Default::default() };
                let found = wind_pressure_coefficient(&input, WindSide::Pitch(WindPitch { zone, degrees, row: WindPitchRow::Alone })).expect("coefficient");
                assert!((found - expected).abs() < 1.0e-6, "{zone:?} at {degrees}: {found}");
            }
        }
        for (zone, degrees) in [(Windward, 76.0), (Windward, 3.0), (SingleRest, -20.0), (DoubleRest, -50.0), (HipSide, f64::NAN)] {
            assert!(
                wind_pressure_coefficient(&WindInput::default(), WindSide::Pitch(WindPitch { zone, degrees, row: WindPitchRow::Alone })).is_err(),
                "{zone:?} at {degrees}"
            );
        }
    }

    #[test]
    fn internal_pressure_follows_the_openings() {
        use bimopen_structure_norm_api::{WindFace, WindOpenings};
        // h/d = 0.25: cpe = 0.725 windward, -0.35 leeward, -0.7 side.
        let input = |direction, [negative_x, positive_x, negative_y, positive_y, roof]: [f64; 5]| {
            let face = |openings| WindFace { area: 100.0, openings };
            let openings = WindOpenings {
                negative_x: face(negative_x),
                positive_x: face(positive_x),
                negative_y: face(negative_y),
                positive_y: face(positive_y),
                roof: face(roof),
            };
            WindInput { height: 10.0, depth: 40.0, direction, openings: Some(openings), ..Default::default() }
        };
        for (direction, openings, expected) in [
            (WindDirection::PositiveX, [5.0; 5], vec![0.2, -0.3]),
            (WindDirection::PositiveX, [0.0; 5], vec![0.2, -0.3]),
            (WindDirection::PositiveX, [20.0, 5.0, 3.0, 2.0, 0.0], vec![0.75 * 0.725]),
            (WindDirection::PositiveX, [30.0, 5.0, 3.0, 2.0, 0.0], vec![0.90 * 0.725]),
            (WindDirection::NegativeX, [30.0, 5.0, 3.0, 2.0, 0.0], vec![0.90 * -0.35]),
            (WindDirection::PositiveY, [30.0, 5.0, 3.0, 2.0, 0.0], vec![0.90 * -0.7]),
            (WindDirection::PositiveY, [0.0, 0.0, 0.0, 10.0, 5.0], vec![0.75 * -0.35]),
            (WindDirection::PositiveX, [50.0, 30.0, 0.0, 0.0, 0.0], vec![0.2, -0.3]),
        ] {
            let found = wind_internal_coefficients(&input(direction, openings)).expect("internal pressure");
            assert_eq!(found.len(), expected.len(), "{openings:?}");
            assert!(found.iter().zip(&expected).all(|(a, b)| (a - b).abs() < 1.0e-12), "{openings:?}: {found:?}");
        }
        for refused in [[31.0, 31.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0, 10.0], [101.0, 0.0, 0.0, 0.0, 0.0], [f64::NAN; 5]] {
            assert!(wind_internal_coefficients(&input(WindDirection::PositiveX, refused)).is_err(), "{refused:?}");
        }
        assert!(wind_internal_coefficients(&WindInput::default()).is_err());
    }

    #[test]
    fn the_worst_of_the_states_adds_the_internal_pressure() {
        use bimopen_structure_norm_api::{ActionRules, WindFace, WindOpenings};
        // q = 836.2851 Pa as in `side_and_roof_pressures_by_hand`. Windward 0.725 + 0.3 = 1.025, leeward -0.35 - 0.2 = -0.55,
        // side -0.7 - 0.2 = -0.9, rest of the roof from -0.2 - 0.2 = -0.4 to 0.2 + 0.3 = 0.5.
        let face = WindFace { area: 100.0, openings: 2.0 };
        let openings = WindOpenings { negative_x: face, positive_x: face, negative_y: face, positive_y: face, roof: face };
        let input = WindInput { height: 10.0, depth: 40.0, openings: Some(openings), ..Default::default() };
        let states = crate::Ntc2018.wind_states(&input).expect("states");
        assert_eq!(states.len(), 4);
        for (side, lowest, highest) in [
            (WindSide::Windward, 439.049_7, 857.192_2),
            (WindSide::Leeward, -459.956_8, -41.814_3),
            (WindSide::Parallel, -752.656_6, -334.514_0),
            (WindSide::Roof, -334.514_0, 418.142_6),
        ] {
            let all: Vec<f64> = states.iter().map(|state| wind_normal_pressure(state, side).expect("pressure")).collect();
            let (low, high) = (all.iter().copied().fold(f64::INFINITY, f64::min), all.iter().copied().fold(f64::NEG_INFINITY, f64::max));
            assert!((low - lowest).abs() < 1.0e-3 && (high - highest).abs() < 1.0e-3, "{side:?}: {low} {high}");
        }
    }

    #[test]
    fn rows_of_pitches_are_reduced_downwind() {
        use WindPitchRow::*;
        // Fig. C3.3.18 at 15°: falling pitch -0.5 - 45/90 = -1.0; rising one -0.6 or +0.2; leeward one at -15° -0.6.
        let find = |zone, degrees, row, roof_pressure| {
            let side = WindSide::Pitch(WindPitch { zone, degrees, row });
            wind_pressure_coefficient(&WindInput { roof_pressure, ..Default::default() }, side).expect("coefficient")
        };
        let (suction, pressure) = (WindRoofPressure::Suction, WindRoofPressure::Pressure);
        for (zone, degrees, row, roof_pressure, expected) in [
            (WindPitchZone::Windward, -15.0, [Sawtooth(0), Sawtooth(1), Sawtooth(2), Sawtooth(5)], suction, [-1.0, -0.8, -0.6, -0.6]),
            (WindPitchZone::Windward, 15.0, [Sawtooth(0), Sawtooth(1), Sawtooth(2), Sawtooth(5)], suction, [-0.6, -0.48, -0.36, -0.36]),
            (WindPitchZone::Windward, 15.0, [Sawtooth(0), Sawtooth(1), Sawtooth(2), Sawtooth(5)], pressure, [0.2, -0.4, -0.4, -0.4]),
            (WindPitchZone::Windward, -15.0, [Alone, Gables(1), Gables(2), Gables(3)], suction, [-1.0, -1.0, -0.6, -0.6]),
            (WindPitchZone::Leeward, -15.0, [Gables(1), Gables(2), Valleys(1), Valleys(2)], suction, [-0.6, -0.36, -0.48, -0.36]),
            (WindPitchZone::Windward, 15.0, [Alone, Gables(0), Alone, Gables(0)], pressure, [0.2; 4]),
        ] {
            for (row, expected) in row.into_iter().zip(expected) {
                let found = find(zone, degrees, row, roof_pressure);
                assert!((found - expected).abs() < 1.0e-12, "{zone:?} {degrees} {row:?}: {found}");
            }
        }
    }

    #[test]
    fn canopies_follow_the_force_coefficients() {
        use WindCanopyZone::*;
        // Suction free, half and wholly obstructed, then pressure, by hand from Tab. C3.3.XV–XVII. The single pitch has the
        // force on its windward half, twice the coefficient.
        for (zone, degrees, place, expected) in [
            (SingleWindwardHalf, 0.0, None, [-1.0, -1.9, -2.8, 0.4]),
            (SingleWindwardHalf, 15.0, None, [-2.3, -2.55, -2.8, 1.4]),
            (SingleLeewardHalf, 15.0, None, [0.0; 4]),
            (DoubleWindward, 15.0, None, [-0.8, -1.1, -1.4, 0.55]),
            (DoubleLeeward, -15.0, None, [-0.65, -1.025, -1.4, 0.55]),
            (DoubleLeeward, -15.0, Some(1), [-0.52, -0.82, -1.12, 0.55]),
            (DoubleLeeward, -15.0, Some(2), [-0.455, -0.7175, -0.98, 0.495]),
            (DoubleLeeward, -15.0, Some(4), [-0.455, -0.7175, -0.98, 0.385]),
        ] {
            let side = WindSide::Canopy(WindCanopy { zone, degrees, place });
            let states =
                [(0.0, WindRoofPressure::Suction), (0.5, WindRoofPressure::Suction), (1.0, WindRoofPressure::Suction), (0.5, WindRoofPressure::Pressure)];
            for ((blockage, roof_pressure), expected) in states.into_iter().zip(expected) {
                let input = WindInput { canopy_blockage: Some(blockage), roof_pressure, ..Default::default() };
                let found = wind_pressure_coefficient(&input, side).expect("coefficient");
                assert!((found - expected).abs() < 1.0e-12, "{zone:?} {degrees} {place:?} blockage {blockage}: {found}");
            }
        }
        let side = |zone, degrees, place| WindSide::Canopy(WindCanopy { zone, degrees, place });
        let input = |canopy_blockage| WindInput { canopy_blockage, ..Default::default() };
        for (canopy_blockage, side) in [
            (None, side(DoubleWindward, 10.0, None)),
            (Some(1.1), side(DoubleWindward, 10.0, None)),
            (Some(0.0), side(DoubleWindward, -21.0, None)),
            (Some(0.0), side(SingleWindwardHalf, -1.0, None)),
            (Some(0.0), side(SingleWindwardHalf, 31.0, None)),
            (Some(0.0), side(DoubleWindward, 10.0, Some(0))),
        ] {
            assert!(wind_pressure_coefficient(&input(canopy_blockage), side).is_err(), "{canopy_blockage:?} {side:?}");
        }
        // One pitch at a time, and no internal pressure.
        let only = WindInput { canopy_pitches: WindCanopyPitches::Leeward, internal_pressure_coefficient: Some(0.2), height: 5.0, ..input(Some(0.0)) };
        assert_eq!(wind_normal_pressure(&only, side(DoubleWindward, 15.0, None)), Ok(0.0));
        let both = WindInput { canopy_pitches: WindCanopyPitches::Both, internal_pressure_coefficient: None, ..only.clone() };
        let leeward = side(DoubleLeeward, 15.0, None);
        assert_eq!(wind_normal_pressure(&only, leeward), wind_normal_pressure(&both, leeward));
    }

    #[test]
    fn vaults_follow_the_figure() {
        use WindVaultZone::*;
        // Springings at h over a span of 20 m, rise f.
        let find = |h: f64, rise: f64, zone, roof_pressure| {
            let input = WindInput { height: h + rise, roof_pressure, ..Default::default() };
            wind_pressure_coefficient(&input, WindSide::Vault(WindVault { zone, rise, span: 20.0 })).expect("coefficient")
        };
        let (suction, pressure) = (WindRoofPressure::Suction, WindRoofPressure::Pressure);
        // f/d = 0.075, 0.15, 0.25, 0.4 and 0.5 with h/d = 0.5 or more: both signs of A only from 0.2 to 0.3.
        for (rise, a, b, c) in [
            (1.5, [-1.075, -1.075], -0.775, -0.475),
            (3.0, [-1.2, -1.2], -0.85, -0.4),
            (5.0, [-0.75, 0.133_333], -0.95, -0.4),
            (8.0, [0.533_333, 0.533_333], -1.1, -0.4),
            (10.0, [0.8, 0.8], -1.2, -0.4),
        ] {
            for h in [10.0, 30.0] {
                let found =
                    [find(h, rise, Windward, suction), find(h, rise, Windward, pressure), find(h, rise, Middle, suction), find(h, rise, Leeward, suction)];
                for (found, expected) in found.into_iter().zip([a[0], a[1], b, c]) {
                    assert!((found - expected).abs() < 1.0e-6, "{rise}: {found}, {expected}");
                }
            }
        }
        // On the ground 1.6 f/d; halfway, h/d = 0.25, the mean with -0.75 and 0.133333.
        for (h, roof_pressure, expected) in [(0.0, suction, 0.4), (5.0, suction, -0.175), (5.0, pressure, 0.266_667)] {
            assert!((find(h, 5.0, Windward, roof_pressure) - expected).abs() < 1.0e-6);
        }
        let low =
            wind_pressure_coefficient(&WindInput { height: 2.0, ..Default::default() }, WindSide::Vault(WindVault { zone: Middle, rise: 5.0, span: 20.0 }));
        assert!(matches!(low, Err(Refusal::OutOfRange { limits: [0.0, 2.0], .. })));
        // The pressure is read at h + f/2 = 12.5 m.
        let input = WindInput { height: 15.0, ..Default::default() };
        let middle = wind_normal_pressure(&input, WindSide::Vault(WindVault { zone: Middle, rise: 5.0, span: 20.0 })).expect("pressure");
        let below = wind_normal_pressure(&WindInput { height: 12.5, ..input.clone() }, WindSide::Roof).expect("pressure");
        assert!((middle / below - 0.95 / 0.2).abs() < 1.0e-9);
        // The internal pressure at the crown, 15 m.
        let inside = WindInput { internal_pressure_coefficient: Some(0.2), ..input.clone() };
        let both = wind_normal_pressure(&inside, WindSide::Vault(WindVault { zone: Middle, rise: 5.0, span: 20.0 })).expect("pressure");
        assert!((both - middle - wind_normal_pressure(&input, WindSide::Roof).expect("pressure")).abs() < 1.0e-9);
    }

    #[test]
    fn round_walls_follow_the_angle_and_the_reynolds_number() {
        for (reynolds, degrees, expected) in [
            (2.0e6, 0.0, 1.0),
            // 1 - 2.9 sin² 45°.
            (2.0e6, 40.0, -0.45),
            (2.0e6, 80.0, -1.9),
            // -0.7 - 1.2 cos² 45° = -1.3, by 2/3 + cos 45° / 3 = 0.902369.
            (2.0e6, 100.0, -1.173_080),
            (2.0e6, 120.0, -0.466_667),
            (5.0e5, 85.0, -2.2),
            // Halfway between the rows: -1.7 at 77.5°, -0.75 from 112.5°.
            (6.0e6, 77.5, -1.7),
            (6.0e6, 112.5, -0.5),
            (5.0e7, 180.0, -0.533_333),
        ] {
            let found = wind_round_coefficient(reynolds, degrees).expect("coefficient");
            assert!((found - expected).abs() < 1.0e-6, "{reynolds} {degrees}: {found}");
        }
        assert!(wind_round_coefficient(4.0e5, 0.0).is_err());
        let round = |degrees, lower| WindSide::Round(WindRound { degrees, diameter: 10.0, lower });
        let input = WindInput { height: 20.0, ..Default::default() };
        // Ce = 0.04 ln 100 (7 + ln 100) = 2.137751 up to 10 m, 0.04 ln 200 (7 + ln 200) = 2.606415 above.
        for (lower, exposure) in [(true, 2.137_751), (false, 2.606_415)] {
            let found = wind_normal_pressure(&input, round(0.0, lower)).expect("pressure");
            assert!((found - wind_kinetic_pressure(&input).expect("pressure") * exposure).abs() < 0.001);
        }
        assert!(wind_normal_pressure(&WindInput { height: 51.0, ..input }, round(0.0, true)).is_err());
    }

    #[test]
    fn domes_follow_the_figure() {
        // Springings at h over a diameter of 20 m, rise f: A, B and C at the windward edge, the crown and the leeward edge.
        let find = |h: f64, rise: f64, place: f64| {
            let input = WindInput { height: h + rise, ..Default::default() };
            wind_pressure_coefficient(&input, WindSide::Dome(WindDome { place, rise, diameter: 20.0 })).expect("coefficient")
        };
        for (h, rise, a, b, c) in [
            // On the ground: 1.6 f/d, -0.1 - 2.2 f/d and nothing.
            (0.0, 5.0, 0.4, -0.65, 0.0),
            // h/d = 0.25: -1.4 + 2.2 · 0.05 / 0.45 at f/d = 0.1; B halfway between -0.32 and -0.8, C between 0 and -0.5.
            (5.0, 2.0, -1.155_556, -0.56, -0.25),
            (5.0, 10.0, 0.8, -1.25, -0.25),
            // h/d = 0.625, halfway from 0.25 to 1: -0.422222 and -1.52.
            (12.5, 5.0, -0.971_111, -1.2, -0.5),
            // h/d of 1 and more: -1.7 + 0.05 · 1.2, -0.8 - 0.05 · 0.4 / 0.15; -1.4 + 0.05 · 2.2 / 0.15, -1.2 - 0.15 · 0.4.
            (20.0, 3.0, -1.64, -0.933_333, -0.5),
            (30.0, 8.0, -0.666_667, -1.26, -0.5),
        ] {
            for (place, expected) in [(-1.0, a), (0.0, b), (1.0, c), (-0.5, (a + b) / 2.0), (0.25, b + (c - b) / 4.0)] {
                assert!((find(h, rise, place) - expected).abs() < 1.0e-6, "{h} {rise} {place}: {}", find(h, rise, place));
            }
        }
        let side = WindSide::Dome(WindDome { place: 0.0, rise: 5.0, diameter: 20.0 });
        assert!(matches!(wind_pressure_coefficient(&WindInput { height: 4.0, ..Default::default() }, side), Err(Refusal::OutOfRange { .. })));
        let high = WindSide::Dome(WindDome { place: 0.0, rise: 13.0, diameter: 20.0 });
        assert!(matches!(wind_pressure_coefficient(&WindInput { height: 20.0, ..Default::default() }, high), Err(Refusal::OutOfRange { .. })));
        // Read at h + f/2 = 12.5 m: B at h/d = 0.5 is -1.2.
        let input = WindInput { height: 15.0, ..Default::default() };
        let below = wind_normal_pressure(&WindInput { height: 12.5, ..input.clone() }, WindSide::Roof).expect("pressure");
        assert!((wind_normal_pressure(&input, side).expect("pressure") / below - 6.0).abs() < 1.0e-9);
    }

    #[test]
    fn a_dominant_opening_on_a_round_plan_has_the_coefficient_of_its_angle() {
        use bimopen_structure_norm_api::{WindFace, WindOpenings};
        // Re = 10 · √(391.199 · 2.606415 / 0.625) / 15·10⁻⁶ = 2.7·10⁷: 1 at 0°; at 90°, halfway from 75° to 105°, -0.8 - 0.7 / 2
        // = -1.15 by 0.902369; -0.8 · 2/3 at 180°.
        let face = |openings| WindFace { area: 100.0, openings };
        let find = |openings, direction| {
            let openings = WindOpenings { negative_x: face(openings), positive_x: face(2.0), negative_y: face(2.0), positive_y: face(2.0), roof: face(2.0) };
            let input = WindInput { height: 20.0, direction, openings: Some(openings), ..Default::default() };
            wind_round_internal_coefficients(&input, 10.0).expect("coefficients")
        };
        for (direction, external) in [
            (WindDirection::PositiveX, 1.0),
            (WindDirection::PositiveY, -1.037_724),
            (WindDirection::NegativeY, -1.037_724),
            (WindDirection::NegativeX, -0.533_333),
        ] {
            for (openings, share) in [(25.0, 0.90), (17.0, 0.75)] {
                let found = find(openings, direction);
                assert!(found.len() == 1 && (found[0] - share * external).abs() < 1.0e-6, "{direction:?}: {found:?}");
            }
        }
        assert_eq!(find(2.0, WindDirection::PositiveX), [0.2, -0.3]);
    }

    #[test]
    fn the_largest_openings_in_the_roof_take_its_sides() {
        use bimopen_structure_norm_api::{ActionRules, WindFace, WindOpenings};
        let face = |openings| WindFace { area: 100.0, openings };
        let given = |roof| WindInput {
            height: 15.0,
            openings: Some(WindOpenings { negative_x: face(2.0), positive_x: face(2.0), negative_y: face(2.0), positive_y: face(2.0), roof: face(roof) }),
            ..Default::default()
        };
        let flat = [WindSide::RoofWindward, WindSide::Roof];
        let same = |found: &[f64], expected: &[f64]| found.len() == expected.len() && found.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1.0e-6);
        // -0.8 on the strip, -0.2 or +0.2 on the rest: three times the 8 m² of the others is 24, twice 16.
        for (openings, share) in [(25.0, 0.90), (17.0, 0.75)] {
            let states = crate::Ntc2018.wind_roof_states(&given(openings), &flat).expect("states").expect("roof");
            let found: Vec<f64> = states.iter().filter_map(|state| state.internal_pressure_coefficient).collect();
            assert!(same(&found, &[-0.8 * share, -0.2 * share, -0.8 * share, 0.2 * share]), "{found:?}");
            assert_eq!(states.iter().filter(|state| state.roof_pressure == WindRoofPressure::Suction).count(), 2);
        }
        // Crown of a dome with h/d = 0.5, f/d = 0.25: -1.2, read at 12.5 m, Ce 2.284432 against 2.407237 at 15 m.
        let dome = WindSide::Dome(WindDome { place: 0.0, rise: 5.0, diameter: 20.0 });
        let found = wind_roof_internal_coefficients(&given(25.0), &[dome]).expect("dome").expect("roof");
        assert!(same(&found, &[-0.9 * 1.2 * 2.284_432 / 2.407_237]), "{found:?}");
        assert_eq!(wind_roof_internal_coefficients(&given(2.0), &flat), Ok(None));
        assert!(matches!(wind_roof_internal_coefficients(&given(25.0), &[]), Err(Refusal::NotCovered { .. })));
    }
}
