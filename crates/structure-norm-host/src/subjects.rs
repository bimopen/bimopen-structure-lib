// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Written by tests/interface.rs of structure-norm-api from the sources of that crate: not to be changed by hand.

use super::{Exports, Instance, LoadedNorm, To, read, wit};
use bimopen_structure_norm_api::*;
use wasmtime::component::{ComponentExportIndex, TypedFunc};

/// Answers for the subjects that a module leaves out.
struct Silent;

impl ActionRules for Silent {}
impl CombinationRules for Silent {}
impl ExistingBuildingRules for Silent {}
impl SeismicRules for Silent {}
impl CapacityDesignRules for Silent {}
impl LateralForceRules for Silent {}
impl NonlinearRules for Silent {}
impl WindRoofRules for Silent {}
impl TimberRules for Silent {}
impl MasonryRules for Silent {}
impl CompositeRules for Silent {}
impl SlabRules for Silent {}
impl ConcreteRules for Silent {}
impl ConcreteMemberRules for Silent {}
impl DetailingRules for Silent {}
impl DurabilityRules for Silent {}
impl FoundationRules for Silent {}
impl SteelRules for Silent {}
impl SteelDesignRules for Silent {}
impl DeformationRules for Silent {}
impl MaterialRules for Silent {}

/// The functions of an instance, by subject.
pub struct Calls {
    pub descriptor: TypedFunc<(), (wit::NormDescriptor,)>,
    action_rules: Option<ActionRulesCalls>,
    combination_rules: Option<CombinationRulesCalls>,
    existing_building_rules: Option<ExistingBuildingRulesCalls>,
    seismic_rules: Option<SeismicRulesCalls>,
    capacity_design_rules: Option<CapacityDesignRulesCalls>,
    lateral_force_rules: Option<LateralForceRulesCalls>,
    nonlinear_rules: Option<NonlinearRulesCalls>,
    wind_roof_rules: Option<WindRoofRulesCalls>,
    timber_rules: Option<TimberRulesCalls>,
    masonry_rules: Option<MasonryRulesCalls>,
    composite_rules: Option<CompositeRulesCalls>,
    slab_rules: Option<SlabRulesCalls>,
    concrete_rules: Option<ConcreteRulesCalls>,
    concrete_member_rules: Option<ConcreteMemberRulesCalls>,
    detailing_rules: Option<DetailingRulesCalls>,
    durability_rules: Option<DurabilityRulesCalls>,
    foundation_rules: Option<FoundationRulesCalls>,
    steel_rules: Option<SteelRulesCalls>,
    steel_design_rules: Option<SteelDesignRulesCalls>,
    deformation_rules: Option<DeformationRulesCalls>,
    material_rules: Option<MaterialRulesCalls>,
}

impl Calls {
    pub fn find(exports: &mut Exports<'_>) -> wasmtime::Result<Self> {
        let code = exports.interface("code").ok_or_else(|| wasmtime::Error::msg("it does not say which code it is"))?;
        let descriptor = exports.function(&code, "descriptor")?;
        Ok(Self {
            descriptor,
            action_rules: exports.interface("action-rules").map(|found| ActionRulesCalls::find(exports, &found)).transpose()?,
            combination_rules: exports.interface("combination-rules").map(|found| CombinationRulesCalls::find(exports, &found)).transpose()?,
            existing_building_rules: exports.interface("existing-building-rules").map(|found| ExistingBuildingRulesCalls::find(exports, &found)).transpose()?,
            seismic_rules: exports.interface("seismic-rules").map(|found| SeismicRulesCalls::find(exports, &found)).transpose()?,
            capacity_design_rules: exports.interface("capacity-design-rules").map(|found| CapacityDesignRulesCalls::find(exports, &found)).transpose()?,
            lateral_force_rules: exports.interface("lateral-force-rules").map(|found| LateralForceRulesCalls::find(exports, &found)).transpose()?,
            nonlinear_rules: exports.interface("nonlinear-rules").map(|found| NonlinearRulesCalls::find(exports, &found)).transpose()?,
            wind_roof_rules: exports.interface("wind-roof-rules").map(|found| WindRoofRulesCalls::find(exports, &found)).transpose()?,
            timber_rules: exports.interface("timber-rules").map(|found| TimberRulesCalls::find(exports, &found)).transpose()?,
            masonry_rules: exports.interface("masonry-rules").map(|found| MasonryRulesCalls::find(exports, &found)).transpose()?,
            composite_rules: exports.interface("composite-rules").map(|found| CompositeRulesCalls::find(exports, &found)).transpose()?,
            slab_rules: exports.interface("slab-rules").map(|found| SlabRulesCalls::find(exports, &found)).transpose()?,
            concrete_rules: exports.interface("concrete-rules").map(|found| ConcreteRulesCalls::find(exports, &found)).transpose()?,
            concrete_member_rules: exports.interface("concrete-member-rules").map(|found| ConcreteMemberRulesCalls::find(exports, &found)).transpose()?,
            detailing_rules: exports.interface("detailing-rules").map(|found| DetailingRulesCalls::find(exports, &found)).transpose()?,
            durability_rules: exports.interface("durability-rules").map(|found| DurabilityRulesCalls::find(exports, &found)).transpose()?,
            foundation_rules: exports.interface("foundation-rules").map(|found| FoundationRulesCalls::find(exports, &found)).transpose()?,
            steel_rules: exports.interface("steel-rules").map(|found| SteelRulesCalls::find(exports, &found)).transpose()?,
            steel_design_rules: exports.interface("steel-design-rules").map(|found| SteelDesignRulesCalls::find(exports, &found)).transpose()?,
            deformation_rules: exports.interface("deformation-rules").map(|found| DeformationRulesCalls::find(exports, &found)).transpose()?,
            material_rules: exports.interface("material-rules").map(|found| MaterialRulesCalls::find(exports, &found)).transpose()?,
        })
    }
}

struct ActionRulesCalls {
    snow_zones: TypedFunc<(), (Vec<wit::Choice>,)>,
    wind_zones: TypedFunc<(), (Vec<wit::Choice>,)>,
    wind_terrains: TypedFunc<(), (Vec<wit::Choice>,)>,
    snow_ground_load: TypedFunc<(wit::ChoiceId, f64), (Result<f64, wit::Refusal>,)>,
    snow_shape_coefficient: TypedFunc<(wit::SnowInput,), (Result<f64, wit::Refusal>,)>,
    snow_pressure: TypedFunc<(wit::SnowInput,), (Result<f64, wit::Refusal>,)>,
    wind_reference_velocity: TypedFunc<(wit::WindInput,), (Result<f64, wit::Refusal>,)>,
    wind_kinetic_pressure: TypedFunc<(wit::WindInput,), (Result<f64, wit::Refusal>,)>,
    wind_exposure_coefficient: TypedFunc<(wit::WindInput,), (Result<f64, wit::Refusal>,)>,
    wind_normal_pressure: TypedFunc<(wit::WindInput, wit::WindSide), (Result<f64, wit::Refusal>,)>,
    wind_tangential_pressure: TypedFunc<(wit::WindInput,), (Result<f64, wit::Refusal>,)>,
    wind_internal_coefficients: TypedFunc<(wit::WindInput,), (Result<Vec<f64>, wit::Refusal>,)>,
    wind_round_internal_coefficients: TypedFunc<(wit::WindInput, f64), (Result<Vec<f64>, wit::Refusal>,)>,
    wind_roof_internal_coefficients: TypedFunc<(wit::WindInput, Vec<wit::WindSide>), (Result<Option<Vec<f64>>, wit::Refusal>,)>,
    wind_states: TypedFunc<(wit::WindInput,), (Result<Vec<wit::WindInput>, wit::Refusal>,)>,
    wind_roof_states: TypedFunc<(wit::WindInput, Vec<wit::WindSide>), (Result<Option<Vec<wit::WindInput>>, wit::Refusal>,)>,
    wind_round_states: TypedFunc<(wit::WindInput, f64), (Result<Vec<wit::WindInput>, wit::Refusal>,)>,
}

impl ActionRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            snow_zones: exports.function(interface, "snow-zones")?,
            wind_zones: exports.function(interface, "wind-zones")?,
            wind_terrains: exports.function(interface, "wind-terrains")?,
            snow_ground_load: exports.function(interface, "snow-ground-load")?,
            snow_shape_coefficient: exports.function(interface, "snow-shape-coefficient")?,
            snow_pressure: exports.function(interface, "snow-pressure")?,
            wind_reference_velocity: exports.function(interface, "wind-reference-velocity")?,
            wind_kinetic_pressure: exports.function(interface, "wind-kinetic-pressure")?,
            wind_exposure_coefficient: exports.function(interface, "wind-exposure-coefficient")?,
            wind_normal_pressure: exports.function(interface, "wind-normal-pressure")?,
            wind_tangential_pressure: exports.function(interface, "wind-tangential-pressure")?,
            wind_internal_coefficients: exports.function(interface, "wind-internal-coefficients")?,
            wind_round_internal_coefficients: exports.function(interface, "wind-round-internal-coefficients")?,
            wind_roof_internal_coefficients: exports.function(interface, "wind-roof-internal-coefficients")?,
            wind_states: exports.function(interface, "wind-states")?,
            wind_roof_states: exports.function(interface, "wind-roof-states")?,
            wind_round_states: exports.function(interface, "wind-round-states")?,
        })
    }
}

struct CombinationRulesCalls {
    combination_action: TypedFunc<(u64, wit::ActionKind, wit::PsiFactors), (Result<wit::CombinationAction, wit::Refusal>,)>,
    use_category_factors: TypedFunc<(wit::UseCategory,), (Result<wit::PsiFactors, wit::Refusal>,)>,
    action_factor: TypedFunc<(wit::CombinationAction, wit::CombinationRule, bool), (Result<f64, wit::Refusal>,)>,
    allows_custom_partial_factors: TypedFunc<(), (bool,)>,
}

impl CombinationRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            combination_action: exports.function(interface, "combination-action")?,
            use_category_factors: exports.function(interface, "use-category-factors")?,
            action_factor: exports.function(interface, "action-factor")?,
            allows_custom_partial_factors: exports.function(interface, "allows-custom-partial-factors")?,
        })
    }
}

struct ExistingBuildingRulesCalls {
    existing_knowledge_factor: TypedFunc<(wit::KnowledgeLevel,), (Result<f64, wit::Refusal>,)>,
    masonry_types: TypedFunc<(), (Vec<wit::Choice>,)>,
    masonry_reference: TypedFunc<(wit::ChoiceId,), (Result<wit::MasonryReference, wit::Refusal>,)>,
    masonry_improvement: TypedFunc<(wit::MasonryCondition,), (Result<wit::MasonryImprovement, wit::Refusal>,)>,
    concrete_jacket: TypedFunc<(), (Result<wit::ConcreteJacketRule, wit::Refusal>,)>,
    concrete_jacket_thickness: TypedFunc<(f64, f64), (Result<wit::RcDetailCheck, wit::Refusal>,)>,
    steel_jacket_confinement: TypedFunc<(wit::SteelJacket, f64), (Result<f64, wit::Refusal>,)>,
    steel_jacketed_concrete: TypedFunc<(wit::SteelJacket, f64), (Result<wit::JacketedConcrete, wit::Refusal>,)>,
    steel_jacket_holds_lap: TypedFunc<(wit::SteelJacketLap,), (Result<bool, wit::Refusal>,)>,
    steel_jacket_shear: TypedFunc<(wit::SteelJacket, f64, f64), (Result<f64, wit::Refusal>,)>,
}

impl ExistingBuildingRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            existing_knowledge_factor: exports.function(interface, "existing-knowledge-factor")?,
            masonry_types: exports.function(interface, "masonry-types")?,
            masonry_reference: exports.function(interface, "masonry-reference")?,
            masonry_improvement: exports.function(interface, "masonry-improvement")?,
            concrete_jacket: exports.function(interface, "concrete-jacket")?,
            concrete_jacket_thickness: exports.function(interface, "concrete-jacket-thickness")?,
            steel_jacket_confinement: exports.function(interface, "steel-jacket-confinement")?,
            steel_jacketed_concrete: exports.function(interface, "steel-jacketed-concrete")?,
            steel_jacket_holds_lap: exports.function(interface, "steel-jacket-holds-lap")?,
            steel_jacket_shear: exports.function(interface, "steel-jacket-shear")?,
        })
    }
}

struct SeismicRulesCalls {
    topographic_categories: TypedFunc<(), (Vec<wit::Choice>,)>,
    topographic_factor: TypedFunc<(wit::ChoiceId,), (Result<f64, wit::Refusal>,)>,
    soil_categories: TypedFunc<(), (Vec<wit::Choice>,)>,
    stratigraphic_factor: TypedFunc<(wit::SiteHazard, wit::ChoiceId), (Result<f64, wit::Refusal>,)>,
    horizontal_spectrum_shape: TypedFunc<(wit::SiteHazard, wit::ChoiceId, f64), (Result<wit::SpectrumShape, wit::Refusal>,)>,
    vertical_spectrum_shape: TypedFunc<(wit::SiteHazard, wit::ChoiceId, f64), (Result<wit::SpectrumShape, wit::Refusal>,)>,
    spectral_acceleration: TypedFunc<(wit::SpectrumShape, wit::SiteHazard, wit::SpectrumKind, f64), (Result<f64, wit::Refusal>,)>,
    structural_behaviours: TypedFunc<(), (Vec<wit::Choice>,)>,
    dissipates: TypedFunc<(wit::ChoiceId,), (Result<bool, wit::Refusal>,)>,
    limit_state_spectra: TypedFunc<(wit::SeismicLimitState, Option<wit::ChoiceId>, (f64, f64)), (Result<wit::LimitStateSpectra, wit::Refusal>,)>,
    existing_behaviour: TypedFunc<(wit::SeismicStructure,), (Result<f64, wit::Refusal>,)>,
    secondary_members: TypedFunc<(), (Result<wit::SecondaryMembers, wit::Refusal>,)>,
    structure_behaviour: TypedFunc<(wit::StructureBehaviour,), (Result<wit::StructureBehaviourReading, wit::Refusal>,)>,
    elevation_regularity_factor: TypedFunc<(bool, bool), (Result<f64, wit::Refusal>,)>,
    drift_limit: TypedFunc<(wit::DriftLimitKind, wit::UsageClass), (Result<wit::DriftLimit, wit::Refusal>,)>,
    strength_due: TypedFunc<(wit::UsageClass, wit::SeismicLimitState), (Result<bool, wit::Refusal>,)>,
    overstrength_factor: TypedFunc<(wit::CapacityProtected, wit::ChoiceId), (Result<f64, wit::Refusal>,)>,
    vertical_component_limits: TypedFunc<(), (Result<wit::VerticalComponentLimits, wit::Refusal>,)>,
    directional_share: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
    accidental_eccentricity: TypedFunc<(bool,), (Result<f64, wit::Refusal>,)>,
    seismic_mass_factor: TypedFunc<(wit::CombinationAction,), (Result<f64, wit::Refusal>,)>,
    component_acceleration: TypedFunc<(wit::ComponentInput,), (Result<f64, wit::Refusal>,)>,
    modal_mass: TypedFunc<(), (Result<wit::ModalMass, wit::Refusal>,)>,
    admits_lateral_forces: TypedFunc<(f64, (f64, f64), bool), (Result<bool, wit::Refusal>,)>,
    approximate_period: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    second_order: TypedFunc<(f64,), (Result<wit::SecondOrder, wit::Refusal>,)>,
    displacement_ductility: TypedFunc<(f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    displacement_ductility_range: TypedFunc<(wit::SeismicLimitState, (f64, f64)), (Result<(f64, f64), wit::Refusal>,)>,
    pushover_forces: TypedFunc<(wit::PushoverMode,), (Result<wit::PrincipalForces, wit::Refusal>,)>,
    static_seismic_lambda: TypedFunc<(f64, Option<f64>, u64), (Result<f64, wit::Refusal>,)>,
}

impl SeismicRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            topographic_categories: exports.function(interface, "topographic-categories")?,
            topographic_factor: exports.function(interface, "topographic-factor")?,
            soil_categories: exports.function(interface, "soil-categories")?,
            stratigraphic_factor: exports.function(interface, "stratigraphic-factor")?,
            horizontal_spectrum_shape: exports.function(interface, "horizontal-spectrum-shape")?,
            vertical_spectrum_shape: exports.function(interface, "vertical-spectrum-shape")?,
            spectral_acceleration: exports.function(interface, "spectral-acceleration")?,
            structural_behaviours: exports.function(interface, "structural-behaviours")?,
            dissipates: exports.function(interface, "dissipates")?,
            limit_state_spectra: exports.function(interface, "limit-state-spectra")?,
            existing_behaviour: exports.function(interface, "existing-behaviour")?,
            secondary_members: exports.function(interface, "secondary-members")?,
            structure_behaviour: exports.function(interface, "structure-behaviour")?,
            elevation_regularity_factor: exports.function(interface, "elevation-regularity-factor")?,
            drift_limit: exports.function(interface, "drift-limit")?,
            strength_due: exports.function(interface, "strength-due")?,
            overstrength_factor: exports.function(interface, "overstrength-factor")?,
            vertical_component_limits: exports.function(interface, "vertical-component-limits")?,
            directional_share: exports.function(interface, "directional-share")?,
            accidental_eccentricity: exports.function(interface, "accidental-eccentricity")?,
            seismic_mass_factor: exports.function(interface, "seismic-mass-factor")?,
            component_acceleration: exports.function(interface, "component-acceleration")?,
            modal_mass: exports.function(interface, "modal-mass")?,
            admits_lateral_forces: exports.function(interface, "admits-lateral-forces")?,
            approximate_period: exports.function(interface, "approximate-period")?,
            second_order: exports.function(interface, "second-order")?,
            displacement_ductility: exports.function(interface, "displacement-ductility")?,
            displacement_ductility_range: exports.function(interface, "displacement-ductility-range")?,
            pushover_forces: exports.function(interface, "pushover-forces")?,
            static_seismic_lambda: exports.function(interface, "static-seismic-lambda")?,
        })
    }
}

