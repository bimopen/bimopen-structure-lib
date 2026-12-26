// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Written by tests/interface.rs of structure-norm-api from the sources of that crate: not to be changed by hand.

use super::exports::bimopen::structure_norm as subjects;
use super::{Module, To, wit};
use bimopen_structure_norm_api::*;

impl<N: NormPlugin + Default> subjects::code::Guest for Module<N> {
    fn descriptor() -> wit::NormDescriptor {
        N::default().descriptor().to()
    }
}

impl<N: NormPlugin + Default> subjects::action_rules::Guest for Module<N> {
    fn snow_zones() -> Vec<wit::Choice> {
        N::default().snow_zones().to()
    }

    fn wind_zones() -> Vec<wit::Choice> {
        N::default().wind_zones().to()
    }

    fn wind_terrains() -> Vec<wit::Choice> {
        N::default().wind_terrains().to()
    }

    fn snow_ground_load(zone: wit::ChoiceId, altitude: f64) -> Result<f64, wit::Refusal> {
        let zone: ChoiceId = zone.to();
        let altitude: f64 = altitude.to();
        N::default().snow_ground_load(&zone, altitude).to()
    }

    fn snow_shape_coefficient(input: wit::SnowInput) -> Result<f64, wit::Refusal> {
        let input: SnowInput = input.to();
        N::default().snow_shape_coefficient(&input).to()
    }

    fn snow_pressure(input: wit::SnowInput) -> Result<f64, wit::Refusal> {
        let input: SnowInput = input.to();
        N::default().snow_pressure(&input).to()
    }

    fn wind_reference_velocity(input: wit::WindInput) -> Result<f64, wit::Refusal> {
        let input: WindInput = input.to();
        N::default().wind_reference_velocity(&input).to()
    }

    fn wind_kinetic_pressure(input: wit::WindInput) -> Result<f64, wit::Refusal> {
        let input: WindInput = input.to();
        N::default().wind_kinetic_pressure(&input).to()
    }

    fn wind_exposure_coefficient(input: wit::WindInput) -> Result<f64, wit::Refusal> {
        let input: WindInput = input.to();
        N::default().wind_exposure_coefficient(&input).to()
    }

    fn wind_normal_pressure(input: wit::WindInput, side: wit::WindSide) -> Result<f64, wit::Refusal> {
        let input: WindInput = input.to();
        let side: WindSide = side.to();
        N::default().wind_normal_pressure(&input, side).to()
    }

    fn wind_tangential_pressure(input: wit::WindInput) -> Result<f64, wit::Refusal> {
        let input: WindInput = input.to();
        N::default().wind_tangential_pressure(&input).to()
    }

    fn wind_internal_coefficients(input: wit::WindInput) -> Result<Vec<f64>, wit::Refusal> {
        let input: WindInput = input.to();
        N::default().wind_internal_coefficients(&input).to()
    }

    fn wind_round_internal_coefficients(input: wit::WindInput, diameter: f64) -> Result<Vec<f64>, wit::Refusal> {
        let input: WindInput = input.to();
        let diameter: f64 = diameter.to();
        N::default().wind_round_internal_coefficients(&input, diameter).to()
    }

    fn wind_roof_internal_coefficients(input: wit::WindInput, roof: Vec<wit::WindSide>) -> Result<Option<Vec<f64>>, wit::Refusal> {
        let input: WindInput = input.to();
        let roof: Vec<WindSide> = roof.to();
        N::default().wind_roof_internal_coefficients(&input, &roof).to()
    }

    fn wind_states(input: wit::WindInput) -> Result<Vec<wit::WindInput>, wit::Refusal> {
        let input: WindInput = input.to();
        N::default().wind_states(&input).to()
    }

    fn wind_roof_states(input: wit::WindInput, roof: Vec<wit::WindSide>) -> Result<Option<Vec<wit::WindInput>>, wit::Refusal> {
        let input: WindInput = input.to();
        let roof: Vec<WindSide> = roof.to();
        N::default().wind_roof_states(&input, &roof).to()
    }

    fn wind_round_states(input: wit::WindInput, diameter: f64) -> Result<Vec<wit::WindInput>, wit::Refusal> {
        let input: WindInput = input.to();
        let diameter: f64 = diameter.to();
        N::default().wind_round_states(&input, diameter).to()
    }
}

impl<N: NormPlugin + Default> subjects::combination_rules::Guest for Module<N> {
    fn combination_action(case: u64, kind: wit::ActionKind, psi: wit::PsiFactors) -> Result<wit::CombinationAction, wit::Refusal> {
        let case: usize = case.to();
        let kind: ActionKind = kind.to();
        let psi: PsiFactors = psi.to();
        N::default().combination_action(case, kind, psi).to()
    }

    fn use_category_factors(category: wit::UseCategory) -> Result<wit::PsiFactors, wit::Refusal> {
        let category: UseCategory = category.to();
        N::default().use_category_factors(category).to()
    }

    fn action_factor(action: wit::CombinationAction, rule: wit::CombinationRule, leading: bool) -> Result<f64, wit::Refusal> {
        let action: CombinationAction = action.to();
        let rule: CombinationRule = rule.to();
        let leading: bool = leading.to();
        N::default().action_factor(&action, rule, leading).to()
    }

    fn allows_custom_partial_factors() -> bool {
        N::default().allows_custom_partial_factors().to()
    }
}

impl<N: NormPlugin + Default> subjects::existing_building_rules::Guest for Module<N> {
    fn existing_knowledge_factor(level: wit::KnowledgeLevel) -> Result<f64, wit::Refusal> {
        let level: KnowledgeLevel = level.to();
        N::default().existing_knowledge_factor(level).to()
    }

    fn masonry_types() -> Vec<wit::Choice> {
        N::default().masonry_types().to()
    }

    fn masonry_reference(masonry: wit::ChoiceId) -> Result<wit::MasonryReference, wit::Refusal> {
        let masonry: ChoiceId = masonry.to();
        N::default().masonry_reference(&masonry).to()
    }

    fn masonry_improvement(condition: wit::MasonryCondition) -> Result<wit::MasonryImprovement, wit::Refusal> {
        let condition: MasonryCondition = condition.to();
        N::default().masonry_improvement(&condition).to()
    }

    fn concrete_jacket() -> Result<wit::ConcreteJacketRule, wit::Refusal> {
        N::default().concrete_jacket().to()
    }

    fn concrete_jacket_thickness(thickness: f64, reach: f64) -> Result<wit::RcDetailCheck, wit::Refusal> {
        let thickness: f64 = thickness.to();
        let reach: f64 = reach.to();
        N::default().concrete_jacket_thickness(thickness, reach).to()
    }

    fn steel_jacket_confinement(jacket: wit::SteelJacket, concrete_strength: f64) -> Result<f64, wit::Refusal> {
        let jacket: SteelJacket = jacket.to();
        let concrete_strength: f64 = concrete_strength.to();
        N::default().steel_jacket_confinement(&jacket, concrete_strength).to()
    }

    fn steel_jacketed_concrete(jacket: wit::SteelJacket, concrete_strength: f64) -> Result<wit::JacketedConcrete, wit::Refusal> {
        let jacket: SteelJacket = jacket.to();
        let concrete_strength: f64 = concrete_strength.to();
        N::default().steel_jacketed_concrete(&jacket, concrete_strength).to()
    }

    fn steel_jacket_holds_lap(lap: wit::SteelJacketLap) -> Result<bool, wit::Refusal> {
        let lap: SteelJacketLap = lap.to();
        N::default().steel_jacket_holds_lap(&lap).to()
    }

    fn steel_jacket_shear(jacket: wit::SteelJacket, effective_depth: f64, cot_theta: f64) -> Result<f64, wit::Refusal> {
        let jacket: SteelJacket = jacket.to();
        let effective_depth: f64 = effective_depth.to();
        let cot_theta: f64 = cot_theta.to();
        N::default().steel_jacket_shear(&jacket, effective_depth, cot_theta).to()
    }
}

impl<N: NormPlugin + Default> subjects::seismic_rules::Guest for Module<N> {
    fn topographic_categories() -> Vec<wit::Choice> {
        N::default().topographic_categories().to()
    }

    fn topographic_factor(category: wit::ChoiceId) -> Result<f64, wit::Refusal> {
        let category: ChoiceId = category.to();
        N::default().topographic_factor(&category).to()
    }

    fn soil_categories() -> Vec<wit::Choice> {
        N::default().soil_categories().to()
    }

    fn stratigraphic_factor(hazard: wit::SiteHazard, soil: wit::ChoiceId) -> Result<f64, wit::Refusal> {
        let hazard: SiteHazard = hazard.to();
        let soil: ChoiceId = soil.to();
        N::default().stratigraphic_factor(hazard, &soil).to()
    }

    fn horizontal_spectrum_shape(hazard: wit::SiteHazard, soil: wit::ChoiceId, topographic: f64) -> Result<wit::SpectrumShape, wit::Refusal> {
        let hazard: SiteHazard = hazard.to();
        let soil: ChoiceId = soil.to();
        let topographic: f64 = topographic.to();
        N::default().horizontal_spectrum_shape(hazard, &soil, topographic).to()
    }

    fn vertical_spectrum_shape(hazard: wit::SiteHazard, soil: wit::ChoiceId, topographic: f64) -> Result<wit::SpectrumShape, wit::Refusal> {
        let hazard: SiteHazard = hazard.to();
        let soil: ChoiceId = soil.to();
        let topographic: f64 = topographic.to();
        N::default().vertical_spectrum_shape(hazard, &soil, topographic).to()
    }

    fn spectral_acceleration(shape: wit::SpectrumShape, hazard: wit::SiteHazard, kind: wit::SpectrumKind, period: f64) -> Result<f64, wit::Refusal> {
        let shape: SpectrumShape = shape.to();
        let hazard: SiteHazard = hazard.to();
        let kind: SpectrumKind = kind.to();
        let period: f64 = period.to();
        N::default().spectral_acceleration(&shape, hazard, kind, period).to()
    }

    fn structural_behaviours() -> Vec<wit::Choice> {
        N::default().structural_behaviours().to()
    }

    fn dissipates(structural_behaviour: wit::ChoiceId) -> Result<bool, wit::Refusal> {
        let structural_behaviour: ChoiceId = structural_behaviour.to();
        N::default().dissipates(&structural_behaviour).to()
    }

    fn limit_state_spectra(limit_state: wit::SeismicLimitState, structural: Option<wit::ChoiceId>, behaviour: (f64, f64)) -> Result<wit::LimitStateSpectra, wit::Refusal> {
        let limit_state: SeismicLimitState = limit_state.to();
        let structural: Option<ChoiceId> = structural.to();
        let behaviour: [f64; 2] = behaviour.to();
        N::default().limit_state_spectra(limit_state, structural.as_ref(), behaviour).to()
    }

