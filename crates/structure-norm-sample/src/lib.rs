// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A code of practice of no country, with every number and clause invented: it shows that the core has no rule of its own.
//!
//! It is silent on the pressure of snow, friction, masonry walls, reinforced mortar, foundations, shear of beams, columns and slabs, capacity
//! of joints and walls, existing buildings and the buckling of timber. It must not design a structure.

use bimopen_structure_norm_api::{
    ActionKind, ActionRules, Answer, BilinearRule, CapacityDesignRules, CapacityProtected, Choice, ChoiceId, ChordRotations, ChordSection, ClassStrength,
    Clause, CombinationAction, CombinationRule, CombinationRules, CompositeKind, CompositeRules, CompositeTruss, ConcreteDesign, ConcreteMemberRules,
    ConcreteRules, ConfinedCompression, ConfinedShape, ConfinedStrength, ConfiningPressure, ConstructionType, DetailingRules, DriftLimit, DriftLimitKind,
    DurabilityRules, EquivalentDemand, ExistingBuildingRules, FibreSystem, FoundationRules, FrpBond, FrpConfinement, FrpShearStrips, FrpSheet, FrpSupport,
    FrpSupportKind, LateralForceRules, LimitStateSpectra, MasonryRules, MaterialClass, MaterialRules, NonlinearRules, NormDescriptor, NormPlugin,
    OverstrengthChoice, PendulumLimits, PendulumShape, PrincipalForces, PsiFactors, PushoverMode, RcAnchorage, RcAnchoredBar, RcBarPlace, RcBars,
    RcBeamDetailingInput, RcDetailCheck, RcDetailRule, RcPunchingFaceResistance, RcPunchingResistance, RcPunchingSection, RcStirrupLayout, Refusal, Ruled,
    SeismicLimitState, SeismicRules, SiteHazard, SlabMoments, SlabPlainSection, SlabPunchedDepth, SlabPunchedMesh, SlabRules, SnowInput, SpectrumKind,
    SpectrumShape, SteelBracing, SteelFactors, SteelHingeModulus, SteelLinkLimits, SteelLinkMiddleStiffening, SteelLinkResistance, SteelLinkSection,
    SteelLinkStiffening, StrengthenedMaterial, TimberInteraction, TimberRules, TimberSectionShape, TimberStressRatios, UsageClass, WallWeb, WallWebResistance,
    WallWebRows, WebWrap, WindInput, WindRise, WindRoofRule, WindRoofRules, WindSide, WindTerrain, WindVelocityTable, WindZoneData, given_wind_coefficient,
    wind_exposure, wind_net_pressure, wind_terrain_choices,
};

mod deformation;
mod steel;

#[derive(Clone, Copy, Debug, Default)]
pub struct SampleCode;

const WIND: WindVelocityTable = WindVelocityTable {
    zones: &[WindZoneData { id: "plain", name: "Plain", velocity: 40.0, reference_altitude: 100.0, rise: WindRise::Gradient(0.05) }],
    highest_altitude: 300.0,
    clause: "Sample 7",
};
const TERRAINS: [WindTerrain; 1] = [WindTerrain { id: "bare", name: "Bare", factor: 0.5, roughness: 1.0, least_height: 1.0 }];

impl NormPlugin for SampleCode {
    fn descriptor(&self) -> NormDescriptor {
        NormDescriptor::new("zz.sample", "Sample code", "ZZ", "1")
    }
}

impl CombinationRules for SampleCode {
    fn combination_action(&self, case: usize, kind: ActionKind, psi: PsiFactors) -> Answer<CombinationAction> {
        match kind {
            ActionKind::PermanentStructural => Ok(CombinationAction::explicit(case, kind, psi, 1.7, 0.6)),
            ActionKind::Variable => Ok(CombinationAction::explicit(case, kind, psi, 2.1, 0.0)),
            _ => Err(Refusal::not_covered("partial factors of the other actions")),
        }
    }

    /// Only the ultimate combination, with a quarter of the loads that go with the leading one whatever their ψ, and the seismic one,
    /// with half of the variable loads.
    fn action_factor(&self, action: &CombinationAction, rule: CombinationRule, leading: bool) -> Answer<f64> {
        if rule == CombinationRule::Seismic {
            return Ok(if action.kind == ActionKind::Variable { 0.5 } else { 1.0 });
        }
        if rule != CombinationRule::Fundamental {
            return Err(Refusal::not_covered("combinations of service"));
        }
        Ok(action.gamma_unfavourable * if leading || action.kind != ActionKind::Variable { 1.0 } else { 0.25 })
    }
}

