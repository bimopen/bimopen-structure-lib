// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Model-driven verification reports from solved member forces in SI units.

use crate::deflection::{NoLine, elastic_bends, member_deflection};
use crate::due_checks::DueSection;
use crate::i18n::{tr, tr_dyn, trf};
use crate::masonry_reinforced::ReinforcedWall;
use crate::steel_pendulum::Building;
use crate::wrapping::{WrappedWeb, Wrapping};
use crate::{
    AnalysisError, AnalysisModel, LoadCombination, Member, MemberForces, MemberKind, RcMaterials, Results, Settings, SteelDemand, SteelMaterial,
    TimberCombinedDemand, TimberCombinedSection, TimberMaterial, TimberSectionShape, check_pile_axial_capacity, check_rc_seismic_axial, check_rc_shear,
    check_timber_combined, member_forces_at, member_forces_at_combined,
};
use bimopen_structure_norm_api::{Answer, CapacityProtected, Clause, NormPlugin, Refusal, SteelHingeModulus};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FoundationVerificationData {
    pub width: f64,
    pub length: f64,
    pub capacity_pressure: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PileVerificationData {
    pub base_capacity: f64,
    pub shaft_capacity: f64,
    pub self_weight: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FoundationSoilVerificationData {
    pub depth: f64,
    pub surcharge: f64,
    pub shape_factors: [f64; 3],
    pub settlement_limit: f64,
    pub time: f64,
    pub instantaneous_settlement: f64,
    pub differential_limit: f64,
    /// Friction angle between footing and ground, in radians; 0 leaves sliding unverified.
    pub base_friction_angle: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PileGeotechnicalVerificationData {
    pub diameter: f64,
    pub perimeter: f64,
    pub adhesion_factor: f64,
    pub horizontal_coefficient: f64,
    pub self_weight: f64,
    pub installation: crate::PileInstallation,
    /// Investigated verticals reaching below the pile tip; 0 is read as 1.
    pub investigated_verticals: u32,
    /// What the cap does to the head; without it a horizontal force stays unverified.
    pub head: Option<crate::PileHead>,
    /// Design plastic moment of the section of the pile, N·m; at 0 a horizontal force stays unverified.
    pub plastic_moment: f64,
    /// Of the ground across the pile, where the code does not say it.
    pub lateral_pressure: Option<crate::PilePressure>,
    /// What the other piles leave of the resistance across the axis, up to 1; 0 is not given.
    pub lateral_group: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MemberVerificationData {
    pub steel_shear_area: Option<f64>,
    pub foundation: Option<FoundationVerificationData>,
    pub foundation_soil: Option<FoundationSoilVerificationData>,
    pub pile: Option<PileVerificationData>,
    pub pile_geotechnical: Option<PileGeotechnicalVerificationData>,
    pub rc_stability: Option<crate::RcStabilityInput>,
    pub rc_hierarchy: bool,
    pub rc_torsion: Option<crate::RcTorsionReinforcement>,
    pub rc_longitudinal_clear_spacing: Option<f64>,
    pub rc_bent_bar_layout: Option<crate::RcBentBarLayout>,
    pub rc_diagonal: Option<crate::RcBeamDiagonalInput>,
    pub rc_diagonal_layout: Option<crate::RcBeamDiagonalBarLayout>,
    pub rc_cyclic_section: Option<crate::RcCyclicSection>,
    pub rc_cyclic_importance: crate::RcElementImportance,
    pub rc_cyclic_ductility: f64,
    pub rc_wall_kind: crate::RcWallKind,
    /// Compression the gravity loads of the seismic combination give, for weakly reinforced walls.
    pub rc_wall_gravity_compression: Option<f64>,
    pub rc_wall_redistribution: Option<crate::RcWallRedistributionInput>,
    pub rc_coupling_redistribution: Option<crate::RcCouplingBeamRedistributionInput>,
    pub rc_wall_ductility: Option<crate::RcWallDuctilityInput>,
    pub rc_wall_curvature: Option<crate::RcWallCurvatureInput>,
    pub rc_wall_confinement: Option<crate::RcWallConfinementInput>,
    /// Ties of a wall between its two meshes, a square metre; without them those of its stirrup legs.
    pub rc_wall_ties: Option<f64>,
    /// The thickest level bar of a wall, for the limit on its diameter; without it that of its stirrups.
    pub rc_wall_thickest_level_bar: Option<f64>,
    pub rc_confinement_geometry: Option<crate::RcConfinementGeometry>,
    pub rc_wall_compression: Option<crate::RcWallCompressionInput>,
    pub rc_sliding: Option<crate::RcSlidingInput>,
    pub rc_sliding_layout: Option<crate::RcSlidingBarLayout>,
    pub rc_joint_compression: Option<crate::RcJointCompressionInput>,
    pub rc_joint_tension: Option<crate::RcJointTensionInput>,
    pub rc_joint_tension_layout: Option<crate::RcJointStirrupLayout>,
    pub rc_joint_cracked: Option<crate::RcJointCrackedInput>,
    pub rc_joint_cracked_layout: Option<crate::RcJointStirrupLayout>,
    pub rc_joint_existing: Option<crate::RcJointExistingInput>,
    pub rc_joint_existing_layout: Option<crate::RcJointNormalBarLayout>,
    pub rc_punching: Option<crate::RcPunchingInput>,
    pub rc_punching_reinforcement: Option<crate::RcPunchingReinforcement>,
    pub rc_punching_layout: Option<crate::RcPunchingStirrupLayout>,
    pub rc_deformation: Option<crate::RcDeformationInput>,
    pub rc_service_materials: Option<crate::RcServiceMaterials>,
    pub rc_cracking: Option<crate::RcCrackingInput>,
    pub rc_environment: Option<crate::RcEnvironment>,
    pub rc_sensitivity: Option<crate::RcReinforcementSensitivity>,
    pub rc_bond: Option<crate::RcBondType>,
    pub rc_distribution: Option<crate::RcStrainDistribution>,
    /// The compressed edge of a steel or timber beam is held sideways, so that it cannot buckle laterally. Not said,
    /// that check is due and stays open when its data are missing.
    pub laterally_restrained: bool,
    pub steel_plastic_modulus_y: Option<f64>,
    pub steel_plastic_modulus_z: Option<f64>,
    pub steel_curve: Option<crate::SteelBucklingCurve>,
    pub steel_effective_length: Option<f64>,
    /// About the strong axis; without it the length and the curve above hold for both.
    pub steel_strong_axis_buckling: Option<crate::SteelAxisBuckling>,
    pub steel_role: crate::SteelMemberRole,
    pub steel_lateral_curve: Option<crate::SteelBucklingCurve>,
    pub steel_critical_moment: Option<f64>,
    pub steel_moment_diagram: Option<crate::SteelMomentDiagram>,
    pub steel_panel: Option<crate::SteelShearPanel>,
    pub steel_deflection: Option<crate::SteelDeflectionInput>,
    pub steel_ductility: Option<crate::SteelDuctilityInput>,
    pub steel_hierarchy: bool,
    pub steel_link: Option<crate::SteelLinkRotationInput>,
    pub steel_overstrength: Option<Vec<f64>>,
    /// At the start and at the end of the member: of a dissipative diagonal, of a beam with a column, of a column with its foundation.
    pub steel_joints: [Option<crate::SteelJoint>; 2],
    /// Of a link.
    pub steel_link_stiffeners: Option<crate::SteelLinkStiffeners>,
    pub timber_column_type: Option<crate::TimberColumnType>,
    pub timber_effective_lengths: Option<[f64; 2]>,
    pub timber_beam_effective_length: Option<f64>,
    pub timber_length_inference: Option<crate::TimberLengthInferenceOptions>,
    pub timber_size_factor: bool,
    pub timber_serviceability: Option<crate::TimberServiceabilityInput>,
    pub masonry_concentrated: Option<crate::MasonryConcentratedLoad>,
    pub masonry_coupling: bool,
    /// Of a coupling beam.
    pub masonry_spandrel: Option<crate::MasonrySpandrelData>,
    /// Of an existing masonry.
    pub masonry_state: Option<crate::MasonryStateData>,
    /// The bars of a new masonry, for the hinges of a pushover and the checks of an earthquake.
    pub masonry_reinforcement: Option<crate::MasonryReinforcementData>,
    /// The column inside the member, which has the section, the material and the bars of a jacket of reinforced concrete round it.
    pub concrete_jacket: Option<crate::ConcreteJacketData>,
    /// It carries weight alone: the earthquake is of the other members.
    pub secondary: bool,
}

impl MemberVerificationData {
    /// A member that carries weight alone has the details of the secondary ones.
    pub fn importance(&self) -> crate::RcElementImportance {
        if self.secondary { crate::RcElementImportance::Secondary } else { self.rc_cyclic_importance }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerificationLimitState {
    #[default]
    Ultimate,
    Service,
    ServiceRare,
    ServiceFrequent,
    ServiceQuasiPermanent,
    /// SLO: the drift of the usage classes III and IV.
    Operational,
    Damage,
    Seismic,
    /// SLC: the ductility of the nonlinear models.
    Collapse,
}

impl VerificationLimitState {
    fn seismic(self) -> Option<crate::SeismicLimitState> {
        match self {
            Self::Operational => Some(crate::SeismicLimitState::Operational),
            Self::Damage => Some(crate::SeismicLimitState::Damage),
            Self::Seismic => Some(crate::SeismicLimitState::LifeSafety),
            Self::Collapse => Some(crate::SeismicLimitState::Collapse),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ultimate => tr("SLU"),
            Self::Service => tr("SLE"),
            Self::ServiceRare => tr("SLE rara"),
            Self::ServiceFrequent => tr("SLE frequente"),
            Self::ServiceQuasiPermanent => tr("SLE quasi permanente"),
            Self::Operational => tr("SLO"),
            Self::Damage => tr("SLD"),
            Self::Seismic => tr("SLV"),
            Self::Collapse => tr("SLC"),
        }
    }

    pub fn is_service(self) -> bool {
        matches!(self, Self::Service | Self::ServiceRare | Self::ServiceFrequent | Self::ServiceQuasiPermanent)
    }

    fn is_seismic(self) -> bool {
        matches!(self, Self::Operational | Self::Damage | Self::Seismic | Self::Collapse)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerificationCase {
    LoadCase(usize),
    Combination(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerificationFamily {
    ReinforcedConcrete,
    Steel,
    Timber,
    Masonry,
    Foundation,
    Global,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerificationKind {
    RcFlexure,
    RcShear,
    RcSeismicAxial,
    RcWallShear,
    SteelElastic,
    TimberCombined,
    MasonryResistance,
    FoundationBearing,
    PileAxial,
    RcTorsion,
    RcShearTorsion,
    RcStability,
    RcHierarchy,
    RcBeamDiagonal,
    RcCyclicShear,
    RcWallRedistribution,
    RcCouplingRedistribution,
    RcWallDuctility,
    RcWallCurvature,
    RcWallConfinement,
    RcWallCompression,
    RcSliding,
    RcJointCompression,
    RcJointTension,
    RcJointCracked,
    RcJointExisting,
    RcPunching,
    RcPunchingFace,
    RcPunchingReinforced,
    RcDeformation,
    RcService,
    RcCracking,
    RcDetailing,
    RcConfinementDuctility,
    SteelPlastic,
    SteelStability,
    SteelBeamColumn,
    SteelSlenderness,
    SteelLateralTorsional,
    SteelShearPanel,
    SteelDeflection,
    SteelDuctility,
    SteelHierarchy,
    SteelLinkRotation,
    SteelLinkHomogeneity,
    /// Beams and columns of a braced frame when its diagonals yield.
    SteelBracedFrame,
    SteelBraceHomogeneity,
    /// Whether the diagonals of the model are those that the code lets work.
    SteelBraceAnalysis,
    SteelChevronBeam,
    SteelBraceJoint,
    /// Hinges at the ends of the beams of a moment-resisting frame.
    SteelFrameBeam,
    SteelFrameColumn,
    SteelBeamJoint,
    SteelNodePanel,
    SteelColumnBase,
    SteelPendulum,
    /// Of a link of an eccentric bracing.
    SteelLinkResistance,
    SteelLinkStiffeners,
    /// Of the plates of a link before its section is plastic.
    SteelLinkBuckling,
    SteelLinkJoint,
    /// The members around the links.
    SteelLinkFrame,
    JointBolts,
    TimberShearTorsion,
    TimberColumnStability,
    TimberBeamStability,
    TimberStability,
    TimberServiceability,
    MasonryFlexural,
    MasonryInPlane,
    MasonryAcross,
    MasonryConcentrated,
    MasonryCoupling,
    FoundationPressure,
    FoundationEffective,
    FoundationTrinomial,
    FoundationSettlement,
    FoundationDifferential,
    FoundationSliding,
    FoundationOverturning,
    PileBaseGeotechnical,
    PileShaftGeotechnical,
    GlobalDrift,
    Durability,
    SeismicAnalysis,
    PileLateral,
    /// Bars of a reinforced masonry.
    MasonryDetailing,
}

impl VerificationKind {
    pub fn family(self) -> VerificationFamily {
        match self {
            Self::RcFlexure
            | Self::RcShear
            | Self::RcSeismicAxial
            | Self::RcWallShear
            | Self::RcTorsion
            | Self::RcShearTorsion
            | Self::RcStability
            | Self::RcHierarchy
            | Self::RcBeamDiagonal
            | Self::RcCyclicShear
            | Self::RcWallRedistribution
            | Self::RcCouplingRedistribution
            | Self::RcWallDuctility
            | Self::RcWallCurvature
            | Self::RcWallConfinement
            | Self::RcWallCompression
            | Self::RcSliding
            | Self::RcJointCompression
            | Self::RcJointTension
            | Self::RcJointCracked
            | Self::RcJointExisting
            | Self::RcPunching
            | Self::RcPunchingFace
            | Self::RcPunchingReinforced
            | Self::RcDeformation
            | Self::RcService
            | Self::RcCracking
            | Self::RcDetailing
            | Self::RcConfinementDuctility => VerificationFamily::ReinforcedConcrete,
            Self::SteelElastic
            | Self::SteelPlastic
            | Self::SteelStability
            | Self::SteelBeamColumn
            | Self::SteelSlenderness
            | Self::SteelLateralTorsional
            | Self::SteelShearPanel
            | Self::SteelDeflection
            | Self::SteelDuctility
            | Self::SteelHierarchy
            | Self::SteelLinkRotation
            | Self::SteelLinkHomogeneity
            | Self::SteelBracedFrame
            | Self::SteelBraceHomogeneity
            | Self::SteelBraceAnalysis
            | Self::SteelChevronBeam
            | Self::SteelBraceJoint
            | Self::SteelFrameBeam
            | Self::SteelFrameColumn
            | Self::SteelBeamJoint
            | Self::SteelNodePanel
            | Self::SteelColumnBase
            | Self::SteelPendulum
            | Self::SteelLinkResistance
            | Self::SteelLinkStiffeners
            | Self::SteelLinkBuckling
            | Self::SteelLinkJoint
            | Self::SteelLinkFrame
            | Self::JointBolts => VerificationFamily::Steel,
            Self::TimberCombined
            | Self::TimberShearTorsion
            | Self::TimberColumnStability
            | Self::TimberBeamStability
            | Self::TimberStability
            | Self::TimberServiceability => VerificationFamily::Timber,
            Self::MasonryResistance
            | Self::MasonryFlexural
            | Self::MasonryInPlane
            | Self::MasonryAcross
            | Self::MasonryConcentrated
            | Self::MasonryDetailing
            | Self::MasonryCoupling => VerificationFamily::Masonry,
            Self::FoundationBearing
            | Self::PileAxial
            | Self::PileLateral
            | Self::FoundationPressure
            | Self::FoundationEffective
            | Self::FoundationTrinomial
            | Self::FoundationSettlement
            | Self::FoundationDifferential
            | Self::FoundationSliding
            | Self::FoundationOverturning
            | Self::PileBaseGeotechnical
            | Self::PileShaftGeotechnical => VerificationFamily::Foundation,
            Self::GlobalDrift | Self::Durability | Self::SeismicAnalysis => VerificationFamily::Global,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::RcFlexure => tr("Pressoflessione c.a."),
            Self::RcShear => tr("Taglio c.a."),
            Self::RcSeismicAxial => tr("Compressione sismica c.a."),
            Self::RcWallShear => tr("Taglio parete"),
            Self::SteelElastic => tr("Resistenza elastica acciaio"),
            Self::TimberCombined => tr("Azioni combinate legno"),
            Self::MasonryResistance => tr("Resistenza muratura"),
            Self::FoundationBearing => tr("Portanza fondazione"),
            Self::PileAxial => tr("Capacità assiale palo"),
            Self::PileLateral => tr("Capacità orizzontale palo"),
            Self::RcTorsion => tr("Torsione c.a."),
            Self::RcShearTorsion => tr("Taglio e torsione c.a."),
            Self::RcStability => tr("Stabilità c.a."),
            Self::RcHierarchy => tr("Gerarchia c.a."),
            Self::RcBeamDiagonal => tr("Diagonali cicliche c.a."),
            Self::RcCyclicShear => tr("Taglio ciclico c.a."),
            Self::RcWallRedistribution => tr("Ridistribuzione parete"),
            Self::RcCouplingRedistribution => tr("Ridistribuzione trave di accoppiamento"),
            Self::RcWallDuctility => tr("Duttilità parete"),
            Self::RcWallCurvature => tr("Curvatura parete"),
            Self::RcWallConfinement => tr("Confinamento parete"),
            Self::RcWallCompression => tr("Taglio-compressione parete"),
            Self::RcSliding => tr("Scorrimento parete"),
            Self::RcJointCompression => tr("Compressione nodo"),
            Self::RcJointTension => tr("Trazione nodo"),
            Self::RcJointCracked => tr("Nodo fessurato"),
            Self::RcJointExisting => tr("Nodo esistente"),
            Self::RcPunching => tr("Punzonamento"),
            Self::RcPunchingFace => tr("Punzonamento faccia colonna"),
            Self::RcPunchingReinforced => tr("Punzonamento con staffe"),
            Self::RcDeformation => tr("Deformabilità c.a."),
            Self::RcService => tr("Tensioni in esercizio c.a."),
            Self::RcCracking => tr("Fessurazione c.a."),
            Self::RcDetailing => tr("Dettagli di armatura c.a."),
            Self::RcConfinementDuctility => tr("Confinamento al posto della duttilità c.a."),
            Self::SteelPlastic => tr("Resistenza plastica acciaio"),
            Self::SteelStability => tr("Stabilità acciaio"),
            Self::SteelBeamColumn => tr("Stabilità a pressoflessione acciaio"),
            Self::SteelSlenderness => tr("Snellezza acciaio"),
            Self::SteelLateralTorsional => tr("Svergolamento acciaio"),
            Self::SteelShearPanel => tr("Pannello a taglio acciaio"),
            Self::SteelDeflection => tr("Deformabilità acciaio"),
            Self::SteelDuctility => tr("Duttilità acciaio"),
            Self::SteelHierarchy => tr("Gerarchia acciaio"),
            Self::SteelLinkRotation => tr("Rotazione link acciaio"),
            Self::SteelLinkHomogeneity => tr("Omogeneità link acciaio"),
            Self::SteelBracedFrame => tr("Travi e colonne dei telai controventati"),
            Self::SteelBraceHomogeneity => tr("Omogeneità delle diagonali"),
            Self::SteelBraceAnalysis => tr("Diagonali nell'analisi"),
            Self::SteelChevronBeam => tr("Travi dei controventi a V"),
            Self::SteelBraceJoint => tr("Collegamenti delle diagonali"),
            Self::SteelFrameBeam => tr("Travi dei telai in acciaio"),
            Self::SteelFrameColumn => tr("Colonne dei telai in acciaio"),
            Self::SteelBeamJoint => tr("Collegamenti trave-colonna in acciaio"),
            Self::SteelNodePanel => tr("Pannelli d'anima dei nodi in acciaio"),
            Self::SteelColumnBase => tr("Collegamenti colonna-fondazione in acciaio"),
            Self::SteelPendulum => tr("Pendoli inversi in acciaio"),
            Self::SteelLinkResistance => tr("Resistenza dei link in acciaio"),
            Self::SteelLinkStiffeners => tr("Irrigidimenti dei link in acciaio"),
            Self::SteelLinkBuckling => tr("Instabilità locale dei link in acciaio"),
            Self::SteelLinkJoint => tr("Collegamenti dei link in acciaio"),
            Self::SteelLinkFrame => tr("Membrature dei controventi eccentrici"),
            Self::JointBolts => tr("Posizione dei mezzi di unione"),
            Self::TimberShearTorsion => tr("Taglio e torsione legno"),
            Self::TimberColumnStability => tr("Stabilità colonna legno"),
            Self::TimberBeamStability => tr("Stabilità trave legno"),
            Self::TimberStability => tr("Stabilità a pressoflessione legno"),
            Self::TimberServiceability => tr("Deformabilità legno"),
            Self::MasonryFlexural => tr("Pressoflessione muratura"),
            Self::MasonryInPlane => tr("Azioni nel piano muratura"),
            Self::MasonryAcross => tr("Parete rinforzata fuori piano"),
            Self::MasonryConcentrated => tr("Carico concentrato muratura"),
            Self::MasonryCoupling => tr("Trave di accoppiamento muratura"),
            Self::MasonryDetailing => tr("Dettagli di armatura della muratura"),
            Self::FoundationPressure => tr("Pressioni di contatto"),
            Self::FoundationEffective => tr("Area efficace fondazione"),
            Self::FoundationTrinomial => tr("Trinomio portanza"),
            Self::FoundationSettlement => tr("Cedimento fondazione"),
            Self::FoundationDifferential => tr("Cedimento differenziale"),
            Self::FoundationSliding => tr("Scorrimento fondazione"),
            Self::FoundationOverturning => tr("Ribaltamento fondazione"),
            Self::PileBaseGeotechnical => tr("Resistenza di punta palo"),
            Self::PileShaftGeotechnical => tr("Resistenza laterale palo"),
            Self::GlobalDrift => tr("Spostamento di interpiano"),
            Self::Durability => tr("Durabilità"),
            Self::SeismicAnalysis => tr("Analisi sismica"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VerificationValue {
    pub label: String,
    #[serde(with = "crate::cache::nonfinite_f64")]
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VerificationEntry {
    pub member: usize,
    pub node: Option<usize>,
    /// The shell checked; the entry is then of no member.
    pub shell: Option<usize>,
    pub case: VerificationCase,
    pub limit_state: VerificationLimitState,
    pub station: f64,
    pub kind: VerificationKind,
    #[serde(with = "crate::cache::nonfinite_f64")]
    pub utilization: f64,
    pub satisfied: bool,
    pub formula: String,
    pub values: Vec<VerificationValue>,
}

/// Why a check could not be run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum UnverifiedReason {
    /// The data of the section do not describe its shape, or contradict its area and inertias.
    UnknownShape,
    /// The shape is known and this check is not written for it.
    ShapeNotCovered,
    /// A plate of the steel section is in class 4 and its effective section is not available.
    SlenderSection,
    /// A datum the check needs has not been given.
    MissingData,
    /// What the seismic analysis could not cover.
    Seismic(crate::SeismicIssue),
    /// The wall is not vertical, or goes on in two walls that cannot be told apart.
    WallNotFollowed,
    /// The confinement does not replace the curvature-ductility check, which is then due.
    DuctilityCheckDue,
    /// The check stopped on the data of the element: its name and what is wrong.
    Refused { message: String },
}

impl UnverifiedReason {
    /// What stopped a check, under the name of its element: an error of a check knows the kind of datum and not whose it is.
    pub(crate) fn refused(element: &str, error: &AnalysisError) -> Self {
        let message = match error {
            AnalysisError::MissingVerificationData { .. } => error.message(),
            AnalysisError::Norm { .. } | AnalysisError::BendingNotFound => format!("{element}: {}", error.message()),
            _ => trf("{element}: dati non validi per la verifica", &[("element", &element)]),
        };
        Self::Refused { message }
    }

    pub fn message(&self) -> String {
        match self {
            Self::UnknownShape => tr("La forma della sezione non è descritta dai dati").to_string(),
            Self::ShapeNotCovered => tr("Verifica non disponibile per questa forma di sezione").to_string(),
            Self::SlenderSection => tr("Sezione di classe 4 senza sezione efficace").to_string(),
            Self::MissingData => tr("Manca un dato necessario alla verifica").to_string(),
            Self::Seismic(issue) => issue.message(),
            Self::WallNotFollowed => tr("La parete non si può seguire dalla base alla sommità").to_string(),
            Self::DuctilityCheckDue => tr("Il confinamento non basta: serve la verifica di duttilità in curvatura").to_string(),
            Self::Refused { message } => message.clone(),
        }
    }
}

/// A check that was due and could not be run: neither passed nor failed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UnverifiedCheck {
    pub member: Option<usize>,
    pub node: Option<usize>,
    pub case: VerificationCase,
    pub limit_state: VerificationLimitState,
    pub kind: VerificationKind,
    pub reason: UnverifiedReason,
    pub shell: Option<usize>,
}

/// What a reader of the report has to know of checks that ran: it changes none of them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VerificationNote {
    pub member: Option<usize>,
    pub shell: Option<usize>,
    pub case: VerificationCase,
    pub limit_state: VerificationLimitState,
    pub kind: VerificationKind,
    /// Of the notes with a ratio the report keeps the worst of an element.
    #[serde(with = "crate::cache::option_nonfinite_f64")]
    pub utilization: Option<f64>,
    pub message: String,
    /// The checks that its forces make due and its data do not ask for: one note for the whole element.
    pub not_asked: Vec<VerificationKind>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VerificationReport {
    pub entries: Vec<VerificationEntry>,
    /// Checks that were due and could not be run, once per element, case and kind.
    pub not_verified: Vec<UnverifiedCheck>,
    pub notes: Vec<VerificationNote>,
}

impl VerificationReport {
    /// Every check that was due ran and passed.
    pub fn satisfied(&self) -> bool {
        self.not_verified.is_empty() && self.entries.iter().all(|entry| entry.satisfied)
    }

    pub(crate) fn cannot_verify(
        &mut self,
        member: usize,
        case: VerificationCase,
        limit_state: VerificationLimitState,
        kind: VerificationKind,
        reason: UnverifiedReason,
    ) {
        let check = UnverifiedCheck { member: Some(member), node: None, case, limit_state, kind, reason, shell: None };
        if !self.not_verified.contains(&check) {
            self.not_verified.push(check);
        }
    }

    /// A check on which the code of practice is silent, or whose data are missing or not valid, is not verified, and the ones
    /// after it go on; an error of the model stops them.
    pub(crate) fn answered<T>(
        &mut self,
        (member, node, element): (Option<usize>, Option<usize>, &str),
        case: VerificationCase,
        limit_state: VerificationLimitState,
        kind: VerificationKind,
        answer: Result<T, AnalysisError>,
    ) -> Result<Option<T>, AnalysisError> {
        match answer {
            Err(error) if error.is_of_a_check() => {
                let reason = UnverifiedReason::refused(element, &error);
                let check = UnverifiedCheck { member, node, case, limit_state, kind, reason, shell: None };
                if !self.not_verified.contains(&check) {
                    self.not_verified.push(check);
                }
                Ok(None)
            }
            answer => answer.map(Some),
        }
    }

    /// Adds the checks of another part of the model.
    pub(crate) fn extend_with(&mut self, other: Self) {
        self.entries.extend(other.entries);
        self.not_verified.extend(other.not_verified);
        other.notes.into_iter().for_each(|note| self.note(note));
    }

    /// Adds a line for the reader: of those with a ratio the worst of the element stays, the others are not repeated.
    /// Those not asked for go on with the note that names them already.
    pub(crate) fn note(&mut self, note: VerificationNote) {
        let names = |kept: &&mut VerificationNote| !kept.not_asked.is_empty() && (kept.member, kept.shell) == (note.member, note.shell);
        if !note.not_asked.is_empty()
            && let Some(kept) = self.notes.iter_mut().find(names)
        {
            for kind in note.not_asked {
                if !kept.not_asked.contains(&kind) {
                    kept.not_asked.push(kind);
                    kept.message = format!("{}, {}", kept.message, kind.label());
                }
            }
            return;
        }
        let place = |note: &VerificationNote| (note.member, note.shell, note.limit_state, note.kind);
        let same = |kept: &&mut VerificationNote| {
            place(kept) == place(&note) && if note.utilization.is_some() { kept.utilization.is_some() } else { kept.message == note.message }
        };
        match self.notes.iter_mut().find(same) {
            Some(kept) if note.utilization > kept.utilization => *kept = note,
            Some(_) => {}
            None => self.notes.push(note),
        }
    }

    pub fn governing(&self, member: usize) -> Option<&VerificationEntry> {
        self.entries.iter().filter(|entry| entry.member == member).max_by(|a, b| a.utilization.total_cmp(&b.utilization))
    }

    pub fn member_utilization(&self, member: usize) -> Option<f64> {
        self.governing(member).map(|entry| entry.utilization)
    }
}

pub fn verify(model: &AnalysisModel, results: &Results, settings: &Settings, norm: &dyn NormPlugin) -> Result<VerificationReport, AnalysisError> {
    if settings.load_case != results.case {
        return Err(AnalysisError::InvalidLoadCase { case: settings.load_case });
    }
    let case = VerificationCase::LoadCase(results.case);
    if let Some(counted) = crate::secondary::counted(model, case) {
        let mut report = verify(&counted, results, settings, norm)?;
        crate::secondary::say_counted(case, &mut report);
        return Ok(report);
    }
    let forces = |member: usize, station: f64| member_forces_at(model, results, member, station);
    // A case at the limit state of life safety is the earthquake alone.
    let demands = match limit_state_for(model, case) {
        VerificationLimitState::Seismic => {
            let own = |(): (), member: usize, station: f64| forces(member, station);
            Some(crate::steel_bracing::steel_demands(model, [()].into_iter(), own, own, norm)?)
        }
        _ => None,
    };
    let seismic = demands.as_ref().map(|demands| crate::steel_bracing::SeismicShare {
        part: &forces,
        hinged: &|_, _| Ok(false),
        demands,
        building: Building::of_project(model, &[], norm),
    });
    let mut report = verify_with(model, case, &results.reactions, &results.displacements, None, seismic.as_ref(), forces, norm)?;
    crate::shell_report::verify_shells(model, case, &results.shells, &mut report, norm);
    crate::behaviour::check_behaviour(model, crate::behaviour::told_confined(model), case, &mut report, norm)?;
    Ok(report)
}

pub fn verify_combination(
    model: &AnalysisModel,
    combination: &LoadCombination,
    combination_index: usize,
    solved: &[(usize, Results)],
    norm: &dyn NormPlugin,
) -> Result<VerificationReport, AnalysisError> {
    combination.check_exclusive(model)?;
    let case = VerificationCase::Combination(combination_index);
    if let Some(counted) = crate::secondary::counted(model, case) {
        let mut report = verify_combination(&counted, combination, combination_index, solved, norm)?;
        crate::secondary::say_counted(case, &mut report);
        return Ok(report);
    }
    let combined = crate::combine_results(combination, solved)?;
    let shaken = crate::steel_bracing::seismic_terms(combination, |case| crate::steel_bracing::is_seismic_case(model, case));
    let still = crate::steel_bracing::seismic_terms(combination, |case| !crate::steel_bracing::is_seismic_case(model, case)).terms;
    let part = |member: usize, station: f64| member_forces_at_combined(model, &shaken, solved, member, station);
    let demands = match limit_state_for(model, case) {
        VerificationLimitState::Seismic if !shaken.terms.is_empty() => Some(crate::steel_bracing::project_demands(model, solved, norm)?),
        _ => None,
    };
    let seismic = demands.as_ref().map(|demands| crate::steel_bracing::SeismicShare {
        part: &part,
        hinged: &|_, _| Ok(false),
        demands,
        building: Building::of_project(model, &still, norm),
    });
    let mut report = verify_with(
        model,
        case,
        &combined.reactions,
        &combined.displacements,
        None,
        seismic.as_ref(),
        |member, station| member_forces_at_combined(model, combination, solved, member, station),
        norm,
    )?;
    crate::shell_report::verify_shells(model, case, &combined.shells, &mut report, norm);
    crate::behaviour::check_behaviour(model, crate::behaviour::told_confined(model), case, &mut report, norm)?;
    Ok(report)
}

pub(crate) fn verify_with<F>(
    model: &AnalysisModel,
    case: VerificationCase,
    reactions: &[[f64; 6]],
    displacements: &[[f64; 6]],
    // Rotations of the links, when they are not those of the displacements.
    rotations: Option<&[f64]>,
    // What the earthquake does in the forces, where the analysis tells it.
    seismic: Option<&crate::steel_bracing::SeismicShare>,
    mut forces_at: F,
    norm: &dyn NormPlugin,
) -> Result<VerificationReport, AnalysisError>
where
    F: FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
{
    let limit_state = limit_state_for(model, case);
    let mut report = VerificationReport::default();
    if let Some(state) = limit_state.seismic().filter(|_| strength_due(model, limit_state, norm).is_err()) {
        let reason = UnverifiedReason::Seismic(crate::SeismicIssue::StrengthNotGiven(state));
        let kind = VerificationKind::SeismicAnalysis;
        report.not_verified.push(UnverifiedCheck { member: None, node: None, case, limit_state, kind, reason, shell: None });
    }
    let links_computed =
        limit_state == VerificationLimitState::Seismic && seismic.is_some_and(|seismic| crate::steel_eccentric::links_yield(model, seismic, norm));
    let rotation_of = |index: usize| {
        if let Some(given) = rotations {
            return Ok([given[index]; 2]);
        }
        let member = &model.members[index];
        let refused = |refusal: bimopen_structure_norm_api::Refusal| UnverifiedReason::refused(&member.name, &refusal.into());
        let ductility = crate::seismic_verification::link_ductility(model, limit_state, norm).map_err(refused)?;
        let [least, greatest] = ductility.ok_or(UnverifiedReason::MissingData)?;
        let analysed = link_rotation(model, member, displacements, crate::steel_bracing::length_of(model, index));
        // Outside the earthquake the analysis gives the displacements themselves.
        let demand = |factor: f64| if factor == 1.0 { Ok(analysed) } else { norm.steel_link_rotation_demand(analysed, factor) };
        Ok([demand(least).map_err(refused)?, demand(greatest).map_err(refused)?])
    };
    let ends = (0..model.members.len())
        .map(|index| {
            let member = &model.members[index];
            let length = (model.nodes[member.end].position - model.nodes[member.start].position).len();
            if !length.is_finite() || length <= 0.0 {
                return Err(AnalysisError::ZeroLength { member: index });
            }
            Ok([forces_at(index, 0.0)?, forces_at(index, length)?])
        })
        .collect::<Result<Vec<_>, _>>()?;
    for (member_index, member) in model.members.iter().enumerate() {
        let length = (model.nodes[member.end].position - model.nodes[member.start].position).len();
        if !length.is_finite() || length <= 0.0 {
            return Err(AnalysisError::ZeroLength { member: member_index });
        }
        // The capacity design of walls is of the dissipative structures at the SLV: elsewhere a wall has its ordinary capacity.
        let dissipative = limit_state == VerificationLimitState::Seismic && !model.project.non_dissipative;
        let wall = if dissipative && !crate::secondary::is_secondary(model, member_index) {
            crate::rc_wall_report::wall_demand(model, member_index, &mut forces_at, norm)
        } else {
            Ok(None)
        }
        .unwrap_or_else(|error| Some(Err(UnverifiedReason::refused(&member.name, &error))));
        // An error stops the check it comes from and stays in the report: the others go on.
        let set_aside = |report: &mut VerificationReport, kind, outcome: Result<(), AnalysisError>| {
            if let Err(error) = outcome {
                report.cannot_verify(member_index, case, limit_state, kind, UnverifiedReason::refused(&member.name, &error));
            }
        };
        let material = model.project.material_data.get(&member.material).map(|data| data.kind);
        let resistance = resistance_kind(material, limit_state);
        let end_moments = ends[member_index].map(dominant_moment);
        let station_shears = control_stations(model, member_index, length)
            .into_iter()
            .map(|station| forces_at(member_index, station).map(dominant_shear))
            .collect::<Result<Vec<_>, _>>()?;
        let outcome = verify_deflection(model, member_index, case, limit_state, displacements, &mut forces_at, &mut report, norm);
        let deflection = match material {
            Some(crate::MaterialKind::Steel) => VerificationKind::SteelDeflection,
            Some(crate::MaterialKind::Timber) => VerificationKind::TimberServiceability,
            _ => VerificationKind::RcDeformation,
        };
        set_aside(&mut report, deflection, outcome);
        let outcome = crate::member_stability_report::verify_steel_member(model, member_index, case, limit_state, &mut forces_at, &mut report, norm);
        if outcome.is_err() {
            let design = model.member_verification.get(&member_index);
            let missed = [
                (!design.is_some_and(|design| design.laterally_restrained), VerificationKind::SteelLateralTorsional),
                (design.is_some_and(|design| design.steel_effective_length.is_some()), VerificationKind::SteelSlenderness),
            ];
            for (_, kind) in missed.into_iter().filter(|(due, _)| *due) {
                set_aside(&mut report, kind, outcome.clone());
            }
        }
        set_aside(&mut report, VerificationKind::SteelBeamColumn, outcome);
        for station in control_stations(model, member_index, length) {
            let forces = forces_at(member_index, station)?;
            let rotation_demand = rotation_of(member_index);
            let first = report.entries.len();
            let outcome = match material {
                Some(crate::MaterialKind::ReinforcedConcrete) => {
                    verify_rc(model, member_index, member, case, limit_state, station, forces, wall.as_ref(), station_shears.clone(), &ends, &mut report, norm)
                }
                Some(crate::MaterialKind::Steel) => verify_steel(
                    model,
                    member_index,
                    member,
                    case,
                    limit_state,
                    station,
                    forces,
                    end_moments,
                    &ends,
                    rotation_demand,
                    links_computed,
                    &mut report,
                    norm,
                )
                .map_err(NoLine::from),
                Some(crate::MaterialKind::Timber) => {
                    verify_timber(model, member_index, case, limit_state, station, forces, &mut report, norm).map_err(NoLine::from)
                }
                Some(crate::MaterialKind::Masonry) => {
                    let mut beside = |station| forces_at(member_index, station);
                    verify_masonry(model, member_index, member, case, limit_state, station, length, forces, &mut beside, &mut report, norm)
                }
                // A generic material is declared without strengths.
                Some(crate::MaterialKind::Generic) => Ok(()),
                Some(crate::MaterialKind::Fibre | crate::MaterialKind::Frcm | crate::MaterialKind::Frc) | None => {
                    let message = trf("{element}: nessuna verifica per il suo materiale", &[("element", &member.name)]);
                    report.cannot_verify(member_index, case, limit_state, resistance, UnverifiedReason::Refused { message });
                    Ok(())
                }
            };
            if limit_state.is_service() || !stiffness_only(model, limit_state, norm) {
                let section = DueSection {
                    model,
                    member: member_index,
                    case,
                    limit_state,
                    station,
                    ends: [station == 0.0, station == length],
                    forces,
                    end_forces: &ends,
                    shears: &station_shears,
                    wall: wall.as_ref(),
                    links_computed,
                };
                section.close(first, outcome, &mut report);
                section.name_unasked(&mut report, norm);
            } else if let Err(NoLine::Error(error)) = outcome {
                set_aside(&mut report, resistance, Err(error));
            }
            if station == 0.0 {
                if member.kind == MemberKind::Foundation {
                    let outcome = verify_foundation(model, member_index, case, limit_state, reactions, &mut report, norm);
                    let settling = settling_footings(model).any(|footing| footing == [Some(member_index), None]);
                    let among = settling && limit_state.is_service() && settling_footings(model).filter(|[member, _]| member.is_some()).nth(1).is_some();
                    let pressed = report.entries.iter().any(|entry| entry.member == member_index && entry.kind == VerificationKind::FoundationPressure);
                    if outcome.is_err() && !pressed {
                        let ultimate = !limit_state.is_service() && !stiffness_only(model, limit_state, norm);
                        let differential = among.then_some(VerificationKind::FoundationDifferential);
                        for kind in footing_checks(settling, limit_state, ultimate, reactions[member.start]).chain(differential) {
                            set_aside(&mut report, kind, outcome.clone());
                        }
                    }
                    set_aside(&mut report, VerificationKind::FoundationPressure, outcome);
                }
                if member.kind == MemberKind::Pile {
                    // Held at either end, or at both.
                    let held = std::array::from_fn(|dof| reactions[member.start][dof] + reactions[member.end][dof]);
                    let outcome = verify_pile(model, member_index, case, limit_state, held, &mut report, norm);
                    set_aside(&mut report, VerificationKind::PileAxial, outcome);
                    let outcome = verify_pile_lateral(model, member_index, case, limit_state, reactions, &mut report, norm);
                    if let Err(reason) = outcome {
                        report.cannot_verify(member_index, case, limit_state, VerificationKind::PileLateral, reason);
                    }
                }
                let outcome = verify_global(model, member_index, case, limit_state, displacements, &mut report, norm);
                set_aside(&mut report, VerificationKind::Durability, outcome);
            }
        }
    }
    for node in model.node_foundations.keys() {
        let outcome = node_footing(model, *node, case, reactions).and_then(|footing| verify_footing(model, &footing, case, limit_state, &mut report, norm));
        // Without its height the checks go on, short of its weight and of the moment of the horizontal force.
        let height = model.project.foundation_types.get(model.node_foundations[node].foundation).map_or(0.0, |foundation| foundation.height);
        let given = if height > 0.0 { Ok(()) } else { Err(missing_node(model, *node, "altezza del plinto")) };
        if let Err(error) = outcome.and(given) {
            let name = model.nodes.get(*node).map(|node| node.name.as_str()).unwrap_or_default();
            let reason = UnverifiedReason::refused(name, &error);
            let pressed = report.entries.iter().any(|entry| entry.node == Some(*node) && entry.kind == VerificationKind::FoundationPressure);
            let mut kinds = vec![VerificationKind::FoundationPressure];
            if !pressed && let Some(reaction) = reactions.get(*node) {
                let ultimate = !limit_state.is_service() && !stiffness_only(model, limit_state, norm);
                kinds.extend(footing_checks(model.node_foundations[node].soil_verification.is_some(), limit_state, ultimate, *reaction));
            }
            for kind in kinds {
                let check = UnverifiedCheck { member: None, node: Some(*node), case, limit_state, kind, reason: reason.clone(), shell: None };
                report.not_verified.push(check);
            }
        }
    }
    // The rotation between two footings is computed among the foundation members alone.
    let settling = settling_footings(model).collect::<Vec<_>>();
    let alone = settling.iter().filter(|[member, _]| member.is_some()).count() == 1;
    if limit_state.is_service() && settling.len() > 1 {
        for [member, node] in settling.into_iter().filter(|[_, node]| node.is_some() || alone) {
            let named = member.map(|member| &model.members[member].name).or_else(|| Some(&model.nodes.get(node?)?.name));
            let element = named.map(String::as_str).unwrap_or_default();
            let message = trf("{element}: rotazione differenziale fra plinti non calcolata", &[("element", &element)]);
            let (kind, reason) = (VerificationKind::FoundationDifferential, UnverifiedReason::Refused { message });
            report.not_verified.push(UnverifiedCheck { member, node, case, limit_state, kind, reason, shell: None });
        }
    }
    crate::steel_bracing::verify_steel_structure(model, case, limit_state, seismic, &rotation_of, &mut forces_at, &mut report, norm)?;
    verify_joints(model, case, limit_state, &mut report, norm);
    crate::unread_reinforcement::report_unread(model, case, limit_state, &mut report, norm);
    Ok(report)
}

/// The holes of every force joint in its plate: a refusal is reported at the node, under the name of the joint.
fn verify_joints(model: &AnalysisModel, case: VerificationCase, limit_state: VerificationLimitState, report: &mut VerificationReport, norm: &dyn NormPlugin) {
    for joint in &model.force_joints {
        let connector = model.project.connector_types.get(joint.connector).filter(|connector| connector.is_valid());
        let reason = match connector.map(|connector| joint.validate_bolts(connector, norm)) {
            Some(Ok(Ok(()))) => continue,
            Some(Ok(Err(error))) => UnverifiedReason::Refused { message: format!("{}: {}", joint.name, error.message()) },
            Some(Err(refusal)) => UnverifiedReason::refused(&joint.name, &refusal.into()),
            None => UnverifiedReason::refused(&joint.name, &AnalysisError::MissingVerificationData { element: joint.name.clone(), data: "mezzo di unione" }),
        };
        report.not_verified.push(UnverifiedCheck {
            member: None,
            node: Some(joint.node),
            case,
            limit_state,
            kind: VerificationKind::JointBolts,
            reason,
            shell: None,
        });
    }
}

/// The kind an error of the section checks is reported under.
pub(crate) fn resistance_kind(material: Option<crate::MaterialKind>, limit_state: VerificationLimitState) -> VerificationKind {
    match material {
        Some(crate::MaterialKind::Steel) => VerificationKind::SteelElastic,
        Some(crate::MaterialKind::Timber) => VerificationKind::TimberCombined,
        Some(crate::MaterialKind::Masonry) => VerificationKind::MasonryResistance,
        _ if limit_state.is_service() => VerificationKind::RcService,
        _ => VerificationKind::RcFlexure,
    }
}

/// Rigid rotation θp of a link relative to the adjacent members, in rad:
/// the chord rotation of the link, d × Δu / L, minus the mean nodal rotation shared with the
/// contiguous elements, without the torsional component about the link axis. It includes the
/// elastic part, which is on the safe side.
pub(crate) fn link_rotation(model: &AnalysisModel, member: &Member, displacements: &[[f64; 6]], length: f64) -> f64 {
    let axis = (model.nodes[member.end].position - model.nodes[member.start].position) * (1.0 / length);
    let (start, end) = (displacements[member.start], displacements[member.end]);
    let translation = crate::V3::new(end[0] - start[0], end[1] - start[1], end[2] - start[2]);
    let chord = axis.cross(translation) * (1.0 / length);
    let nodal = crate::V3::new(start[3] + end[3], start[4] + end[4], start[5] + end[5]) * 0.5;
    let relative = chord - nodal;
    let bending = relative - axis * relative.dot(axis);
    bending.len()
}

fn verify_rc(
    model: &AnalysisModel,
    member_index: usize,
    member: &Member,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    station: f64,
    forces: MemberForces,
    wall: Option<&Result<crate::rc_wall_report::WallDemand, UnverifiedReason>>,
    station_shears: Vec<f64>,
    ends: &[[MemberForces; 2]],
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), NoLine> {
    let place = (Some(member_index), None, member.name.as_str());
    let length = (model.nodes[member.end].position - model.nodes[member.start].position).len();
    let normalized_station = station / length;
    let data = factored_material(model, member)?;
    if let Some(jacketed) = crate::concrete_jacket::JacketedColumn::of(model, member_index, norm)? {
        if stiffness_only(model, limit_state, norm) {
            return Ok(());
        }
        if !limit_state.is_service() {
            verify_rc_hierarchy(model, member_index, (case, limit_state, station), length, ends, report, norm)?;
        }
        return jacketed.verify((case, limit_state, station), length, forces, report, norm);
    }
    let reinforcement = model.member_reinforcement(member_index);
    let layers = reinforcement.layers_at(normalized_station);
    if layers.is_empty() {
        return Err(missing(member, "armatura longitudinale").into());
    }
    if stiffness_only(model, limit_state, norm) {
        return Ok(());
    }
    let shape = crate::SectionShape::of(model, member.section).ok_or(UnverifiedReason::UnknownShape)?;
    // Without the cover the place of the bars is not known.
    let cover = model.member_cover(member_index, norm).map_err(AnalysisError::from)?;
    let shear_reinforcement = reinforcement.shear_at(normalized_station);
    let bars = rc_bars(&shape, &layers, cover + shear_reinforcement.stirrup_bar_diameter());
    let rectangle = (shape.kind == crate::ProfileKind::Rectangle).then(|| rc_layers(shape.width, shape.height, &bars, 1));
    let shear_demand = shear_resultant(forces);
    if limit_state.is_service() {
        let Some(rectangle) = rectangle else { return Err(UnverifiedReason::ShapeNotCovered.into()) };
        return verify_rc_service_data(model, member_index, member, case, limit_state, station, forces, rectangle, report, norm).map_err(NoLine::from);
    }
    let materials = rc_materials(model, data, norm).map_err(AnalysisError::from)?;
    let polygon = crate::PolygonRcSection { outline: shape.outline.clone(), bars: bars.clone() };
    let section_place = (member_index, case, limit_state, VerificationKind::RcFlexure);
    let wrap = Wrapping::read(model, section_place, report, norm);
    let shaped = match shape.kind {
        crate::ProfileKind::Rectangle => Some(false),
        crate::ProfileKind::Circle => Some(true),
        _ => None,
    };
    let column = wrap.filter(|_| member.kind == MemberKind::Column);
    let confined = column.and_then(|wrap| wrap.confinement(section_place, shaped, [shape.width, shape.height], materials.concrete_design_strength, report));
    let section = &polygon;
    let bending =
        crate::rc_bending_report::BendingSection { member: member_index, case, limit_state, station, section, materials: &materials, confined, share: 1.0 };
    let answer = bending.check(report, -forces.axial, [forces.moment_y, forces.moment_z], tr("N–M: domanda/capacità"));
    report.answered(place, case, limit_state, VerificationKind::RcFlexure, answer)?;
    if member.kind == MemberKind::Column && forces.axial < 0.0 {
        let given = model.member_verification.get(&member_index).and_then(|design| design.rc_stability).map(|stability| stability.effective_length);
        let answer = bending.least_eccentricity(report, -forces.axial, [forces.moment_y, forces.moment_z], given.unwrap_or(length), norm);
        report.answered(place, case, limit_state, VerificationKind::RcFlexure, answer)?;
    }
    if member.kind == MemberKind::Column
        && limit_state == VerificationLimitState::Seismic
        && !model.project.non_dissipative
        && let Some(foot) = crate::rc_detailing_report::column_foot(model, member_index)
        && station == [0.0, length][foot]
    {
        let due = norm.column_foot_as_top().map_err(AnalysisError::from);
        if report.answered(place, case, limit_state, VerificationKind::RcFlexure, due)? == Some(true) {
            let bars = crate::rc_wall_report::section_bars(model, member_index, &shape, [1.0, 0.0][foot], norm).map_err(AnalysisError::from)?;
            let top = crate::PolygonRcSection { outline: shape.outline.clone(), bars };
            let answer = bending.ground_floor_base(report, -forces.axial, [forces.moment_y, forces.moment_z], &top, -ends[member_index][1 - foot].axial);
            report.answered(place, case, limit_state, VerificationKind::RcFlexure, answer)?;
        }
    }

    let characteristic_strength = data.concrete_strength / confidence_factor(model, data);
    if wall.is_none() {
        let answer = verify_rc_shear(
            member_index,
            case,
            limit_state,
            station,
            &shape,
            &bars,
            &materials,
            characteristic_strength,
            data.gamma_concrete,
            &shear_reinforcement,
            member.kind == MemberKind::Wall,
            wrap.as_ref(),
            forces,
            report,
            norm,
        );
        report.answered(place, case, limit_state, VerificationKind::RcShear, answer)?;
    }

    // Columns and walls, under the earthquake.
    let element_kind = match member.kind {
        MemberKind::Wall => Some(crate::RcElementKind::Wall),
        MemberKind::Column => Some(crate::RcElementKind::Column),
        _ => None,
    };
    if let Some(element_kind) = element_kind.filter(|_| limit_state == VerificationLimitState::Seismic)
        && let Some(axial) = report.answered(
            (Some(member_index), None, member.name.as_str()),
            case,
            limit_state,
            VerificationKind::RcSeismicAxial,
            check_rc_seismic_axial(&materials, shape.area, model.project.ductility, element_kind, -forces.axial, norm),
        )?
    {
        push_entry(
            report,
            member_index,
            case,
            limit_state,
            station,
            VerificationKind::RcSeismicAxial,
            axial.utilization,
            axial.satisfied,
            tr("Compressione sismica: domanda/capacità"),
            vec![value("N [N]", -forces.axial), value("N capacità [N]", axial.capacity), value("Coefficiente [-]", axial.coefficient)],
        );
    }

    let section = crate::rc_detailing_report::Place { model, member: member_index, case, limit_state, station };
    let answer = crate::rc_detailing_report::verify_rc_detailing(&section, forces, report, norm);
    report.answered(place, case, limit_state, VerificationKind::RcDetailing, answer)?;

    verify_rc_hierarchy(model, member_index, (case, limit_state, station), length, ends, report, norm)?;

    let rc_section = rectangle.ok_or(UnverifiedReason::ShapeNotCovered)?;
    let (width, height) = (shape.width, shape.height);
    let moment = dominant_moment(forces);
    let design = model.member_verification.get(&member_index).cloned().unwrap_or_default();
    if let Some(torsion_reinforcement) = design.rc_torsion {
        let answer = crate::check_rc_torsion(&rc_section, &materials, &torsion_reinforcement, forces.torsion, norm);
        if let Some(torsion) = report.answered(place, case, limit_state, VerificationKind::RcTorsion, answer)? {
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                VerificationKind::RcTorsion,
                torsion.utilization,
                torsion.satisfied,
                tr("Torsione: domanda/capacità"),
                vec![value("T [N·m]", forces.torsion), value("T capacità [N·m]", torsion.capacity)],
            );
        }
        if wall.is_none() {
            let answer = crate::check_rc_shear_torsion(
                &rc_section,
                &materials,
                &reinforcement.shear_at(normalized_station),
                &torsion_reinforcement,
                -forces.axial,
                shear_demand,
                forces.torsion,
                norm,
            );
            if let Some(combined) = report.answered(place, case, limit_state, VerificationKind::RcShearTorsion, answer)? {
                push_entry(
                    report,
                    member_index,
                    case,
                    limit_state,
                    station,
                    VerificationKind::RcShearTorsion,
                    combined.interaction,
                    combined.satisfied,
                    tr("Taglio e torsione: interazione"),
                    vec![value("Interazione [-]", combined.interaction)],
                );
            }
        } else {
            let message = trf("{element}: interazione fra taglio e torsione non scritta per le pareti dissipative", &[("element", &member.name)]);
            report.cannot_verify(member_index, case, limit_state, VerificationKind::RcShearTorsion, UnverifiedReason::Refused { message });
        }
    }
    // Without compression there is nothing to buckle. Each plane has its own depth, bars and end moments; the worse one is shown.
    if let Some(stability_input) = design.rc_stability.filter(|_| forces.axial < 0.0) {
        let along = |moment: fn(&MemberForces) -> f64| ends[member_index].each_ref().map(moment);
        let planes = [
            (rc_layers(shape.width, shape.height, &bars, 1), along(|forces| forces.moment_y)),
            (rc_layers(shape.height, shape.width, &bars, 0), along(|forces| forces.moment_z)),
        ];
        let checks = planes
            .iter()
            .map(|(section, [first, last])| {
                let input = crate::RcStabilityInput { axial_compression: -forces.axial, end_moment_1: *first, end_moment_2: *last, ..stability_input };
                crate::check_rc_stability(section, &materials, &input, norm)
            })
            .collect::<Result<Vec<_>, _>>();
        if let Some(checks) = report.answered(place, case, limit_state, VerificationKind::RcStability, checks)? {
            let stability = if checks[1].section_check.utilization > checks[0].section_check.utilization { checks[1] } else { checks[0] };
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                VerificationKind::RcStability,
                stability.section_check.utilization,
                stability.section_check.satisfied,
                tr("Stabilità: momento di secondo ordine e N–M"),
                vec![
                    value("M secondo ordine [N·m]", stability.second_order_moment),
                    value("M progetto [N·m]", stability.design_moment),
                    value("Curvatura [1/m]", stability.curvature),
                    value("Snellezza [-]", stability.slenderness),
                ],
            );
        }
    }
    if let Some(input) = design.rc_diagonal {
        let answer = data.concrete_design_tensile_strength(norm).map_err(AnalysisError::from).and_then(|tensile_strength| {
            let input = crate::RcBeamDiagonalInput {
                minimum_shear: station_shears.iter().copied().fold(f64::INFINITY, f64::min),
                maximum_shear: station_shears.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                concrete_tensile_strength: tensile_strength / confidence_factor(model, data),
                web_width: width,
                effective_depth: rc_section.reinforcement.iter().map(|layer| layer.depth).fold(0.0_f64, f64::max),
                longitudinal_strength: materials.steel_design_strength,
                ductility_class: model.project.ductility,
                ..input
            };
            Ok((crate::check_rc_beam_diagonal(&input, norm)?, input))
        });
        if let Some((diagonal, diagonal_input)) = report.answered(place, case, limit_state, VerificationKind::RcBeamDiagonal, answer)? {
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                VerificationKind::RcBeamDiagonal,
                diagonal.utilization,
                diagonal.satisfied,
                tr("Diagonali cicliche: richiesta e capacità"),
                vec![
                    value("Soglia [N]", diagonal.threshold),
                    value("Capacità [N]", diagonal.capacity),
                    value("Richieste [-]", diagonal.diagonal_required as u8 as f64),
                    value("V minima [N]", diagonal_input.minimum_shear),
                    value("V massima [N]", diagonal_input.maximum_shear),
                    value("Domanda [N]", diagonal.demand),
                ],
            );
        }
    }
    if let Some(cyclic_section) = design.rc_cyclic_section {
        let stirrups = if shear_reinforcement.area > 0.0 { shear_reinforcement.area / shear_reinforcement.spacing } else { 0.0 };
        let depth = rc_section.reinforcement.iter().map(|layer| layer.depth).fold(0.0_f64, f64::max);
        let answer = norm.concrete_truss().map_err(AnalysisError::from).and_then(|truss| {
            let transverse_capacity = stirrups * truss.lever_arm * depth * materials.steel_design_strength;
            let demand = crate::RcCyclicDemand {
                axial_compression: -forces.axial,
                plastic_ductility: design.rc_cyclic_ductility,
                transverse_capacity,
                shear: shear_demand,
            };
            crate::check_rc_cyclic_shear(&cyclic_section, &materials, design.importance(), demand, norm)
        });
        if let Some(cyclic) = report.answered(place, case, limit_state, VerificationKind::RcCyclicShear, answer)? {
            if let Some(other) = &cyclic.other_reading {
                let utilization = shear_demand.abs() / other.capacity;
                let [element, clause] = [&member.name, &other.clause.text];
                let [capacity, printed] = [other.capacity, cyclic.capacity].map(|force| format!("{:.1}", force / 1.0e3));
                let values: [(&str, &dyn std::fmt::Display); 4] = [("element", element), ("clause", clause), ("capacity", &capacity), ("printed", &printed)];
                let message = if utilization <= 1.0 {
                    trf("{element}: {clause} darebbe {capacity} kN, il testo stampato {printed} kN: con questa lettura la verifica regge", &values)
                } else {
                    trf("{element}: {clause} darebbe {capacity} kN, il testo stampato {printed} kN: con questa lettura la verifica non regge", &values)
                };
                let (member, kind) = (Some(member_index), VerificationKind::RcCyclicShear);
                report.note(VerificationNote { member, shell: None, case, limit_state, kind, utilization: Some(utilization), message, not_asked: Vec::new() });
            }
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                VerificationKind::RcCyclicShear,
                cyclic.utilization,
                cyclic.satisfied,
                tr("Taglio ciclico: contributi calcestruzzo, assiale e staffe"),
                vec![
                    value("Capacità calcestruzzo [N]", cyclic.concrete_capacity),
                    value("Capacità assiale [N]", cyclic.axial_capacity),
                    value("Capacità [N]", cyclic.capacity),
                    value("V [N]", shear_demand),
                    value("N [N]", -forces.axial),
                ],
            );
        }
    }
    if station == 0.0
        && let Some(input) = design.rc_coupling_redistribution
        && let Some(redistribution) = report.answered(
            (Some(member_index), None, member.name.as_str()),
            case,
            limit_state,
            VerificationKind::RcCouplingRedistribution,
            crate::check_rc_coupling_beam_redistribution(
                &crate::RcCouplingBeamRedistributionInput { original_action: moment, original_base_axial: -forces.axial, ..input },
                norm,
            ),
        )?
    {
        push_entry(
            report,
            member_index,
            case,
            limit_state,
            station,
            VerificationKind::RcCouplingRedistribution,
            redistribution.utilization,
            redistribution.satisfied,
            tr("Trave di accoppiamento: variazione e assiale alla base"),
            vec![
                value("Variazione [-]", redistribution.variation),
                value("Assiale base originale [N]", -forces.axial),
                value("Assiale base ridistribuito [N]", input.redistributed_base_axial),
            ],
        );
    }
    let joint_shear = if let Some(tension) = design.rc_joint_tension {
        let input = crate::RcJointDemandInput {
            upper_beam_area: tension.upper_beam_area,
            lower_beam_area: tension.lower_beam_area,
            longitudinal_strength: tension.longitudinal_strength,
            column_shear: shear_demand,
            location: tension.location,
            ductility_class: tension.ductility_class,
        };
        crate::rc_joint_shear_demand(&input, norm).map(|demand| demand.shear)
    } else {
        Ok(shear_demand)
    };
    if let Some(input) = design.rc_joint_compression {
        let answer =
            joint_shear.clone().and_then(|shear_demand| crate::check_rc_joint_compression(&crate::RcJointCompressionInput { shear_demand, ..input }, norm));
        if let Some(check) = report.answered(place, case, limit_state, VerificationKind::RcJointCompression, answer)? {
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                VerificationKind::RcJointCompression,
                check.utilization,
                check.satisfied,
                tr("Nodo: compressione diagonale"),
                vec![value("Capacità [N]", check.capacity), value("Larghezza efficace [m]", check.effective_width)],
            );
        }
    }
    if let Some(input) = design.rc_joint_tension {
        let answer = crate::check_rc_joint_tension(&input, norm);
        if let Some(check) = report.answered(place, case, limit_state, VerificationKind::RcJointTension, answer)? {
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                VerificationKind::RcJointTension,
                check.utilization,
                check.satisfied,
                tr("Nodo: armatura orizzontale a trazione"),
                vec![value("Richiesta [N]", check.required), value("Capacità [N]", check.capacity)],
            );
        }
    }
    if let Some(input) = design.rc_joint_cracked {
        let answer = joint_shear
            .clone()
            .and_then(|shear_demand| Ok((crate::check_rc_joint_cracked(&crate::RcJointCrackedInput { shear_demand, ..input }, norm)?, shear_demand)));
        if let Some((check, joint_shear)) = report.answered(place, case, limit_state, VerificationKind::RcJointCracked, answer)? {
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                VerificationKind::RcJointCracked,
                check.utilization,
                check.satisfied,
                tr("Nodo fessurato: tensione richiesta/disponibile"),
                vec![
                    value("Tensione richiesta [Pa]", check.required_stress),
                    value("Tensione disponibile [Pa]", check.available_stress),
                    value("V [N]", joint_shear),
                ],
            );
        }
    }
    if let Some(input) = design.rc_joint_existing {
        let answer = joint_shear
            .and_then(|shear_demand| Ok((crate::check_rc_joint_existing(&crate::RcJointExistingInput { shear_demand, ..input }, norm)?, shear_demand)));
        if let Some((check, joint_shear)) = report.answered(place, case, limit_state, VerificationKind::RcJointExisting, answer)? {
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                VerificationKind::RcJointExisting,
                check.utilization,
                check.satisfied,
                tr("Nodo esistente: capacità a trazione"),
                vec![value("Capacità [N]", check.capacity), value("Tensione assiale [Pa]", check.normal_stress), value("V [N]", joint_shear)],
            );
        }
    }
    if let Some(input) = design.rc_punching {
        let input = crate::RcPunchingInput { shear_force: forces.axial.abs(), average_compression: (-forces.axial / (width * height)).max(0.0), ..input };
        let answer = crate::check_rc_punching_interior(&input, &materials, data.concrete_strength / confidence_factor(model, data), data.gamma_concrete, norm);
        if let Some(interior) = report.answered(place, case, limit_state, VerificationKind::RcPunching, answer)? {
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                VerificationKind::RcPunching,
                interior.utilization,
                interior.satisfied,
                tr("Punzonamento: perimetro 2d"),
                vec![value("Perimetro [m]", interior.critical_perimeter), value("Capacità [Pa]", interior.capacity)],
            );
        }
        let answer = crate::check_rc_punching_column_face(&input, &materials, data.concrete_strength / confidence_factor(model, data), norm);
        if let Some(face) = report.answered(place, case, limit_state, VerificationKind::RcPunchingFace, answer)? {
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                VerificationKind::RcPunchingFace,
                face.utilization,
                face.satisfied,
                tr("Punzonamento: faccia colonna"),
                vec![value("Perimetro [m]", face.column_perimeter), value("Capacità [Pa]", face.capacity)],
            );
        }
        if let Some(reinforcement) = design.rc_punching_reinforcement {
            let answer = crate::check_rc_punching_reinforced(
                &input,
                &reinforcement,
                &materials,
                data.concrete_strength / confidence_factor(model, data),
                data.gamma_concrete,
                norm,
            );
            if let Some(reinforced) = report.answered(place, case, limit_state, VerificationKind::RcPunchingReinforced, answer)? {
                push_entry(
                    report,
                    member_index,
                    case,
                    limit_state,
                    station,
                    VerificationKind::RcPunchingReinforced,
                    reinforced.utilization,
                    reinforced.satisfied,
                    tr("Punzonamento: staffe e calcestruzzo"),
                    vec![value("Capacità staffe [Pa]", reinforced.steel_capacity), value("Capacità totale [Pa]", reinforced.capacity)],
                );
            }
        }
    }
    if design.rc_punching_reinforcement.is_some() && design.rc_punching.is_none() {
        report.cannot_verify(member_index, case, limit_state, VerificationKind::RcPunchingReinforced, UnverifiedReason::MissingData);
    }
    if let Some(wall) = wall {
        crate::rc_wall_report::verify_rc_wall(model, member_index, case, limit_state, station, forces, wall, report, norm)?;
    }
    Ok(())
}

/// Design strengths of a reinforced-concrete material, divided by its confidence factor when it exists already, and its limit strains.
pub(crate) fn rc_materials(model: &AnalysisModel, data: &crate::MaterialData, norm: &dyn NormPlugin) -> Answer<RcMaterials> {
    let factor = confidence_factor(model, data);
    let design = norm.concrete_design(data.concrete_strength)?;
    Ok(RcMaterials {
        concrete_design_strength: design.long_term_factor * data.concrete_strength / factor / data.gamma_concrete,
        steel_design_strength: data.yield_strength / factor / data.gamma_rebar,
        steel_elastic_modulus: data.rebar_elastic_modulus,
        concrete_yield_strain: design.yield_strain,
        concrete_ultimate_strain: design.ultimate_strain,
        steel_ultimate_strain: design.rebar_ultimate_strain,
    })
}

/// Who wants the comparison that fails at the top of the last column.
fn note_last_storey(
    report: &mut VerificationReport,
    (member, case, limit_state, kind): (usize, VerificationCase, VerificationLimitState, VerificationKind),
    element: &str,
    check: &crate::ColumnHierarchyCheck,
    clause: Option<Clause>,
) {
    if let Some(clause) = clause.filter(|_| !check.satisfied) {
        let message = trf(
            "{element}: {clause} chiede il confronto tra colonne e travi a ogni nodo, anche in sommità dell'ultima colonna",
            &[("element", &element), ("clause", &clause.text)],
        );
        report.note(VerificationNote { member: Some(member), shell: None, case, limit_state, kind, utilization: None, message, not_asked: Vec::new() });
    }
}

/// The material of a member at a node whose hierarchy is checked for `kind`: one of another kind has no moment to put in the sums.
fn hierarchy_material<'a>(model: &'a AnalysisModel, member: &Member, kind: crate::MaterialKind) -> Result<&'a crate::MaterialData, UnverifiedReason> {
    let data = model.project.material_data.get(&member.material);
    let data = data.ok_or_else(|| UnverifiedReason::refused(&member.name, &missing(member, "tipologia materiale")))?;
    let other = || trf("{element}: è di un altro materiale e il suo momento resistente al nodo non è calcolato", &[("element", &member.name)]);
    if data.kind == kind { Ok(data) } else { Err(UnverifiedReason::Refused { message: other() }) }
}

/// The columns against the beams at the node of one end of a column that asks for it.
fn verify_rc_hierarchy(
    model: &AnalysisModel,
    member_index: usize,
    (case, limit_state, station): (VerificationCase, VerificationLimitState, f64),
    length: f64,
    ends: &[[MemberForces; 2]],
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), NoLine> {
    let member = &model.members[member_index];
    let place = (Some(member_index), None, member.name.as_str());
    let asked = model.member_verification.get(&member_index).is_some_and(|design| design.rc_hierarchy);
    if asked && member.kind == MemberKind::Column && (station == 0.0 || station == length) {
        let node = if station == 0.0 { member.start } else { member.end };
        match rc_hierarchy_capacities(model, node, member_index, ends, norm) {
            Ok(None) => {}
            Ok(Some((input, top))) => {
                let factor = norm.overstrength_factor(CapacityProtected::ConcreteColumnBending, &model.project.ductility.id()).map_err(AnalysisError::from);
                let answer = factor.and_then(|factor| crate::check_column_hierarchy(&input, factor, norm));
                if let Some(hierarchy) = report.answered(place, case, limit_state, VerificationKind::RcHierarchy, answer)? {
                    note_last_storey(report, (member_index, case, limit_state, VerificationKind::RcHierarchy), &member.name, &hierarchy, top);
                    push_entry(
                        report,
                        member_index,
                        case,
                        limit_state,
                        station,
                        VerificationKind::RcHierarchy,
                        hierarchy.utilization,
                        hierarchy.satisfied,
                        tr("Gerarchia: colonne e travi"),
                        vec![value("Somma colonne [N·m]", hierarchy.column_capacity), value("Richiesta [N·m]", hierarchy.required_capacity)],
                    );
                }
            }
            Err(reason) => report.cannot_verify(member_index, case, limit_state, VerificationKind::RcHierarchy, reason),
        }
    }
    Ok(())
}

/// The two sums of the capacity design at a beam-column node of concrete, for the worst direction and sense.
fn rc_hierarchy_capacities(
    model: &AnalysisModel,
    node: usize,
    column: usize,
    ends: &[[MemberForces; 2]],
    norm: &dyn NormPlugin,
) -> Result<Option<(crate::ColumnHierarchyInput, Option<Clause>)>, UnverifiedReason> {
    let read = |index: usize, station: usize| {
        let member = &model.members[index];
        let shape = crate::SectionShape::of(model, member.section).ok_or(UnverifiedReason::UnknownShape)?;
        let data = hierarchy_material(model, member, crate::MaterialKind::ReinforcedConcrete)?;
        let jacketed = crate::concrete_jacket::JacketedColumn::of(model, index, norm).map_err(|error| error.reason(&member.name))?;
        if let Some(jacketed) = jacketed {
            let length = crate::steel_bracing::length_of(model, index);
            let (section, materials) = jacketed.section(length * station as f64, norm).map_err(|error| error.reason(&member.name))?;
            return Ok((&member.name, section, materials, Some(jacketed)));
        }
        let reinforcement = model.member_reinforcement(index);
        let layers = reinforcement.layers_at(if station == 1 { 1.0 } else { 0.0 });
        let cover = model.member_cover(index, norm).map_err(|refusal| UnverifiedReason::refused(&member.name, &refusal.into()))?;
        let bars = rc_bars(&shape, &layers, cover + reinforcement.shear.stirrup_diameter.max(0.0));
        let materials = rc_materials(model, data, norm).map_err(|refusal| UnverifiedReason::refused(&member.name, &refusal.into()))?;
        Ok((&member.name, crate::PolygonRcSection { outline: shape.outline, bars }, materials, None))
    };
    type Read<'a> = (&'a String, crate::PolygonRcSection, RcMaterials, Option<crate::concrete_jacket::JacketedColumn<'a>>);
    let capacity = |(name, section, materials, jacketed): &Read, axial: Option<f64>, towards: [f64; 2]| {
        let of = |compression: f64| {
            crate::rc_moment_capacity(section, materials, compression, towards).map_err(|error| match error {
                crate::rc_polygon::RcBendingError::Invalid(_) => UnverifiedReason::ShapeNotCovered,
                crate::rc_polygon::RcBendingError::NotFound => UnverifiedReason::refused(name, &error.into()),
            })
        };
        let compression = axial.map_or(0.0, |axial| -axial);
        let Some(jacketed) = jacketed else { return of(compression) };
        let least = jacketed.compressions(compression).into_iter().map(of).try_fold(f64::INFINITY, |least, moment| Ok(least.min(moment?)));
        least.map(|moment| jacketed.rule.bending * moment)
    };
    let top = |single_storey: bool| norm.hierarchy_at_last_storey(CapacityProtected::ConcreteColumnBending, single_storey);
    crate::column_hierarchy::node_capacities(model, node, column, ends, top, read, capacity, norm)
}

/// The bars of a member in the axes of its section, from the centroid of the concrete: each layer lies at its
/// depth from the top, its bars spread evenly between the two sides less the cover to the stirrups' inner face.
pub(crate) fn rc_bars(shape: &crate::SectionShape, layers: &[crate::RebarLayerData], inset: f64) -> Vec<crate::PolygonBar> {
    let [_, top] = crate::section_shape::extent(&shape.outline, 1);
    let mut bars = Vec::new();
    for layer in layers {
        let y = top - layer.depth;
        let own = inset + layer.diameter / 2.0;
        let (centre, half) = if shape.kind == crate::ProfileKind::Circle {
            (0.0, ((shape.width / 2.0 - own).powi(2) - y.powi(2)).max(0.0).sqrt())
        } else {
            let ends = crate::section_shape::chord_ends(&shape.outline, 1, y);
            match (ends.first(), ends.last()) {
                (Some(left), Some(right)) => ((left + right) / 2.0, ((right - left) / 2.0 - own).max(0.0)),
                _ => (0.0, 0.0),
            }
        };
        let area = std::f64::consts::PI * layer.diameter.powi(2) / 4.0;
        for index in 0..layer.count {
            let place = if layer.count == 1 { 0.0 } else { -half + 2.0 * half * f64::from(index) / f64::from(layer.count - 1) };
            bars.push(crate::PolygonBar { x: centre + layer.position + place, y, area });
        }
    }
    bars
}

/// A rectangle with its bars as layers along y (axis 1) or, seen from the side, along x (axis 0).
pub(crate) fn rc_layers(width: f64, height: f64, bars: &[crate::PolygonBar], axis: usize) -> crate::RectangularRcSection {
    let mut reinforcement: Vec<crate::RebarLayer> = Vec::new();
    for bar in bars {
        let depth = height / 2.0 - if axis == 1 { bar.y } else { bar.x };
        match reinforcement.iter_mut().find(|layer| (layer.depth - depth).abs() < 1.0e-9) {
            Some(layer) => layer.area += bar.area,
            None => reinforcement.push(crate::RebarLayer { area: bar.area, depth }),
        }
    }
    crate::RectangularRcSection { width, height, reinforcement }
}

/// The rectangular section of a member with the bars at mid-length, for the checks written for rectangles.
fn rc_rectangle(model: &AnalysisModel, member_index: usize) -> Result<crate::RectangularRcSection, UnverifiedReason> {
    let shape = crate::SectionShape::of(model, model.members[member_index].section).ok_or(UnverifiedReason::UnknownShape)?;
    if shape.kind != crate::ProfileKind::Rectangle {
        return Err(UnverifiedReason::ShapeNotCovered);
    }
    let layers = model.member_reinforcement(member_index).layers_at(0.5);
    if layers.is_empty() {
        return Err(UnverifiedReason::MissingData);
    }
    Ok(rc_layers(shape.width, shape.height, &rc_bars(&shape, &layers, 0.0), 1))
}

/// Shear along the two axes, each on the plates that carry it: the web, with the
/// stirrups, for the vertical one; for the horizontal one the whole of a rectangle, or the flanges without
/// stirrups. The two ratios are added as the sides of a right triangle.
#[allow(clippy::too_many_arguments)]
fn verify_rc_shear(
    member_index: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    station: f64,
    shape: &crate::SectionShape,
    bars: &[crate::PolygonBar],
    materials: &RcMaterials,
    characteristic_strength: f64,
    gamma_concrete: f64,
    stirrups: &crate::RcShearReinforcement,
    // The horizontal bars of a wall run along its length: none crosses the thickness.
    wall: bool,
    wrap: Option<&Wrapping>,
    forces: MemberForces,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    use crate::ProfileKind as Kind;
    let compression = -forces.axial;
    let has_stirrups = stirrups.area > 0.0 && stirrups.spacing > 0.0;
    let upright_stirrups = has_stirrups && !(wall && shape.kind == Kind::Rectangle && shape.width > shape.height);
    let left_out = std::cell::RefCell::new(None);
    let reinforced =
        |section: &crate::RectangularRcSection, demand: f64, added: &dyn Fn(&Wrapping, &crate::RcShearCheck) -> Result<[f64; 2], AnalysisError>| {
            let check = check_rc_shear(section, materials, stirrups, compression, demand, norm)?;
            let bare = (check.utilization, check.capacity, check.satisfied, 0.0);
            let Some(wrap) = wrap else { return Ok(bare) };
            let [capacity, added] = match added(wrap, &check) {
                Ok(strengthened) => strengthened,
                Err(error) => {
                    left_out.borrow_mut().get_or_insert(wrap.reason(&error));
                    return Ok(bare);
                }
            };
            let utilization = demand.abs() / capacity;
            Ok::<_, AnalysisError>((utilization, capacity, utilization <= 1.0, added))
        };
    let plain = |section: &crate::RectangularRcSection, demand: f64| {
        crate::check_rc_shear_no_reinforcement(section, materials, characteristic_strength, gamma_concrete, compression, demand, norm)
            .map(|check| (check.utilization, check.capacity, check.satisfied, 0.0))
    };
    // The sum is with stirrups; without them, or on plates apart, the wrap is left out.
    let aside = || {
        if let Some(wrap) = wrap {
            left_out.borrow_mut().get_or_insert(wrap.out_of_limits());
        }
    };
    let resisted = |section: &crate::RectangularRcSection, demand: f64, with_stirrups: bool, upright: bool| {
        let covered = shape.kind == Kind::Rectangle || shape.kind == Kind::Tee && upright && wrap.is_some_and(|wrap| !wrap.is_closed());
        if !with_stirrups {
            aside();
            return plain(section, demand);
        }
        reinforced(section, demand, &|wrap, bare| {
            // A U has no sides along a horizontal shear.
            if !upright && !wrap.is_closed() {
                return Ok([bare.capacity, 0.0]);
            }
            let effective_depth = section.reinforcement.iter().map(|layer| layer.depth).fold(0.0, f64::max);
            let compressed_below = upright && forces.moment_y < 0.0;
            let web = WrappedWeb { width: section.width, height: section.height, effective_depth, compressed_below, cot_theta: bare.cot_theta };
            if covered { wrap.web_shear(&web, bare) } else { crate::wrapping::refused() }
        })
    };
    let horizontal = match shape.kind {
        Kind::Rectangle => Some((shape.height, has_stirrups && !(wall && shape.width <= shape.height))),
        Kind::I | Kind::Channel | Kind::RectangularTube => Some((2.0 * shape.flange, false)),
        Kind::Tee | Kind::Angle => Some((shape.flange, false)),
        Kind::Circle | Kind::CircularTube | Kind::Custom => None,
    };
    let web = shape.web_width();
    let checks = if let (Some(web), Some((flanges, with_stirrups))) = (web, horizontal) {
        let mut upright = rc_layers(web, shape.height, bars, 1);
        // Depths are from the most compressed edge: with a hogging moment the bottom one.
        if forces.moment_y < 0.0 {
            upright.reinforcement.iter_mut().for_each(|layer| layer.depth = shape.height - layer.depth);
        }
        let along_z = resisted(&upright, forces.shear_z, upright_stirrups, true)?;
        if forces.shear_y == 0.0 {
            vec![along_z]
        } else {
            vec![along_z, resisted(&rc_layers(flanges, shape.width, bars, 0), forces.shear_y, with_stirrups, false)?]
        }
    } else if let (Kind::Circle, Some(width)) = (shape.kind, web) {
        // The lever arm of a solid round section, on a strut as wide as the inscribed square; d is to the centroid of
        // the half ring of bars in tension, 2r/π from the centre.
        let ring = bars.iter().map(|bar| bar.x.hypot(bar.y)).fold(0.0, f64::max);
        let depth = shape.width / 2.0 + 2.0 * ring / std::f64::consts::PI;
        let area = bars.iter().map(|bar| bar.area).sum::<f64>() / 2.0;
        let layer = |depth: f64| crate::RebarLayer { area, depth };
        let square = |depth: f64| crate::RectangularRcSection { width, height: shape.width, reinforcement: vec![layer(depth)] };
        let shear = shear_resultant(forces);
        if has_stirrups {
            let added = |wrap: &Wrapping, bare: &crate::RcShearCheck| wrap.round_shear(shape.width, bare.cot_theta, bare);
            let truss = norm.concrete_truss()?;
            vec![reinforced(&square(depth * truss.round_lever_arm / truss.lever_arm), shear, &added)?]
        } else {
            aside();
            vec![plain(&square(depth), shear)?]
        }
    } else {
        report.cannot_verify(member_index, case, limit_state, VerificationKind::RcShear, UnverifiedReason::ShapeNotCovered);
        return Ok(());
    };
    let utilization = checks.iter().map(|check| check.0).fold(0.0, f64::hypot);
    let mut values = vec![value("V [N]", shear_resultant(forces)), value("V capacità [N]", checks[0].1)];
    if let Some(second) = checks.get(1) {
        values.push(value("Vy capacità [N]", second.1));
    }
    let labels = ["V della fasciatura [N]", "Vy della fasciatura [N]"];
    values.extend(checks.iter().zip(labels).filter(|(check, _)| check.3 > 0.0).map(|(check, label)| value(label, check.3)));
    if let Some(reason) = left_out.into_inner() {
        report.cannot_verify(member_index, case, limit_state, VerificationKind::RcShear, reason);
    }
    push_entry(
        report,
        member_index,
        case,
        limit_state,
        station,
        VerificationKind::RcShear,
        utilization,
        utilization <= 1.0 && checks.iter().all(|check| check.2),
        if has_stirrups { tr("Taglio: domanda/capacità") } else { tr("Taglio senza staffe: domanda/capacità") },
        values,
    );
    Ok(())
}

/// G·A/κ of a timber member with its mean shear modulus.
fn timber_shear_stiffness(model: &AnalysisModel, member_index: usize) -> Result<f64, UnverifiedReason> {
    let member = &model.members[member_index];
    let data = model.project.material_data.get(&member.material).filter(|data| data.kind == crate::MaterialKind::Timber);
    let modulus = data.and_then(|data| data.timber_shear_modulus).filter(|modulus| modulus.is_finite() && *modulus > 0.0);
    let shape = crate::SectionShape::of(model, member.section).ok_or(UnverifiedReason::UnknownShape)?;
    let factor = shape.shear_deflection_factor().ok_or(UnverifiedReason::ShapeNotCovered)?;
    Ok(modulus.ok_or(UnverifiedReason::MissingData)? * shape.area / factor)
}

/// Curvature of a concrete member between the uncracked and the cracked section at each place; a
/// piece of the beam without service data of its own takes those of the member asked for.
fn cracked_bends(
    model: &AnalysisModel,
    asked: usize,
    index: usize,
    forces: &[MemberForces],
    norm: &dyn NormPlugin,
) -> Result<Vec<crate::deflection::Bend>, NoLine> {
    let design = |index: usize| model.member_verification.get(&index);
    let input = design(asked).and_then(|design| design.rc_deformation.clone()).ok_or(UnverifiedReason::MissingData)?;
    let section = rc_rectangle(model, index)?;
    let materials = [index, asked].into_iter().find_map(|owner| rc_service_materials(model, &model.members[index], design(owner)?));
    let moments = forces.iter().map(|force| force.moment_y).collect::<Vec<_>>();
    let input = crate::RcDeformationInput { moments, span: 1.0, ..input };
    let check = crate::check_rc_deformation(&section, &materials.ok_or(UnverifiedReason::MissingData)?, &input, norm)?;
    Ok(check.stations.iter().map(|station| crate::deflection::Bend { curvature: [station.effective_curvature, 0.0], shear: [0.0; 2] }).collect())
}

/// Deflection from the deformed line of the member and of the beam it is part of, once for each member.
fn verify_deflection<F>(
    model: &AnalysisModel,
    member_index: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    displacements: &[[f64; 6]],
    forces_at: &mut F,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError>
where
    F: FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
{
    let member = &model.members[member_index];
    let Some(design) = model.member_verification.get(&member_index).filter(|_| limit_state.is_service()) else { return Ok(()) };
    let Some(data) = model.project.material_data.get(&member.material) else { return Ok(()) };
    let (kind, line) = match data.kind {
        crate::MaterialKind::Steel if design.steel_deflection.is_some() => {
            let mut elastic = |index: usize, forces: &[MemberForces]| Ok(elastic_bends(model, index, forces, f64::INFINITY));
            (VerificationKind::SteelDeflection, member_deflection(model, displacements, member_index, forces_at, &mut elastic, norm))
        }
        crate::MaterialKind::Timber if design.timber_serviceability.is_some() => {
            let mut elastic = |index: usize, forces: &[MemberForces]| Ok(elastic_bends(model, index, forces, timber_shear_stiffness(model, index)?));
            (VerificationKind::TimberServiceability, member_deflection(model, displacements, member_index, forces_at, &mut elastic, norm))
        }
        crate::MaterialKind::ReinforcedConcrete
            if design.rc_deformation.is_some() && matches!(limit_state, VerificationLimitState::Service | VerificationLimitState::ServiceQuasiPermanent) =>
        {
            let mut cracked = |index: usize, forces: &[MemberForces]| cracked_bends(model, member_index, index, forces, norm);
            (VerificationKind::RcDeformation, member_deflection(model, displacements, member_index, forces_at, &mut cracked, norm))
        }
        _ => return Ok(()),
    };
    let line = match line {
        Ok(line) => line,
        Err(NoLine::Error(error)) => return Err(error),
        Err(NoLine::Unverified(reason)) => {
            report.cannot_verify(member_index, case, limit_state, kind, reason);
            return Ok(());
        }
    };
    match data.kind {
        crate::MaterialKind::Steel => {
            let Some(input) = design.steel_deflection else { return Ok(()) };
            let check = crate::check_steel_deflection(&crate::SteelDeflectionInput { permanent_deflection: line.value, variable_deflection: 0.0, ..input })?;
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                line.station.unwrap_or(0.0),
                VerificationKind::SteelDeflection,
                check.total_utilization.max(check.final_utilization),
                check.satisfied,
                tr("Deformabilità: freccia totale e finale"),
                vec![
                    value("Freccia totale [m]", check.total_deflection),
                    value("Freccia finale [m]", check.final_deflection),
                    value("Luce di riferimento [m]", line.span),
                ],
            );
        }
        crate::MaterialKind::Timber => {
            let Some(input) = design.timber_serviceability else { return Ok(()) };
            let check = crate::check_timber_serviceability(
                // The instantaneous check is on the variable-load deflection of the rare
                // combination. The model does not tag load cases as permanent or variable, so the whole
                // combination deflection is taken as variable for L/300 and, with ψ2 = 1, as fully
                // quasi-permanent for creep: u_inst = u, u_fin = u·(1 + kdef) (upper bounds).
                &crate::TimberServiceabilityInput {
                    span: line.span,
                    permanent_deflection: 0.0,
                    variable_deflection: line.value,
                    variable_psi2: Some(1.0),
                    ..input
                },
                model.project.timber_service_class,
                norm,
            )?;
            // Of its module, where the project gives none: the law has no limit for the net deflection.
            let formula = if input.limit_ratios.is_none() {
                tr("Legno: frecce istantanea, finale e netta; scelta della libreria: L/250 per la netta, che la norma non limita")
            } else {
                tr("Legno: frecce istantanea, finale e netta")
            };
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                line.station.unwrap_or(0.0),
                VerificationKind::TimberServiceability,
                check.utilization,
                check.satisfied,
                formula,
                vec![
                    value("Freccia istantanea [m]", check.instantaneous_deflection),
                    value("Freccia finale [m]", check.final_deflection),
                    value("Freccia netta [m]", check.net_final_deflection),
                    value("Luce di riferimento [m]", line.span),
                ],
            );
        }
        _ => {
            let limit = norm.concrete_deflection_limit(line.span)?;
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                line.station.unwrap_or(0.0),
                VerificationKind::RcDeformation,
                line.value.abs() / limit,
                line.value.abs() <= limit,
                tr("Esercizio: deformazione massima"),
                vec![value("Freccia massima [m]", line.value), value("Limite [m]", limit), value("Luce di riferimento [m]", line.span)],
            );
        }
    }
    Ok(())
}