    fn existing_behaviour(structure: wit::SeismicStructure) -> Result<f64, wit::Refusal> {
        let structure: SeismicStructure = structure.to();
        N::default().existing_behaviour(structure).to()
    }

    fn secondary_members() -> Result<wit::SecondaryMembers, wit::Refusal> {
        N::default().secondary_members().to()
    }

    fn structure_behaviour(behaviour: wit::StructureBehaviour) -> Result<wit::StructureBehaviourReading, wit::Refusal> {
        let behaviour: StructureBehaviour = behaviour.to();
        N::default().structure_behaviour(&behaviour).to()
    }

    fn elevation_regularity_factor(regular: bool, existing_masonry: bool) -> Result<f64, wit::Refusal> {
        let regular: bool = regular.to();
        let existing_masonry: bool = existing_masonry.to();
        N::default().elevation_regularity_factor(regular, existing_masonry).to()
    }

    fn drift_limit(kind: wit::DriftLimitKind, usage: wit::UsageClass) -> Result<wit::DriftLimit, wit::Refusal> {
        let kind: DriftLimitKind = kind.to();
        let usage: UsageClass = usage.to();
        N::default().drift_limit(kind, usage).to()
    }

    fn strength_due(usage: wit::UsageClass, limit_state: wit::SeismicLimitState) -> Result<bool, wit::Refusal> {
        let usage: UsageClass = usage.to();
        let limit_state: SeismicLimitState = limit_state.to();
        N::default().strength_due(usage, limit_state).to()
    }

    fn overstrength_factor(protected: wit::CapacityProtected, ductility: wit::ChoiceId) -> Result<f64, wit::Refusal> {
        let protected: CapacityProtected = protected.to();
        let ductility: ChoiceId = ductility.to();
        N::default().overstrength_factor(protected, &ductility).to()
    }

    fn vertical_component_limits() -> Result<wit::VerticalComponentLimits, wit::Refusal> {
        N::default().vertical_component_limits().to()
    }

    fn directional_share() -> Result<f64, wit::Refusal> {
        N::default().directional_share().to()
    }

    fn accidental_eccentricity(irregular_infills: bool) -> Result<f64, wit::Refusal> {
        let irregular_infills: bool = irregular_infills.to();
        N::default().accidental_eccentricity(irregular_infills).to()
    }

    fn seismic_mass_factor(action: wit::CombinationAction) -> Result<f64, wit::Refusal> {
        let action: CombinationAction = action.to();
        N::default().seismic_mass_factor(&action).to()
    }

    fn component_acceleration(input: wit::ComponentInput) -> Result<f64, wit::Refusal> {
        let input: ComponentInput = input.to();
        N::default().component_acceleration(&input).to()
    }

    fn modal_mass() -> Result<wit::ModalMass, wit::Refusal> {
        N::default().modal_mass().to()
    }

    fn admits_lateral_forces(period: f64, corners: (f64, f64), regular: bool) -> Result<bool, wit::Refusal> {
        let period: f64 = period.to();
        let corners: [f64; 2] = corners.to();
        let regular: bool = regular.to();
        N::default().admits_lateral_forces(period, corners, regular).to()
    }

    fn approximate_period(displacement: f64) -> Result<f64, wit::Refusal> {
        let displacement: f64 = displacement.to();
        N::default().approximate_period(displacement).to()
    }

    fn second_order(theta: f64) -> Result<wit::SecondOrder, wit::Refusal> {
        let theta: f64 = theta.to();
        N::default().second_order(theta).to()
    }

    fn displacement_ductility(behaviour_factor: f64, period: f64, corner_period: f64) -> Result<f64, wit::Refusal> {
        let behaviour_factor: f64 = behaviour_factor.to();
        let period: f64 = period.to();
        let corner_period: f64 = corner_period.to();
        N::default().displacement_ductility(behaviour_factor, period, corner_period).to()
    }

    fn displacement_ductility_range(limit_state: wit::SeismicLimitState, behaviour: (f64, f64)) -> Result<(f64, f64), wit::Refusal> {
        let limit_state: SeismicLimitState = limit_state.to();
        let behaviour: [f64; 2] = behaviour.to();
        N::default().displacement_ductility_range(limit_state, behaviour).to()
    }

    fn pushover_forces(mode: wit::PushoverMode) -> Result<wit::PrincipalForces, wit::Refusal> {
        let mode: PushoverMode = mode.to();
        N::default().pushover_forces(&mode).to()
    }

    fn static_seismic_lambda(period: f64, characteristic_period: Option<f64>, levels: u64) -> Result<f64, wit::Refusal> {
        let period: f64 = period.to();
        let characteristic_period: Option<f64> = characteristic_period.to();
        let levels: usize = levels.to();
        N::default().static_seismic_lambda(period, characteristic_period, levels).to()
    }
}

impl<N: NormPlugin + Default> subjects::capacity_design_rules::Guest for Module<N> {
    fn capacity_checks(ductility: Option<wit::ChoiceId>) -> Result<wit::CapacityChecks, wit::Refusal> {
        let ductility: Option<ChoiceId> = ductility.to();
        N::default().capacity_checks(ductility.as_ref()).to()
    }

    fn overstrength_choice(protected: wit::CapacityProtected, ductility: wit::ChoiceId) -> Result<Option<wit::OverstrengthChoice>, wit::Refusal> {
        let protected: CapacityProtected = protected.to();
        let ductility: ChoiceId = ductility.to();
        N::default().overstrength_choice(protected, &ductility).to()
    }

    fn seismic_axial_ratio(wall: bool, ductility: wit::ChoiceId) -> Result<f64, wit::Refusal> {
        let wall: bool = wall.to();
        let ductility: ChoiceId = ductility.to();
        N::default().seismic_axial_ratio(wall, &ductility).to()
    }

    fn column_foot_as_top() -> Result<bool, wit::Refusal> {
        N::default().column_foot_as_top().to()
    }

    fn required_column_moment(beams: f64, overstrength: f64) -> Result<f64, wit::Refusal> {
        let beams: f64 = beams.to();
        let overstrength: f64 = overstrength.to();
        N::default().required_column_moment(beams, overstrength).to()
    }

    fn lesser_column_with_beams() -> Result<bool, wit::Refusal> {
        N::default().lesser_column_with_beams().to()
    }

    fn hierarchy_at_last_storey(protected: wit::CapacityProtected, single_storey: bool) -> Result<Option<wit::Clause>, wit::Refusal> {
        let protected: CapacityProtected = protected.to();
        let single_storey: bool = single_storey.to();
        N::default().hierarchy_at_last_storey(protected, single_storey).to()
    }

    fn beam_diagonals(zone: wit::CyclicBeamShear, ductility: wit::ChoiceId) -> Result<wit::BeamDiagonals, wit::Refusal> {
        let zone: CyclicBeamShear = zone.to();
        let ductility: ChoiceId = ductility.to();
        N::default().beam_diagonals(&zone, &ductility).to()
    }

    fn joint_strut(joint: wit::JointStrut) -> Result<wit::JointStrutResistance, wit::Refusal> {
        let joint: JointStrut = joint.to();
        N::default().joint_strut(&joint).to()
    }

    fn joint_confinement_stress(shear_stress: f64, tensile_strength: f64, axial_stress: f64) -> Result<f64, wit::Refusal> {
        let shear_stress: f64 = shear_stress.to();
        let tensile_strength: f64 = tensile_strength.to();
        let axial_stress: f64 = axial_stress.to();
        N::default().joint_confinement_stress(shear_stress, tensile_strength, axial_stress).to()
    }

    fn joint_tie_share(axial_ratio: f64) -> Result<f64, wit::Refusal> {
        let axial_ratio: f64 = axial_ratio.to();
        N::default().joint_tie_share(axial_ratio).to()
    }

    fn diaphragm_amplification() -> Result<f64, wit::Refusal> {
        N::default().diaphragm_amplification().to()
    }

    fn wall_is_slender(height: f64, length: f64) -> Result<bool, wit::Refusal> {
        let height: f64 = height.to();
        let length: f64 = length.to();
        N::default().wall_is_slender(height, length).to()
    }

    fn wall_dissipative_height(height: f64, length: f64, storeys: u32, storey_height: f64) -> Result<f64, wit::Refusal> {
        let height: f64 = height.to();
        let length: f64 = length.to();
        let storeys: u32 = storeys.to();
        let storey_height: f64 = storey_height.to();
        N::default().wall_dissipative_height(height, length, storeys, storey_height).to()
    }

    fn wall_flange_width(width: f64, height_above: f64, web_distance: f64) -> Result<f64, wit::Refusal> {
        let width: f64 = width.to();
        let height_above: f64 = height_above.to();
        let web_distance: f64 = web_distance.to();
        N::default().wall_flange_width(width, height_above, web_distance).to()
    }

    fn wall_shear_amplification(wall: wit::WallShearGrowth) -> Result<f64, wit::Refusal> {
        let wall: WallShearGrowth = wall.to();
        N::default().wall_shear_amplification(&wall).to()
    }

    fn wall_shear_envelope(wall_height: f64, base: f64, third: f64, height: f64) -> Result<f64, wit::Refusal> {
        let wall_height: f64 = wall_height.to();
        let base: f64 = base.to();
        let third: f64 = third.to();
        let height: f64 = height.to();
        N::default().wall_shear_envelope(wall_height, base, third, height).to()
    }

    fn weak_wall_shear_amplification(behaviour_factor: f64) -> Result<f64, wit::Refusal> {
        let behaviour_factor: f64 = behaviour_factor.to();
        N::default().weak_wall_shear_amplification(behaviour_factor).to()
    }

    fn weak_wall_axial_share(behaviour_factor: f64) -> Result<f64, wit::Refusal> {
        let behaviour_factor: f64 = behaviour_factor.to();
        N::default().weak_wall_axial_share(behaviour_factor).to()
    }

    fn wall_lever_ratio() -> Result<f64, wit::Refusal> {
        N::default().wall_lever_ratio().to()
    }

    fn wall_strut_factor() -> Result<f64, wit::Refusal> {
        N::default().wall_strut_factor().to()
    }

    fn wall_web(web: wit::WallWeb) -> Result<wit::WallWebResistance, wit::Refusal> {
        let web: WallWeb = web.to();
        N::default().wall_web(&web).to()
    }

    fn wall_sliding(plane: wit::WallSliding) -> Result<wit::WallSlidingResistance, wit::Refusal> {
        let plane: WallSliding = plane.to();
        N::default().wall_sliding(&plane).to()
    }