impl ActionRules for SampleCode {
    /// Nothing from 20° on, whatever holds the snow.
    fn snow_shape_coefficient(&self, input: &SnowInput) -> Answer<f64> {
        Ok(if input.slope_degrees < 20.0 { 1.0 } else { 0.0 })
    }

    fn wind_zones(&self) -> Vec<Choice> {
        WIND.zones()
    }

    fn wind_terrains(&self) -> Vec<Choice> {
        wind_terrain_choices(&TERRAINS)
    }

    fn wind_normal_pressure(&self, input: &WindInput, side: WindSide) -> Answer<f64> {
        let external = || given_wind_coefficient(input, side).ok_or_else(|| Refusal::missing("wind coefficient"));
        // Air of 2 kg/m³: q = v².
        let peak = |height| Ok(WIND.velocity(&input.zone, input.altitude)?.powi(2) * wind_exposure(&WindInput { height, ..input.clone() }, &TERRAINS)?);
        wind_net_pressure(input, side, input.height, external, peak)
    }

    fn wind_tangential_pressure(&self, _: &WindInput) -> Answer<f64> {
        Ok(0.0)
    }
}

impl ExistingBuildingRules for SampleCode {}
/// Of the walls, only the shear, all on the bars.
impl CapacityDesignRules for SampleCode {
    /// With 10 kN·m beside those of the beams.
    fn required_column_moment(&self, beams: f64, overstrength: f64) -> Answer<f64> {
        Ok(overstrength * beams + 10.0e3)
    }

    fn lesser_column_with_beams(&self) -> Answer<bool> {
        Ok(false)
    }

    /// Of the walls in the higher class.
    fn overstrength_choice(&self, protected: CapacityProtected, ductility: &ChoiceId) -> Answer<Option<OverstrengthChoice>> {
        let chosen = protected == CapacityProtected::ConcreteWallShear && ductility.as_str() == "High";
        Ok(chosen.then(|| OverstrengthChoice { clause: Clause::new("Sample 7"), class: "K1".into() }))
    }

    /// Only above other storeys.
    fn hierarchy_at_last_storey(&self, _: CapacityProtected, single_storey: bool) -> Answer<Option<Clause>> {
        Ok(single_storey.then(|| Clause::new("Sample 8")))
    }

    fn wall_lever_ratio(&self) -> Answer<f64> {
        Ok(0.7)
    }

    fn dissipative_steel_overstrength(&self, _: f64) -> Answer<f64> {
        Ok(1.2)
    }

    /// Every diagonal works both ways.
    fn bracing_in_tension_alone(&self, _: SteelBracing) -> Answer<bool> {
        Ok(false)
    }

    /// They dissipate as the others.
    fn k_bracing_refused(&self) -> Answer<Option<Clause>> {
        Ok(None)
    }

    /// Beams and columns by their class; of an unknown one, whole.
    fn steel_hinge_modulus(&self, _: bool, class: Option<u8>) -> Answer<Option<SteelHingeModulus>> {
        Ok(match class {
            Some(3) => Some(SteelHingeModulus::Elastic),
            Some(4) => None,
            _ => Some(SteelHingeModulus::Plastic),
        })
    }

    /// With 1.1 for the earthquake.
    fn steel_beam_overstrength(&self, capacity: f64, still: f64, shaken: f64) -> Answer<f64> {
        Ok((capacity - still.abs()) / (1.1 * shaken.abs()))
    }

    fn dissipative_steel_shear_ratio(&self) -> Answer<f64> {
        Ok(0.8)
    }

    fn steel_link_limits(&self, _: f64, capacity_ratio: f64, _: f64) -> Answer<SteelLinkLimits> {
        Ok(SteelLinkLimits { short_length: 3.0 * capacity_ratio, long_length: 4.0 * capacity_ratio, rotation: 0.05 })
    }

    fn steel_link_rotation_demand(&self, analysed: f64, ductility: f64) -> Answer<f64> {
        Ok(ductility * analysed + 0.01)
    }

