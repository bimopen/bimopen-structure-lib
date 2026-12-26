// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Italian NTC 2018 combination and equivalent-static seismic rules.

use bimopen_structure_norm_api::{
    ActionKind, ActionRules, Answer, CapacityProtected, Choice, ChoiceId, CombinationAction, CombinationRule, CombinationRules, ComponentInput,
    ConcreteJacketRule, ConcreteRules, ConstructionType, DetailingRules, DriftLimit, DriftLimitKind, DurabilityRules, ExistingBuildingRules,
    FoundationBearingFactors, FoundationResistanceFactors, FoundationRules, GeotechnicalFactors, InclinedFootingLoad, JacketedConcrete, KnowledgeLevel,
    LateralForceRules, LimitStateSpectra, MasonryBearing, MasonryBearingEnhancement, MasonryBehaviour, MasonryBeside, MasonryChord, MasonryCondition,
    MasonryCurve, MasonryCurveLimit, MasonryCurveRule, MasonryDiagonal, MasonryEccentricities, MasonryImprovement, MasonryInterlocking, MasonryLintel,
    MasonryReference, MasonryReinforcedSection, MasonryReinforcedShear, MasonryResidual, MasonryRules, MasonryShear, MasonryStepped, MasonryTension,
    MasonryWallBars, MasonryWallLimits, MaterialRules, ModalMass, NormDescriptor, NormPlugin, PileCorrelationFactors, PilePressure, PileResistanceFactors,
    PrincipalForces, PsiFactors, PushoverBuilding, PushoverMode, RcAnchorage, RcAnchoredBar, RcBarPlace, RcBeamDetailingInput, RcColumnDetailingInput,
    RcCrackDemand, RcCrackVerdict, RcCrackWidth, RcCrackedTie, RcCyclicShear, RcCyclicShearResistance, RcDetailCheck, RcDetailRule, RcExistingJoint,
    RcPunchingBars, RcPunchingFaceResistance, RcPunchingResistance, RcPunchingSection, RcRedistributionLimits, RcSecondOrder, RcServiceCombination,
    RcServiceStressLimits, RcShearWithoutBars, RcShearWithoutBarsResistance, RcSlenderColumn, RcStartingBars, RcStirrupLayout, RcTruss, RcWallDetailingInput,
    Refusal, Ruled, SecondOrder, SecondOrderLevel, SecondaryMembers, SeismicLimitState, SeismicRules, SeismicStructure, SiteHazard, SnowInput, SpectrumKind,
    SpectrumShape, SteelJacket, SteelJacketLap, StructureBehaviour, StructureBehaviourReading, TimberBeamScheme, TimberBracingParameters, TimberColumnType,
    TimberInteraction, TimberLoadPattern, TimberLoadPosition, TimberReduction, TimberRules, TimberSectionShape, TimberStressRatios, UsageClass, UseCategory,
    VerticalComponentLimits, WindInput, WindRoofRule, WindRoofRules, WindSide, leading_action_factor, wind_terrain_choices,
};

mod behaviour;
mod capacity;
mod composite;
mod concrete_column;
mod concrete_member;
mod concrete_punching;
mod concrete_service;
mod concrete_shear;
mod deformation;
mod detailing;
mod durability;
mod foundation;
mod masonry;
mod masonry_state;
mod material;
mod nonlinear;
mod site;
mod slab;
mod snow;
mod spectrum;
mod steel;
mod steel_design;
mod steel_jacket;
mod steel_joint;
mod timber;
mod wind;

pub use snow::{SNOW_GROUND, snow_pressure, snow_shape_coefficient};
pub use wind::{
    WIND_TERRAINS, WIND_VELOCITY, wind_exposure_coefficient, wind_internal_coefficients, wind_kinetic_pressure, wind_normal_pressure,
    wind_pressure_coefficient, wind_reference_velocity, wind_return_coefficient, wind_roof_internal_coefficients, wind_round_internal_coefficients,
    wind_tangential_pressure,
};

pub const NTC2018_ID: &str = "it.ntc2018";

#[derive(Clone, Copy, Debug, Default)]
pub struct Ntc2018;

impl NormPlugin for Ntc2018 {
    fn descriptor(&self) -> NormDescriptor {
        NormDescriptor::new(NTC2018_ID, "NTC 2018", "IT", "2018")
    }
}

impl CombinationRules for Ntc2018 {
    fn combination_action(&self, case: usize, kind: ActionKind, psi: PsiFactors) -> Answer<CombinationAction> {
        Ok(ntc2018_action(case, kind, psi))
    }

    fn use_category_factors(&self, category: UseCategory) -> Answer<PsiFactors> {
        Ok(ntc2018_use_factors(category))
    }

    fn action_factor(&self, action: &CombinationAction, rule: CombinationRule, leading: bool) -> Answer<f64> {
        // §2.5.3, [2.5.1]-[2.5.6].
        Ok(leading_action_factor(action, rule, leading))
    }
}

impl ExistingBuildingRules for Ntc2018 {
    fn existing_knowledge_factor(&self, level: KnowledgeLevel) -> Answer<f64> {
        Ok(match level {
            KnowledgeLevel::Lc1 => 1.35,
            KnowledgeLevel::Lc2 => 1.20,
            KnowledgeLevel::Lc3 => 1.0,
        })
    }

    fn masonry_types(&self) -> Vec<Choice> {
        masonry_state::types()
    }

    fn masonry_reference(&self, masonry: &ChoiceId) -> Answer<MasonryReference> {
        masonry_state::reference(masonry)
    }