    fn curvature_ductility(behaviour_factor: f64, period: f64, corner_period: f64) -> Result<f64, wit::Refusal> {
        let behaviour_factor: f64 = behaviour_factor.to();
        let period: f64 = period.to();
        let corner_period: f64 = corner_period.to();
        N::default().curvature_ductility(behaviour_factor, period, corner_period).to()
    }

    fn dissipative_steel_axial_ratio(member: wit::DissipativeSteelMember) -> Result<Option<f64>, wit::Refusal> {
        let member: DissipativeSteelMember = member.to();
        N::default().dissipative_steel_axial_ratio(member).to()
    }

    fn dissipative_brace_slenderness(bracing: wit::SteelBracing, storeys: u32) -> Result<wit::BraceSlenderness, wit::Refusal> {
        let bracing: SteelBracing = bracing.to();
        let storeys: u32 = storeys.to();
        N::default().dissipative_brace_slenderness(bracing, storeys).to()
    }

    fn dissipative_brace_tubes() -> Result<wit::BraceTubes, wit::Refusal> {
        N::default().dissipative_brace_tubes().to()
    }

    fn dissipative_steel_class(ductility: wit::ChoiceId, behaviour_factor: f64) -> Result<u8, wit::Refusal> {
        let ductility: ChoiceId = ductility.to();
        let behaviour_factor: f64 = behaviour_factor.to();
        N::default().dissipative_steel_class(&ductility, behaviour_factor).to()
    }

    fn steel_link_limits(length: f64, capacity_ratio: f64, end_moment_ratio: f64) -> Result<wit::SteelLinkLimits, wit::Refusal> {
        let length: f64 = length.to();
        let capacity_ratio: f64 = capacity_ratio.to();
        let end_moment_ratio: f64 = end_moment_ratio.to();
        N::default().steel_link_limits(length, capacity_ratio, end_moment_ratio).to()
    }

    fn steel_link_rotation_demand(analysed: f64, ductility: f64) -> Result<f64, wit::Refusal> {
        let analysed: f64 = analysed.to();
        let ductility: f64 = ductility.to();
        N::default().steel_link_rotation_demand(analysed, ductility).to()
    }

    fn dissipative_steel_overstrength(yield_strength: f64) -> Result<f64, wit::Refusal> {
        let yield_strength: f64 = yield_strength.to();
        N::default().dissipative_steel_overstrength(yield_strength).to()
    }

    fn bracing_in_tension_alone(bracing: wit::SteelBracing) -> Result<bool, wit::Refusal> {
        let bracing: SteelBracing = bracing.to();
        N::default().bracing_in_tension_alone(bracing).to()
    }

    fn k_bracing_refused() -> Result<Option<wit::Clause>, wit::Refusal> {
        N::default().k_bracing_refused().to()
    }

    fn brace_area_difference() -> Result<Option<f64>, wit::Refusal> {
        N::default().brace_area_difference().to()
    }

    fn dissipative_brace_spread() -> Result<f64, wit::Refusal> {
        N::default().dissipative_brace_spread().to()
    }

    fn buckled_brace_share() -> Result<f64, wit::Refusal> {
        N::default().buckled_brace_share().to()
    }

    fn bolted_brace_net_area(yield_strength: f64, ultimate_strength: f64, partial_factors: (f64, f64)) -> Result<f64, wit::Refusal> {
        let yield_strength: f64 = yield_strength.to();
        let ultimate_strength: f64 = ultimate_strength.to();
        let partial_factors: [f64; 2] = partial_factors.to();
        N::default().bolted_brace_net_area(yield_strength, ultimate_strength, partial_factors).to()
    }

    fn steel_hinge_modulus(beam: bool, class: Option<u8>) -> Result<Option<wit::SteelHingeModulus>, wit::Refusal> {
        let beam: bool = beam.to();
        let class: Option<u8> = class.to();
        N::default().steel_hinge_modulus(beam, class).to()
    }

    fn steel_beam_overstrength(capacity: f64, still: f64, shaken: f64) -> Result<f64, wit::Refusal> {
        let capacity: f64 = capacity.to();
        let still: f64 = still.to();
        let shaken: f64 = shaken.to();
        N::default().steel_beam_overstrength(capacity, still, shaken).to()
    }

    fn dissipative_steel_shear_ratio() -> Result<f64, wit::Refusal> {
        N::default().dissipative_steel_shear_ratio().to()
    }

    fn steel_link_resistance(section: wit::SteelLinkSection) -> Result<wit::SteelLinkResistance, wit::Refusal> {
        let section: SteelLinkSection = section.to();
        N::default().steel_link_resistance(&section).to()
    }

    fn steel_link_left_by_axial(axial_ratio: f64) -> Result<(f64, f64), wit::Refusal> {
        let axial_ratio: f64 = axial_ratio.to();
        N::default().steel_link_left_by_axial(axial_ratio).to()
    }

    fn steel_link_greatest_length(axial_ratio: f64, axial_over_shear: f64, web_share: f64, capacity_ratio: f64) -> Result<Option<f64>, wit::Refusal> {
        let axial_ratio: f64 = axial_ratio.to();
        let axial_over_shear: f64 = axial_over_shear.to();
        let web_share: f64 = web_share.to();
        let capacity_ratio: f64 = capacity_ratio.to();
        N::default().steel_link_greatest_length(axial_ratio, axial_over_shear, web_share, capacity_ratio).to()
    }

    fn steel_link_hardening() -> Result<f64, wit::Refusal> {
        N::default().steel_link_hardening().to()
    }

    fn steel_link_stiffening(section: wit::SteelLinkSection, short: bool, long: bool, length_ratio: f64) -> Result<wit::SteelLinkStiffening, wit::Refusal> {
        let section: SteelLinkSection = section.to();
        let short: bool = short.to();
        let long: bool = long.to();
        let length_ratio: f64 = length_ratio.to();
        N::default().steel_link_stiffening(&section, short, long, length_ratio).to()
    }

    fn steel_link_middle_stiffening(section: wit::SteelLinkSection, short: bool, long: bool, length_ratio: f64, rotation: Option<f64>) -> Result<Option<wit::SteelLinkMiddleStiffening>, wit::Refusal> {
        let section: SteelLinkSection = section.to();
        let short: bool = short.to();
        let long: bool = long.to();
        let length_ratio: f64 = length_ratio.to();
        let rotation: Option<f64> = rotation.to();
        N::default().steel_link_middle_stiffening(&section, short, long, length_ratio, rotation).to()
    }

    fn steel_link_plates(short: bool, long: bool) -> Result<wit::SteelLinkPlates, wit::Refusal> {
        let short: bool = short.to();
        let long: bool = long.to();
        N::default().steel_link_plates(short, long).to()
    }

    fn steel_panel_plates(plates: wit::SteelPanelPlates) -> Result<f64, wit::Refusal> {
        let plates: SteelPanelPlates = plates.to();
        N::default().steel_panel_plates(&plates).to()
    }

    fn steel_pendulum(shape: wit::PendulumShape) -> Result<bool, wit::Refusal> {
        let shape: PendulumShape = shape.to();
        N::default().steel_pendulum(&shape).to()
    }

    fn steel_pendulum_behaviour(ductility: wit::ChoiceId) -> Result<f64, wit::Refusal> {
        let ductility: ChoiceId = ductility.to();
        N::default().steel_pendulum_behaviour(&ductility).to()
    }

    fn steel_pendulum_limits() -> Result<wit::PendulumLimits, wit::Refusal> {
        N::default().steel_pendulum_limits().to()
    }

    fn steel_pendulum_growth() -> Result<f64, wit::Refusal> {
        N::default().steel_pendulum_growth().to()
    }

    fn steel_link_spread() -> Result<f64, wit::Refusal> {
        N::default().steel_link_spread().to()
    }
}

impl<N: NormPlugin + Default> subjects::lateral_force_rules::Guest for Module<N> {
    fn lateral_force_shape(height: f64) -> Result<f64, wit::Refusal> {
        let height: f64 = height.to();
        N::default().lateral_force_shape(height).to()
    }
}

impl<N: NormPlugin + Default> subjects::nonlinear_rules::Guest for Module<N> {
    fn bilinear_rule() -> Result<wit::BilinearRule, wit::Refusal> {
        N::default().bilinear_rule().to()
    }

    fn inelastic_displacement(demand: wit::EquivalentDemand) -> Result<f64, wit::Refusal> {
        let demand: EquivalentDemand = demand.to();
        N::default().inelastic_displacement(&demand).to()
    }

    fn adaptive_distribution_due(torsional_period: f64, main_periods: (f64, f64)) -> Result<bool, wit::Refusal> {
        let torsional_period: f64 = torsional_period.to();
        let main_periods: [f64; 2] = main_periods.to();
        N::default().adaptive_distribution_due(torsional_period, main_periods).to()
    }
}

impl<N: NormPlugin + Default> subjects::wind_roof_rules::Guest for Module<N> {
    fn wind_roof_rule(input: wit::WindInput) -> Result<wit::WindRoofRule, wit::Refusal> {
        let input: WindInput = input.to();
        N::default().wind_roof_rule(&input).to()
    }
}

impl<N: NormPlugin + Default> subjects::timber_rules::Guest for Module<N> {
    fn timber_bracing_parameters() -> Result<wit::TimberBracingParameters, wit::Refusal> {
        N::default().timber_bracing_parameters().to()
    }

    fn timber_braced_free_length(storey: f64) -> Result<Option<f64>, wit::Refusal> {
        let storey: f64 = storey.to();
        N::default().timber_braced_free_length(storey).to()
    }

    fn timber_effective_length_ratio(scheme: wit::TimberBeamScheme, pattern: wit::TimberLoadPattern) -> Result<f64, wit::Refusal> {
        let scheme: TimberBeamScheme = scheme.to();
        let pattern: TimberLoadPattern = pattern.to();
        N::default().timber_effective_length_ratio(scheme, pattern).to()
    }

    fn timber_load_position_correction(scheme: wit::TimberBeamScheme, position: wit::TimberLoadPosition) -> Result<f64, wit::Refusal> {
        let scheme: TimberBeamScheme = scheme.to();
        let position: TimberLoadPosition = position.to();
        N::default().timber_load_position_correction(scheme, position).to()
    }

    fn timber_service_classes() -> Vec<wit::Choice> {
        N::default().timber_service_classes().to()
    }

    fn timber_load_durations() -> Vec<wit::Choice> {
        N::default().timber_load_durations().to()
    }

    fn timber_strength_factor(service: wit::ChoiceId, duration: wit::ChoiceId) -> Result<f64, wit::Refusal> {
        let service: ChoiceId = service.to();
        let duration: ChoiceId = duration.to();
        N::default().timber_strength_factor(&service, &duration).to()
    }

