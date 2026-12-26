// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A code of practice that says nothing but the strength of concrete and the overstrength factors, or also the factor of q for the
//! buildings irregular in elevation with what links, walls and masonry need to read it; never the tension of masonry.
use bimopen_structure_norm_api::{
    ActionRules, Answer, CapacityDesignRules, CapacityProtected, ChoiceId, CombinationRules, CompositeKind, CompositeRules, ConcreteDesign,
    ConcreteMemberRules, ConcreteRules, DeformationRules, DetailingRules, DurabilityRules, ExistingBuildingRules, FoundationRules, LateralForceRules,
    MasonryEccentricities, MasonryRules, MasonryShear, MasonryWallLimits, MaterialRules, NonlinearRules, NormDescriptor, NormPlugin, RcShearWithoutBars,
    RcShearWithoutBarsResistance, RcTruss, Refusal, SeismicLimitState, SeismicRules, SlabRules, SteelDesignRules, SteelLinkLimits, SteelRules,
    StrengthenedMaterial, TimberRules, UsageClass, WallShearGrowth, WallWeb, WallWebResistance, WindRoofRules,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

pub struct Irregular(pub Option<f64>);

impl NormPlugin for Irregular {
    fn descriptor(&self) -> NormDescriptor {
        NormDescriptor::new("zz.irregular", "Irregular", "ZZ", "1")
    }
}

impl Irregular {
    fn known(&self) -> Answer<Ntc2018> {
        self.0.map(|_| Ntc2018).ok_or_else(|| Refusal::not_covered("links of eccentric bracings, concrete walls and masonry"))
    }
}

impl SeismicRules for Irregular {
    fn overstrength_factor(&self, protected: CapacityProtected, ductility: &ChoiceId) -> Answer<f64> {
        Ntc2018.overstrength_factor(protected, ductility)
    }

    fn strength_due(&self, usage: UsageClass, limit_state: SeismicLimitState) -> Answer<bool> {
        Ntc2018.strength_due(usage, limit_state)
    }

    fn displacement_ductility_range(&self, limit_state: SeismicLimitState, behaviour: [f64; 2]) -> Answer<[f64; 2]> {
        self.known()?.displacement_ductility_range(limit_state, behaviour)
    }

    fn elevation_regularity_factor(&self, regular: bool, _: bool) -> Answer<f64> {
        if regular { Ok(1.0) } else { self.0.ok_or_else(|| Refusal::not_covered("irregular buildings")) }
    }
}

impl CombinationRules for Irregular {}
impl ActionRules for Irregular {}
impl ExistingBuildingRules for Irregular {}
impl CapacityDesignRules for Irregular {
    fn steel_link_limits(&self, length: f64, capacity_ratio: f64, end_moment_ratio: f64) -> Answer<SteelLinkLimits> {
        self.known()?.steel_link_limits(length, capacity_ratio, end_moment_ratio)
    }

    fn steel_link_rotation_demand(&self, analysed: f64, ductility: f64) -> Answer<f64> {
        self.known()?.steel_link_rotation_demand(analysed, ductility)
    }

    fn wall_is_slender(&self, height: f64, length: f64) -> Answer<bool> {
        self.known()?.wall_is_slender(height, length)
    }

    fn wall_dissipative_height(&self, height: f64, length: f64, storeys: u32, storey_height: f64) -> Answer<f64> {
        self.known()?.wall_dissipative_height(height, length, storeys, storey_height)
    }

    fn wall_shear_amplification(&self, wall: &WallShearGrowth) -> Answer<f64> {
        self.known()?.wall_shear_amplification(wall)
    }

    fn wall_shear_envelope(&self, wall_height: f64, base: f64, third: f64, height: f64) -> Answer<f64> {
        self.known()?.wall_shear_envelope(wall_height, base, third, height)
    }

    fn wall_lever_ratio(&self) -> Answer<f64> {
        self.known()?.wall_lever_ratio()
    }

    fn wall_web(&self, web: &WallWeb) -> Answer<WallWebResistance> {
        self.known()?.wall_web(web)
    }
}
impl MasonryRules for Irregular {
    fn masonry_shear_strength(&self, wall: &MasonryShear) -> Answer<f64> {
        self.known()?.masonry_shear_strength(wall)
    }

    fn masonry_execution_eccentricity(&self, height: f64) -> Answer<f64> {
        self.known()?.masonry_execution_eccentricity(height)
    }

    fn masonry_eccentricities(&self, height: f64, load: f64, moment: f64) -> Answer<MasonryEccentricities> {
        self.known()?.masonry_eccentricities(height, load, moment)
    }

    fn masonry_axial_reduction(&self, slenderness: f64, eccentricity_ratio: f64) -> Answer<f64> {
        self.known()?.masonry_axial_reduction(slenderness, eccentricity_ratio)
    }

    fn masonry_wall_limits(&self) -> Answer<MasonryWallLimits> {
        self.known()?.masonry_wall_limits()
    }

    fn masonry_stress_block(&self) -> Answer<f64> {
        self.known()?.masonry_stress_block()
    }
}
impl SlabRules for Irregular {}

/// How far a composite can go, never what it carries.
impl CompositeRules for Irregular {
    fn composite_resistance_limit(&self, kind: CompositeKind, material: StrengthenedMaterial, seismic: bool) -> Answer<Option<f64>> {
        Ntc2018.composite_resistance_limit(kind, material, seismic)
    }

    fn composite_under_earthquake(&self, kind: CompositeKind, material: StrengthenedMaterial) -> Answer<bool> {
        Ntc2018.composite_under_earthquake(kind, material)
    }

    fn composite_corner_radius(&self, kind: CompositeKind) -> Answer<f64> {
        Ntc2018.composite_corner_radius(kind)
    }
}
impl SteelRules for Irregular {}
impl SteelDesignRules for Irregular {}
impl DeformationRules for Irregular {}
/// The walls whose q is asked are checked with the strengths of another code.
impl ConcreteRules for Irregular {
    fn concrete_truss(&self) -> Answer<RcTruss> {
        Ntc2018.concrete_truss()
    }

    fn concrete_strut_factor(&self, compression_ratio: f64) -> Answer<f64> {
        Ntc2018.concrete_strut_factor(compression_ratio)
    }

    fn concrete_shear_without_bars(&self, section: &RcShearWithoutBars) -> Answer<RcShearWithoutBarsResistance> {
        Ntc2018.concrete_shear_without_bars(section)
    }
}
impl ConcreteMemberRules for Irregular {
    fn wall_edge_length(&self, length: f64, thickness: f64) -> Answer<f64> {
        self.known()?.wall_edge_length(length, thickness)
    }

    fn wall_bending_shift(&self, height: f64, length: f64, storeys: u32, storey_height: f64) -> Answer<Option<f64>> {
        self.known()?.wall_bending_shift(height, length, storeys, storey_height)
    }
}
impl DetailingRules for Irregular {}
impl DurabilityRules for Irregular {}
impl MaterialRules for Irregular {
    fn concrete_tensile_strength(&self, strength: f64) -> Answer<f64> {
        Ntc2018.concrete_tensile_strength(strength)
    }

    fn concrete_design(&self, strength: f64) -> Answer<ConcreteDesign> {
        Ntc2018.concrete_design(strength)
    }
}
impl FoundationRules for Irregular {}
impl NonlinearRules for Irregular {}
impl LateralForceRules for Irregular {}
impl WindRoofRules for Irregular {}
impl TimberRules for Irregular {}