    fn masonry_improvement(&self, condition: &MasonryCondition) -> Answer<MasonryImprovement> {
        masonry_state::improvement(condition)
    }

    /// Circolare 7/2019 §C8.7.4.2.1, [C8.7.4.1]–[C8.7.4.4].
    fn concrete_jacket(&self) -> Answer<ConcreteJacketRule> {
        Ok(ConcreteJacketRule {
            shear: 0.9,
            bending: 0.9,
            yield_rotation: 0.9,
            ultimate_rotation: 1.0,
            old_bars_factored_in_bending: false,
            permanent_on_existing: true,
        })
    }

    fn concrete_jacket_thickness(&self, thickness: f64, reach: f64) -> Answer<RcDetailCheck> {
        Ok(detailing::jacket_thickness(thickness, reach))
    }

    fn steel_jacket_confinement(&self, jacket: &SteelJacket, concrete_strength: f64) -> Answer<f64> {
        steel_jacket::confinement(jacket, concrete_strength)
    }

    fn steel_jacketed_concrete(&self, jacket: &SteelJacket, concrete_strength: f64) -> Answer<JacketedConcrete> {
        steel_jacket::concrete(jacket, concrete_strength, self.concrete_design(concrete_strength)?.yield_strain)
    }

    fn steel_jacket_holds_lap(&self, lap: &SteelJacketLap) -> Answer<bool> {
        steel_jacket::holds_lap(lap)
    }

    fn steel_jacket_shear(&self, jacket: &SteelJacket, effective_depth: f64, cot_theta: f64) -> Answer<f64> {
        steel_jacket::shear(jacket, effective_depth, cot_theta)
    }
}

impl ActionRules for Ntc2018 {
    fn snow_zones(&self) -> Vec<Choice> {
        snow::SNOW_GROUND.zones()
    }

    fn wind_zones(&self) -> Vec<Choice> {
        wind::WIND_VELOCITY.zones()
    }

    fn wind_terrains(&self) -> Vec<Choice> {
        wind_terrain_choices(&wind::WIND_TERRAINS)
    }

    fn snow_ground_load(&self, zone: &ChoiceId, altitude: f64) -> Answer<f64> {
        snow::SNOW_GROUND.ground_load(zone, altitude)
    }

    fn snow_shape_coefficient(&self, input: &SnowInput) -> Answer<f64> {
        snow::snow_shape_coefficient(input)
    }

    fn snow_pressure(&self, input: &SnowInput) -> Answer<f64> {
        snow::snow_pressure(input)
    }

    fn wind_reference_velocity(&self, input: &WindInput) -> Answer<f64> {
        wind::wind_reference_velocity(input)
    }

    fn wind_kinetic_pressure(&self, input: &WindInput) -> Answer<f64> {
        wind::wind_kinetic_pressure(input)
    }

    fn wind_exposure_coefficient(&self, input: &WindInput) -> Answer<f64> {
        wind::wind_exposure_coefficient(input)
    }

    fn wind_normal_pressure(&self, input: &WindInput, side: WindSide) -> Answer<f64> {
        wind::wind_normal_pressure(input, side)
    }

    fn wind_internal_coefficients(&self, input: &WindInput) -> Answer<Vec<f64>> {
        wind::wind_internal_coefficients(input)
    }

    fn wind_round_internal_coefficients(&self, input: &WindInput, diameter: f64) -> Answer<Vec<f64>> {
        wind::wind_round_internal_coefficients(input, diameter)
    }

    fn wind_roof_internal_coefficients(&self, input: &WindInput, roof: &[WindSide]) -> Answer<Option<Vec<f64>>> {
        wind::wind_roof_internal_coefficients(input, roof)
    }

    fn wind_tangential_pressure(&self, input: &WindInput) -> Answer<f64> {
        wind::wind_tangential_pressure(input)
    }
}

/// [7.3.11]-[7.3.15].
fn drift_ratio(kind: DriftLimitKind) -> f64 {
    match kind {
        DriftLimitKind::FragileRigid => 0.005,
        DriftLimitKind::DuctileRigid => 0.0075,
        DriftLimitKind::DamageTolerant => 0.01,
        DriftLimitKind::OrdinaryMasonry => 0.002,
        DriftLimitKind::ReinforcedMasonry => 0.003,
        DriftLimitKind::ConfinedMasonry => 0.0025,
    }
}

impl SeismicRules for Ntc2018 {
    fn topographic_categories(&self) -> Vec<Choice> {
        site::topographic_categories()
    }

    fn topographic_factor(&self, category: &ChoiceId) -> Answer<f64> {
        site::topographic_factor(category)
    }

    fn soil_categories(&self) -> Vec<Choice> {
        site::soil_categories()
    }

    fn stratigraphic_factor(&self, hazard: SiteHazard, soil: &ChoiceId) -> Answer<f64> {
        spectrum::stratigraphic_factor(hazard, soil)
    }

    fn horizontal_spectrum_shape(&self, hazard: SiteHazard, soil: &ChoiceId, topographic: f64) -> Answer<SpectrumShape> {
        spectrum::horizontal_shape(hazard, soil, topographic)
    }

    fn vertical_spectrum_shape(&self, hazard: SiteHazard, soil: &ChoiceId, topographic: f64) -> Answer<SpectrumShape> {
        spectrum::vertical_shape(hazard, soil, topographic)
    }

    fn spectral_acceleration(&self, shape: &SpectrumShape, hazard: SiteHazard, kind: SpectrumKind, period: f64) -> Answer<f64> {
        spectrum::acceleration(shape, hazard, kind, period)
    }

    fn structural_behaviours(&self) -> Vec<Choice> {
        spectrum::structural_behaviours()
    }