    fn steel_link_resistance(&self, section: &SteelLinkSection) -> Answer<SteelLinkResistance> {
        let web = section.web * section.height;
        Ok(SteelLinkResistance { moment: section.strength * section.width * section.flange * section.height, shear: 0.5 * section.strength * web })
    }

    fn steel_link_left_by_axial(&self, axial_ratio: f64) -> Answer<[f64; 2]> {
        Ok([1.0 - axial_ratio.abs().min(1.0); 2])
    }

    fn steel_link_greatest_length(&self, _: f64, _: f64, _: f64, capacity_ratio: f64) -> Answer<Option<f64>> {
        Ok(Some(5.0 * capacity_ratio))
    }

    fn steel_link_hardening(&self) -> Answer<f64> {
        Ok(1.2)
    }

    fn steel_link_stiffening(&self, section: &SteelLinkSection, _: bool, _: bool, _: f64) -> Answer<SteelLinkStiffening> {
        let width = section.width / 3.0;
        Ok(SteelLinkStiffening { thickness: 0.006, width, height_share: 0.5, both_sides: false, greatest_distance: None, weld_shares: [0.5; 2] })
    }

    /// Closer the more the link turns.
    fn steel_link_middle_stiffening(
        &self,
        section: &SteelLinkSection,
        _: bool,
        _: bool,
        _: f64,
        rotation: Option<f64>,
    ) -> Answer<Option<SteelLinkMiddleStiffening>> {
        let rotation = rotation.ok_or_else(|| Refusal::missing("rotation of the link"))?;
        let greatest_spacing = Some(section.height / (1.0 + 10.0 * rotation));
        Ok(Some(SteelLinkMiddleStiffening { thickness: 0.005, width: section.width / 4.0, height_share: 0.5, both_sides: false, greatest_spacing }))
    }

    fn brace_area_difference(&self) -> Answer<Option<f64>> {
        Ok(Some(0.3))
    }

    /// Whatever stands on its feet alone.
    fn steel_pendulum(&self, shape: &PendulumShape) -> Answer<bool> {
        Ok(shape.feet_alone)
    }

    fn steel_pendulum_behaviour(&self, _: &ChoiceId) -> Answer<f64> {
        Ok(1.6)
    }

    fn steel_pendulum_limits(&self) -> Answer<PendulumLimits> {
        Ok(PendulumLimits { slenderness: Some(1.2), second_order: None })
    }

    fn steel_pendulum_growth(&self) -> Answer<f64> {
        Ok(1.3)
    }

    fn dissipative_brace_spread(&self) -> Answer<f64> {
        Ok(1.5)
    }

    fn buckled_brace_share(&self) -> Answer<f64> {
        Ok(0.5)
    }

    fn bolted_brace_net_area(&self, _: f64, _: f64, _: [f64; 2]) -> Answer<f64> {
        Ok(0.9)
    }

    fn wall_web(&self, web: &WallWeb) -> Answer<WallWebResistance> {
        let force = |ratio: f64| ratio * web.bar_strength * web.thickness * 0.7 * web.length;
        let (horizontal, vertical) = (force(web.horizontal_ratio), force(web.vertical_ratio) + web.axial_compression);
        Ok(WallWebResistance { truss: false, concrete_counts: false, horizontal_bars: horizontal, vertical_demand: horizontal, vertical_capacity: vertical })
    }
}

impl ConcreteMemberRules for SampleCode {
    /// By the shear span alone.
    fn chord_rotations(&self, section: &ChordSection) -> Answer<ChordRotations> {
        Ok(ChordRotations { yielding: section.shear_span / 200.0, ultimate: section.shear_span / 60.0 })
    }

    /// Only at life safety.
    fn chord_rotation_limit(&self, rotations: ChordRotations, limit_state: SeismicLimitState) -> Answer<f64> {
        match limit_state {
            SeismicLimitState::LifeSafety => Ok(rotations.ultimate / 2.0),
            _ => Err(Refusal::not_covered("limit states of the chord rotations")),
        }
    }

    fn confined_share(&self, _: [f64; 2], _: &[f64], _: f64) -> Answer<f64> {
        Ok(0.5)
    }

    fn round_confined_share(&self, _: f64, _: f64, spiral: bool) -> Answer<f64> {
        Ok(if spiral { 0.7 } else { 0.3 })
    }