    fn timber_creep_factor(service: wit::ChoiceId) -> Result<f64, wit::Refusal> {
        let service: ChoiceId = service.to();
        N::default().timber_creep_factor(&service).to()
    }

    fn timber_size_factor(depth: f64, kind: wit::TimberColumnType) -> Result<f64, wit::Refusal> {
        let depth: f64 = depth.to();
        let kind: TimberColumnType = kind.to();
        N::default().timber_size_factor(depth, kind).to()
    }

    fn timber_interaction(ratios: wit::TimberStressRatios, shape: wit::TimberSectionShape) -> Result<wit::TimberInteraction, wit::Refusal> {
        let ratios: TimberStressRatios = ratios.to();
        let shape: TimberSectionShape = shape.to();
        N::default().timber_interaction(ratios, shape).to()
    }

    fn timber_torsion_factor(shape: wit::TimberSectionShape, width: f64, depth: f64) -> Result<f64, wit::Refusal> {
        let shape: TimberSectionShape = shape.to();
        let width: f64 = width.to();
        let depth: f64 = depth.to();
        N::default().timber_torsion_factor(shape, width, depth).to()
    }

    fn timber_shear_torsion(shear: f64, torsion: f64) -> Result<f64, wit::Refusal> {
        let shear: f64 = shear.to();
        let torsion: f64 = torsion.to();
        N::default().timber_shear_torsion(shear, torsion).to()
    }

    fn timber_column_reduction(relative_slenderness: f64, kind: wit::TimberColumnType) -> Result<wit::TimberReduction, wit::Refusal> {
        let relative_slenderness: f64 = relative_slenderness.to();
        let kind: TimberColumnType = kind.to();
        N::default().timber_column_reduction(relative_slenderness, kind).to()
    }

    fn timber_beam_critical_stress(width: f64, depth: f64, elastic_modulus: f64, effective_length: f64) -> Result<f64, wit::Refusal> {
        let width: f64 = width.to();
        let depth: f64 = depth.to();
        let elastic_modulus: f64 = elastic_modulus.to();
        let effective_length: f64 = effective_length.to();
        N::default().timber_beam_critical_stress(width, depth, elastic_modulus, effective_length).to()
    }

    fn timber_beam_reduction(relative_slenderness: f64) -> Result<wit::TimberReduction, wit::Refusal> {
        let relative_slenderness: f64 = relative_slenderness.to();
        N::default().timber_beam_reduction(relative_slenderness).to()
    }

    fn timber_deflections(permanent: f64, variable: f64, camber: f64, psi2: f64, creep_factor: f64) -> Result<(f64, f64, f64), wit::Refusal> {
        let permanent: f64 = permanent.to();
        let variable: f64 = variable.to();
        let camber: f64 = camber.to();
        let psi2: f64 = psi2.to();
        let creep_factor: f64 = creep_factor.to();
        N::default().timber_deflections(permanent, variable, camber, psi2, creep_factor).to()
    }

    fn timber_deflection_limits() -> Result<(f64, f64, f64), wit::Refusal> {
        N::default().timber_deflection_limits().to()
    }

    fn timber_crack_factor(shear_strength: f64, kind: wit::TimberColumnType) -> Result<f64, wit::Refusal> {
        let shear_strength: f64 = shear_strength.to();
        let kind: TimberColumnType = kind.to();
        N::default().timber_crack_factor(shear_strength, kind).to()
    }

    fn timber_buckling_interaction(axial: f64, bending: (f64, f64), shape: wit::TimberSectionShape) -> Result<f64, wit::Refusal> {
        let axial: f64 = axial.to();
        let bending: [f64; 2] = bending.to();
        let shape: TimberSectionShape = shape.to();
        N::default().timber_buckling_interaction(axial, bending, shape).to()
    }
}

impl<N: NormPlugin + Default> subjects::masonry_rules::Guest for Module<N> {
    fn infill_behaviour_factor() -> Result<f64, wit::Refusal> {
        N::default().infill_behaviour_factor().to()
    }

    fn masonry_shear_strength(wall: wit::MasonryShear) -> Result<f64, wit::Refusal> {
        let wall: MasonryShear = wall.to();
        N::default().masonry_shear_strength(&wall).to()
    }

    fn masonry_execution_eccentricity(height: f64) -> Result<f64, wit::Refusal> {
        let height: f64 = height.to();
        N::default().masonry_execution_eccentricity(height).to()
    }

    fn masonry_eccentricities(height: f64, load: f64, moment: f64) -> Result<wit::MasonryEccentricities, wit::Refusal> {
        let height: f64 = height.to();
        let load: f64 = load.to();
        let moment: f64 = moment.to();
        N::default().masonry_eccentricities(height, load, moment).to()
    }

    fn masonry_axial_reduction(slenderness: f64, eccentricity_ratio: f64) -> Result<f64, wit::Refusal> {
        let slenderness: f64 = slenderness.to();
        let eccentricity_ratio: f64 = eccentricity_ratio.to();
        N::default().masonry_axial_reduction(slenderness, eccentricity_ratio).to()
    }

    fn masonry_wall_limits() -> Result<wit::MasonryWallLimits, wit::Refusal> {
        N::default().masonry_wall_limits().to()
    }

    fn masonry_stress_block() -> Result<f64, wit::Refusal> {
        N::default().masonry_stress_block().to()
    }

    fn masonry_tension_strength() -> Result<f64, wit::Refusal> {
        N::default().masonry_tension_strength().to()
    }

    fn masonry_bearing_enhancement(load: wit::MasonryBearing) -> Result<wit::MasonryBearingEnhancement, wit::Refusal> {
        let load: MasonryBearing = load.to();
        N::default().masonry_bearing_enhancement(&load).to()
    }

    fn masonry_coupling_beam_shear(shear_strength: f64, height: f64, thickness: f64, moment_capacity: f64, span: f64) -> Result<(f64, f64), wit::Refusal> {
        let shear_strength: f64 = shear_strength.to();
        let height: f64 = height.to();
        let thickness: f64 = thickness.to();
        let moment_capacity: f64 = moment_capacity.to();
        let span: f64 = span.to();
        N::default().masonry_coupling_beam_shear(shear_strength, height, thickness, moment_capacity, span).to()
    }

    fn masonry_tied_compression(capacity: f64, strength: f64, height: f64, thickness: f64) -> Result<f64, wit::Refusal> {
        let capacity: f64 = capacity.to();
        let strength: f64 = strength.to();
        let height: f64 = height.to();
        let thickness: f64 = thickness.to();
        N::default().masonry_tied_compression(capacity, strength, height, thickness).to()
    }

    fn masonry_interlocking_tension(end: wit::MasonryInterlocking) -> Result<wit::MasonryTension, wit::Refusal> {
        let end: MasonryInterlocking = end.to();
        N::default().masonry_interlocking_tension(&end).to()
    }

    fn masonry_diagonal_shear(panel: wit::MasonryDiagonal) -> Result<f64, wit::Refusal> {
        let panel: MasonryDiagonal = panel.to();
        N::default().masonry_diagonal_shear(&panel).to()
    }

    fn masonry_stepped_shear(panel: wit::MasonryStepped) -> Result<f64, wit::Refusal> {
        let panel: MasonryStepped = panel.to();
        N::default().masonry_stepped_shear(&panel).to()
    }

    fn masonry_chord_rotation(chord: wit::MasonryChord) -> Result<f64, wit::Refusal> {
        let chord: MasonryChord = chord.to();
        N::default().masonry_chord_rotation(&chord).to()
    }

    fn masonry_residual_shear(lintel: wit::MasonryLintel) -> Result<wit::MasonryResidual, wit::Refusal> {
        let lintel: MasonryLintel = lintel.to();
        N::default().masonry_residual_shear(lintel).to()
    }

    fn masonry_mean_shear_strength(characteristic: f64) -> Result<f64, wit::Refusal> {
        let characteristic: f64 = characteristic.to();
        N::default().masonry_mean_shear_strength(characteristic).to()
    }

    fn masonry_reinforced_section() -> Result<wit::MasonryReinforcedSection, wit::Refusal> {
        N::default().masonry_reinforced_section().to()
    }

    fn masonry_reinforcement_detailing(bars: wit::MasonryWallBars) -> Result<Vec<wit::RcDetailCheck>, wit::Refusal> {
        let bars: MasonryWallBars = bars.to();
        N::default().masonry_reinforcement_detailing(&bars).to()
    }

    fn masonry_reinforced_shear(wall: wit::MasonryReinforcedShear) -> Result<f64, wit::Refusal> {
        let wall: MasonryReinforcedShear = wall.to();
        N::default().masonry_reinforced_shear(&wall).to()
    }

    fn masonry_behaviour(behaviour: wit::MasonryBehaviour) -> Result<f64, wit::Refusal> {
        let behaviour: MasonryBehaviour = behaviour.to();
        N::default().masonry_behaviour(&behaviour).to()
    }

    fn masonry_beside(beside: wit::MasonryBeside) -> Result<f64, wit::Refusal> {
        let beside: MasonryBeside = beside.to();
        N::default().masonry_beside(&beside).to()
    }

    fn masonry_confined_section() -> Result<wit::MasonryReinforcedSection, wit::Refusal> {
        N::default().masonry_confined_section().to()
    }

    fn masonry_curve_rule(existing: bool) -> Result<wit::MasonryCurveRule, wit::Refusal> {
        let existing: bool = existing.to();
        N::default().masonry_curve_rule(existing).to()
    }

    fn masonry_curve_limit(curve: wit::MasonryCurve) -> Result<wit::MasonryCurveLimit, wit::Refusal> {
        let curve: MasonryCurve = curve.to();
        N::default().masonry_curve_limit(&curve).to()
    }
}

impl<N: NormPlugin + Default> subjects::composite_rules::Guest for Module<N> {
    fn composite_environment_factor(kind: wit::CompositeKind, fibre: wit::FibreType, exposure: wit::FibreExposure) -> Result<f64, wit::Refusal> {
        let kind: CompositeKind = kind.to();
        let fibre: FibreType = fibre.to();
        let exposure: FibreExposure = exposure.to();
        N::default().composite_environment_factor(kind, fibre, exposure).to()
    }

    fn composite_factor_limits() -> Result<wit::CompositeFactorLimits, wit::Refusal> {
        N::default().composite_factor_limits().to()
    }

    fn composite_design_value(characteristic: f64, environment_factor: f64, partial_factor: f64) -> Result<f64, wit::Refusal> {
        let characteristic: f64 = characteristic.to();
        let environment_factor: f64 = environment_factor.to();
        let partial_factor: f64 = partial_factor.to();
        N::default().composite_design_value(characteristic, environment_factor, partial_factor).to()
    }