    fn dissipates(&self, structural_behaviour: &ChoiceId) -> Answer<bool> {
        spectrum::dissipates(structural_behaviour)
    }

    /// [7.3.11a]-[7.3.15]: at the SLD for the classes I and II, two thirds of them at the SLO for III and IV.
    fn drift_limit(&self, kind: DriftLimitKind, usage: UsageClass) -> Answer<DriftLimit> {
        let ratio = drift_ratio(kind);
        Ok(match usage {
            UsageClass::I | UsageClass::II => DriftLimit { limit_state: SeismicLimitState::Damage, ratio },
            UsageClass::III | UsageClass::IV => DriftLimit { limit_state: SeismicLimitState::Operational, ratio: ratio * (2.0 / 3.0) },
        })
    }

    /// Tab. 7.3.III, RES of the structural elements: the SLV, and the SLD for the classes III and IV.
    fn strength_due(&self, usage: UsageClass, limit_state: SeismicLimitState) -> Answer<bool> {
        Ok(match limit_state {
            SeismicLimitState::LifeSafety => true,
            SeismicLimitState::Damage => matches!(usage, UsageClass::III | UsageClass::IV),
            SeismicLimitState::Operational | SeismicLimitState::Collapse => false,
        })
    }

    fn limit_state_spectra(&self, limit_state: SeismicLimitState, structural: Option<&ChoiceId>, behaviour: [f64; 2]) -> Answer<LimitStateSpectra> {
        spectrum::limit_state_spectra(limit_state, structural, behaviour)
    }

    /// §7.2.3, with the displacements of the SLC by §7.3.3.3.
    fn secondary_members(&self) -> Answer<SecondaryMembers> {
        Ok(SecondaryMembers { greatest_share: 0.15, displacement_ratio: 1.25 })
    }

    fn existing_behaviour(&self, structure: SeismicStructure) -> Answer<f64> {
        behaviour::existing(structure)
    }

    fn structure_behaviour(&self, behaviour: &StructureBehaviour) -> Answer<StructureBehaviourReading> {
        behaviour::structure(behaviour)
    }

    /// KR, §7.3.1; a quarter less for an existing masonry, Circolare 7/2019 §C8.5.5.1.
    fn elevation_regularity_factor(&self, regular: bool, existing_masonry: bool) -> Answer<f64> {
        Ok(match (regular, existing_masonry) {
            (true, _) => 1.0,
            (false, true) => 0.75,
            (false, false) => 0.8,
        })
    }

    /// Tab. 7.2.I, cast-in-place concrete, steel and reinforced masonry. The table has a dash for the walls in CD"B", where the value of CD"A" is kept: `overstrength_choice` says it.
    fn overstrength_factor(&self, protected: CapacityProtected, ductility: &ChoiceId) -> Answer<f64> {
        use CapacityProtected as Protected;
        Ok(match (protected, detailing::Ductility::of(ductility)?) {
            (Protected::ConcreteColumnBending | Protected::SteelColumnBending, _) | (Protected::ConcreteColumnShear, detailing::Ductility::High) => 1.3,
            (Protected::ConcreteWallShear, _) | (Protected::ConcreteBeamShear | Protected::ConcreteJointShear, detailing::Ductility::High) => 1.2,
            (Protected::ConcreteBeamShear | Protected::ConcreteColumnShear | Protected::ConcreteJointShear, detailing::Ductility::Medium) => 1.1,
            (Protected::MasonryWallShear, _) => 1.5,
        })
    }

    fn vertical_component_limits(&self) -> Answer<VerticalComponentLimits> {
        // §3.2.3.1 and §7.2.2.
        Ok(VerticalComponentLimits { ground_acceleration: 0.15 * 9.81, span: 20.0, cantilever: 4.0 })
    }

    fn directional_share(&self) -> Answer<f64> {
        // [7.3.10].
        Ok(0.3)
    }

    fn accidental_eccentricity(&self, irregular_infills: bool) -> Answer<f64> {
        // §7.2.6, twice for the infills of §7.2.3.
        Ok(if irregular_infills { 0.10 } else { 0.05 })
    }

    fn seismic_mass_factor(&self, action: &CombinationAction) -> Answer<f64> {
        // [2.5.7]: G1 + G2 + Σψ2j·Qkj, and no P.
        Ok(match action.kind {
            ActionKind::PermanentStructural | ActionKind::PermanentNonStructural => 1.0,
            ActionKind::Variable => action.psi.psi2,
            ActionKind::Prestress | ActionKind::Seismic | ActionKind::Accidental => 0.0,
        })
    }

    fn component_acceleration(&self, input: &ComponentInput) -> Answer<f64> {
        spectrum::component_acceleration(input)
    }

    /// §7.3.3.1.
    fn modal_mass(&self) -> Answer<ModalMass> {
        Ok(ModalMass { total: 0.85, mode: Some(0.05) })
    }

    /// §7.3.3.2.
    fn admits_lateral_forces(&self, period: f64, [tc, td]: [f64; 2], regular: bool) -> Answer<bool> {
        Ok(regular && period <= (2.5 * tc).min(td))
    }

    /// [7.3.6].
    fn approximate_period(&self, displacement: f64) -> Answer<f64> {
        Ok(2.0 * displacement.sqrt())
    }

    /// §7.3.1: θ = 0.3 is still admitted. Above it the factor stops there.
    fn second_order(&self, theta: f64) -> Answer<SecondOrder> {
        let level = if theta > 0.3 {
            SecondOrderLevel::NotAdmitted
        } else if theta >= 0.2 {
            SecondOrderLevel::Nonlinear
        } else if theta >= 0.1 {
            SecondOrderLevel::Amplified
        } else {
            return Ok(SecondOrder { level: SecondOrderLevel::Neglected, amplification: 1.0 });
        };
        Ok(SecondOrder { level, amplification: 1.0 / (1.0 - theta.min(0.3)) })
    }