/// Characteristic strengths for the service checks, divided by the confidence factor of an existing material.
fn rc_service_materials(model: &AnalysisModel, member: &Member, design: &MemberVerificationData) -> Option<crate::RcServiceMaterials> {
    design.rc_service_materials.map(|materials| reduced_service_materials(model, member.material, materials))
}

/// That of the cracks as given or, when zero, of the code.
pub(crate) fn crack_modular_ratio(given: &crate::RcCrackingInput, steel_modulus: f64, concrete_modulus: f64, norm: &dyn NormPlugin) -> Answer<f64> {
    if given.modular_ratio == 0.0 { norm.crack_modular_ratio(steel_modulus, concrete_modulus) } else { Ok(given.modular_ratio) }
}

/// What the reader has to know of a ratio over that of the code: the cracks come out narrower.
pub(crate) fn crack_ratio_remark(
    element: &str,
    given: &crate::RcCrackingInput,
    steel_modulus: f64,
    concrete_modulus: f64,
    norm: &dyn NormPlugin,
) -> Option<String> {
    let code = norm.crack_modular_ratio(steel_modulus, concrete_modulus).ok().filter(|code| given.modular_ratio > code * (1.0 + 1.0e-9))?;
    let [given, code] = [given.modular_ratio, code].map(|ratio| format!("{ratio:.2}"));
    Some(trf(
        "{element}: fessure calcolate con il rapporto dei moduli dato, {given}, maggiore di {code} della norma: risultano più strette",
        &[("element", &element), ("given", &given), ("code", &code)],
    ))
}

