// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The subjects of a code of practice. Every rule left out answers with a refusal, never with a value.

use crate::{
    ActionKind, Answer, CapacityProtected, Choice, ChoiceId, CombinationAction, CombinationRule, ComponentInput, ConcreteJacketRule, ConstructionType,
    DriftLimit, DriftLimitKind, FoundationBearingFactors, FoundationResistanceFactors, GeotechnicalFactors, InclinedFootingLoad, JacketedConcrete,
    JointExposure, KnowledgeLevel, LimitStateSpectra, MasonryBearing, MasonryBearingEnhancement, MasonryBehaviour, MasonryBeside, MasonryChord,
    MasonryCondition, MasonryCurve, MasonryCurveLimit, MasonryCurveRule, MasonryDiagonal, MasonryEccentricities, MasonryImprovement, MasonryInterlocking,
    MasonryLintel, MasonryReference, MasonryReinforcedSection, MasonryReinforcedShear, MasonryResidual, MasonryShear, MasonryStepped, MasonryTension,
    MasonryWallBars, MasonryWallLimits, ModalMass, PileCorrelationFactors, PilePressure, PileResistanceFactors, PrincipalForces, PsiFactors, PushoverMode,
    RcAnchorage, RcAnchoredBar, RcBarPlace, RcBeamDetailingInput, RcColumnDetailingInput, RcCrackDemand, RcCrackVerdict, RcCrackWidth, RcCrackedTie,
    RcCyclicShear, RcCyclicShearResistance, RcDetailCheck, RcDetailRule, RcExistingJoint, RcPunchingBars, RcPunchingFaceResistance, RcPunchingResistance,
    RcPunchingSection, RcRedistributionLimits, RcSecondOrder, RcServiceCombination, RcServiceStressLimits, RcShearWithoutBars, RcShearWithoutBarsResistance,
    RcSlenderColumn, RcStartingBars, RcStirrupLayout, RcTruss, RcWallDetailingInput, Refusal, Ruled, SecondOrder, SecondaryMembers, SeismicLimitState,
    SeismicStructure, SiteHazard, SnowInput, SpectrumKind, SpectrumShape, SteelAngleLimits, SteelBeamColumnInteraction, SteelBeamColumnRatios, SteelBearing,
    SteelBearingResistance, SteelBlockTearing, SteelBlockTearingResistance, SteelBoltInteraction, SteelBoltResistance, SteelBoltShear, SteelFlangeShear,
    SteelHoleDistances, SteelJacket, SteelJacketLap, SteelLateralBuckling, SteelLateralReduction, SteelPlate, SteelReference, SteelShearSection, SteelTStub,
    SteelTStubResistance, SteelWebBuckling, SteelWebPanel, SteelWebReduction, StructureBehaviour, StructureBehaviourReading, TimberBeamScheme,
    TimberBracingParameters, TimberColumnType, TimberInteraction, TimberLoadPattern, TimberLoadPosition, TimberReduction, TimberSectionShape,
    TimberStressRatios, UsageClass, UseCategory, VerticalComponentLimits, WindCanopyPitches, WindInput, WindRoofPressure, WindSide,
};

/// Snow and wind.
pub trait ActionRules {
    /// Zones of the map of the snow, by the ids that `SnowInput` takes; none when the module has no map.
    fn snow_zones(&self) -> Vec<Choice> {
        Vec::new()
    }

    /// Zones of the map of the wind, by the ids that `WindInput` takes; none when the module has no map.
    fn wind_zones(&self) -> Vec<Choice> {
        Vec::new()
    }

    /// Terrains, or exposure categories, of the wind, by the ids that `WindInput::exposure` takes.
    fn wind_terrains(&self) -> Vec<Choice> {
        Vec::new()
    }

    fn snow_ground_load(&self, zone: &ChoiceId, altitude: f64) -> Answer<f64> {
        let _ = (zone, altitude);
        Err(Refusal::not_covered("snow ground load"))
    }

    /// Zero where the slope carries no snow.
    fn snow_shape_coefficient(&self, input: &SnowInput) -> Answer<f64> {
        let _ = input;
        Err(Refusal::not_covered("snow shape coefficient"))
    }

    /// Vertical, on the horizontal projection of the roof.
    fn snow_pressure(&self, input: &SnowInput) -> Answer<f64> {
        let _ = input;
        Err(Refusal::not_covered("snow pressure"))
    }

    fn wind_reference_velocity(&self, input: &WindInput) -> Answer<f64> {
        let _ = input;
        Err(Refusal::not_covered("wind reference velocity"))
    }

    fn wind_kinetic_pressure(&self, input: &WindInput) -> Answer<f64> {
        let _ = input;
        Err(Refusal::not_covered("wind kinetic pressure"))
    }

    fn wind_exposure_coefficient(&self, input: &WindInput) -> Answer<f64> {
        let _ = input;
        Err(Refusal::not_covered("wind exposure coefficient"))
    }

    fn wind_normal_pressure(&self, input: &WindInput, side: WindSide) -> Answer<f64> {
        let _ = (input, side);
        Err(Refusal::not_covered("wind normal pressure"))
    }

    fn wind_tangential_pressure(&self, input: &WindInput) -> Answer<f64> {
        let _ = input;
        Err(Refusal::not_covered("wind tangential pressure"))
    }

    /// Internal pressure coefficients to be considered, one at a time.
    fn wind_internal_coefficients(&self, input: &WindInput) -> Answer<Vec<f64>> {
        let _ = input;
        Err(Refusal::not_covered("wind internal pressure"))
    }

    /// The same on a circular plan, where the face that dominates has the coefficient of its own angle.
    fn wind_round_internal_coefficients(&self, input: &WindInput, diameter: f64) -> Answer<Vec<f64>> {
        let _ = (input, diameter);
        Err(Refusal::not_covered("wind internal pressure on a circular plan"))
    }

    /// The same when the largest openings are in the roof, whose sides are given: `None` when they are not there. The coefficients go
    /// with the pressure at the height of the building.
    fn wind_roof_internal_coefficients(&self, input: &WindInput, roof: &[WindSide]) -> Answer<Option<Vec<f64>>> {
        let _ = (input, roof);
        Ok(None)
    }

    /// Every case to be considered for one direction: each sign of the roof with each internal pressure, or with the pitches of a
    /// canopy pushed together and one at a time.
    fn wind_states(&self, input: &WindInput) -> Answer<Vec<WindInput>> {
        if input.canopy_blockage.is_some() {
            let pitches = [WindCanopyPitches::Both, WindCanopyPitches::Windward, WindCanopyPitches::Leeward];
            let signs = [WindRoofPressure::Suction, WindRoofPressure::Pressure];
            let states = signs.into_iter().flat_map(|roof_pressure| pitches.map(|canopy_pitches| WindInput { roof_pressure, canopy_pitches, ..input.clone() }));
            return Ok(states.collect());
        }
        Ok(closed_states(input, input.openings.map(|_| self.wind_internal_coefficients(input)).transpose()?))
    }