    /// μd of [7.3.9].
    fn displacement_ductility(&self, behaviour_factor: f64, period: f64, corner_period: f64) -> Answer<f64> {
        let ductility = if period >= corner_period { behaviour_factor } else { 1.0 + (behaviour_factor - 1.0) * corner_period / period };
        Ok(ductility.min(5.0 * behaviour_factor - 4.0))
    }

    /// q ≤ μd ≤ 5q − 4 by [7.3.9]; tab. 7.3.I has q ≤ 1.5 at the SLD.
    fn displacement_ductility_range(&self, limit_state: SeismicLimitState, behaviour: [f64; 2]) -> Answer<[f64; 2]> {
        Ok(match limit_state {
            SeismicLimitState::LifeSafety => [behaviour[0].min(behaviour[1]), 5.0 * behaviour[0].max(behaviour[1]) - 4.0],
            SeismicLimitState::Damage => [1.0, 3.5],
            SeismicLimitState::Operational | SeismicLimitState::Collapse => [1.0; 2],
        })
    }

    /// §7.3.4.2, group 1: by the mode from 75 % of the mass, from 60 % for a masonry by §7.8.1.5.4. For an existing one Circolare 7/2019
    /// §C8.7.1.3.1 has the first distribution of the group whatever the mass.
    fn pushover_forces(&self, mode: &PushoverMode) -> Answer<PrincipalForces> {
        let least = if mode.building == PushoverBuilding::NewMasonry { 0.60 } else { 0.75 };
        Ok(match mode.building {
            _ if mode.period > 1.3 * mode.corner_period => PrincipalForces::StoreyForces,
            PushoverBuilding::ExistingMasonry => PrincipalForces::StaticForces,
            _ if mode.mass >= least => PrincipalForces::FundamentalMode,
            _ => PrincipalForces::StoreyForces,
        })
    }

    fn static_seismic_lambda(&self, period: f64, characteristic_period: Option<f64>, levels: usize) -> Answer<f64> {
        // NTC 2018 §7.3.3.2: λ = 0.85 if T1 < 2·TC and the building has at least three storeys
        // (orizzontamenti above the base; the caller counts them), 1.0 otherwise.
        Ok(if characteristic_period.is_some_and(|characteristic| period < 2.0 * characteristic) && levels >= 3 { 0.85 } else { 1.0 })
    }
}

impl MasonryRules for Ntc2018 {
    /// §7.2.3 leaves qa to documents of proven validity: EN 1998-1 tab. 4.4, exterior and interior walls, partitions and facades.
    fn infill_behaviour_factor(&self) -> Answer<f64> {
        Ok(2.0)
    }

    fn masonry_shear_strength(&self, wall: &MasonryShear) -> Answer<f64> {
        Ok(masonry::shear_strength(wall))
    }

    fn masonry_execution_eccentricity(&self, height: f64) -> Answer<f64> {
        Ok(masonry::execution_eccentricity(height))
    }

    fn masonry_eccentricities(&self, height: f64, load: f64, moment: f64) -> Answer<MasonryEccentricities> {
        Ok(masonry::eccentricities(height, load, moment))
    }

    fn masonry_axial_reduction(&self, slenderness: f64, eccentricity_ratio: f64) -> Answer<f64> {
        masonry::reduction_factor(slenderness, eccentricity_ratio)
    }

    fn masonry_wall_limits(&self) -> Answer<MasonryWallLimits> {
        Ok(masonry::WALL_LIMITS)
    }

    fn masonry_stress_block(&self) -> Answer<f64> {
        Ok(masonry::STRESS_BLOCK)
    }

    /// §7.8.2.2.1: the masonry does not react in tension, and Mu = 0 under a net one; §7.8.2.2.2: Vt counts the compressed part alone.
    fn masonry_tension_strength(&self) -> Answer<f64> {
        Ok(0.0)
    }

    fn masonry_bearing_enhancement(&self, load: &MasonryBearing) -> Answer<MasonryBearingEnhancement> {
        Ok(masonry::bearing_enhancement(load))
    }

    fn masonry_coupling_beam_shear(&self, shear_strength: f64, height: f64, thickness: f64, moment_capacity: f64, span: f64) -> Answer<[f64; 2]> {
        Ok(masonry::coupling_beam_shear(shear_strength, height, thickness, moment_capacity, span))
    }

    fn masonry_tied_compression(&self, capacity: f64, strength: f64, height: f64, thickness: f64) -> Answer<f64> {
        Ok(masonry::tied_compression(capacity, strength, height, thickness))
    }

    fn masonry_interlocking_tension(&self, end: &MasonryInterlocking) -> Answer<MasonryTension> {
        masonry::interlocking_tension(end)
    }

    fn masonry_diagonal_shear(&self, panel: &MasonryDiagonal) -> Answer<f64> {
        masonry::diagonal_shear(panel)
    }

    fn masonry_stepped_shear(&self, panel: &MasonryStepped) -> Answer<f64> {
        masonry::stepped_shear(panel)
    }

    fn masonry_mean_shear_strength(&self, characteristic: f64) -> Answer<f64> {
        Ok(characteristic / masonry::MEAN_SHEAR_RATIO)
    }

    fn masonry_reinforced_section(&self) -> Answer<MasonryReinforcedSection> {
        Ok(masonry::REINFORCED_SECTION)
    }