struct CapacityDesignRulesCalls {
    capacity_checks: TypedFunc<(Option<wit::ChoiceId>,), (Result<wit::CapacityChecks, wit::Refusal>,)>,
    overstrength_choice: TypedFunc<(wit::CapacityProtected, wit::ChoiceId), (Result<Option<wit::OverstrengthChoice>, wit::Refusal>,)>,
    seismic_axial_ratio: TypedFunc<(bool, wit::ChoiceId), (Result<f64, wit::Refusal>,)>,
    column_foot_as_top: TypedFunc<(), (Result<bool, wit::Refusal>,)>,
    required_column_moment: TypedFunc<(f64, f64), (Result<f64, wit::Refusal>,)>,
    lesser_column_with_beams: TypedFunc<(), (Result<bool, wit::Refusal>,)>,
    hierarchy_at_last_storey: TypedFunc<(wit::CapacityProtected, bool), (Result<Option<wit::Clause>, wit::Refusal>,)>,
    beam_diagonals: TypedFunc<(wit::CyclicBeamShear, wit::ChoiceId), (Result<wit::BeamDiagonals, wit::Refusal>,)>,
    joint_strut: TypedFunc<(wit::JointStrut,), (Result<wit::JointStrutResistance, wit::Refusal>,)>,
    joint_confinement_stress: TypedFunc<(f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    joint_tie_share: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    diaphragm_amplification: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
    wall_is_slender: TypedFunc<(f64, f64), (Result<bool, wit::Refusal>,)>,
    wall_dissipative_height: TypedFunc<(f64, f64, u32, f64), (Result<f64, wit::Refusal>,)>,
    wall_flange_width: TypedFunc<(f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    wall_shear_amplification: TypedFunc<(wit::WallShearGrowth,), (Result<f64, wit::Refusal>,)>,
    wall_shear_envelope: TypedFunc<(f64, f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    weak_wall_shear_amplification: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    weak_wall_axial_share: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    wall_lever_ratio: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
    wall_strut_factor: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
    wall_web: TypedFunc<(wit::WallWeb,), (Result<wit::WallWebResistance, wit::Refusal>,)>,
    wall_sliding: TypedFunc<(wit::WallSliding,), (Result<wit::WallSlidingResistance, wit::Refusal>,)>,
    curvature_ductility: TypedFunc<(f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    dissipative_steel_axial_ratio: TypedFunc<(wit::DissipativeSteelMember,), (Result<Option<f64>, wit::Refusal>,)>,
    dissipative_brace_slenderness: TypedFunc<(wit::SteelBracing, u32), (Result<wit::BraceSlenderness, wit::Refusal>,)>,
    dissipative_brace_tubes: TypedFunc<(), (Result<wit::BraceTubes, wit::Refusal>,)>,
    dissipative_steel_class: TypedFunc<(wit::ChoiceId, f64), (Result<u8, wit::Refusal>,)>,
    steel_link_limits: TypedFunc<(f64, f64, f64), (Result<wit::SteelLinkLimits, wit::Refusal>,)>,
    steel_link_rotation_demand: TypedFunc<(f64, f64), (Result<f64, wit::Refusal>,)>,
    dissipative_steel_overstrength: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    bracing_in_tension_alone: TypedFunc<(wit::SteelBracing,), (Result<bool, wit::Refusal>,)>,
    k_bracing_refused: TypedFunc<(), (Result<Option<wit::Clause>, wit::Refusal>,)>,
    brace_area_difference: TypedFunc<(), (Result<Option<f64>, wit::Refusal>,)>,
    dissipative_brace_spread: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
    buckled_brace_share: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
    bolted_brace_net_area: TypedFunc<(f64, f64, (f64, f64)), (Result<f64, wit::Refusal>,)>,
    steel_hinge_modulus: TypedFunc<(bool, Option<u8>), (Result<Option<wit::SteelHingeModulus>, wit::Refusal>,)>,
    steel_beam_overstrength: TypedFunc<(f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    dissipative_steel_shear_ratio: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
    steel_link_resistance: TypedFunc<(wit::SteelLinkSection,), (Result<wit::SteelLinkResistance, wit::Refusal>,)>,
    steel_link_left_by_axial: TypedFunc<(f64,), (Result<(f64, f64), wit::Refusal>,)>,
    steel_link_greatest_length: TypedFunc<(f64, f64, f64, f64), (Result<Option<f64>, wit::Refusal>,)>,
    steel_link_hardening: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
    steel_link_stiffening: TypedFunc<(wit::SteelLinkSection, bool, bool, f64), (Result<wit::SteelLinkStiffening, wit::Refusal>,)>,
    steel_link_middle_stiffening: TypedFunc<(wit::SteelLinkSection, bool, bool, f64, Option<f64>), (Result<Option<wit::SteelLinkMiddleStiffening>, wit::Refusal>,)>,
    steel_link_plates: TypedFunc<(bool, bool), (Result<wit::SteelLinkPlates, wit::Refusal>,)>,
    steel_panel_plates: TypedFunc<(wit::SteelPanelPlates,), (Result<f64, wit::Refusal>,)>,
    steel_pendulum: TypedFunc<(wit::PendulumShape,), (Result<bool, wit::Refusal>,)>,
    steel_pendulum_behaviour: TypedFunc<(wit::ChoiceId,), (Result<f64, wit::Refusal>,)>,
    steel_pendulum_limits: TypedFunc<(), (Result<wit::PendulumLimits, wit::Refusal>,)>,
    steel_pendulum_growth: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
    steel_link_spread: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
}

impl CapacityDesignRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            capacity_checks: exports.function(interface, "capacity-checks")?,
            overstrength_choice: exports.function(interface, "overstrength-choice")?,
            seismic_axial_ratio: exports.function(interface, "seismic-axial-ratio")?,
            column_foot_as_top: exports.function(interface, "column-foot-as-top")?,
            required_column_moment: exports.function(interface, "required-column-moment")?,
            lesser_column_with_beams: exports.function(interface, "lesser-column-with-beams")?,
            hierarchy_at_last_storey: exports.function(interface, "hierarchy-at-last-storey")?,
            beam_diagonals: exports.function(interface, "beam-diagonals")?,
            joint_strut: exports.function(interface, "joint-strut")?,
            joint_confinement_stress: exports.function(interface, "joint-confinement-stress")?,
            joint_tie_share: exports.function(interface, "joint-tie-share")?,
            diaphragm_amplification: exports.function(interface, "diaphragm-amplification")?,
            wall_is_slender: exports.function(interface, "wall-is-slender")?,
            wall_dissipative_height: exports.function(interface, "wall-dissipative-height")?,
            wall_flange_width: exports.function(interface, "wall-flange-width")?,
            wall_shear_amplification: exports.function(interface, "wall-shear-amplification")?,
            wall_shear_envelope: exports.function(interface, "wall-shear-envelope")?,
            weak_wall_shear_amplification: exports.function(interface, "weak-wall-shear-amplification")?,
            weak_wall_axial_share: exports.function(interface, "weak-wall-axial-share")?,
            wall_lever_ratio: exports.function(interface, "wall-lever-ratio")?,
            wall_strut_factor: exports.function(interface, "wall-strut-factor")?,
            wall_web: exports.function(interface, "wall-web")?,
            wall_sliding: exports.function(interface, "wall-sliding")?,
            curvature_ductility: exports.function(interface, "curvature-ductility")?,
            dissipative_steel_axial_ratio: exports.function(interface, "dissipative-steel-axial-ratio")?,
            dissipative_brace_slenderness: exports.function(interface, "dissipative-brace-slenderness")?,
            dissipative_brace_tubes: exports.function(interface, "dissipative-brace-tubes")?,
            dissipative_steel_class: exports.function(interface, "dissipative-steel-class")?,
            steel_link_limits: exports.function(interface, "steel-link-limits")?,
            steel_link_rotation_demand: exports.function(interface, "steel-link-rotation-demand")?,
            dissipative_steel_overstrength: exports.function(interface, "dissipative-steel-overstrength")?,
            bracing_in_tension_alone: exports.function(interface, "bracing-in-tension-alone")?,
            k_bracing_refused: exports.function(interface, "k-bracing-refused")?,
            brace_area_difference: exports.function(interface, "brace-area-difference")?,
            dissipative_brace_spread: exports.function(interface, "dissipative-brace-spread")?,
            buckled_brace_share: exports.function(interface, "buckled-brace-share")?,
            bolted_brace_net_area: exports.function(interface, "bolted-brace-net-area")?,
            steel_hinge_modulus: exports.function(interface, "steel-hinge-modulus")?,
            steel_beam_overstrength: exports.function(interface, "steel-beam-overstrength")?,
            dissipative_steel_shear_ratio: exports.function(interface, "dissipative-steel-shear-ratio")?,
            steel_link_resistance: exports.function(interface, "steel-link-resistance")?,
            steel_link_left_by_axial: exports.function(interface, "steel-link-left-by-axial")?,
            steel_link_greatest_length: exports.function(interface, "steel-link-greatest-length")?,
            steel_link_hardening: exports.function(interface, "steel-link-hardening")?,
            steel_link_stiffening: exports.function(interface, "steel-link-stiffening")?,
            steel_link_middle_stiffening: exports.function(interface, "steel-link-middle-stiffening")?,
            steel_link_plates: exports.function(interface, "steel-link-plates")?,
            steel_panel_plates: exports.function(interface, "steel-panel-plates")?,
            steel_pendulum: exports.function(interface, "steel-pendulum")?,
            steel_pendulum_behaviour: exports.function(interface, "steel-pendulum-behaviour")?,
            steel_pendulum_limits: exports.function(interface, "steel-pendulum-limits")?,
            steel_pendulum_growth: exports.function(interface, "steel-pendulum-growth")?,
            steel_link_spread: exports.function(interface, "steel-link-spread")?,
        })
    }
}

struct LateralForceRulesCalls {
    lateral_force_shape: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
}

impl LateralForceRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            lateral_force_shape: exports.function(interface, "lateral-force-shape")?,
        })
    }
}

struct NonlinearRulesCalls {
    bilinear_rule: TypedFunc<(), (Result<wit::BilinearRule, wit::Refusal>,)>,
    inelastic_displacement: TypedFunc<(wit::EquivalentDemand,), (Result<f64, wit::Refusal>,)>,
    adaptive_distribution_due: TypedFunc<(f64, (f64, f64)), (Result<bool, wit::Refusal>,)>,
}

impl NonlinearRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            bilinear_rule: exports.function(interface, "bilinear-rule")?,
            inelastic_displacement: exports.function(interface, "inelastic-displacement")?,
            adaptive_distribution_due: exports.function(interface, "adaptive-distribution-due")?,
        })
    }
}

struct WindRoofRulesCalls {
    wind_roof_rule: TypedFunc<(wit::WindInput,), (Result<wit::WindRoofRule, wit::Refusal>,)>,
}

impl WindRoofRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            wind_roof_rule: exports.function(interface, "wind-roof-rule")?,
        })
    }
}

struct TimberRulesCalls {
    timber_bracing_parameters: TypedFunc<(), (Result<wit::TimberBracingParameters, wit::Refusal>,)>,
    timber_braced_free_length: TypedFunc<(f64,), (Result<Option<f64>, wit::Refusal>,)>,
    timber_effective_length_ratio: TypedFunc<(wit::TimberBeamScheme, wit::TimberLoadPattern), (Result<f64, wit::Refusal>,)>,
    timber_load_position_correction: TypedFunc<(wit::TimberBeamScheme, wit::TimberLoadPosition), (Result<f64, wit::Refusal>,)>,
    timber_service_classes: TypedFunc<(), (Vec<wit::Choice>,)>,
    timber_load_durations: TypedFunc<(), (Vec<wit::Choice>,)>,
    timber_strength_factor: TypedFunc<(wit::ChoiceId, wit::ChoiceId), (Result<f64, wit::Refusal>,)>,
    timber_creep_factor: TypedFunc<(wit::ChoiceId,), (Result<f64, wit::Refusal>,)>,
    timber_size_factor: TypedFunc<(f64, wit::TimberColumnType), (Result<f64, wit::Refusal>,)>,
    timber_interaction: TypedFunc<(wit::TimberStressRatios, wit::TimberSectionShape), (Result<wit::TimberInteraction, wit::Refusal>,)>,
    timber_torsion_factor: TypedFunc<(wit::TimberSectionShape, f64, f64), (Result<f64, wit::Refusal>,)>,
    timber_shear_torsion: TypedFunc<(f64, f64), (Result<f64, wit::Refusal>,)>,
    timber_column_reduction: TypedFunc<(f64, wit::TimberColumnType), (Result<wit::TimberReduction, wit::Refusal>,)>,
    timber_beam_critical_stress: TypedFunc<(f64, f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    timber_beam_reduction: TypedFunc<(f64,), (Result<wit::TimberReduction, wit::Refusal>,)>,
    timber_deflections: TypedFunc<(f64, f64, f64, f64, f64), (Result<(f64, f64, f64), wit::Refusal>,)>,
    timber_deflection_limits: TypedFunc<(), (Result<(f64, f64, f64), wit::Refusal>,)>,
    timber_crack_factor: TypedFunc<(f64, wit::TimberColumnType), (Result<f64, wit::Refusal>,)>,
    timber_buckling_interaction: TypedFunc<(f64, (f64, f64), wit::TimberSectionShape), (Result<f64, wit::Refusal>,)>,
}

impl TimberRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            timber_bracing_parameters: exports.function(interface, "timber-bracing-parameters")?,
            timber_braced_free_length: exports.function(interface, "timber-braced-free-length")?,
            timber_effective_length_ratio: exports.function(interface, "timber-effective-length-ratio")?,
            timber_load_position_correction: exports.function(interface, "timber-load-position-correction")?,
            timber_service_classes: exports.function(interface, "timber-service-classes")?,
            timber_load_durations: exports.function(interface, "timber-load-durations")?,
            timber_strength_factor: exports.function(interface, "timber-strength-factor")?,
            timber_creep_factor: exports.function(interface, "timber-creep-factor")?,
            timber_size_factor: exports.function(interface, "timber-size-factor")?,
            timber_interaction: exports.function(interface, "timber-interaction")?,
            timber_torsion_factor: exports.function(interface, "timber-torsion-factor")?,
            timber_shear_torsion: exports.function(interface, "timber-shear-torsion")?,
            timber_column_reduction: exports.function(interface, "timber-column-reduction")?,
            timber_beam_critical_stress: exports.function(interface, "timber-beam-critical-stress")?,
            timber_beam_reduction: exports.function(interface, "timber-beam-reduction")?,
            timber_deflections: exports.function(interface, "timber-deflections")?,
            timber_deflection_limits: exports.function(interface, "timber-deflection-limits")?,
            timber_crack_factor: exports.function(interface, "timber-crack-factor")?,
            timber_buckling_interaction: exports.function(interface, "timber-buckling-interaction")?,
        })
    }
}

struct MasonryRulesCalls {
    infill_behaviour_factor: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
    masonry_shear_strength: TypedFunc<(wit::MasonryShear,), (Result<f64, wit::Refusal>,)>,
    masonry_execution_eccentricity: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    masonry_eccentricities: TypedFunc<(f64, f64, f64), (Result<wit::MasonryEccentricities, wit::Refusal>,)>,
    masonry_axial_reduction: TypedFunc<(f64, f64), (Result<f64, wit::Refusal>,)>,
    masonry_wall_limits: TypedFunc<(), (Result<wit::MasonryWallLimits, wit::Refusal>,)>,
    masonry_stress_block: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
    masonry_tension_strength: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
    masonry_bearing_enhancement: TypedFunc<(wit::MasonryBearing,), (Result<wit::MasonryBearingEnhancement, wit::Refusal>,)>,
    masonry_coupling_beam_shear: TypedFunc<(f64, f64, f64, f64, f64), (Result<(f64, f64), wit::Refusal>,)>,
    masonry_tied_compression: TypedFunc<(f64, f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    masonry_interlocking_tension: TypedFunc<(wit::MasonryInterlocking,), (Result<wit::MasonryTension, wit::Refusal>,)>,
    masonry_diagonal_shear: TypedFunc<(wit::MasonryDiagonal,), (Result<f64, wit::Refusal>,)>,
    masonry_stepped_shear: TypedFunc<(wit::MasonryStepped,), (Result<f64, wit::Refusal>,)>,
    masonry_chord_rotation: TypedFunc<(wit::MasonryChord,), (Result<f64, wit::Refusal>,)>,
    masonry_residual_shear: TypedFunc<(wit::MasonryLintel,), (Result<wit::MasonryResidual, wit::Refusal>,)>,
    masonry_mean_shear_strength: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    masonry_reinforced_section: TypedFunc<(), (Result<wit::MasonryReinforcedSection, wit::Refusal>,)>,
    masonry_reinforcement_detailing: TypedFunc<(wit::MasonryWallBars,), (Result<Vec<wit::RcDetailCheck>, wit::Refusal>,)>,
    masonry_reinforced_shear: TypedFunc<(wit::MasonryReinforcedShear,), (Result<f64, wit::Refusal>,)>,
    masonry_behaviour: TypedFunc<(wit::MasonryBehaviour,), (Result<f64, wit::Refusal>,)>,
    masonry_beside: TypedFunc<(wit::MasonryBeside,), (Result<f64, wit::Refusal>,)>,
    masonry_confined_section: TypedFunc<(), (Result<wit::MasonryReinforcedSection, wit::Refusal>,)>,
    masonry_curve_rule: TypedFunc<(bool,), (Result<wit::MasonryCurveRule, wit::Refusal>,)>,
    masonry_curve_limit: TypedFunc<(wit::MasonryCurve,), (Result<wit::MasonryCurveLimit, wit::Refusal>,)>,
}

impl MasonryRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            infill_behaviour_factor: exports.function(interface, "infill-behaviour-factor")?,
            masonry_shear_strength: exports.function(interface, "masonry-shear-strength")?,
            masonry_execution_eccentricity: exports.function(interface, "masonry-execution-eccentricity")?,
            masonry_eccentricities: exports.function(interface, "masonry-eccentricities")?,
            masonry_axial_reduction: exports.function(interface, "masonry-axial-reduction")?,
            masonry_wall_limits: exports.function(interface, "masonry-wall-limits")?,
            masonry_stress_block: exports.function(interface, "masonry-stress-block")?,
            masonry_tension_strength: exports.function(interface, "masonry-tension-strength")?,
            masonry_bearing_enhancement: exports.function(interface, "masonry-bearing-enhancement")?,
            masonry_coupling_beam_shear: exports.function(interface, "masonry-coupling-beam-shear")?,
            masonry_tied_compression: exports.function(interface, "masonry-tied-compression")?,
            masonry_interlocking_tension: exports.function(interface, "masonry-interlocking-tension")?,
            masonry_diagonal_shear: exports.function(interface, "masonry-diagonal-shear")?,
            masonry_stepped_shear: exports.function(interface, "masonry-stepped-shear")?,
            masonry_chord_rotation: exports.function(interface, "masonry-chord-rotation")?,
            masonry_residual_shear: exports.function(interface, "masonry-residual-shear")?,
            masonry_mean_shear_strength: exports.function(interface, "masonry-mean-shear-strength")?,
            masonry_reinforced_section: exports.function(interface, "masonry-reinforced-section")?,
            masonry_reinforcement_detailing: exports.function(interface, "masonry-reinforcement-detailing")?,
            masonry_reinforced_shear: exports.function(interface, "masonry-reinforced-shear")?,
            masonry_behaviour: exports.function(interface, "masonry-behaviour")?,
            masonry_beside: exports.function(interface, "masonry-beside")?,
            masonry_confined_section: exports.function(interface, "masonry-confined-section")?,
            masonry_curve_rule: exports.function(interface, "masonry-curve-rule")?,
            masonry_curve_limit: exports.function(interface, "masonry-curve-limit")?,
        })
    }
}

