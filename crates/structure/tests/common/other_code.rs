// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A code of practice with invented numbers for the members, where the sample code is silent.
use bimopen_structure_norm_api::*;
use bimopen_structure_norm_ntc2018::Ntc2018;

pub struct OtherMembers;

impl NormPlugin for OtherMembers {
    fn descriptor(&self) -> NormDescriptor {
        NormDescriptor::new("zz.members", "Members", "ZZ", "1")
    }
}

impl ConcreteRules for OtherMembers {
    fn concrete_cracked_share(&self, _: f64, _: f64, _: f64) -> Answer<f64> {
        Ok(0.25)
    }

    /// Between the stiffnesses and not between the curvatures.
    fn concrete_effective_curvature(&self, uncracked: f64, cracked: f64, share: f64) -> Answer<f64> {
        Ok(1.0 / ((1.0 - share) / uncracked + share / cracked))
    }

    fn concrete_truss(&self) -> Answer<RcTruss> {
        Ok(RcTruss { lever_arm: 0.8, cot_theta: [0.5, 3.0], proposed_cot_theta: 2.0, strut_strength_factor: 0.3, bent_bar_share: 0.4, round_lever_arm: 0.6 })
    }

    fn concrete_stress_limits(&self, _: RcServiceCombination) -> Answer<RcServiceStressLimits> {
        Ok(RcServiceStressLimits { concrete: 0.5, steel: None })
    }

    fn concrete_strut_factor(&self, _: f64) -> Answer<f64> {
        Ok(1.0)
    }

    fn concrete_torsion_wall_thickness(&self, _: f64, _: f64, _: f64) -> Answer<f64> {
        Ok(0.05)
    }
}

impl MaterialRules for OtherMembers {
    fn concrete_design(&self, _: f64) -> Answer<ConcreteDesign> {
        Ok(ConcreteDesign { long_term_factor: 0.9, tensile_fractile: 0.6, yield_strain: 0.0018, ultimate_strain: 0.003, rebar_ultimate_strain: Some(0.02) })
    }
}

impl ActionRules for OtherMembers {}
impl CapacityDesignRules for OtherMembers {
    fn steel_hinge_modulus(&self, _: bool, class: Option<u8>) -> Answer<Option<SteelHingeModulus>> {
        Ok(Some(if class == Some(3) { SteelHingeModulus::Elastic } else { SteelHingeModulus::Plastic }))
    }

    fn steel_link_limits(&self, length: f64, capacity_ratio: f64, end_moment_ratio: f64) -> Answer<SteelLinkLimits> {
        Ntc2018.steel_link_limits(length, capacity_ratio, end_moment_ratio)
    }

    fn steel_link_rotation_demand(&self, analysed: f64, ductility: f64) -> Answer<f64> {
        Ok(ductility * analysed + 0.001)
    }

    fn steel_link_resistance(&self, section: &SteelLinkSection) -> Answer<SteelLinkResistance> {
        Ntc2018.steel_link_resistance(section)
    }

    /// All of the first class.
    fn steel_link_plates(&self, _: bool, _: bool) -> Answer<SteelLinkPlates> {
        Ok(SteelLinkPlates { class: Some(1), dissipative_class: false })
    }

    fn required_column_moment(&self, beams: f64, overstrength: f64) -> Answer<f64> {
        Ok(overstrength * beams + 20.0e3)
    }

    fn lesser_column_with_beams(&self) -> Answer<bool> {
        Ok(false)
    }

    fn dissipative_steel_class(&self, _: &ChoiceId, _: f64) -> Answer<u8> {
        Ok(3)
    }

    fn dissipative_steel_axial_ratio(&self, _: DissipativeSteelMember) -> Answer<Option<f64>> {
        Ok(Some(0.5))
    }

    fn dissipative_brace_slenderness(&self, _: SteelBracing, _: u32) -> Answer<BraceSlenderness> {
        Ok(BraceSlenderness { least: None, greatest: Some(3.0) })
    }

    fn dissipative_brace_tubes(&self) -> Answer<BraceTubes> {
        Ok(BraceTubes { round: Some(20.0), rectangular: None })
    }

    fn dissipative_steel_overstrength(&self, _: f64) -> Answer<f64> {
        Ok(1.2)
    }

