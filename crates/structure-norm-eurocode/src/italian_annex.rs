// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Italian annex of the Eurocodes, each edition as data. What its text does not give is refused by name.

use crate::{Eurocode, EurocodeNationalAnnex, ec5_effective_length_ratio, ec5_load_position_correction, eurocode_use_factors};
use bimopen_structure_norm_api::{
    ActionKind, ActionRules, Answer, CapacityDesignRules, Choice, ChoiceId, CombinationAction, CombinationRule, CombinationRules, CompositeRules,
    ConcreteFactors, ConcreteMemberRules, ConcreteRules, DeformationRules, DetailingRules, DurabilityRules, ExistingBuildingRules, FoundationRules,
    LateralForceRules, MasonryRules, MaterialRules, ModalMass, NonlinearRules, NormDescriptor, NormPlugin, PsiFactors, Refusal, SecondOrder, SeismicLimitState,
    SeismicRules, SlabRules, SnowGroundTable, SnowInput, SnowZoneData, SteelDesignRules, SteelFactors, SteelRules, TimberBeamScheme, TimberBracingParameters,
    TimberLoadPattern, TimberLoadPosition, TimberProduct, TimberRules, UsageClass, UseCategory, WindInput, WindRise, WindRoofRules, WindSide, WindTerrain,
    WindVelocityTable, WindZoneData, given_wind_coefficient, leading_action_factor, snow_exposure_factor, snow_shape_by_slope, wind_exposure, wind_friction,
    wind_net_pressure, wind_terrain_choices,
};

pub const EUROCODE_IT_ID: &str = "en.eurocode.it";
pub const EUROCODE_IT_DRAFT_ID: &str = "en.eurocode.it.draft-2024";

/// EN 1995-1-1 9.2.5.3(1), the same in both editions.
pub const EC5_IT_BRACING_PARAMETERS: TimberBracingParameters =
    TimberBracingParameters { ks: 4.0, kf1: 60.0, kf2: 80.0, kf3: 30.0, reference_span: 15.0, deflection_ratio: 500.0 };
pub const EC5_IT_GAMMA_LVL_PLYWOOD_OSB: f64 = 1.40;
pub const EC5_IT_VIBRATION_A: f64 = 1.0;
pub const EC5_IT_VIBRATION_B: f64 = 120.0;

/// EN 1991-1-4 4.3.2(1), the same in both editions.
const TERRAINS: [WindTerrain; 5] = [
    WindTerrain { id: "I", name: "Categoria di esposizione I", factor: 0.17, roughness: 0.01, least_height: 2.0 },
    WindTerrain { id: "II", name: "Categoria di esposizione II", factor: 0.19, roughness: 0.05, least_height: 4.0 },
    WindTerrain { id: "III", name: "Categoria di esposizione III", factor: 0.20, roughness: 0.10, least_height: 5.0 },
    WindTerrain { id: "IV", name: "Categoria di esposizione IV", factor: 0.22, roughness: 0.30, least_height: 8.0 },
    WindTerrain { id: "V", name: "Categoria di esposizione V", factor: 0.23, roughness: 0.70, least_height: 12.0 },
];
/// EN 1991-1-3 5.2(7) and 5.3.1(3), the same in both editions.
const SNOW_EXPOSURE: [f64; 3] = [0.9, 1.0, 1.1];
const SNOW_SHAPE: f64 = 0.8;
/// EN 1991-1-4 4.5(1), kg/m³.
const AIR_DENSITY: f64 = 1.25;

/// Shape and exponent of the probability factor up to a return period, in years.
#[derive(Clone, Copy, Debug)]
struct Probability {
    up_to: f64,
    shape: f64,
    exponent: f64,
}

#[derive(Debug)]
struct Edition {
    id: &'static str,
    name: &'static str,
    version: &'static str,
    actions: EurocodeNationalAnnex,
    snow: SnowGroundTable,
    snow_thermal: [f64; 2],
    snow_thermal_clause: &'static str,
    wind: WindVelocityTable,
    shortest_return: f64,
    probabilities: &'static [Probability],
    wind_coefficients: &'static str,
    /// φ of EN 1998-1 (4.2) for every category of use and storey, when the edition has one.
    storey_factor: Option<f64>,
}