    fn composite_corner_radius(kind: wit::CompositeKind) -> Result<f64, wit::Refusal> {
        let kind: CompositeKind = kind.to();
        N::default().composite_corner_radius(kind).to()
    }

    fn composite_resistance_limit(kind: wit::CompositeKind, material: wit::StrengthenedMaterial, seismic: bool) -> Result<Option<f64>, wit::Refusal> {
        let kind: CompositeKind = kind.to();
        let material: StrengthenedMaterial = material.to();
        let seismic: bool = seismic.to();
        N::default().composite_resistance_limit(kind, material, seismic).to()
    }

    fn composite_under_earthquake(kind: wit::CompositeKind, material: wit::StrengthenedMaterial) -> Result<bool, wit::Refusal> {
        let kind: CompositeKind = kind.to();
        let material: StrengthenedMaterial = material.to();
        N::default().composite_under_earthquake(kind, material).to()
    }

    fn composite_web_closed(wrap: wit::WebWrap) -> Result<bool, wit::Refusal> {
        let wrap: WebWrap = wrap.to();
        N::default().composite_web_closed(&wrap).to()
    }

    fn composite_truss(kind: wit::CompositeKind) -> Result<wit::CompositeTruss, wit::Refusal> {
        let kind: CompositeKind = kind.to();
        N::default().composite_truss(kind).to()
    }

    fn confined_strength(core: wit::ConfinedCompression) -> Result<wit::ConfinedStrength, wit::Refusal> {
        let core: ConfinedCompression = core.to();
        N::default().confined_strength(&core).to()
    }

    fn polymer_long_term_factor(fibre: wit::FibreType, cyclic: bool) -> Result<f64, wit::Refusal> {
        let fibre: FibreType = fibre.to();
        let cyclic: bool = cyclic.to();
        N::default().polymer_long_term_factor(fibre, cyclic).to()
    }

    fn polymer_bond(sheet: wit::FrpSheet, support: wit::FrpSupport, system: wit::FibreSystem, load_factor: f64) -> Result<wit::FrpBond, wit::Refusal> {
        let sheet: FrpSheet = sheet.to();
        let support: FrpSupport = support.to();
        let system: FibreSystem = system.to();
        let load_factor: f64 = load_factor.to();
        N::default().polymer_bond(&sheet, &support, system, load_factor).to()
    }

    fn polymer_end_stress(bond: wit::FrpBond, anchorage: f64) -> Result<f64, wit::Refusal> {
        let bond: FrpBond = bond.to();
        let anchorage: f64 = anchorage.to();
        N::default().polymer_end_stress(&bond, anchorage).to()
    }

    fn polymer_design_strain(sheet: wit::FrpSheet, bond: wit::FrpBond, yield_strain: f64, initial_strain: f64) -> Result<f64, wit::Refusal> {
        let sheet: FrpSheet = sheet.to();
        let bond: FrpBond = bond.to();
        let yield_strain: f64 = yield_strain.to();
        let initial_strain: f64 = initial_strain.to();
        N::default().polymer_design_strain(&sheet, &bond, yield_strain, initial_strain).to()
    }

    fn polymer_web_stress(strips: wit::FrpShearStrips, sheet: wit::FrpSheet, bond: wit::FrpBond) -> Result<f64, wit::Refusal> {
        let strips: FrpShearStrips = strips.to();
        let sheet: FrpSheet = sheet.to();
        let bond: FrpBond = bond.to();
        N::default().polymer_web_stress(&strips, &sheet, &bond).to()
    }

    fn polymer_round_strain(sheet: wit::FrpSheet) -> Result<f64, wit::Refusal> {
        let sheet: FrpSheet = sheet.to();
        N::default().polymer_round_strain(&sheet).to()
    }

    fn polymer_torsion_struts() -> Result<(f64, f64), wit::Refusal> {
        N::default().polymer_torsion_struts().to()
    }

    fn polymer_panel_shear() -> Result<wit::FrpPanelShear, wit::Refusal> {
        N::default().polymer_panel_shear().to()
    }

    fn polymer_wall() -> Result<wit::FrpWallRules, wit::Refusal> {
        N::default().polymer_wall().to()
    }

    fn polymer_levelled(sheet: wit::FrpSheet, thickness: f64, elastic_modulus: f64) -> Result<wit::FrpSheet, wit::Refusal> {
        let sheet: FrpSheet = sheet.to();
        let thickness: f64 = thickness.to();
        let elastic_modulus: f64 = elastic_modulus.to();
        N::default().polymer_levelled(&sheet, thickness, elastic_modulus).to()
    }

    fn polymer_upright_spacing(thickness: f64, width: f64, spacing: f64) -> Result<f64, wit::Refusal> {
        let thickness: f64 = thickness.to();
        let width: f64 = width.to();
        let spacing: f64 = spacing.to();
        N::default().polymer_upright_spacing(thickness, width, spacing).to()
    }

    fn polymer_lintel(weight: f64, load: f64, span: f64, arm: f64) -> Result<(f64, f64), wit::Refusal> {
        let weight: f64 = weight.to();
        let load: f64 = load.to();
        let span: f64 = span.to();
        let arm: f64 = arm.to();
        N::default().polymer_lintel(weight, load, span, arm).to()
    }

    fn polymer_joint_friction(angle: f64) -> Result<f64, wit::Refusal> {
        let angle: f64 = angle.to();
        N::default().polymer_joint_friction(angle).to()
    }

    fn polymer_confinement(wrap: wit::FrpConfinement, sheet: wit::FrpSheet, material: wit::StrengthenedMaterial) -> Result<wit::ConfiningPressure, wit::Refusal> {
        let wrap: FrpConfinement = wrap.to();
        let sheet: FrpSheet = sheet.to();
        let material: StrengthenedMaterial = material.to();
        N::default().polymer_confinement(&wrap, &sheet, material).to()
    }

    fn polymer_confinement_strain(sheet: wit::FrpSheet) -> Result<f64, wit::Refusal> {
        let sheet: FrpSheet = sheet.to();
        N::default().polymer_confinement_strain(&sheet).to()
    }

    fn polymer_ductility_strain(sheet: wit::FrpSheet) -> Result<f64, wit::Refusal> {
        let sheet: FrpSheet = sheet.to();
        N::default().polymer_ductility_strain(&sheet).to()
    }

    fn confined_ultimate_strain(design_strength: f64, effective_pressure: f64) -> Result<f64, wit::Refusal> {
        let design_strength: f64 = design_strength.to();
        let effective_pressure: f64 = effective_pressure.to();
        N::default().confined_ultimate_strain(design_strength, effective_pressure).to()
    }

    fn mortar_debonding_strain(system: wit::FrcmSystem, amplification: f64) -> Result<f64, wit::Refusal> {
        let system: FrcmSystem = system.to();
        let amplification: f64 = amplification.to();
        N::default().mortar_debonding_strain(&system, amplification).to()
    }

    fn mortar_wall() -> Result<wit::FrcmWallRules, wit::Refusal> {
        N::default().mortar_wall().to()
    }

    fn mortar_vault() -> Result<wit::FrcmVaultRules, wit::Refusal> {
        N::default().mortar_vault().to()
    }

    fn mortar_vault_spacing(thickness: f64, width: f64, spacing: f64) -> Result<f64, wit::Refusal> {
        let thickness: f64 = thickness.to();
        let width: f64 = width.to();
        let spacing: f64 = spacing.to();
        N::default().mortar_vault_spacing(thickness, width, spacing).to()
    }

    fn mortar_beam_overlap(thickness: f64) -> Result<f64, wit::Refusal> {
        let thickness: f64 = thickness.to();
        N::default().mortar_beam_overlap(thickness).to()
    }

    fn mortar_least_concrete() -> Result<f64, wit::Refusal> {
        N::default().mortar_least_concrete().to()
    }

    fn mortar_web_share(jacket: wit::FrcmShearJacket) -> Result<f64, wit::Refusal> {
        let jacket: FrcmShearJacket = jacket.to();
        N::default().mortar_web_share(&jacket).to()
    }

    fn mortar_confinement(jacket: wit::FrcmConfinement) -> Result<wit::ConfiningPressure, wit::Refusal> {
        let jacket: FrcmConfinement = jacket.to();
        N::default().mortar_confinement(&jacket).to()
    }

    fn mortar_confinement_strain(jacket: wit::FrcmConfinement, system: wit::FrcmSystem, core: wit::FrcmCore) -> Result<f64, wit::Refusal> {
        let jacket: FrcmConfinement = jacket.to();
        let system: FrcmSystem = system.to();
        let core: FrcmCore = core.to();
        N::default().mortar_confinement_strain(&jacket, &system, core).to()
    }
}

impl<N: NormPlugin + Default> subjects::slab_rules::Guest for Module<N> {
    fn slab_design_moments(moments: (f64, f64, f64)) -> Result<wit::SlabMoments, wit::Refusal> {
        let moments: [f64; 3] = moments.to();
        N::default().slab_design_moments(moments).to()
    }

    fn slab_design_membrane(forces: (f64, f64, f64)) -> Result<(f64, f64), wit::Refusal> {
        let forces: [f64; 3] = forces.to();
        N::default().slab_design_membrane(forces).to()
    }

    fn slab_plain_moment(section: wit::SlabPlainSection) -> Result<f64, wit::Refusal> {
        let section: SlabPlainSection = section.to();
        N::default().slab_plain_moment(&section).to()
    }

    fn slab_equivalent_diameter(area: f64, perimeter: f64) -> Result<f64, wit::Refusal> {
        let area: f64 = area.to();
        let perimeter: f64 = perimeter.to();
        N::default().slab_equivalent_diameter(area, perimeter).to()
    }

    fn slab_punched_depth(mesh: wit::SlabPunchedMesh) -> Result<wit::SlabPunchedDepth, wit::Refusal> {
        let mesh: SlabPunchedMesh = mesh.to();
        N::default().slab_punched_depth(&mesh).to()
    }

    fn slab_punched_width(side: f64, effective_depth: f64) -> Result<f64, wit::Refusal> {
        let side: f64 = side.to();
        let effective_depth: f64 = effective_depth.to();
        N::default().slab_punched_width(side, effective_depth).to()
    }
}

impl<N: NormPlugin + Default> subjects::concrete_rules::Guest for Module<N> {
    fn concrete_stress_limits(combination: wit::RcServiceCombination) -> Result<wit::RcServiceStressLimits, wit::Refusal> {
        let combination: RcServiceCombination = combination.to();
        N::default().concrete_stress_limits(combination).to()
    }

