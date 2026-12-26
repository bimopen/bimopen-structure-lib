// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Eurocode combination and equivalent-static seismic rules with national annex data.

use bimopen_structure_norm_api::{
    ActionKind, ActionRules, Answer, CapacityProtected, ChoiceId, CombinationAction, CombinationRule, CombinationRules, CompositeRules, ConcreteMemberRules,
    ConcreteRules, DeformationRules, DetailingRules, DurabilityRules, ExistingBuildingRules, FoundationRules, LateralForceRules, MasonryRules, MaterialRules,
    ModalMass, NonlinearRules, NormDescriptor, NormPlugin, PsiFactors, Refusal, SecondOrder, SecondOrderLevel, SeismicLimitState, SeismicRules, SlabRules,
    SteelDesignRules, SteelRules, TimberBeamScheme, TimberLoadPattern, TimberLoadPosition, TimberRules, UsageClass, UseCategory, WindRoofRules,
    leading_action_factor,
};

mod italian_annex;
mod steel_capacity;

pub use italian_annex::{
    EC5_IT_BRACING_PARAMETERS, EC5_IT_GAMMA_LVL_PLYWOOD_OSB, EC5_IT_VIBRATION_A, EC5_IT_VIBRATION_B, EUROCODE_IT_DRAFT_ID, EUROCODE_IT_ID, EurocodeItalianAnnex,
};

pub const EUROCODE_ID: &str = "en.eurocode";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EurocodeNationalAnnex {
    pub permanent_structural: (f64, f64),
    pub permanent_non_structural: (f64, f64),
    pub prestress: (f64, f64),
    pub variable: (f64, f64),
    pub seismic: (f64, f64),
}

impl EurocodeNationalAnnex {
    pub const RECOMMENDED: Self =
        Self { permanent_structural: (1.35, 1.0), permanent_non_structural: (1.35, 1.0), prestress: (1.0, 1.0), variable: (1.5, 0.0), seismic: (1.0, 1.0) };

    fn factors(self, kind: ActionKind) -> (f64, f64) {
        match kind {
            ActionKind::PermanentStructural => self.permanent_structural,
            ActionKind::PermanentNonStructural => self.permanent_non_structural,
            ActionKind::Prestress => self.prestress,
            ActionKind::Variable => self.variable,
            ActionKind::Seismic => self.seismic,
            ActionKind::Accidental => (1.0, 1.0),
        }
    }

    fn action(self, case: usize, kind: ActionKind, psi: PsiFactors) -> CombinationAction {
        let (gamma_unfavourable, gamma_favourable) = self.factors(kind);
        CombinationAction::explicit(case, kind, psi, gamma_unfavourable, gamma_favourable)
    }
}

impl Default for EurocodeNationalAnnex {
    fn default() -> Self {
        Self::RECOMMENDED
    }
}

#[derive(Clone, Debug)]
pub struct Eurocode {
    descriptor: NormDescriptor,
    annex: EurocodeNationalAnnex,
}

impl Eurocode {
    pub fn with_annex(descriptor: NormDescriptor, annex: EurocodeNationalAnnex) -> Self {
        Self { descriptor, annex }
    }

    pub fn annex(&self) -> EurocodeNationalAnnex {
        self.annex
    }
}

impl Default for Eurocode {
    fn default() -> Self {
        Self { descriptor: NormDescriptor::new(EUROCODE_ID, "Eurocodici", "EU", "EN 1990/1998"), annex: EurocodeNationalAnnex::RECOMMENDED }
    }
}

impl NormPlugin for Eurocode {
    fn descriptor(&self) -> NormDescriptor {
        self.descriptor.clone()
    }
}

impl CombinationRules for Eurocode {
    fn combination_action(&self, case: usize, kind: ActionKind, psi: PsiFactors) -> Answer<CombinationAction> {
        Ok(self.annex.action(case, kind, psi))
    }

    fn use_category_factors(&self, category: UseCategory) -> Answer<PsiFactors> {
        Ok(eurocode_use_factors(category))
    }