    fn masonry_reinforcement_detailing(&self, bars: &MasonryWallBars) -> Answer<Vec<RcDetailCheck>> {
        Ok(detailing::masonry_wall_checks(bars))
    }

    fn masonry_reinforced_shear(&self, wall: &MasonryReinforcedShear) -> Answer<f64> {
        masonry::reinforced_shear(wall)
    }

    fn masonry_behaviour(&self, behaviour: &MasonryBehaviour) -> Answer<f64> {
        masonry::behaviour(behaviour)
    }

    fn masonry_beside(&self, beside: &MasonryBeside) -> Answer<f64> {
        masonry::beside(beside)
    }

    fn masonry_confined_section(&self) -> Answer<MasonryReinforcedSection> {
        Err(Refusal::not_covered(masonry::CONFINED_STRENGTHS))
    }

    fn masonry_curve_rule(&self, existing: bool) -> Answer<MasonryCurveRule> {
        Ok(masonry::curve_rule(existing))
    }

    fn masonry_curve_limit(&self, curve: &MasonryCurve) -> Answer<MasonryCurveLimit> {
        Ok(masonry::curve_limit(curve))
    }

    fn masonry_chord_rotation(&self, chord: &MasonryChord) -> Answer<f64> {
        masonry::chord_rotation(chord)
    }

    fn masonry_residual_shear(&self, lintel: MasonryLintel) -> Answer<MasonryResidual> {
        Ok(masonry::residual_shear(lintel))
    }
}

impl ConcreteRules for Ntc2018 {
    fn concrete_stress_limits(&self, combination: RcServiceCombination) -> Answer<RcServiceStressLimits> {
        Ok(concrete_service::stress_limits(combination))
    }

    fn concrete_environments(&self) -> Vec<Choice> {
        concrete_service::environments()
    }

    fn concrete_effective_tension_depth(&self, height: f64, effective_depth: f64, neutral_axis: f64) -> Answer<f64> {
        Ok(concrete_service::effective_tension_depth(height, effective_depth, neutral_axis))
    }

    fn concrete_crack_width(&self, tie: &RcCrackedTie) -> Answer<RcCrackWidth> {
        Ok(concrete_service::crack_width(tie))
    }

    fn concrete_crack_verdict(&self, demand: &RcCrackDemand) -> Answer<RcCrackVerdict> {
        concrete_service::crack_verdict(demand)
    }

    fn concrete_cracked_share(&self, coefficient: f64, cracking_moment: f64, moment: f64) -> Answer<f64> {
        Ok(concrete_service::cracked_share(coefficient, cracking_moment, moment))
    }

    fn concrete_effective_curvature(&self, uncracked: f64, cracked: f64, share: f64) -> Answer<f64> {
        Ok(concrete_service::effective_curvature(uncracked, cracked, share))
    }

    fn concrete_deflection_limit(&self, span: f64) -> Answer<f64> {
        Ok(concrete_service::deflection_limit(span))
    }

    fn concrete_truss(&self) -> Answer<RcTruss> {
        Ok(concrete_shear::TRUSS)
    }

    fn concrete_strut_factor(&self, compression_ratio: f64) -> Answer<f64> {
        Ok(concrete_shear::strut_factor(compression_ratio))
    }

    fn concrete_shear_without_bars(&self, section: &RcShearWithoutBars) -> Answer<RcShearWithoutBarsResistance> {
        Ok(concrete_shear::without_bars(section))
    }

    fn concrete_torsion_wall_thickness(&self, area: f64, perimeter: f64, cover_to_bar_center: f64) -> Answer<f64> {
        Ok(concrete_shear::torsion_wall_thickness(area, perimeter, cover_to_bar_center))
    }

    fn concrete_strut_interaction(&self, shear: f64, torsion: f64) -> Answer<f64> {
        Ok(concrete_shear::strut_interaction(shear, torsion))
    }

    fn concrete_cyclic_shear(&self, member: &RcCyclicShear) -> Answer<RcCyclicShearResistance> {
        Ok(concrete_shear::cyclic(member))
    }

    fn concrete_punching_face(&self, slab: &RcPunchingSection) -> Answer<RcPunchingFaceResistance> {
        Ok(concrete_punching::column_face(slab))
    }

    fn concrete_punching_interior(&self, slab: &RcPunchingSection) -> Answer<RcPunchingResistance> {
        concrete_punching::interior(slab)
    }

    fn concrete_punching_bars(&self, effective_depth: f64, steel_design_strength: f64) -> Answer<RcPunchingBars> {
        Ok(concrete_punching::bars(effective_depth, steel_design_strength))
    }

    fn concrete_least_eccentricity(&self, effective_length: f64) -> Answer<f64> {
        Ok(concrete_column::least_eccentricity(effective_length))
    }

    fn concrete_second_order(&self, column: &RcSlenderColumn) -> Answer<RcSecondOrder> {
        concrete_column::second_order(column)
    }

    fn concrete_existing_joint_strengths(&self, joint: &RcExistingJoint) -> Answer<[f64; 2]> {
        concrete_column::existing_joint_strengths(joint)
    }

    fn concrete_redistribution_limits(&self) -> Answer<RcRedistributionLimits> {
        Ok(concrete_column::REDISTRIBUTION)
    }
}

impl DetailingRules for Ntc2018 {
    fn beam_detailing(&self, beam: &RcBeamDetailingInput) -> Answer<Vec<RcDetailCheck>> {
        detailing::beam(beam)
    }

    fn beam_detailing_missing(&self, beam: &RcBeamDetailingInput) -> Answer<Vec<RcDetailRule>> {
        Ok(detailing::beam_missing(beam))
    }