    /// The same with the largest openings in the roof, `None` when they are not there: the internal pressure goes with the sign of the
    /// roof.
    fn wind_roof_states(&self, input: &WindInput, roof: &[WindSide]) -> Answer<Option<Vec<WindInput>>> {
        if input.openings.is_none() || input.canopy_blockage.is_some() {
            return Ok(None);
        }
        let mut states = Vec::new();
        for roof_pressure in [WindRoofPressure::Suction, WindRoofPressure::Pressure] {
            let state = WindInput { roof_pressure, ..input.clone() };
            let Some(internal) = self.wind_roof_internal_coefficients(&state, roof)? else { return Ok(None) };
            states.extend(internal.into_iter().map(|found| WindInput { internal_pressure_coefficient: Some(found), ..state.clone() }));
        }
        Ok(Some(states))
    }

    /// The same for a building on a circular plan.
    fn wind_round_states(&self, input: &WindInput, diameter: f64) -> Answer<Vec<WindInput>> {
        Ok(closed_states(input, input.openings.map(|_| self.wind_round_internal_coefficients(input, diameter)).transpose()?))
    }
}

/// Each sign of the roof with each internal pressure, or with the one of the input.
fn closed_states(input: &WindInput, internal: Option<Vec<f64>>) -> Vec<WindInput> {
    let internal = internal.map_or_else(|| vec![input.internal_pressure_coefficient], |found| found.into_iter().map(Some).collect());
    let state = |roof_pressure| internal.iter().map(move |internal| WindInput { roof_pressure, internal_pressure_coefficient: *internal, ..input.clone() });
    state(WindRoofPressure::Suction).chain(state(WindRoofPressure::Pressure)).collect()
}

/// Partial and combination factors.
pub trait CombinationRules {
    /// The action with the partial factors of its kind.
    fn combination_action(&self, case: usize, kind: ActionKind, psi: PsiFactors) -> Answer<CombinationAction> {
        let _ = (case, kind, psi);
        Err(Refusal::not_covered("partial factors of the actions"))
    }

    fn use_category_factors(&self, category: UseCategory) -> Answer<PsiFactors> {
        let _ = category;
        Err(Refusal::not_covered("combination factors of the categories of use"))
    }

    /// What multiplies an action in a combination; `leading` is the variable action that the others go with.
    fn action_factor(&self, action: &CombinationAction, rule: CombinationRule, leading: bool) -> Answer<f64> {
        let _ = (action, rule, leading);
        Err(Refusal::not_covered("combinations of the actions"))
    }

    fn allows_custom_partial_factors(&self) -> bool {
        false
    }
}

pub trait ExistingBuildingRules {
    fn existing_knowledge_factor(&self, level: KnowledgeLevel) -> Answer<f64> {
        let _ = level;
        Err(Refusal::not_covered("confidence factor of an existing building"))
    }

    /// Types of existing masonry, by the ids that the rules below take.
    fn masonry_types(&self) -> Vec<Choice> {
        Vec::new()
    }

    fn masonry_reference(&self, masonry: &ChoiceId) -> Answer<MasonryReference> {
        let _ = masonry;
        Err(Refusal::not_covered("reference values of existing masonry"))
    }

    fn masonry_improvement(&self, condition: &MasonryCondition) -> Answer<MasonryImprovement> {
        let _ = condition;
        Err(Refusal::not_covered("state and strengthening of existing masonry"))
    }

    fn concrete_jacket(&self) -> Answer<ConcreteJacketRule> {
        Err(Refusal::not_covered("jackets of reinforced concrete"))
    }

    /// Whether a jacket of reinforced concrete has in its thickness its cover, stirrups and bars; `reach` is how far from its face the
    /// innermost bar goes.
    fn concrete_jacket_thickness(&self, thickness: f64, reach: f64) -> Answer<RcDetailCheck> {
        let _ = (thickness, reach);
        Err(Refusal::not_covered("thickness of the jackets of reinforced concrete"))
    }

    /// Strength of the concrete within a steel jacket over the one it has without; `concrete_strength` is the mean one of the tests over
    /// the confidence factor.
    fn steel_jacket_confinement(&self, jacket: &SteelJacket, concrete_strength: f64) -> Answer<f64> {
        let _ = (jacket, concrete_strength);
        Err(Refusal::not_covered("columns confined by steel jackets"))
    }

    /// The same concrete up to its greatest strain.
    fn steel_jacketed_concrete(&self, jacket: &SteelJacket, concrete_strength: f64) -> Answer<JacketedConcrete> {
        let _ = (jacket, concrete_strength);
        Err(Refusal::not_covered("strains of concrete within steel jackets"))
    }

    /// Whether a steel jacket holds the lap of the bars.
    fn steel_jacket_holds_lap(&self, lap: &SteelJacketLap) -> Answer<bool> {
        let _ = lap;
        Err(Refusal::not_covered("laps held by steel jackets"))
    }

    /// Shear that a steel jacket adds to the resistance of the member, along the side whose effective depth is given.
    fn steel_jacket_shear(&self, jacket: &SteelJacket, effective_depth: f64, cot_theta: f64) -> Answer<f64> {
        let _ = (jacket, effective_depth, cot_theta);
        Err(Refusal::not_covered("shear of concrete with steel jackets"))
    }
}

pub trait SeismicRules {
    /// Topographic categories, by the ids that `topographic_factor` takes.
    fn topographic_categories(&self) -> Vec<Choice> {
        Vec::new()
    }

    /// Greatest amplification of a topographic category, at the top of the relief.
    fn topographic_factor(&self, category: &ChoiceId) -> Answer<f64> {
        let _ = category;
        Err(Refusal::not_covered("topographic amplification"))
    }

    /// Categories of the subsoil, by the ids that the rules below take.
    fn soil_categories(&self) -> Vec<Choice> {
        Vec::new()
    }

    /// Amplification of the horizontal acceleration by the subsoil alone.
    fn stratigraphic_factor(&self, hazard: SiteHazard, soil: &ChoiceId) -> Answer<f64> {
        let _ = (hazard, soil);
        Err(Refusal::not_covered("stratigraphic amplification"))
    }

    /// `topographic` is the factor of the site, already between the foot and the top of the relief.
    fn horizontal_spectrum_shape(&self, hazard: SiteHazard, soil: &ChoiceId, topographic: f64) -> Answer<SpectrumShape> {
        let _ = (hazard, soil, topographic);
        Err(Refusal::not_covered("horizontal response spectrum"))
    }

    fn vertical_spectrum_shape(&self, hazard: SiteHazard, soil: &ChoiceId, topographic: f64) -> Answer<SpectrumShape> {
        let _ = (hazard, soil, topographic);
        Err(Refusal::not_covered("vertical response spectrum"))
    }

    /// Ordinate at a period of a shape that this module gave.
    fn spectral_acceleration(&self, shape: &SpectrumShape, hazard: SiteHazard, kind: SpectrumKind, period: f64) -> Answer<f64> {
        let _ = (shape, hazard, kind, period);
        Err(Refusal::not_covered("ordinates of the response spectrum"))
    }

    /// Structural behaviours that a design can choose, by the ids that `limit_state_spectra` takes.
    fn structural_behaviours(&self) -> Vec<Choice> {
        Vec::new()
    }

    /// Whether the structure of a behaviour is designed to dissipate.
    fn dissipates(&self, structural_behaviour: &ChoiceId) -> Answer<bool> {
        let _ = structural_behaviour;
        Err(Refusal::not_covered("structural behaviours"))
    }

