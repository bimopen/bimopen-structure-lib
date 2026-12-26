// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Versioned contracts and neutral data shared by structural normative plugins.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::{Display, Formatter};
use std::sync::Arc;

mod answer;
mod capacity;
mod combination;
mod composite;
mod concrete;
mod concrete_jacket;
mod concrete_member;
mod deformation;
mod detailing;
mod environment;
mod foundation;
mod lateral;
mod masonry;
mod masonry_state;
mod material;
mod nonlinear;
mod rules;
mod seismic;
mod slab;
mod steel;
mod steel_design;
mod steel_jacket;
mod steel_joint;
mod steel_links;
mod timber;
mod wind_roof;

pub use answer::{Answer, Clause, CodeCheck, Refusal, Ruled};
pub use capacity::{
    BeamDiagonals, BraceSlenderness, BraceTubes, CapacityChecks, CapacityDesignRules, CyclicBeamShear, DissipativeSteelMember, JointStrut,
    JointStrutResistance, OverstrengthChoice, PendulumLimits, PendulumShape, SteelBracing, SteelHingeModulus, SteelLinkLimits, SteelLinkMiddleStiffening,
    SteelLinkPlates, SteelLinkResistance, SteelLinkSection, SteelLinkStiffening, SteelPanelPlates, WallShearGrowth, WallSliding, WallSlidingResistance,
    WallWeb, WallWebResistance,
};
pub use combination::leading_action_factor;
pub use composite::{
    CompositeFactorLimits, CompositeKind, CompositeRules, CompositeTruss, ConfinedCompression, ConfinedShape, ConfinedStrength, ConfiningPressure,
    FibreExposure, FibreSystem, FibreType, FrcmConfinement, FrcmCore, FrcmShearJacket, FrcmSystem, FrcmVaultRules, FrcmWallRules, FrpBond, FrpConfinement,
    FrpPanelShear, FrpShearStrips, FrpSheet, FrpSupport, FrpSupportKind, FrpWallRules, FrpWrap, StrengthenedMaterial, WebWrap,
};
pub use concrete::{
    RcBondType, RcCrackCombination, RcCrackDemand, RcCrackLimit, RcCrackVerdict, RcCrackWidth, RcCrackedTie, RcCyclicShear, RcCyclicShearResistance,
    RcExistingJoint, RcOtherReading, RcPunchingBars, RcPunchingFaceResistance, RcPunchingResistance, RcPunchingSection, RcRedistributionLimits,
    RcReinforcementSensitivity, RcSecondOrder, RcServiceCombination, RcServiceStressLimits, RcShearWithoutBars, RcShearWithoutBarsResistance, RcSlenderColumn,
    RcStrainDistribution, RcTruss,
};
pub use concrete_jacket::ConcreteJacketRule;
pub use concrete_member::{ChordRotations, ChordSection, ConcreteMemberRules, WallWebRows};
pub use deformation::DeformationRules;
pub use detailing::{
    RcAnchorage, RcAnchoredBar, RcBarPlace, RcBars, RcBeamDetailingInput, RcBeamJoint, RcColumnDetailingInput, RcDetailCheck, RcDetailRule, RcSeismicZone,
    RcStartingBars, RcStirrupLayout, RcStirrups, RcWallDetailingInput,
};
pub use environment::{
    Choice, ChoiceId, SnowGroundTable, SnowZoneData, WindRise, WindTerrain, WindVelocityTable, WindZoneData, given_wind_coefficient, snow_exposure_factor,
    snow_shape_by_slope, wind_exposure, wind_friction, wind_net_pressure, wind_terrain_choices,
};
pub use foundation::{
    FoundationBearingFactors, FoundationResistanceFactors, GeotechnicalFactors, InclinedFootingLoad, PileCorrelationFactors, PileFactorSet, PilePressure,
    PileResistanceFactors, SoilFactorSet,
};
pub use lateral::LateralForceRules;
pub use masonry::{
    ExistingMasonry, MasonryBearing, MasonryBearingEnhancement, MasonryBehaviour, MasonryBeside, MasonryChord, MasonryCurve, MasonryCurveLimit,
    MasonryCurveRule, MasonryDiagonal, MasonryEccentricities, MasonryInterlocking, MasonryLintel, MasonryMechanism, MasonryReinforcedSection,
    MasonryReinforcedShear, MasonryResidual, MasonryShear, MasonryStepped, MasonrySystem, MasonryTension, MasonryWallBars, MasonryWallLimits,
};
pub use masonry_state::{MasonryCondition, MasonryImprovement, MasonryReference, MasonryWork, MasonryWorkKind};
pub use material::{ClassStrength, ConcreteDesign, ConcreteFactors, MaterialClass, MaterialRules, RebarSteel, SteelFactors, TimberProduct};
pub use nonlinear::{BilinearRule, EquivalentDemand, NonlinearRules};
pub use rules::{
    ActionRules, CombinationRules, ConcreteRules, DetailingRules, DurabilityRules, ExistingBuildingRules, FoundationRules, MasonryRules, SeismicRules,
    SteelRules, TimberRules,
};
pub use seismic::{
    CapacityProtected, ComponentInput, DriftLimit, DriftLimitKind, LimitStateSpectra, ModalMass, PrincipalForces, PushoverBuilding, PushoverMode, SecondOrder,
    SecondOrderLevel, SecondaryMembers, SeismicLayout, SeismicLimitState, SeismicStructure, SeismicSystem, SiteHazard, SpectrumKind, SpectrumShape,
    StructureBehaviour, StructureBehaviourReading, UsageClass, VerticalComponentLimits,
};
pub use slab::{SlabMoments, SlabPlainSection, SlabPunchedDepth, SlabPunchedMesh, SlabRules};
pub use steel::{
    SteelAngleLimits, SteelBeamColumnInteraction, SteelBeamColumnRatios, SteelFlangeShear, SteelLateralBuckling, SteelLateralReduction,
    SteelLongitudinalStiffeners, SteelPlate, SteelReference, SteelShearSection, SteelShearShape, SteelWebBuckling, SteelWebPanel, SteelWebReduction,
};
pub use steel_design::{SteelConstants, SteelDesignRules, SteelFlatStiffeners};
pub use steel_jacket::{JacketedConcrete, SteelJacket, SteelJacketLap};
pub use steel_joint::{
    JointExposure, SteelBearing, SteelBearingResistance, SteelBlockTearing, SteelBlockTearingResistance, SteelBoltInteraction, SteelBoltResistance,
    SteelBoltShear, SteelHoleDistances, SteelTStub, SteelTStubResistance,
};
pub use steel_links::{steel_link_length_left, steel_link_limits_between, steel_link_plastic_resistance, steel_link_shares_left};
pub use timber::{TimberColumnType, TimberInteraction, TimberReduction, TimberSectionShape, TimberStressRatios};
pub use wind_roof::{WindRoofRule, WindRoofRules};