    fn column_detailing(&self, column: &RcColumnDetailingInput) -> Answer<Vec<RcDetailCheck>> {
        detailing::column(column)
    }

    fn column_detailing_missing(&self, column: &RcColumnDetailingInput) -> Answer<Vec<RcDetailRule>> {
        Ok(detailing::column_missing(column))
    }

    fn wall_detailing(&self, wall: &RcWallDetailingInput) -> Answer<Vec<RcDetailCheck>> {
        Ok(detailing::wall(wall))
    }

    fn least_beam_bars(&self, concrete_tensile_strength: f64, steel_yield_strength: f64, tension_width: f64, effective_depth: f64) -> Answer<f64> {
        Ok(detailing::least_beam_bars(concrete_tensile_strength, steel_yield_strength, tension_width, effective_depth))
    }

    fn least_column_bars(&self, axial_compression: f64, steel_design_strength: f64, concrete_area: f64) -> Answer<f64> {
        Ok(detailing::least_column_bars(axial_compression, steel_design_strength, concrete_area))
    }

    fn beam_stirrup_spacing(&self, width: f64, effective_depth: f64, area: f64) -> Answer<f64> {
        Ok(detailing::beam_stirrups(width, effective_depth, area))
    }

    fn column_stirrup_spacing(&self, least_bar: f64) -> Answer<f64> {
        Ok(detailing::column_stirrups(least_bar))
    }

    fn dissipative_beam_length(&self, height: f64, ductility: &ChoiceId) -> Answer<f64> {
        Ok(detailing::beam_zone(height, detailing::Ductility::of(ductility)?))
    }

    fn dissipative_column_length(&self, depth: f64, clear_height: f64) -> Answer<f64> {
        Ok(detailing::column_zone(depth, clear_height))
    }

    fn dissipative_beam_stirrup_spacing(&self, effective_depth: f64, least_bar: f64, stirrup_diameter: f64, ductility: &ChoiceId) -> Answer<f64> {
        Ok(detailing::beam_zone_stirrups(effective_depth, least_bar, stirrup_diameter, detailing::Ductility::of(ductility)?))
    }

    fn dissipative_column_stirrup_spacing(&self, least_side: f64, least_bar: f64, ductility: &ChoiceId) -> Answer<f64> {
        Ok(detailing::column_zone_stirrups(least_side, least_bar, detailing::Ductility::of(ductility)?))
    }

    fn confinement_requirement(&self, wall: bool, curvature_demand: f64, normalized_axial: f64, yield_strain: f64, width_ratio: f64) -> Answer<Ruled<f64>> {
        Ok(detailing::confinement(wall, curvature_demand, normalized_axial, yield_strain, width_ratio))
    }

    fn least_confinement_ratio(&self, ductility: &ChoiceId) -> Answer<f64> {
        Ok(detailing::least_confinement(detailing::Ductility::of(ductility)?))
    }

    fn bar_well_bonded(&self, place: &RcBarPlace) -> Answer<bool> {
        Ok(detailing::well_bonded(place))
    }

    fn bar_anchorage(&self, bar: &RcAnchoredBar) -> Answer<RcAnchorage> {
        Ok(detailing::anchorage(bar))
    }

    /// §4.1.2.3.6 b) wants one inclination of the struts for both, so that each truss needs its own stirrups: the text does not write the sum.
    fn shear_torsion_stirrups(&self, shear: f64, torsion: f64) -> Answer<f64> {
        Ok(shear + torsion)
    }

    fn starting_bars(&self) -> Answer<RcStartingBars> {
        Ok(detailing::STARTING_BARS)
    }

    fn stirrup_layout(&self) -> Answer<RcStirrupLayout> {
        Ok(detailing::STIRRUPS)
    }
}

impl DurabilityRules for Ntc2018 {
    fn exposure_environment(&self, class: &ChoiceId) -> Answer<ChoiceId> {
        durability::environment(class)
    }

    fn nominal_life(&self, construction: ConstructionType) -> Answer<f64> {
        Ok(durability::nominal_life(construction))
    }

    fn nominal_cover(&self, environment: &ChoiceId, concrete_strength: f64, plate: bool, nominal_life: f64) -> Answer<f64> {
        durability::nominal_cover(environment, concrete_strength, plate, nominal_life)
    }
}

impl FoundationRules for Ntc2018 {
    fn foundation_bearing_factors(&self, friction_angle: f64) -> Answer<FoundationBearingFactors> {
        Ok(foundation::bearing_factors(friction_angle))
    }

    fn foundation_inclination_factors(&self, load: &InclinedFootingLoad) -> Answer<[f64; 3]> {
        Ok(foundation::inclination_factors(load))
    }

    fn foundation_resistance_factors(&self) -> Answer<FoundationResistanceFactors> {
        Ok(foundation::RESISTANCE_FACTORS)
    }

    fn geotechnical_factors(&self) -> Answer<GeotechnicalFactors> {
        Ok(foundation::GEOTECHNICAL_FACTORS)
    }

    fn pile_installations(&self) -> Vec<Choice> {
        foundation::pile_installations()
    }

    fn pile_resistance_factors(&self, installation: &ChoiceId) -> Answer<PileResistanceFactors> {
        foundation::pile_resistance_factors(installation)
    }

    fn pile_lateral_factor(&self) -> Answer<f64> {
        Ok(foundation::PILE_LATERAL_FACTOR)
    }

    /// §6.4.3.1.2 asks for the resistance and does not say the pressures.
    fn pile_lateral_pressure(&self, _: bool) -> Answer<Option<PilePressure>> {
        Ok(None)
    }