struct CompositeRulesCalls {
    composite_environment_factor: TypedFunc<(wit::CompositeKind, wit::FibreType, wit::FibreExposure), (Result<f64, wit::Refusal>,)>,
    composite_factor_limits: TypedFunc<(), (Result<wit::CompositeFactorLimits, wit::Refusal>,)>,
    composite_design_value: TypedFunc<(f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    composite_corner_radius: TypedFunc<(wit::CompositeKind,), (Result<f64, wit::Refusal>,)>,
    composite_resistance_limit: TypedFunc<(wit::CompositeKind, wit::StrengthenedMaterial, bool), (Result<Option<f64>, wit::Refusal>,)>,
    composite_under_earthquake: TypedFunc<(wit::CompositeKind, wit::StrengthenedMaterial), (Result<bool, wit::Refusal>,)>,
    composite_web_closed: TypedFunc<(wit::WebWrap,), (Result<bool, wit::Refusal>,)>,
    composite_truss: TypedFunc<(wit::CompositeKind,), (Result<wit::CompositeTruss, wit::Refusal>,)>,
    confined_strength: TypedFunc<(wit::ConfinedCompression,), (Result<wit::ConfinedStrength, wit::Refusal>,)>,
    polymer_long_term_factor: TypedFunc<(wit::FibreType, bool), (Result<f64, wit::Refusal>,)>,
    polymer_bond: TypedFunc<(wit::FrpSheet, wit::FrpSupport, wit::FibreSystem, f64), (Result<wit::FrpBond, wit::Refusal>,)>,
    polymer_end_stress: TypedFunc<(wit::FrpBond, f64), (Result<f64, wit::Refusal>,)>,
    polymer_design_strain: TypedFunc<(wit::FrpSheet, wit::FrpBond, f64, f64), (Result<f64, wit::Refusal>,)>,
    polymer_web_stress: TypedFunc<(wit::FrpShearStrips, wit::FrpSheet, wit::FrpBond), (Result<f64, wit::Refusal>,)>,
    polymer_round_strain: TypedFunc<(wit::FrpSheet,), (Result<f64, wit::Refusal>,)>,
    polymer_torsion_struts: TypedFunc<(), (Result<(f64, f64), wit::Refusal>,)>,
    polymer_panel_shear: TypedFunc<(), (Result<wit::FrpPanelShear, wit::Refusal>,)>,
    polymer_wall: TypedFunc<(), (Result<wit::FrpWallRules, wit::Refusal>,)>,
    polymer_levelled: TypedFunc<(wit::FrpSheet, f64, f64), (Result<wit::FrpSheet, wit::Refusal>,)>,
    polymer_upright_spacing: TypedFunc<(f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    polymer_lintel: TypedFunc<(f64, f64, f64, f64), (Result<(f64, f64), wit::Refusal>,)>,
    polymer_joint_friction: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    polymer_confinement: TypedFunc<(wit::FrpConfinement, wit::FrpSheet, wit::StrengthenedMaterial), (Result<wit::ConfiningPressure, wit::Refusal>,)>,
    polymer_confinement_strain: TypedFunc<(wit::FrpSheet,), (Result<f64, wit::Refusal>,)>,
    polymer_ductility_strain: TypedFunc<(wit::FrpSheet,), (Result<f64, wit::Refusal>,)>,
    confined_ultimate_strain: TypedFunc<(f64, f64), (Result<f64, wit::Refusal>,)>,
    mortar_debonding_strain: TypedFunc<(wit::FrcmSystem, f64), (Result<f64, wit::Refusal>,)>,
    mortar_wall: TypedFunc<(), (Result<wit::FrcmWallRules, wit::Refusal>,)>,
    mortar_vault: TypedFunc<(), (Result<wit::FrcmVaultRules, wit::Refusal>,)>,
    mortar_vault_spacing: TypedFunc<(f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    mortar_beam_overlap: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    mortar_least_concrete: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
    mortar_web_share: TypedFunc<(wit::FrcmShearJacket,), (Result<f64, wit::Refusal>,)>,
    mortar_confinement: TypedFunc<(wit::FrcmConfinement,), (Result<wit::ConfiningPressure, wit::Refusal>,)>,
    mortar_confinement_strain: TypedFunc<(wit::FrcmConfinement, wit::FrcmSystem, wit::FrcmCore), (Result<f64, wit::Refusal>,)>,
}

impl CompositeRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            composite_environment_factor: exports.function(interface, "composite-environment-factor")?,
            composite_factor_limits: exports.function(interface, "composite-factor-limits")?,
            composite_design_value: exports.function(interface, "composite-design-value")?,
            composite_corner_radius: exports.function(interface, "composite-corner-radius")?,
            composite_resistance_limit: exports.function(interface, "composite-resistance-limit")?,
            composite_under_earthquake: exports.function(interface, "composite-under-earthquake")?,
            composite_web_closed: exports.function(interface, "composite-web-closed")?,
            composite_truss: exports.function(interface, "composite-truss")?,
            confined_strength: exports.function(interface, "confined-strength")?,
            polymer_long_term_factor: exports.function(interface, "polymer-long-term-factor")?,
            polymer_bond: exports.function(interface, "polymer-bond")?,
            polymer_end_stress: exports.function(interface, "polymer-end-stress")?,
            polymer_design_strain: exports.function(interface, "polymer-design-strain")?,
            polymer_web_stress: exports.function(interface, "polymer-web-stress")?,
            polymer_round_strain: exports.function(interface, "polymer-round-strain")?,
            polymer_torsion_struts: exports.function(interface, "polymer-torsion-struts")?,
            polymer_panel_shear: exports.function(interface, "polymer-panel-shear")?,
            polymer_wall: exports.function(interface, "polymer-wall")?,
            polymer_levelled: exports.function(interface, "polymer-levelled")?,
            polymer_upright_spacing: exports.function(interface, "polymer-upright-spacing")?,
            polymer_lintel: exports.function(interface, "polymer-lintel")?,
            polymer_joint_friction: exports.function(interface, "polymer-joint-friction")?,
            polymer_confinement: exports.function(interface, "polymer-confinement")?,
            polymer_confinement_strain: exports.function(interface, "polymer-confinement-strain")?,
            polymer_ductility_strain: exports.function(interface, "polymer-ductility-strain")?,
            confined_ultimate_strain: exports.function(interface, "confined-ultimate-strain")?,
            mortar_debonding_strain: exports.function(interface, "mortar-debonding-strain")?,
            mortar_wall: exports.function(interface, "mortar-wall")?,
            mortar_vault: exports.function(interface, "mortar-vault")?,
            mortar_vault_spacing: exports.function(interface, "mortar-vault-spacing")?,
            mortar_beam_overlap: exports.function(interface, "mortar-beam-overlap")?,
            mortar_least_concrete: exports.function(interface, "mortar-least-concrete")?,
            mortar_web_share: exports.function(interface, "mortar-web-share")?,
            mortar_confinement: exports.function(interface, "mortar-confinement")?,
            mortar_confinement_strain: exports.function(interface, "mortar-confinement-strain")?,
        })
    }
}

struct SlabRulesCalls {
    slab_design_moments: TypedFunc<((f64, f64, f64),), (Result<wit::SlabMoments, wit::Refusal>,)>,
    slab_design_membrane: TypedFunc<((f64, f64, f64),), (Result<(f64, f64), wit::Refusal>,)>,
    slab_plain_moment: TypedFunc<(wit::SlabPlainSection,), (Result<f64, wit::Refusal>,)>,
    slab_equivalent_diameter: TypedFunc<(f64, f64), (Result<f64, wit::Refusal>,)>,
    slab_punched_depth: TypedFunc<(wit::SlabPunchedMesh,), (Result<wit::SlabPunchedDepth, wit::Refusal>,)>,
    slab_punched_width: TypedFunc<(f64, f64), (Result<f64, wit::Refusal>,)>,
}

impl SlabRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            slab_design_moments: exports.function(interface, "slab-design-moments")?,
            slab_design_membrane: exports.function(interface, "slab-design-membrane")?,
            slab_plain_moment: exports.function(interface, "slab-plain-moment")?,
            slab_equivalent_diameter: exports.function(interface, "slab-equivalent-diameter")?,
            slab_punched_depth: exports.function(interface, "slab-punched-depth")?,
            slab_punched_width: exports.function(interface, "slab-punched-width")?,
        })
    }
}

struct ConcreteRulesCalls {
    concrete_stress_limits: TypedFunc<(wit::RcServiceCombination,), (Result<wit::RcServiceStressLimits, wit::Refusal>,)>,
    concrete_environments: TypedFunc<(), (Vec<wit::Choice>,)>,
    concrete_effective_tension_depth: TypedFunc<(f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    concrete_crack_width: TypedFunc<(wit::RcCrackedTie,), (Result<wit::RcCrackWidth, wit::Refusal>,)>,
    concrete_crack_verdict: TypedFunc<(wit::RcCrackDemand,), (Result<wit::RcCrackVerdict, wit::Refusal>,)>,
    concrete_cracked_share: TypedFunc<(f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    concrete_effective_curvature: TypedFunc<(f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    concrete_deflection_limit: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    concrete_truss: TypedFunc<(), (Result<wit::RcTruss, wit::Refusal>,)>,
    concrete_strut_factor: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    concrete_shear_without_bars: TypedFunc<(wit::RcShearWithoutBars,), (Result<wit::RcShearWithoutBarsResistance, wit::Refusal>,)>,
    concrete_torsion_wall_thickness: TypedFunc<(f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    concrete_strut_interaction: TypedFunc<(f64, f64), (Result<f64, wit::Refusal>,)>,
    concrete_cyclic_shear: TypedFunc<(wit::RcCyclicShear,), (Result<wit::RcCyclicShearResistance, wit::Refusal>,)>,
    concrete_punching_face: TypedFunc<(wit::RcPunchingSection,), (Result<wit::RcPunchingFaceResistance, wit::Refusal>,)>,
    concrete_punching_interior: TypedFunc<(wit::RcPunchingSection,), (Result<wit::RcPunchingResistance, wit::Refusal>,)>,
    concrete_punching_bars: TypedFunc<(f64, f64), (Result<wit::RcPunchingBars, wit::Refusal>,)>,
    concrete_least_eccentricity: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    concrete_second_order: TypedFunc<(wit::RcSlenderColumn,), (Result<wit::RcSecondOrder, wit::Refusal>,)>,
    concrete_existing_joint_strengths: TypedFunc<(wit::RcExistingJoint,), (Result<(f64, f64), wit::Refusal>,)>,
    concrete_redistribution_limits: TypedFunc<(), (Result<wit::RcRedistributionLimits, wit::Refusal>,)>,
}

impl ConcreteRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            concrete_stress_limits: exports.function(interface, "concrete-stress-limits")?,
            concrete_environments: exports.function(interface, "concrete-environments")?,
            concrete_effective_tension_depth: exports.function(interface, "concrete-effective-tension-depth")?,
            concrete_crack_width: exports.function(interface, "concrete-crack-width")?,
            concrete_crack_verdict: exports.function(interface, "concrete-crack-verdict")?,
            concrete_cracked_share: exports.function(interface, "concrete-cracked-share")?,
            concrete_effective_curvature: exports.function(interface, "concrete-effective-curvature")?,
            concrete_deflection_limit: exports.function(interface, "concrete-deflection-limit")?,
            concrete_truss: exports.function(interface, "concrete-truss")?,
            concrete_strut_factor: exports.function(interface, "concrete-strut-factor")?,
            concrete_shear_without_bars: exports.function(interface, "concrete-shear-without-bars")?,
            concrete_torsion_wall_thickness: exports.function(interface, "concrete-torsion-wall-thickness")?,
            concrete_strut_interaction: exports.function(interface, "concrete-strut-interaction")?,
            concrete_cyclic_shear: exports.function(interface, "concrete-cyclic-shear")?,
            concrete_punching_face: exports.function(interface, "concrete-punching-face")?,
            concrete_punching_interior: exports.function(interface, "concrete-punching-interior")?,
            concrete_punching_bars: exports.function(interface, "concrete-punching-bars")?,
            concrete_least_eccentricity: exports.function(interface, "concrete-least-eccentricity")?,
            concrete_second_order: exports.function(interface, "concrete-second-order")?,
            concrete_existing_joint_strengths: exports.function(interface, "concrete-existing-joint-strengths")?,
            concrete_redistribution_limits: exports.function(interface, "concrete-redistribution-limits")?,
        })
    }
}

struct ConcreteMemberRulesCalls {
    concrete_modular_ratio: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
    crack_modular_ratio: TypedFunc<(f64, f64), (Result<f64, wit::Refusal>,)>,
    chord_rotation_by_curvature: TypedFunc<(wit::ChordSection, f64, f64), (Result<f64, wit::Refusal>,)>,
    chord_rotations: TypedFunc<(wit::ChordSection,), (Result<wit::ChordRotations, wit::Refusal>,)>,
    chord_rotation_limit: TypedFunc<(wit::ChordRotations, wit::SeismicLimitState), (Result<f64, wit::Refusal>,)>,
    confined_share: TypedFunc<((f64, f64), Vec<f64>, f64), (Result<f64, wit::Refusal>,)>,
    round_confined_share: TypedFunc<(f64, f64, bool), (Result<f64, wit::Refusal>,)>,
    wall_edge_length: TypedFunc<(f64, f64), (Result<f64, wit::Refusal>,)>,
    wall_web_rows: TypedFunc<(f64,), (Result<wit::WallWebRows, wit::Refusal>,)>,
    wall_bending_shift: TypedFunc<(f64, f64, u32, f64), (Result<Option<f64>, wit::Refusal>,)>,
}

impl ConcreteMemberRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            concrete_modular_ratio: exports.function(interface, "concrete-modular-ratio")?,
            crack_modular_ratio: exports.function(interface, "crack-modular-ratio")?,
            chord_rotation_by_curvature: exports.function(interface, "chord-rotation-by-curvature")?,
            chord_rotations: exports.function(interface, "chord-rotations")?,
            chord_rotation_limit: exports.function(interface, "chord-rotation-limit")?,
            confined_share: exports.function(interface, "confined-share")?,
            round_confined_share: exports.function(interface, "round-confined-share")?,
            wall_edge_length: exports.function(interface, "wall-edge-length")?,
            wall_web_rows: exports.function(interface, "wall-web-rows")?,
            wall_bending_shift: exports.function(interface, "wall-bending-shift")?,
        })
    }
}

struct DetailingRulesCalls {
    beam_detailing: TypedFunc<(wit::RcBeamDetailingInput,), (Result<Vec<wit::RcDetailCheck>, wit::Refusal>,)>,
    beam_detailing_missing: TypedFunc<(wit::RcBeamDetailingInput,), (Result<Vec<wit::RcDetailRule>, wit::Refusal>,)>,
    column_detailing: TypedFunc<(wit::RcColumnDetailingInput,), (Result<Vec<wit::RcDetailCheck>, wit::Refusal>,)>,
    column_detailing_missing: TypedFunc<(wit::RcColumnDetailingInput,), (Result<Vec<wit::RcDetailRule>, wit::Refusal>,)>,
    wall_detailing: TypedFunc<(wit::RcWallDetailingInput,), (Result<Vec<wit::RcDetailCheck>, wit::Refusal>,)>,
    least_beam_bars: TypedFunc<(f64, f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    least_column_bars: TypedFunc<(f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    beam_stirrup_spacing: TypedFunc<(f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    column_stirrup_spacing: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    shear_torsion_stirrups: TypedFunc<(f64, f64), (Result<f64, wit::Refusal>,)>,
    dissipative_beam_length: TypedFunc<(f64, wit::ChoiceId), (Result<f64, wit::Refusal>,)>,
    dissipative_column_length: TypedFunc<(f64, f64), (Result<f64, wit::Refusal>,)>,
    dissipative_beam_stirrup_spacing: TypedFunc<(f64, f64, f64, wit::ChoiceId), (Result<f64, wit::Refusal>,)>,
    dissipative_column_stirrup_spacing: TypedFunc<(f64, f64, wit::ChoiceId), (Result<f64, wit::Refusal>,)>,
    confinement_requirement: TypedFunc<(bool, f64, f64, f64, f64), (Result<wit::RuledF64, wit::Refusal>,)>,
    least_confinement_ratio: TypedFunc<(wit::ChoiceId,), (Result<f64, wit::Refusal>,)>,
    bar_well_bonded: TypedFunc<(wit::RcBarPlace,), (Result<bool, wit::Refusal>,)>,
    bar_anchorage: TypedFunc<(wit::RcAnchoredBar,), (Result<wit::RcAnchorage, wit::Refusal>,)>,
    starting_bars: TypedFunc<(), (Result<wit::RcStartingBars, wit::Refusal>,)>,
    stirrup_layout: TypedFunc<(), (Result<wit::RcStirrupLayout, wit::Refusal>,)>,
}

impl DetailingRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            beam_detailing: exports.function(interface, "beam-detailing")?,
            beam_detailing_missing: exports.function(interface, "beam-detailing-missing")?,
            column_detailing: exports.function(interface, "column-detailing")?,
            column_detailing_missing: exports.function(interface, "column-detailing-missing")?,
            wall_detailing: exports.function(interface, "wall-detailing")?,
            least_beam_bars: exports.function(interface, "least-beam-bars")?,
            least_column_bars: exports.function(interface, "least-column-bars")?,
            beam_stirrup_spacing: exports.function(interface, "beam-stirrup-spacing")?,
            column_stirrup_spacing: exports.function(interface, "column-stirrup-spacing")?,
            shear_torsion_stirrups: exports.function(interface, "shear-torsion-stirrups")?,
            dissipative_beam_length: exports.function(interface, "dissipative-beam-length")?,
            dissipative_column_length: exports.function(interface, "dissipative-column-length")?,
            dissipative_beam_stirrup_spacing: exports.function(interface, "dissipative-beam-stirrup-spacing")?,
            dissipative_column_stirrup_spacing: exports.function(interface, "dissipative-column-stirrup-spacing")?,
            confinement_requirement: exports.function(interface, "confinement-requirement")?,
            least_confinement_ratio: exports.function(interface, "least-confinement-ratio")?,
            bar_well_bonded: exports.function(interface, "bar-well-bonded")?,
            bar_anchorage: exports.function(interface, "bar-anchorage")?,
            starting_bars: exports.function(interface, "starting-bars")?,
            stirrup_layout: exports.function(interface, "stirrup-layout")?,
        })
    }
}

struct DurabilityRulesCalls {
    exposure_environment: TypedFunc<(wit::ChoiceId,), (Result<wit::ChoiceId, wit::Refusal>,)>,
    nominal_life: TypedFunc<(wit::ConstructionType,), (Result<f64, wit::Refusal>,)>,
    nominal_cover: TypedFunc<(wit::ChoiceId, f64, bool, f64), (Result<f64, wit::Refusal>,)>,
}

impl DurabilityRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            exposure_environment: exports.function(interface, "exposure-environment")?,
            nominal_life: exports.function(interface, "nominal-life")?,
            nominal_cover: exports.function(interface, "nominal-cover")?,
        })
    }
}

struct FoundationRulesCalls {
    foundation_bearing_factors: TypedFunc<(f64,), (Result<wit::FoundationBearingFactors, wit::Refusal>,)>,
    foundation_inclination_factors: TypedFunc<(wit::InclinedFootingLoad,), (Result<(f64, f64, f64), wit::Refusal>,)>,
    foundation_resistance_factors: TypedFunc<(), (Result<wit::FoundationResistanceFactors, wit::Refusal>,)>,
    geotechnical_factors: TypedFunc<(), (Result<wit::GeotechnicalFactors, wit::Refusal>,)>,
    pile_installations: TypedFunc<(), (Vec<wit::Choice>,)>,
    pile_resistance_factors: TypedFunc<(wit::ChoiceId,), (Result<wit::PileResistanceFactors, wit::Refusal>,)>,
    pile_lateral_factor: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
    pile_lateral_pressure: TypedFunc<(bool,), (Result<Option<wit::PilePressure>, wit::Refusal>,)>,
    pile_lateral_group: TypedFunc<(), (Result<bool, wit::Refusal>,)>,
    pile_correlation_factors: TypedFunc<(u32,), (Result<wit::PileCorrelationFactors, wit::Refusal>,)>,
}

impl FoundationRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            foundation_bearing_factors: exports.function(interface, "foundation-bearing-factors")?,
            foundation_inclination_factors: exports.function(interface, "foundation-inclination-factors")?,
            foundation_resistance_factors: exports.function(interface, "foundation-resistance-factors")?,
            geotechnical_factors: exports.function(interface, "geotechnical-factors")?,
            pile_installations: exports.function(interface, "pile-installations")?,
            pile_resistance_factors: exports.function(interface, "pile-resistance-factors")?,
            pile_lateral_factor: exports.function(interface, "pile-lateral-factor")?,
            pile_lateral_pressure: exports.function(interface, "pile-lateral-pressure")?,
            pile_lateral_group: exports.function(interface, "pile-lateral-group")?,
            pile_correlation_factors: exports.function(interface, "pile-correlation-factors")?,
        })
    }
}