    fn concrete_environments() -> Vec<wit::Choice> {
        N::default().concrete_environments().to()
    }

    fn concrete_effective_tension_depth(height: f64, effective_depth: f64, neutral_axis: f64) -> Result<f64, wit::Refusal> {
        let height: f64 = height.to();
        let effective_depth: f64 = effective_depth.to();
        let neutral_axis: f64 = neutral_axis.to();
        N::default().concrete_effective_tension_depth(height, effective_depth, neutral_axis).to()
    }

    fn concrete_crack_width(tie: wit::RcCrackedTie) -> Result<wit::RcCrackWidth, wit::Refusal> {
        let tie: RcCrackedTie = tie.to();
        N::default().concrete_crack_width(&tie).to()
    }

    fn concrete_crack_verdict(demand: wit::RcCrackDemand) -> Result<wit::RcCrackVerdict, wit::Refusal> {
        let demand: RcCrackDemand = demand.to();
        N::default().concrete_crack_verdict(&demand).to()
    }

    fn concrete_cracked_share(coefficient: f64, cracking_moment: f64, moment: f64) -> Result<f64, wit::Refusal> {
        let coefficient: f64 = coefficient.to();
        let cracking_moment: f64 = cracking_moment.to();
        let moment: f64 = moment.to();
        N::default().concrete_cracked_share(coefficient, cracking_moment, moment).to()
    }

    fn concrete_effective_curvature(uncracked: f64, cracked: f64, share: f64) -> Result<f64, wit::Refusal> {
        let uncracked: f64 = uncracked.to();
        let cracked: f64 = cracked.to();
        let share: f64 = share.to();
        N::default().concrete_effective_curvature(uncracked, cracked, share).to()
    }

    fn concrete_deflection_limit(span: f64) -> Result<f64, wit::Refusal> {
        let span: f64 = span.to();
        N::default().concrete_deflection_limit(span).to()
    }

    fn concrete_truss() -> Result<wit::RcTruss, wit::Refusal> {
        N::default().concrete_truss().to()
    }

    fn concrete_strut_factor(compression_ratio: f64) -> Result<f64, wit::Refusal> {
        let compression_ratio: f64 = compression_ratio.to();
        N::default().concrete_strut_factor(compression_ratio).to()
    }

    fn concrete_shear_without_bars(section: wit::RcShearWithoutBars) -> Result<wit::RcShearWithoutBarsResistance, wit::Refusal> {
        let section: RcShearWithoutBars = section.to();
        N::default().concrete_shear_without_bars(&section).to()
    }

    fn concrete_torsion_wall_thickness(area: f64, perimeter: f64, cover_to_bar_center: f64) -> Result<f64, wit::Refusal> {
        let area: f64 = area.to();
        let perimeter: f64 = perimeter.to();
        let cover_to_bar_center: f64 = cover_to_bar_center.to();
        N::default().concrete_torsion_wall_thickness(area, perimeter, cover_to_bar_center).to()
    }

    fn concrete_strut_interaction(shear: f64, torsion: f64) -> Result<f64, wit::Refusal> {
        let shear: f64 = shear.to();
        let torsion: f64 = torsion.to();
        N::default().concrete_strut_interaction(shear, torsion).to()
    }

    fn concrete_cyclic_shear(member: wit::RcCyclicShear) -> Result<wit::RcCyclicShearResistance, wit::Refusal> {
        let member: RcCyclicShear = member.to();
        N::default().concrete_cyclic_shear(&member).to()
    }

    fn concrete_punching_face(slab: wit::RcPunchingSection) -> Result<wit::RcPunchingFaceResistance, wit::Refusal> {
        let slab: RcPunchingSection = slab.to();
        N::default().concrete_punching_face(&slab).to()
    }

    fn concrete_punching_interior(slab: wit::RcPunchingSection) -> Result<wit::RcPunchingResistance, wit::Refusal> {
        let slab: RcPunchingSection = slab.to();
        N::default().concrete_punching_interior(&slab).to()
    }

    fn concrete_punching_bars(effective_depth: f64, steel_design_strength: f64) -> Result<wit::RcPunchingBars, wit::Refusal> {
        let effective_depth: f64 = effective_depth.to();
        let steel_design_strength: f64 = steel_design_strength.to();
        N::default().concrete_punching_bars(effective_depth, steel_design_strength).to()
    }

    fn concrete_least_eccentricity(effective_length: f64) -> Result<f64, wit::Refusal> {
        let effective_length: f64 = effective_length.to();
        N::default().concrete_least_eccentricity(effective_length).to()
    }

    fn concrete_second_order(column: wit::RcSlenderColumn) -> Result<wit::RcSecondOrder, wit::Refusal> {
        let column: RcSlenderColumn = column.to();
        N::default().concrete_second_order(&column).to()
    }

    fn concrete_existing_joint_strengths(joint: wit::RcExistingJoint) -> Result<(f64, f64), wit::Refusal> {
        let joint: RcExistingJoint = joint.to();
        N::default().concrete_existing_joint_strengths(&joint).to()
    }

    fn concrete_redistribution_limits() -> Result<wit::RcRedistributionLimits, wit::Refusal> {
        N::default().concrete_redistribution_limits().to()
    }
}

impl<N: NormPlugin + Default> subjects::concrete_member_rules::Guest for Module<N> {
    fn concrete_modular_ratio() -> Result<f64, wit::Refusal> {
        N::default().concrete_modular_ratio().to()
    }

    fn crack_modular_ratio(steel_modulus: f64, concrete_modulus: f64) -> Result<f64, wit::Refusal> {
        let steel_modulus: f64 = steel_modulus.to();
        let concrete_modulus: f64 = concrete_modulus.to();
        N::default().crack_modular_ratio(steel_modulus, concrete_modulus).to()
    }

    fn chord_rotation_by_curvature(section: wit::ChordSection, yielding: f64, ultimate_curvature: f64) -> Result<f64, wit::Refusal> {
        let section: ChordSection = section.to();
        let yielding: f64 = yielding.to();
        let ultimate_curvature: f64 = ultimate_curvature.to();
        N::default().chord_rotation_by_curvature(&section, yielding, ultimate_curvature).to()
    }

    fn chord_rotations(section: wit::ChordSection) -> Result<wit::ChordRotations, wit::Refusal> {
        let section: ChordSection = section.to();
        N::default().chord_rotations(&section).to()
    }

    fn chord_rotation_limit(rotations: wit::ChordRotations, limit_state: wit::SeismicLimitState) -> Result<f64, wit::Refusal> {
        let rotations: ChordRotations = rotations.to();
        let limit_state: SeismicLimitState = limit_state.to();
        N::default().chord_rotation_limit(rotations, limit_state).to()
    }

    fn confined_share(core: (f64, f64), tied_distances: Vec<f64>, spacing: f64) -> Result<f64, wit::Refusal> {
        let core: [f64; 2] = core.to();
        let tied_distances: Vec<f64> = tied_distances.to();
        let spacing: f64 = spacing.to();
        N::default().confined_share(core, &tied_distances, spacing).to()
    }

    fn round_confined_share(diameter: f64, spacing: f64, spiral: bool) -> Result<f64, wit::Refusal> {
        let diameter: f64 = diameter.to();
        let spacing: f64 = spacing.to();
        let spiral: bool = spiral.to();
        N::default().round_confined_share(diameter, spacing, spiral).to()
    }

    fn wall_edge_length(length: f64, thickness: f64) -> Result<f64, wit::Refusal> {
        let length: f64 = length.to();
        let thickness: f64 = thickness.to();
        N::default().wall_edge_length(length, thickness).to()
    }

    fn wall_web_rows(thickness: f64) -> Result<wit::WallWebRows, wit::Refusal> {
        let thickness: f64 = thickness.to();
        N::default().wall_web_rows(thickness).to()
    }

    fn wall_bending_shift(height: f64, length: f64, storeys: u32, storey_height: f64) -> Result<Option<f64>, wit::Refusal> {
        let height: f64 = height.to();
        let length: f64 = length.to();
        let storeys: u32 = storeys.to();
        let storey_height: f64 = storey_height.to();
        N::default().wall_bending_shift(height, length, storeys, storey_height).to()
    }
}

impl<N: NormPlugin + Default> subjects::detailing_rules::Guest for Module<N> {
    fn beam_detailing(beam: wit::RcBeamDetailingInput) -> Result<Vec<wit::RcDetailCheck>, wit::Refusal> {
        let beam: RcBeamDetailingInput = beam.to();
        N::default().beam_detailing(&beam).to()
    }

    fn beam_detailing_missing(beam: wit::RcBeamDetailingInput) -> Result<Vec<wit::RcDetailRule>, wit::Refusal> {
        let beam: RcBeamDetailingInput = beam.to();
        N::default().beam_detailing_missing(&beam).to()
    }

    fn column_detailing(column: wit::RcColumnDetailingInput) -> Result<Vec<wit::RcDetailCheck>, wit::Refusal> {
        let column: RcColumnDetailingInput = column.to();
        N::default().column_detailing(&column).to()
    }

    fn column_detailing_missing(column: wit::RcColumnDetailingInput) -> Result<Vec<wit::RcDetailRule>, wit::Refusal> {
        let column: RcColumnDetailingInput = column.to();
        N::default().column_detailing_missing(&column).to()
    }

    fn wall_detailing(wall: wit::RcWallDetailingInput) -> Result<Vec<wit::RcDetailCheck>, wit::Refusal> {
        let wall: RcWallDetailingInput = wall.to();
        N::default().wall_detailing(&wall).to()
    }

    fn least_beam_bars(concrete_tensile_strength: f64, steel_yield_strength: f64, tension_width: f64, effective_depth: f64) -> Result<f64, wit::Refusal> {
        let concrete_tensile_strength: f64 = concrete_tensile_strength.to();
        let steel_yield_strength: f64 = steel_yield_strength.to();
        let tension_width: f64 = tension_width.to();
        let effective_depth: f64 = effective_depth.to();
        N::default().least_beam_bars(concrete_tensile_strength, steel_yield_strength, tension_width, effective_depth).to()
    }

    fn least_column_bars(axial_compression: f64, steel_design_strength: f64, concrete_area: f64) -> Result<f64, wit::Refusal> {
        let axial_compression: f64 = axial_compression.to();
        let steel_design_strength: f64 = steel_design_strength.to();
        let concrete_area: f64 = concrete_area.to();
        N::default().least_column_bars(axial_compression, steel_design_strength, concrete_area).to()
    }

    fn beam_stirrup_spacing(width: f64, effective_depth: f64, area: f64) -> Result<f64, wit::Refusal> {
        let width: f64 = width.to();
        let effective_depth: f64 = effective_depth.to();
        let area: f64 = area.to();
        N::default().beam_stirrup_spacing(width, effective_depth, area).to()
    }