    /// The spectra of a limit state for the behaviour factors along x and y; those it does not admit are refused. Without a
    /// structural behaviour the limits are those common to all.
    fn limit_state_spectra(&self, limit_state: SeismicLimitState, structural: Option<&ChoiceId>, behaviour: [f64; 2]) -> Answer<LimitStateSpectra> {
        let _ = (limit_state, structural, behaviour);
        Err(Refusal::not_covered("spectra of the seismic limit states"))
    }

    /// The greatest q of an existing structure that is not of masonry, without a justification of its own.
    fn existing_behaviour(&self, structure: SeismicStructure) -> Answer<f64> {
        let _ = structure;
        Err(Refusal::not_covered("behaviour factor of an existing structure"))
    }

    fn secondary_members(&self) -> Answer<SecondaryMembers> {
        Err(Refusal::not_covered("members that carry weight alone"))
    }

    /// Refuses a q0, an αu/α1 or a kw that the code does not give to the structure.
    fn structure_behaviour(&self, behaviour: &StructureBehaviour) -> Answer<StructureBehaviourReading> {
        let _ = behaviour;
        Err(Refusal::not_covered("behaviour factor of a structure"))
    }

    /// The factor of q for the regularity in elevation, of an existing building of masonry or of any other.
    fn elevation_regularity_factor(&self, regular: bool, existing_masonry: bool) -> Answer<f64> {
        let _ = (regular, existing_masonry);
        Err(Refusal::not_covered("behaviour factor of the buildings irregular in elevation"))
    }

    fn drift_limit(&self, kind: DriftLimitKind, usage: UsageClass) -> Answer<DriftLimit> {
        let _ = (kind, usage);
        Err(Refusal::not_covered("limits of the storey drift"))
    }

    /// Whether the resistance of the structural elements is checked under the earthquake of a limit state.
    fn strength_due(&self, usage: UsageClass, limit_state: SeismicLimitState) -> Answer<bool> {
        let _ = (usage, limit_state);
        Err(Refusal::not_covered("limit states of the seismic strength"))
    }

    /// γRd; `ductility` is one of the ids "High" and "Medium".
    fn overstrength_factor(&self, protected: CapacityProtected, ductility: &ChoiceId) -> Answer<f64> {
        let _ = (protected, ductility);
        Err(Refusal::not_covered("overstrength factors of the capacity design"))
    }

    fn vertical_component_limits(&self) -> Answer<VerticalComponentLimits> {
        Err(Refusal::not_covered("vertical component of the earthquake"))
    }

    /// The share of the effects of the other components that goes with the whole ones of the leading component.
    fn directional_share(&self) -> Answer<f64> {
        Err(Refusal::not_covered("combination of the components of the earthquake"))
    }

    /// Accidental eccentricity of the masses, over the dimension of the building across the action. `irregular_infills` when
    /// it has to cover infills irregular in plan too.
    fn accidental_eccentricity(&self, irregular_infills: bool) -> Answer<f64> {
        let _ = irregular_infills;
        Err(Refusal::not_covered("accidental eccentricity of the masses"))
    }

    /// The part of the vertical loads of an action that is a mass in the seismic analyses. A code that reduces ψ2 by storey wants
    /// `storey_factor` of the action; the others do not read it.
    fn seismic_mass_factor(&self, action: &CombinationAction) -> Answer<f64> {
        let _ = action;
        Err(Refusal::not_covered("seismic masses of the loads"))
    }

    /// Greatest acceleration of a component that is not structural, over g, before its own behaviour factor.
    fn component_acceleration(&self, input: &ComponentInput) -> Answer<f64> {
        let _ = input;
        Err(Refusal::not_covered("seismic acceleration of the components that are not structural"))
    }

    fn modal_mass(&self) -> Answer<ModalMass> {
        Err(Refusal::not_covered("modes of the modal analysis"))
    }

    /// Whether the lateral forces can stand for the modal analysis; `corners` are TC and TD, `regular` is in elevation.
    fn admits_lateral_forces(&self, period: f64, corners: [f64; 2], regular: bool) -> Answer<bool> {
        let _ = (period, corners, regular);
        Err(Refusal::not_covered("limits of the static seismic analysis"))
    }

    /// First period from the displacement of the top under the vertical loads applied horizontally.
    fn approximate_period(&self, displacement: f64) -> Answer<f64> {
        let _ = displacement;
        Err(Refusal::not_covered("approximate period"))
    }

    fn second_order(&self, theta: f64) -> Answer<SecondOrder> {
        let _ = theta;
        Err(Refusal::not_covered("second-order effects of the earthquake"))
    }

    /// The displacements over those of the linear analysis with the design spectrum.
    fn displacement_ductility(&self, behaviour_factor: f64, period: f64, corner_period: f64) -> Answer<f64> {
        let _ = (behaviour_factor, period, corner_period);
        Err(Refusal::not_covered("displacements from the design spectrum"))
    }

    /// Its least and greatest value at a limit state where the period is not known; `behaviour` is q along x and y.
    fn displacement_ductility_range(&self, limit_state: SeismicLimitState, behaviour: [f64; 2]) -> Answer<[f64; 2]> {
        let _ = (limit_state, behaviour);
        Err(Refusal::not_covered("displacements from the design spectrum"))
    }

    /// The principal forces of a pushover.
    fn pushover_forces(&self, mode: &PushoverMode) -> Answer<PrincipalForces> {
        let _ = mode;
        Err(Refusal::not_covered("forces of the nonlinear static analysis"))
    }

    /// The λ factor of the equivalent static analysis; `levels` is the number of storeys above the base.
    fn static_seismic_lambda(&self, period: f64, characteristic_period: Option<f64>, levels: usize) -> Answer<f64> {
        let _ = (period, characteristic_period, levels);
        Err(Refusal::not_covered("lambda of the static seismic analysis"))
    }
}

pub trait TimberRules {
    fn timber_bracing_parameters(&self) -> Answer<TimberBracingParameters> {
        Err(Refusal::not_covered("bracing of timber members"))
    }

    /// Free length of a column whose sway is prevented by bracing, from the height of its storey; `None` where the code
    /// leaves it to an analysis.
    fn timber_braced_free_length(&self, storey: f64) -> Answer<Option<f64>> {
        let _ = storey;
        Err(Refusal::not_covered("free length of a braced timber column"))
    }

    fn timber_effective_length_ratio(&self, scheme: TimberBeamScheme, pattern: TimberLoadPattern) -> Answer<f64> {
        let _ = (scheme, pattern);
        Err(Refusal::not_covered("effective length of a timber beam"))
    }

    fn timber_load_position_correction(&self, scheme: TimberBeamScheme, position: TimberLoadPosition) -> Answer<f64> {
        let _ = (scheme, position);
        Err(Refusal::not_covered("height of the load on a timber beam"))
    }

    /// Service classes, by the ids that `timber_strength_factor` and `timber_creep_factor` take.
    fn timber_service_classes(&self) -> Vec<Choice> {
        Vec::new()
    }

    /// Load durations, by the ids that `timber_strength_factor` takes.
    fn timber_load_durations(&self) -> Vec<Choice> {
        Vec::new()
    }

    /// kmod.
    fn timber_strength_factor(&self, service: &ChoiceId, duration: &ChoiceId) -> Answer<f64> {
        let _ = (service, duration);
        Err(Refusal::not_covered("strength of timber by load duration and humidity"))
    }

    /// kdef.
    fn timber_creep_factor(&self, service: &ChoiceId) -> Answer<f64> {
        let _ = service;
        Err(Refusal::not_covered("creep of timber"))
    }