/// EN 1990 Table A1.2(B), STR, with expression 6.10; prestress by EN 1992-1-1 2.4.2.2.
const IN_FORCE_ACTIONS: EurocodeNationalAnnex = EurocodeNationalAnnex {
    permanent_structural: (1.3, 1.0),
    permanent_non_structural: (1.5, 0.0),
    prestress: (1.0, 1.0),
    variable: (1.5, 0.0),
    seismic: (1.0, 1.0),
};

static IN_FORCE: Edition = Edition {
    id: EUROCODE_IT_ID,
    name: "Eurocodici NA Italia",
    version: "D.M. 31/07/2012",
    actions: IN_FORCE_ACTIONS,
    snow: SnowGroundTable {
        zones: &[
            SnowZoneData { id: "Alpine", name: "Zona I – Alpina", low: 1500.0, base: 1390.0, divisor: Some(728.0) },
            SnowZoneData { id: "Mediterranean", name: "Zona I – Mediterranea", low: 1500.0, base: 1350.0, divisor: Some(602.0) },
            SnowZoneData { id: "ZoneII", name: "Zona II", low: 1000.0, base: 850.0, divisor: Some(481.0) },
            SnowZoneData { id: "ZoneIII", name: "Zona III", low: 600.0, base: 510.0, divisor: Some(481.0) },
        ],
        low_altitude: 200.0,
        highest_altitude: 1500.0,
        clause: "EN 1991-1-3 4.1(1), Italian annex 2012",
    },
    snow_thermal: [1.0, 1.0],
    snow_thermal_clause: "EN 1991-1-3 5.2(8), Italian annex 2012",
    wind: WindVelocityTable {
        zones: &[
            WindZoneData { id: "Zone1", name: "Zona 1", velocity: 25.0, reference_altitude: 1000.0, rise: WindRise::Gradient(0.010) },
            WindZoneData { id: "Zone2", name: "Zona 2", velocity: 25.0, reference_altitude: 750.0, rise: WindRise::Gradient(0.015) },
            WindZoneData { id: "Zone3", name: "Zona 3", velocity: 27.0, reference_altitude: 500.0, rise: WindRise::Gradient(0.020) },
            WindZoneData { id: "Zone4", name: "Zona 4", velocity: 28.0, reference_altitude: 500.0, rise: WindRise::Gradient(0.020) },
            WindZoneData { id: "Zone5", name: "Zona 5", velocity: 28.0, reference_altitude: 750.0, rise: WindRise::Gradient(0.015) },
            WindZoneData { id: "Zone6", name: "Zona 6", velocity: 28.0, reference_altitude: 500.0, rise: WindRise::Gradient(0.020) },
            WindZoneData { id: "Zone7", name: "Zona 7", velocity: 28.0, reference_altitude: 1000.0, rise: WindRise::Gradient(0.015) },
            WindZoneData { id: "Zone8", name: "Zona 8", velocity: 30.0, reference_altitude: 1500.0, rise: WindRise::Gradient(0.010) },
            WindZoneData { id: "Zone9", name: "Zona 9", velocity: 31.0, reference_altitude: 500.0, rise: WindRise::Gradient(0.020) },
        ],
        highest_altitude: 1500.0,
        clause: "EN 1991-1-4 4.2(1), Italian annex 2012",
    },
    shortest_return: 5.0,
    probabilities: &[Probability { up_to: 50.0, shape: 0.2, exponent: 0.5 }, Probability { up_to: 1000.0, shape: 0.138, exponent: 1.0 }],
    wind_coefficients: "",
    storey_factor: None,
};