    fn steel_beam_overstrength(&self, capacity: f64, still: f64, shaken: f64) -> Answer<f64> {
        Ok(capacity / (still + shaken).abs())
    }

    /// Whole, on whichever sides, up to the thickness of the web.
    fn steel_panel_plates(&self, plates: &SteelPanelPlates) -> Answer<f64> {
        Ok(plates.width * (plates.thickness * f64::from(1 + u8::from(plates.both_sides))).min(plates.web))
    }

    fn dissipative_steel_shear_ratio(&self) -> Answer<f64> {
        Ok(0.8)
    }

    fn buckled_brace_share(&self) -> Answer<f64> {
        Ok(0.5)
    }
}
impl CombinationRules for OtherMembers {
    fn combination_action(&self, case: usize, kind: ActionKind, psi: PsiFactors) -> Answer<CombinationAction> {
        Ok(CombinationAction::explicit(case, kind, psi, 1.5, 1.0))
    }
}
/// Sheets on masonry with another factor of the model and nearer strips.
impl CompositeRules for OtherMembers {
    fn composite_design_value(&self, characteristic: f64, environment_factor: f64, partial_factor: f64) -> Answer<f64> {
        Ntc2018.composite_design_value(characteristic, environment_factor, partial_factor)
    }

    fn composite_resistance_limit(&self, _: CompositeKind, _: StrengthenedMaterial, _: bool) -> Answer<Option<f64>> {
        Ok(None)
    }

    fn polymer_bond(&self, sheet: &FrpSheet, support: &FrpSupport, system: FibreSystem, load_factor: f64) -> Answer<FrpBond> {
        Ntc2018.polymer_bond(sheet, support, system, load_factor)
    }

    fn polymer_end_stress(&self, bond: &FrpBond, anchorage: f64) -> Answer<f64> {
        Ntc2018.polymer_end_stress(bond, anchorage)
    }

    fn polymer_design_strain(&self, sheet: &FrpSheet, bond: &FrpBond, yield_strain: f64, initial_strain: f64) -> Answer<f64> {
        Ntc2018.polymer_design_strain(sheet, bond, yield_strain, initial_strain)
    }

    fn composite_corner_radius(&self, _: CompositeKind) -> Answer<f64> {
        Ok(0.03)
    }

    fn polymer_lintel(&self, weight: f64, load: f64, span: f64, arm: f64) -> Answer<[f64; 2]> {
        Ok([weight * span.powi(3) / 12.0, load * span.powi(2) / (10.0 * arm)])
    }

    /// The mortar does not work.
    fn polymer_levelled(&self, sheet: &FrpSheet, _: f64, _: f64) -> Answer<FrpSheet> {
        Ok(*sheet)
    }

    fn polymer_wall(&self) -> Answer<FrpWallRules> {
        Ok(FrpWallRules { model_factor: 1.25, ..Ntc2018.polymer_wall()? })
    }

    /// The conventional limit alone, whatever the place.
    fn mortar_debonding_strain(&self, system: &FrcmSystem, _: f64) -> Answer<f64> {
        Ok(system.conventional_stress / (2.0 * system.elastic_modulus))
    }

    fn mortar_wall(&self) -> Answer<FrcmWallRules> {
        Ok(FrcmWallRules { out_of_plane_factor: 4.0, anchorage: 0.5, ..Ntc2018.mortar_wall()? })
    }

    fn mortar_vault(&self) -> Answer<FrcmVaultRules> {
        Ok(FrcmVaultRules { transition_divisor: 2.5, support_factor: 2.0 })
    }

    fn mortar_vault_spacing(&self, thickness: f64, _: f64, spacing: f64) -> Answer<f64> {
        if spacing > thickness { Err(Refusal::out_of_range("spacing of the strips of a vault", spacing, [0.0, thickness], "Members 2")) } else { Ok(spacing) }
    }

    fn mortar_beam_overlap(&self, thickness: f64) -> Answer<f64> {
        Ok(2.0 * thickness)
    }