struct SteelRulesCalls {
    steel_reference: TypedFunc<(), (Result<wit::SteelReference, wit::Refusal>,)>,
    steel_plate_limits: TypedFunc<(wit::SteelPlate,), (Result<(f64, f64, f64), wit::Refusal>,)>,
    steel_angle_limits: TypedFunc<(), (Result<wit::SteelAngleLimits, wit::Refusal>,)>,
    steel_plate_buckling_coefficient: TypedFunc<(wit::SteelPlate,), (Result<f64, wit::Refusal>,)>,
    steel_plate_reduction: TypedFunc<(wit::SteelPlate, f64), (Result<f64, wit::Refusal>,)>,
    steel_effective_edge_share: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
    steel_equivalent_stress: TypedFunc<(f64, f64), (Result<f64, wit::Refusal>,)>,
    steel_moment_left_by_shear: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    steel_moment_left_by_axial: TypedFunc<(f64, bool, Option<f64>), (Result<f64, wit::Refusal>,)>,
    steel_plastic_interaction: TypedFunc<(f64, (f64, f64)), (Result<f64, wit::Refusal>,)>,
    steel_buckling_curves: TypedFunc<(), (Vec<wit::Choice>,)>,
    steel_column_reduction: TypedFunc<(wit::ChoiceId, f64), (Result<f64, wit::Refusal>,)>,
    steel_column_buckling_due: TypedFunc<(f64, f64), (Result<bool, wit::Refusal>,)>,
    steel_slenderness_limit: TypedFunc<(bool,), (Result<f64, wit::Refusal>,)>,
    steel_moment_shape: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    steel_lateral_curve: TypedFunc<(bool, f64), (Result<wit::ChoiceId, wit::Refusal>,)>,
    steel_lateral_reduction: TypedFunc<(wit::ChoiceId, wit::SteelLateralBuckling), (Result<wit::SteelLateralReduction, wit::Refusal>,)>,
    steel_equivalent_moment: TypedFunc<(f64, f64), (Result<f64, wit::Refusal>,)>,
    steel_equivalent_end_moment: TypedFunc<(f64, f64), (Result<f64, wit::Refusal>,)>,
    steel_beam_column: TypedFunc<(wit::SteelBeamColumnRatios,), (Result<wit::SteelBeamColumnInteraction, wit::Refusal>,)>,
    steel_web_slenderness_limit: TypedFunc<(f64, Option<f64>), (Result<f64, wit::Refusal>,)>,
    steel_web_reduction: TypedFunc<(wit::SteelWebBuckling,), (Result<wit::SteelWebReduction, wit::Refusal>,)>,
    steel_flange_shear: TypedFunc<(f64, f64), (Result<wit::SteelFlangeShear, wit::Refusal>,)>,
    steel_web_flange_outstand: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
    steel_shear_areas: TypedFunc<(wit::SteelShearSection,), (Result<(f64, f64), wit::Refusal>,)>,
    steel_web_shear_coefficient: TypedFunc<(wit::SteelWebPanel,), (Result<f64, wit::Refusal>,)>,
    steel_hole_clearance: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    steel_hole_distances: TypedFunc<(f64, f64, wit::JointExposure), (Result<wit::SteelHoleDistances, wit::Refusal>,)>,
    steel_bolt_classes: TypedFunc<(), (Vec<wit::Choice>,)>,
    steel_bolt_shear: TypedFunc<(wit::ChoiceId, wit::SteelBoltShear), (Result<wit::SteelBoltResistance, wit::Refusal>,)>,
    steel_bolt_tension: TypedFunc<(wit::ChoiceId, f64, f64, f64), (Result<wit::SteelBoltResistance, wit::Refusal>,)>,
    steel_bolt_interaction: TypedFunc<(f64, f64), (Result<wit::SteelBoltInteraction, wit::Refusal>,)>,
    steel_bearing: TypedFunc<(wit::SteelBearing,), (Result<wit::SteelBearingResistance, wit::Refusal>,)>,
    steel_punching_diameter: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    steel_plate_punching: TypedFunc<(f64, f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    steel_net_tension: TypedFunc<(f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    steel_net_shear: TypedFunc<(f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    steel_plate_tension: TypedFunc<(f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    steel_plate_shear: TypedFunc<(f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    steel_base_plate_thickness: TypedFunc<(f64, f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    steel_block_tearing: TypedFunc<(wit::SteelBlockTearing,), (Result<wit::SteelBlockTearingResistance, wit::Refusal>,)>,
    steel_weld_factor: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    steel_full_penetration_factor: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
    steel_fillet_weld: TypedFunc<(f64, f64, f64, f64), (Result<f64, wit::Refusal>,)>,
    steel_t_stub: TypedFunc<(wit::SteelTStub,), (Result<wit::SteelTStubResistance, wit::Refusal>,)>,
}

impl SteelRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            steel_reference: exports.function(interface, "steel-reference")?,
            steel_plate_limits: exports.function(interface, "steel-plate-limits")?,
            steel_angle_limits: exports.function(interface, "steel-angle-limits")?,
            steel_plate_buckling_coefficient: exports.function(interface, "steel-plate-buckling-coefficient")?,
            steel_plate_reduction: exports.function(interface, "steel-plate-reduction")?,
            steel_effective_edge_share: exports.function(interface, "steel-effective-edge-share")?,
            steel_equivalent_stress: exports.function(interface, "steel-equivalent-stress")?,
            steel_moment_left_by_shear: exports.function(interface, "steel-moment-left-by-shear")?,
            steel_moment_left_by_axial: exports.function(interface, "steel-moment-left-by-axial")?,
            steel_plastic_interaction: exports.function(interface, "steel-plastic-interaction")?,
            steel_buckling_curves: exports.function(interface, "steel-buckling-curves")?,
            steel_column_reduction: exports.function(interface, "steel-column-reduction")?,
            steel_column_buckling_due: exports.function(interface, "steel-column-buckling-due")?,
            steel_slenderness_limit: exports.function(interface, "steel-slenderness-limit")?,
            steel_moment_shape: exports.function(interface, "steel-moment-shape")?,
            steel_lateral_curve: exports.function(interface, "steel-lateral-curve")?,
            steel_lateral_reduction: exports.function(interface, "steel-lateral-reduction")?,
            steel_equivalent_moment: exports.function(interface, "steel-equivalent-moment")?,
            steel_equivalent_end_moment: exports.function(interface, "steel-equivalent-end-moment")?,
            steel_beam_column: exports.function(interface, "steel-beam-column")?,
            steel_web_slenderness_limit: exports.function(interface, "steel-web-slenderness-limit")?,
            steel_web_reduction: exports.function(interface, "steel-web-reduction")?,
            steel_flange_shear: exports.function(interface, "steel-flange-shear")?,
            steel_web_flange_outstand: exports.function(interface, "steel-web-flange-outstand")?,
            steel_shear_areas: exports.function(interface, "steel-shear-areas")?,
            steel_web_shear_coefficient: exports.function(interface, "steel-web-shear-coefficient")?,
            steel_hole_clearance: exports.function(interface, "steel-hole-clearance")?,
            steel_hole_distances: exports.function(interface, "steel-hole-distances")?,
            steel_bolt_classes: exports.function(interface, "steel-bolt-classes")?,
            steel_bolt_shear: exports.function(interface, "steel-bolt-shear")?,
            steel_bolt_tension: exports.function(interface, "steel-bolt-tension")?,
            steel_bolt_interaction: exports.function(interface, "steel-bolt-interaction")?,
            steel_bearing: exports.function(interface, "steel-bearing")?,
            steel_punching_diameter: exports.function(interface, "steel-punching-diameter")?,
            steel_plate_punching: exports.function(interface, "steel-plate-punching")?,
            steel_net_tension: exports.function(interface, "steel-net-tension")?,
            steel_net_shear: exports.function(interface, "steel-net-shear")?,
            steel_plate_tension: exports.function(interface, "steel-plate-tension")?,
            steel_plate_shear: exports.function(interface, "steel-plate-shear")?,
            steel_base_plate_thickness: exports.function(interface, "steel-base-plate-thickness")?,
            steel_block_tearing: exports.function(interface, "steel-block-tearing")?,
            steel_weld_factor: exports.function(interface, "steel-weld-factor")?,
            steel_full_penetration_factor: exports.function(interface, "steel-full-penetration-factor")?,
            steel_fillet_weld: exports.function(interface, "steel-fillet-weld")?,
            steel_t_stub: exports.function(interface, "steel-t-stub")?,
        })
    }
}

struct SteelDesignRulesCalls {
    steel_stiffeners_inertia: TypedFunc<(wit::SteelFlatStiffeners,), (Result<f64, wit::Refusal>,)>,
    steel_constants: TypedFunc<(), (Result<wit::SteelConstants, wit::Refusal>,)>,
    steel_joint_text: TypedFunc<(), (Result<String, wit::Refusal>,)>,
    steel_critical_moment_factor: TypedFunc<(), (Result<f64, wit::Refusal>,)>,
}

impl SteelDesignRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            steel_stiffeners_inertia: exports.function(interface, "steel-stiffeners-inertia")?,
            steel_constants: exports.function(interface, "steel-constants")?,
            steel_joint_text: exports.function(interface, "steel-joint-text")?,
            steel_critical_moment_factor: exports.function(interface, "steel-critical-moment-factor")?,
        })
    }
}

struct DeformationRulesCalls {
    cantilever_deflection_span: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    foundation_settlement_growth: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
}

impl DeformationRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            cantilever_deflection_span: exports.function(interface, "cantilever-deflection-span")?,
            foundation_settlement_growth: exports.function(interface, "foundation-settlement-growth")?,
        })
    }
}

struct MaterialRulesCalls {
    material_class: TypedFunc<(String,), (Result<Option<wit::MaterialClass>, wit::Refusal>,)>,
    rebar_steel: TypedFunc<(), (Result<wit::RebarSteel, wit::Refusal>,)>,
    steel_factors: TypedFunc<(), (Result<wit::SteelFactors, wit::Refusal>,)>,
    concrete_factors: TypedFunc<(), (Result<wit::ConcreteFactors, wit::Refusal>,)>,
    concrete_design: TypedFunc<(f64,), (Result<wit::ConcreteDesign, wit::Refusal>,)>,
    concrete_tensile_strength: TypedFunc<(f64,), (Result<f64, wit::Refusal>,)>,
    timber_factor: TypedFunc<(wit::TimberProduct,), (Result<f64, wit::Refusal>,)>,
}

impl MaterialRulesCalls {
    fn find(exports: &mut Exports<'_>, interface: &ComponentExportIndex) -> wasmtime::Result<Self> {
        Ok(Self {
            material_class: exports.function(interface, "material-class")?,
            rebar_steel: exports.function(interface, "rebar-steel")?,
            steel_factors: exports.function(interface, "steel-factors")?,
            concrete_factors: exports.function(interface, "concrete-factors")?,
            concrete_design: exports.function(interface, "concrete-design")?,
            concrete_tensile_strength: exports.function(interface, "concrete-tensile-strength")?,
            timber_factor: exports.function(interface, "timber-factor")?,
        })
    }
}

/// What is asked once, when the module is loaded.
pub struct Lists {
    snow_zones: Vec<Choice>,
    wind_zones: Vec<Choice>,
    wind_terrains: Vec<Choice>,
    allows_custom_partial_factors: bool,
    masonry_types: Vec<Choice>,
    topographic_categories: Vec<Choice>,
    soil_categories: Vec<Choice>,
    structural_behaviours: Vec<Choice>,
    timber_service_classes: Vec<Choice>,
    timber_load_durations: Vec<Choice>,
    concrete_environments: Vec<Choice>,
    pile_installations: Vec<Choice>,
    steel_buckling_curves: Vec<Choice>,
    steel_bolt_classes: Vec<Choice>,
}

impl Lists {
    pub fn read(Instance { calls, store }: &mut Instance) -> wasmtime::Result<Self> {
        Ok(Self {
            snow_zones: match &calls.action_rules {
                Some(calls) => read(&calls.snow_zones, store)?.to(),
                None => Silent.snow_zones(),
            },
            wind_zones: match &calls.action_rules {
                Some(calls) => read(&calls.wind_zones, store)?.to(),
                None => Silent.wind_zones(),
            },
            wind_terrains: match &calls.action_rules {
                Some(calls) => read(&calls.wind_terrains, store)?.to(),
                None => Silent.wind_terrains(),
            },
            allows_custom_partial_factors: match &calls.combination_rules {
                Some(calls) => read(&calls.allows_custom_partial_factors, store)?.to(),
                None => Silent.allows_custom_partial_factors(),
            },
            masonry_types: match &calls.existing_building_rules {
                Some(calls) => read(&calls.masonry_types, store)?.to(),
                None => Silent.masonry_types(),
            },
            topographic_categories: match &calls.seismic_rules {
                Some(calls) => read(&calls.topographic_categories, store)?.to(),
                None => Silent.topographic_categories(),
            },
            soil_categories: match &calls.seismic_rules {
                Some(calls) => read(&calls.soil_categories, store)?.to(),
                None => Silent.soil_categories(),
            },
            structural_behaviours: match &calls.seismic_rules {
                Some(calls) => read(&calls.structural_behaviours, store)?.to(),
                None => Silent.structural_behaviours(),
            },
            timber_service_classes: match &calls.timber_rules {
                Some(calls) => read(&calls.timber_service_classes, store)?.to(),
                None => Silent.timber_service_classes(),
            },
            timber_load_durations: match &calls.timber_rules {
                Some(calls) => read(&calls.timber_load_durations, store)?.to(),
                None => Silent.timber_load_durations(),
            },
            concrete_environments: match &calls.concrete_rules {
                Some(calls) => read(&calls.concrete_environments, store)?.to(),
                None => Silent.concrete_environments(),
            },
            pile_installations: match &calls.foundation_rules {
                Some(calls) => read(&calls.pile_installations, store)?.to(),
                None => Silent.pile_installations(),
            },
            steel_buckling_curves: match &calls.steel_rules {
                Some(calls) => read(&calls.steel_buckling_curves, store)?.to(),
                None => Silent.steel_buckling_curves(),
            },
            steel_bolt_classes: match &calls.steel_rules {
                Some(calls) => read(&calls.steel_bolt_classes, store)?.to(),
                None => Silent.steel_bolt_classes(),
            },
        })
    }
}

impl ActionRules for LoadedNorm {
    fn snow_zones(&self) -> Vec<Choice> {
        self.lists.snow_zones.clone()
    }

    fn wind_zones(&self) -> Vec<Choice> {
        self.lists.wind_zones.clone()
    }

    fn wind_terrains(&self) -> Vec<Choice> {
        self.lists.wind_terrains.clone()
    }