    /// kh of the bending strength, from the depth in the plane of bending.
    fn timber_size_factor(&self, depth: f64, kind: TimberColumnType) -> Answer<f64> {
        let _ = (depth, kind);
        Err(Refusal::not_covered("size effect on the strength of timber"))
    }

    /// Axial force and bending about both axes.
    fn timber_interaction(&self, ratios: TimberStressRatios, shape: TimberSectionShape) -> Answer<TimberInteraction> {
        let _ = (ratios, shape);
        Err(Refusal::not_covered("axial force and bending of a timber section"))
    }

    /// Of the shear strength against torsion. `width` is the lesser side.
    fn timber_torsion_factor(&self, shape: TimberSectionShape, width: f64, depth: f64) -> Answer<f64> {
        let _ = (shape, width, depth);
        Err(Refusal::not_covered("torsion of a timber section"))
    }

    /// The section holds when it is at most 1. Each ratio is stress over strength.
    fn timber_shear_torsion(&self, shear: f64, torsion: f64) -> Answer<f64> {
        let _ = (shear, torsion);
        Err(Refusal::not_covered("shear and torsion of a timber section"))
    }

    /// Of the compression strength.
    fn timber_column_reduction(&self, relative_slenderness: f64, kind: TimberColumnType) -> Answer<TimberReduction> {
        let _ = (relative_slenderness, kind);
        Err(Refusal::not_covered("buckling of a timber column"))
    }

    /// Critical bending stress of a rectangular beam between torsional restraints; `elastic_modulus` is the 5% fractile.
    fn timber_beam_critical_stress(&self, width: f64, depth: f64, elastic_modulus: f64, effective_length: f64) -> Answer<f64> {
        let _ = (width, depth, elastic_modulus, effective_length);
        Err(Refusal::not_covered("lateral buckling of a timber beam"))
    }

    /// Of the bending strength.
    fn timber_beam_reduction(&self, relative_slenderness: f64) -> Answer<TimberReduction> {
        let _ = relative_slenderness;
        Err(Refusal::not_covered("lateral buckling of a timber beam"))
    }

    /// Instantaneous, final and net final, to be compared with `timber_deflection_limits`, from those of the permanent and of the variable
    /// actions; `psi2` is of the leading variable one.
    fn timber_deflections(&self, permanent: f64, variable: f64, camber: f64, psi2: f64, creep_factor: f64) -> Answer<[f64; 3]> {
        let _ = (permanent, variable, camber, psi2, creep_factor);
        Err(Refusal::not_covered("deflections of a timber beam"))
    }

    /// Span over the greatest instantaneous, final and net final deflection, where the project gives none.
    fn timber_deflection_limits(&self) -> Answer<[f64; 3]> {
        Err(Refusal::not_covered("deflection limits of timber members"))
    }

    /// kcr: share of the width that resists the shear. `shear_strength` is the characteristic one.
    fn timber_crack_factor(&self, shear_strength: f64, kind: TimberColumnType) -> Answer<f64> {
        let _ = (shear_strength, kind);
        Err(Refusal::not_covered("cracks of a timber section in shear"))
    }

    /// Column buckling and lateral buckling together, each ratio already divided by its reduction: the member holds when it is at most 1.
    fn timber_buckling_interaction(&self, axial: f64, bending: [f64; 2], shape: TimberSectionShape) -> Answer<f64> {
        let _ = (axial, bending, shape);
        Err(Refusal::not_covered("buckling of a timber member under axial force and bending"))
    }
}

pub trait MasonryRules {
    /// qa of an infill under the earthquake across it.
    fn infill_behaviour_factor(&self) -> Answer<f64> {
        Err(Refusal::not_covered("behaviour factor of the infills"))
    }

    /// Characteristic, under the vertical load.
    fn masonry_shear_strength(&self, wall: &MasonryShear) -> Answer<f64> {
        let _ = wall;
        Err(Refusal::not_covered("shear strength of masonry"))
    }

    /// Of the vertical load on a wall of this height, from its construction alone.
    fn masonry_execution_eccentricity(&self, height: f64) -> Answer<f64> {
        let _ = height;
        Err(Refusal::not_covered("eccentricity of the load on a masonry wall"))
    }

    /// `load` is the eccentricity of the load on top and `moment` that of the horizontal actions.
    fn masonry_eccentricities(&self, height: f64, load: f64, moment: f64) -> Answer<MasonryEccentricities> {
        let _ = (height, load, moment);
        Err(Refusal::not_covered("eccentricity of the load on a masonry wall"))
    }

    /// Of the compression strength; `eccentricity_ratio` is 6e/t. `NotAdmitted` where the code allows no load.
    fn masonry_axial_reduction(&self, slenderness: f64, eccentricity_ratio: f64) -> Answer<f64> {
        let _ = (slenderness, eccentricity_ratio);
        Err(Refusal::not_covered("slenderness of a masonry wall"))
    }

    /// Beyond them the check fails at any load.
    fn masonry_wall_limits(&self) -> Answer<MasonryWallLimits> {
        Err(Refusal::not_covered("slenderness of a masonry wall"))
    }

    /// Uniform stress of the compressed zone over the design strength.
    fn masonry_stress_block(&self) -> Answer<f64> {
        Err(Refusal::not_covered("bending of a masonry wall in its plane"))
    }

    /// Design strength in direct tension; zero where no net tension is carried.
    fn masonry_tension_strength(&self) -> Answer<f64> {
        Err(Refusal::not_covered("net tension of masonry"))
    }

    /// Under a concentrated load.
    fn masonry_bearing_enhancement(&self, load: &MasonryBearing) -> Answer<MasonryBearingEnhancement> {
        let _ = load;
        Err(Refusal::not_covered("concentrated loads on masonry"))
    }

    /// Diagonal capacity and that of the flexural mechanism; `shear_strength` is the design one without vertical load.
    fn masonry_coupling_beam_shear(&self, shear_strength: f64, height: f64, thickness: f64, moment_capacity: f64, span: f64) -> Answer<[f64; 2]> {
        let _ = (shear_strength, height, thickness, moment_capacity, span);
        Err(Refusal::not_covered("masonry coupling beams"))
    }

    /// Compression along a spandrel that an element beside it balances with its tensile `capacity`; `strength` is that of the
    /// masonry in compression along its courses.
    fn masonry_tied_compression(&self, capacity: f64, strength: f64, height: f64, thickness: f64) -> Answer<f64> {
        let _ = (capacity, strength, height, thickness);
        Err(Refusal::not_covered("masonry coupling beams with an element in tension"))
    }

    /// Tension that the ends of a spandrel of an existing wall take from the blocks they share with the piers.
    fn masonry_interlocking_tension(&self, end: &MasonryInterlocking) -> Answer<MasonryTension> {
        let _ = end;
        Err(Refusal::not_covered("tension in the spandrels of an existing masonry"))
    }

    /// Shear that cracks a panel of an existing masonry along its diagonal.
    fn masonry_diagonal_shear(&self, panel: &MasonryDiagonal) -> Answer<f64> {
        let _ = panel;
        Err(Refusal::not_covered("diagonal cracking of an existing masonry"))
    }

    /// Shear that cracks a panel of a regular existing masonry along its joints or through its blocks.
    fn masonry_stepped_shear(&self, panel: &MasonryStepped) -> Answer<f64> {
        let _ = panel;
        Err(Refusal::not_covered("stepped cracking of an existing masonry"))
    }