    fn wall_edge_length(&self, length: f64, _: f64) -> Answer<f64> {
        Ok(0.22 * length)
    }

    fn wall_web_rows(&self, thickness: f64) -> Answer<WallWebRows> {
        Ok(WallWebRows { greatest_spacing: 0.08, greatest_diameter: thickness / 25.0 })
    }

    /// Of every wall.
    fn wall_bending_shift(&self, _: f64, length: f64, _: u32, _: f64) -> Answer<Option<f64>> {
        Ok(Some(0.5 * length))
    }
}

/// Of the punching of slabs alone.
impl ConcreteRules for SampleCode {
    fn concrete_punching_face(&self, slab: &RcPunchingSection) -> Answer<RcPunchingFaceResistance> {
        let perimeter = 2.0 * (slab.column[0] + slab.column[1]);
        Ok(RcPunchingFaceResistance { perimeter, capacity: 0.2 * slab.concrete_design_strength, eccentricity_factor: 1.0 })
    }

    fn concrete_punching_interior(&self, slab: &RcPunchingSection) -> Answer<RcPunchingResistance> {
        let reinforcement_ratio = slab.reinforcement_ratios[0].min(slab.reinforcement_ratios[1]);
        Ok(RcPunchingResistance {
            perimeter: 2.0 * (slab.column[0] + slab.column[1]) + 8.0 * slab.effective_depth,
            size_factor: 1.0,
            reinforcement_ratio,
            capacity: 0.5e6 + 100.0e6 * reinforcement_ratio,
            minimum_capacity: 0.5e6,
            eccentricity_factor: 1.0,
        })
    }
}

/// One environment; a millimetre a year of design life, less in slabs and walls.
impl DurabilityRules for SampleCode {
    fn exposure_environment(&self, _: &ChoiceId) -> Answer<ChoiceId> {
        Ok("air".into())
    }

    fn nominal_life(&self, _: ConstructionType) -> Answer<f64> {
        Ok(30.0)
    }

    fn nominal_cover(&self, _: &ChoiceId, _: f64, plate: bool, nominal_life: f64) -> Answer<f64> {
        Ok(nominal_life / if plate { 1200.0 } else { 1000.0 })
    }
}
impl FoundationRules for SampleCode {}

/// Of polymer sheets on concrete and round columns; silent on reinforced mortar.
impl CompositeRules for SampleCode {
    fn composite_design_value(&self, characteristic: f64, environment_factor: f64, partial_factor: f64) -> Answer<f64> {
        Ok(0.5 * environment_factor * characteristic / partial_factor)
    }

    fn composite_corner_radius(&self, _: CompositeKind) -> Answer<f64> {
        Ok(0.01)
    }

    fn composite_resistance_limit(&self, kind: CompositeKind, _: StrengthenedMaterial, _: bool) -> Answer<Option<f64>> {
        match kind {
            CompositeKind::Polymer => Ok(Some(2.0)),
            CompositeKind::Mortar => Err(Refusal::not_covered("reinforced mortar")),
        }
    }

    fn composite_under_earthquake(&self, kind: CompositeKind, _: StrengthenedMaterial) -> Answer<bool> {
        Ok(kind == CompositeKind::Polymer)
    }

    /// A U is as good as a wrap all round.
    fn composite_web_closed(&self, _: &WebWrap) -> Answer<bool> {
        Ok(true)
    }

    fn composite_truss(&self, _: CompositeKind) -> Answer<CompositeTruss> {
        Ok(CompositeTruss { lever_arm: 0.8, model_factor: 1.6 })
    }

    fn confined_strength(&self, core: &ConfinedCompression) -> Answer<ConfinedStrength> {
        Ok(ConfinedStrength { strength: core.design_strength + 6.0 * core.effective_pressure, model_factor: 1.05, kernel_share: 0.5 })
    }

    fn polymer_bond(&self, sheet: &FrpSheet, support: &FrpSupport, _: FibreSystem, load_factor: f64) -> Answer<FrpBond> {
        // Joints within 1 m halve the stress.
        let joints_assumed = support.kind != FrpSupportKind::Concrete && support.joint_spacing.is_none();
        let joint_factor = if joints_assumed || support.joint_spacing.is_some_and(|spacing| spacing < 1.0) { 0.5 } else { 1.0 };
        let end_stress = joint_factor * 0.001 * sheet.elastic_modulus;
        let bond_strength = 0.1 * support.compression_strength;
        Ok(FrpBond {
            shape_factor: 1.0,
            fracture_energy: 200.0,
            bond_strength,
            optimal_length: end_stress * sheet.thickness / bond_strength,
            end_stress,
            intermediate_stress: load_factor * end_stress,
            joint_factor,
            joints_assumed,
        })
    }