    fn snow_ground_load(&self, zone: &ChoiceId, altitude: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.action_rules.as_ref().map(|calls| &calls.snow_ground_load), (zone.to_owned().to(), altitude.to()));
        answer.unwrap_or_else(|| Silent.snow_ground_load(zone, altitude))
    }

    fn snow_shape_coefficient(&self, input: &SnowInput) -> Answer<f64> {
        let answer = self.ask(|calls| calls.action_rules.as_ref().map(|calls| &calls.snow_shape_coefficient), (input.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.snow_shape_coefficient(input))
    }

    fn snow_pressure(&self, input: &SnowInput) -> Answer<f64> {
        let answer = self.ask(|calls| calls.action_rules.as_ref().map(|calls| &calls.snow_pressure), (input.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.snow_pressure(input))
    }

    fn wind_reference_velocity(&self, input: &WindInput) -> Answer<f64> {
        let answer = self.ask(|calls| calls.action_rules.as_ref().map(|calls| &calls.wind_reference_velocity), (input.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.wind_reference_velocity(input))
    }

    fn wind_kinetic_pressure(&self, input: &WindInput) -> Answer<f64> {
        let answer = self.ask(|calls| calls.action_rules.as_ref().map(|calls| &calls.wind_kinetic_pressure), (input.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.wind_kinetic_pressure(input))
    }

    fn wind_exposure_coefficient(&self, input: &WindInput) -> Answer<f64> {
        let answer = self.ask(|calls| calls.action_rules.as_ref().map(|calls| &calls.wind_exposure_coefficient), (input.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.wind_exposure_coefficient(input))
    }

    fn wind_normal_pressure(&self, input: &WindInput, side: WindSide) -> Answer<f64> {
        let answer = self.ask(|calls| calls.action_rules.as_ref().map(|calls| &calls.wind_normal_pressure), (input.to_owned().to(), side.to()));
        answer.unwrap_or_else(|| Silent.wind_normal_pressure(input, side))
    }

    fn wind_tangential_pressure(&self, input: &WindInput) -> Answer<f64> {
        let answer = self.ask(|calls| calls.action_rules.as_ref().map(|calls| &calls.wind_tangential_pressure), (input.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.wind_tangential_pressure(input))
    }

    fn wind_internal_coefficients(&self, input: &WindInput) -> Answer<Vec<f64>> {
        let answer = self.ask(|calls| calls.action_rules.as_ref().map(|calls| &calls.wind_internal_coefficients), (input.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.wind_internal_coefficients(input))
    }

    fn wind_round_internal_coefficients(&self, input: &WindInput, diameter: f64) -> Answer<Vec<f64>> {
        let answer = self.ask(|calls| calls.action_rules.as_ref().map(|calls| &calls.wind_round_internal_coefficients), (input.to_owned().to(), diameter.to()));
        answer.unwrap_or_else(|| Silent.wind_round_internal_coefficients(input, diameter))
    }

    fn wind_roof_internal_coefficients(&self, input: &WindInput, roof: &[WindSide]) -> Answer<Option<Vec<f64>>> {
        let answer = self.ask(|calls| calls.action_rules.as_ref().map(|calls| &calls.wind_roof_internal_coefficients), (input.to_owned().to(), roof.to_vec().to()));
        answer.unwrap_or_else(|| Silent.wind_roof_internal_coefficients(input, roof))
    }

    fn wind_states(&self, input: &WindInput) -> Answer<Vec<WindInput>> {
        let answer = self.ask(|calls| calls.action_rules.as_ref().map(|calls| &calls.wind_states), (input.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.wind_states(input))
    }

    fn wind_roof_states(&self, input: &WindInput, roof: &[WindSide]) -> Answer<Option<Vec<WindInput>>> {
        let answer = self.ask(|calls| calls.action_rules.as_ref().map(|calls| &calls.wind_roof_states), (input.to_owned().to(), roof.to_vec().to()));
        answer.unwrap_or_else(|| Silent.wind_roof_states(input, roof))
    }

    fn wind_round_states(&self, input: &WindInput, diameter: f64) -> Answer<Vec<WindInput>> {
        let answer = self.ask(|calls| calls.action_rules.as_ref().map(|calls| &calls.wind_round_states), (input.to_owned().to(), diameter.to()));
        answer.unwrap_or_else(|| Silent.wind_round_states(input, diameter))
    }
}

impl CombinationRules for LoadedNorm {
    fn combination_action(&self, case: usize, kind: ActionKind, psi: PsiFactors) -> Answer<CombinationAction> {
        let answer = self.ask(|calls| calls.combination_rules.as_ref().map(|calls| &calls.combination_action), (case.to(), kind.to(), psi.to()));
        answer.unwrap_or_else(|| Silent.combination_action(case, kind, psi))
    }

    fn use_category_factors(&self, category: UseCategory) -> Answer<PsiFactors> {
        let answer = self.ask(|calls| calls.combination_rules.as_ref().map(|calls| &calls.use_category_factors), (category.to(),));
        answer.unwrap_or_else(|| Silent.use_category_factors(category))
    }

    fn action_factor(&self, action: &CombinationAction, rule: CombinationRule, leading: bool) -> Answer<f64> {
        let answer = self.ask(|calls| calls.combination_rules.as_ref().map(|calls| &calls.action_factor), (action.to_owned().to(), rule.to(), leading.to()));
        answer.unwrap_or_else(|| Silent.action_factor(action, rule, leading))
    }

    fn allows_custom_partial_factors(&self) -> bool {
        self.lists.allows_custom_partial_factors
    }
}

impl ExistingBuildingRules for LoadedNorm {
    fn existing_knowledge_factor(&self, level: KnowledgeLevel) -> Answer<f64> {
        let answer = self.ask(|calls| calls.existing_building_rules.as_ref().map(|calls| &calls.existing_knowledge_factor), (level.to(),));
        answer.unwrap_or_else(|| Silent.existing_knowledge_factor(level))
    }

    fn masonry_types(&self) -> Vec<Choice> {
        self.lists.masonry_types.clone()
    }

    fn masonry_reference(&self, masonry: &ChoiceId) -> Answer<MasonryReference> {
        let answer = self.ask(|calls| calls.existing_building_rules.as_ref().map(|calls| &calls.masonry_reference), (masonry.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.masonry_reference(masonry))
    }

    fn masonry_improvement(&self, condition: &MasonryCondition) -> Answer<MasonryImprovement> {
        let answer = self.ask(|calls| calls.existing_building_rules.as_ref().map(|calls| &calls.masonry_improvement), (condition.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.masonry_improvement(condition))
    }

    fn concrete_jacket(&self) -> Answer<ConcreteJacketRule> {
        let answer = self.ask(|calls| calls.existing_building_rules.as_ref().map(|calls| &calls.concrete_jacket), ());
        answer.unwrap_or_else(|| Silent.concrete_jacket())
    }

    fn concrete_jacket_thickness(&self, thickness: f64, reach: f64) -> Answer<RcDetailCheck> {
        let answer = self.ask(|calls| calls.existing_building_rules.as_ref().map(|calls| &calls.concrete_jacket_thickness), (thickness.to(), reach.to()));
        answer.unwrap_or_else(|| Silent.concrete_jacket_thickness(thickness, reach))
    }

    fn steel_jacket_confinement(&self, jacket: &SteelJacket, concrete_strength: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.existing_building_rules.as_ref().map(|calls| &calls.steel_jacket_confinement), (jacket.to_owned().to(), concrete_strength.to()));
        answer.unwrap_or_else(|| Silent.steel_jacket_confinement(jacket, concrete_strength))
    }

    fn steel_jacketed_concrete(&self, jacket: &SteelJacket, concrete_strength: f64) -> Answer<JacketedConcrete> {
        let answer = self.ask(|calls| calls.existing_building_rules.as_ref().map(|calls| &calls.steel_jacketed_concrete), (jacket.to_owned().to(), concrete_strength.to()));
        answer.unwrap_or_else(|| Silent.steel_jacketed_concrete(jacket, concrete_strength))
    }

    fn steel_jacket_holds_lap(&self, lap: &SteelJacketLap) -> Answer<bool> {
        let answer = self.ask(|calls| calls.existing_building_rules.as_ref().map(|calls| &calls.steel_jacket_holds_lap), (lap.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.steel_jacket_holds_lap(lap))
    }

    fn steel_jacket_shear(&self, jacket: &SteelJacket, effective_depth: f64, cot_theta: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.existing_building_rules.as_ref().map(|calls| &calls.steel_jacket_shear), (jacket.to_owned().to(), effective_depth.to(), cot_theta.to()));
        answer.unwrap_or_else(|| Silent.steel_jacket_shear(jacket, effective_depth, cot_theta))
    }
}

impl SeismicRules for LoadedNorm {
    fn topographic_categories(&self) -> Vec<Choice> {
        self.lists.topographic_categories.clone()
    }

    fn topographic_factor(&self, category: &ChoiceId) -> Answer<f64> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.topographic_factor), (category.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.topographic_factor(category))
    }

    fn soil_categories(&self) -> Vec<Choice> {
        self.lists.soil_categories.clone()
    }

    fn stratigraphic_factor(&self, hazard: SiteHazard, soil: &ChoiceId) -> Answer<f64> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.stratigraphic_factor), (hazard.to(), soil.to_owned().to()));
        answer.unwrap_or_else(|| Silent.stratigraphic_factor(hazard, soil))
    }

    fn horizontal_spectrum_shape(&self, hazard: SiteHazard, soil: &ChoiceId, topographic: f64) -> Answer<SpectrumShape> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.horizontal_spectrum_shape), (hazard.to(), soil.to_owned().to(), topographic.to()));
        answer.unwrap_or_else(|| Silent.horizontal_spectrum_shape(hazard, soil, topographic))
    }

    fn vertical_spectrum_shape(&self, hazard: SiteHazard, soil: &ChoiceId, topographic: f64) -> Answer<SpectrumShape> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.vertical_spectrum_shape), (hazard.to(), soil.to_owned().to(), topographic.to()));
        answer.unwrap_or_else(|| Silent.vertical_spectrum_shape(hazard, soil, topographic))
    }

    fn spectral_acceleration(&self, shape: &SpectrumShape, hazard: SiteHazard, kind: SpectrumKind, period: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.spectral_acceleration), (shape.to_owned().to(), hazard.to(), kind.to(), period.to()));
        answer.unwrap_or_else(|| Silent.spectral_acceleration(shape, hazard, kind, period))
    }

    fn structural_behaviours(&self) -> Vec<Choice> {
        self.lists.structural_behaviours.clone()
    }

    fn dissipates(&self, structural_behaviour: &ChoiceId) -> Answer<bool> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.dissipates), (structural_behaviour.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.dissipates(structural_behaviour))
    }

    fn limit_state_spectra(&self, limit_state: SeismicLimitState, structural: Option<&ChoiceId>, behaviour: [f64; 2]) -> Answer<LimitStateSpectra> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.limit_state_spectra), (limit_state.to(), structural.cloned().to(), behaviour.to()));
        answer.unwrap_or_else(|| Silent.limit_state_spectra(limit_state, structural, behaviour))
    }

    fn existing_behaviour(&self, structure: SeismicStructure) -> Answer<f64> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.existing_behaviour), (structure.to(),));
        answer.unwrap_or_else(|| Silent.existing_behaviour(structure))
    }

    fn secondary_members(&self) -> Answer<SecondaryMembers> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.secondary_members), ());
        answer.unwrap_or_else(|| Silent.secondary_members())
    }

    fn structure_behaviour(&self, behaviour: &StructureBehaviour) -> Answer<StructureBehaviourReading> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.structure_behaviour), (behaviour.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.structure_behaviour(behaviour))
    }

    fn elevation_regularity_factor(&self, regular: bool, existing_masonry: bool) -> Answer<f64> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.elevation_regularity_factor), (regular.to(), existing_masonry.to()));
        answer.unwrap_or_else(|| Silent.elevation_regularity_factor(regular, existing_masonry))
    }

    fn drift_limit(&self, kind: DriftLimitKind, usage: UsageClass) -> Answer<DriftLimit> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.drift_limit), (kind.to(), usage.to()));
        answer.unwrap_or_else(|| Silent.drift_limit(kind, usage))
    }

    fn strength_due(&self, usage: UsageClass, limit_state: SeismicLimitState) -> Answer<bool> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.strength_due), (usage.to(), limit_state.to()));
        answer.unwrap_or_else(|| Silent.strength_due(usage, limit_state))
    }

    fn overstrength_factor(&self, protected: CapacityProtected, ductility: &ChoiceId) -> Answer<f64> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.overstrength_factor), (protected.to(), ductility.to_owned().to()));
        answer.unwrap_or_else(|| Silent.overstrength_factor(protected, ductility))
    }

    fn vertical_component_limits(&self) -> Answer<VerticalComponentLimits> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.vertical_component_limits), ());
        answer.unwrap_or_else(|| Silent.vertical_component_limits())
    }

    fn directional_share(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.directional_share), ());
        answer.unwrap_or_else(|| Silent.directional_share())
    }

    fn accidental_eccentricity(&self, irregular_infills: bool) -> Answer<f64> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.accidental_eccentricity), (irregular_infills.to(),));
        answer.unwrap_or_else(|| Silent.accidental_eccentricity(irregular_infills))
    }

    fn seismic_mass_factor(&self, action: &CombinationAction) -> Answer<f64> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.seismic_mass_factor), (action.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.seismic_mass_factor(action))
    }

    fn component_acceleration(&self, input: &ComponentInput) -> Answer<f64> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.component_acceleration), (input.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.component_acceleration(input))
    }

    fn modal_mass(&self) -> Answer<ModalMass> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.modal_mass), ());
        answer.unwrap_or_else(|| Silent.modal_mass())
    }

    fn admits_lateral_forces(&self, period: f64, corners: [f64; 2], regular: bool) -> Answer<bool> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.admits_lateral_forces), (period.to(), corners.to(), regular.to()));
        answer.unwrap_or_else(|| Silent.admits_lateral_forces(period, corners, regular))
    }

    fn approximate_period(&self, displacement: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.approximate_period), (displacement.to(),));
        answer.unwrap_or_else(|| Silent.approximate_period(displacement))
    }

    fn second_order(&self, theta: f64) -> Answer<SecondOrder> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.second_order), (theta.to(),));
        answer.unwrap_or_else(|| Silent.second_order(theta))
    }

    fn displacement_ductility(&self, behaviour_factor: f64, period: f64, corner_period: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.displacement_ductility), (behaviour_factor.to(), period.to(), corner_period.to()));
        answer.unwrap_or_else(|| Silent.displacement_ductility(behaviour_factor, period, corner_period))
    }

    fn displacement_ductility_range(&self, limit_state: SeismicLimitState, behaviour: [f64; 2]) -> Answer<[f64; 2]> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.displacement_ductility_range), (limit_state.to(), behaviour.to()));
        answer.unwrap_or_else(|| Silent.displacement_ductility_range(limit_state, behaviour))
    }

    fn pushover_forces(&self, mode: &PushoverMode) -> Answer<PrincipalForces> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.pushover_forces), (mode.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.pushover_forces(mode))
    }

    fn static_seismic_lambda(&self, period: f64, characteristic_period: Option<f64>, levels: usize) -> Answer<f64> {
        let answer = self.ask(|calls| calls.seismic_rules.as_ref().map(|calls| &calls.static_seismic_lambda), (period.to(), characteristic_period.to(), levels.to()));
        answer.unwrap_or_else(|| Silent.static_seismic_lambda(period, characteristic_period, levels))
    }
}

impl CapacityDesignRules for LoadedNorm {
    fn capacity_checks(&self, ductility: Option<&ChoiceId>) -> Answer<CapacityChecks> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.capacity_checks), (ductility.cloned().to(),));
        answer.unwrap_or_else(|| Silent.capacity_checks(ductility))
    }

    fn overstrength_choice(&self, protected: CapacityProtected, ductility: &ChoiceId) -> Answer<Option<OverstrengthChoice>> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.overstrength_choice), (protected.to(), ductility.to_owned().to()));
        answer.unwrap_or_else(|| Silent.overstrength_choice(protected, ductility))
    }

    fn seismic_axial_ratio(&self, wall: bool, ductility: &ChoiceId) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.seismic_axial_ratio), (wall.to(), ductility.to_owned().to()));
        answer.unwrap_or_else(|| Silent.seismic_axial_ratio(wall, ductility))
    }

    fn column_foot_as_top(&self) -> Answer<bool> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.column_foot_as_top), ());
        answer.unwrap_or_else(|| Silent.column_foot_as_top())
    }

    fn required_column_moment(&self, beams: f64, overstrength: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.required_column_moment), (beams.to(), overstrength.to()));
        answer.unwrap_or_else(|| Silent.required_column_moment(beams, overstrength))
    }

    fn lesser_column_with_beams(&self) -> Answer<bool> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.lesser_column_with_beams), ());
        answer.unwrap_or_else(|| Silent.lesser_column_with_beams())
    }

    fn hierarchy_at_last_storey(&self, protected: CapacityProtected, single_storey: bool) -> Answer<Option<Clause>> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.hierarchy_at_last_storey), (protected.to(), single_storey.to()));
        answer.unwrap_or_else(|| Silent.hierarchy_at_last_storey(protected, single_storey))
    }

    fn beam_diagonals(&self, zone: &CyclicBeamShear, ductility: &ChoiceId) -> Answer<BeamDiagonals> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.beam_diagonals), (zone.to_owned().to(), ductility.to_owned().to()));
        answer.unwrap_or_else(|| Silent.beam_diagonals(zone, ductility))
    }

    fn joint_strut(&self, joint: &JointStrut) -> Answer<JointStrutResistance> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.joint_strut), (joint.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.joint_strut(joint))
    }

    fn joint_confinement_stress(&self, shear_stress: f64, tensile_strength: f64, axial_stress: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.joint_confinement_stress), (shear_stress.to(), tensile_strength.to(), axial_stress.to()));
        answer.unwrap_or_else(|| Silent.joint_confinement_stress(shear_stress, tensile_strength, axial_stress))
    }

    fn joint_tie_share(&self, axial_ratio: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.joint_tie_share), (axial_ratio.to(),));
        answer.unwrap_or_else(|| Silent.joint_tie_share(axial_ratio))
    }

    fn diaphragm_amplification(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.diaphragm_amplification), ());
        answer.unwrap_or_else(|| Silent.diaphragm_amplification())
    }

    fn wall_is_slender(&self, height: f64, length: f64) -> Answer<bool> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.wall_is_slender), (height.to(), length.to()));
        answer.unwrap_or_else(|| Silent.wall_is_slender(height, length))
    }

    fn wall_dissipative_height(&self, height: f64, length: f64, storeys: u32, storey_height: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.wall_dissipative_height), (height.to(), length.to(), storeys.to(), storey_height.to()));
        answer.unwrap_or_else(|| Silent.wall_dissipative_height(height, length, storeys, storey_height))
    }

    fn wall_flange_width(&self, width: f64, height_above: f64, web_distance: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.wall_flange_width), (width.to(), height_above.to(), web_distance.to()));
        answer.unwrap_or_else(|| Silent.wall_flange_width(width, height_above, web_distance))
    }

    fn wall_shear_amplification(&self, wall: &WallShearGrowth) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.wall_shear_amplification), (wall.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.wall_shear_amplification(wall))
    }

    fn wall_shear_envelope(&self, wall_height: f64, base: f64, third: f64, height: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.wall_shear_envelope), (wall_height.to(), base.to(), third.to(), height.to()));
        answer.unwrap_or_else(|| Silent.wall_shear_envelope(wall_height, base, third, height))
    }

    fn weak_wall_shear_amplification(&self, behaviour_factor: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.weak_wall_shear_amplification), (behaviour_factor.to(),));
        answer.unwrap_or_else(|| Silent.weak_wall_shear_amplification(behaviour_factor))
    }

    fn weak_wall_axial_share(&self, behaviour_factor: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.weak_wall_axial_share), (behaviour_factor.to(),));
        answer.unwrap_or_else(|| Silent.weak_wall_axial_share(behaviour_factor))
    }

    fn wall_lever_ratio(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.wall_lever_ratio), ());
        answer.unwrap_or_else(|| Silent.wall_lever_ratio())
    }

    fn wall_strut_factor(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.wall_strut_factor), ());
        answer.unwrap_or_else(|| Silent.wall_strut_factor())
    }

    fn wall_web(&self, web: &WallWeb) -> Answer<WallWebResistance> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.wall_web), (web.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.wall_web(web))
    }

    fn wall_sliding(&self, plane: &WallSliding) -> Answer<WallSlidingResistance> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.wall_sliding), (plane.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.wall_sliding(plane))
    }

    fn curvature_ductility(&self, behaviour_factor: f64, period: f64, corner_period: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.curvature_ductility), (behaviour_factor.to(), period.to(), corner_period.to()));
        answer.unwrap_or_else(|| Silent.curvature_ductility(behaviour_factor, period, corner_period))
    }

    fn dissipative_steel_axial_ratio(&self, member: DissipativeSteelMember) -> Answer<Option<f64>> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.dissipative_steel_axial_ratio), (member.to(),));
        answer.unwrap_or_else(|| Silent.dissipative_steel_axial_ratio(member))
    }

    fn dissipative_brace_slenderness(&self, bracing: SteelBracing, storeys: u32) -> Answer<BraceSlenderness> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.dissipative_brace_slenderness), (bracing.to(), storeys.to()));
        answer.unwrap_or_else(|| Silent.dissipative_brace_slenderness(bracing, storeys))
    }

    fn dissipative_brace_tubes(&self) -> Answer<BraceTubes> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.dissipative_brace_tubes), ());
        answer.unwrap_or_else(|| Silent.dissipative_brace_tubes())
    }

    fn dissipative_steel_class(&self, ductility: &ChoiceId, behaviour_factor: f64) -> Answer<u8> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.dissipative_steel_class), (ductility.to_owned().to(), behaviour_factor.to()));
        answer.unwrap_or_else(|| Silent.dissipative_steel_class(ductility, behaviour_factor))
    }

    fn steel_link_limits(&self, length: f64, capacity_ratio: f64, end_moment_ratio: f64) -> Answer<SteelLinkLimits> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.steel_link_limits), (length.to(), capacity_ratio.to(), end_moment_ratio.to()));
        answer.unwrap_or_else(|| Silent.steel_link_limits(length, capacity_ratio, end_moment_ratio))
    }

    fn steel_link_rotation_demand(&self, analysed: f64, ductility: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.steel_link_rotation_demand), (analysed.to(), ductility.to()));
        answer.unwrap_or_else(|| Silent.steel_link_rotation_demand(analysed, ductility))
    }

    fn dissipative_steel_overstrength(&self, yield_strength: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.dissipative_steel_overstrength), (yield_strength.to(),));
        answer.unwrap_or_else(|| Silent.dissipative_steel_overstrength(yield_strength))
    }

    fn bracing_in_tension_alone(&self, bracing: SteelBracing) -> Answer<bool> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.bracing_in_tension_alone), (bracing.to(),));
        answer.unwrap_or_else(|| Silent.bracing_in_tension_alone(bracing))
    }

    fn k_bracing_refused(&self) -> Answer<Option<Clause>> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.k_bracing_refused), ());
        answer.unwrap_or_else(|| Silent.k_bracing_refused())
    }

    fn brace_area_difference(&self) -> Answer<Option<f64>> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.brace_area_difference), ());
        answer.unwrap_or_else(|| Silent.brace_area_difference())
    }

    fn dissipative_brace_spread(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.dissipative_brace_spread), ());
        answer.unwrap_or_else(|| Silent.dissipative_brace_spread())
    }

    fn buckled_brace_share(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.buckled_brace_share), ());
        answer.unwrap_or_else(|| Silent.buckled_brace_share())
    }

    fn bolted_brace_net_area(&self, yield_strength: f64, ultimate_strength: f64, partial_factors: [f64; 2]) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.bolted_brace_net_area), (yield_strength.to(), ultimate_strength.to(), partial_factors.to()));
        answer.unwrap_or_else(|| Silent.bolted_brace_net_area(yield_strength, ultimate_strength, partial_factors))
    }

    fn steel_hinge_modulus(&self, beam: bool, class: Option<u8>) -> Answer<Option<SteelHingeModulus>> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.steel_hinge_modulus), (beam.to(), class.to()));
        answer.unwrap_or_else(|| Silent.steel_hinge_modulus(beam, class))
    }

    fn steel_beam_overstrength(&self, capacity: f64, still: f64, shaken: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.steel_beam_overstrength), (capacity.to(), still.to(), shaken.to()));
        answer.unwrap_or_else(|| Silent.steel_beam_overstrength(capacity, still, shaken))
    }

    fn dissipative_steel_shear_ratio(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.dissipative_steel_shear_ratio), ());
        answer.unwrap_or_else(|| Silent.dissipative_steel_shear_ratio())
    }

    fn steel_link_resistance(&self, section: &SteelLinkSection) -> Answer<SteelLinkResistance> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.steel_link_resistance), (section.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.steel_link_resistance(section))
    }

    fn steel_link_left_by_axial(&self, axial_ratio: f64) -> Answer<[f64; 2]> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.steel_link_left_by_axial), (axial_ratio.to(),));
        answer.unwrap_or_else(|| Silent.steel_link_left_by_axial(axial_ratio))
    }

    fn steel_link_greatest_length(&self, axial_ratio: f64, axial_over_shear: f64, web_share: f64, capacity_ratio: f64) -> Answer<Option<f64>> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.steel_link_greatest_length), (axial_ratio.to(), axial_over_shear.to(), web_share.to(), capacity_ratio.to()));
        answer.unwrap_or_else(|| Silent.steel_link_greatest_length(axial_ratio, axial_over_shear, web_share, capacity_ratio))
    }

    fn steel_link_hardening(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.steel_link_hardening), ());
        answer.unwrap_or_else(|| Silent.steel_link_hardening())
    }

    fn steel_link_stiffening(&self, section: &SteelLinkSection, short: bool, long: bool, length_ratio: f64) -> Answer<SteelLinkStiffening> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.steel_link_stiffening), (section.to_owned().to(), short.to(), long.to(), length_ratio.to()));
        answer.unwrap_or_else(|| Silent.steel_link_stiffening(section, short, long, length_ratio))
    }

    fn steel_link_middle_stiffening(&self, section: &SteelLinkSection, short: bool, long: bool, length_ratio: f64, rotation: Option<f64>) -> Answer<Option<SteelLinkMiddleStiffening>> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.steel_link_middle_stiffening), (section.to_owned().to(), short.to(), long.to(), length_ratio.to(), rotation.to()));
        answer.unwrap_or_else(|| Silent.steel_link_middle_stiffening(section, short, long, length_ratio, rotation))
    }

    fn steel_link_plates(&self, short: bool, long: bool) -> Answer<SteelLinkPlates> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.steel_link_plates), (short.to(), long.to()));
        answer.unwrap_or_else(|| Silent.steel_link_plates(short, long))
    }

    fn steel_panel_plates(&self, plates: &SteelPanelPlates) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.steel_panel_plates), (plates.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.steel_panel_plates(plates))
    }

    fn steel_pendulum(&self, shape: &PendulumShape) -> Answer<bool> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.steel_pendulum), (shape.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.steel_pendulum(shape))
    }

    fn steel_pendulum_behaviour(&self, ductility: &ChoiceId) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.steel_pendulum_behaviour), (ductility.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.steel_pendulum_behaviour(ductility))
    }

    fn steel_pendulum_limits(&self) -> Answer<PendulumLimits> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.steel_pendulum_limits), ());
        answer.unwrap_or_else(|| Silent.steel_pendulum_limits())
    }

    fn steel_pendulum_growth(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.steel_pendulum_growth), ());
        answer.unwrap_or_else(|| Silent.steel_pendulum_growth())
    }

    fn steel_link_spread(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.capacity_design_rules.as_ref().map(|calls| &calls.steel_link_spread), ());
        answer.unwrap_or_else(|| Silent.steel_link_spread())
    }
}