    /// Greatest rotation of the chord at an end of a pier or of a spandrel, at the limit state of collapse.
    fn masonry_chord_rotation(&self, chord: &MasonryChord) -> Answer<f64> {
        let _ = chord;
        Err(Refusal::not_covered("chord rotations of masonry"))
    }

    /// Shear that a spandrel keeps over a lintel once it is cracked.
    fn masonry_residual_shear(&self, lintel: MasonryLintel) -> Answer<MasonryResidual> {
        let _ = lintel;
        Err(Refusal::not_covered("residual shear of the spandrels of an existing masonry"))
    }

    /// Mean shear strength of a new masonry without vertical load, from its characteristic one.
    fn masonry_mean_shear_strength(&self, characteristic: f64) -> Answer<f64> {
        let _ = characteristic;
        Err(Refusal::not_covered("mean strengths of masonry"))
    }

    fn masonry_reinforced_section(&self) -> Answer<MasonryReinforcedSection> {
        Err(Refusal::not_covered("bending of a reinforced masonry"))
    }

    /// Least and greatest bars of a wall of reinforced masonry, each with its clause.
    fn masonry_reinforcement_detailing(&self, bars: &MasonryWallBars) -> Answer<Vec<RcDetailCheck>> {
        let _ = bars;
        Err(Refusal::not_covered("detailing of reinforced masonry"))
    }

    /// Shear strength of a wall of reinforced masonry.
    fn masonry_reinforced_shear(&self, wall: &MasonryReinforcedShear) -> Answer<f64> {
        let _ = wall;
        Err(Refusal::not_covered("shear of a reinforced masonry"))
    }

    /// The greatest αu/α1 that a building takes without a nonlinear analysis; a q0 or an αu/α1 that the code does not give to it is refused.
    fn masonry_behaviour(&self, behaviour: &MasonryBehaviour) -> Answer<f64> {
        let _ = behaviour;
        Err(Refusal::not_covered("behaviour factor of a building of masonry"))
    }

    /// The greatest q of a structure of another material that resists the earthquake with walls of masonry; refused where a linear analysis or that q
    /// is not admitted.
    fn masonry_beside(&self, beside: &MasonryBeside) -> Answer<f64> {
        let _ = beside;
        Err(Refusal::not_covered("behaviour factor of a masonry with another structure"))
    }

    /// As `masonry_reinforced_section`, of a wall with what confines it.
    fn masonry_confined_section(&self) -> Answer<MasonryReinforcedSection> {
        Err(Refusal::not_covered("strengths of a confined masonry"))
    }

    /// Of an existing building of masonry, or of a new one.
    fn masonry_curve_rule(&self, existing: bool) -> Answer<MasonryCurveRule> {
        let _ = existing;
        Err(Refusal::not_covered("capacity curve of a building of masonry"))
    }

    fn masonry_curve_limit(&self, curve: &MasonryCurve) -> Answer<MasonryCurveLimit> {
        let _ = curve;
        Err(Refusal::not_covered("capacity curve of a building of masonry"))
    }
}

pub trait FoundationRules {
    /// From the angle of friction of the soil.
    fn foundation_bearing_factors(&self, friction_angle: f64) -> Answer<FoundationBearingFactors> {
        let _ = friction_angle;
        Err(Refusal::not_covered("bearing capacity of a footing"))
    }

    /// On cohesion, overburden and weight of the soil.
    fn foundation_inclination_factors(&self, load: &InclinedFootingLoad) -> Answer<[f64; 3]> {
        let _ = load;
        Err(Refusal::not_covered("inclined load on a footing"))
    }

    /// Of footings, and of the building against sliding and overturning.
    fn foundation_resistance_factors(&self) -> Answer<FoundationResistanceFactors> {
        Err(Refusal::not_covered("resistance of foundations"))
    }

    /// Sets M1 and M2 on the soil, R1 to R4 on the resistance of piles.
    fn geotechnical_factors(&self) -> Answer<GeotechnicalFactors> {
        Err(Refusal::not_covered("design approaches of foundations"))
    }

    /// Ways of making a pile, by the ids that `pile_resistance_factors` takes.
    fn pile_installations(&self) -> Vec<Choice> {
        Vec::new()
    }

    fn pile_resistance_factors(&self, installation: &ChoiceId) -> Answer<PileResistanceFactors> {
        let _ = installation;
        Err(Refusal::not_covered("resistance of piles"))
    }

    /// Partial factor on the resistance of a pile to a force across it.
    fn pile_lateral_factor(&self) -> Answer<f64> {
        Err(Refusal::not_covered("resistance of piles across their axis"))
    }

    /// Greatest pressure of the ground on a pile pushed across it; `None` where the code leaves it to the designer.
    fn pile_lateral_pressure(&self, drained: bool) -> Answer<Option<PilePressure>> {
        let _ = drained;
        Err(Refusal::not_covered("pressure of the ground across a pile"))
    }

    /// Whether the resistance of piles across their axis is less in a group: how much is of the designer.
    fn pile_lateral_group(&self) -> Answer<bool> {
        Err(Refusal::not_covered("groups of piles pushed across their axis"))
    }

    fn pile_correlation_factors(&self, investigated_verticals: u32) -> Answer<PileCorrelationFactors> {
        let _ = investigated_verticals;
        Err(Refusal::not_covered("resistance of piles"))
    }
}

/// Sections and members of steel.
pub trait SteelRules {
    fn steel_reference(&self) -> Answer<SteelReference> {
        Err(Refusal::not_covered("reference steel of the slenderness limits"))
    }

    /// Slenderness over ε, ε² for a round tube, up to which a plate is in classes 1, 2 and 3.
    fn steel_plate_limits(&self, plate: SteelPlate) -> Answer<[f64; 3]> {
        let _ = plate;
        Err(Refusal::not_covered("classes of steel sections"))
    }

    /// Beyond them an angle is in class 4.
    fn steel_angle_limits(&self) -> Answer<SteelAngleLimits> {
        Err(Refusal::not_covered("classes of steel angles"))
    }

    /// kσ.
    fn steel_plate_buckling_coefficient(&self, plate: SteelPlate) -> Answer<f64> {
        let _ = plate;
        Err(Refusal::not_covered("effective steel plates"))
    }

    /// ρ: effective share of a plate in class 4, at its normalised slenderness.
    fn steel_plate_reduction(&self, plate: SteelPlate, slenderness: f64) -> Answer<f64> {
        let _ = (plate, slenderness);
        Err(Refusal::not_covered("effective steel plates"))
    }

    /// Of the effective width of a plate partly in tension, the share at its compressed edge; the rest is at the neutral axis.
    fn steel_effective_edge_share(&self) -> Answer<f64> {
        Err(Refusal::not_covered("effective steel plates"))
    }

    /// To be compared with the design yield stress.
    fn steel_equivalent_stress(&self, normal: f64, shear: f64) -> Answer<f64> {
        let _ = (normal, shear);
        Err(Refusal::not_covered("stresses in steel"))
    }

    /// Share of the plastic moment left by a shear, over its resistance.
    fn steel_moment_left_by_shear(&self, shear: f64) -> Answer<f64> {
        let _ = shear;
        Err(Refusal::not_covered("plastic resistance of steel sections"))
    }