    fn action_factor(&self, action: &CombinationAction, rule: CombinationRule, leading: bool) -> Answer<f64> {
        // EN 1990 Table A1.3: ψ1 or ψ2 for the leading action is a choice of each country.
        if leading && rule == CombinationRule::Accidental && action.kind == ActionKind::Variable && action.psi.psi1 != action.psi.psi2 {
            return Err(Refusal::not_covered("leading variable action beside an accidental one, a national choice of EN 1990 A1.3.2"));
        }
        Ok(leading_action_factor(action, rule, leading))
    }

    fn allows_custom_partial_factors(&self) -> bool {
        true
    }
}

impl SeismicRules for Eurocode {
    /// EN 1998-1 (4.29), for steel; concrete has its own in section 5.
    fn overstrength_factor(&self, protected: CapacityProtected, _: &ChoiceId) -> Answer<f64> {
        match protected {
            CapacityProtected::SteelColumnBending => Ok(1.3),
            CapacityProtected::MasonryWallShear => Err(Refusal::not_covered("overstrength factors of reinforced masonry")),
            _ => Err(Refusal::not_covered("overstrength factors of the capacity design of concrete")),
        }
    }

    fn directional_share(&self) -> Answer<f64> {
        // EN 1998-1 (4.18)-(4.22).
        Ok(0.3)
    }

    fn accidental_eccentricity(&self, irregular_infills: bool) -> Answer<f64> {
        // EN 1998-1 (4.3), twice for the infills of §4.3.6.3.1(4), severe irregularities excluded.
        Ok(if irregular_infills { 0.10 } else { 0.05 })
    }

    fn seismic_mass_factor(&self, action: &CombinationAction) -> Answer<f64> {
        // EN 1998-1 (3.17): ΣGk,j + ΣψE,i·Qk,i, with ψE = φ·ψ2 (4.2).
        match action.kind {
            ActionKind::PermanentStructural | ActionKind::PermanentNonStructural => Ok(1.0),
            ActionKind::Variable if action.psi.psi2 > 0.0 => match action.storey_factor {
                Some(factor) if factor > 0.0 && factor <= 1.0 => Ok(factor * action.psi.psi2),
                Some(_) => Err(Refusal::invalid("φ of EN 1998-1 table 4.2")),
                None => Err(Refusal::missing("φ of EN 1998-1 table 4.2, by category of use and storey")),
            },
            ActionKind::Variable | ActionKind::Prestress | ActionKind::Seismic | ActionKind::Accidental => Ok(0.0),
        }
    }

    fn elevation_regularity_factor(&self, regular: bool, _: bool) -> Answer<f64> {
        // EN 1998-1 §4.2.3.1(7).
        Ok(if regular { 1.0 } else { 0.8 })
    }

    /// EN 1998-1 §4.4.2.1(1) and §4.4.3.1: resistance at the ultimate limit state, drifts alone at the damage limitation.
    fn strength_due(&self, usage: UsageClass, limit_state: SeismicLimitState) -> Answer<bool> {
        match limit_state {
            SeismicLimitState::LifeSafety => Ok(true),
            SeismicLimitState::Damage if usage == UsageClass::IV => {
                Err(Refusal::not_covered("further checks at the damage limitation of the buildings for civil protection"))
            }
            SeismicLimitState::Damage => Ok(false),
            SeismicLimitState::Operational | SeismicLimitState::Collapse => Err(Refusal::not_covered("operational and near collapse limit states")),
        }
    }

    /// EN 1998-1 §4.3.3.3.1(3): 90 % of the mass is enough.
    fn modal_mass(&self) -> Answer<ModalMass> {
        Ok(ModalMass { total: 0.90, mode: None })
    }

    /// EN 1998-1 (4.4).
    fn admits_lateral_forces(&self, period: f64, [tc, _]: [f64; 2], regular: bool) -> Answer<bool> {
        Ok(regular && period <= (4.0 * tc).min(2.0))
    }

    /// EN 1998-1 (4.9).
    fn approximate_period(&self, displacement: f64) -> Answer<f64> {
        Ok(2.0 * displacement.sqrt())
    }