impl LateralForceRules for LoadedNorm {
    fn lateral_force_shape(&self, height: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.lateral_force_rules.as_ref().map(|calls| &calls.lateral_force_shape), (height.to(),));
        answer.unwrap_or_else(|| Silent.lateral_force_shape(height))
    }
}

impl NonlinearRules for LoadedNorm {
    fn bilinear_rule(&self) -> Answer<BilinearRule> {
        let answer = self.ask(|calls| calls.nonlinear_rules.as_ref().map(|calls| &calls.bilinear_rule), ());
        answer.unwrap_or_else(|| Silent.bilinear_rule())
    }

    fn inelastic_displacement(&self, demand: &EquivalentDemand) -> Answer<f64> {
        let answer = self.ask(|calls| calls.nonlinear_rules.as_ref().map(|calls| &calls.inelastic_displacement), (demand.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.inelastic_displacement(demand))
    }

    fn adaptive_distribution_due(&self, torsional_period: f64, main_periods: [f64; 2]) -> Answer<bool> {
        let answer = self.ask(|calls| calls.nonlinear_rules.as_ref().map(|calls| &calls.adaptive_distribution_due), (torsional_period.to(), main_periods.to()));
        answer.unwrap_or_else(|| Silent.adaptive_distribution_due(torsional_period, main_periods))
    }
}

impl WindRoofRules for LoadedNorm {
    fn wind_roof_rule(&self, input: &WindInput) -> Answer<WindRoofRule> {
        let answer = self.ask(|calls| calls.wind_roof_rules.as_ref().map(|calls| &calls.wind_roof_rule), (input.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.wind_roof_rule(input))
    }
}

impl TimberRules for LoadedNorm {
    fn timber_bracing_parameters(&self) -> Answer<TimberBracingParameters> {
        let answer = self.ask(|calls| calls.timber_rules.as_ref().map(|calls| &calls.timber_bracing_parameters), ());
        answer.unwrap_or_else(|| Silent.timber_bracing_parameters())
    }

    fn timber_braced_free_length(&self, storey: f64) -> Answer<Option<f64>> {
        let answer = self.ask(|calls| calls.timber_rules.as_ref().map(|calls| &calls.timber_braced_free_length), (storey.to(),));
        answer.unwrap_or_else(|| Silent.timber_braced_free_length(storey))
    }

    fn timber_effective_length_ratio(&self, scheme: TimberBeamScheme, pattern: TimberLoadPattern) -> Answer<f64> {
        let answer = self.ask(|calls| calls.timber_rules.as_ref().map(|calls| &calls.timber_effective_length_ratio), (scheme.to(), pattern.to()));
        answer.unwrap_or_else(|| Silent.timber_effective_length_ratio(scheme, pattern))
    }

    fn timber_load_position_correction(&self, scheme: TimberBeamScheme, position: TimberLoadPosition) -> Answer<f64> {
        let answer = self.ask(|calls| calls.timber_rules.as_ref().map(|calls| &calls.timber_load_position_correction), (scheme.to(), position.to()));
        answer.unwrap_or_else(|| Silent.timber_load_position_correction(scheme, position))
    }

    fn timber_service_classes(&self) -> Vec<Choice> {
        self.lists.timber_service_classes.clone()
    }

    fn timber_load_durations(&self) -> Vec<Choice> {
        self.lists.timber_load_durations.clone()
    }

    fn timber_strength_factor(&self, service: &ChoiceId, duration: &ChoiceId) -> Answer<f64> {
        let answer = self.ask(|calls| calls.timber_rules.as_ref().map(|calls| &calls.timber_strength_factor), (service.to_owned().to(), duration.to_owned().to()));
        answer.unwrap_or_else(|| Silent.timber_strength_factor(service, duration))
    }

    fn timber_creep_factor(&self, service: &ChoiceId) -> Answer<f64> {
        let answer = self.ask(|calls| calls.timber_rules.as_ref().map(|calls| &calls.timber_creep_factor), (service.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.timber_creep_factor(service))
    }

    fn timber_size_factor(&self, depth: f64, kind: TimberColumnType) -> Answer<f64> {
        let answer = self.ask(|calls| calls.timber_rules.as_ref().map(|calls| &calls.timber_size_factor), (depth.to(), kind.to()));
        answer.unwrap_or_else(|| Silent.timber_size_factor(depth, kind))
    }

    fn timber_interaction(&self, ratios: TimberStressRatios, shape: TimberSectionShape) -> Answer<TimberInteraction> {
        let answer = self.ask(|calls| calls.timber_rules.as_ref().map(|calls| &calls.timber_interaction), (ratios.to(), shape.to()));
        answer.unwrap_or_else(|| Silent.timber_interaction(ratios, shape))
    }

    fn timber_torsion_factor(&self, shape: TimberSectionShape, width: f64, depth: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.timber_rules.as_ref().map(|calls| &calls.timber_torsion_factor), (shape.to(), width.to(), depth.to()));
        answer.unwrap_or_else(|| Silent.timber_torsion_factor(shape, width, depth))
    }

    fn timber_shear_torsion(&self, shear: f64, torsion: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.timber_rules.as_ref().map(|calls| &calls.timber_shear_torsion), (shear.to(), torsion.to()));
        answer.unwrap_or_else(|| Silent.timber_shear_torsion(shear, torsion))
    }

    fn timber_column_reduction(&self, relative_slenderness: f64, kind: TimberColumnType) -> Answer<TimberReduction> {
        let answer = self.ask(|calls| calls.timber_rules.as_ref().map(|calls| &calls.timber_column_reduction), (relative_slenderness.to(), kind.to()));
        answer.unwrap_or_else(|| Silent.timber_column_reduction(relative_slenderness, kind))
    }

    fn timber_beam_critical_stress(&self, width: f64, depth: f64, elastic_modulus: f64, effective_length: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.timber_rules.as_ref().map(|calls| &calls.timber_beam_critical_stress), (width.to(), depth.to(), elastic_modulus.to(), effective_length.to()));
        answer.unwrap_or_else(|| Silent.timber_beam_critical_stress(width, depth, elastic_modulus, effective_length))
    }

    fn timber_beam_reduction(&self, relative_slenderness: f64) -> Answer<TimberReduction> {
        let answer = self.ask(|calls| calls.timber_rules.as_ref().map(|calls| &calls.timber_beam_reduction), (relative_slenderness.to(),));
        answer.unwrap_or_else(|| Silent.timber_beam_reduction(relative_slenderness))
    }

    fn timber_deflections(&self, permanent: f64, variable: f64, camber: f64, psi2: f64, creep_factor: f64) -> Answer<[f64; 3]> {
        let answer = self.ask(|calls| calls.timber_rules.as_ref().map(|calls| &calls.timber_deflections), (permanent.to(), variable.to(), camber.to(), psi2.to(), creep_factor.to()));
        answer.unwrap_or_else(|| Silent.timber_deflections(permanent, variable, camber, psi2, creep_factor))
    }

    fn timber_deflection_limits(&self) -> Answer<[f64; 3]> {
        let answer = self.ask(|calls| calls.timber_rules.as_ref().map(|calls| &calls.timber_deflection_limits), ());
        answer.unwrap_or_else(|| Silent.timber_deflection_limits())
    }

    fn timber_crack_factor(&self, shear_strength: f64, kind: TimberColumnType) -> Answer<f64> {
        let answer = self.ask(|calls| calls.timber_rules.as_ref().map(|calls| &calls.timber_crack_factor), (shear_strength.to(), kind.to()));
        answer.unwrap_or_else(|| Silent.timber_crack_factor(shear_strength, kind))
    }

    fn timber_buckling_interaction(&self, axial: f64, bending: [f64; 2], shape: TimberSectionShape) -> Answer<f64> {
        let answer = self.ask(|calls| calls.timber_rules.as_ref().map(|calls| &calls.timber_buckling_interaction), (axial.to(), bending.to(), shape.to()));
        answer.unwrap_or_else(|| Silent.timber_buckling_interaction(axial, bending, shape))
    }
}

impl MasonryRules for LoadedNorm {
    fn infill_behaviour_factor(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.infill_behaviour_factor), ());
        answer.unwrap_or_else(|| Silent.infill_behaviour_factor())
    }

    fn masonry_shear_strength(&self, wall: &MasonryShear) -> Answer<f64> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_shear_strength), (wall.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.masonry_shear_strength(wall))
    }

    fn masonry_execution_eccentricity(&self, height: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_execution_eccentricity), (height.to(),));
        answer.unwrap_or_else(|| Silent.masonry_execution_eccentricity(height))
    }

    fn masonry_eccentricities(&self, height: f64, load: f64, moment: f64) -> Answer<MasonryEccentricities> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_eccentricities), (height.to(), load.to(), moment.to()));
        answer.unwrap_or_else(|| Silent.masonry_eccentricities(height, load, moment))
    }

    fn masonry_axial_reduction(&self, slenderness: f64, eccentricity_ratio: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_axial_reduction), (slenderness.to(), eccentricity_ratio.to()));
        answer.unwrap_or_else(|| Silent.masonry_axial_reduction(slenderness, eccentricity_ratio))
    }

    fn masonry_wall_limits(&self) -> Answer<MasonryWallLimits> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_wall_limits), ());
        answer.unwrap_or_else(|| Silent.masonry_wall_limits())
    }

    fn masonry_stress_block(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_stress_block), ());
        answer.unwrap_or_else(|| Silent.masonry_stress_block())
    }

    fn masonry_tension_strength(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_tension_strength), ());
        answer.unwrap_or_else(|| Silent.masonry_tension_strength())
    }

    fn masonry_bearing_enhancement(&self, load: &MasonryBearing) -> Answer<MasonryBearingEnhancement> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_bearing_enhancement), (load.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.masonry_bearing_enhancement(load))
    }

    fn masonry_coupling_beam_shear(&self, shear_strength: f64, height: f64, thickness: f64, moment_capacity: f64, span: f64) -> Answer<[f64; 2]> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_coupling_beam_shear), (shear_strength.to(), height.to(), thickness.to(), moment_capacity.to(), span.to()));
        answer.unwrap_or_else(|| Silent.masonry_coupling_beam_shear(shear_strength, height, thickness, moment_capacity, span))
    }

    fn masonry_tied_compression(&self, capacity: f64, strength: f64, height: f64, thickness: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_tied_compression), (capacity.to(), strength.to(), height.to(), thickness.to()));
        answer.unwrap_or_else(|| Silent.masonry_tied_compression(capacity, strength, height, thickness))
    }

    fn masonry_interlocking_tension(&self, end: &MasonryInterlocking) -> Answer<MasonryTension> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_interlocking_tension), (end.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.masonry_interlocking_tension(end))
    }

    fn masonry_diagonal_shear(&self, panel: &MasonryDiagonal) -> Answer<f64> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_diagonal_shear), (panel.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.masonry_diagonal_shear(panel))
    }

    fn masonry_stepped_shear(&self, panel: &MasonryStepped) -> Answer<f64> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_stepped_shear), (panel.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.masonry_stepped_shear(panel))
    }

    fn masonry_chord_rotation(&self, chord: &MasonryChord) -> Answer<f64> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_chord_rotation), (chord.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.masonry_chord_rotation(chord))
    }

    fn masonry_residual_shear(&self, lintel: MasonryLintel) -> Answer<MasonryResidual> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_residual_shear), (lintel.to(),));
        answer.unwrap_or_else(|| Silent.masonry_residual_shear(lintel))
    }

    fn masonry_mean_shear_strength(&self, characteristic: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_mean_shear_strength), (characteristic.to(),));
        answer.unwrap_or_else(|| Silent.masonry_mean_shear_strength(characteristic))
    }

    fn masonry_reinforced_section(&self) -> Answer<MasonryReinforcedSection> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_reinforced_section), ());
        answer.unwrap_or_else(|| Silent.masonry_reinforced_section())
    }

    fn masonry_reinforcement_detailing(&self, bars: &MasonryWallBars) -> Answer<Vec<RcDetailCheck>> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_reinforcement_detailing), (bars.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.masonry_reinforcement_detailing(bars))
    }

    fn masonry_reinforced_shear(&self, wall: &MasonryReinforcedShear) -> Answer<f64> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_reinforced_shear), (wall.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.masonry_reinforced_shear(wall))
    }

    fn masonry_behaviour(&self, behaviour: &MasonryBehaviour) -> Answer<f64> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_behaviour), (behaviour.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.masonry_behaviour(behaviour))
    }

    fn masonry_beside(&self, beside: &MasonryBeside) -> Answer<f64> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_beside), (beside.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.masonry_beside(beside))
    }

    fn masonry_confined_section(&self) -> Answer<MasonryReinforcedSection> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_confined_section), ());
        answer.unwrap_or_else(|| Silent.masonry_confined_section())
    }

    fn masonry_curve_rule(&self, existing: bool) -> Answer<MasonryCurveRule> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_curve_rule), (existing.to(),));
        answer.unwrap_or_else(|| Silent.masonry_curve_rule(existing))
    }

    fn masonry_curve_limit(&self, curve: &MasonryCurve) -> Answer<MasonryCurveLimit> {
        let answer = self.ask(|calls| calls.masonry_rules.as_ref().map(|calls| &calls.masonry_curve_limit), (curve.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.masonry_curve_limit(curve))
    }
}