    fn polymer_web_stress(&self, _: &FrpShearStrips, _: &FrpSheet, bond: &FrpBond) -> Answer<f64> {
        Ok(0.5 * bond.end_stress)
    }

    fn polymer_confinement(&self, wrap: &FrpConfinement, _: &FrpSheet, _: StrengthenedMaterial) -> Answer<ConfiningPressure> {
        let radius = match wrap.shape {
            ConfinedShape::Round { diameter } => diameter / 2.0,
            ConfinedShape::Rectangular { sides, .. } => sides[0].max(sides[1]) / 2.0,
        };
        Ok(ConfiningPressure { efficiency: 0.5, radius })
    }

    fn polymer_confinement_strain(&self, _: &FrpSheet) -> Answer<f64> {
        Ok(0.002)
    }
}

impl SlabRules for SampleCode {
    /// Twice the twist, whatever the signs.
    fn slab_design_moments(&self, [mx, my, twist]: [f64; 3]) -> Answer<SlabMoments> {
        let twist = 2.0 * twist.abs();
        Ok(SlabMoments { bottom: [mx + twist, my + twist].map(|moment| moment.max(0.0)), top: [mx - twist, my - twist].map(|moment| moment.min(0.0)) })
    }

    fn slab_design_membrane(&self, [nx, ny, shear]: [f64; 3]) -> Answer<[f64; 2]> {
        Ok([nx + 2.0 * shear.abs(), ny + 2.0 * shear.abs()])
    }

    /// Elastic, with 3 MPa in the concrete.
    fn slab_plain_moment(&self, section: &SlabPlainSection) -> Answer<f64> {
        Ok(3.0e6 * section.thickness.powi(2) / 6.0)
    }

    fn slab_equivalent_diameter(&self, area: f64, perimeter: f64) -> Answer<f64> {
        Ok(8.0 * area / perimeter)
    }

    /// Of the outer layer, and half of the bars.
    fn slab_punched_depth(&self, mesh: &SlabPunchedMesh) -> Answer<SlabPunchedDepth> {
        let effective_depth = mesh.thickness - mesh.cover - mesh.diameter / 2.0;
        Ok(SlabPunchedDepth { effective_depth, reinforcement_ratios: mesh.area.map(|area| area / (2.0 * effective_depth)) })
    }

    fn slab_punched_width(&self, side: f64, effective_depth: f64) -> Answer<f64> {
        Ok(side + 2.0 * effective_depth)
    }
}

/// Of the infills alone.
impl MasonryRules for SampleCode {
    fn infill_behaviour_factor(&self) -> Answer<f64> {
        Ok(1.25)
    }
}

/// One steel and no concrete.
impl MaterialRules for SampleCode {
    fn material_class(&self, word: &str) -> Answer<Option<MaterialClass>> {
        let strength = ClassStrength::Steel { yielding: 300.0e6, ultimate: 500.0e6 };
        let class = MaterialClass { name: word.into(), elastic_modulus: 190.0e9, poisson: 0.25, density: 7000.0, thermal_expansion: 1.0e-5, strength };
        Ok((word == "HARD").then_some(class))
    }

    fn steel_factors(&self) -> Answer<SteelFactors> {
        Ok(SteelFactors { section: 1.2, stability: 1.3, fracture: 1.4 })
    }

    fn concrete_tensile_strength(&self, strength: f64) -> Answer<f64> {
        Ok(0.05 * strength)
    }

    fn concrete_design(&self, strength: f64) -> Answer<ConcreteDesign> {
        if strength > 50.0e6 {
            return Err(Refusal::not_covered("strong concrete"));
        }
        Ok(ConcreteDesign { long_term_factor: 0.9, tensile_fractile: 0.6, yield_strain: 0.0018, ultimate_strain: 0.003, rebar_ultimate_strain: Some(0.02) })
    }
}

impl NonlinearRules for SampleCode {
    fn bilinear_rule(&self) -> Answer<BilinearRule> {
        Ok(BilinearRule { secant_share: 0.5, residual_strength: 0.7 })
    }