    /// §6.4.3.1.2.
    fn pile_lateral_group(&self) -> Answer<bool> {
        Ok(true)
    }

    fn pile_correlation_factors(&self, investigated_verticals: u32) -> Answer<PileCorrelationFactors> {
        Ok(foundation::pile_correlation_factors(investigated_verticals))
    }
}

/// Circolare 2019: §C3.3.8.1.2 and tab. C3.3.III the flat roofs, §C3.3.8.1.3–§C3.3.8.1.5 the pitches, §C3.3.8.1.7 the vaults,
/// §C3.3.8.2 with tab. C3.3.XV and C3.3.XVI the canopies, §C3.3.8.3 the circular plans.
impl WindRoofRules for Ntc2018 {
    fn wind_roof_rule(&self, input: &WindInput) -> Answer<WindRoofRule> {
        Ok(WindRoofRule {
            flat_slope: 5.0,
            steepest_pitch: 75.0,
            by_windward_slope: true,
            windward_strip: (input.width / 2.0).min(input.height),
            steepest_canopy: [30.0, 30.0, 20.0],
            canopy_along_as_flat: true,
            canopy_leeward_half_bare: true,
            flattest_vault: 0.05,
            vault_zones: [0.25, 0.75],
            vault_along_as_flat: true,
            round_lower_zone: 1.0,
        })
    }
}

/// [7.3.7]: Fi = Fh·zi·Wi/Σzj·Wj.
impl LateralForceRules for Ntc2018 {
    fn lateral_force_shape(&self, height: f64) -> Answer<f64> {
        Ok(height)
    }
}

impl TimberRules for Ntc2018 {
    /// §4.4.11.
    fn timber_braced_free_length(&self, storey: f64) -> Answer<Option<f64>> {
        Ok(Some(storey))
    }

    fn timber_service_classes(&self) -> Vec<Choice> {
        timber::service_classes()
    }

    fn timber_load_durations(&self) -> Vec<Choice> {
        timber::load_durations()
    }

    fn timber_strength_factor(&self, service: &ChoiceId, duration: &ChoiceId) -> Answer<f64> {
        timber::strength_factor(service, duration)
    }

    fn timber_creep_factor(&self, service: &ChoiceId) -> Answer<f64> {
        timber::creep_factor(service)
    }

    fn timber_size_factor(&self, depth: f64, kind: TimberColumnType) -> Answer<f64> {
        timber::size_factor(depth, kind)
    }

    fn timber_interaction(&self, ratios: TimberStressRatios, shape: TimberSectionShape) -> Answer<TimberInteraction> {
        Ok(timber::interaction(ratios, shape))
    }

    fn timber_torsion_factor(&self, shape: TimberSectionShape, width: f64, depth: f64) -> Answer<f64> {
        Ok(timber::torsion_factor(shape, width, depth))
    }

    fn timber_shear_torsion(&self, shear: f64, torsion: f64) -> Answer<f64> {
        Ok(timber::shear_torsion(shear, torsion))
    }

    fn timber_column_reduction(&self, relative_slenderness: f64, kind: TimberColumnType) -> Answer<TimberReduction> {
        Ok(timber::column_reduction(relative_slenderness, kind))
    }

    fn timber_beam_critical_stress(&self, width: f64, depth: f64, elastic_modulus: f64, effective_length: f64) -> Answer<f64> {
        Ok(timber::beam_critical_stress(width, depth, elastic_modulus, effective_length))
    }

    fn timber_beam_reduction(&self, relative_slenderness: f64) -> Answer<TimberReduction> {
        Ok(timber::beam_reduction(relative_slenderness))
    }

    /// §4.4.7: the instantaneous one is of the variable loads alone. The net one is final less the camber.
    fn timber_deflections(&self, permanent: f64, variable: f64, camber: f64, psi2: f64, creep_factor: f64) -> Answer<[f64; 3]> {
        let last = timber::final_deflection(permanent, variable, psi2, creep_factor);
        Ok([variable, last, last - camber])
    }

    fn timber_bracing_parameters(&self) -> Answer<TimberBracingParameters> {
        Ok(TimberBracingParameters { ks: 4.0, kf1: 50.0, kf2: 80.0, kf3: 30.0, reference_span: 15.0, deflection_ratio: 500.0 })
    }

    fn timber_effective_length_ratio(&self, scheme: TimberBeamScheme, pattern: TimberLoadPattern) -> Answer<f64> {
        match (scheme, pattern) {
            (TimberBeamScheme::SimplySupported, TimberLoadPattern::ConstantMoment) => Ok(1.0),
            (TimberBeamScheme::SimplySupported, TimberLoadPattern::UniformLoad) => Ok(0.88),
            (TimberBeamScheme::SimplySupported, TimberLoadPattern::MidspanPointLoad) => Ok(0.74),
            (TimberBeamScheme::Cantilever, TimberLoadPattern::UniformLoad) => Ok(0.49),
            (TimberBeamScheme::Cantilever, TimberLoadPattern::FreeEndPointLoad) => Ok(0.78),
            _ => Err(Refusal::not_covered("effective length of a timber beam")),
        }
    }

    fn timber_load_position_correction(&self, scheme: TimberBeamScheme, position: TimberLoadPosition) -> Answer<f64> {
        Ok(match (scheme, position) {
            (_, TimberLoadPosition::Centroid) => 0.0,
            (TimberBeamScheme::SimplySupported, TimberLoadPosition::CompressionEdge) => 2.0,
            (TimberBeamScheme::SimplySupported, TimberLoadPosition::TensionEdge) => -0.5,
            (TimberBeamScheme::Cantilever, TimberLoadPosition::CompressionEdge) => -0.5,
            (TimberBeamScheme::Cantilever, TimberLoadPosition::TensionEdge) => 2.0,
        })
    }