impl CompositeRules for LoadedNorm {
    fn composite_environment_factor(&self, kind: CompositeKind, fibre: FibreType, exposure: FibreExposure) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.composite_environment_factor), (kind.to(), fibre.to(), exposure.to()));
        answer.unwrap_or_else(|| Silent.composite_environment_factor(kind, fibre, exposure))
    }

    fn composite_factor_limits(&self) -> Answer<CompositeFactorLimits> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.composite_factor_limits), ());
        answer.unwrap_or_else(|| Silent.composite_factor_limits())
    }

    fn composite_design_value(&self, characteristic: f64, environment_factor: f64, partial_factor: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.composite_design_value), (characteristic.to(), environment_factor.to(), partial_factor.to()));
        answer.unwrap_or_else(|| Silent.composite_design_value(characteristic, environment_factor, partial_factor))
    }

    fn composite_corner_radius(&self, kind: CompositeKind) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.composite_corner_radius), (kind.to(),));
        answer.unwrap_or_else(|| Silent.composite_corner_radius(kind))
    }

    fn composite_resistance_limit(&self, kind: CompositeKind, material: StrengthenedMaterial, seismic: bool) -> Answer<Option<f64>> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.composite_resistance_limit), (kind.to(), material.to(), seismic.to()));
        answer.unwrap_or_else(|| Silent.composite_resistance_limit(kind, material, seismic))
    }

    fn composite_under_earthquake(&self, kind: CompositeKind, material: StrengthenedMaterial) -> Answer<bool> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.composite_under_earthquake), (kind.to(), material.to()));
        answer.unwrap_or_else(|| Silent.composite_under_earthquake(kind, material))
    }

    fn composite_web_closed(&self, wrap: &WebWrap) -> Answer<bool> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.composite_web_closed), (wrap.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.composite_web_closed(wrap))
    }

    fn composite_truss(&self, kind: CompositeKind) -> Answer<CompositeTruss> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.composite_truss), (kind.to(),));
        answer.unwrap_or_else(|| Silent.composite_truss(kind))
    }

    fn confined_strength(&self, core: &ConfinedCompression) -> Answer<ConfinedStrength> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.confined_strength), (core.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.confined_strength(core))
    }

    fn polymer_long_term_factor(&self, fibre: FibreType, cyclic: bool) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.polymer_long_term_factor), (fibre.to(), cyclic.to()));
        answer.unwrap_or_else(|| Silent.polymer_long_term_factor(fibre, cyclic))
    }

    fn polymer_bond(&self, sheet: &FrpSheet, support: &FrpSupport, system: FibreSystem, load_factor: f64) -> Answer<FrpBond> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.polymer_bond), (sheet.to_owned().to(), support.to_owned().to(), system.to(), load_factor.to()));
        answer.unwrap_or_else(|| Silent.polymer_bond(sheet, support, system, load_factor))
    }

    fn polymer_end_stress(&self, bond: &FrpBond, anchorage: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.polymer_end_stress), (bond.to_owned().to(), anchorage.to()));
        answer.unwrap_or_else(|| Silent.polymer_end_stress(bond, anchorage))
    }

    fn polymer_design_strain(&self, sheet: &FrpSheet, bond: &FrpBond, yield_strain: f64, initial_strain: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.polymer_design_strain), (sheet.to_owned().to(), bond.to_owned().to(), yield_strain.to(), initial_strain.to()));
        answer.unwrap_or_else(|| Silent.polymer_design_strain(sheet, bond, yield_strain, initial_strain))
    }

    fn polymer_web_stress(&self, strips: &FrpShearStrips, sheet: &FrpSheet, bond: &FrpBond) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.polymer_web_stress), (strips.to_owned().to(), sheet.to_owned().to(), bond.to_owned().to()));
        answer.unwrap_or_else(|| Silent.polymer_web_stress(strips, sheet, bond))
    }

    fn polymer_round_strain(&self, sheet: &FrpSheet) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.polymer_round_strain), (sheet.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.polymer_round_strain(sheet))
    }

    fn polymer_torsion_struts(&self) -> Answer<[f64; 2]> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.polymer_torsion_struts), ());
        answer.unwrap_or_else(|| Silent.polymer_torsion_struts())
    }

    fn polymer_panel_shear(&self) -> Answer<FrpPanelShear> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.polymer_panel_shear), ());
        answer.unwrap_or_else(|| Silent.polymer_panel_shear())
    }

    fn polymer_wall(&self) -> Answer<FrpWallRules> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.polymer_wall), ());
        answer.unwrap_or_else(|| Silent.polymer_wall())
    }

    fn polymer_levelled(&self, sheet: &FrpSheet, thickness: f64, elastic_modulus: f64) -> Answer<FrpSheet> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.polymer_levelled), (sheet.to_owned().to(), thickness.to(), elastic_modulus.to()));
        answer.unwrap_or_else(|| Silent.polymer_levelled(sheet, thickness, elastic_modulus))
    }

    fn polymer_upright_spacing(&self, thickness: f64, width: f64, spacing: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.polymer_upright_spacing), (thickness.to(), width.to(), spacing.to()));
        answer.unwrap_or_else(|| Silent.polymer_upright_spacing(thickness, width, spacing))
    }

    fn polymer_lintel(&self, weight: f64, load: f64, span: f64, arm: f64) -> Answer<[f64; 2]> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.polymer_lintel), (weight.to(), load.to(), span.to(), arm.to()));
        answer.unwrap_or_else(|| Silent.polymer_lintel(weight, load, span, arm))
    }

    fn polymer_joint_friction(&self, angle: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.polymer_joint_friction), (angle.to(),));
        answer.unwrap_or_else(|| Silent.polymer_joint_friction(angle))
    }

    fn polymer_confinement(&self, wrap: &FrpConfinement, sheet: &FrpSheet, material: StrengthenedMaterial) -> Answer<ConfiningPressure> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.polymer_confinement), (wrap.to_owned().to(), sheet.to_owned().to(), material.to()));
        answer.unwrap_or_else(|| Silent.polymer_confinement(wrap, sheet, material))
    }

    fn polymer_confinement_strain(&self, sheet: &FrpSheet) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.polymer_confinement_strain), (sheet.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.polymer_confinement_strain(sheet))
    }

    fn polymer_ductility_strain(&self, sheet: &FrpSheet) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.polymer_ductility_strain), (sheet.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.polymer_ductility_strain(sheet))
    }

    fn confined_ultimate_strain(&self, design_strength: f64, effective_pressure: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.confined_ultimate_strain), (design_strength.to(), effective_pressure.to()));
        answer.unwrap_or_else(|| Silent.confined_ultimate_strain(design_strength, effective_pressure))
    }

    fn mortar_debonding_strain(&self, system: &FrcmSystem, amplification: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.mortar_debonding_strain), (system.to_owned().to(), amplification.to()));
        answer.unwrap_or_else(|| Silent.mortar_debonding_strain(system, amplification))
    }

    fn mortar_wall(&self) -> Answer<FrcmWallRules> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.mortar_wall), ());
        answer.unwrap_or_else(|| Silent.mortar_wall())
    }

    fn mortar_vault(&self) -> Answer<FrcmVaultRules> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.mortar_vault), ());
        answer.unwrap_or_else(|| Silent.mortar_vault())
    }

    fn mortar_vault_spacing(&self, thickness: f64, width: f64, spacing: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.mortar_vault_spacing), (thickness.to(), width.to(), spacing.to()));
        answer.unwrap_or_else(|| Silent.mortar_vault_spacing(thickness, width, spacing))
    }

    fn mortar_beam_overlap(&self, thickness: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.mortar_beam_overlap), (thickness.to(),));
        answer.unwrap_or_else(|| Silent.mortar_beam_overlap(thickness))
    }

    fn mortar_least_concrete(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.mortar_least_concrete), ());
        answer.unwrap_or_else(|| Silent.mortar_least_concrete())
    }

    fn mortar_web_share(&self, jacket: &FrcmShearJacket) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.mortar_web_share), (jacket.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.mortar_web_share(jacket))
    }

    fn mortar_confinement(&self, jacket: &FrcmConfinement) -> Answer<ConfiningPressure> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.mortar_confinement), (jacket.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.mortar_confinement(jacket))
    }

    fn mortar_confinement_strain(&self, jacket: &FrcmConfinement, system: &FrcmSystem, core: FrcmCore) -> Answer<f64> {
        let answer = self.ask(|calls| calls.composite_rules.as_ref().map(|calls| &calls.mortar_confinement_strain), (jacket.to_owned().to(), system.to_owned().to(), core.to()));
        answer.unwrap_or_else(|| Silent.mortar_confinement_strain(jacket, system, core))
    }
}

impl SlabRules for LoadedNorm {
    fn slab_design_moments(&self, moments: [f64; 3]) -> Answer<SlabMoments> {
        let answer = self.ask(|calls| calls.slab_rules.as_ref().map(|calls| &calls.slab_design_moments), (moments.to(),));
        answer.unwrap_or_else(|| Silent.slab_design_moments(moments))
    }

    fn slab_design_membrane(&self, forces: [f64; 3]) -> Answer<[f64; 2]> {
        let answer = self.ask(|calls| calls.slab_rules.as_ref().map(|calls| &calls.slab_design_membrane), (forces.to(),));
        answer.unwrap_or_else(|| Silent.slab_design_membrane(forces))
    }

    fn slab_plain_moment(&self, section: &SlabPlainSection) -> Answer<f64> {
        let answer = self.ask(|calls| calls.slab_rules.as_ref().map(|calls| &calls.slab_plain_moment), (section.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.slab_plain_moment(section))
    }

    fn slab_equivalent_diameter(&self, area: f64, perimeter: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.slab_rules.as_ref().map(|calls| &calls.slab_equivalent_diameter), (area.to(), perimeter.to()));
        answer.unwrap_or_else(|| Silent.slab_equivalent_diameter(area, perimeter))
    }

    fn slab_punched_depth(&self, mesh: &SlabPunchedMesh) -> Answer<SlabPunchedDepth> {
        let answer = self.ask(|calls| calls.slab_rules.as_ref().map(|calls| &calls.slab_punched_depth), (mesh.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.slab_punched_depth(mesh))
    }

    fn slab_punched_width(&self, side: f64, effective_depth: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.slab_rules.as_ref().map(|calls| &calls.slab_punched_width), (side.to(), effective_depth.to()));
        answer.unwrap_or_else(|| Silent.slab_punched_width(side, effective_depth))
    }
}

impl ConcreteRules for LoadedNorm {
    fn concrete_stress_limits(&self, combination: RcServiceCombination) -> Answer<RcServiceStressLimits> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_stress_limits), (combination.to(),));
        answer.unwrap_or_else(|| Silent.concrete_stress_limits(combination))
    }

    fn concrete_environments(&self) -> Vec<Choice> {
        self.lists.concrete_environments.clone()
    }

    fn concrete_effective_tension_depth(&self, height: f64, effective_depth: f64, neutral_axis: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_effective_tension_depth), (height.to(), effective_depth.to(), neutral_axis.to()));
        answer.unwrap_or_else(|| Silent.concrete_effective_tension_depth(height, effective_depth, neutral_axis))
    }

    fn concrete_crack_width(&self, tie: &RcCrackedTie) -> Answer<RcCrackWidth> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_crack_width), (tie.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.concrete_crack_width(tie))
    }

    fn concrete_crack_verdict(&self, demand: &RcCrackDemand) -> Answer<RcCrackVerdict> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_crack_verdict), (demand.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.concrete_crack_verdict(demand))
    }

    fn concrete_cracked_share(&self, coefficient: f64, cracking_moment: f64, moment: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_cracked_share), (coefficient.to(), cracking_moment.to(), moment.to()));
        answer.unwrap_or_else(|| Silent.concrete_cracked_share(coefficient, cracking_moment, moment))
    }

    fn concrete_effective_curvature(&self, uncracked: f64, cracked: f64, share: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_effective_curvature), (uncracked.to(), cracked.to(), share.to()));
        answer.unwrap_or_else(|| Silent.concrete_effective_curvature(uncracked, cracked, share))
    }

    fn concrete_deflection_limit(&self, span: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_deflection_limit), (span.to(),));
        answer.unwrap_or_else(|| Silent.concrete_deflection_limit(span))
    }

    fn concrete_truss(&self) -> Answer<RcTruss> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_truss), ());
        answer.unwrap_or_else(|| Silent.concrete_truss())
    }

    fn concrete_strut_factor(&self, compression_ratio: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_strut_factor), (compression_ratio.to(),));
        answer.unwrap_or_else(|| Silent.concrete_strut_factor(compression_ratio))
    }

    fn concrete_shear_without_bars(&self, section: &RcShearWithoutBars) -> Answer<RcShearWithoutBarsResistance> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_shear_without_bars), (section.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.concrete_shear_without_bars(section))
    }

    fn concrete_torsion_wall_thickness(&self, area: f64, perimeter: f64, cover_to_bar_center: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_torsion_wall_thickness), (area.to(), perimeter.to(), cover_to_bar_center.to()));
        answer.unwrap_or_else(|| Silent.concrete_torsion_wall_thickness(area, perimeter, cover_to_bar_center))
    }

    fn concrete_strut_interaction(&self, shear: f64, torsion: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_strut_interaction), (shear.to(), torsion.to()));
        answer.unwrap_or_else(|| Silent.concrete_strut_interaction(shear, torsion))
    }

    fn concrete_cyclic_shear(&self, member: &RcCyclicShear) -> Answer<RcCyclicShearResistance> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_cyclic_shear), (member.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.concrete_cyclic_shear(member))
    }

    fn concrete_punching_face(&self, slab: &RcPunchingSection) -> Answer<RcPunchingFaceResistance> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_punching_face), (slab.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.concrete_punching_face(slab))
    }

    fn concrete_punching_interior(&self, slab: &RcPunchingSection) -> Answer<RcPunchingResistance> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_punching_interior), (slab.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.concrete_punching_interior(slab))
    }

    fn concrete_punching_bars(&self, effective_depth: f64, steel_design_strength: f64) -> Answer<RcPunchingBars> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_punching_bars), (effective_depth.to(), steel_design_strength.to()));
        answer.unwrap_or_else(|| Silent.concrete_punching_bars(effective_depth, steel_design_strength))
    }

    fn concrete_least_eccentricity(&self, effective_length: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_least_eccentricity), (effective_length.to(),));
        answer.unwrap_or_else(|| Silent.concrete_least_eccentricity(effective_length))
    }

    fn concrete_second_order(&self, column: &RcSlenderColumn) -> Answer<RcSecondOrder> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_second_order), (column.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.concrete_second_order(column))
    }

    fn concrete_existing_joint_strengths(&self, joint: &RcExistingJoint) -> Answer<[f64; 2]> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_existing_joint_strengths), (joint.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.concrete_existing_joint_strengths(joint))
    }

    fn concrete_redistribution_limits(&self) -> Answer<RcRedistributionLimits> {
        let answer = self.ask(|calls| calls.concrete_rules.as_ref().map(|calls| &calls.concrete_redistribution_limits), ());
        answer.unwrap_or_else(|| Silent.concrete_redistribution_limits())
    }
}

impl ConcreteMemberRules for LoadedNorm {
    fn concrete_modular_ratio(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.concrete_member_rules.as_ref().map(|calls| &calls.concrete_modular_ratio), ());
        answer.unwrap_or_else(|| Silent.concrete_modular_ratio())
    }

    fn crack_modular_ratio(&self, steel_modulus: f64, concrete_modulus: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.concrete_member_rules.as_ref().map(|calls| &calls.crack_modular_ratio), (steel_modulus.to(), concrete_modulus.to()));
        answer.unwrap_or_else(|| Silent.crack_modular_ratio(steel_modulus, concrete_modulus))
    }

    fn chord_rotation_by_curvature(&self, section: &ChordSection, yielding: f64, ultimate_curvature: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.concrete_member_rules.as_ref().map(|calls| &calls.chord_rotation_by_curvature), (section.to_owned().to(), yielding.to(), ultimate_curvature.to()));
        answer.unwrap_or_else(|| Silent.chord_rotation_by_curvature(section, yielding, ultimate_curvature))
    }

    fn chord_rotations(&self, section: &ChordSection) -> Answer<ChordRotations> {
        let answer = self.ask(|calls| calls.concrete_member_rules.as_ref().map(|calls| &calls.chord_rotations), (section.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.chord_rotations(section))
    }

    fn chord_rotation_limit(&self, rotations: ChordRotations, limit_state: SeismicLimitState) -> Answer<f64> {
        let answer = self.ask(|calls| calls.concrete_member_rules.as_ref().map(|calls| &calls.chord_rotation_limit), (rotations.to(), limit_state.to()));
        answer.unwrap_or_else(|| Silent.chord_rotation_limit(rotations, limit_state))
    }

    fn confined_share(&self, core: [f64; 2], tied_distances: &[f64], spacing: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.concrete_member_rules.as_ref().map(|calls| &calls.confined_share), (core.to(), tied_distances.to_vec().to(), spacing.to()));
        answer.unwrap_or_else(|| Silent.confined_share(core, tied_distances, spacing))
    }

    fn round_confined_share(&self, diameter: f64, spacing: f64, spiral: bool) -> Answer<f64> {
        let answer = self.ask(|calls| calls.concrete_member_rules.as_ref().map(|calls| &calls.round_confined_share), (diameter.to(), spacing.to(), spiral.to()));
        answer.unwrap_or_else(|| Silent.round_confined_share(diameter, spacing, spiral))
    }

    fn wall_edge_length(&self, length: f64, thickness: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.concrete_member_rules.as_ref().map(|calls| &calls.wall_edge_length), (length.to(), thickness.to()));
        answer.unwrap_or_else(|| Silent.wall_edge_length(length, thickness))
    }

    fn wall_web_rows(&self, thickness: f64) -> Answer<WallWebRows> {
        let answer = self.ask(|calls| calls.concrete_member_rules.as_ref().map(|calls| &calls.wall_web_rows), (thickness.to(),));
        answer.unwrap_or_else(|| Silent.wall_web_rows(thickness))
    }

    fn wall_bending_shift(&self, height: f64, length: f64, storeys: u32, storey_height: f64) -> Answer<Option<f64>> {
        let answer = self.ask(|calls| calls.concrete_member_rules.as_ref().map(|calls| &calls.wall_bending_shift), (height.to(), length.to(), storeys.to(), storey_height.to()));
        answer.unwrap_or_else(|| Silent.wall_bending_shift(height, length, storeys, storey_height))
    }
}

impl DetailingRules for LoadedNorm {
    fn beam_detailing(&self, beam: &RcBeamDetailingInput) -> Answer<Vec<RcDetailCheck>> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.beam_detailing), (beam.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.beam_detailing(beam))
    }

    fn beam_detailing_missing(&self, beam: &RcBeamDetailingInput) -> Answer<Vec<RcDetailRule>> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.beam_detailing_missing), (beam.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.beam_detailing_missing(beam))
    }

    fn column_detailing(&self, column: &RcColumnDetailingInput) -> Answer<Vec<RcDetailCheck>> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.column_detailing), (column.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.column_detailing(column))
    }

    fn column_detailing_missing(&self, column: &RcColumnDetailingInput) -> Answer<Vec<RcDetailRule>> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.column_detailing_missing), (column.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.column_detailing_missing(column))
    }

    fn wall_detailing(&self, wall: &RcWallDetailingInput) -> Answer<Vec<RcDetailCheck>> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.wall_detailing), (wall.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.wall_detailing(wall))
    }

    fn least_beam_bars(&self, concrete_tensile_strength: f64, steel_yield_strength: f64, tension_width: f64, effective_depth: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.least_beam_bars), (concrete_tensile_strength.to(), steel_yield_strength.to(), tension_width.to(), effective_depth.to()));
        answer.unwrap_or_else(|| Silent.least_beam_bars(concrete_tensile_strength, steel_yield_strength, tension_width, effective_depth))
    }

    fn least_column_bars(&self, axial_compression: f64, steel_design_strength: f64, concrete_area: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.least_column_bars), (axial_compression.to(), steel_design_strength.to(), concrete_area.to()));
        answer.unwrap_or_else(|| Silent.least_column_bars(axial_compression, steel_design_strength, concrete_area))
    }

    fn beam_stirrup_spacing(&self, width: f64, effective_depth: f64, area: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.beam_stirrup_spacing), (width.to(), effective_depth.to(), area.to()));
        answer.unwrap_or_else(|| Silent.beam_stirrup_spacing(width, effective_depth, area))
    }

    fn column_stirrup_spacing(&self, least_bar: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.column_stirrup_spacing), (least_bar.to(),));
        answer.unwrap_or_else(|| Silent.column_stirrup_spacing(least_bar))
    }

    fn shear_torsion_stirrups(&self, shear: f64, torsion: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.shear_torsion_stirrups), (shear.to(), torsion.to()));
        answer.unwrap_or_else(|| Silent.shear_torsion_stirrups(shear, torsion))
    }

    fn dissipative_beam_length(&self, height: f64, ductility: &ChoiceId) -> Answer<f64> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.dissipative_beam_length), (height.to(), ductility.to_owned().to()));
        answer.unwrap_or_else(|| Silent.dissipative_beam_length(height, ductility))
    }

    fn dissipative_column_length(&self, depth: f64, clear_height: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.dissipative_column_length), (depth.to(), clear_height.to()));
        answer.unwrap_or_else(|| Silent.dissipative_column_length(depth, clear_height))
    }

    fn dissipative_beam_stirrup_spacing(&self, effective_depth: f64, least_bar: f64, stirrup_diameter: f64, ductility: &ChoiceId) -> Answer<f64> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.dissipative_beam_stirrup_spacing), (effective_depth.to(), least_bar.to(), stirrup_diameter.to(), ductility.to_owned().to()));
        answer.unwrap_or_else(|| Silent.dissipative_beam_stirrup_spacing(effective_depth, least_bar, stirrup_diameter, ductility))
    }

    fn dissipative_column_stirrup_spacing(&self, least_side: f64, least_bar: f64, ductility: &ChoiceId) -> Answer<f64> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.dissipative_column_stirrup_spacing), (least_side.to(), least_bar.to(), ductility.to_owned().to()));
        answer.unwrap_or_else(|| Silent.dissipative_column_stirrup_spacing(least_side, least_bar, ductility))
    }

    fn confinement_requirement(&self, wall: bool, curvature_demand: f64, normalized_axial: f64, yield_strain: f64, width_ratio: f64) -> Answer<Ruled<f64>> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.confinement_requirement), (wall.to(), curvature_demand.to(), normalized_axial.to(), yield_strain.to(), width_ratio.to()));
        answer.unwrap_or_else(|| Silent.confinement_requirement(wall, curvature_demand, normalized_axial, yield_strain, width_ratio))
    }

    fn least_confinement_ratio(&self, ductility: &ChoiceId) -> Answer<f64> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.least_confinement_ratio), (ductility.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.least_confinement_ratio(ductility))
    }

    fn bar_well_bonded(&self, place: &RcBarPlace) -> Answer<bool> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.bar_well_bonded), (place.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.bar_well_bonded(place))
    }

    fn bar_anchorage(&self, bar: &RcAnchoredBar) -> Answer<RcAnchorage> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.bar_anchorage), (bar.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.bar_anchorage(bar))
    }

    fn starting_bars(&self) -> Answer<RcStartingBars> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.starting_bars), ());
        answer.unwrap_or_else(|| Silent.starting_bars())
    }

    fn stirrup_layout(&self) -> Answer<RcStirrupLayout> {
        let answer = self.ask(|calls| calls.detailing_rules.as_ref().map(|calls| &calls.stirrup_layout), ());
        answer.unwrap_or_else(|| Silent.stirrup_layout())
    }
}