pub(crate) fn reduced_service_materials(model: &AnalysisModel, material: usize, given: crate::RcServiceMaterials) -> crate::RcServiceMaterials {
    let factor = model.project.material_data.get(&material).map_or(1.0, |data| confidence_factor(model, data));
    crate::RcServiceMaterials {
        concrete_characteristic_strength: given.concrete_characteristic_strength / factor,
        steel_characteristic_strength: given.steel_characteristic_strength / factor,
        ..given
    }
}

fn verify_rc_service_data(
    model: &AnalysisModel,
    member_index: usize,
    member: &Member,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    station: f64,
    forces: MemberForces,
    section: crate::RectangularRcSection,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    let design = model.member_verification.get(&member_index).cloned().unwrap_or_default();
    let place = (Some(member_index), None, member.name.as_str());
    let moment = dominant_moment(forces);
    let combination = if limit_state == VerificationLimitState::ServiceQuasiPermanent {
        crate::RcServiceCombination::QuasiPermanent
    } else {
        crate::RcServiceCombination::Characteristic
    };
    let service_materials = rc_service_materials(model, member, &design);
    if let Some(materials) = service_materials {
        let answer = crate::check_rc_service(&section, &materials, combination, moment, norm);
        if let Some(check) = report.answered(place, case, limit_state, VerificationKind::RcService, answer)? {
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                VerificationKind::RcService,
                check.utilization,
                check.satisfied,
                tr("Esercizio: tensioni di calcestruzzo e acciaio"),
                vec![
                    value("Asse neutro [m]", check.neutral_axis),
                    value("Sigma calcestruzzo [Pa]", check.concrete_stress),
                    value("Sigma acciaio [Pa]", check.maximum_steel_stress),
                ],
            );
        }
    }
    if service_materials.is_none() {
        report.cannot_verify(member_index, case, limit_state, VerificationKind::RcService, UnverifiedReason::MissingData);
    }
    if let Some(input) = design.rc_cracking {
        let materials = service_materials.ok_or_else(|| missing(member, "materiali in esercizio"));
        let concrete_modulus = model.materials[member.material].elastic_modulus;
        let answer = materials.and_then(|materials| crate::check_rc_service(&section, &materials, combination, moment, norm)).and_then(|service| {
            let modular_ratio = crack_modular_ratio(&input, input.steel_elastic_modulus, concrete_modulus, norm)?;
            crate::check_rc_cracking(
                &crate::RcCrackingInput { neutral_axis: service.neutral_axis, steel_stress: service.maximum_steel_stress, modular_ratio, ..input },
                design.rc_bond.unwrap_or_default(),
                design.rc_distribution.unwrap_or_default(),
                design.rc_environment.unwrap_or_default(),
                design.rc_sensitivity.unwrap_or_default(),
                if limit_state == VerificationLimitState::ServiceQuasiPermanent {
                    crate::RcCrackCombination::QuasiPermanent
                } else {
                    crate::RcCrackCombination::Frequent
                },
                norm,
            )
        });
        if let Some(check) = report.answered(place, case, limit_state, VerificationKind::RcCracking, answer)? {
            if let Some(message) = crack_ratio_remark(&member.name, &input, input.steel_elastic_modulus, concrete_modulus, norm) {
                let (member, kind) = (Some(member_index), VerificationKind::RcCracking);
                report.note(VerificationNote { member, shell: None, case, limit_state, kind, utilization: None, message, not_asked: Vec::new() });
            }
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                VerificationKind::RcCracking,
                check.utilization,
                check.satisfied,
                tr("Esercizio: ampiezza delle fessure"),
                vec![value("Fessura [m]", check.crack_width), value("Spaziatura [m]", check.maximum_crack_spacing)],
            );
        }
    }
    Ok(())
}