pub const NORM_API_VERSION: u32 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombinationRule {
    #[default]
    Fundamental,
    Characteristic,
    Frequent,
    QuasiPermanent,
    Seismic,
    Accidental,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionKind {
    #[default]
    PermanentStructural,
    PermanentNonStructural,
    Prestress,
    Variable,
    Seismic,
    Accidental,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PsiFactors {
    pub psi0: f64,
    pub psi1: f64,
    pub psi2: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum KnowledgeLevel {
    #[default]
    Lc1,
    Lc2,
    Lc3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ExistingBuildingData {
    pub enabled: bool,
    pub knowledge_level: KnowledgeLevel,
    /// Zero means not given: the checks of an existing building refuse it.
    pub confidence_factor: f64,
}

impl ExistingBuildingData {
    /// An existing building known at a level, with the confidence factor that the code proposes.
    pub fn known(level: KnowledgeLevel, norm: &dyn NormPlugin) -> Answer<Self> {
        Ok(Self { enabled: true, knowledge_level: level, confidence_factor: norm.existing_knowledge_factor(level)? })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConstructionType {
    Temporary,
    #[default]
    Ordinary,
    Grand,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UseCategory {
    #[default]
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    Wind,
    SnowLow,
    SnowHigh,
    /// Temperature (non-fire): NTC 2018 table 2.5.I and EN 1990 table A1.1.
    Thermal,
}

impl UseCategory {
    pub const ALL: [Self; 12] =
        [Self::A, Self::B, Self::C, Self::D, Self::E, Self::F, Self::G, Self::H, Self::Wind, Self::SnowLow, Self::SnowHigh, Self::Thermal];

    pub fn code(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::D => "D",
            Self::E => "E",
            Self::F => "F",
            Self::G => "G",
            Self::H => "H",
            Self::Wind => "W",
            Self::SnowLow => "S≤1000",
            Self::SnowHigh => "S>1000",
            Self::Thermal => "T",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CombinationAction {
    pub case: usize,
    pub kind: ActionKind,
    pub psi: PsiFactors,
    pub gamma_unfavourable: f64,
    pub gamma_favourable: f64,
    pub favourable: bool,
    /// Part of ψ2 that is there on the storeys together, for the codes that take it from the masses: φ of EN 1998-1 (4.2).
    pub storey_factor: Option<f64>,
}

impl CombinationAction {
    pub fn explicit(case: usize, kind: ActionKind, psi: PsiFactors, gamma_unfavourable: f64, gamma_favourable: f64) -> Self {
        Self { case, kind, psi, gamma_unfavourable, gamma_favourable, favourable: false, storey_factor: None }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SnowExposure {
    Windswept,
    #[default]
    Normal,
    Sheltered,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoofShape {
    #[default]
    Flat,
    SingleSlope,
    DoubleSlope,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoofSide {
    #[default]
    None,
    First,
    Second,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SnowInput {
    /// One of `ActionRules::snow_zones`.
    pub zone: ChoiceId,
    pub altitude: f64,
    pub exposure: SnowExposure,
    pub shape: RoofShape,
    pub slope_degrees: f64,
    pub thermal_coefficient: f64,
    pub prevent_sliding: bool,
}

/// The zone is that of the projects saved so far; a module that does not list it refuses it.
impl Default for SnowInput {
    fn default() -> Self {
        Self {
            zone: "ZoneII".into(),
            altitude: 0.0,
            exposure: Default::default(),
            shape: Default::default(),
            slope_degrees: 0.0,
            thermal_coefficient: 1.0,
            prevent_sliding: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindDirection {
    #[default]
    PositiveX,
    NegativeX,
    PositiveY,
    NegativeY,
}

/// Where a sloping roof surface stands with respect to the wind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindPitchZone {
    /// Wind across the ridge: a single pitch, or the windward one of two.
    Windward,
    /// Wind across the ridge: the leeward one of two pitches.
    Leeward,
    /// Wind along the ridge of a single pitch: windward strip and rest.
    SingleStrip,
    SingleRest,
    /// Wind along the ridge of two pitches: windward strip and rest.
    DoubleStrip,
    DoubleRest,
    /// Side pitch of a hip roof.
    HipSide,
}

/// Place of a pitch in a row of roofs side by side, by stretches counted from the windward one, from 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindPitchRow {
    #[default]
    Alone,
    /// Single pitches all the same way: one is a stretch.
    Sawtooth(u32),
    /// Two-pitch roofs: the first pitch alone, then a valley is a stretch.
    Gables(u32),
    /// Valleys from edge to edge: one is a stretch.
    Valleys(u32),
}

/// `degrees` is positive when the pitch rises downwind, or when two pitches meet in a ridge; negative in the opposite cases.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindPitch {
    pub zone: WindPitchZone,
    pub degrees: f64,
    pub row: WindPitchRow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindCanopyZone {
    /// The resultant on a single pitch is a quarter of its depth from the windward edge: the whole of it is on this half.
    SingleWindwardHalf,
    SingleLeewardHalf,
    DoubleWindward,
    DoubleLeeward,
}

/// Pitch of a roof without walls below. `degrees` is negative for a valley.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindCanopy {
    pub zone: WindCanopyZone,
    pub degrees: f64,
    /// Place of the valley in a row of them, from 1 at the nearer end.
    pub place: Option<u32>,
}

/// Pitches of a canopy pushed at the same time: all, or one of each couple.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindCanopyPitches {
    #[default]
    Both,
    Windward,
    Leeward,
}

/// Quarters of the development of a cylindrical vault with the wind across its generatrices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindVaultZone {
    Windward,
    /// The two in the middle.
    Middle,
    Leeward,
}

/// The height of the building is that of the crown.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindVault {
    pub zone: WindVaultZone,
    /// From the springings to the crown.
    pub rise: f64,
    pub span: f64,
}

/// Spherical roof on a circular plan. The height of the building is that of the crown.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindDome {
    /// Along the development in the direction of the wind: -1 at the windward edge, 0 at the crown, 1 at the leeward edge.
    pub place: f64,
    pub rise: f64,
    pub diameter: f64,
}

/// Wall of a building on a circular plan.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindRound {
    /// Angle in plan from the point that faces the wind, 0 to 180.
    pub degrees: f64,
    pub diameter: f64,
    /// Whole within a diameter from the ground.
    pub lower: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum WindSide {
    #[default]
    None,
    Windward,
    Leeward,
    /// Side face, parallel to the wind: suction and friction.
    Parallel,
    /// Strip of a flat roof along the windward edge.
    RoofWindward,
    /// Rest of a flat roof.
    Roof,
    Pitch(WindPitch),
    Canopy(WindCanopy),
    Vault(WindVault),
    Dome(WindDome),
    Round(WindRound),
}

impl WindSide {
    /// Part of the roof of a closed building.
    pub fn is_roof(self) -> bool {
        matches!(self, Self::RoofWindward | Self::Roof | Self::Pitch(_) | Self::Vault(_) | Self::Dome(_))
    }
}

/// Sign of the pressure where a roof can take both, which have both to be considered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindRoofPressure {
    #[default]
    Suction,
    Pressure,
}

/// Area of an outer face of the building and of the openings in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WindFace {
    pub area: f64,
    pub openings: f64,
}

/// Faces named by the axis they look along.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WindOpenings {
    pub negative_x: WindFace,
    pub positive_x: WindFace,
    pub negative_y: WindFace,
    pub positive_y: WindFace,
    pub roof: WindFace,
}

/// Building dimensions at zero are not given. A coefficient left out is taken from the code of practice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindInput {
    /// One of `ActionRules::wind_zones`.
    pub zone: ChoiceId,
    pub altitude: f64,
    /// One of `ActionRules::wind_terrains`.
    pub exposure: ChoiceId,
    pub height: f64,
    /// Plan dimension across the wind.
    pub width: f64,
    /// Plan dimension along the wind.
    pub depth: f64,
    /// 1 but near the top of isolated hills and slopes, where it comes from documented data.
    pub topographic_coefficient: f64,
    pub return_period: f64,
    pub dynamic_coefficient: f64,
    pub windward_pressure_coefficient: Option<f64>,
    pub leeward_pressure_coefficient: Option<f64>,
    pub side_pressure_coefficient: Option<f64>,
    pub roof_pressure: WindRoofPressure,
    /// Without them the internal pressure is left out, and the loading says so.
    pub openings: Option<WindOpenings>,
    /// Coefficient taken off the external one, positive when the inside pushes outwards.
    pub internal_pressure_coefficient: Option<f64>,
    /// Given for a roof without walls below: share of the section under it that is obstructed, from 0 to 1.
    pub canopy_blockage: Option<f64>,
    pub canopy_pitches: WindCanopyPitches,
    pub friction_coefficient: f64,
    pub direction: WindDirection,
}

/// The zone and the exposure are those of the projects saved so far; a module that does not list them refuses them.
impl Default for WindInput {
    fn default() -> Self {
        Self {
            zone: "Zone1".into(),
            altitude: 0.0,
            exposure: "III".into(),
            height: 0.0,
            width: 0.0,
            depth: 0.0,
            topographic_coefficient: 1.0,
            return_period: 50.0,
            dynamic_coefficient: 1.0,
            windward_pressure_coefficient: None,
            leeward_pressure_coefficient: None,
            side_pressure_coefficient: None,
            roof_pressure: Default::default(),
            openings: None,
            internal_pressure_coefficient: None,
            canopy_blockage: None,
            canopy_pitches: Default::default(),
            friction_coefficient: 0.0,
            direction: Default::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimberBeamScheme {
    #[default]
    SimplySupported,
    Cantilever,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimberLoadPattern {
    ConstantMoment,
    UniformLoad,
    MidspanPointLoad,
    FreeEndPointLoad,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimberLoadPosition {
    #[default]
    Centroid,
    CompressionEdge,
    TensionEdge,
}

/// The figures a code gives for the bracing of timber beams and columns.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimberBracingParameters {
    pub ks: f64,
    pub kf1: f64,
    pub kf2: f64,
    pub kf3: f64,
    /// Span in metres beyond which the load on the bracing is reduced.
    pub reference_span: f64,
    /// Span over the admitted deflection of the bracing.
    pub deflection_ratio: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimberBracingSystemCheck {
    pub span_factor: f64,
    pub equivalent_load: f64,
    pub deflection_limit: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimberBracingMaterial {
    #[default]
    Solid,
    GlulamOrLvl,
}

pub fn timber_bracing_system(span: f64, member_count: usize, mean_compression: f64, parameters: TimberBracingParameters) -> Answer<TimberBracingSystemCheck> {
    if !span.is_finite()
        || span <= 0.0
        || member_count == 0
        || !mean_compression.is_finite()
        || mean_compression < 0.0
        || [parameters.ks, parameters.kf1, parameters.kf2, parameters.kf3, parameters.reference_span, parameters.deflection_ratio]
            .into_iter()
            .any(|value| !value.is_finite() || value <= 0.0)
    {
        return Err(Refusal::invalid("timber bracing system"));
    }
    let span_factor = (parameters.reference_span / span).sqrt().min(1.0);
    Ok(TimberBracingSystemCheck {
        span_factor,
        equivalent_load: span_factor * member_count as f64 * mean_compression / (parameters.kf3 * span),
        deflection_limit: span / parameters.deflection_ratio,
    })
}

pub fn timber_intermediate_restraint_stiffness(mean_compression: f64, bay_length: f64, parameters: TimberBracingParameters) -> Answer<f64> {
    if !mean_compression.is_finite()
        || mean_compression < 0.0
        || !bay_length.is_finite()
        || bay_length <= 0.0
        || !parameters.ks.is_finite()
        || parameters.ks <= 0.0
    {
        return Err(Refusal::invalid("timber intermediate restraint"));
    }
    Ok(parameters.ks * mean_compression / bay_length)
}

pub fn timber_stabilizing_force(mean_compression: f64, material: TimberBracingMaterial, parameters: TimberBracingParameters) -> Answer<f64> {
    let factor = match material {
        TimberBracingMaterial::Solid => parameters.kf1,
        TimberBracingMaterial::GlulamOrLvl => parameters.kf2,
    };
    if !mean_compression.is_finite() || mean_compression < 0.0 || !factor.is_finite() || factor <= 0.0 {
        return Err(Refusal::invalid("timber stabilizing force"));
    }
    Ok(mean_compression / factor)
}

/// Owned: a module loaded at run time cannot lend its texts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormDescriptor {
    pub id: String,
    pub name: String,
    pub country: String,
    pub version: String,
    pub api_version: u32,
}

impl NormDescriptor {
    /// For a module written against this version of the API.
    pub fn new(id: &str, name: &str, country: &str, version: &str) -> Self {
        Self { id: id.into(), name: name.into(), country: country.into(), version: version.into(), api_version: NORM_API_VERSION }
    }
}

/// A code of practice: every subject it does not write answers with a refusal.
pub trait NormPlugin:
    ActionRules
    + CombinationRules
    + ExistingBuildingRules
    + SeismicRules
    + CapacityDesignRules
    + LateralForceRules
    + NonlinearRules
    + WindRoofRules
    + TimberRules
    + MasonryRules
    + CompositeRules
    + SlabRules
    + ConcreteRules
    + ConcreteMemberRules
    + DetailingRules
    + DurabilityRules
    + FoundationRules
    + SteelRules
    + SteelDesignRules
    + DeformationRules
    + MaterialRules
    + Send
    + Sync
{
    fn descriptor(&self) -> NormDescriptor;
}

#[derive(Clone, Default)]
pub struct NormRegistry {
    plugins: BTreeMap<String, Arc<dyn NormPlugin>>,
}

impl NormRegistry {
    pub fn register<P>(&mut self, plugin: P) -> Result<(), NormRegistryError>
    where
        P: NormPlugin + 'static,
    {
        self.register_arc(Arc::new(plugin))
    }

    pub fn register_arc(&mut self, plugin: Arc<dyn NormPlugin>) -> Result<(), NormRegistryError> {
        let descriptor = plugin.descriptor();
        if descriptor.api_version != NORM_API_VERSION {
            return Err(NormRegistryError::IncompatibleApi { id: descriptor.id, expected: NORM_API_VERSION, actual: descriptor.api_version });
        }
        if self.plugins.contains_key(&descriptor.id) {
            return Err(NormRegistryError::DuplicateNorm(descriptor.id));
        }
        self.plugins.insert(descriptor.id, plugin);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<Arc<dyn NormPlugin>> {
        self.plugins.get(id).cloned()
    }

    pub fn require(&self, id: &str) -> Result<Arc<dyn NormPlugin>, NormRegistryError> {
        self.get(id).ok_or_else(|| NormRegistryError::UnknownNorm(id.to_owned()))
    }

    pub fn descriptors(&self) -> Vec<NormDescriptor> {
        self.plugins.values().map(|plugin| plugin.descriptor()).collect()
    }

    pub fn len(&self) -> usize {
        self.plugins.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NormRegistryError {
    DuplicateNorm(String),
    UnknownNorm(String),
    IncompatibleApi { id: String, expected: u32, actual: u32 },
}

impl Display for NormRegistryError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateNorm(id) => write!(formatter, "normative plugin already registered: {id}"),
            Self::UnknownNorm(id) => write!(formatter, "normative plugin not registered: {id}"),
            Self::IncompatibleApi { id, expected, actual } => {
                write!(formatter, "normative plugin {id} uses API {actual}, expected {expected}")
            }
        }
    }
}

impl std::error::Error for NormRegistryError {}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestNorm {
        id: &'static str,
        api_version: u32,
    }

    impl NormPlugin for TestNorm {
        fn descriptor(&self) -> NormDescriptor {
            NormDescriptor { api_version: self.api_version, ..NormDescriptor::new(self.id, "Test", "XX", "1") }
        }
    }

    impl CombinationRules for TestNorm {
        fn combination_action(&self, case: usize, kind: ActionKind, psi: PsiFactors) -> Answer<CombinationAction> {
            Ok(CombinationAction::explicit(case, kind, psi, 1.4, 0.8))
        }
    }

    impl ActionRules for TestNorm {}
    impl ExistingBuildingRules for TestNorm {}
    impl SeismicRules for TestNorm {}
    impl NonlinearRules for TestNorm {}
    impl LateralForceRules for TestNorm {}
    impl WindRoofRules for TestNorm {}
    impl TimberRules for TestNorm {}
    impl FoundationRules for TestNorm {}
    impl MasonryRules for TestNorm {}
    impl CompositeRules for TestNorm {}
    impl SlabRules for TestNorm {}
    impl SteelRules for TestNorm {}
    impl SteelDesignRules for TestNorm {}
    impl DeformationRules for TestNorm {}
    impl MaterialRules for TestNorm {}
    impl CapacityDesignRules for TestNorm {}
    impl ConcreteRules for TestNorm {}
    impl ConcreteMemberRules for TestNorm {}
    impl DetailingRules for TestNorm {}
    impl DurabilityRules for TestNorm {}

    #[test]
    fn a_code_refuses_by_name_what_it_does_not_write() {
        let code = TestNorm { id: "test.one", api_version: NORM_API_VERSION };
        let subject = |refusal: Refusal| match refusal {
            Refusal::NotCovered { subject } => subject,
            other => panic!("{other}"),
        };
        assert_eq!(subject(code.use_category_factors(UseCategory::A).expect_err("silent")), "combination factors of the categories of use");
        assert_eq!(subject(code.existing_knowledge_factor(KnowledgeLevel::Lc1).expect_err("silent")), "confidence factor of an existing building");
        assert_eq!(subject(code.static_seismic_lambda(1.0, None, 3).expect_err("silent")), "lambda of the static seismic analysis");
        assert_eq!(subject(code.timber_bracing_parameters().expect_err("silent")), "bracing of timber members");
        assert_eq!(
            subject(code.timber_effective_length_ratio(TimberBeamScheme::Cantilever, TimberLoadPattern::UniformLoad).expect_err("silent")),
            "effective length of a timber beam"
        );
        assert!(!code.allows_custom_partial_factors());
    }

    /// Two answers cross a module boundary as text and come back the same.
    #[test]
    fn answers_survive_the_boundary() {
        let refusal = Refusal::OutOfRange { name: "slope".into(), value: 80.0, limits: [0.0, 75.0], clause: Clause::new("§1") };
        assert_eq!(refusal.to_string(), "slope = 80 outside 0–75 of §1");
        let answers: [Answer<Ruled<f64>>; 2] = [Ok(Ruled::new(0.1 + 0.2, "§2")), Err(refusal)];
        for answer in answers {
            let text = serde_json::to_string(&answer).expect("text");
            assert_eq!(serde_json::from_str::<Answer<Ruled<f64>>>(&text).expect("answer"), answer);
        }
    }

    #[test]
    fn registry_checks_identity_duplicates_and_api_version() {
        let mut registry = NormRegistry::default();
        assert!(registry.is_empty());
        registry.register(TestNorm { id: "test.one", api_version: NORM_API_VERSION }).expect("valid plugin");
        assert_eq!(registry.len(), 1);
        assert_eq!(registry.descriptors()[0].id, "test.one");
        assert_eq!(
            registry
                .require("test.one")
                .expect("registered plugin")
                .combination_action(2, ActionKind::Variable, PsiFactors::default())
                .map(|action| action.gamma_unfavourable),
            Ok(1.4)
        );
        assert_eq!(registry.register(TestNorm { id: "test.one", api_version: NORM_API_VERSION }), Err(NormRegistryError::DuplicateNorm("test.one".into())));
        assert_eq!(
            registry.register(TestNorm { id: "test.two", api_version: NORM_API_VERSION + 1 }),
            Err(NormRegistryError::IncompatibleApi { id: "test.two".into(), expected: NORM_API_VERSION, actual: NORM_API_VERSION + 1 })
        );
        assert!(matches!(registry.require("missing"), Err(NormRegistryError::UnknownNorm(id)) if id == "missing"));
    }
}