impl DurabilityRules for LoadedNorm {
    fn exposure_environment(&self, class: &ChoiceId) -> Answer<ChoiceId> {
        let answer = self.ask(|calls| calls.durability_rules.as_ref().map(|calls| &calls.exposure_environment), (class.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.exposure_environment(class))
    }

    fn nominal_life(&self, construction: ConstructionType) -> Answer<f64> {
        let answer = self.ask(|calls| calls.durability_rules.as_ref().map(|calls| &calls.nominal_life), (construction.to(),));
        answer.unwrap_or_else(|| Silent.nominal_life(construction))
    }

    fn nominal_cover(&self, environment: &ChoiceId, concrete_strength: f64, plate: bool, nominal_life: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.durability_rules.as_ref().map(|calls| &calls.nominal_cover), (environment.to_owned().to(), concrete_strength.to(), plate.to(), nominal_life.to()));
        answer.unwrap_or_else(|| Silent.nominal_cover(environment, concrete_strength, plate, nominal_life))
    }
}

impl FoundationRules for LoadedNorm {
    fn foundation_bearing_factors(&self, friction_angle: f64) -> Answer<FoundationBearingFactors> {
        let answer = self.ask(|calls| calls.foundation_rules.as_ref().map(|calls| &calls.foundation_bearing_factors), (friction_angle.to(),));
        answer.unwrap_or_else(|| Silent.foundation_bearing_factors(friction_angle))
    }

    fn foundation_inclination_factors(&self, load: &InclinedFootingLoad) -> Answer<[f64; 3]> {
        let answer = self.ask(|calls| calls.foundation_rules.as_ref().map(|calls| &calls.foundation_inclination_factors), (load.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.foundation_inclination_factors(load))
    }

    fn foundation_resistance_factors(&self) -> Answer<FoundationResistanceFactors> {
        let answer = self.ask(|calls| calls.foundation_rules.as_ref().map(|calls| &calls.foundation_resistance_factors), ());
        answer.unwrap_or_else(|| Silent.foundation_resistance_factors())
    }

    fn geotechnical_factors(&self) -> Answer<GeotechnicalFactors> {
        let answer = self.ask(|calls| calls.foundation_rules.as_ref().map(|calls| &calls.geotechnical_factors), ());
        answer.unwrap_or_else(|| Silent.geotechnical_factors())
    }

    fn pile_installations(&self) -> Vec<Choice> {
        self.lists.pile_installations.clone()
    }

    fn pile_resistance_factors(&self, installation: &ChoiceId) -> Answer<PileResistanceFactors> {
        let answer = self.ask(|calls| calls.foundation_rules.as_ref().map(|calls| &calls.pile_resistance_factors), (installation.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.pile_resistance_factors(installation))
    }

    fn pile_lateral_factor(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.foundation_rules.as_ref().map(|calls| &calls.pile_lateral_factor), ());
        answer.unwrap_or_else(|| Silent.pile_lateral_factor())
    }

    fn pile_lateral_pressure(&self, drained: bool) -> Answer<Option<PilePressure>> {
        let answer = self.ask(|calls| calls.foundation_rules.as_ref().map(|calls| &calls.pile_lateral_pressure), (drained.to(),));
        answer.unwrap_or_else(|| Silent.pile_lateral_pressure(drained))
    }

    fn pile_lateral_group(&self) -> Answer<bool> {
        let answer = self.ask(|calls| calls.foundation_rules.as_ref().map(|calls| &calls.pile_lateral_group), ());
        answer.unwrap_or_else(|| Silent.pile_lateral_group())
    }

    fn pile_correlation_factors(&self, investigated_verticals: u32) -> Answer<PileCorrelationFactors> {
        let answer = self.ask(|calls| calls.foundation_rules.as_ref().map(|calls| &calls.pile_correlation_factors), (investigated_verticals.to(),));
        answer.unwrap_or_else(|| Silent.pile_correlation_factors(investigated_verticals))
    }
}

impl SteelRules for LoadedNorm {
    fn steel_reference(&self) -> Answer<SteelReference> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_reference), ());
        answer.unwrap_or_else(|| Silent.steel_reference())
    }

    fn steel_plate_limits(&self, plate: SteelPlate) -> Answer<[f64; 3]> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_plate_limits), (plate.to(),));
        answer.unwrap_or_else(|| Silent.steel_plate_limits(plate))
    }

    fn steel_angle_limits(&self) -> Answer<SteelAngleLimits> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_angle_limits), ());
        answer.unwrap_or_else(|| Silent.steel_angle_limits())
    }

    fn steel_plate_buckling_coefficient(&self, plate: SteelPlate) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_plate_buckling_coefficient), (plate.to(),));
        answer.unwrap_or_else(|| Silent.steel_plate_buckling_coefficient(plate))
    }

    fn steel_plate_reduction(&self, plate: SteelPlate, slenderness: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_plate_reduction), (plate.to(), slenderness.to()));
        answer.unwrap_or_else(|| Silent.steel_plate_reduction(plate, slenderness))
    }

    fn steel_effective_edge_share(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_effective_edge_share), ());
        answer.unwrap_or_else(|| Silent.steel_effective_edge_share())
    }

    fn steel_equivalent_stress(&self, normal: f64, shear: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_equivalent_stress), (normal.to(), shear.to()));
        answer.unwrap_or_else(|| Silent.steel_equivalent_stress(normal, shear))
    }

    fn steel_moment_left_by_shear(&self, shear: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_moment_left_by_shear), (shear.to(),));
        answer.unwrap_or_else(|| Silent.steel_moment_left_by_shear(shear))
    }

    fn steel_moment_left_by_axial(&self, axial: f64, weak_axis: bool, web_share: Option<f64>) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_moment_left_by_axial), (axial.to(), weak_axis.to(), web_share.to()));
        answer.unwrap_or_else(|| Silent.steel_moment_left_by_axial(axial, weak_axis, web_share))
    }

    fn steel_plastic_interaction(&self, axial: f64, bending: [f64; 2]) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_plastic_interaction), (axial.to(), bending.to()));
        answer.unwrap_or_else(|| Silent.steel_plastic_interaction(axial, bending))
    }

    fn steel_buckling_curves(&self) -> Vec<Choice> {
        self.lists.steel_buckling_curves.clone()
    }

    fn steel_column_reduction(&self, curve: &ChoiceId, slenderness: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_column_reduction), (curve.to_owned().to(), slenderness.to()));
        answer.unwrap_or_else(|| Silent.steel_column_reduction(curve, slenderness))
    }

    fn steel_column_buckling_due(&self, slenderness: f64, critical_ratio: f64) -> Answer<bool> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_column_buckling_due), (slenderness.to(), critical_ratio.to()));
        answer.unwrap_or_else(|| Silent.steel_column_buckling_due(slenderness, critical_ratio))
    }

    fn steel_slenderness_limit(&self, secondary: bool) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_slenderness_limit), (secondary.to(),));
        answer.unwrap_or_else(|| Silent.steel_slenderness_limit(secondary))
    }

    fn steel_moment_shape(&self, end_ratio: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_moment_shape), (end_ratio.to(),));
        answer.unwrap_or_else(|| Silent.steel_moment_shape(end_ratio))
    }

    fn steel_lateral_curve(&self, i_or_h_profile: bool, height_over_width: f64) -> Answer<ChoiceId> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_lateral_curve), (i_or_h_profile.to(), height_over_width.to()));
        answer.unwrap_or_else(|| Silent.steel_lateral_curve(i_or_h_profile, height_over_width))
    }

    fn steel_lateral_reduction(&self, curve: &ChoiceId, member: SteelLateralBuckling) -> Answer<SteelLateralReduction> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_lateral_reduction), (curve.to_owned().to(), member.to()));
        answer.unwrap_or_else(|| Silent.steel_lateral_reduction(curve, member))
    }

    fn steel_equivalent_moment(&self, mean: f64, greatest: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_equivalent_moment), (mean.to(), greatest.to()));
        answer.unwrap_or_else(|| Silent.steel_equivalent_moment(mean, greatest))
    }

    fn steel_equivalent_end_moment(&self, greater: f64, lesser: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_equivalent_end_moment), (greater.to(), lesser.to()));
        answer.unwrap_or_else(|| Silent.steel_equivalent_end_moment(greater, lesser))
    }

    fn steel_beam_column(&self, ratios: SteelBeamColumnRatios) -> Answer<SteelBeamColumnInteraction> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_beam_column), (ratios.to(),));
        answer.unwrap_or_else(|| Silent.steel_beam_column(ratios))
    }

    fn steel_web_slenderness_limit(&self, hardening: f64, stiffened: Option<f64>) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_web_slenderness_limit), (hardening.to(), stiffened.to()));
        answer.unwrap_or_else(|| Silent.steel_web_slenderness_limit(hardening, stiffened))
    }

    fn steel_web_reduction(&self, web: SteelWebBuckling) -> Answer<SteelWebReduction> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_web_reduction), (web.to(),));
        answer.unwrap_or_else(|| Silent.steel_web_reduction(web))
    }

    fn steel_flange_shear(&self, stiffness: f64, moment_ratio: f64) -> Answer<SteelFlangeShear> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_flange_shear), (stiffness.to(), moment_ratio.to()));
        answer.unwrap_or_else(|| Silent.steel_flange_shear(stiffness, moment_ratio))
    }

    fn steel_web_flange_outstand(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_web_flange_outstand), ());
        answer.unwrap_or_else(|| Silent.steel_web_flange_outstand())
    }

    fn steel_shear_areas(&self, section: SteelShearSection) -> Answer<[f64; 2]> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_shear_areas), (section.to(),));
        answer.unwrap_or_else(|| Silent.steel_shear_areas(section))
    }

    fn steel_web_shear_coefficient(&self, panel: SteelWebPanel) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_web_shear_coefficient), (panel.to(),));
        answer.unwrap_or_else(|| Silent.steel_web_shear_coefficient(panel))
    }

    fn steel_hole_clearance(&self, diameter: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_hole_clearance), (diameter.to(),));
        answer.unwrap_or_else(|| Silent.steel_hole_clearance(diameter))
    }

    fn steel_hole_distances(&self, hole: f64, thickness: f64, exposure: JointExposure) -> Answer<SteelHoleDistances> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_hole_distances), (hole.to(), thickness.to(), exposure.to()));
        answer.unwrap_or_else(|| Silent.steel_hole_distances(hole, thickness, exposure))
    }

    fn steel_bolt_classes(&self) -> Vec<Choice> {
        self.lists.steel_bolt_classes.clone()
    }

    fn steel_bolt_shear(&self, class: &ChoiceId, bolt: SteelBoltShear) -> Answer<SteelBoltResistance> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_bolt_shear), (class.to_owned().to(), bolt.to()));
        answer.unwrap_or_else(|| Silent.steel_bolt_shear(class, bolt))
    }

    fn steel_bolt_tension(&self, class: &ChoiceId, ultimate_strength: f64, stressed_area: f64, partial_factor: f64) -> Answer<SteelBoltResistance> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_bolt_tension), (class.to_owned().to(), ultimate_strength.to(), stressed_area.to(), partial_factor.to()));
        answer.unwrap_or_else(|| Silent.steel_bolt_tension(class, ultimate_strength, stressed_area, partial_factor))
    }

    fn steel_bolt_interaction(&self, shear: f64, tension: f64) -> Answer<SteelBoltInteraction> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_bolt_interaction), (shear.to(), tension.to()));
        answer.unwrap_or_else(|| Silent.steel_bolt_interaction(shear, tension))
    }

    fn steel_bearing(&self, plate: SteelBearing) -> Answer<SteelBearingResistance> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_bearing), (plate.to(),));
        answer.unwrap_or_else(|| Silent.steel_bearing(plate))
    }

    fn steel_punching_diameter(&self, across_flats: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_punching_diameter), (across_flats.to(),));
        answer.unwrap_or_else(|| Silent.steel_punching_diameter(across_flats))
    }

    fn steel_plate_punching(&self, diameter: f64, thickness: f64, ultimate_strength: f64, partial_factor: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_plate_punching), (diameter.to(), thickness.to(), ultimate_strength.to(), partial_factor.to()));
        answer.unwrap_or_else(|| Silent.steel_plate_punching(diameter, thickness, ultimate_strength, partial_factor))
    }

    fn steel_net_tension(&self, net_area: f64, ultimate_strength: f64, partial_factor: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_net_tension), (net_area.to(), ultimate_strength.to(), partial_factor.to()));
        answer.unwrap_or_else(|| Silent.steel_net_tension(net_area, ultimate_strength, partial_factor))
    }

    fn steel_net_shear(&self, net_area: f64, ultimate_strength: f64, partial_factor: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_net_shear), (net_area.to(), ultimate_strength.to(), partial_factor.to()));
        answer.unwrap_or_else(|| Silent.steel_net_shear(net_area, ultimate_strength, partial_factor))
    }

    fn steel_plate_tension(&self, area: f64, yield_strength: f64, partial_factor: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_plate_tension), (area.to(), yield_strength.to(), partial_factor.to()));
        answer.unwrap_or_else(|| Silent.steel_plate_tension(area, yield_strength, partial_factor))
    }

    fn steel_plate_shear(&self, area: f64, yield_strength: f64, partial_factor: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_plate_shear), (area.to(), yield_strength.to(), partial_factor.to()));
        answer.unwrap_or_else(|| Silent.steel_plate_shear(area, yield_strength, partial_factor))
    }

    fn steel_base_plate_thickness(&self, cantilever: f64, pressure: f64, yield_strength: f64, partial_factor: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_base_plate_thickness), (cantilever.to(), pressure.to(), yield_strength.to(), partial_factor.to()));
        answer.unwrap_or_else(|| Silent.steel_base_plate_thickness(cantilever, pressure, yield_strength, partial_factor))
    }

    fn steel_block_tearing(&self, block: SteelBlockTearing) -> Answer<SteelBlockTearingResistance> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_block_tearing), (block.to(),));
        answer.unwrap_or_else(|| Silent.steel_block_tearing(block))
    }

    fn steel_weld_factor(&self, yield_strength: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_weld_factor), (yield_strength.to(),));
        answer.unwrap_or_else(|| Silent.steel_weld_factor(yield_strength))
    }

    fn steel_full_penetration_factor(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_full_penetration_factor), ());
        answer.unwrap_or_else(|| Silent.steel_full_penetration_factor())
    }

    fn steel_fillet_weld(&self, throat_area: f64, ultimate_strength: f64, weld_factor: f64, partial_factor: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_fillet_weld), (throat_area.to(), ultimate_strength.to(), weld_factor.to(), partial_factor.to()));
        answer.unwrap_or_else(|| Silent.steel_fillet_weld(throat_area, ultimate_strength, weld_factor, partial_factor))
    }

    fn steel_t_stub(&self, stub: SteelTStub) -> Answer<SteelTStubResistance> {
        let answer = self.ask(|calls| calls.steel_rules.as_ref().map(|calls| &calls.steel_t_stub), (stub.to(),));
        answer.unwrap_or_else(|| Silent.steel_t_stub(stub))
    }
}

impl SteelDesignRules for LoadedNorm {
    fn steel_stiffeners_inertia(&self, stiffeners: SteelFlatStiffeners) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_design_rules.as_ref().map(|calls| &calls.steel_stiffeners_inertia), (stiffeners.to(),));
        answer.unwrap_or_else(|| Silent.steel_stiffeners_inertia(stiffeners))
    }

    fn steel_constants(&self) -> Answer<SteelConstants> {
        let answer = self.ask(|calls| calls.steel_design_rules.as_ref().map(|calls| &calls.steel_constants), ());
        answer.unwrap_or_else(|| Silent.steel_constants())
    }

    fn steel_joint_text(&self) -> Answer<String> {
        let answer = self.ask(|calls| calls.steel_design_rules.as_ref().map(|calls| &calls.steel_joint_text), ());
        answer.unwrap_or_else(|| Silent.steel_joint_text())
    }

    fn steel_critical_moment_factor(&self) -> Answer<f64> {
        let answer = self.ask(|calls| calls.steel_design_rules.as_ref().map(|calls| &calls.steel_critical_moment_factor), ());
        answer.unwrap_or_else(|| Silent.steel_critical_moment_factor())
    }
}

impl DeformationRules for LoadedNorm {
    fn cantilever_deflection_span(&self, length: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.deformation_rules.as_ref().map(|calls| &calls.cantilever_deflection_span), (length.to(),));
        answer.unwrap_or_else(|| Silent.cantilever_deflection_span(length))
    }

    fn foundation_settlement_growth(&self, years: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.deformation_rules.as_ref().map(|calls| &calls.foundation_settlement_growth), (years.to(),));
        answer.unwrap_or_else(|| Silent.foundation_settlement_growth(years))
    }
}

impl MaterialRules for LoadedNorm {
    fn material_class(&self, word: &str) -> Answer<Option<MaterialClass>> {
        let answer = self.ask(|calls| calls.material_rules.as_ref().map(|calls| &calls.material_class), (word.to_owned().to(),));
        answer.unwrap_or_else(|| Silent.material_class(word))
    }

    fn rebar_steel(&self) -> Answer<RebarSteel> {
        let answer = self.ask(|calls| calls.material_rules.as_ref().map(|calls| &calls.rebar_steel), ());
        answer.unwrap_or_else(|| Silent.rebar_steel())
    }

    fn steel_factors(&self) -> Answer<SteelFactors> {
        let answer = self.ask(|calls| calls.material_rules.as_ref().map(|calls| &calls.steel_factors), ());
        answer.unwrap_or_else(|| Silent.steel_factors())
    }

    fn concrete_factors(&self) -> Answer<ConcreteFactors> {
        let answer = self.ask(|calls| calls.material_rules.as_ref().map(|calls| &calls.concrete_factors), ());
        answer.unwrap_or_else(|| Silent.concrete_factors())
    }

    fn concrete_design(&self, strength: f64) -> Answer<ConcreteDesign> {
        let answer = self.ask(|calls| calls.material_rules.as_ref().map(|calls| &calls.concrete_design), (strength.to(),));
        answer.unwrap_or_else(|| Silent.concrete_design(strength))
    }

    fn concrete_tensile_strength(&self, strength: f64) -> Answer<f64> {
        let answer = self.ask(|calls| calls.material_rules.as_ref().map(|calls| &calls.concrete_tensile_strength), (strength.to(),));
        answer.unwrap_or_else(|| Silent.concrete_tensile_strength(strength))
    }

    fn timber_factor(&self, product: TimberProduct) -> Answer<f64> {
        let answer = self.ask(|calls| calls.material_rules.as_ref().map(|calls| &calls.timber_factor), (product.to(),));
        answer.unwrap_or_else(|| Silent.timber_factor(product))
    }
}