/// The resistance of a section of a steel member, and the class it was checked in.
#[allow(clippy::too_many_arguments)]
pub(crate) fn verify_steel_section(
    model: &AnalysisModel,
    member_index: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    station: f64,
    forces: MemberForces,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<Option<u8>, AnalysisError> {
    let member = &model.members[member_index];
    let section = &model.sections[member.section];
    let design = model.member_verification.get(&member_index).cloned().unwrap_or_default();
    let data = factored_material(model, member)?;
    let material = SteelMaterial { yield_strength: data.yield_strength / confidence_factor(model, data), safety_factor: data.gamma_m0 };
    let shape = crate::SectionShape::of(model, member.section);
    let place = (Some(member_index), None, member.name.as_str());
    let class = match &shape {
        Some(shape) => {
            let class = shape.steel_class(-forces.axial, forces.moment_y, forces.moment_z, material.yield_strength, norm);
            report.answered(place, case, limit_state, VerificationKind::SteelElastic, class)?
        }
        None => Some(None),
    };
    let refused = class.is_none();
    let class = class.flatten();
    match (&shape, class) {
        _ if refused => {}
        (Some(shape), Some(class)) => {
            verify_steel_resistance(place, member_index, case, limit_state, station, shape, section.it, class, &material, forces, &design, report, norm)?
        }
        (None, _) => report.cannot_verify(member_index, case, limit_state, VerificationKind::SteelElastic, UnverifiedReason::UnknownShape),
        (_, None) => report.cannot_verify(member_index, case, limit_state, VerificationKind::SteelElastic, UnverifiedReason::ShapeNotCovered),
    }
    Ok(class)
}

fn verify_steel(
    model: &AnalysisModel,
    member_index: usize,
    member: &Member,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    station: f64,
    forces: MemberForces,
    end_moments: [f64; 2],
    ends: &[[MemberForces; 2]],
    rotation_demand: Result<[f64; 2], UnverifiedReason>,
    // The overstrength of the links comes from the analysis, and the factors given do not count.
    links_computed: bool,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    let section = &model.sections[member.section];
    let design = model.member_verification.get(&member_index).cloned().unwrap_or_default();
    if limit_state.is_service() || stiffness_only(model, limit_state, norm) {
        return Ok(());
    }
    let data = factored_material(model, member)?;
    let stability_material = crate::member_stability_report::steel_stability_material(model, data);
    let shape = crate::SectionShape::of(model, member.section);
    let place = (Some(member_index), None, member.name.as_str());
    let class = verify_steel_section(model, member_index, case, limit_state, station, forces, report, norm)?;
    if design.steel_effective_length.is_some() && (shape.is_none() || class == Some(4)) {
        let reason = if shape.is_none() { UnverifiedReason::UnknownShape } else { UnverifiedReason::SlenderSection };
        report.cannot_verify(member_index, case, limit_state, VerificationKind::SteelStability, reason);
    } else if let Some(shape) = shape.as_ref().filter(|_| design.steel_effective_length.is_some()) {
        let elastic_modulus = model.materials[member.material].elastic_modulus;
        let check = design
            .steel_curve
            .ok_or_else(|| missing(member, "curva di instabilità"))
            .and_then(|_| crate::member_stability_report::steel_axial_buckling(shape, elastic_modulus, &stability_material, &design, -forces.axial, norm));
        if let Some(check) = report.answered(place, case, limit_state, VerificationKind::SteelStability, check)? {
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                VerificationKind::SteelStability,
                check.utilization,
                check.satisfied,
                tr("Stabilità: carico assiale/capacità"),
                vec![
                    value("Carico critico [N]", check.critical_load),
                    value("Capacità [N]", check.capacity),
                    value("Snellezza normalizzata [-]", check.normalized_slenderness),
                ],
            );
        }
    }
    if let Some(panel) = design.steel_panel {
        let check = crate::check_steel_shear_panel(
            &panel,
            &stability_material,
            crate::SteelShearPanelDemand { shear: shear_resultant(forces), moment: dominant_moment(forces), axial_compression: -forces.axial },
            norm,
        );
        if let Some(check) = report.answered(place, case, limit_state, VerificationKind::SteelShearPanel, check)? {
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                VerificationKind::SteelShearPanel,
                check.utilization,
                check.satisfied,
                tr("Pannello a taglio: domanda/capacità"),
                vec![
                    value("Capacità web [N]", check.web_capacity),
                    value("Capacità flange [N]", check.flange_capacity),
                    value("Snellezza [-]", check.slenderness),
                ],
            );
        }
    }
    if let Some(input) = design.steel_ductility {
        let kind = VerificationKind::SteelDuctility;
        // The class of the section goes by the q0 of the member: one under that of the building asks for too little.
        let own = crate::behaviour::steel_q0(model).filter(|_| limit_state == VerificationLimitState::Seismic && !model.project.non_dissipative);
        if let Some(q0) = own.filter(|q0| (q0 - input.q0).abs() > 1.0e-9 && input.q0 > 0.0) {
            let values = vec![value("q0 dell'edificio [-]", q0), value("q0 dell'asta [-]", input.q0)];
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                kind,
                q0 / input.q0,
                q0 <= input.q0,
                tr("Duttilità: q0 dell'edificio/q0 dell'asta"),
                values,
            );
        }
        let ductile = match (member.kind, &shape) {
            (MemberKind::Beam, _) => Ok(Ok(crate::SteelDuctileMember::Beam)),
            (MemberKind::Column, _) => Ok(Ok(crate::SteelDuctileMember::Column)),
            (MemberKind::Brace, Some(shape)) => {
                Ok(crate::steel_ductility::brace_of(model, member, shape, stability_material.yield_strength, &design, input.bracing, norm))
            }
            (MemberKind::Brace, None) => Err(UnverifiedReason::UnknownShape),
            _ => Err(UnverifiedReason::Refused {
                message: trf("{element}: la duttilità dell'acciaio si verifica per travi, colonne e controventi", &[("element", &member.name)]),
            }),
        };
        match ductile {
            Err(reason) => report.cannot_verify(member_index, case, limit_state, kind, reason),
            Ok(ductile) => {
                let input = crate::SteelDuctilityInput {
                    axial_demand: forces.axial.abs(),
                    axial_capacity: section.area * data.yield_strength / confidence_factor(model, data) / data.gamma_m0,
                    ..input
                };
                let answer = ductile.and_then(|ductile| Ok((ductile, crate::check_steel_ductility(&input, ductile, norm)?)));
                if let Some((ductile, check)) = report.answered(place, case, limit_state, kind, answer)? {
                    let class = value("Classe richiesta [-]", f64::from(check.required_section_class));
                    let mut values = vec![value("Rapporto assiale [-]", check.axial_ratio), class];
                    let mut formula = tr("Duttilità: classe e rapporto assiale");
                    if let crate::SteelDuctileMember::Brace { slenderness, tube } = ductile {
                        formula = tr("Duttilità dei controventi: classe, snellezza e spessori");
                        if let Some(slenderness) = slenderness {
                            values.push(value("Snellezza normalizzata [-]", slenderness.value));
                            values.extend(slenderness.least.map(|least| value("Snellezza minima [-]", least)));
                            values.extend(slenderness.greatest.map(|greatest| value("Snellezza massima [-]", greatest)));
                        }
                        if let Some(tube) = tube {
                            values.push(value("Larghezza/spessore [-]", tube.value));
                            values.extend(tube.greatest.map(|greatest| value("Larghezza/spessore massimo [-]", greatest)));
                        }
                    }
                    push_entry(report, member_index, case, limit_state, station, kind, check.utilization, check.satisfied, formula, values);
                }
            }
        }
    }
    if design.steel_hierarchy
        && member.kind == MemberKind::Column
        && (station == 0.0 || station == (model.nodes[member.end].position - model.nodes[member.start].position).len())
    {
        let node = if station == 0.0 { member.start } else { member.end };
        let kind = VerificationKind::SteelHierarchy;
        match steel_hierarchy_capacities(model, node, member_index, ends, norm) {
            Ok(None) => {}
            Ok(Some((input, top))) => {
                let factor = norm.overstrength_factor(CapacityProtected::SteelColumnBending, &model.project.ductility.id()).map_err(AnalysisError::from);
                let answer = factor.and_then(|factor| crate::check_column_hierarchy(&input, factor, norm));
                if let Some(hierarchy) = report.answered((Some(member_index), None, member.name.as_str()), case, limit_state, kind, answer)? {
                    note_last_storey(report, (member_index, case, limit_state, kind), &member.name, &hierarchy, top);
                    push_entry(
                        report,
                        member_index,
                        case,
                        limit_state,
                        station,
                        kind,
                        hierarchy.utilization,
                        hierarchy.satisfied,
                        tr("Gerarchia: colonne e travi in acciaio"),
                        vec![value("Somma colonne [N·m]", hierarchy.column_capacity), value("Richiesta [N·m]", hierarchy.required_capacity)],
                    );
                }
            }
            Err(reason) => report.cannot_verify(member_index, case, limit_state, kind, reason),
        }
    }
    if station == 0.0
        && let Some(input) = design.steel_link
    {
        let length = (model.nodes[member.end].position - model.nodes[member.start].position).len();
        let end_moment_ratio = crate::steel_link::end_moment_ratio(end_moments);
        let check = |rotation_demand: f64| {
            crate::check_steel_link_rotation(&crate::SteelLinkRotationInput { length, rotation_demand, end_moment_ratio, ..input }, norm)
        };
        let kind = VerificationKind::SteelLinkRotation;
        let bounds = |[least, greatest]: [f64; 2]| Ok((check(least)?, check(greatest)?));
        match rotation_demand {
            Err(reason) => report.cannot_verify(member_index, case, limit_state, kind, reason),
            Ok(demand) => match report.answered(place, case, limit_state, kind, bounds(demand))? {
                Some((least, check)) if least.satisfied == check.satisfied => {
                    let values = vec![value("Rotazione [rad]", check.demand), value("Limite [rad]", check.limit)];
                    let formula = tr("Link: rotazione richiesta/limite");
                    push_entry(report, member_index, case, limit_state, station, kind, check.utilization, check.satisfied, formula, values);
                }
                Some(_) => report.cannot_verify(member_index, case, limit_state, kind, UnverifiedReason::MissingData),
                None => {}
            },
        }
    }
    if station == 0.0
        && !links_computed
        && let Some(factors) = design.steel_overstrength
        && let Some(check) = report.answered(
            (Some(member_index), None, member.name.as_str()),
            case,
            limit_state,
            VerificationKind::SteelLinkHomogeneity,
            crate::check_steel_link_homogeneity(&factors, norm),
        )?
    {
        push_entry(
            report,
            member_index,
            case,
            limit_state,
            station,
            VerificationKind::SteelLinkHomogeneity,
            check.utilization,
            check.satisfied,
            tr("Link: omogeneità Ω"),
            vec![value("Ωmin [-]", check.minimum), value("Ωmax [-]", check.maximum)],
        );
    }
    Ok(())
}