    /// EN 1998-1 §4.4.2.2(2)–(4). Above 0.3 the factor stops there.
    fn second_order(&self, theta: f64) -> Answer<SecondOrder> {
        let level = if theta > 0.3 {
            SecondOrderLevel::NotAdmitted
        } else if theta > 0.2 {
            SecondOrderLevel::Nonlinear
        } else if theta > 0.1 {
            SecondOrderLevel::Amplified
        } else {
            return Ok(SecondOrder { level: SecondOrderLevel::Neglected, amplification: 1.0 });
        };
        Ok(SecondOrder { level, amplification: 1.0 / (1.0 - theta.min(0.3)) })
    }

    /// EN 1998-1 (4.23): qd = q; below TC, where its note has qd above q, the relation (B.10), within three times q.
    fn displacement_ductility(&self, behaviour_factor: f64, period: f64, corner_period: f64) -> Answer<f64> {
        Ok(if period >= corner_period { behaviour_factor } else { (1.0 + (behaviour_factor - 1.0) * corner_period / period).min(3.0 * behaviour_factor) })
    }

    /// Between (4.23) and the three times q of (B.10), the period not being known; §4.4.3 has a rule of its own for the drifts at the damage limitation.
    fn displacement_ductility_range(&self, limit_state: SeismicLimitState, behaviour: [f64; 2]) -> Answer<[f64; 2]> {
        match limit_state {
            SeismicLimitState::LifeSafety => Ok([behaviour[0].min(behaviour[1]), 3.0 * behaviour[0].max(behaviour[1])]),
            _ => Err(Refusal::not_covered("displacements from the design spectrum, but for the design earthquake")),
        }
    }

    fn static_seismic_lambda(&self, period: f64, characteristic_period: Option<f64>, levels: usize) -> Answer<f64> {
        // EN 1998-1 §4.3.3.2.2(1): λ = 0.85 if T1 ≤ 2·TC and the building has more than two storeys.
        Ok(if characteristic_period.is_some_and(|characteristic| period <= 2.0 * characteristic) && levels >= 3 { 0.85 } else { 1.0 })
    }
}

impl CompositeRules for Eurocode {}
impl SlabRules for Eurocode {}
impl MasonryRules for Eurocode {}
impl SteelRules for Eurocode {}
impl SteelDesignRules for Eurocode {}
impl DeformationRules for Eurocode {}
/// The partial factors are national and the classes are in texts that this module does not have.
impl MaterialRules for Eurocode {}

impl ConcreteRules for Eurocode {}
impl ConcreteMemberRules for Eurocode {}
impl DetailingRules for Eurocode {}
impl DurabilityRules for Eurocode {}
impl FoundationRules for Eurocode {}
impl NonlinearRules for Eurocode {}
/// EN 1998-1 (4.11).
impl LateralForceRules for Eurocode {
    fn lateral_force_shape(&self, height: f64) -> Answer<f64> {
        Ok(height)
    }
}

impl WindRoofRules for Eurocode {}
impl TimberRules for Eurocode {
    fn timber_effective_length_ratio(&self, scheme: TimberBeamScheme, pattern: TimberLoadPattern) -> Answer<f64> {
        ec5_effective_length_ratio(scheme, pattern)
    }

    fn timber_load_position_correction(&self, scheme: TimberBeamScheme, position: TimberLoadPosition) -> Answer<f64> {
        ec5_load_position_correction(scheme, position)
    }
}

impl ActionRules for Eurocode {}
impl ExistingBuildingRules for Eurocode {}

fn ec5_effective_length_ratio(scheme: TimberBeamScheme, pattern: TimberLoadPattern) -> Answer<f64> {
    match (scheme, pattern) {
        (TimberBeamScheme::SimplySupported, TimberLoadPattern::ConstantMoment) => Ok(1.0),
        (TimberBeamScheme::SimplySupported, TimberLoadPattern::UniformLoad) => Ok(0.9),
        (TimberBeamScheme::SimplySupported, TimberLoadPattern::MidspanPointLoad) => Ok(0.8),
        (TimberBeamScheme::Cantilever, TimberLoadPattern::UniformLoad) => Ok(0.5),
        (TimberBeamScheme::Cantilever, TimberLoadPattern::FreeEndPointLoad) => Ok(0.8),
        _ => Err(Refusal::not_covered("effective length of a timber beam")),
    }
}