    fn polymer_upright_spacing(&self, thickness: f64, width: f64, spacing: f64) -> Answer<f64> {
        let greatest = 2.0 * thickness;
        if spacing > greatest { Err(Refusal::out_of_range("spacing of the upright strips", spacing, [width, greatest], "Members 1")) } else { Ok(spacing) }
    }
}
impl ConcreteMemberRules for OtherMembers {
    fn concrete_modular_ratio(&self) -> Answer<f64> {
        Ok(8.0)
    }
}
impl DeformationRules for OtherMembers {}
/// The least areas and the spacings are those of a real code, what the bars start from is not.
impl DetailingRules for OtherMembers {
    fn starting_bars(&self) -> Answer<RcStartingBars> {
        Ok(RcStartingBars { beam_bar: 0.016, column_bar: 0.020, least_bars: 3, stirrup: 0.010, stirrup_legs: 4, spacing_steps: [0.10, 0.05] })
    }

    fn least_beam_bars(&self, concrete_tensile_strength: f64, steel_yield_strength: f64, tension_width: f64, effective_depth: f64) -> Answer<f64> {
        Ntc2018.least_beam_bars(concrete_tensile_strength, steel_yield_strength, tension_width, effective_depth)
    }

    fn least_column_bars(&self, axial_compression: f64, steel_design_strength: f64, concrete_area: f64) -> Answer<f64> {
        Ntc2018.least_column_bars(axial_compression, steel_design_strength, concrete_area)
    }

    fn beam_stirrup_spacing(&self, width: f64, effective_depth: f64, area: f64) -> Answer<f64> {
        Ntc2018.beam_stirrup_spacing(width, effective_depth, area)
    }

    fn column_stirrup_spacing(&self, least_bar: f64) -> Answer<f64> {
        Ntc2018.column_stirrup_spacing(least_bar)
    }

    fn dissipative_beam_length(&self, height: f64, ductility: &ChoiceId) -> Answer<f64> {
        Ntc2018.dissipative_beam_length(height, ductility)
    }

    fn dissipative_column_length(&self, depth: f64, clear_height: f64) -> Answer<f64> {
        Ntc2018.dissipative_column_length(depth, clear_height)
    }

    fn dissipative_beam_stirrup_spacing(&self, effective_depth: f64, least_bar: f64, stirrup_diameter: f64, ductility: &ChoiceId) -> Answer<f64> {
        Ntc2018.dissipative_beam_stirrup_spacing(effective_depth, least_bar, stirrup_diameter, ductility)
    }

    fn dissipative_column_stirrup_spacing(&self, least_side: f64, least_bar: f64, ductility: &ChoiceId) -> Answer<f64> {
        Ntc2018.dissipative_column_stirrup_spacing(least_side, least_bar, ductility)
    }
}
impl DurabilityRules for OtherMembers {}
impl ExistingBuildingRules for OtherMembers {
    fn concrete_jacket(&self) -> Answer<ConcreteJacketRule> {
        Ok(ConcreteJacketRule {
            shear: 0.5,
            bending: 0.6,
            yield_rotation: 0.7,
            ultimate_rotation: 0.8,
            old_bars_factored_in_bending: true,
            permanent_on_existing: false,
        })
    }

    /// Twice what the bars take.
    fn concrete_jacket_thickness(&self, thickness: f64, reach: f64) -> Answer<RcDetailCheck> {
        Ok(RcDetailCheck::at_least(RcDetailRule::ConcreteJacketThickness, Clause::new("Altro codice"), thickness, 2.0 * reach))
    }

    fn steel_jacket_confinement(&self, _: &SteelJacket, _: f64) -> Answer<f64> {
        Ok(1.25)
    }

    fn steel_jacket_shear(&self, _: &SteelJacket, _: f64, _: f64) -> Answer<f64> {
        Ok(1000.0)
    }

    fn masonry_types(&self) -> Vec<Choice> {
        vec![Choice::new("Any", "Any masonry")]
    }

    fn masonry_improvement(&self, condition: &MasonryCondition) -> Answer<MasonryImprovement> {
        let factor = 1.0 + 0.1 * condition.works.len() as f64;
        Ok(MasonryImprovement { compression: factor, diagonal_shear: 1.0, sliding_shear: 1.0, moduli: 1.0, to_confirm: false })
    }
}
impl FoundationRules for OtherMembers {
    fn pile_correlation_factors(&self, _: u32) -> Answer<PileCorrelationFactors> {
        Ok(PileCorrelationFactors { mean: 1.5, least: 1.5 })
    }

    fn pile_lateral_factor(&self) -> Answer<f64> {
        Ok(1.2)
    }