/// Section resistance with the moduli, shear areas and class of the real shape:
/// the elastic check always, on the effective section in class 4, and the plastic one in classes 1 and 2.
/// Data given for the member (shear area, plastic moduli) take the place of the calculated ones.
#[allow(clippy::too_many_arguments)]
fn verify_steel_resistance(
    place: (Option<usize>, Option<usize>, &str),
    member_index: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    station: f64,
    shape: &crate::SectionShape,
    torsion_constant: f64,
    class: u8,
    material: &SteelMaterial,
    forces: MemberForces,
    design: &MemberVerificationData,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    let torsion = match shape.unit_torsion_stress(torsion_constant) {
        Some(unit) => unit * forces.torsion.abs(),
        // Below a millionth of the strength over the size of the section it is rounding, not torsion.
        None if forces.torsion.abs() <= 1.0e-6 * material.yield_strength * shape.area.powf(1.5) => 0.0,
        None => {
            report.cannot_verify(member_index, case, limit_state, VerificationKind::SteelElastic, UnverifiedReason::ShapeNotCovered);
            return Ok(());
        }
    };
    let shear = match design.steel_shear_area {
        Some(area) => shear_resultant(forces) / area,
        None => (forces.shear_y * shape.unit_shear_stress(0)).hypot(forces.shear_z * shape.unit_shear_stress(1)),
    };
    let stresses = if class < 4 {
        Ok(Some((forces.axial.abs() / shape.area, shape.maximum_bending_stress(forces.moment_y, forces.moment_z))))
    } else {
        // Each action on its own effective section; bending about the weak axis has none here.
        let lateral = forces.moment_z.abs() * shape.width / (2.0 * shape.iz);
        let effective = shape.i_plates().filter(|_| lateral <= 1.0e-3 * material.yield_strength).map(|plates| {
            let compression = crate::effective_i_section_compression(&plates, material.yield_strength, norm)?;
            let bending = crate::effective_i_section_bending(&plates, material.yield_strength, norm)?;
            let area = if forces.axial < 0.0 { compression.effective_area } else { shape.area };
            Ok((forces.axial.abs() / area, forces.moment_y.abs() / bending.effective_section_modulus + lateral))
        });
        match effective.transpose() {
            Err(AnalysisError::Norm { refusal }) => Err(AnalysisError::Norm { refusal }),
            effective => Ok(effective.ok().flatten()),
        }
    };
    let Some(stresses) = report.answered(place, case, limit_state, VerificationKind::SteelElastic, stresses)? else { return Ok(()) };
    let Some((axial, bending)) = stresses else {
        report.cannot_verify(member_index, case, limit_state, VerificationKind::SteelElastic, UnverifiedReason::SlenderSection);
        return Ok(());
    };
    let elastic = crate::steel::steel_elastic_check(material, axial, bending, shear + torsion, norm);
    let Some(elastic) = report.answered(place, case, limit_state, VerificationKind::SteelElastic, elastic)? else { return Ok(()) };
    let stress = vec![
        value("Tensione equivalente [Pa]", elastic.equivalent_stress),
        value("Resistenza [Pa]", elastic.design_strength),
        value("Classe della sezione [-]", f64::from(class)),
    ];
    let calculated = shape.moduli().plastic.filter(|_| class <= 2);
    let moduli = [design.steel_plastic_modulus_y.or(calculated.map(|moduli| moduli[0])), design.steel_plastic_modulus_z.or(calculated.map(|moduli| moduli[1]))];
    let areas = design.steel_shear_area.map_or_else(|| shape.shear_areas(norm), |area| Ok(Some([area; 2])));
    let Some(areas) = report.answered(place, case, limit_state, VerificationKind::SteelPlastic, areas)? else { return Ok(()) };
    if class <= 2
        && let ([Some(plastic_modulus_y), Some(plastic_modulus_z)], Some(areas)) = (moduli, areas)
    {
        let yield_shear = norm.steel_plate_shear(1.0, material.yield_strength, material.safety_factor).map_err(AnalysisError::from);
        let Some(yield_shear) = report.answered(place, case, limit_state, VerificationKind::SteelPlastic, yield_shear)? else { return Ok(()) };
        let shear_ratio = (forces.shear_y / (areas[0] * yield_shear)).hypot(forces.shear_z / (areas[1] * yield_shear)) + torsion / yield_shear;
        let check = crate::steel::steel_plastic_check(
            &crate::PlasticSteelSection { area: shape.area, plastic_modulus_y, plastic_modulus_z, shear_area: areas[1] },
            material,
            SteelDemand { axial: forces.axial, moment_y: forces.moment_y, moment_z: forces.moment_z, shear_y: forces.shear_y, shear_z: forces.shear_z },
            areas[1] * yield_shear,
            shear_ratio,
            norm,
        );
        let Some(check) = report.answered(place, case, limit_state, VerificationKind::SteelPlastic, check)? else { return Ok(()) };
        push_entry(
            report,
            member_index,
            case,
            limit_state,
            station,
            VerificationKind::SteelPlastic,
            check.interaction.max(check.shear_ratio),
            check.satisfied,
            tr("Plastica: interazione N–M–V"),
            // The elastic check is an alternative, so its stress is only reported.
            [vec![value("Interazione [-]", check.interaction), value("Rapporto di taglio [-]", check.shear_ratio)], stress].concat(),
        );
    } else {
        push_entry(
            report,
            member_index,
            case,
            limit_state,
            station,
            VerificationKind::SteelElastic,
            elastic.utilization,
            elastic.satisfied,
            tr("Von Mises: tensione equivalente/resistenza"),
            stress,
        );
    }
    Ok(())
}

/// What bends a steel member: the modulus that the code gives its hinges, by the strength.
pub(crate) struct SteelBending {
    pub member: usize,
    pub strength: f64,
    /// About y and about z.
    pub moduli: [Result<f64, UnverifiedReason>; 2],
    pub web_share: Option<f64>,
}

/// Under `forces`, that give a column its class.
pub(crate) fn steel_bending(model: &AnalysisModel, index: usize, forces: MemberForces, norm: &dyn NormPlugin) -> Result<SteelBending, UnverifiedReason> {
    let member = &model.members[index];
    let refused = |error: AnalysisError| UnverifiedReason::refused(&member.name, &error);
    let data = hierarchy_material(model, member, crate::MaterialKind::Steel)?;
    if let Some(datum) = missing_factor(model, data) {
        return Err(refused(missing(member, datum)));
    }
    let strength = data.yield_strength / confidence_factor(model, data) / data.gamma_m0;
    let shape = crate::SectionShape::of(model, member.section);
    let class = |shape: &crate::SectionShape| shape.steel_class(-forces.axial, forces.moment_y, forces.moment_z, data.yield_strength, norm);
    // A class the code does not give leaves the section without the rules of the first two.
    let doubly_symmetric = |shape: &&crate::SectionShape| shape.kind == crate::ProfileKind::I && matches!(class(shape), Ok(Some(1 | 2)));
    let web_share = shape.as_ref().filter(doubly_symmetric).map(|shape| (shape.area - 2.0 * shape.width * shape.flange) / shape.area);
    let design = model.member_verification.get(&index);
    let given = design.map_or([None; 2], |design| [design.steel_plastic_modulus_y, design.steel_plastic_modulus_z]);
    let beam = member.kind == MemberKind::Beam;
    let modulus = |axis: usize| {
        let datum = ["modulo plastico intorno all'asse forte", "modulo plastico intorno all'asse debole"][axis];
        let absent = || refused(missing(member, datum));
        if let Some(given) = given[axis] {
            return Ok(given);
        }
        let shape = shape.as_ref().ok_or_else(absent)?;
        let class = if beam {
            let mut bent = [0.0; 2];
            bent[axis] = shape.moduli().elastic[axis] * data.yield_strength;
            // The code says whether it wants the class of a beam.
            shape.steel_class(0.0, bent[0], bent[1], data.yield_strength, norm).ok().flatten()
        } else {
            Some(class(shape).map_err(refused)?.ok_or(UnverifiedReason::ShapeNotCovered)?)
        };
        match norm.steel_hinge_modulus(beam, class).map_err(|refusal| refused(refusal.into()))? {
            Some(SteelHingeModulus::Plastic) => shape.moduli().plastic.map(|moduli| moduli[axis]).ok_or_else(absent),
            Some(SteelHingeModulus::Elastic) => Ok(shape.moduli().elastic[axis]),
            None => Err(UnverifiedReason::SlenderSection),
        }
    };
    let moduli = [modulus(0), modulus(1)];
    Ok(SteelBending { member: index, strength, moduli, web_share })
}

