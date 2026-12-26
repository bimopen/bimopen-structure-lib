// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Choices by id, such as the zones, and the formulas of snow and wind that more than one code writes the same way: the numbers come from the module.

use crate::{Answer, Refusal, RoofShape, SnowExposure, SnowInput, WindInput, WindSide};
use serde::{Deserialize, Serialize};
use std::fmt::{Debug, Display, Formatter};

/// A zone, a terrain or another choice that belongs to one code, by the id that its module lists.
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ChoiceId(String);

impl ChoiceId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for ChoiceId {
    fn from(id: &str) -> Self {
        Self(id.into())
    }
}

impl Display for ChoiceId {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Debug for ChoiceId {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        Display::fmt(self, formatter)
    }
}

/// A choice as the module presents it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub id: ChoiceId,
    pub name: String,
}

impl Choice {
    pub fn new(id: &str, name: &str) -> Self {
        Self { id: id.into(), name: name.into() }
    }
}

fn checked_altitude(name: &str, altitude: f64, highest: f64, clause: &str) -> Answer<()> {
    if !altitude.is_finite() || altitude < 0.0 {
        return Err(Refusal::invalid(name));
    }
    // Above it the load comes from a local study, so the formula is not extrapolated nor capped.
    if altitude > highest {
        return Err(Refusal::out_of_range(name, altitude, [0.0, highest], clause));
    }
    Ok(())
}

/// Ground load of a zone, N/m²: `low` up to the low altitude of the table, `base`·(1 + (altitude/divisor)²) above it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnowZoneData {
    pub id: &'static str,
    pub name: &'static str,
    pub low: f64,
    pub base: f64,
    /// `None` when the text of the code lacks it.
    pub divisor: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnowGroundTable {
    pub zones: &'static [SnowZoneData],
    pub low_altitude: f64,
    pub highest_altitude: f64,
    pub clause: &'static str,
}

impl SnowGroundTable {
    pub fn zones(&self) -> Vec<Choice> {
        self.zones.iter().map(|zone| Choice::new(zone.id, zone.name)).collect()
    }

    pub fn ground_load(&self, id: &ChoiceId, altitude: f64) -> Answer<f64> {
        let zone = self.zones.iter().find(|zone| zone.id == id.as_str()).ok_or_else(|| Refusal::invalid(format!("snow zone {id}")))?;
        checked_altitude("snow altitude", altitude, self.highest_altitude, self.clause)?;
        if altitude <= self.low_altitude {
            return Ok(zone.low);
        }
        let divisor = zone.divisor.ok_or_else(|| {
            Refusal::not_covered(format!("altitude term of the snow load in zone {id} above {} m, missing in {}", self.low_altitude, self.clause))
        })?;
        Ok(zone.base * (1.0 + (altitude / divisor).powi(2)))
    }
}