    /// Share of the plastic moment about one axis left by an axial force, over its resistance. `web_share` is what the flanges leave of
    /// the area of a doubly symmetric I profile in class 1 or 2; none for any other section.
    fn steel_moment_left_by_axial(&self, axial: f64, weak_axis: bool, web_share: Option<f64>) -> Answer<f64> {
        let _ = (axial, weak_axis, web_share);
        Err(Refusal::not_covered("plastic resistance of steel sections"))
    }

    /// Of the axial force and of the two moments, each over its plastic resistance: the section holds up to 1.
    fn steel_plastic_interaction(&self, axial: f64, bending: [f64; 2]) -> Answer<f64> {
        let _ = (axial, bending);
        Err(Refusal::not_covered("plastic resistance of steel sections"))
    }

    /// Curves of buckling, by the ids the rules below take.
    fn steel_buckling_curves(&self) -> Vec<Choice> {
        Vec::new()
    }

    /// χ at a normalised slenderness.
    fn steel_column_reduction(&self, curve: &ChoiceId, slenderness: f64) -> Answer<f64> {
        let _ = (curve, slenderness);
        Err(Refusal::not_covered("buckling of a steel column"))
    }

    /// False when the member is too stocky, or its force too small a share of the critical one.
    fn steel_column_buckling_due(&self, slenderness: f64, critical_ratio: f64) -> Answer<bool> {
        let _ = (slenderness, critical_ratio);
        Err(Refusal::not_covered("buckling of a steel column"))
    }

    /// Greatest l0/i of a compressed member.
    fn steel_slenderness_limit(&self, secondary: bool) -> Answer<f64> {
        let _ = secondary;
        Err(Refusal::not_covered("slenderness of steel members"))
    }

    /// kc of a linear diagram, from the lesser end moment over the greater, with their signs.
    fn steel_moment_shape(&self, end_ratio: f64) -> Answer<f64> {
        let _ = end_ratio;
        Err(Refusal::not_covered("lateral buckling of steel beams"))
    }

    /// The curve of lateral buckling when the project gives none.
    fn steel_lateral_curve(&self, i_or_h_profile: bool, height_over_width: f64) -> Answer<ChoiceId> {
        let _ = (i_or_h_profile, height_over_width);
        Err(Refusal::not_covered("lateral buckling of steel beams"))
    }

    /// χLT.
    fn steel_lateral_reduction(&self, curve: &ChoiceId, member: SteelLateralBuckling) -> Answer<SteelLateralReduction> {
        let _ = (curve, member);
        Err(Refusal::not_covered("lateral buckling of steel beams"))
    }

    /// Uniform moment as heavy as a diagram, from its mean and its greatest.
    fn steel_equivalent_moment(&self, mean: f64, greatest: f64) -> Answer<f64> {
        let _ = (mean, greatest);
        Err(Refusal::not_covered("buckling of a steel member in compression and bending"))
    }

    /// The same for end moments alone, of one sign when the same side is in tension.
    fn steel_equivalent_end_moment(&self, greater: f64, lesser: f64) -> Answer<f64> {
        let _ = (greater, lesser);
        Err(Refusal::not_covered("buckling of a steel member in compression and bending"))
    }

    /// Buckling in compression and bending: the member holds up to 1.
    fn steel_beam_column(&self, ratios: SteelBeamColumnRatios) -> Answer<SteelBeamColumnInteraction> {
        let _ = ratios;
        Err(Refusal::not_covered("buckling of a steel member in compression and bending"))
    }

    /// hw/(tw·ε) beyond which a web can buckle in shear. `stiffened` is kτ of a web with stiffeners.
    fn steel_web_slenderness_limit(&self, hardening: f64, stiffened: Option<f64>) -> Answer<f64> {
        let _ = (hardening, stiffened);
        Err(Refusal::not_covered("shear buckling of steel webs"))
    }

    /// χw.
    fn steel_web_reduction(&self, web: SteelWebBuckling) -> Answer<SteelWebReduction> {
        let _ = web;
        Err(Refusal::not_covered("shear buckling of steel webs"))
    }

    /// `stiffness` is bf·tf²·fyf/(tw·hw²·fyw), `moment_ratio` the moment over that of the flanges alone.
    fn steel_flange_shear(&self, stiffness: f64, moment_ratio: f64) -> Answer<SteelFlangeShear> {
        let _ = (stiffness, moment_ratio);
        Err(Refusal::not_covered("shear buckling of steel webs"))
    }

    /// Width of flange that works with a web, on each side, over ε·tf.
    fn steel_web_flange_outstand(&self) -> Answer<f64> {
        Err(Refusal::not_covered("shear buckling of steel webs"))
    }

    /// Shear areas along y and z.
    fn steel_shear_areas(&self, section: SteelShearSection) -> Answer<[f64; 2]> {
        let _ = section;
        Err(Refusal::not_covered("shear of steel sections"))
    }

    /// kτ.
    fn steel_web_shear_coefficient(&self, panel: SteelWebPanel) -> Answer<f64> {
        let _ = panel;
        Err(Refusal::not_covered("shear buckling of steel webs"))
    }

    /// What a hole exceeds its bolt by, when the project does not say.
    fn steel_hole_clearance(&self, diameter: f64) -> Answer<f64> {
        let _ = diameter;
        Err(Refusal::not_covered("holes of bolted joints"))
    }

    fn steel_hole_distances(&self, hole: f64, thickness: f64, exposure: JointExposure) -> Answer<SteelHoleDistances> {
        let _ = (hole, thickness, exposure);
        Err(Refusal::not_covered("holes of bolted joints"))
    }

    /// Classes of bolts, by the ids the rules below take.
    fn steel_bolt_classes(&self) -> Vec<Choice> {
        Vec::new()
    }

    /// The class is one of `steel_bolt_classes`.
    fn steel_bolt_shear(&self, class: &ChoiceId, bolt: SteelBoltShear) -> Answer<SteelBoltResistance> {
        let _ = (class, bolt);
        Err(Refusal::not_covered("bolts in shear"))
    }

    fn steel_bolt_tension(&self, class: &ChoiceId, ultimate_strength: f64, stressed_area: f64, partial_factor: f64) -> Answer<SteelBoltResistance> {
        let _ = (class, ultimate_strength, stressed_area, partial_factor);
        Err(Refusal::not_covered("bolts in tension"))
    }

    /// Of the shear and of the tension, each over its resistance.
    fn steel_bolt_interaction(&self, shear: f64, tension: f64) -> Answer<SteelBoltInteraction> {
        let _ = (shear, tension);
        Err(Refusal::not_covered("bolts in shear and tension"))
    }

    fn steel_bearing(&self, plate: SteelBearing) -> Answer<SteelBearingResistance> {
        let _ = plate;
        Err(Refusal::not_covered("bearing of bolts on a plate"))
    }

    /// Diameter a bolt is pulled through a plate on, from the width across the flats of its nut.
    fn steel_punching_diameter(&self, across_flats: f64) -> Answer<f64> {
        let _ = across_flats;
        Err(Refusal::not_covered("punching of bolted plates"))
    }

    /// Resistance of a plate to a bolt pulled through it, on `steel_punching_diameter`.
    fn steel_plate_punching(&self, diameter: f64, thickness: f64, ultimate_strength: f64, partial_factor: f64) -> Answer<f64> {
        let _ = (diameter, thickness, ultimate_strength, partial_factor);
        Err(Refusal::not_covered("punching of bolted plates"))
    }