/// The divisors of the altitude in the snow load are missing in the text of the draft.
static DRAFT: Edition = Edition {
    id: EUROCODE_IT_DRAFT_ID,
    name: "Eurocodici NA Italia (bozza 2024)",
    version: "bozza 2024, non in vigore",
    actions: EurocodeNationalAnnex { permanent_non_structural: (1.5, 0.8), ..IN_FORCE_ACTIONS },
    snow: SnowGroundTable {
        zones: &[
            SnowZoneData { id: "Alpine", name: "Zona I – Alpina", low: 1500.0, base: 1390.0, divisor: None },
            SnowZoneData { id: "Mediterranean", name: "Zona I – Mediterranea", low: 1500.0, base: 1350.0, divisor: None },
            SnowZoneData { id: "ZoneII", name: "Zona II", low: 1000.0, base: 850.0, divisor: None },
            SnowZoneData { id: "ZoneIII", name: "Zona III", low: 600.0, base: 510.0, divisor: None },
        ],
        low_altitude: 200.0,
        highest_altitude: 1500.0,
        clause: "EN 1991-1-3 4.1(1), Italian annex, draft 2024",
    },
    // Below 1 only with more than 1.5 kN/m² on the ground, which the values of the draft up to 200 m never pass.
    snow_thermal: [1.0, 1.2],
    snow_thermal_clause: "EN 1991-1-3 5.2(8), Italian annex, draft 2024",
    wind: WindVelocityTable {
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
        clause: "EN 1991-1-4 4.2(1), Italian annex, draft 2024",
    },
    shortest_return: 1.0,
    probabilities: &[Probability { up_to: f64::INFINITY, shape: 0.2, exponent: 0.5 }],
    wind_coefficients: ", nor the global ones of Circolare 2019 §C3.3.8.1 that the draft also adopts",
    // EN 1998-1 4.2.4(2)P.
    storey_factor: Some(1.0),
};

/// The default is the edition in force.
#[derive(Clone, Copy, Debug)]
pub struct EurocodeItalianAnnex {
    edition: &'static Edition,
}

impl Default for EurocodeItalianAnnex {
    fn default() -> Self {
        Self { edition: &IN_FORCE }
    }
}

impl EurocodeItalianAnnex {
    /// The draft of 2024, not in force: only by choice.
    pub fn draft_2024() -> Self {
        Self { edition: &DRAFT }
    }

    /// EN 1991-1-4 (4.2), with the parameters of 4.2(2)P Note 5.
    fn probability_factor(&self, return_period: f64) -> Answer<f64> {
        let (shortest, longest) = (self.edition.shortest_return, self.edition.probabilities.last().map_or(0.0, |last| last.up_to));
        if !return_period.is_finite() || return_period <= 1.0 {
            return Err(Refusal::invalid("wind return period"));
        }
        let Some(probability) = self.edition.probabilities.iter().find(|probability| return_period <= probability.up_to && return_period >= shortest) else {
            return Err(Refusal::out_of_range("wind return period", return_period, [shortest, longest], self.edition.wind.clause));
        };
        let term = |exceeded: f64| 1.0 - probability.shape * (-(1.0 - exceeded).ln()).ln();
        Ok((term(1.0 / return_period) / term(0.02)).powf(probability.exponent))
    }

    fn peak_pressure(&self, input: &WindInput) -> Answer<f64> {
        Ok(self.wind_kinetic_pressure(input)? * self.wind_exposure_coefficient(input)?)
    }

    fn missing_coefficient(&self, side: WindSide) -> Refusal {
        let source = match side {
            WindSide::Roof | WindSide::RoofWindward => "Table 7.2, flat roofs",
            WindSide::Pitch(_) => "Tables 7.3 to 7.5, sloping roofs",
            WindSide::Canopy(_) => "7.3, canopy roofs",
            WindSide::Vault(_) => "Figure 7.11, vaulted roofs",
            WindSide::Dome(_) => "Figure 7.12, domes",
            WindSide::Round(_) => "7.9, circular cylinders",
            WindSide::None | WindSide::Windward | WindSide::Leeward | WindSide::Parallel => "Table 7.1, vertical walls",
        };
        Refusal::not_covered(format!("this module does not have the wind pressure coefficients of EN 1991-1-4 {source}{}", self.edition.wind_coefficients))
    }
}

