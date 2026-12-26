// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! NTC 2018 snow pressure rules in SI units.

use bimopen_structure_norm_api::{Answer, Refusal, SnowGroundTable, SnowInput, SnowZoneData, snow_exposure_factor, snow_shape_by_slope};

/// NTC 2018 §3.4.2, [3.4.2]–[3.4.5].
pub const SNOW_GROUND: SnowGroundTable = SnowGroundTable {
    zones: &[
        SnowZoneData { id: "Alpine", name: "Zona I – Alpina", low: 1500.0, base: 1390.0, divisor: Some(728.0) },
        SnowZoneData { id: "Mediterranean", name: "Zona I – Mediterranea", low: 1500.0, base: 1350.0, divisor: Some(602.0) },
        SnowZoneData { id: "ZoneII", name: "Zona II", low: 1000.0, base: 850.0, divisor: Some(481.0) },
        SnowZoneData { id: "ZoneIII", name: "Zona III", low: 600.0, base: 510.0, divisor: Some(481.0) },
    ],
    low_altitude: 200.0,
    highest_altitude: 1500.0,
    clause: "NTC 2018 §3.4.2",
};

/// NTC 2018 Tab. 3.4.II.
pub fn snow_shape_coefficient(input: &SnowInput) -> Answer<f64> {
    snow_shape_by_slope(input, 0.8)
}

pub fn snow_pressure(input: &SnowInput) -> Answer<f64> {
    if !input.thermal_coefficient.is_finite() || input.thermal_coefficient <= 0.0 {
        return Err(Refusal::invalid("snow thermal coefficient"));
    }
    // NTC 2018 Tab. 3.4.I.
    let exposure = snow_exposure_factor(input.exposure, [0.9, 1.0, 1.1]);
    Ok(SNOW_GROUND.ground_load(&input.zone, input.altitude)? * snow_shape_coefficient(input)? * exposure * input.thermal_coefficient)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bimopen_structure_norm_api::RoofShape;

    #[test]
    fn ground_load_and_shape_match_previous_engine_results() {
        assert_eq!(SNOW_GROUND.ground_load(&"ZoneII".into(), 0.0).expect("zone II"), 1000.0);
        let alpine = SNOW_GROUND.ground_load(&"Alpine".into(), 800.0).expect("alpine");
        assert!((alpine - 1390.0 * (1.0 + (800.0_f64 / 728.0).powi(2))).abs() < 1.0e-9);
        // Zone III at 1500 m: 510·(1 + (1500/481)²) = 510·10.7251 = 5469.8 N/m².
        let limit = SNOW_GROUND.ground_load(&"ZoneIII".into(), 1500.0).expect("zone III at 1500 m");
        assert!((limit - 5469.8).abs() < 0.1, "{limit}");
        assert!(matches!(SNOW_GROUND.ground_load(&"ZoneIII".into(), 2000.0), Err(Refusal::OutOfRange { .. })));
        assert_eq!(SNOW_GROUND.ground_load(&"ZoneIV".into(), 0.0), Err(Refusal::invalid("snow zone ZoneIV")));
        let mut input = SnowInput { shape: RoofShape::SingleSlope, slope_degrees: 45.0, ..Default::default() };
        assert!((snow_shape_coefficient(&input).expect("slope") - 0.4).abs() < 1.0e-12);
        input.prevent_sliding = true;
        assert_eq!(snow_shape_coefficient(&input).expect("obstructed"), 0.8);
        input.slope_degrees = 60.0;
        input.prevent_sliding = false;
        assert_eq!(snow_shape_coefficient(&input).expect("60 degrees"), 0.0);
    }
}