    fn inelastic_displacement(&self, demand: &EquivalentDemand) -> Answer<f64> {
        Ok(1.5 * demand.elastic)
    }

    fn adaptive_distribution_due(&self, _: f64, _: [f64; 2]) -> Answer<bool> {
        Ok(false)
    }
}

/// Only the resistance of the section: buckling is left out.
impl WindRoofRules for SampleCode {
    fn wind_roof_rule(&self, _: &WindInput) -> Answer<WindRoofRule> {
        Ok(WindRoofRule {
            flat_slope: 10.0,
            steepest_pitch: 50.0,
            by_windward_slope: false,
            windward_strip: 7.0,
            steepest_canopy: [10.0; 3],
            canopy_along_as_flat: false,
            canopy_leeward_half_bare: false,
            flattest_vault: 0.2,
            vault_zones: [0.4, 0.6],
            vault_along_as_flat: false,
            round_lower_zone: 2.0,
        })
    }
}

/// The same at every height.
impl LateralForceRules for SampleCode {
    fn lateral_force_shape(&self, _: f64) -> Answer<f64> {
        Ok(1.0)
    }
}

impl TimberRules for SampleCode {
    fn timber_creep_factor(&self, _: &ChoiceId) -> Answer<f64> {
        Ok(1.0)
    }

    /// The instantaneous one is of all the loads, and creep doubles it whatever the action; half of the camber is lost.
    fn timber_deflections(&self, permanent: f64, variable: f64, camber: f64, _: f64, creep_factor: f64) -> Answer<[f64; 3]> {
        let first = permanent + variable;
        let last = first * (1.0 + creep_factor);
        Ok([first, last, last - camber / 2.0])
    }

    fn timber_strength_factor(&self, _: &ChoiceId, _: &ChoiceId) -> Answer<f64> {
        Ok(0.5)
    }

    fn timber_interaction(&self, ratios: TimberStressRatios, _: TimberSectionShape) -> Answer<TimberInteraction> {
        let sum = ratios.axial.abs() + ratios.bending[0] + ratios.bending[1];
        Ok(TimberInteraction { bending_factor: 1.0, axial_term: ratios.axial.abs(), expressions: [sum; 2] })
    }
}

impl SeismicRules for SampleCode {
    fn soil_categories(&self) -> Vec<Choice> {
        vec![Choice::new("mud", "Mud")]
    }

    fn topographic_factor(&self, category: &ChoiceId) -> Answer<f64> {
        if category.as_str() == "dune" { Ok(1.5) } else { Err(Refusal::invalid(format!("topographic category {category}"))) }
    }

    fn horizontal_spectrum_shape(&self, hazard: SiteHazard, soil: &ChoiceId, topographic: f64) -> Answer<SpectrumShape> {
        if soil.as_str() != "mud" {
            return Err(Refusal::invalid(format!("soil category {soil}")));
        }
        let soil_factor = 2.0 * topographic;
        Ok(SpectrumShape { soil_factor, tb: 0.1, tc: 0.5, td: 2.0, plateau: 3.0 * hazard.ag * soil_factor, longest_period: 3.0 })
    }

    fn vertical_spectrum_shape(&self, hazard: SiteHazard, soil: &ChoiceId, topographic: f64) -> Answer<SpectrumShape> {
        let shape = self.horizontal_spectrum_shape(hazard, soil, topographic)?;
        Ok(SpectrumShape { plateau: shape.plateau / 2.0, ..shape })
    }

    fn spectral_acceleration(&self, shape: &SpectrumShape, _: SiteHazard, kind: SpectrumKind, _: f64) -> Answer<f64> {
        Ok(match kind {
            SpectrumKind::Elastic { .. } => shape.plateau,
            SpectrumKind::Design { q } => shape.plateau / q,
        })
    }

    /// Only for infills that break, with the action of life safety.
    fn drift_limit(&self, kind: DriftLimitKind, _: UsageClass) -> Answer<DriftLimit> {
        match kind {
            DriftLimitKind::FragileRigid => Ok(DriftLimit { limit_state: SeismicLimitState::LifeSafety, ratio: 0.02 }),
            _ => Err(Refusal::not_covered("drift of the other buildings")),
        }
    }