impl NormPlugin for EurocodeItalianAnnex {
    fn descriptor(&self) -> NormDescriptor {
        NormDescriptor::new(self.edition.id, self.edition.name, "IT", self.edition.version)
    }
}

impl CombinationRules for EurocodeItalianAnnex {
    fn combination_action(&self, case: usize, kind: ActionKind, psi: PsiFactors) -> Answer<CombinationAction> {
        Ok(self.edition.actions.action(case, kind, psi))
    }

    /// Both editions have the recommended Table A1.1.
    fn use_category_factors(&self, category: UseCategory) -> Answer<PsiFactors> {
        Ok(eurocode_use_factors(category))
    }

    fn action_factor(&self, action: &CombinationAction, rule: CombinationRule, leading: bool) -> Answer<f64> {
        // EN 1990 A1.3.2, both editions: the quasi-permanent value of the leading action beside an accidental or a seismic one.
        Ok(leading_action_factor(action, rule, leading))
    }

    fn allows_custom_partial_factors(&self) -> bool {
        true
    }
}

impl ActionRules for EurocodeItalianAnnex {
    fn snow_zones(&self) -> Vec<Choice> {
        self.edition.snow.zones()
    }

    fn wind_zones(&self) -> Vec<Choice> {
        self.edition.wind.zones()
    }

    fn wind_terrains(&self) -> Vec<Choice> {
        wind_terrain_choices(&TERRAINS)
    }

    fn snow_ground_load(&self, zone: &ChoiceId, altitude: f64) -> Answer<f64> {
        self.edition.snow.ground_load(zone, altitude)
    }

    fn snow_shape_coefficient(&self, input: &SnowInput) -> Answer<f64> {
        snow_shape_by_slope(input, SNOW_SHAPE)
    }

    fn snow_pressure(&self, input: &SnowInput) -> Answer<f64> {
        let [low, high] = self.edition.snow_thermal;
        if !input.thermal_coefficient.is_finite() || input.thermal_coefficient <= 0.0 {
            return Err(Refusal::invalid("snow thermal coefficient"));
        }
        if !(low..=high).contains(&input.thermal_coefficient) {
            return Err(Refusal::out_of_range("snow thermal coefficient", input.thermal_coefficient, [low, high], self.edition.snow_thermal_clause));
        }
        let exposure = snow_exposure_factor(input.exposure, SNOW_EXPOSURE);
        Ok(self.snow_ground_load(&input.zone, input.altitude)? * self.snow_shape_coefficient(input)? * exposure * input.thermal_coefficient)
    }

    fn wind_reference_velocity(&self, input: &WindInput) -> Answer<f64> {
        Ok(self.edition.wind.velocity(&input.zone, input.altitude)? * self.probability_factor(input.return_period)?)
    }

    fn wind_kinetic_pressure(&self, input: &WindInput) -> Answer<f64> {
        Ok(0.5 * AIR_DENSITY * self.wind_reference_velocity(input)?.powi(2))
    }

    /// EN 1991-1-4 (4.3) to (4.5), (4.7) and (4.8), with kl = 1.
    fn wind_exposure_coefficient(&self, input: &WindInput) -> Answer<f64> {
        wind_exposure(input, &TERRAINS)
    }

    fn wind_normal_pressure(&self, input: &WindInput, side: WindSide) -> Answer<f64> {
        let external = || given_wind_coefficient(input, side).ok_or_else(|| self.missing_coefficient(side));
        wind_net_pressure(input, side, input.height, external, |height| self.peak_pressure(&WindInput { height, ..input.clone() }))
    }

    fn wind_internal_coefficients(&self, _: &WindInput) -> Answer<Vec<f64>> {
        Err(Refusal::not_covered("this module does not have the internal pressure coefficients of EN 1991-1-4 7.2.9"))
    }