    fn pile_lateral_pressure(&self, _: bool) -> Answer<Option<PilePressure>> {
        Ok(Some(PilePressure { strength_factor: 8.0, unloaded_diameters: 1.0 }))
    }

    fn pile_lateral_group(&self) -> Answer<bool> {
        Ok(false)
    }
}
impl LateralForceRules for OtherMembers {}
impl MasonryRules for OtherMembers {
    fn masonry_shear_strength(&self, wall: &MasonryShear) -> Answer<f64> {
        Ntc2018.masonry_shear_strength(wall)
    }

    fn masonry_eccentricities(&self, height: f64, load: f64, moment: f64) -> Answer<MasonryEccentricities> {
        Ntc2018.masonry_eccentricities(height, load, moment)
    }

    fn masonry_axial_reduction(&self, slenderness: f64, eccentricity_ratio: f64) -> Answer<f64> {
        Ntc2018.masonry_axial_reduction(slenderness, eccentricity_ratio)
    }

    fn masonry_execution_eccentricity(&self, height: f64) -> Answer<f64> {
        Ntc2018.masonry_execution_eccentricity(height)
    }

    fn masonry_wall_limits(&self) -> Answer<MasonryWallLimits> {
        Ntc2018.masonry_wall_limits()
    }

    fn masonry_stress_block(&self) -> Answer<f64> {
        Ntc2018.masonry_stress_block()
    }

    fn masonry_tension_strength(&self) -> Answer<f64> {
        Ntc2018.masonry_tension_strength()
    }
}
impl NonlinearRules for OtherMembers {}
impl SeismicRules for OtherMembers {
    fn displacement_ductility_range(&self, _: SeismicLimitState, _: [f64; 2]) -> Answer<[f64; 2]> {
        Ok([2.0, 3.0])
    }

    fn overstrength_factor(&self, _: CapacityProtected, _: &ChoiceId) -> Answer<f64> {
        Ok(1.2)
    }

    fn strength_due(&self, _: UsageClass, limit_state: SeismicLimitState) -> Answer<bool> {
        Ok(limit_state == SeismicLimitState::LifeSafety)
    }
}
impl SlabRules for OtherMembers {}
impl SteelDesignRules for OtherMembers {}
/// The classes and the elastic check are those of a real code.
impl SteelRules for OtherMembers {
    fn steel_moment_left_by_axial(&self, axial: f64, weak: bool, web_share: Option<f64>) -> Answer<f64> {
        Ntc2018.steel_moment_left_by_axial(axial, weak, web_share)
    }

    fn steel_reference(&self) -> Answer<SteelReference> {
        Ntc2018.steel_reference()
    }

    fn steel_plate_limits(&self, plate: SteelPlate) -> Answer<[f64; 3]> {
        Ntc2018.steel_plate_limits(plate)
    }

    fn steel_equivalent_stress(&self, normal: f64, shear: f64) -> Answer<f64> {
        Ntc2018.steel_equivalent_stress(normal, shear)
    }

    fn steel_shear_areas(&self, section: SteelShearSection) -> Answer<[f64; 2]> {
        Ntc2018.steel_shear_areas(section)
    }

    fn steel_moment_left_by_shear(&self, _: f64) -> Answer<f64> {
        Ok(1.0)
    }

    fn steel_plastic_interaction(&self, axial: f64, bending: [f64; 2]) -> Answer<f64> {
        Ok(axial + bending[0] + bending[1])
    }

    fn steel_web_slenderness_limit(&self, hardening: f64, stiffened: Option<f64>) -> Answer<f64> {
        Ntc2018.steel_web_slenderness_limit(hardening, stiffened)
    }

    fn steel_plate_shear(&self, area: f64, yield_strength: f64, partial_factor: f64) -> Answer<f64> {
        Ok(0.5 * area * yield_strength / partial_factor)
    }
}
impl TimberRules for OtherMembers {
    fn timber_braced_free_length(&self, storey: f64) -> Answer<Option<f64>> {
        Ok(Some(0.8 * storey))
    }

    fn timber_column_reduction(&self, _: f64, _: TimberColumnType) -> Answer<TimberReduction> {
        Ok(TimberReduction { factor: 0.5, required: true })
    }

    fn timber_strength_factor(&self, _: &ChoiceId, _: &ChoiceId) -> Answer<f64> {
        Ok(1.0)
    }
}
impl WindRoofRules for OtherMembers {}