    fn column_stirrup_spacing(least_bar: f64) -> Result<f64, wit::Refusal> {
        let least_bar: f64 = least_bar.to();
        N::default().column_stirrup_spacing(least_bar).to()
    }

    fn shear_torsion_stirrups(shear: f64, torsion: f64) -> Result<f64, wit::Refusal> {
        let shear: f64 = shear.to();
        let torsion: f64 = torsion.to();
        N::default().shear_torsion_stirrups(shear, torsion).to()
    }

    fn dissipative_beam_length(height: f64, ductility: wit::ChoiceId) -> Result<f64, wit::Refusal> {
        let height: f64 = height.to();
        let ductility: ChoiceId = ductility.to();
        N::default().dissipative_beam_length(height, &ductility).to()
    }

    fn dissipative_column_length(depth: f64, clear_height: f64) -> Result<f64, wit::Refusal> {
        let depth: f64 = depth.to();
        let clear_height: f64 = clear_height.to();
        N::default().dissipative_column_length(depth, clear_height).to()
    }

    fn dissipative_beam_stirrup_spacing(effective_depth: f64, least_bar: f64, stirrup_diameter: f64, ductility: wit::ChoiceId) -> Result<f64, wit::Refusal> {
        let effective_depth: f64 = effective_depth.to();
        let least_bar: f64 = least_bar.to();
        let stirrup_diameter: f64 = stirrup_diameter.to();
        let ductility: ChoiceId = ductility.to();
        N::default().dissipative_beam_stirrup_spacing(effective_depth, least_bar, stirrup_diameter, &ductility).to()
    }

    fn dissipative_column_stirrup_spacing(least_side: f64, least_bar: f64, ductility: wit::ChoiceId) -> Result<f64, wit::Refusal> {
        let least_side: f64 = least_side.to();
        let least_bar: f64 = least_bar.to();
        let ductility: ChoiceId = ductility.to();
        N::default().dissipative_column_stirrup_spacing(least_side, least_bar, &ductility).to()
    }

    fn confinement_requirement(wall: bool, curvature_demand: f64, normalized_axial: f64, yield_strain: f64, width_ratio: f64) -> Result<wit::RuledF64, wit::Refusal> {
        let wall: bool = wall.to();
        let curvature_demand: f64 = curvature_demand.to();
        let normalized_axial: f64 = normalized_axial.to();
        let yield_strain: f64 = yield_strain.to();
        let width_ratio: f64 = width_ratio.to();
        N::default().confinement_requirement(wall, curvature_demand, normalized_axial, yield_strain, width_ratio).to()
    }

    fn least_confinement_ratio(ductility: wit::ChoiceId) -> Result<f64, wit::Refusal> {
        let ductility: ChoiceId = ductility.to();
        N::default().least_confinement_ratio(&ductility).to()
    }

    fn bar_well_bonded(place: wit::RcBarPlace) -> Result<bool, wit::Refusal> {
        let place: RcBarPlace = place.to();
        N::default().bar_well_bonded(&place).to()
    }

    fn bar_anchorage(bar: wit::RcAnchoredBar) -> Result<wit::RcAnchorage, wit::Refusal> {
        let bar: RcAnchoredBar = bar.to();
        N::default().bar_anchorage(&bar).to()
    }

    fn starting_bars() -> Result<wit::RcStartingBars, wit::Refusal> {
        N::default().starting_bars().to()
    }

    fn stirrup_layout() -> Result<wit::RcStirrupLayout, wit::Refusal> {
        N::default().stirrup_layout().to()
    }
}

impl<N: NormPlugin + Default> subjects::durability_rules::Guest for Module<N> {
    fn exposure_environment(class: wit::ChoiceId) -> Result<wit::ChoiceId, wit::Refusal> {
        let class: ChoiceId = class.to();
        N::default().exposure_environment(&class).to()
    }

    fn nominal_life(construction: wit::ConstructionType) -> Result<f64, wit::Refusal> {
        let construction: ConstructionType = construction.to();
        N::default().nominal_life(construction).to()
    }

    fn nominal_cover(environment: wit::ChoiceId, concrete_strength: f64, plate: bool, nominal_life: f64) -> Result<f64, wit::Refusal> {
        let environment: ChoiceId = environment.to();
        let concrete_strength: f64 = concrete_strength.to();
        let plate: bool = plate.to();
        let nominal_life: f64 = nominal_life.to();
        N::default().nominal_cover(&environment, concrete_strength, plate, nominal_life).to()
    }
}

impl<N: NormPlugin + Default> subjects::foundation_rules::Guest for Module<N> {
    fn foundation_bearing_factors(friction_angle: f64) -> Result<wit::FoundationBearingFactors, wit::Refusal> {
        let friction_angle: f64 = friction_angle.to();
        N::default().foundation_bearing_factors(friction_angle).to()
    }

    fn foundation_inclination_factors(load: wit::InclinedFootingLoad) -> Result<(f64, f64, f64), wit::Refusal> {
        let load: InclinedFootingLoad = load.to();
        N::default().foundation_inclination_factors(&load).to()
    }

    fn foundation_resistance_factors() -> Result<wit::FoundationResistanceFactors, wit::Refusal> {
        N::default().foundation_resistance_factors().to()
    }

    fn geotechnical_factors() -> Result<wit::GeotechnicalFactors, wit::Refusal> {
        N::default().geotechnical_factors().to()
    }

    fn pile_installations() -> Vec<wit::Choice> {
        N::default().pile_installations().to()
    }

    fn pile_resistance_factors(installation: wit::ChoiceId) -> Result<wit::PileResistanceFactors, wit::Refusal> {
        let installation: ChoiceId = installation.to();
        N::default().pile_resistance_factors(&installation).to()
    }

    fn pile_lateral_factor() -> Result<f64, wit::Refusal> {
        N::default().pile_lateral_factor().to()
    }

    fn pile_lateral_pressure(drained: bool) -> Result<Option<wit::PilePressure>, wit::Refusal> {
        let drained: bool = drained.to();
        N::default().pile_lateral_pressure(drained).to()
    }

    fn pile_lateral_group() -> Result<bool, wit::Refusal> {
        N::default().pile_lateral_group().to()
    }

    fn pile_correlation_factors(investigated_verticals: u32) -> Result<wit::PileCorrelationFactors, wit::Refusal> {
        let investigated_verticals: u32 = investigated_verticals.to();
        N::default().pile_correlation_factors(investigated_verticals).to()
    }
}

impl<N: NormPlugin + Default> subjects::steel_rules::Guest for Module<N> {
    fn steel_reference() -> Result<wit::SteelReference, wit::Refusal> {
        N::default().steel_reference().to()
    }

    fn steel_plate_limits(plate: wit::SteelPlate) -> Result<(f64, f64, f64), wit::Refusal> {
        let plate: SteelPlate = plate.to();
        N::default().steel_plate_limits(plate).to()
    }

    fn steel_angle_limits() -> Result<wit::SteelAngleLimits, wit::Refusal> {
        N::default().steel_angle_limits().to()
    }

    fn steel_plate_buckling_coefficient(plate: wit::SteelPlate) -> Result<f64, wit::Refusal> {
        let plate: SteelPlate = plate.to();
        N::default().steel_plate_buckling_coefficient(plate).to()
    }

    fn steel_plate_reduction(plate: wit::SteelPlate, slenderness: f64) -> Result<f64, wit::Refusal> {
        let plate: SteelPlate = plate.to();
        let slenderness: f64 = slenderness.to();
        N::default().steel_plate_reduction(plate, slenderness).to()
    }

    fn steel_effective_edge_share() -> Result<f64, wit::Refusal> {
        N::default().steel_effective_edge_share().to()
    }

    fn steel_equivalent_stress(normal: f64, shear: f64) -> Result<f64, wit::Refusal> {
        let normal: f64 = normal.to();
        let shear: f64 = shear.to();
        N::default().steel_equivalent_stress(normal, shear).to()
    }

    fn steel_moment_left_by_shear(shear: f64) -> Result<f64, wit::Refusal> {
        let shear: f64 = shear.to();
        N::default().steel_moment_left_by_shear(shear).to()
    }

    fn steel_moment_left_by_axial(axial: f64, weak_axis: bool, web_share: Option<f64>) -> Result<f64, wit::Refusal> {
        let axial: f64 = axial.to();
        let weak_axis: bool = weak_axis.to();
        let web_share: Option<f64> = web_share.to();
        N::default().steel_moment_left_by_axial(axial, weak_axis, web_share).to()
    }

    fn steel_plastic_interaction(axial: f64, bending: (f64, f64)) -> Result<f64, wit::Refusal> {
        let axial: f64 = axial.to();
        let bending: [f64; 2] = bending.to();
        N::default().steel_plastic_interaction(axial, bending).to()
    }

    fn steel_buckling_curves() -> Vec<wit::Choice> {
        N::default().steel_buckling_curves().to()
    }

    fn steel_column_reduction(curve: wit::ChoiceId, slenderness: f64) -> Result<f64, wit::Refusal> {
        let curve: ChoiceId = curve.to();
        let slenderness: f64 = slenderness.to();
        N::default().steel_column_reduction(&curve, slenderness).to()
    }

    fn steel_column_buckling_due(slenderness: f64, critical_ratio: f64) -> Result<bool, wit::Refusal> {
        let slenderness: f64 = slenderness.to();
        let critical_ratio: f64 = critical_ratio.to();
        N::default().steel_column_buckling_due(slenderness, critical_ratio).to()
    }

    fn steel_slenderness_limit(secondary: bool) -> Result<f64, wit::Refusal> {
        let secondary: bool = secondary.to();
        N::default().steel_slenderness_limit(secondary).to()
    }

    fn steel_moment_shape(end_ratio: f64) -> Result<f64, wit::Refusal> {
        let end_ratio: f64 = end_ratio.to();
        N::default().steel_moment_shape(end_ratio).to()
    }

    fn steel_lateral_curve(i_or_h_profile: bool, height_over_width: f64) -> Result<wit::ChoiceId, wit::Refusal> {
        let i_or_h_profile: bool = i_or_h_profile.to();
        let height_over_width: f64 = height_over_width.to();
        N::default().steel_lateral_curve(i_or_h_profile, height_over_width).to()
    }

    fn steel_lateral_reduction(curve: wit::ChoiceId, member: wit::SteelLateralBuckling) -> Result<wit::SteelLateralReduction, wit::Refusal> {
        let curve: ChoiceId = curve.to();
        let member: SteelLateralBuckling = member.to();
        N::default().steel_lateral_reduction(&curve, member).to()
    }