    fn wind_round_internal_coefficients(&self, input: &WindInput, _: f64) -> Answer<Vec<f64>> {
        self.wind_internal_coefficients(input)
    }

    fn wind_tangential_pressure(&self, input: &WindInput) -> Answer<f64> {
        wind_friction(input, || self.peak_pressure(input))
    }
}

impl SeismicRules for EurocodeItalianAnnex {
    fn strength_due(&self, usage: UsageClass, limit_state: SeismicLimitState) -> Answer<bool> {
        Eurocode::default().strength_due(usage, limit_state)
    }

    fn directional_share(&self) -> Answer<f64> {
        Eurocode::default().directional_share()
    }

    fn accidental_eccentricity(&self, irregular_infills: bool) -> Answer<f64> {
        Eurocode::default().accidental_eccentricity(irregular_infills)
    }

    fn seismic_mass_factor(&self, action: &CombinationAction) -> Answer<f64> {
        // The φ of the project comes before that of the edition.
        Eurocode::default().seismic_mass_factor(&CombinationAction { storey_factor: action.storey_factor.or(self.edition.storey_factor), ..*action })
    }

    fn elevation_regularity_factor(&self, regular: bool, _: bool) -> Answer<f64> {
        Eurocode::default().elevation_regularity_factor(regular, false)
    }

    fn modal_mass(&self) -> Answer<ModalMass> {
        Eurocode::default().modal_mass()
    }

    fn admits_lateral_forces(&self, period: f64, corners: [f64; 2], regular: bool) -> Answer<bool> {
        Eurocode::default().admits_lateral_forces(period, corners, regular)
    }

    fn approximate_period(&self, displacement: f64) -> Answer<f64> {
        Eurocode::default().approximate_period(displacement)
    }

    fn second_order(&self, theta: f64) -> Answer<SecondOrder> {
        Eurocode::default().second_order(theta)
    }

    fn displacement_ductility(&self, behaviour_factor: f64, period: f64, corner_period: f64) -> Answer<f64> {
        Eurocode::default().displacement_ductility(behaviour_factor, period, corner_period)
    }

    fn static_seismic_lambda(&self, period: f64, characteristic_period: Option<f64>, levels: usize) -> Answer<f64> {
        Eurocode::default().static_seismic_lambda(period, characteristic_period, levels)
    }
}

impl CapacityDesignRules for EurocodeItalianAnnex {}
impl CompositeRules for EurocodeItalianAnnex {}
impl SlabRules for EurocodeItalianAnnex {}
impl MasonryRules for EurocodeItalianAnnex {}
impl SteelRules for EurocodeItalianAnnex {}
impl SteelDesignRules for EurocodeItalianAnnex {}
impl DeformationRules for EurocodeItalianAnnex {}

/// The same in both editions; the strength classes are not in their texts.
impl MaterialRules for EurocodeItalianAnnex {
    /// EN 1993-1-1 6.1(1) note 2B, buildings.
    fn steel_factors(&self) -> Answer<SteelFactors> {
        Ok(SteelFactors { section: 1.05, stability: 1.05, fracture: 1.25 })
    }

    /// EN 1992-1-1 2.4.2.4(1), persistent and transient situations.
    fn concrete_factors(&self) -> Answer<ConcreteFactors> {
        Ok(ConcreteFactors { concrete: 1.5, rebar: 1.15 })
    }

    /// EN 1995-1-1 2.4.1(1)P, fundamental combinations.
    fn timber_factor(&self, product: TimberProduct) -> Answer<f64> {
        Ok(match product {
            TimberProduct::Solid => 1.50,
            TimberProduct::GluedLaminated => 1.45,
        })
    }
}

impl ConcreteRules for EurocodeItalianAnnex {}
impl ConcreteMemberRules for EurocodeItalianAnnex {}
impl DetailingRules for EurocodeItalianAnnex {}
impl DurabilityRules for EurocodeItalianAnnex {}
impl FoundationRules for EurocodeItalianAnnex {}
impl NonlinearRules for EurocodeItalianAnnex {}
impl LateralForceRules for EurocodeItalianAnnex {
    fn lateral_force_shape(&self, height: f64) -> Answer<f64> {
        Eurocode::default().lateral_force_shape(height)
    }
}