/// The two sums ΣMc,pl,Rd and ΣMb,pl,Rd at a beam-column node of steel, for the worst direction and sense: Mpl,Rd = Wpl·fy/γM0 (Wel in class 3) about
/// the axis really bent, that of a column by the share the code leaves to it beside the axial force.
fn steel_hierarchy_capacities(
    model: &AnalysisModel,
    node: usize,
    column: usize,
    ends: &[[MemberForces; 2]],
    norm: &dyn NormPlugin,
) -> Result<Option<(crate::ColumnHierarchyInput, Option<Clause>)>, UnverifiedReason> {
    let read = |index: usize, station: usize| {
        let forces = ends[index][station];
        steel_bending(model, index, forces, norm)
    };
    let capacity = |end: &SteelBending, axial: Option<f64>, towards: [f64; 2]| {
        let member = &model.members[end.member];
        // A push along z bends about y and one along y about z.
        let length = towards[0].hypot(towards[1]);
        let shares = [towards[1].abs() / length, towards[0].abs() / length].map(|share| if share > crate::column_hierarchy::ALIGNED { share } else { 0.0 });
        let mut moments = [f64::INFINITY; 2];
        for axis in [0, 1].into_iter().filter(|axis| shares[*axis] > 0.0) {
            moments[axis] = end.moduli[axis].clone()? * end.strength;
        }
        let Some(axial) = axial else {
            // Both hinges at once: no domain of the section gives the beam more.
            return Ok([0, 1].into_iter().filter(|axis| shares[*axis] > 0.0).map(|axis| moments[axis] * shares[axis]).sum());
        };
        let refused = |refusal: Refusal| UnverifiedReason::refused(&member.name, &refusal.into());
        let ratio = axial.abs() / (model.sections[member.section].area * end.strength);
        for axis in [0, 1].into_iter().filter(|axis| shares[*axis] > 0.0) {
            moments[axis] *= norm.steel_moment_left_by_axial(ratio, axis == 1, end.web_share).map_err(refused)?;
        }
        let alone = (moments[0] / shares[0]).min(moments[1] / shares[1]);
        if shares.contains(&0.0) || alone <= 0.0 {
            return Ok(alone);
        }
        // Oblique: the moment that uses up the interaction of the code between the two axes.
        let (mut low, mut high) = (0.0, alone);
        for _ in 0..60 {
            let middle = (low + high) / 2.0;
            let used = norm.steel_plastic_interaction(0.0, [0, 1].map(|axis| middle * shares[axis] / moments[axis])).map_err(refused)?;
            if used <= 1.0 { low = middle } else { high = middle }
        }
        Ok(low)
    };
    let top = |single_storey: bool| norm.hierarchy_at_last_storey(CapacityProtected::SteelColumnBending, single_storey);
    crate::column_hierarchy::node_capacities(model, node, column, ends, top, read, capacity, norm)
}

/// Bending with axial force, then shear with torsion, of a rectangular or round timber section.
#[allow(clippy::too_many_arguments)]
fn verify_timber_resistance(
    model: &AnalysisModel,
    member_index: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    station: f64,
    forces: MemberForces,
    shape: &crate::SectionShape,
    timber_shape: TimberSectionShape,
    material: &TimberMaterial,
    design: &MemberVerificationData,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    let member = &model.members[member_index];
    let torsion_constant = model.sections[member.section].it;
    let shear_strength = material.shear_strength;
    let (width, height) = (shape.width, shape.height);
    let combined_section = TimberCombinedSection { area: shape.area, section_modulus_y: 2.0 * shape.iy / height, section_modulus_z: 2.0 * shape.iz / width };
    let demand = TimberCombinedDemand { axial: forces.axial, moment_y: forces.moment_y, moment_z: forces.moment_z };
    let place = (Some(member_index), None, member.name.as_str());
    let combined = if design.timber_size_factor {
        crate::check_timber_combined_with_size_factor(
            &combined_section,
            material,
            model.project.timber_service_class,
            model.project.timber_load_duration,
            timber_shape,
            demand,
            height,
            design.timber_column_type.unwrap_or_default(),
            norm,
        )
        .map(|check| {
            (
                check.utilization,
                check.satisfied,
                vec![
                    value("Interazione Y [-]", check.interaction_y),
                    value("Interazione Z [-]", check.interaction_z),
                    value("Fattore dimensionale [-]", check.size_factor),
                ],
            )
        })
    } else {
        check_timber_combined(&combined_section, material, model.project.timber_service_class, model.project.timber_load_duration, timber_shape, demand, norm)
            .map(|check| {
                (
                    check.utilization,
                    check.satisfied,
                    vec![value("Interazione Y [-]", check.interaction_y), value("Interazione Z [-]", check.interaction_z), value("kmod [-]", check.kmod)],
                )
            })
    };
    if let Some((utilization, satisfied, values)) = report.answered(place, case, limit_state, VerificationKind::TimberCombined, combined)? {
        push_entry(
            report,
            member_index,
            case,
            limit_state,
            station,
            VerificationKind::TimberCombined,
            utilization,
            satisfied,
            tr("Legno: interazione assiale e flessione"),
            values,
        );
    }

    // Shear stress on the width left by the cracks. Without a declared timber type the solid value applies.
    let crack_factor =
        norm.timber_crack_factor(shear_strength, design.timber_column_type.unwrap_or(crate::TimberColumnType::Solid)).map_err(AnalysisError::from);
    // Greatest shear stress of the solid section: 3/2 V/A for a rectangle, 4/3 V/A for a circle.
    let peak = if timber_shape == TimberSectionShape::Circular { 4.0 / 3.0 } else { 1.5 };
    let shear = crack_factor.and_then(|crack_factor| {
        crate::check_timber_shear_torsion(
            &crate::TimberShearSection { shape: timber_shape, width: width.min(height), depth: width.max(height) },
            material,
            model.project.timber_service_class,
            model.project.timber_load_duration,
            crate::TimberShearDemand {
                shear_stress: peak * shear_resultant(forces) / (crack_factor * shape.area),
                torsional_stress: forces.torsion * shape.unit_torsion_stress(torsion_constant).unwrap_or(0.0),
            },
            norm,
        )
    });
    if let Some(shear) = report.answered(place, case, limit_state, VerificationKind::TimberShearTorsion, shear)? {
        push_entry(
            report,
            member_index,
            case,
            limit_state,
            station,
            VerificationKind::TimberShearTorsion,
            shear.utilization,
            shear.satisfied,
            tr("Legno: taglio² + torsione"),
            vec![
                value("Utilizzo taglio [-]", shear.shear_utilization),
                value("Utilizzo torsione [-]", shear.torsion_utilization),
                value("Interazione [-]", shear.interaction),
            ],
        );
    }
    Ok(())
}

fn verify_timber(
    model: &AnalysisModel,
    member_index: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    station: f64,
    forces: MemberForces,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    let member = &model.members[member_index];
    let section = &model.sections[member.section];
    let design = model.member_verification.get(&member_index).cloned().unwrap_or_default();
    if limit_state.is_service() || stiffness_only(model, limit_state, norm) {
        return Ok(());
    }
    let data = factored_material(model, member)?;
    let material = TimberMaterial::of(data);
    let known = crate::SectionShape::of(model, member.section);
    let timber_shape = match known.as_ref().map(|shape| shape.kind) {
        Some(crate::ProfileKind::Rectangle) => Some(TimberSectionShape::Rectangular),
        Some(crate::ProfileKind::Circle) => Some(TimberSectionShape::Circular),
        _ => None,
    };
    if let Some((shape, timber_shape)) = known.as_ref().zip(timber_shape) {
        verify_timber_resistance(model, member_index, case, limit_state, station, forces, shape, timber_shape, &material, &design, report, norm)?;
    } else {
        let reason = if known.is_none() { UnverifiedReason::UnknownShape } else { UnverifiedReason::ShapeNotCovered };
        for kind in [VerificationKind::TimberCombined, VerificationKind::TimberShearTorsion] {
            report.cannot_verify(member_index, case, limit_state, kind, reason.clone());
        }
    }
    let place = (Some(member_index), None, member.name.as_str());
    let lengths = crate::timber_effective_length::timber_free_lengths(model, member_index, &design, norm);
    let lengths = report.answered(place, case, limit_state, VerificationKind::TimberColumnStability, lengths)?.flatten();
    if let Some(message) = lengths.and_then(|lengths| lengths.note()) {
        let (member, kind) = (Some(member_index), VerificationKind::TimberColumnStability);
        report.note(VerificationNote { member, shell: None, case, limit_state, kind, utilization: None, message, not_asked: Vec::new() });
    }
    let lengths = lengths.map(|lengths| lengths.lengths);
    if let Some(effective_lengths) = lengths {
        let check = crate::check_timber_column(
            &crate::TimberColumnSection { area: section.area, radius_y: (section.iy / section.area).sqrt(), radius_z: (section.iz / section.area).sqrt() },
            &material,
            model.project.timber_service_class,
            model.project.timber_load_duration,
            design.timber_column_type.unwrap_or(crate::TimberColumnType::Solid),
            effective_lengths,
            -forces.axial,
            norm,
        );
        if let Some(check) = report.answered(place, case, limit_state, VerificationKind::TimberColumnStability, check)? {
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                VerificationKind::TimberColumnStability,
                check.utilization,
                check.satisfied,
                tr("Legno: compressione con instabilità"),
                vec![
                    value("Capacità [N]", check.capacity),
                    value("Riduzione [-]", check.reduction_factor),
                    value("Snellezza Y [-]", check.relative_slenderness_y),
                    value("Snellezza Z [-]", check.relative_slenderness_z),
                ],
            );
        }
    }
    crate::member_stability_report::verify_timber_stability(
        model,
        member_index,
        case,
        limit_state,
        station,
        forces,
        known.as_ref().zip(timber_shape),
        lengths,
        &material,
        &design,
        report,
        norm,
    )?;
    crate::member_stability_report::verify_timber_beam(
        model,
        member_index,
        case,
        limit_state,
        station,
        forces,
        known.as_ref(),
        &material,
        &design,
        report,
        norm,
    )
}

fn verify_masonry(
    model: &AnalysisModel,
    member_index: usize,
    member: &Member,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    station: f64,
    length: f64,
    forces: MemberForces,
    forces_at: &mut dyn FnMut(f64) -> Result<MemberForces, AnalysisError>,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), NoLine> {
    if limit_state.is_service() || stiffness_only(model, limit_state, norm) {
        return Ok(());
    }
    let section = &model.sections[member.section];
    let Some((width, height)) = crate::SectionShape::rectangle(model, member.section) else {
        let reason = if crate::SectionShape::of(model, member.section).is_none() { UnverifiedReason::UnknownShape } else { UnverifiedReason::ShapeNotCovered };
        return Err(reason.into());
    };
    // The plane of the wall is that of its longer side: z when the height is, y otherwise.
    let upright = height >= width;
    let (thickness, wall_length) = (width.min(height), width.max(height));
    let (moment, moment_out) = if upright { (forces.moment_y, forces.moment_z) } else { (forces.moment_z, forces.moment_y) };
    let (shear, shear_out) = if upright { (forces.shear_z, forces.shear_y) } else { (forces.shear_y, forces.shear_z) };
    let data = factored_material(model, member)?;
    let (material, diagonal) = crate::masonry_state::strengths(model, member_index, data, data.masonry_safety_factor, norm);
    // What betters the wall does not better its blocks, whose strength holds the shear.
    let sheared = crate::MasonryMaterial { compression_strength: data.masonry_compression_strength, ..material };
    let axial_compression = -forces.axial;
    let place = (Some(member_index), None, member.name.as_str());
    let mortar = crate::frcm_wall::FrcmWall::of(model, member_index, limit_state, norm)?;
    let polymer = crate::polymer_wall::PolymerWall::of(model, member_index, limit_state, station.min(length - station).max(0.0), norm)?;
    let design = model.member_verification.get(&member_index).cloned().unwrap_or_default();
    let glued = mortar.is_some() || polymer.is_some();
    let beam = crate::MasonryCouplingBeamSection { length: wall_length, thickness, span: length };
    let held = crate::masonry_spandrel::held_spandrel(model, member_index, &design, &material, diagonal, glued, norm)?;
    // In a pushover the hinges have the strengths of the wall in its plane.
    let by_its_law = crate::masonry_hinge::follows_its_law(model, member_index);
    if by_its_law {
        let message = trf("{element}: flessione e taglio nel piano sono nelle leggi delle sue cerniere", &[("element", &member.name)]);
        let kind = VerificationKind::MasonryInPlane;
        report.note(VerificationNote { member: Some(member_index), shell: None, case, limit_state, kind, utilization: None, message, not_asked: Vec::new() });
    }
    let told = |report: &mut VerificationReport, kind, text: &'static str| {
        let message = trf(text, &[("element", &member.name)]);
        report.note(VerificationNote { member: Some(member_index), shell: None, case, limit_state, kind, utilization: None, message, not_asked: Vec::new() });
    };
    // The text has the bars of the piers of a new masonry, and gives their strengths for the earthquake.
    let bars = design.masonry_reinforcement.filter(|_| !design.masonry_coupling && !glued && !crate::masonry_state::is_existing(model, data));
    let reinforced = match bars.filter(|_| limit_state.seismic().is_some()) {
        Some(bars) => {
            let wall = ReinforcedWall::designed([wall_length, thickness], material, bars, norm);
            report.answered(place, case, limit_state, VerificationKind::MasonryInPlane, wall)?.flatten()
        }
        None => None,
    };
    if design.masonry_reinforcement.is_some() && reinforced.is_none() {
        let text = "{element}: l'armatura della muratura non conta in queste verifiche, conta per i maschi nuovi sotto sisma con la resistenza caratteristica delle barre";
        told(report, VerificationKind::MasonryResistance, text);
    }
    let across = match &reinforced {
        Some(wall) => report.answered(place, case, limit_state, VerificationKind::MasonryFlexural, wall.across())?.flatten(),
        None => None,
    };
    if reinforced.is_some() && across.is_none() {
        let text = "{element}: manca la posizione delle barre nello spessore, fuori piano conta la sola muratura";
        told(report, VerificationKind::MasonryFlexural, text);
    }
    if let Some(bars) = bars.filter(|_| station == 0.0) {
        let kind = VerificationKind::MasonryDetailing;
        let checks = norm.masonry_reinforcement_detailing(&bars.in_wall([wall_length, thickness])).map_err(AnalysisError::from);
        let place_of_bars = crate::rc_detailing_report::Place { model, member: member_index, case, limit_state, station };
        for check in report.answered(place, case, limit_state, kind, checks)?.unwrap_or_default() {
            place_of_bars.push_one(report, kind, &check);
        }
        let text = "{element}: diametri, ancoraggi, sovrapposizioni e barre intermedie dell'armatura della muratura non verificati, non sono nei dati";
        told(report, kind, text);
    }
    let dissipative = limit_state == VerificationLimitState::Seismic && !model.project.non_dissipative && !by_its_law;
    let capacity_shear = match reinforced.as_ref().filter(|_| dissipative) {
        Some(wall) if model.project.masonry_capacity_design => {
            let end = |forces: MemberForces| [-forces.axial, if upright { forces.moment_y } else { forces.moment_z }];
            let ends = [end(forces_at(0.0)?), end(forces_at(length)?)];
            let factor = norm.overstrength_factor(CapacityProtected::MasonryWallShear, &model.project.ductility.id()).map_err(AnalysisError::from);
            let answer = factor.and_then(|factor| wall.capacity_shear(shear, ends, factor, norm));
            report.answered(place, case, limit_state, VerificationKind::MasonryResistance, answer)?
        }
        Some(_) => {
            let text = "{element}: taglio dell'analisi, la progettazione in capacità della muratura armata non è dichiarata";
            told(report, VerificationKind::MasonryResistance, text);
            None
        }
        None => None,
    };
    // Along its axis a spandrel has the strength of the masonry along the joints.
    let material = held.as_ref().map_or(material, |held| held.material);
    let held = held
        .filter(|held| !held.hold.is_none())
        .map(|held| {
            crate::check_held_masonry_coupling_beam(&beam, &material, crate::MasonryCouplingBeamDemand { axial_compression, moment, shear }, &held.hold, norm)
        })
        .transpose()?;
    let said_of_it = match &design.masonry_spandrel {
        Some(_) if !design.masonry_coupling => Some(tr("i dati della fascia non contano su un'asta che non è una trave di accoppiamento")),
        Some(spandrel) if spandrel.tie.is_some() && spandrel.tie().is_none() => {
            Some(tr("l'elemento teso della fascia non è tenuto alle estremità e non conta"))
        }
        _ => None,
    };
    if let Some(line) = said_of_it {
        let (message, kind) = (format!("{}: {line}", member.name), VerificationKind::MasonryCoupling);
        report.note(VerificationNote { member: Some(member_index), shell: None, case, limit_state, kind, utilization: None, message, not_asked: Vec::new() });
    }
    // A wrap raises the strength in compression alone.
    let design_strength = material.compression_strength / material.safety_factor;
    let wrapped = (member_index, case, limit_state, VerificationKind::MasonryResistance);
    let confined = Wrapping::read(model, wrapped, report, norm)
        .and_then(|wrap| wrap.confinement(wrapped, Some(false), [width, height], design_strength, report))
        .filter(|core| core.holds(axial_compression, forces.moment_y, forces.moment_z));
    let confined_strength = confined.map_or(material.compression_strength, |core| core.strength * material.safety_factor);
    let core_value = confined.map(|core| value("Resistenza del nucleo confinato [Pa]", core.strength));
    let resistance = crate::check_confined_masonry_section(
        &crate::MasonrySection { area: section.area, thickness, free_height: length },
        &material,
        confined_strength,
        crate::MasonryDemand { axial_compression, shear: 0.0 },
        norm,
    );
    // Across its thickness a part of a vault has checks of its own.
    let vault = mortar.as_ref().is_some_and(|mortar| mortar.is_vault());
    let wall = crate::frcm_wall::BareWall {
        length: wall_length,
        thickness,
        height: length,
        design_strength: material.compression_strength / material.safety_factor,
        safety_factor: material.safety_factor,
    };
    // Shear in and out of the plane, each on the part its own moment leaves compressed.
    let ratio = |demand: f64, capacity: f64| if demand == 0.0 { 0.0 } else { demand.abs() / capacity };
    let shear_capacity = |length, thickness, moment| crate::masonry_shear_capacity(length, thickness, &sheared, axial_compression, moment, norm);
    let in_plane_check = || {
        crate::check_masonry_in_plane(
            &crate::MasonryInPlaneSection { length: wall_length, thickness },
            &crate::MasonryMaterial { compression_strength: confined_strength, ..material },
            crate::MasonryInPlaneDemand { axial_compression: axial_compression.max(0.0), moment },
            norm,
        )
    };
    let compressed_shear = |polymer: &crate::polymer_wall::PolymerWall, length, compression| {
        let compression = polymer.pressing(compression);
        crate::masonry_shear_capacity(length, thickness, &sheared, compression, 0.0, norm)
    };
    let bare_moment = || in_plane_check().map(|check| check.moment_capacity);
    // What holds a spandrel without compression says nothing of the forces across it.
    let least_shear = 1.0e-9 * material.shear_strength * section.area;
    let across_open = held.is_some() && axial_compression <= 0.0;
    let cracked_shear = || {
        if design.masonry_coupling {
            return Ok(None);
        }
        let cracking = crate::masonry_spandrel::cracking(member, data, design.masonry_state.as_ref(), &material, diagonal, norm)?;
        cracking.map(|cracking| cracking.shear([wall_length, thickness, length], axial_compression / section.area, norm)).transpose()
    };
    let in_plane_shear = || {
        if let Some(wall) = &reinforced {
            return wall.shear(axial_compression, norm);
        }
        if let Some(held) = &held {
            return Ok(held.shear_capacity);
        }
        let sliding = shear_capacity(wall_length, thickness, moment)?;
        let cracked = cracked_shear()?.unwrap_or(f64::INFINITY);
        let bare = sliding.min(cracked);
        if let Some(polymer) = &polymer {
            let compressed = |length, compression| compressed_shear(polymer, length, compression);
            let bent = crate::polymer_wall::BentWall { bare: bare_moment()?, moment, axial_compression };
            let shear = polymer.shear(&wall, &bent, sliding, &compressed)?;
            // Only level strips cross the diagonal cracks: they add to what the masonry has.
            return Ok(if polymer.crosses_cracks() { shear - (sliding - bare) } else { shear.min(cracked) });
        }
        mortar.as_ref().map_or(Ok(bare), |mortar| mortar.shear(&wall, bare))
    };
    let resistance = resistance.and_then(|check| {
        // A net tension has the strength that the code gives to it.
        let axial_ratio = if let Some(held) = held.as_ref().filter(|_| axial_compression < 0.0) {
            held.flexural.axial_utilization
        } else if axial_compression < 0.0 && reinforced.is_some() {
            // The bars carry it, in the checks of the bending.
            0.0
        } else if axial_compression < -1.0e-9 * check.compression_capacity {
            -axial_compression / (norm.masonry_tension_strength()? * section.area)
        } else {
            check.compression_utilization
        };
        let across = if vault || across_open { f64::INFINITY } else { shear_capacity(thickness, wall_length, moment_out)? };
        Ok((check, axial_ratio, in_plane_shear()?, across))
    });
    // Without the strength of the blocks the code holds the shear to a lower one, that may be the least.
    let unbound = crate::MasonryMaterial { block_strength: Some(f64::MAX), ..sheared };
    let held_low = |length, thickness, moment| {
        let more = crate::masonry_shear_capacity(length, thickness, &unbound, axial_compression, moment, norm);
        matches!((shear_capacity(length, thickness, moment), more), (Ok(held), Ok(more)) if more > held)
    };
    if across_open && shear_out.abs() > least_shear {
        let message = trf("{element}: taglio fuori piano di una fascia senza compressione, la sua resistenza non è definita", &[("element", &member.name)]);
        report.cannot_verify(member_index, case, limit_state, VerificationKind::MasonryResistance, UnverifiedReason::Refused { message });
    }
    let across_too = !vault && !across_open && shear_out != 0.0 && held_low(thickness, wall_length, moment_out);
    if material.block_strength.is_none() && (held.is_none() && held_low(wall_length, thickness, moment) || across_too) {
        let message =
            trf("{element}: resistenza dei blocchi non data, il limite del taglio è preso sulla resistenza della muratura", &[("element", &member.name)]);
        let kind = VerificationKind::MasonryResistance;
        report.note(VerificationNote { member: Some(member_index), shell: None, case, limit_state, kind, utilization: None, message, not_asked: Vec::new() });
    }
    let mut pulled_apart = false;
    if let Some((check, axial_ratio, capacity, capacity_out)) = report.answered(place, case, limit_state, VerificationKind::MasonryResistance, resistance)? {
        pulled_apart = axial_compression < 0.0 && axial_ratio > 1.0;
        let demand = if by_its_law { 0.0 } else { capacity_shear.unwrap_or(shear) };
        let cracked_across = across.is_some() && capacity_out == 0.0 && shear_out.abs() > least_shear;
        if cracked_across {
            let message = trf("{element}: taglio fuori piano di una muratura armata fessurata, la sua resistenza non è definita", &[("element", &member.name)]);
            report.cannot_verify(member_index, case, limit_state, VerificationKind::MasonryResistance, UnverifiedReason::Refused { message });
        }
        let shear_ratio = ratio(demand, capacity).hypot(if cracked_across { 0.0 } else { ratio(shear_out, capacity_out) });
        push_entry(
            report,
            member_index,
            case,
            limit_state,
            station,
            VerificationKind::MasonryResistance,
            axial_ratio.max(shear_ratio),
            axial_ratio.max(shear_ratio) <= 1.0 && check.satisfied,
            tr("Muratura: compressione e taglio"),
            [value("N capacità [N]", check.compression_capacity), value("V capacità [N]", capacity), value("Snellezza [-]", check.slenderness)]
                .into_iter()
                .chain(core_value)
                .chain(cracked_shear().ok().flatten().map(|shear| value("V fessurazione diagonale [N]", shear)))
                .chain(capacity_shear.map(|shear| value("V dalla progettazione in capacità [N]", shear)))
                .collect(),
        );
    }
    // None where the section cannot carry the axial force.
    let bent = |report: &mut VerificationReport, wall: &ReinforcedWall, moment: f64, kind, formula: &str| {
        if let Some(capacity) = report.answered(place, case, limit_state, kind, wall.moment(axial_compression, norm))? {
            let utilization = capacity.map_or(f64::INFINITY, |capacity| ratio(moment, capacity));
            let values = vec![value("M capacità [N·m]", capacity.unwrap_or(0.0))];
            push_entry(report, member_index, case, limit_state, station, kind, utilization, utilization <= 1.0, formula, values);
        }
        Ok::<_, AnalysisError>(())
    };
    if let Some(wall) = &across {
        bent(report, wall, moment_out, VerificationKind::MasonryFlexural, tr("Muratura armata: N e M fuori piano"))?;
    } else if axial_compression > 0.0 && !vault {
        let flexural = crate::check_confined_masonry_flexural(
            &crate::MasonryFlexuralSection { area: section.area, thickness, free_height: length, story_height: length },
            &material,
            confined_strength,
            crate::MasonryFlexuralDemand { axial_compression, moment: moment_out, load_eccentricity: 0.0 },
            norm,
        );
        if let Some(flexural) = report.answered(place, case, limit_state, VerificationKind::MasonryFlexural, flexural)? {
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                VerificationKind::MasonryFlexural,
                flexural.utilization,
                flexural.satisfied,
                tr("Muratura: eccentricità esecuzione e mezzeria"),
                vec![
                    value("Eccentricità estremo [m]", flexural.end_eccentricity),
                    value("Eccentricità mezzeria [m]", flexural.middle_eccentricity),
                    value("Riduzione [-]", flexural.reduction_factor),
                    value("Capacità [N]", flexural.capacity),
                ],
            );
        }
    }
    // Pulled beyond its strength it is not satisfied already; else nothing says what carries the moment.
    let least_moment = 1.0e-9 * design_strength * section.area * thickness;
    if axial_compression <= 0.0 && moment_out.abs() > least_moment && !pulled_apart && !vault && across.is_none() {
        let message = trf("{element}: flessione fuori piano senza compressione, l'eccentricità non è definita", &[("element", &member.name)]);
        report.cannot_verify(member_index, case, limit_state, VerificationKind::MasonryFlexural, UnverifiedReason::Refused { message });
    }
    let in_plane = held.map_or_else(in_plane_check, |held| Ok(held.flexural)).and_then(|check| {
        let compression = axial_compression.max(0.0);
        let capacity = match (&mortar, &polymer) {
            (Some(mortar), _) => mortar.moment(&wall, check.moment_capacity, compression)?,
            (None, Some(polymer)) => polymer.moment(&wall, check.moment_capacity, compression)?,
            (None, None) => return Ok(check),
        };
        Ok(check.with_moment_capacity(moment, capacity))
    });
    if let Some(wall) = reinforced.as_ref().filter(|_| !by_its_law) {
        bent(report, wall, moment, VerificationKind::MasonryInPlane, tr("Muratura armata: N e M nel piano"))?;
    }
    let in_plane =
        if by_its_law || reinforced.is_some() { None } else { report.answered(place, case, limit_state, VerificationKind::MasonryInPlane, in_plane)? };
    if let Some(in_plane) = in_plane {
        push_entry(
            report,
            member_index,
            case,
            limit_state,
            station,
            VerificationKind::MasonryInPlane,
            in_plane.utilization,
            in_plane.satisfied,
            tr("Muratura: N e M nel piano"),
            vec![
                value("Lunghezza compressa [m]", in_plane.compressed_length),
                value("Eccentricità [m]", in_plane.eccentricity),
                value("M capacità [N·m]", in_plane.moment_capacity),
            ],
        );
    }
    if mortar.is_some() || polymer.is_some() {
        let kind = VerificationKind::MasonryAcross;
        let compressed = |depth, compression| crate::masonry_shear_capacity(depth, wall_length, &sheared, compression, 0.0, norm);
        let [start, end] = [member.start, member.end].map(|node| model.nodes[node].position.z);
        let section = crate::wall_across::AcrossSection {
            above: if end >= start { length - station } else { station },
            weight: model.materials[member.material].density * crate::seismic_input::GRAVITY * section.area * length,
            axial_compression,
            cohesion: material.shear_strength / material.safety_factor,
        };
        let of_mortar = match &mortar {
            Some(mortar) if vault => {
                let [_, y, z] = crate::solver::member_axes(model, member);
                let axis = if upright { y } else { z };
                let towards = |centre: crate::V3| (centre - model.nodes[member.start].position).dot(axis);
                let of = |station, forces: MemberForces| crate::frcm_wall::VaultSection {
                    station,
                    axial_compression: -forces.axial,
                    moment: if upright { forces.moment_z } else { forces.moment_y },
                    shear: if upright { forces.shear_y } else { forces.shear_z },
                };
                let step = 1.0e-3 * length;
                let [before, after] = [(station - step).max(0.0), (station + step).min(length)];
                let beside = [of(before, forces_at(before)?), of(after, forces_at(after)?)];
                mortar.vault(&wall, &of(station, forces), &beside, &towards, &compressed)
            }
            Some(mortar) => mortar.across(&wall, &section, &compressed),
            None => Vec::new(),
        };
        let of_polymer = polymer.iter().flat_map(|polymer| polymer.across(&wall, &section, &compressed));
        for answer in of_mortar.into_iter().chain(of_polymer) {
            if let Some(row) = report.answered(place, case, limit_state, kind, answer)? {
                push_entry(report, member_index, case, limit_state, station, kind, row.ratio, row.ratio <= 1.0, row.formula, row.values);
            }
        }
    }
    if station == 0.0 {
        let kind = VerificationKind::MasonryCoupling;
        let weight = model.materials[member.material].density * crate::seismic_input::GRAVITY * thickness;
        let of_mortar = mortar.iter().flat_map(|mortar| mortar.lintel(&wall));
        for answer in of_mortar.chain(polymer.iter().flat_map(|polymer| polymer.lintel(&wall, weight))) {
            if let Some(row) = report.answered(place, case, limit_state, kind, answer)? {
                push_entry(report, member_index, case, limit_state, length / 2.0, kind, row.ratio, row.ratio <= 1.0, row.formula, row.values);
            }
        }
    }
    if let Some(load) = design.masonry_concentrated {
        let concentrated = crate::check_masonry_concentrated_load(
            &crate::MasonryBearingSection { wall_length, wall_height: length, thickness },
            &material,
            crate::MasonryConcentratedLoad { force: axial_compression.abs(), ..load },
            norm,
        );
        if let Some(concentrated) = report.answered(place, case, limit_state, VerificationKind::MasonryConcentrated, concentrated)? {
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                VerificationKind::MasonryConcentrated,
                concentrated.utilization,
                concentrated.satisfied,
                tr("Muratura: carico concentrato/area efficace"),
                vec![value("Area efficace [m²]", concentrated.effective_area), value("Capacità [N]", concentrated.capacity)],
            );
        }
    }
    if design.masonry_coupling && !by_its_law {
        let demand = crate::MasonryCouplingBeamDemand { axial_compression: axial_compression.max(0.0), moment, shear };
        let coupling = held.map_or_else(|| crate::check_masonry_coupling_beam(&beam, &material, demand, norm), Ok).and_then(|bare| {
            if let Some(mortar) = &mortar {
                return mortar.coupling(&wall, &demand, &bare);
            }
            let Some(polymer) = &polymer else { return Ok(bare) };
            polymer.coupling(&wall, &demand, &bare, &|length, compression| compressed_shear(polymer, length, compression))
        });
        if let Some(coupling) = report.answered(place, case, limit_state, VerificationKind::MasonryCoupling, coupling)? {
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                station,
                VerificationKind::MasonryCoupling,
                coupling.utilization,
                coupling.satisfied,
                tr("Muratura: flessione e taglio trave di accoppiamento"),
                vec![value("V capacità [N]", coupling.shear_capacity), value("Utilizzo flessione [-]", coupling.flexural.utilization)],
            );
        }
    }
    Ok(())
}