    fn steel_equivalent_moment(mean: f64, greatest: f64) -> Result<f64, wit::Refusal> {
        let mean: f64 = mean.to();
        let greatest: f64 = greatest.to();
        N::default().steel_equivalent_moment(mean, greatest).to()
    }

    fn steel_equivalent_end_moment(greater: f64, lesser: f64) -> Result<f64, wit::Refusal> {
        let greater: f64 = greater.to();
        let lesser: f64 = lesser.to();
        N::default().steel_equivalent_end_moment(greater, lesser).to()
    }

    fn steel_beam_column(ratios: wit::SteelBeamColumnRatios) -> Result<wit::SteelBeamColumnInteraction, wit::Refusal> {
        let ratios: SteelBeamColumnRatios = ratios.to();
        N::default().steel_beam_column(ratios).to()
    }

    fn steel_web_slenderness_limit(hardening: f64, stiffened: Option<f64>) -> Result<f64, wit::Refusal> {
        let hardening: f64 = hardening.to();
        let stiffened: Option<f64> = stiffened.to();
        N::default().steel_web_slenderness_limit(hardening, stiffened).to()
    }

    fn steel_web_reduction(web: wit::SteelWebBuckling) -> Result<wit::SteelWebReduction, wit::Refusal> {
        let web: SteelWebBuckling = web.to();
        N::default().steel_web_reduction(web).to()
    }

    fn steel_flange_shear(stiffness: f64, moment_ratio: f64) -> Result<wit::SteelFlangeShear, wit::Refusal> {
        let stiffness: f64 = stiffness.to();
        let moment_ratio: f64 = moment_ratio.to();
        N::default().steel_flange_shear(stiffness, moment_ratio).to()
    }

    fn steel_web_flange_outstand() -> Result<f64, wit::Refusal> {
        N::default().steel_web_flange_outstand().to()
    }

    fn steel_shear_areas(section: wit::SteelShearSection) -> Result<(f64, f64), wit::Refusal> {
        let section: SteelShearSection = section.to();
        N::default().steel_shear_areas(section).to()
    }

    fn steel_web_shear_coefficient(panel: wit::SteelWebPanel) -> Result<f64, wit::Refusal> {
        let panel: SteelWebPanel = panel.to();
        N::default().steel_web_shear_coefficient(panel).to()
    }

    fn steel_hole_clearance(diameter: f64) -> Result<f64, wit::Refusal> {
        let diameter: f64 = diameter.to();
        N::default().steel_hole_clearance(diameter).to()
    }

    fn steel_hole_distances(hole: f64, thickness: f64, exposure: wit::JointExposure) -> Result<wit::SteelHoleDistances, wit::Refusal> {
        let hole: f64 = hole.to();
        let thickness: f64 = thickness.to();
        let exposure: JointExposure = exposure.to();
        N::default().steel_hole_distances(hole, thickness, exposure).to()
    }

    fn steel_bolt_classes() -> Vec<wit::Choice> {
        N::default().steel_bolt_classes().to()
    }

    fn steel_bolt_shear(class: wit::ChoiceId, bolt: wit::SteelBoltShear) -> Result<wit::SteelBoltResistance, wit::Refusal> {
        let class: ChoiceId = class.to();
        let bolt: SteelBoltShear = bolt.to();
        N::default().steel_bolt_shear(&class, bolt).to()
    }

    fn steel_bolt_tension(class: wit::ChoiceId, ultimate_strength: f64, stressed_area: f64, partial_factor: f64) -> Result<wit::SteelBoltResistance, wit::Refusal> {
        let class: ChoiceId = class.to();
        let ultimate_strength: f64 = ultimate_strength.to();
        let stressed_area: f64 = stressed_area.to();
        let partial_factor: f64 = partial_factor.to();
        N::default().steel_bolt_tension(&class, ultimate_strength, stressed_area, partial_factor).to()
    }

    fn steel_bolt_interaction(shear: f64, tension: f64) -> Result<wit::SteelBoltInteraction, wit::Refusal> {
        let shear: f64 = shear.to();
        let tension: f64 = tension.to();
        N::default().steel_bolt_interaction(shear, tension).to()
    }

    fn steel_bearing(plate: wit::SteelBearing) -> Result<wit::SteelBearingResistance, wit::Refusal> {
        let plate: SteelBearing = plate.to();
        N::default().steel_bearing(plate).to()
    }

    fn steel_punching_diameter(across_flats: f64) -> Result<f64, wit::Refusal> {
        let across_flats: f64 = across_flats.to();
        N::default().steel_punching_diameter(across_flats).to()
    }

    fn steel_plate_punching(diameter: f64, thickness: f64, ultimate_strength: f64, partial_factor: f64) -> Result<f64, wit::Refusal> {
        let diameter: f64 = diameter.to();
        let thickness: f64 = thickness.to();
        let ultimate_strength: f64 = ultimate_strength.to();
        let partial_factor: f64 = partial_factor.to();
        N::default().steel_plate_punching(diameter, thickness, ultimate_strength, partial_factor).to()
    }

    fn steel_net_tension(net_area: f64, ultimate_strength: f64, partial_factor: f64) -> Result<f64, wit::Refusal> {
        let net_area: f64 = net_area.to();
        let ultimate_strength: f64 = ultimate_strength.to();
        let partial_factor: f64 = partial_factor.to();
        N::default().steel_net_tension(net_area, ultimate_strength, partial_factor).to()
    }

    fn steel_net_shear(net_area: f64, ultimate_strength: f64, partial_factor: f64) -> Result<f64, wit::Refusal> {
        let net_area: f64 = net_area.to();
        let ultimate_strength: f64 = ultimate_strength.to();
        let partial_factor: f64 = partial_factor.to();
        N::default().steel_net_shear(net_area, ultimate_strength, partial_factor).to()
    }

    fn steel_plate_tension(area: f64, yield_strength: f64, partial_factor: f64) -> Result<f64, wit::Refusal> {
        let area: f64 = area.to();
        let yield_strength: f64 = yield_strength.to();
        let partial_factor: f64 = partial_factor.to();
        N::default().steel_plate_tension(area, yield_strength, partial_factor).to()
    }

    fn steel_plate_shear(area: f64, yield_strength: f64, partial_factor: f64) -> Result<f64, wit::Refusal> {
        let area: f64 = area.to();
        let yield_strength: f64 = yield_strength.to();
        let partial_factor: f64 = partial_factor.to();
        N::default().steel_plate_shear(area, yield_strength, partial_factor).to()
    }

    fn steel_base_plate_thickness(cantilever: f64, pressure: f64, yield_strength: f64, partial_factor: f64) -> Result<f64, wit::Refusal> {
        let cantilever: f64 = cantilever.to();
        let pressure: f64 = pressure.to();
        let yield_strength: f64 = yield_strength.to();
        let partial_factor: f64 = partial_factor.to();
        N::default().steel_base_plate_thickness(cantilever, pressure, yield_strength, partial_factor).to()
    }

    fn steel_block_tearing(block: wit::SteelBlockTearing) -> Result<wit::SteelBlockTearingResistance, wit::Refusal> {
        let block: SteelBlockTearing = block.to();
        N::default().steel_block_tearing(block).to()
    }

    fn steel_weld_factor(yield_strength: f64) -> Result<f64, wit::Refusal> {
        let yield_strength: f64 = yield_strength.to();
        N::default().steel_weld_factor(yield_strength).to()
    }

    fn steel_full_penetration_factor() -> Result<f64, wit::Refusal> {
        N::default().steel_full_penetration_factor().to()
    }

    fn steel_fillet_weld(throat_area: f64, ultimate_strength: f64, weld_factor: f64, partial_factor: f64) -> Result<f64, wit::Refusal> {
        let throat_area: f64 = throat_area.to();
        let ultimate_strength: f64 = ultimate_strength.to();
        let weld_factor: f64 = weld_factor.to();
        let partial_factor: f64 = partial_factor.to();
        N::default().steel_fillet_weld(throat_area, ultimate_strength, weld_factor, partial_factor).to()
    }

    fn steel_t_stub(stub: wit::SteelTStub) -> Result<wit::SteelTStubResistance, wit::Refusal> {
        let stub: SteelTStub = stub.to();
        N::default().steel_t_stub(stub).to()
    }
}

impl<N: NormPlugin + Default> subjects::steel_design_rules::Guest for Module<N> {
    fn steel_stiffeners_inertia(stiffeners: wit::SteelFlatStiffeners) -> Result<f64, wit::Refusal> {
        let stiffeners: SteelFlatStiffeners = stiffeners.to();
        N::default().steel_stiffeners_inertia(stiffeners).to()
    }

    fn steel_constants() -> Result<wit::SteelConstants, wit::Refusal> {
        N::default().steel_constants().to()
    }

    fn steel_joint_text() -> Result<String, wit::Refusal> {
        N::default().steel_joint_text().to()
    }

    fn steel_critical_moment_factor() -> Result<f64, wit::Refusal> {
        N::default().steel_critical_moment_factor().to()
    }
}

impl<N: NormPlugin + Default> subjects::deformation_rules::Guest for Module<N> {
    fn cantilever_deflection_span(length: f64) -> Result<f64, wit::Refusal> {
        let length: f64 = length.to();
        N::default().cantilever_deflection_span(length).to()
    }

    fn foundation_settlement_growth(years: f64) -> Result<f64, wit::Refusal> {
        let years: f64 = years.to();
        N::default().foundation_settlement_growth(years).to()
    }
}

impl<N: NormPlugin + Default> subjects::material_rules::Guest for Module<N> {
    fn material_class(word: String) -> Result<Option<wit::MaterialClass>, wit::Refusal> {
        let word: String = word.to();
        N::default().material_class(&word).to()
    }

    fn rebar_steel() -> Result<wit::RebarSteel, wit::Refusal> {
        N::default().rebar_steel().to()
    }

    fn steel_factors() -> Result<wit::SteelFactors, wit::Refusal> {
        N::default().steel_factors().to()
    }

    fn concrete_factors() -> Result<wit::ConcreteFactors, wit::Refusal> {
        N::default().concrete_factors().to()
    }

    fn concrete_design(strength: f64) -> Result<wit::ConcreteDesign, wit::Refusal> {
        let strength: f64 = strength.to();
        N::default().concrete_design(strength).to()
    }

    fn concrete_tensile_strength(strength: f64) -> Result<f64, wit::Refusal> {
        let strength: f64 = strength.to();
        N::default().concrete_tensile_strength(strength).to()
    }

    fn timber_factor(product: wit::TimberProduct) -> Result<f64, wit::Refusal> {
        let product: TimberProduct = product.to();
        N::default().timber_factor(product).to()
    }
}