impl WindRoofRules for EurocodeItalianAnnex {}
impl TimberRules for EurocodeItalianAnnex {
    fn timber_bracing_parameters(&self) -> Answer<TimberBracingParameters> {
        Ok(EC5_IT_BRACING_PARAMETERS)
    }

    fn timber_effective_length_ratio(&self, scheme: TimberBeamScheme, pattern: TimberLoadPattern) -> Answer<f64> {
        ec5_effective_length_ratio(scheme, pattern)
    }

    fn timber_load_position_correction(&self, scheme: TimberBeamScheme, position: TimberLoadPosition) -> Answer<f64> {
        ec5_load_position_correction(scheme, position)
    }
}

impl ExistingBuildingRules for EurocodeItalianAnnex {}

#[cfg(test)]
mod tests {
    use super::*;
    use bimopen_structure_norm_api::{RoofShape, SnowExposure, WindDome};

    fn close(found: Answer<f64>, expected: f64) {
        let found = found.expect("value");
        assert!((found - expected).abs() <= 1.0e-5 * expected.abs(), "{found} instead of {expected}");
    }

    #[test]
    fn the_edition_in_force_is_the_default_and_the_draft_says_so() {
        let (current, draft) = (EurocodeItalianAnnex::default().descriptor(), EurocodeItalianAnnex::draft_2024().descriptor());
        assert_eq!((current.id.as_str(), current.version.as_str()), ("en.eurocode.it", "D.M. 31/07/2012"));
        assert_ne!(current.id, draft.id);
        assert!(draft.name.contains("bozza") && draft.version.contains("non in vigore"));
    }

    #[test]
    fn partial_factors_are_those_of_the_annex() {
        for (annex, favourable) in [(EurocodeItalianAnnex::default(), 0.0), (EurocodeItalianAnnex::draft_2024(), 0.8)] {
            for (kind, expected) in [
                (ActionKind::PermanentStructural, (1.3, 1.0)),
                (ActionKind::PermanentNonStructural, (1.5, favourable)),
                (ActionKind::Prestress, (1.0, 1.0)),
                (ActionKind::Variable, (1.5, 0.0)),
                (ActionKind::Seismic, (1.0, 1.0)),
                (ActionKind::Accidental, (1.0, 1.0)),
            ] {
                let action = annex.combination_action(0, kind, PsiFactors::default()).expect("action");
                assert_eq!((action.gamma_unfavourable, action.gamma_favourable), expected, "{kind:?}");
            }
        }
    }

    #[test]
    fn the_draft_alone_has_a_storey_factor_of_its_own() {
        let action = CombinationAction::explicit(0, ActionKind::Variable, eurocode_use_factors(UseCategory::A), 1.0, 1.0);
        let (current, draft) = (EurocodeItalianAnnex::default(), EurocodeItalianAnnex::draft_2024());
        assert!(matches!(current.seismic_mass_factor(&action), Err(Refusal::MissingDatum { .. })));
        // ψE = 1.00·0.3, and the φ of the project before it.
        assert_eq!(draft.seismic_mass_factor(&action), Ok(0.3));
        let given = CombinationAction { storey_factor: Some(0.5), ..action };
        assert_eq!((current.seismic_mass_factor(&given), draft.seismic_mass_factor(&given)), (Ok(0.15), Ok(0.15)));
        assert!(matches!(draft.seismic_mass_factor(&CombinationAction { storey_factor: Some(1.1), ..action }), Err(Refusal::InvalidDatum { .. })));
    }