/// How the base velocity grows above the reference altitude of the zone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindRise {
    /// velocity·(1 + ks·(altitude/reference − 1))
    Ratio(f64),
    /// velocity + ka·(altitude − reference), ka in 1/s
    Gradient(f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindZoneData {
    pub id: &'static str,
    pub name: &'static str,
    pub velocity: f64,
    pub reference_altitude: f64,
    pub rise: WindRise,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindVelocityTable {
    pub zones: &'static [WindZoneData],
    pub highest_altitude: f64,
    pub clause: &'static str,
}

impl WindVelocityTable {
    pub fn zones(&self) -> Vec<Choice> {
        self.zones.iter().map(|zone| Choice::new(zone.id, zone.name)).collect()
    }

    /// Base velocity at the altitude of the site, m/s.
    pub fn velocity(&self, id: &ChoiceId, altitude: f64) -> Answer<f64> {
        let zone = self.zones.iter().find(|zone| zone.id == id.as_str()).ok_or_else(|| Refusal::invalid(format!("wind zone {id}")))?;
        checked_altitude("wind altitude", altitude, self.highest_altitude, self.clause)?;
        Ok(match zone.rise {
            _ if altitude <= zone.reference_altitude => zone.velocity,
            WindRise::Ratio(ks) => zone.velocity * (1.0 + ks * (altitude / zone.reference_altitude - 1.0)),
            WindRise::Gradient(ka) => zone.velocity + ka * (altitude - zone.reference_altitude),
        })
    }
}

/// Terrain factor, roughness length and least height, m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindTerrain {
    pub id: &'static str,
    pub name: &'static str,
    pub factor: f64,
    pub roughness: f64,
    pub least_height: f64,
}

pub fn wind_terrain_choices(terrains: &[WindTerrain]) -> Vec<Choice> {
    terrains.iter().map(|terrain| Choice::new(terrain.id, terrain.name)).collect()
}

/// Peak over mean pressure up to 200 m: kr²·ct·ln(z/z0)·(7 + ct·ln(z/z0)).
pub fn wind_exposure(input: &WindInput, terrains: &[WindTerrain]) -> Answer<f64> {
    if !input.height.is_finite()
        || input.height <= 0.0
        || input.height > 200.0
        || !input.topographic_coefficient.is_finite()
        || input.topographic_coefficient <= 0.0
    {
        return Err(Refusal::invalid("wind exposure geometry"));
    }
    let id = &input.exposure;
    let terrain = terrains.iter().find(|terrain| terrain.id == id.as_str()).ok_or_else(|| Refusal::invalid(format!("wind exposure category {id}")))?;
    let logarithm = (input.height.max(terrain.least_height) / terrain.roughness).ln();
    Ok(terrain.factor.powi(2) * input.topographic_coefficient * logarithm * (7.0 + input.topographic_coefficient * logarithm))
}

/// The coefficient of a wall given by the project.
pub fn given_wind_coefficient(input: &WindInput, side: WindSide) -> Option<f64> {
    match side {
        WindSide::Windward => input.windward_pressure_coefficient,
        WindSide::Leeward => input.leeward_pressure_coefficient,
        WindSide::Parallel => input.side_pressure_coefficient,
        WindSide::None
        | WindSide::RoofWindward
        | WindSide::Roof
        | WindSide::Pitch(_)
        | WindSide::Canopy(_)
        | WindSide::Vault(_)
        | WindSide::Dome(_)
        | WindSide::Round(_) => None,
    }
}

/// Pressure on a surface, positive towards the inside, less the internal one when it is given. `external` answers the external
/// coefficient, which goes with the pressure at `height`, and `peak` the peak pressure at a height, before the dynamic coefficient. The
/// internal pressure is read at the height of the building.
pub fn wind_net_pressure(
    input: &WindInput,
    side: WindSide,
    height: f64,
    external: impl FnOnce() -> Answer<f64>,
    peak: impl Fn(f64) -> Answer<f64>,
) -> Answer<f64> {
    if !input.dynamic_coefficient.is_finite() || input.dynamic_coefficient <= 0.0 {
        return Err(Refusal::invalid("wind dynamic coefficient"));
    }
    if side == WindSide::None {
        return Ok(0.0);
    }
    // The coefficients of a canopy have both faces already.
    let internal = if matches!(side, WindSide::Canopy(_)) { 0.0 } else { input.internal_pressure_coefficient.unwrap_or(0.0) };
    let external = external()?;
    let pressure = peak(height)?;
    let cp = external - internal * (peak(input.height)? / pressure);
    if !cp.is_finite() {
        return Err(Refusal::invalid("wind pressure coefficient"));
    }
    Ok(pressure * input.dynamic_coefficient * cp)
}

/// Peak pressure by the given friction coefficient.
pub fn wind_friction(input: &WindInput, peak: impl FnOnce() -> Answer<f64>) -> Answer<f64> {
    if !input.friction_coefficient.is_finite() || input.friction_coefficient < 0.0 {
        return Err(Refusal::invalid("wind friction coefficient"));
    }
    Ok(peak()? * input.friction_coefficient)
}

/// Shape coefficient of one pitch: `full` up to 30°, then linear to nothing at 60°; never below `full` where the snow cannot slide.
pub fn snow_shape_by_slope(input: &SnowInput, full: f64) -> Answer<f64> {
    if !input.slope_degrees.is_finite() || !(0.0..=90.0).contains(&input.slope_degrees) {
        return Err(Refusal::invalid("snow roof slope"));
    }
    let coefficient = match input.shape {
        RoofShape::Flat => full,
        RoofShape::SingleSlope | RoofShape::DoubleSlope => match input.slope_degrees {
            slope if slope <= 30.0 => full,
            slope if slope < 60.0 => full * (60.0 - slope) / 30.0,
            _ => 0.0,
        },
    };
    Ok(if input.prevent_sliding { coefficient.max(full) } else { coefficient })
}

/// `factors` for windswept, normal and sheltered sites.
pub fn snow_exposure_factor(exposure: SnowExposure, factors: [f64; 3]) -> f64 {
    match exposure {
        SnowExposure::Windswept => factors[0],
        SnowExposure::Normal => factors[1],
        SnowExposure::Sheltered => factors[2],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SNOW: SnowGroundTable = SnowGroundTable {
        zones: &[
            SnowZoneData { id: "N", name: "North", low: 900.0, base: 800.0, divisor: Some(500.0) },
            SnowZoneData { id: "S", name: "South", low: 400.0, base: 300.0, divisor: None },
        ],
        low_altitude: 100.0,
        highest_altitude: 1000.0,
        clause: "Test §1",
    };

    #[test]
    fn a_module_of_any_country_lists_its_own_zones() {
        assert_eq!(SNOW.zones(), [Choice::new("N", "North"), Choice::new("S", "South")]);
        // 800·(1 + (1000/500)²) = 4000 N/m².
        assert_eq!(SNOW.ground_load(&"N".into(), 1000.0), Ok(4000.0));
        assert_eq!(SNOW.ground_load(&"S".into(), 100.0), Ok(400.0));
        assert_eq!(SNOW.ground_load(&"E".into(), 0.0), Err(Refusal::invalid("snow zone E")));
        let missing = SNOW.ground_load(&"S".into(), 101.0).expect_err("no divisor").to_string();
        assert!(missing.contains("zone S") && missing.contains("Test §1"), "{missing}");
        assert!(matches!(SNOW.ground_load(&"N".into(), 1001.0), Err(Refusal::OutOfRange { .. })));
    }

    #[test]
    fn the_two_ways_of_writing_the_rise_agree() {
        // 25 m/s, 1000 m, ks 0.4 and ka = 25·0.4/1000 = 0.01 1/s: 30 m/s at 1500 m in both.
        const ZONES: [WindZoneData; 2] = [
            WindZoneData { id: "a", name: "a", velocity: 25.0, reference_altitude: 1000.0, rise: WindRise::Ratio(0.4) },
            WindZoneData { id: "b", name: "b", velocity: 25.0, reference_altitude: 1000.0, rise: WindRise::Gradient(0.01) },
        ];
        let table = WindVelocityTable { zones: &ZONES, highest_altitude: 1500.0, clause: "Test §2" };
        for zone in ["a", "b"] {
            assert!((table.velocity(&zone.into(), 1500.0).expect("velocity") - 30.0).abs() < 1.0e-12);
            assert_eq!(table.velocity(&zone.into(), 1000.0), Ok(25.0));
        }
        assert_eq!(table.velocity(&"Zone1".into(), 0.0), Err(Refusal::invalid("wind zone Zone1")));
    }

    #[test]
    fn the_terrain_is_one_of_the_module() {
        let terrains = [WindTerrain { id: "sea", name: "Open sea", factor: 0.1, roughness: 1.0, least_height: 1.0 }];
        assert_eq!(wind_terrain_choices(&terrains), [Choice::new("sea", "Open sea")]);
        // 0.1²·ln 10·(7 + ln 10) = 0.2142 at 10 m.
        let input = WindInput { height: 10.0, exposure: "sea".into(), ..Default::default() };
        assert!((wind_exposure(&input, &terrains).expect("sea") - 0.214_200).abs() < 1.0e-5);
        assert_eq!(wind_exposure(&WindInput { height: 10.0, ..Default::default() }, &terrains), Err(Refusal::invalid("wind exposure category III")));
    }

    #[test]
    fn a_zone_is_written_as_its_name() {
        let zone: ChoiceId = serde_json::from_str("\"ZoneII\"").expect("saved zone");
        assert_eq!(zone, "ZoneII".into());
        assert_eq!(serde_json::to_string(&zone).expect("zone"), "\"ZoneII\"");
    }
}