/// A shallow foundation as its checks see it: the ground's reaction on it, in its own axes and about its centre.
struct Footing<'a> {
    member: Option<usize>,
    node: usize,
    data: FoundationVerificationData,
    soil: Option<FoundationSoilVerificationData>,
    stratigraphy: Option<&'a crate::Stratigraphy>,
    reaction: [f64; 6],
}

fn node_footing<'a>(model: &'a AnalysisModel, node: usize, case: VerificationCase, reactions: &[[f64; 6]]) -> Result<Footing<'a>, AnalysisError> {
    let assignment = &model.node_foundations[&node];
    let foundation = model.project.foundation_types.get(assignment.foundation).ok_or_else(|| missing_node(model, node, "tipologia plinto"))?;
    let data = assignment.verification.ok_or_else(|| missing_node(model, node, "capacità portante"))?;
    let [x, y, vertical, moment_x, moment_y, torsion] = reactions[node];
    // Moments about the centre of the footing: M − r × R, with r from the node to the centre.
    let [offset_x, offset_y] = assignment.offset;
    let (moment_x, moment_y) = (moment_x - offset_y * vertical, moment_y + offset_x * vertical);
    let (sin, cos) = assignment.rotation.sin_cos();
    let turned = |x: f64, y: f64| (x * cos + y * sin, y * cos - x * sin);
    let ((x, y), (moment_x, moment_y)) = (turned(x, y), turned(moment_x, moment_y));
    let height = foundation.height;
    let weight = if height > 0.0 {
        let material = model.materials.get(foundation.material).ok_or_else(|| missing_node(model, node, "materiale"))?;
        own_weight_factor(model, case)
            * foundation.weight([data.width, data.length], material.density).ok_or_else(|| missing_node(model, node, "misure del plinto"))?
    } else {
        0.0
    };
    Ok(Footing {
        member: None,
        node,
        data,
        soil: assignment.soil_verification,
        stratigraphy: model.project.stratigraphies.get(foundation.stratigraphy).filter(|data| !data.layers.is_empty()),
        reaction: crate::footing_base_reaction([x, y, vertical, moment_x, moment_y, torsion], height, weight),
    })
}

/// How many times a case, or the cases of a combination, carry the own weight of the structure.
fn own_weight_factor(model: &AnalysisModel, case: VerificationCase) -> f64 {
    let of = |case: usize| model.load_cases.get(case).map_or(0.0, |case| case.self_weight_factor);
    match case {
        VerificationCase::LoadCase(case) => of(case),
        VerificationCase::Combination(index) => {
            model.combinations.get(index).map_or(0.0, |combination| combination.terms.iter().map(|term| term.factor * of(term.case)).sum())
        }
    }
}

/// The member goes down to the base: its reaction is already there.
fn member_footing<'a>(model: &'a AnalysisModel, index: usize, reactions: &[[f64; 6]]) -> Result<Footing<'a>, AnalysisError> {
    let member = &model.members[index];
    let design = model.member_verification.get(&index);
    Ok(Footing {
        member: Some(index),
        node: member.start,
        data: design.and_then(|design| design.foundation).ok_or_else(|| missing(member, "capacità portante"))?,
        soil: design.and_then(|design| design.foundation_soil),
        stratigraphy: foundation_stratigraphy(model, index, member).ok(),
        reaction: reactions[member.start],
    })
}

impl Footing<'_> {
    fn missing(&self, model: &AnalysisModel, data: &'static str) -> AnalysisError {
        match self.member {
            Some(member) => missing(&model.members[member], data),
            None => missing_node(model, self.node, data),
        }
    }

    /// Settlement under the highest contact pressure; none for a footing the ground does not carry.
    fn settlement(&self, model: &AnalysisModel, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
        let soil = self.soil.ok_or_else(|| self.missing(model, "dati di cedimento"))?;
        let stratigraphy = self.stratigraphy.ok_or_else(|| self.missing(model, "stratigrafia"))?;
        if stratigraphy.layers.iter().any(|layer| layer.oedometric_modulus <= 0.0) {
            return Err(self.missing(model, "modulo edometrico"));
        }
        if self.reaction[2] <= 0.0 {
            return Ok(0.0);
        }
        let average_stress = crate::foundation_contact_pressure(&self.pressure())?.maximum_pressure;
        let layers = stratigraphy
            .layers
            .iter()
            .map(|layer| crate::FoundationSettlementLayer { thickness: layer.thickness, average_stress, modulus: layer.oedometric_modulus })
            .collect();
        let input = crate::FoundationSettlementInput { instantaneous_settlement: soil.instantaneous_settlement, time: soil.time, layers };
        Ok(crate::check_foundation_settlement(&input, norm)?.total_settlement)
    }

    fn pressure(&self) -> crate::FoundationPressureInput {
        crate::FoundationPressureInput {
            axial_force: self.reaction[2],
            width: self.data.width,
            length: self.data.length,
            moment_width: self.reaction[4],
            moment_length: self.reaction[3],
        }
    }
}

fn verify_footing(
    model: &AnalysisModel,
    footing: &Footing,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    let push =
        |report: &mut VerificationReport, kind: VerificationKind, utilization: f64, satisfied: bool, formula: &'static str, values: Vec<VerificationValue>| {
            match footing.member {
                Some(member) => push_entry(report, member, case, limit_state, 0.0, kind, utilization, satisfied, formula, values),
                None => push_node_entry(report, footing.node, case, limit_state, kind, utilization, satisfied, formula, values),
            }
        };
    let element = match footing.member {
        Some(member) => model.members.get(member).map(|member| member.name.as_str()),
        None => model.nodes.get(footing.node).map(|node| node.name.as_str()),
    };
    let place = (footing.member, footing.member.is_none().then_some(footing.node), element.unwrap_or_default());
    let data = footing.data;
    let [horizontal_x, horizontal_y, vertical, moment_length, moment_width, _] = footing.reaction;
    let horizontal = horizontal_x.hypot(horizontal_y);
    if vertical <= 1.0e-9 {
        if vertical < -1.0e-9 {
            // The ground does not pull: the self weight of the footing holds it only if it is among the loads.
            push(
                report,
                VerificationKind::FoundationPressure,
                f64::INFINITY,
                false,
                tr("Fondazione: sollevamento, il terreno non reagisce a trazione"),
                vec![value("Trazione [N]", -vertical)],
            );
        } else if moment_length.hypot(moment_width) > 1.0e-9 || horizontal > 1.0e-9 {
            push(
                report,
                VerificationKind::FoundationPressure,
                f64::INFINITY,
                false,
                tr("Fondazione: momento senza compressione verticale"),
                vec![value("Momento X [N·m]", moment_length), value("Momento Y [N·m]", moment_width)],
            );
        }
        return Ok(());
    }
    let pressure = crate::foundation_contact_pressure(&footing.pressure())?;
    push(
        report,
        VerificationKind::FoundationPressure,
        pressure.maximum_pressure / data.capacity_pressure,
        pressure.maximum_pressure <= data.capacity_pressure && !pressure.uplift,
        tr("Fondazione: pressione massima/capacità"),
        vec![
            value("Pressione media [Pa]", pressure.average_pressure),
            value("Pressione massima [Pa]", pressure.maximum_pressure),
            value("Pressione minima [Pa]", pressure.minimum_pressure),
        ],
    );
    let ultimate = !limit_state.is_service() && !stiffness_only(model, limit_state, norm);
    let overturning = (2.0 * pressure.eccentricity_width.abs() / data.width).max(2.0 * pressure.eccentricity_length.abs() / data.length);
    if ultimate {
        let factors = norm.foundation_resistance_factors().map_err(AnalysisError::from);
        if let Some(factors) = report.answered(place, case, limit_state, VerificationKind::FoundationOverturning, factors)? {
            // Rigid rotation about an edge: the resultant falls on it when e = B/2.
            let utilization = overturning * factors.overturning;
            push(
                report,
                VerificationKind::FoundationOverturning,
                utilization,
                utilization < 1.0,
                tr("Fondazione: momento ribaltante/stabilizzante"),
                vec![value("Eccentricità X [m]", pressure.eccentricity_width), value("Eccentricità Y [m]", pressure.eccentricity_length)],
            );
        }
    }
    if overturning >= 1.0 {
        push(
            report,
            VerificationKind::FoundationEffective,
            f64::INFINITY,
            false,
            tr("Fondazione: eccentricità oltre il dominio efficace"),
            vec![value("Eccentricità X [m]", pressure.eccentricity_width), value("Eccentricità Y [m]", pressure.eccentricity_length)],
        );
        return Ok(());
    }
    let effective = crate::foundation_effective_dimensions(&crate::FoundationEffectiveInput {
        width: data.width,
        length: data.length,
        eccentricity_width: pressure.eccentricity_width,
        eccentricity_length: pressure.eccentricity_length,
    })?;
    push(
        report,
        VerificationKind::FoundationEffective,
        1.0 - effective.area / (data.width * data.length),
        true,
        tr("Fondazione: area efficace (informativo)"),
        vec![value("Larghezza efficace [m]", effective.width), value("Lunghezza efficace [m]", effective.length), value("Area efficace [m²]", effective.area)],
    );
    if ultimate {
        let bearing = crate::check_foundation_effective_bearing(&crate::FoundationEffectiveBearingInput {
            axial_force: vertical,
            width: data.width,
            length: data.length,
            moment_width,
            moment_length,
            capacity_pressure: data.capacity_pressure,
        })?;
        push(
            report,
            VerificationKind::FoundationBearing,
            bearing.utilization,
            bearing.satisfied,
            tr("Fondazione: pressione media/capacità"),
            vec![
                value("Pressione [Pa]", bearing.average_pressure),
                value("Capacità [Pa]", data.capacity_pressure),
                value("Area efficace [m²]", bearing.effective_area),
            ],
        );
        if let Some(soil) = footing.soil {
            let stratigraphy = footing.stratigraphy.ok_or_else(|| footing.missing(model, "stratigrafia"));
            let trinomial = stratigraphy.and_then(|stratigraphy| foundation_trinomial(stratigraphy, &soil, &effective, footing.reaction, norm));
            if let Some(trinomial) = report.answered(place, case, limit_state, VerificationKind::FoundationTrinomial, trinomial)? {
                push(
                    report,
                    VerificationKind::FoundationTrinomial,
                    trinomial.utilization,
                    trinomial.satisfied,
                    tr("Fondazione: coesione + sovraccarico + peso"),
                    vec![
                        value("Capacità coesione [Pa]", trinomial.cohesion_capacity),
                        value("Capacità sovraccarico [Pa]", trinomial.overburden_capacity),
                        value("Capacità peso [Pa]", trinomial.weight_capacity),
                        value("Capacità [Pa]", trinomial.capacity),
                        value("Capacità di progetto [Pa]", trinomial.design_capacity),
                    ],
                );
            }
        }
        if horizontal > 1.0e-9 {
            match footing.soil.map(|soil| soil.base_friction_angle).filter(|angle| *angle > 0.0) {
                Some(angle) => {
                    // N·tan δ over the partial factor, without adhesion.
                    let factors = norm.foundation_resistance_factors().map_err(AnalysisError::from);
                    if let Some(factors) = report.answered(place, case, limit_state, VerificationKind::FoundationSliding, factors)? {
                        let capacity = vertical * angle.tan() / factors.sliding;
                        push(
                            report,
                            VerificationKind::FoundationSliding,
                            horizontal / capacity,
                            horizontal <= capacity,
                            tr("Fondazione: scorrimento sul piano di posa"),
                            vec![value("H [N]", horizontal), value("H resistente [N]", capacity)],
                        );
                    }
                }
                None => {
                    let (member, node) = (footing.member, footing.member.is_none().then_some(footing.node));
                    let reason = UnverifiedReason::MissingData;
                    let check = UnverifiedCheck { member, node, case, limit_state, kind: VerificationKind::FoundationSliding, reason, shell: None };
                    if !report.not_verified.contains(&check) {
                        report.not_verified.push(check);
                    }
                }
            }
        }
    }
    if limit_state.is_service()
        && let Some(soil) = footing.soil
    {
        let settlement = footing.settlement(model, norm);
        let Some(settlement) = report.answered(place, case, limit_state, VerificationKind::FoundationSettlement, settlement)? else { return Ok(()) };
        push(
            report,
            VerificationKind::FoundationSettlement,
            settlement.abs() / soil.settlement_limit,
            settlement.abs() <= soil.settlement_limit,
            tr("Fondazione: cedimento totale/limite"),
            vec![value("Cedimento [m]", settlement), value("Limite [m]", soil.settlement_limit)],
        );
    }
    Ok(())
}

/// Member or node of the footings with data for their settlement.
fn settling_footings(model: &AnalysisModel) -> impl Iterator<Item = [Option<usize>; 2]> + '_ {
    let soil = |member: &usize| model.member_verification.get(member).is_some_and(|design| design.foundation_soil.is_some());
    let members = (0..model.members.len()).filter(move |member| model.members[*member].kind == MemberKind::Foundation && soil(member));
    let nodes = model.node_foundations.iter().filter(|(_, footing)| footing.soil_verification.is_some());
    members.map(|member| [Some(member), None]).chain(nodes.map(|(node, _)| [None, Some(*node)]))
}

/// Those that a footing without its data leaves undone besides the contact pressure.
fn footing_checks(soil: bool, limit_state: VerificationLimitState, ultimate: bool, reaction: [f64; 6]) -> impl Iterator<Item = VerificationKind> {
    use VerificationKind as Kind;
    // One that lifts or is not loaded has nothing to bear.
    let loaded = reaction[2] > 1.0e-9;
    let due = [
        (ultimate, Kind::FoundationOverturning),
        (ultimate, Kind::FoundationBearing),
        (ultimate && soil, Kind::FoundationTrinomial),
        (ultimate && reaction[0].hypot(reaction[1]) > 1.0e-9, Kind::FoundationSliding),
        (limit_state.is_service() && soil, Kind::FoundationSettlement),
    ];
    due.into_iter().filter(move |(due, _)| *due && loaded).map(|(_, kind)| kind)
}

fn missing_node(model: &AnalysisModel, node: usize, data: &'static str) -> AnalysisError {
    let name = model.nodes.get(node).map(|node| node.name.clone()).unwrap_or_else(|| (node + 1).to_string());
    AnalysisError::MissingVerificationData { element: trf("Plinto {name}", &[("name", &name)]).to_string(), data }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn push_node_entry(
    report: &mut VerificationReport,
    node: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    kind: VerificationKind,
    utilization: f64,
    satisfied: bool,
    formula: &'static str,
    values: Vec<VerificationValue>,
) {
    report.entries.push(VerificationEntry {
        member: usize::MAX,
        node: Some(node),
        shell: None,
        case,
        limit_state,
        station: 0.0,
        kind,
        utilization,
        satisfied,
        formula: formula.into(),
        values,
    });
}

fn verify_foundation(
    model: &AnalysisModel,
    member_index: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    reactions: &[[f64; 6]],
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    let member = &model.members[member_index];
    let footing = member_footing(model, member_index, reactions)?;
    verify_footing(model, &footing, case, limit_state, report, norm)?;
    if limit_state.is_service()
        && let Some(soil) = footing.soil
    {
        let place = (Some(member_index), None, member.name.as_str());
        let settlement = footing.settlement(model, norm);
        let Some(settlement) = report.answered(place, case, limit_state, VerificationKind::FoundationDifferential, settlement)? else { return Ok(()) };
        let current = model.nodes[member.start].position;
        let nearest = model
            .members
            .iter()
            .enumerate()
            .filter(|(index, other)| {
                *index != member_index
                    && other.kind == MemberKind::Foundation
                    && model.member_verification.get(index).is_some_and(|data| data.foundation_soil.is_some())
            })
            .map(|(index, other)| (index, (model.nodes[other.start].position - current).len()))
            .filter(|(_, distance)| *distance > 0.0)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((other, distance)) = nearest {
            let differential = member_footing(model, other, reactions).and_then(|other| other.settlement(model, norm)).and_then(|other| {
                let settlements = vec![settlement, other];
                crate::check_foundation_differential(&crate::FoundationDifferentialInput { settlements, distance, limit: soil.differential_limit })
            });
            let Some(differential) = report.answered(place, case, limit_state, VerificationKind::FoundationDifferential, differential)? else { return Ok(()) };
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                0.0,
                VerificationKind::FoundationDifferential,
                differential.utilization,
                differential.satisfied,
                tr("Fondazioni: rotazione differenziale/limite"),
                vec![
                    value("Cedimento differenziale [m]", differential.differential),
                    value("Rotazione [-]", differential.rotation),
                    value("Distanza [m]", distance),
                ],
            );
        }
    }
    Ok(())
}