    #[test]
    fn snow_by_hand() {
        let (current, draft) = (EurocodeItalianAnnex::default(), EurocodeItalianAnnex::draft_2024());
        // Up to 200 m, then 1390·(1 + (800/728)²) = 3068.54; 1350·(1 + (600/602)²) = 2691.04;
        // 850·(1 + (481/481)²) = 1700; 510·(1 + (1500/481)²) = 5469.78 N/m².
        for (zone, low, altitude, high) in [
            ("Alpine", 1500.0, 800.0, 3068.54),
            ("Mediterranean", 1500.0, 600.0, 2691.04),
            ("ZoneII", 1000.0, 481.0, 1700.0),
            ("ZoneIII", 600.0, 1500.0, 5469.78),
        ] {
            assert_eq!(current.snow_ground_load(&zone.into(), 200.0), Ok(low));
            assert_eq!(draft.snow_ground_load(&zone.into(), 200.0), Ok(low));
            close(current.snow_ground_load(&zone.into(), altitude), high);
            let refusal = draft.snow_ground_load(&zone.into(), altitude).expect_err("missing divisor").to_string();
            assert!(refusal.contains("altitude term") && refusal.contains(zone) && refusal.contains("draft 2024"), "{refusal}");
        }
        assert!(matches!(current.snow_ground_load(&"ZoneII".into(), 1501.0), Err(Refusal::OutOfRange { .. })));
        assert_eq!(current.snow_ground_load(&"DE-2".into(), 0.0), Err(Refusal::invalid("snow zone DE-2")));
        // Zone II at sea level, 45° swept by the wind: 1000·0.4·0.9 = 360; flat and sheltered: 1000·0.8·1.1 = 880 N/m².
        let pitch = SnowInput { shape: RoofShape::SingleSlope, slope_degrees: 45.0, exposure: SnowExposure::Windswept, ..Default::default() };
        close(current.snow_pressure(&pitch), 360.0);
        close(draft.snow_pressure(&SnowInput { exposure: SnowExposure::Sheltered, ..Default::default() }), 880.0);
        // A cold store: 1000·0.8·1.2 = 960 N/m² by the draft; the edition in force has only 1.
        let cold = SnowInput { thermal_coefficient: 1.2, ..Default::default() };
        close(draft.snow_pressure(&cold), 960.0);
        assert!(matches!(current.snow_pressure(&cold), Err(Refusal::OutOfRange { .. })));
        let warm = SnowInput { thermal_coefficient: 0.9, ..Default::default() };
        assert!(current.snow_pressure(&warm).is_err() && draft.snow_pressure(&warm).is_err());
    }

    #[test]
    fn wind_velocity_by_hand() {
        let (current, draft) = (EurocodeItalianAnnex::default(), EurocodeItalianAnnex::draft_2024());
        // At 1500 m: v + ka·(1500 − a0) in force, v·(1 + ks·(1500/a0 − 1)) in the draft.
        for (zone, sea, in_force, drafted) in [
            ("Zone1", 25.0, 30.0, 30.0),
            ("Zone2", 25.0, 36.25, 36.25),
            ("Zone3", 27.0, 47.0, 46.98),
            ("Zone4", 28.0, 48.0, 48.16),
            ("Zone5", 28.0, 39.25, 39.2),
            ("Zone6", 28.0, 48.0, 48.16),
            ("Zone7", 28.0, 35.5, 35.56),
            ("Zone8", 30.0, 30.0, 30.0),
            ("Zone9", 31.0, 51.0, 50.84),
        ] {
            let low = WindInput { zone: zone.into(), ..Default::default() };
            let high = WindInput { altitude: 1500.0, ..low.clone() };
            for (annex, expected) in [(current, in_force), (draft, drafted)] {
                close(annex.wind_reference_velocity(&low), sea);
                close(annex.wind_reference_velocity(&high), expected);
            }
        }
        // cprob = ((1 − K·ln(−ln(1 − p)))/(1 − K·ln(−ln 0.98)))^n: 10 years, (1.450073/1.780388)^0.5 = 0.902480;
        // 500 years, 1.857478/1.538468 = 1.207356 in force and (2.242721/1.780388)^0.5 = 1.122356 in the draft.
        let years = |return_period| WindInput { return_period, ..Default::default() };
        close(current.wind_reference_velocity(&years(10.0)), 25.0 * 0.902480);
        close(draft.wind_reference_velocity(&years(10.0)), 25.0 * 0.902480);
        close(current.wind_reference_velocity(&years(500.0)), 25.0 * 1.207356);
        close(draft.wind_reference_velocity(&years(500.0)), 25.0 * 1.122356);
        for outside in [4.0, 1001.0] {
            assert!(matches!(current.wind_reference_velocity(&years(outside)), Err(Refusal::OutOfRange { .. })));
        }
        assert_eq!(draft.wind_reference_velocity(&years(1.0)), Err(Refusal::invalid("wind return period")));
    }