    /// Resistance in tension of a section short of its holes.
    fn steel_net_tension(&self, net_area: f64, ultimate_strength: f64, partial_factor: f64) -> Answer<f64> {
        let _ = (net_area, ultimate_strength, partial_factor);
        Err(Refusal::not_covered("net sections of bolted plates"))
    }

    /// Resistance in shear of a section short of its holes.
    fn steel_net_shear(&self, net_area: f64, ultimate_strength: f64, partial_factor: f64) -> Answer<f64> {
        let _ = (net_area, ultimate_strength, partial_factor);
        Err(Refusal::not_covered("shear of net sections of bolted plates"))
    }

    /// Resistance in tension of a whole plate.
    fn steel_plate_tension(&self, area: f64, yield_strength: f64, partial_factor: f64) -> Answer<f64> {
        let _ = (area, yield_strength, partial_factor);
        Err(Refusal::not_covered("tension of joint plates"))
    }

    /// Resistance in shear at yield: of a plate, of the stiffeners of a joint together, of a web that does not buckle, of a
    /// section over its shear area.
    fn steel_plate_shear(&self, area: f64, yield_strength: f64, partial_factor: f64) -> Answer<f64> {
        let _ = (area, yield_strength, partial_factor);
        Err(Refusal::not_covered("yielding of steel in shear"))
    }

    /// Thickness a base plate needs to stand out by `cantilever` over a contact pressure.
    fn steel_base_plate_thickness(&self, cantilever: f64, pressure: f64, yield_strength: f64, partial_factor: f64) -> Answer<f64> {
        let _ = (cantilever, pressure, yield_strength, partial_factor);
        Err(Refusal::not_covered("bending of base plates"))
    }

    fn steel_block_tearing(&self, block: SteelBlockTearing) -> Answer<SteelBlockTearingResistance> {
        let _ = block;
        Err(Refusal::not_covered("block tearing of bolted plates"))
    }

    /// βw, from the yield strength of the grade.
    fn steel_weld_factor(&self, yield_strength: f64) -> Answer<f64> {
        let _ = yield_strength;
        Err(Refusal::not_covered("fillet welds"))
    }

    /// Resistance of a full-penetration weld over that of the weaker part it joins.
    fn steel_full_penetration_factor(&self) -> Answer<f64> {
        Err(Refusal::not_covered("full-penetration welds"))
    }

    /// Resistance of the throat of fillet welds in any direction.
    fn steel_fillet_weld(&self, throat_area: f64, ultimate_strength: f64, weld_factor: f64, partial_factor: f64) -> Answer<f64> {
        let _ = (throat_area, ultimate_strength, weld_factor, partial_factor);
        Err(Refusal::not_covered("fillet welds"))
    }

    fn steel_t_stub(&self, stub: SteelTStub) -> Answer<SteelTStubResistance> {
        let _ = stub;
        Err(Refusal::not_covered("T-stubs of bolted joints"))
    }
}

/// Sections and members of reinforced concrete.
pub trait ConcreteRules {
    /// Shares of the characteristic strengths.
    fn concrete_stress_limits(&self, combination: RcServiceCombination) -> Answer<RcServiceStressLimits> {
        let _ = combination;
        Err(Refusal::not_covered("stresses of reinforced concrete in service"))
    }

    /// Conditions of the environment, by the ids that `concrete_crack_verdict` takes.
    fn concrete_environments(&self) -> Vec<Choice> {
        Vec::new()
    }

    /// Of the concrete in tension around the bars of a section in bending.
    fn concrete_effective_tension_depth(&self, height: f64, effective_depth: f64, neutral_axis: f64) -> Answer<f64> {
        let _ = (height, effective_depth, neutral_axis);
        Err(Refusal::not_covered("cracks of reinforced concrete"))
    }

    fn concrete_crack_width(&self, tie: &RcCrackedTie) -> Answer<RcCrackWidth> {
        let _ = tie;
        Err(Refusal::not_covered("cracks of reinforced concrete"))
    }

    fn concrete_crack_verdict(&self, demand: &RcCrackDemand) -> Answer<RcCrackVerdict> {
        let _ = demand;
        Err(Refusal::not_covered("cracks of reinforced concrete"))
    }

    /// How much of the curvature is that of the cracked section; `coefficient` is that of the duration of the load.
    fn concrete_cracked_share(&self, coefficient: f64, cracking_moment: f64, moment: f64) -> Answer<f64> {
        let _ = (coefficient, cracking_moment, moment);
        Err(Refusal::not_covered("deflection of reinforced concrete"))
    }

    /// Between the curvatures of the section uncracked and wholly cracked, at the share of the cracked one.
    fn concrete_effective_curvature(&self, uncracked: f64, cracked: f64, share: f64) -> Answer<f64> {
        let _ = (uncracked, cracked, share);
        Err(Refusal::not_covered("deflection of reinforced concrete"))
    }

    fn concrete_deflection_limit(&self, span: f64) -> Answer<f64> {
        let _ = span;
        Err(Refusal::not_covered("deflection of reinforced concrete"))
    }

    fn concrete_truss(&self) -> Answer<RcTruss> {
        Err(Refusal::not_covered("shear of reinforced concrete with stirrups"))
    }

    /// Of the struts, from the mean compression over the design strength.
    fn concrete_strut_factor(&self, compression_ratio: f64) -> Answer<f64> {
        let _ = compression_ratio;
        Err(Refusal::not_covered("shear of reinforced concrete with stirrups"))
    }

    fn concrete_shear_without_bars(&self, section: &RcShearWithoutBars) -> Answer<RcShearWithoutBarsResistance> {
        let _ = section;
        Err(Refusal::not_covered("shear of reinforced concrete without stirrups"))
    }

    /// Of the tube that carries the torsion of a solid section.
    fn concrete_torsion_wall_thickness(&self, area: f64, perimeter: f64, cover_to_bar_center: f64) -> Answer<f64> {
        let _ = (area, perimeter, cover_to_bar_center);
        Err(Refusal::not_covered("torsion of reinforced concrete"))
    }

    /// The struts hold when it is at most 1. Each ratio is demand over the capacity of the struts.
    fn concrete_strut_interaction(&self, shear: f64, torsion: f64) -> Answer<f64> {
        let _ = (shear, torsion);
        Err(Refusal::not_covered("shear and torsion of reinforced concrete"))
    }

    fn concrete_cyclic_shear(&self, member: &RcCyclicShear) -> Answer<RcCyclicShearResistance> {
        let _ = member;
        Err(Refusal::not_covered("cyclic shear of reinforced concrete"))
    }

    /// On the perimeter of the column.
    fn concrete_punching_face(&self, slab: &RcPunchingSection) -> Answer<RcPunchingFaceResistance> {
        let _ = slab;
        Err(Refusal::not_covered("punching of a slab"))
    }

    /// Of the concrete alone, around an interior column.
    fn concrete_punching_interior(&self, slab: &RcPunchingSection) -> Answer<RcPunchingResistance> {
        let _ = slab;
        Err(Refusal::not_covered("punching of a slab"))
    }

    fn concrete_punching_bars(&self, effective_depth: f64, steel_design_strength: f64) -> Answer<RcPunchingBars> {
        let _ = (effective_depth, steel_design_strength);
        Err(Refusal::not_covered("bars for the punching of a slab"))
    }

