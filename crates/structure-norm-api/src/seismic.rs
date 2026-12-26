// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The seismic action of a site, as data between a code of practice and the core. Accelerations are m/s², periods seconds.

use crate::{ChoiceId, SteelBracing};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeismicLimitState {
    /// SLO.
    Operational,
    /// SLD.
    Damage,
    /// SLV.
    LifeSafety,
    /// SLC, for the ductility of the nonlinear analyses.
    Collapse,
}

impl SeismicLimitState {
    /// The abbreviation of the standard.
    pub fn code(self) -> &'static str {
        match self {
            Self::Operational => "SLO",
            Self::Damage => "SLD",
            Self::LifeSafety => "SLV",
            Self::Collapse => "SLC",
        }
    }
}

/// What the drift of a storey must not damage: the infills, by the way they stand it, or the walls that carry the building.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DriftLimitKind {
    FragileRigid,
    DuctileRigid,
    DamageTolerant,
    OrdinaryMasonry,
    ReinforcedMasonry,
    ConfinedMasonry,
}

/// Importance of the building.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UsageClass {
    I,
    II,
    III,
    IV,
}

/// Greatest relative displacement of two floors over the height of the storey, and the limit state whose action gives it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DriftLimit {
    pub limit_state: SeismicLimitState,
    pub ratio: f64,
}

/// The site parameters of one limit state on rigid horizontal ground.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SiteHazard {
    /// Peak ground acceleration ag (m/s²).
    pub ag: f64,
    /// Maximum spectral amplification F0.
    pub f0: f64,
    /// Start of the constant-velocity branch on rigid ground, Tc* (s).
    pub tc_star: f64,
}

/// The shape of a spectrum.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpectrumShape {
    /// Of subsoil and topography together.
    pub soil_factor: f64,
    pub tb: f64,
    pub tc: f64,
    pub td: f64,
    /// The plateau before the damping or behaviour factor (m/s²).
    pub plateau: f64,
    /// The code gives no ordinates beyond it (s).
    pub longest_period: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum SpectrumKind {
    /// Elastic, with the viscous damping ratio (0.05 for 5 %).
    Elastic { damping_ratio: f64 },
    /// Design spectrum with behaviour factor q.
    Design { q: f64 },
}

/// The spectra that the analyses of one limit state read, along x, y and z.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LimitStateSpectra {
    pub kinds: [SpectrumKind; 3],
    /// Behaviour factor of each component.
    pub behaviour: [f64; 3],
    /// Of the elastic spectra of the nonlinear analyses.
    pub damping_ratio: f64,
}

/// Beyond these the vertical component of the earthquake is due.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct VerticalComponentLimits {
    /// Least ag for which it is considered at all (m/s²).
    pub ground_acceleration: f64,
    /// Of a nearly horizontal element (m).
    pub span: f64,
    pub cantilever: f64,
}

/// A component that is not structural, carried by a building.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentInput {
    /// Peak ground acceleration on the site over g: soil and topography included.
    pub ground_acceleration_ratio: f64,
    pub element_period: f64,
    pub building_period: f64,
    /// Of the centre of the component above the foundations; 0 on an isolated building.
    pub centre_height: f64,
    pub building_height: f64,
}

/// What the capacity design protects, whose resistance has to exceed that of what yields before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapacityProtected {
    ConcreteBeamShear,
    ConcreteColumnBending,
    ConcreteColumnShear,
    ConcreteJointShear,
    ConcreteWallShear,
    SteelColumnBending,
    /// Of a wall of reinforced masonry.
    MasonryWallShear,
}

/// The building that a pushover moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushoverBuilding {
    NewMasonry,
    ExistingMasonry,
    Other,
}

/// The fundamental mode along the forces of a pushover.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PushoverMode {
    pub building: PushoverBuilding,
    /// Its share of the total mass.
    pub mass: f64,
    pub period: f64,
    /// Start of the constant-velocity branch, TC (s).
    pub corner_period: f64,
}

/// The principal forces of a pushover.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrincipalForces {
    /// Accelerations in the shape of the fundamental mode.
    FundamentalMode,
    /// Those of the storeys in the linear dynamic analysis.
    StoreyForces,
    /// Those of the linear static analysis: accelerations that grow with the height.
    StaticForces,
}

/// The modes that a modal analysis has to keep, by shares of the total mass along a direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModalMass {
    /// Least sum of the modes kept.
    pub total: f64,
    /// No mode of this share or more can be left out; `None` where the sum is enough.
    pub mode: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecondOrderLevel {
    Neglected,
    /// The effects of the horizontal action are amplified.
    Amplified,
    Nonlinear,
    NotAdmitted,
}

/// What the ratio θ of the second-order moment of a storey asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SecondOrder {
    pub level: SecondOrderLevel,
    /// 1/(1 − θ), with θ no greater than the admitted one; 1 where it is neglected.
    pub amplification: f64,
}

/// The material that a project declares for its behaviour factor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeismicStructure {
    #[default]
    Concrete,
    Steel,
    Composite,
    Timber,
}

/// How the structure resists the earthquake.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeismicSystem {
    /// Frames, coupled walls, and frames with walls.
    #[default]
    Frames,
    UncoupledWalls,
    TorsionallyDeformable,
    InvertedPendulum,
    /// Of one storey, its columns fixed to the beams along both directions.
    FramedPendulum,
}

/// What αu/α1 goes by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeismicLayout {
    OneStoreyFrame,
    OneBayFrame,
    #[default]
    Frame,
    TwoUncoupledWalls,
    UncoupledWalls,
    CoupledWalls,
}

/// The behaviour factor that a project declares along a direction for a structure that is not of masonry.
#[derive(Clone, Debug, PartialEq)]
pub struct StructureBehaviour {
    pub structure: SeismicStructure,
    pub system: SeismicSystem,
    pub layout: SeismicLayout,
    pub ductility: ChoiceId,
    /// Layouts of the concentric bracings of steel, each once, and whether there are eccentric ones.
    pub bracings: Vec<SteelBracing>,
    pub eccentric: bool,
    pub regular_plan: bool,
    /// Without what follows and the regularity in elevation.
    pub q0: f64,
    /// αu/α1.
    pub overstrength_ratio: f64,
    /// kw; whether the walls govern the collapse, and their prevailing height over length.
    pub wall_factor: f64,
    pub walls: bool,
    pub wall_slenderness: f64,
}

/// What a code reads in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StructureBehaviourReading {
    /// The greatest αu/α1 without a nonlinear analysis.
    pub overstrength_ratio: f64,
    /// The data do not tell the type of structure: q0 is within the greatest of all.
    pub open: bool,
}

/// What a code asks of the members that carry weight alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SecondaryMembers {
    /// The greatest stiffness and strength under horizontal forces, over those of the other members.
    pub greatest_share: f64,
    /// The displacements that they follow, over those of the limit state of life safety.
    pub displacement_ratio: f64,
}