    #[test]
    fn wind_pressure_takes_only_given_coefficients() {
        // Zone 1 at sea level: qb = 0.625·25² = 390.625 Pa; category III at 10 m: ce = 0.2²·ln 100·(7 + ln 100) = 2.137751;
        // qp = 835.0590 Pa; 0.8·qp = 668.0472, with −0.3 inside 1.1·qp = 918.5649, friction 0.02·qp = 16.70118.
        let input = WindInput { height: 10.0, windward_pressure_coefficient: Some(0.8), friction_coefficient: 0.02, ..Default::default() };
        let inside = WindInput { internal_pressure_coefficient: Some(-0.3), ..input.clone() };
        let dome = WindDome { place: 0.0, rise: 5.0, diameter: 20.0 };
        for annex in [EurocodeItalianAnnex::default(), EurocodeItalianAnnex::draft_2024()] {
            close(annex.wind_normal_pressure(&input, WindSide::Windward), 668.0472);
            close(annex.wind_normal_pressure(&inside, WindSide::Windward), 918.5649);
            close(annex.wind_tangential_pressure(&input), 16.70118);
            assert_eq!(annex.wind_normal_pressure(&input, WindSide::None), Ok(0.0));
            for (side, source) in [(WindSide::Leeward, "Table 7.1"), (WindSide::Roof, "Table 7.2"), (WindSide::Dome(dome), "Figure 7.12")] {
                let refusal = annex.wind_normal_pressure(&input, side).expect_err("no table").to_string();
                assert!(refusal.contains(source), "{refusal}");
            }
            for internal in [annex.wind_internal_coefficients(&input), annex.wind_round_internal_coefficients(&input, 10.0)] {
                assert!(internal.expect_err("no table").to_string().contains("7.2.9"));
            }
        }
    }

    #[test]
    fn ec5_italian_bracing_ndp_match_the_official_annex_and_test_vectors() {
        for annex in [EurocodeItalianAnnex::default(), EurocodeItalianAnnex::draft_2024()] {
            let parameters = annex.timber_bracing_parameters().expect("Italian NDP");
            assert_eq!(parameters, TimberBracingParameters { ks: 4.0, kf1: 60.0, kf2: 80.0, kf3: 30.0, reference_span: 15.0, deflection_ratio: 500.0 });
            let long = bimopen_structure_norm_api::timber_bracing_system(20.0, 8, 120_000.0, parameters).expect("20 m system");
            assert!((long.span_factor - 0.866_025_404).abs() < 1.0e-9);
            assert!((long.equivalent_load - 1_385.640_646).abs() < 1.0e-6);
            assert_eq!(long.deflection_limit, 0.040);
            let short = bimopen_structure_norm_api::timber_bracing_system(12.0, 5, 90_000.0, parameters).expect("12 m system");
            assert_eq!(short.span_factor, 1.0);
            assert_eq!(short.equivalent_load, 1_250.0);
            assert_eq!(short.deflection_limit, 0.024);
        }
        assert_eq!(EC5_IT_GAMMA_LVL_PLYWOOD_OSB, 1.40);
        assert_eq!((EC5_IT_VIBRATION_A, EC5_IT_VIBRATION_B), (1.0, 120.0));
    }
}