fn ec5_load_position_correction(scheme: TimberBeamScheme, position: TimberLoadPosition) -> Answer<f64> {
    let _ = scheme;
    Ok(match position {
        TimberLoadPosition::Centroid => 0.0,
        TimberLoadPosition::CompressionEdge => 2.0,
        TimberLoadPosition::TensionEdge => -0.5,
    })
}

pub fn eurocode_use_factors(category: UseCategory) -> PsiFactors {
    let (psi0, psi1, psi2) = match category {
        UseCategory::A | UseCategory::B => (0.7, 0.5, 0.3),
        UseCategory::C | UseCategory::D | UseCategory::F => (0.7, 0.7, 0.6),
        UseCategory::E => (1.0, 0.9, 0.8),
        UseCategory::G => (0.7, 0.5, 0.3),
        UseCategory::H => (0.0, 0.0, 0.0),
        UseCategory::Wind => (0.6, 0.2, 0.0),
        UseCategory::SnowLow => (0.5, 0.2, 0.0),
        UseCategory::SnowHigh => (0.7, 0.5, 0.2),
        UseCategory::Thermal => (0.6, 0.5, 0.0),
    };
    PsiFactors { psi0, psi1, psi2 }
}

pub fn eurocode_action(case: usize, kind: ActionKind, psi: PsiFactors) -> Answer<CombinationAction> {
    Eurocode::default().combination_action(case, kind, psi)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bimopen_structure_norm_api::{SnowInput, WindInput, WindSide};

    #[test]
    fn recommended_annex_matches_the_previous_bench_dataset() {
        for (kind, unfavourable, favourable) in [
            (ActionKind::PermanentStructural, 1.35, 1.0),
            (ActionKind::PermanentNonStructural, 1.35, 1.0),
            (ActionKind::Prestress, 1.0, 1.0),
            (ActionKind::Variable, 1.5, 0.0),
            (ActionKind::Seismic, 1.0, 1.0),
            (ActionKind::Accidental, 1.0, 1.0),
        ] {
            let action = eurocode_action(4, kind, eurocode_use_factors(UseCategory::Wind)).expect("action");
            assert_eq!((action.gamma_unfavourable, action.gamma_favourable), (unfavourable, favourable));
        }
    }

    #[test]
    fn national_annex_overrides_every_action_family() {
        let annex = EurocodeNationalAnnex {
            permanent_structural: (1.2, 0.9),
            permanent_non_structural: (1.25, 0.85),
            prestress: (1.05, 0.95),
            variable: (1.4, 0.1),
            seismic: (1.1, 1.0),
        };
        let plugin = Eurocode::with_annex(NormDescriptor::new("en.test-annex", "Test annex", "XX", "1"), annex);
        for kind in [
            ActionKind::PermanentStructural,
            ActionKind::PermanentNonStructural,
            ActionKind::Prestress,
            ActionKind::Variable,
            ActionKind::Seismic,
            ActionKind::Accidental,
        ] {
            let action = plugin.combination_action(0, kind, PsiFactors::default()).expect("action");
            assert_eq!((action.gamma_unfavourable, action.gamma_favourable), annex.factors(kind));
        }
    }

    #[test]
    fn use_categories_match_the_eurocode_recommended_table() {
        for (category, expected) in [
            (UseCategory::A, (0.7, 0.5, 0.3)),
            (UseCategory::B, (0.7, 0.5, 0.3)),
            (UseCategory::C, (0.7, 0.7, 0.6)),
            (UseCategory::D, (0.7, 0.7, 0.6)),
            (UseCategory::E, (1.0, 0.9, 0.8)),
            (UseCategory::F, (0.7, 0.7, 0.6)),
            (UseCategory::G, (0.7, 0.5, 0.3)),
            (UseCategory::H, (0.0, 0.0, 0.0)),
            (UseCategory::Wind, (0.6, 0.2, 0.0)),
            (UseCategory::SnowLow, (0.5, 0.2, 0.0)),
            (UseCategory::SnowHigh, (0.7, 0.5, 0.2)),
            (UseCategory::Thermal, (0.6, 0.5, 0.0)),
        ] {
            let factors = Eurocode::default().use_category_factors(category).expect("Eurocode category");
            assert_eq!((factors.psi0, factors.psi1, factors.psi2), expected);
            assert_eq!(EurocodeItalianAnnex::default().use_category_factors(category), Ok(factors));
        }
    }

    #[test]
    fn environmental_actions_require_an_explicit_national_annex_plugin() {
        let plugin = Eurocode::default();
        assert!(matches!(plugin.snow_pressure(&SnowInput::default()), Err(Refusal::NotCovered { .. })));
        assert!(matches!(plugin.wind_normal_pressure(&WindInput::default(), WindSide::Windward), Err(Refusal::NotCovered { .. })));
    }

    #[test]
    fn the_seismic_mass_of_a_variable_load_wants_its_storey_factor() {
        for code in [&Eurocode::default() as &dyn NormPlugin, &EurocodeItalianAnnex::default()] {
            let mass = |kind, category| code.seismic_mass_factor(&CombinationAction::explicit(0, kind, eurocode_use_factors(category), 1.0, 1.0));
            assert_eq!(mass(ActionKind::PermanentStructural, UseCategory::A), Ok(1.0));
            assert_eq!(mass(ActionKind::Prestress, UseCategory::A), Ok(0.0));
            assert_eq!(mass(ActionKind::Variable, UseCategory::H), Ok(0.0));
            assert!(matches!(mass(ActionKind::Variable, UseCategory::A), Err(Refusal::MissingDatum { .. })));
            // (4.2): ψE = φ·ψ2, with ψ2 = 0.3 and the φ of the project.
            let given = |factor| {
                let action = CombinationAction::explicit(0, ActionKind::Variable, eurocode_use_factors(UseCategory::A), 1.0, 1.0);
                code.seismic_mass_factor(&CombinationAction { storey_factor: Some(factor), ..action })
            };
            assert_eq!(given(0.5), Ok(0.15));
            assert!([0.0, 1.1, f64::NAN].map(given).iter().all(|answer| matches!(answer, Err(Refusal::InvalidDatum { .. }))));
            assert_eq!((code.directional_share(), code.accidental_eccentricity(false), code.accidental_eccentricity(true)), (Ok(0.3), Ok(0.05), Ok(0.10)));
        }
    }

    #[test]
    fn equivalent_static_lambda_matches_the_eurocode_branches() {
        let plugin = Eurocode::default();
        assert_eq!(plugin.static_seismic_lambda(1.0, Some(1.0), 3), Ok(0.85));
        assert_eq!(plugin.static_seismic_lambda(2.5, Some(1.0), 3), Ok(1.0));
        assert_eq!(plugin.static_seismic_lambda(1.0, Some(1.0), 2), Ok(1.0));
        // T1 = 2·TC = 1.0 s with TC = 0.5 s and three storeys: EN 1998-1 uses T1 ≤ 2·TC, so λ = 0.85.
        assert_eq!(plugin.static_seismic_lambda(1.0, Some(0.5), 3), Ok(0.85));
    }

    #[test]
    fn ec5_effective_lengths_cover_only_the_tabulated_schemes() {
        let plugin = EurocodeItalianAnnex::default();
        for (scheme, pattern, expected) in [
            (TimberBeamScheme::SimplySupported, TimberLoadPattern::ConstantMoment, 1.0),
            (TimberBeamScheme::SimplySupported, TimberLoadPattern::UniformLoad, 0.9),
            (TimberBeamScheme::SimplySupported, TimberLoadPattern::MidspanPointLoad, 0.8),
            (TimberBeamScheme::Cantilever, TimberLoadPattern::UniformLoad, 0.5),
            (TimberBeamScheme::Cantilever, TimberLoadPattern::FreeEndPointLoad, 0.8),
        ] {
            assert_eq!(plugin.timber_effective_length_ratio(scheme, pattern), Ok(expected));
        }
        assert_eq!(plugin.timber_load_position_correction(TimberBeamScheme::SimplySupported, TimberLoadPosition::CompressionEdge), Ok(2.0));
        assert_eq!(plugin.timber_load_position_correction(TimberBeamScheme::SimplySupported, TimberLoadPosition::TensionEdge), Ok(-0.5));
        assert_eq!(
            plugin.timber_effective_length_ratio(TimberBeamScheme::Cantilever, TimberLoadPattern::ConstantMoment),
            Err(Refusal::not_covered("effective length of a timber beam"))
        );
    }
}