    fn strength_due(&self, _: UsageClass, limit_state: SeismicLimitState) -> Answer<bool> {
        match limit_state {
            SeismicLimitState::LifeSafety => Ok(true),
            _ => Err(Refusal::not_covered("strength out of life safety")),
        }
    }

    fn seismic_mass_factor(&self, action: &CombinationAction) -> Answer<f64> {
        Ok(if action.kind == ActionKind::Variable { 0.4 } else { 1.0 })
    }

    fn static_seismic_lambda(&self, _: f64, _: Option<f64>, _: usize) -> Answer<f64> {
        Ok(0.9)
    }

    fn pushover_forces(&self, _: &PushoverMode) -> Answer<PrincipalForces> {
        Ok(PrincipalForces::FundamentalMode)
    }

    /// Of the columns alone.
    fn overstrength_factor(&self, protected: CapacityProtected, _: &ChoiceId) -> Answer<f64> {
        match protected {
            CapacityProtected::ConcreteColumnBending => Ok(2.0),
            CapacityProtected::SteelColumnBending => Ok(1.6),
            CapacityProtected::ConcreteWallShear => Ok(1.75),
            _ => Err(Refusal::not_covered("overstrength of the rest")),
        }
    }

    /// Twice, whatever the behaviour factor.
    fn displacement_ductility_range(&self, _: SeismicLimitState, _: [f64; 2]) -> Answer<[f64; 2]> {
        Ok([2.0; 2])
    }

    fn elevation_regularity_factor(&self, regular: bool, _: bool) -> Answer<f64> {
        Ok(if regular { 1.1 } else { 0.5 })
    }

    fn limit_state_spectra(&self, _: SeismicLimitState, _: Option<&ChoiceId>, [x, y]: [f64; 2]) -> Answer<LimitStateSpectra> {
        let behaviour = [x, y, 1.0];
        Ok(LimitStateSpectra { kinds: behaviour.map(|q| SpectrumKind::Design { q }), behaviour, damping_ratio: 0.03 })
    }
}

/// The bars of a beam in tension are at least 0.4 % of the web; the stirrups of a dissipative zone are the same everywhere.
impl DetailingRules for SampleCode {
    /// Poor in the upper 10 cm of what is deeper than 15 cm, whatever the slope.
    fn bar_well_bonded(&self, place: &RcBarPlace) -> Answer<bool> {
        Ok(place.height <= 0.15 || place.from_top > 0.10)
    }

    fn confinement_requirement(&self, _: bool, _: f64, _: f64, _: f64, _: f64) -> Answer<Ruled<f64>> {
        Ok(Ruled { value: 0.1, clause: Clause::new("Sample 5.7") })
    }

    /// 20 diameters, 45 where the bond is poor.
    fn bar_anchorage(&self, bar: &RcAnchoredBar) -> Answer<RcAnchorage> {
        let straight = if bar.well_bonded { 20.0 } else { 45.0 } * bar.diameter;
        let bond_stress = bar.diameter / 4.0 * bar.steel_design_strength / straight;
        Ok(RcAnchorage { bond_stress, basic: straight, straight, bent: straight, bend_end: 7.0 * bar.diameter, lap: 2.0 * straight })
    }

    /// The greater serves both.
    fn shear_torsion_stirrups(&self, shear: f64, torsion: f64) -> Answer<f64> {
        Ok(shear.max(torsion))
    }

    fn stirrup_layout(&self) -> Answer<RcStirrupLayout> {
        Ok(RcStirrupLayout { hook_diameters: 7.0, first: 0.09 })
    }

    fn dissipative_beam_length(&self, height: f64, _: &ChoiceId) -> Answer<f64> {
        Ok(0.5 * height)
    }

    fn beam_detailing(&self, beam: &RcBeamDetailingInput) -> Answer<Vec<RcDetailCheck>> {
        let bars = if beam.top_in_tension { &beam.top } else { &beam.bottom };
        let area = bars.iter().map(RcBars::area).sum();
        Ok(vec![RcDetailCheck::at_least(RcDetailRule::BeamTensionMinimum, Clause::new("Sample 5.2"), area, 0.004 * beam.width * beam.effective_depth)])
    }

    fn beam_detailing_missing(&self, _: &RcBeamDetailingInput) -> Answer<Vec<RcDetailRule>> {
        Ok(Vec::new())
    }
}