    /// Of the axial force of a compressed column.
    fn concrete_least_eccentricity(&self, effective_length: f64) -> Answer<f64> {
        let _ = effective_length;
        Err(Refusal::not_covered("least eccentricity of a concrete column"))
    }

    fn concrete_second_order(&self, column: &RcSlenderColumn) -> Answer<RcSecondOrder> {
        let _ = column;
        Err(Refusal::not_covered("buckling of a concrete column"))
    }

    /// Joint shear stresses that crack and that crush the concrete.
    fn concrete_existing_joint_strengths(&self, joint: &RcExistingJoint) -> Answer<[f64; 2]> {
        let _ = joint;
        Err(Refusal::not_covered("joints of an existing concrete building"))
    }

    fn concrete_redistribution_limits(&self) -> Answer<RcRedistributionLimits> {
        Err(Refusal::not_covered("redistribution between concrete walls"))
    }
}

/// Bars of concrete members as laid.
pub trait DetailingRules {
    /// The rules that the data of the beam do not allow to check are left out.
    fn beam_detailing(&self, beam: &RcBeamDetailingInput) -> Answer<Vec<RcDetailCheck>> {
        let _ = beam;
        Err(Refusal::not_covered("detailing of a concrete beam"))
    }

    /// The rules due for this beam that its data do not allow to check.
    fn beam_detailing_missing(&self, beam: &RcBeamDetailingInput) -> Answer<Vec<RcDetailRule>> {
        let _ = beam;
        Err(Refusal::not_covered("detailing of a concrete beam"))
    }

    /// The rules that the data of the column do not allow to check are left out.
    fn column_detailing(&self, column: &RcColumnDetailingInput) -> Answer<Vec<RcDetailCheck>> {
        let _ = column;
        Err(Refusal::not_covered("detailing of a concrete column"))
    }

    /// The rules due for this column that its data do not allow to check.
    fn column_detailing_missing(&self, column: &RcColumnDetailingInput) -> Answer<Vec<RcDetailRule>> {
        let _ = column;
        Err(Refusal::not_covered("detailing of a concrete column"))
    }

    /// Of a dissipative structure.
    fn wall_detailing(&self, wall: &RcWallDetailingInput) -> Answer<Vec<RcDetailCheck>> {
        let _ = wall;
        Err(Refusal::not_covered("detailing of a concrete wall"))
    }

    /// Area of the bars in tension.
    fn least_beam_bars(&self, concrete_tensile_strength: f64, steel_yield_strength: f64, tension_width: f64, effective_depth: f64) -> Answer<f64> {
        let _ = (concrete_tensile_strength, steel_yield_strength, tension_width, effective_depth);
        Err(Refusal::not_covered("least bars of a concrete beam"))
    }

    /// Area of all the bars.
    fn least_column_bars(&self, axial_compression: f64, steel_design_strength: f64, concrete_area: f64) -> Answer<f64> {
        let _ = (axial_compression, steel_design_strength, concrete_area);
        Err(Refusal::not_covered("least bars of a concrete column"))
    }

    /// Greatest spacing of stirrups whose legs have `area` in all.
    fn beam_stirrup_spacing(&self, width: f64, effective_depth: f64, area: f64) -> Answer<f64> {
        let _ = (width, effective_depth, area);
        Err(Refusal::not_covered("stirrups of a concrete beam"))
    }

    fn column_stirrup_spacing(&self, least_bar: f64) -> Answer<f64> {
        let _ = least_bar;
        Err(Refusal::not_covered("stirrups of a concrete column"))
    }

    /// Area by unit of length of one leg of the stirrups that carry both, from what each asks of it alone.
    fn shear_torsion_stirrups(&self, shear: f64, torsion: f64) -> Answer<f64> {
        let _ = (shear, torsion);
        Err(Refusal::not_covered("stirrups for shear and torsion together"))
    }

    /// From the face of the joint.
    fn dissipative_beam_length(&self, height: f64, ductility: &ChoiceId) -> Answer<f64> {
        let _ = (height, ductility);
        Err(Refusal::not_covered("dissipative zones of a concrete beam"))
    }

    /// At each end.
    fn dissipative_column_length(&self, depth: f64, clear_height: f64) -> Answer<f64> {
        let _ = (depth, clear_height);
        Err(Refusal::not_covered("dissipative zones of a concrete column"))
    }

    fn dissipative_beam_stirrup_spacing(&self, effective_depth: f64, least_bar: f64, stirrup_diameter: f64, ductility: &ChoiceId) -> Answer<f64> {
        let _ = (effective_depth, least_bar, stirrup_diameter, ductility);
        Err(Refusal::not_covered("dissipative zones of a concrete beam"))
    }

    fn dissipative_column_stirrup_spacing(&self, least_side: f64, least_bar: f64, ductility: &ChoiceId) -> Answer<f64> {
        let _ = (least_side, least_bar, ductility);
        Err(Refusal::not_covered("dissipative zones of a concrete column"))
    }

    /// Effective mechanical ratio of the stirrups of a column, or of the edge of a wall, that makes a check of its ductility needless.
    fn confinement_requirement(&self, wall: bool, curvature_demand: f64, normalized_axial: f64, yield_strain: f64, width_ratio: f64) -> Answer<Ruled<f64>> {
        let _ = (wall, curvature_demand, normalized_axial, yield_strain, width_ratio);
        Err(Refusal::not_covered("confinement of a dissipative zone"))
    }

    /// Mechanical ratio of the stirrups at the base of the building.
    fn least_confinement_ratio(&self, ductility: &ChoiceId) -> Answer<f64> {
        let _ = ductility;
        Err(Refusal::not_covered("confinement of a dissipative zone"))
    }

    /// Whether the concrete around a bar holds it well.
    fn bar_well_bonded(&self, place: &RcBarPlace) -> Answer<bool> {
        let _ = place;
        Err(Refusal::not_covered("bond of a bar by its place in the pour"))
    }

    fn bar_anchorage(&self, bar: &RcAnchoredBar) -> Answer<RcAnchorage> {
        let _ = bar;
        Err(Refusal::not_covered("anchorage of a bar"))
    }

    fn starting_bars(&self) -> Answer<RcStartingBars> {
        Err(Refusal::not_covered("bars that concrete members start from"))
    }

    fn stirrup_layout(&self) -> Answer<RcStirrupLayout> {
        Err(Refusal::not_covered("hooks and first stirrup"))
    }
}

/// Environment and concrete cover.
pub trait DurabilityRules {
    /// The environment, for this code, of an exposure class of EN 206.
    fn exposure_environment(&self, class: &ChoiceId) -> Answer<ChoiceId> {
        let _ = class;
        Err(Refusal::not_covered("environments of the exposure classes"))
    }

    /// Design life in years, for a project that does not give it.
    fn nominal_life(&self, construction: ConstructionType) -> Answer<f64> {
        let _ = construction;
        Err(Refusal::not_covered("nominal life of the construction"))
    }

    /// Of ordinary bars, with the tolerance of their laying; `plate` is a slab or a wall.
    fn nominal_cover(&self, environment: &ChoiceId, concrete_strength: f64, plate: bool, nominal_life: f64) -> Answer<f64> {
        let _ = (environment, concrete_strength, plate, nominal_life);
        Err(Refusal::not_covered("nominal cover"))
    }
}