/// Bearing check of a shallow foundation on the effective area B' x L' of the footing:
/// demand N / (B' L'), bearing layer at the foundation level, inclination factors from H.
fn foundation_trinomial(
    stratigraphy: &crate::Stratigraphy,
    soil: &FoundationSoilVerificationData,
    effective: &crate::FoundationEffectiveDimensions,
    reaction: [f64; 6],
    norm: &dyn NormPlugin,
) -> Result<crate::FoundationBearingCheck, AnalysisError> {
    let invalid = || AnalysisError::InvalidProperties { entity: crate::EntityKind::Section, index: 0 };
    // The bearing layer is the one containing z = D (the last layer extends below the profile); the
    // overburden at the foundation level integrates the unit weights of the layers above it.
    let mut top = 0.0;
    let mut overburden = 0.0;
    let mut bearing = None;
    for (index, layer) in stratigraphy.layers.iter().enumerate() {
        if soil.depth < top + layer.thickness || index + 1 == stratigraphy.layers.len() {
            overburden += (soil.depth - top).max(0.0) * layer.unit_weight;
            bearing = Some(layer);
            break;
        }
        overburden += layer.thickness * layer.unit_weight;
        top += layer.thickness;
    }
    let layer = bearing.ok_or_else(invalid)?;
    let above_unit_weight = if soil.depth > 0.0 { overburden / soil.depth } else { layer.unit_weight };
    let factors = crate::foundation_bearing_factors(layer.friction_angle, norm)?;
    let vertical = reaction[2];
    let inclination = crate::foundation_inclination_factors(
        vertical,
        reaction[0],
        reaction[1],
        effective.width,
        effective.length,
        layer.drained_cohesion,
        layer.friction_angle,
        factors.nc,
        norm,
    )?;
    crate::check_foundation_bearing(&crate::FoundationBearingInput {
        // The weight term takes the shorter effective side.
        width: effective.width.min(effective.length),
        depth: soil.depth,
        above_unit_weight,
        below_unit_weight: layer.effective_unit_weight,
        cohesion: layer.drained_cohesion,
        surcharge: soil.surcharge,
        cohesion_factor: factors.nc,
        overburden_factor: factors.nq,
        weight_factor: factors.n_gamma,
        cohesion_shape_factor: soil.shape_factors[0] * inclination[0],
        overburden_shape_factor: soil.shape_factors[1] * inclination[1],
        weight_shape_factor: soil.shape_factors[2] * inclination[2],
        demand_pressure: vertical / effective.area,
        resistance_factor: norm.foundation_resistance_factors()?.bearing,
    })
}

fn foundation_stratigraphy<'a>(model: &'a AnalysisModel, member_index: usize, member: &Member) -> Result<&'a crate::Stratigraphy, AnalysisError> {
    let index = model.member_stratigraphy.get(&member_index).copied().unwrap_or(0);
    model.project.stratigraphies.get(index).filter(|stratigraphy| !stratigraphy.layers.is_empty()).ok_or_else(|| missing(member, "stratigrafia"))
}

/// The layers that a pile crosses, with the thickness of each. The pile spans its member length L: layers are cut at z = L (the last
/// one extends below the profile), the tip layer is the one containing z = L and the tip stress is sigma'_v(L).
fn embedded_layers<'a>(model: &AnalysisModel, member: &Member, stratigraphy: &'a crate::Stratigraphy) -> Vec<(&'a crate::SoilLayer, f64)> {
    let mut remaining = (model.nodes[member.end].position - model.nodes[member.start].position).len();
    let mut embedded = Vec::new();
    for (index, layer) in stratigraphy.layers.iter().enumerate() {
        let thickness = if index + 1 == stratigraphy.layers.len() { remaining } else { layer.thickness.min(remaining) };
        if thickness > 0.0 {
            embedded.push((layer, thickness));
        }
        remaining -= thickness;
        if remaining <= 0.0 {
            break;
        }
    }
    embedded
}

fn verify_pile(
    model: &AnalysisModel,
    member_index: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    reaction: [f64; 6],
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    if limit_state.is_service() || stiffness_only(model, limit_state, norm) {
        return Ok(());
    }
    let member = &model.members[member_index];
    let design = model.member_verification.get(&member_index).cloned().unwrap_or_default();
    let (base_capacity, shaft_capacity, self_weight) = if let Some(geotechnical) = design.pile_geotechnical {
        let stratigraphy = foundation_stratigraphy(model, member_index, member)?;
        let base_area = std::f64::consts::PI * geotechnical.diameter.powi(2) / 4.0;
        let embedded = embedded_layers(model, member, stratigraphy);
        // A layer without friction angle answers undrained, with its undrained cohesion.
        let cohesion = |layer: &crate::SoilLayer| if layer.friction_angle > 0.0 { layer.drained_cohesion } else { layer.undrained_cohesion };
        let tip_pressure = embedded.iter().map(|(layer, thickness)| thickness * layer.effective_unit_weight).sum::<f64>();
        let tip = embedded.last().map(|(layer, _)| *layer).ok_or_else(|| missing(member, "stratigrafia"))?;
        let factors = crate::foundation_bearing_factors(tip.friction_angle, norm)?;
        let base = crate::pile_terzaghi_base_capacity(&crate::PileTerzaghiBaseInput {
            tip_pressure,
            bearing_factor: factors.nq,
            cohesion: cohesion(tip),
            unit_weight: tip.effective_unit_weight,
            diameter: geotechnical.diameter,
            gamma_factor: factors.n_gamma,
            base_area,
        })?;
        let lancellotta = crate::pile_lancellotta_base_capacity(&crate::PileLancellottaBaseInput {
            tip_pressure,
            bearing_factor: factors.nq,
            cohesion: cohesion(tip),
            base_area,
        })?;
        let mut overburden = 0.0;
        let shaft_layers = embedded
            .iter()
            .map(|&(layer, thickness)| {
                let vertical_stress = overburden + thickness * layer.effective_unit_weight / 2.0;
                overburden += thickness * layer.effective_unit_weight;
                crate::PileLancellottaShaftLayer {
                    lateral_area: geotechnical.perimeter * thickness,
                    cohesion: cohesion(layer),
                    vertical_stress,
                    adhesion_factor: geotechnical.adhesion_factor,
                    horizontal_coefficient: geotechnical.horizontal_coefficient,
                    friction_angle: layer.friction_angle,
                }
            })
            .collect::<Vec<_>>();
        let shaft = crate::pile_lancellotta_shaft_capacity(&shaft_layers)?;
        push_entry(
            report,
            member_index,
            case,
            limit_state,
            0.0,
            VerificationKind::PileBaseGeotechnical,
            0.0,
            true,
            tr("Palo: capacità di punta Terzaghi e Lancellotta"),
            vec![value("Terzaghi [N]", base), value("Lancellotta [N]", lancellotta), value("Pressione punta [Pa]", tip_pressure)],
        );
        push_entry(
            report,
            member_index,
            case,
            limit_state,
            0.0,
            VerificationKind::PileShaftGeotechnical,
            0.0,
            true,
            tr("Palo: integrazione adesione e attrito laterale"),
            vec![value("Capacità laterale [N]", shaft), value("Strati [-]", shaft_layers.len() as f64)],
        );
        // One calculated profile: the mean is the least, and its factor, the greater, governs.
        let xi3 = norm.pile_correlation_factors(geotechnical.investigated_verticals)?.mean;
        let factors = norm.pile_resistance_factors(&geotechnical.installation.id())?;
        let (gamma_b, gamma_shaft) = (factors.base, if reaction[2] >= 0.0 { factors.shaft_in_compression } else { factors.shaft_in_tension });
        (base / (xi3 * gamma_b), shaft / (xi3 * gamma_shaft), geotechnical.self_weight)
    } else {
        // Manual capacities are taken as design resistances Rd supplied by the user.
        let data = design.pile.ok_or_else(|| missing(member, "capacità del palo"))?;
        (data.base_capacity, data.shaft_capacity, data.self_weight)
    };
    let check = check_pile_axial_capacity(&crate::PileAxialInput {
        base_capacity,
        shaft_capacity,
        self_weight,
        demand: reaction[2].abs(),
        action: if reaction[2] >= 0.0 { crate::PileAxialAction::Compression } else { crate::PileAxialAction::Tension },
    })?;
    push_entry(
        report,
        member_index,
        case,
        limit_state,
        0.0,
        VerificationKind::PileAxial,
        check.utilization,
        check.satisfied,
        tr("Palo: domanda assiale/capacità"),
        vec![value("N [N]", reaction[2]), value("N capacità [N]", check.capacity)],
    );
    Ok(())
}

/// The horizontal force of the structure on a pile, against the ground and the hinges of the pile.
fn verify_pile_lateral(
    model: &AnalysisModel,
    member_index: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    reactions: &[[f64; 6]],
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), UnverifiedReason> {
    if limit_state.is_service() || stiffness_only(model, limit_state, norm) {
        return Ok(());
    }
    let member = &model.members[member_index];
    let [start, end] = [member.start, member.end].map(|node| model.nodes[node].position);
    let top = start.z.max(end.z);
    // What the held ends give, brought to the head.
    let (mut force, mut moment, mut vertical) = ([0.0; 2], [0.0; 2], 0.0);
    for (node, position) in [(member.start, start), (member.end, end)] {
        let [x, y, z, about_x, about_y, _] = reactions[node];
        let depth = top - position.z;
        force = [force[0] + x, force[1] + y];
        moment = [moment[0] + about_x + depth * y, moment[1] + about_y - depth * x];
        vertical += z;
    }
    let demand = force[0].hypot(force[1]);
    // Beyond the rounding of the solver the ground has to resist it.
    if demand <= 1.0e-6 * vertical.abs().max(1.0) {
        return Ok(());
    }
    let refused = |error: AnalysisError| UnverifiedReason::refused(&member.name, &error);
    let lacking = |datum: &'static str| refused(missing(member, datum));
    let element: [(&str, &dyn std::fmt::Display); 1] = [("element", &member.name)];
    let axis = end - start;
    if axis.x.hypot(axis.y) > 1.0e-3 * axis.len() {
        return Err(UnverifiedReason::Refused { message: trf("{element}: palo inclinato, resistenza alla forza orizzontale non calcolata", &element) });
    }
    let joined = |other: &Member| [other.start, other.end].iter().any(|node| [member.start, member.end].contains(node));
    if model.members.iter().enumerate().any(|(index, other)| index != member_index && other.kind == MemberKind::Pile && joined(other)) {
        return Err(UnverifiedReason::Refused {
            message: trf("{element}: palo diviso in più elementi, resistenza alla forza orizzontale non calcolata", &element),
        });
    }
    let data = model.member_verification.get(&member_index).and_then(|design| design.pile_geotechnical);
    let data = data.ok_or_else(|| lacking("dati geotecnici del palo"))?;
    let head = data.head.ok_or_else(|| lacking("vincolo di testa del palo"))?;
    if data.plastic_moment <= 0.0 {
        return Err(lacking("momento plastico del palo"));
    }
    let embedded = embedded_layers(model, member, foundation_stratigraphy(model, member_index, member).map_err(refused)?);
    let ground = embedded.first().map(|(layer, _)| *layer).ok_or_else(|| lacking("stratigrafia"))?;
    // What the capacity reads of a layer; without friction angle it answers undrained.
    let read = |layer: &crate::SoilLayer| {
        if layer.friction_angle > 0.0 { [layer.friction_angle, layer.effective_unit_weight] } else { [0.0, layer.undrained_cohesion] }
    };
    if embedded.iter().any(|(layer, _)| read(layer) != read(ground)) {
        return Err(UnverifiedReason::Refused {
            message: trf("{element}: terreno non uniforme lungo il palo, resistenza alla forza orizzontale non calcolata", &element),
        });
    }
    let [friction_angle, strength] = read(ground);
    if strength <= 0.0 {
        return Err(lacking(if friction_angle > 0.0 { "peso efficace del terreno" } else { "coesione non drenata del terreno" }));
    }
    let of_norm = |refusal: Refusal| refused(refusal.into());
    let correlation = norm.pile_correlation_factors(data.investigated_verticals).map_err(of_norm)?.mean;
    let factor = norm.pile_lateral_factor().map_err(of_norm)?;
    let pressure = norm.pile_lateral_pressure(friction_angle > 0.0).map_err(of_norm)?.or(data.lateral_pressure);
    let pressure = pressure.ok_or_else(|| lacking("pressione laterale limite del terreno sul palo"))?;
    let several = model.members.iter().filter(|member| member.kind == MemberKind::Pile).count() > 1;
    let group = if several && norm.pile_lateral_group().map_err(of_norm)? { data.lateral_group } else { 1.0 };
    if !(group > 0.0 && group <= 1.0) {
        return Err(lacking("riduzione di gruppo dei pali alla forza orizzontale, tra 0 e 1"));
    }
    let (diameter, length, plastic_moment) = (data.diameter, axis.len(), data.plastic_moment);
    let arm = moment[0].hypot(moment[1]) / demand;
    let check = if friction_angle > 0.0 {
        let passive_coefficient = (1.0 + friction_angle.sin()) / (1.0 - friction_angle.sin());
        crate::check_pile_broms_granular(&crate::PileBromsGranularInput {
            passive_coefficient,
            pressure_factor: pressure.strength_factor,
            unit_weight: strength,
            diameter,
            length,
            plastic_moment,
            head,
            arm,
            demand,
        })
    } else {
        crate::check_pile_broms_cohesive(&crate::PileBromsCohesiveInput {
            undrained_shear_strength: strength,
            pressure,
            diameter,
            length,
            plastic_moment,
            head,
            arm,
            demand,
        })
    }
    .map_err(refused)?;
    // One calculated profile: the mean is the least, and its factor, the greater, governs.
    let capacity = group * check.capacity / (correlation * factor);
    let mut values = vec![value("V [N]", demand), value("Capacità [N]", capacity), value("Palo corto [N]", check.short_capacity)];
    values.extend(check.intermediate_capacity.map(|capacity| value("Palo intermedio [N]", capacity)));
    values.push(value("Palo lungo [N]", check.long_capacity));
    if head == crate::PileHead::Free {
        values.push(value("Braccio [m]", arm));
    }
    if several {
        values.push(value("Riduzione di gruppo [-]", group));
    }
    let formula = tr("Palo: forza orizzontale/capacità");
    let kind = VerificationKind::PileLateral;
    push_entry(report, member_index, case, limit_state, 0.0, kind, demand / capacity, demand <= capacity, formula, values);
    Ok(())
}

fn verify_global(
    model: &AnalysisModel,
    member_index: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    displacements: &[[f64; 6]],
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) -> Result<(), AnalysisError> {
    let member = &model.members[member_index];
    let delta = model.nodes[member.end].position - model.nodes[member.start].position;
    // The infill type is not in the model: frames take the most severe limit of the infills.
    let kind = if model.project.material_data.get(&member.material).is_some_and(|data| data.kind == crate::MaterialKind::Masonry) {
        crate::DriftLimitKind::OrdinaryMasonry
    } else {
        crate::DriftLimitKind::FragileRigid
    };
    let limit = if limit_state.is_seismic() && matches!(member.kind, MemberKind::Column | MemberKind::Wall) && delta.z.abs() > 0.0 {
        let answer = norm.drift_limit(kind, model.project.usage).map_err(AnalysisError::from);
        report.answered((Some(member_index), None, &member.name), case, limit_state, VerificationKind::GlobalDrift, answer)?
    } else {
        None
    };
    if let Some(limit) = limit.filter(|limit| limit_state == limit.limit_state.into()) {
        let drift = crate::check_drift(&crate::DriftInput {
            lower: displacements[member.start][..3].try_into().unwrap_or([0.0; 3]),
            upper: displacements[member.end][..3].try_into().unwrap_or([0.0; 3]),
            story_height: delta.z.abs(),
            limit: limit.ratio,
        });
        if let Some(drift) = report.answered((Some(member_index), None, &member.name), case, limit_state, VerificationKind::GlobalDrift, drift)? {
            push_entry(
                report,
                member_index,
                case,
                limit_state,
                0.0,
                VerificationKind::GlobalDrift,
                drift.utilization,
                drift.satisfied,
                tr("Interpiano: deriva/limite"),
                vec![
                    value("Deriva X [-]", drift.ratio[0]),
                    value("Deriva Y [-]", drift.ratio[1]),
                    value("Deriva Z [-]", drift.ratio[2]),
                    value("Limite [-]", drift.limit),
                ],
            );
        }
    }
    if let Some(concrete) = model.project.material_data.get(&member.material).filter(|data| data.kind == crate::MaterialKind::ReinforcedConcrete) {
        let cover = model.member_cover(member_index, norm)?;
        let minimum_cover = model.project.least_cover(concrete.concrete_strength, member.kind == MemberKind::Wall, norm)?;
        let required = crate::DurabilityData { minimum_cover, ..model.project.durability.clone() };
        let durability = crate::check_durability(&required, cover)?;
        push_entry(
            report,
            member_index,
            case,
            limit_state,
            0.0,
            VerificationKind::Durability,
            durability.minimum_cover / cover.max(1.0e-12),
            durability.satisfied,
            tr("Durabilità: copriferro minimo/copriferro"),
            vec![value("Copriferro [m]", cover), value("Copriferro minimo [m]", durability.minimum_cover)],
        );
    }
    Ok(())
}

pub(crate) fn control_stations(model: &AnalysisModel, member_index: usize, length: f64) -> Vec<f64> {
    let mut stations = (0..=10).map(|step| length * f64::from(step) / 10.0).collect::<Vec<_>>();
    let reinforcement = model.member_reinforcement(member_index);
    stations.extend(reinforcement.sections().iter().map(|section| section.start * length));
    stations.extend(reinforcement.blocks().iter().map(|block| block.start * length));
    stations.sort_by(f64::total_cmp);
    stations.dedup_by(|a, b| (*a - *b).abs() < 1.0e-9);
    stations
}

fn dominant_shear(forces: MemberForces) -> f64 {
    if forces.shear_y.abs() >= forces.shear_z.abs() { forces.shear_y } else { forces.shear_z }
}

pub(crate) fn dominant_moment(forces: MemberForces) -> f64 {
    if forces.moment_y.abs() >= forces.moment_z.abs() { forces.moment_y } else { forces.moment_z }
}

fn shear_resultant(forces: MemberForces) -> f64 {
    forces.shear_y.hypot(forces.shear_z)
}

pub(crate) fn missing(member: &Member, data: &'static str) -> AnalysisError {
    AnalysisError::MissingVerificationData { element: member.name.clone(), data }
}

pub(crate) fn value(label: &str, value: f64) -> VerificationValue {
    VerificationValue { label: tr_dyn(label), value }
}

#[allow(clippy::too_many_arguments)]
/// The factor that the strengths of a material are divided by, or the yield strength of a steel, that the project does not give.
pub(crate) fn missing_factor(model: &AnalysisModel, data: &crate::MaterialData) -> Option<&'static str> {
    let confidence = confidence_factor(model, data);
    if !data.has_factors() {
        Some("coefficienti parziali del materiale")
    } else if !confidence.is_finite() || confidence <= 0.0 {
        Some("fattore di confidenza")
    } else if data.kind == crate::MaterialKind::Steel && data.yield_strength <= 0.0 {
        Some("tensione di snervamento")
    } else {
        None
    }
}

/// The data of the material of a member, with every factor that its strengths are divided by.
pub(crate) fn factored_material<'a>(model: &'a AnalysisModel, member: &Member) -> Result<&'a crate::MaterialData, AnalysisError> {
    let data = model.project.material_data.get(&member.material).ok_or_else(|| missing(member, "tipologia materiale"))?;
    missing_factor(model, data).map_or(Ok(data), |datum| Err(missing(member, datum)))
}

pub(crate) fn confidence_factor(model: &AnalysisModel, data: &crate::MaterialData) -> f64 {
    if !model.project.existing_building.enabled || !data.existing_material {
        return 1.0;
    }
    data.confidence_factor_override.unwrap_or(model.project.existing_building.confidence_factor)
}

pub(crate) fn push_entry(
    report: &mut VerificationReport,
    member: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    station: f64,
    kind: VerificationKind,
    utilization: f64,
    satisfied: bool,
    formula: impl Into<String>,
    values: Vec<VerificationValue>,
) {
    report.entries.push(VerificationEntry {
        member,
        node: None,
        shell: None,
        case,
        limit_state,
        station,
        kind,
        utilization,
        satisfied,
        formula: formula.into(),
        values,
    });
}

/// Whether the strength is checked at a limit state: always out of an earthquake.
fn strength_due(model: &AnalysisModel, limit_state: VerificationLimitState, norm: &dyn NormPlugin) -> Answer<bool> {
    limit_state.seismic().map_or(Ok(true), |state| norm.strength_due(model.project.usage, state))
}

/// No strength is checked, because none is due or because the code does not say: `verify_with` reports the latter.
pub(crate) fn stiffness_only(model: &AnalysisModel, limit_state: VerificationLimitState, norm: &dyn NormPlugin) -> bool {
    !strength_due(model, limit_state, norm).unwrap_or(false)
}

pub(crate) fn limit_state_for(model: &AnalysisModel, case: VerificationCase) -> VerificationLimitState {
    match case {
        VerificationCase::LoadCase(index) => model.project.case_limit_states.get(&index).cloned().unwrap_or_default(),
        VerificationCase::Combination(index) => model.project.combination_limit_states.get(&index).cloned().unwrap_or_default(),
    }
}

pub fn verification_case_label(model: &AnalysisModel, case: VerificationCase) -> String {
    match case {
        VerificationCase::LoadCase(index) => {
            model.load_cases.get(index).map(|case| case.name.clone()).unwrap_or_else(|| trf("Caso {n}", &[("n", &(index + 1))]))
        }
        VerificationCase::Combination(index) => {
            model.combinations.get(index).map(|case| case.name.clone()).unwrap_or_else(|| trf("Combinazione {n}", &[("n", &(index + 1))]))
        }
    }
}