    fn timber_crack_factor(&self, shear_strength: f64, kind: TimberColumnType) -> Answer<f64> {
        Ok(timber::crack_factor(shear_strength, kind))
    }

    fn timber_deflection_limits(&self) -> Answer<[f64; 3]> {
        Ok(timber::DEFLECTION_LIMITS)
    }

    fn timber_buckling_interaction(&self, axial: f64, bending: [f64; 2], shape: TimberSectionShape) -> Answer<f64> {
        Ok(timber::buckling_interaction(axial, bending, shape))
    }
}

pub fn ntc2018_use_factors(category: UseCategory) -> PsiFactors {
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

pub fn ntc2018_action(case: usize, kind: ActionKind, psi: PsiFactors) -> CombinationAction {
    let (gamma_unfavourable, gamma_favourable) = match kind {
        ActionKind::PermanentStructural => (1.3, 1.0),
        ActionKind::PermanentNonStructural => (1.5, 0.8),
        ActionKind::Prestress => (1.0, 1.0),
        ActionKind::Variable => (1.5, 0.0),
        ActionKind::Seismic | ActionKind::Accidental => (1.0, 1.0),
    };
    CombinationAction::explicit(case, kind, psi, gamma_unfavourable, gamma_favourable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn irregular_infills_double_the_accidental_eccentricity() {
        assert_eq!((Ntc2018.accidental_eccentricity(false), Ntc2018.accidental_eccentricity(true)), (Ok(0.05), Ok(0.10)));
    }

    #[test]
    fn ntc_factors_match_the_previous_engine_dataset() {
        for (kind, unfavourable, favourable) in [
            (ActionKind::PermanentStructural, 1.3, 1.0),
            (ActionKind::PermanentNonStructural, 1.5, 0.8),
            (ActionKind::Prestress, 1.0, 1.0),
            (ActionKind::Variable, 1.5, 0.0),
            (ActionKind::Seismic, 1.0, 1.0),
            (ActionKind::Accidental, 1.0, 1.0),
        ] {
            let action = ntc2018_action(3, kind, ntc2018_use_factors(UseCategory::A));
            assert_eq!(action.case, 3);
            assert_eq!(action.kind, kind);
            assert_eq!(action.psi, ntc2018_use_factors(UseCategory::A));
            assert_eq!((action.gamma_unfavourable, action.gamma_favourable), (unfavourable, favourable));
        }
    }

    #[test]
    fn use_categories_match_the_ntc_psi_table() {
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
            let factors = Ntc2018.use_category_factors(category).expect("NTC category");
            assert_eq!((factors.psi0, factors.psi1, factors.psi2), expected);
        }
    }

    #[test]
    fn ntc_lambda_covers_all_three_branches() {
        assert_eq!(Ntc2018.static_seismic_lambda(1.0, Some(1.0), 3), Ok(0.85));
        assert_eq!(Ntc2018.static_seismic_lambda(2.0, Some(1.0), 3), Ok(1.0));
        assert_eq!(Ntc2018.static_seismic_lambda(1.0, Some(1.0), 2), Ok(1.0));
        assert_eq!(Ntc2018.static_seismic_lambda(1.0, None, 3), Ok(1.0));
        // NTC uses the strict T1 < 2·TC: at T1 = 2·TC = 1.0 s, λ = 1.0.
        assert_eq!(Ntc2018.static_seismic_lambda(1.0, Some(0.5), 3), Ok(1.0));
    }

    #[test]
    fn existing_knowledge_factors_match_the_ntc_table() {
        assert_eq!(Ntc2018.existing_knowledge_factor(KnowledgeLevel::Lc1), Ok(1.35));
        assert_eq!(Ntc2018.existing_knowledge_factor(KnowledgeLevel::Lc2), Ok(1.20));
        assert_eq!(Ntc2018.existing_knowledge_factor(KnowledgeLevel::Lc3), Ok(1.0));
    }

    #[test]
    fn cnr_effective_lengths_and_bracing_parameters_are_not_mixed_with_ec5() {
        let parameters = Ntc2018.timber_bracing_parameters().expect("CNR bracing parameters");
        assert_eq!(parameters, TimberBracingParameters { ks: 4.0, kf1: 50.0, kf2: 80.0, kf3: 30.0, reference_span: 15.0, deflection_ratio: 500.0 });
        assert_eq!(Ntc2018.timber_effective_length_ratio(TimberBeamScheme::SimplySupported, TimberLoadPattern::UniformLoad), Ok(0.88));
        assert_eq!(Ntc2018.timber_effective_length_ratio(TimberBeamScheme::SimplySupported, TimberLoadPattern::MidspanPointLoad), Ok(0.74));
        assert_eq!(Ntc2018.timber_effective_length_ratio(TimberBeamScheme::Cantilever, TimberLoadPattern::UniformLoad), Ok(0.49));
        assert_eq!(Ntc2018.timber_effective_length_ratio(TimberBeamScheme::Cantilever, TimberLoadPattern::FreeEndPointLoad), Ok(0.78));
        assert_eq!(Ntc2018.timber_load_position_correction(TimberBeamScheme::Cantilever, TimberLoadPosition::CompressionEdge), Ok(-0.5));
        assert_eq!(Ntc2018.timber_load_position_correction(TimberBeamScheme::Cantilever, TimberLoadPosition::TensionEdge), Ok(2.0));
    }
}
