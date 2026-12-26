// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Structural analysis and code checks.
//!
//! Geometry, materials, loads and results use SI units: metres, newtons,
//! pascals and radians. The crate has no user-interface dependencies.

pub use bimopen_structure_norm_api::{
    ConfinedShape, ConstructionType, DriftLimit, DriftLimitKind, ExistingBuildingData, FibreExposure, FibreSystem, FibreType, FoundationBearingFactors,
    FrcmConfinement, FrcmCore, FrcmShearJacket, FrcmSystem, FrpBond, FrpConfinement, FrpShearStrips, FrpSheet, FrpSupport, FrpSupportKind, FrpWrap,
    KnowledgeLevel, MasonryWork, MasonryWorkKind, PilePressure, RcBondType, RcCrackCombination, RcCrackLimit, RcReinforcementSensitivity, RcServiceCombination,
    RcStrainDistribution, SeismicLayout, SeismicLimitState, SeismicStructure, SeismicSystem, SiteHazard, SlabMoments, SpectrumKind, SpectrumShape,
    StrengthenedMaterial, TimberBeamScheme, TimberBracingMaterial, TimberBracingParameters, TimberBracingSystemCheck, TimberColumnType, TimberLoadPattern,
    TimberLoadPosition, TimberSectionShape, UsageClass, timber_bracing_system, timber_intermediate_restraint_stiffness, timber_stabilizing_force,
};

pub use bimopen_structure_mechanics::{InvalidSection, rc, rc_polygon, strengthened};

pub mod accidental_eccentricity;
pub mod align;
pub mod assemble;
mod behaviour;
pub mod block;
pub mod buckling;
pub mod cache;
pub mod capacity_curve;
pub mod cleanup;
pub mod code_combination;
pub mod column_hierarchy;
pub mod combination;
pub mod concrete_jacket;
pub mod confinement;
pub mod connection;
pub mod connector;
pub mod cover;
pub mod custom_section;
mod cut;
mod deflection;
pub mod drift;
mod due_checks;
pub mod durability;
mod eigen;
pub mod element_loads;
mod elements;
pub mod envelope;
pub mod envelope_design;
pub mod error;
pub mod fibre;
pub mod floor;
pub mod force_joint;
pub mod force_joint_check;
pub mod force_joint_output;
pub mod foundation;
pub mod foundation_bearing;
pub mod foundation_cpt;
pub mod foundation_differential;
pub mod foundation_effective;
pub mod foundation_effective_bearing;
pub mod foundation_factors;
pub mod foundation_impedance;
pub mod foundation_nonlinear;
pub mod foundation_nspt;
pub mod foundation_pressure;
pub mod foundation_reinforcement;
pub mod foundation_rock;
pub mod foundation_settlement;
pub mod foundation_terzaghi_cpt;
pub mod foundation_type;
pub mod foundation_winkler;
pub mod frcm;
mod frcm_wall;
pub mod frp;
pub mod frp_concrete;
pub mod frp_masonry;
pub mod geom;
pub mod geometric_nonlinear;
pub mod global_stability;
pub mod graphics;
pub mod group;
pub mod hinge_path;
pub mod i18n;
pub mod infill;
pub mod infill_arch;
pub mod infill_horizontal;
pub mod infill_seismic;
pub mod joist_floor;
pub mod link;
pub mod load_case;
pub mod local_mechanism;
pub mod masonry;
mod masonry_curve;
mod masonry_hinge;
mod masonry_reinforced;
pub mod masonry_spandrel;
mod masonry_state;
pub mod material_table;
mod member_stability_report;
pub mod mesh;
pub mod model;
pub mod node_reinforcement;
pub mod nonlinear_link;
pub mod nonlinear_time_history;
mod norm;
pub mod p_delta;
pub mod pile_axial;
pub mod pile_bowles;
pub mod pile_broms_cohesive;
pub mod pile_broms_granular;
pub mod pile_cpt;
pub mod pile_de_beer;
pub mod pile_hansen;
pub mod pile_kerisel;
pub mod pile_lancellotta;
pub mod pile_meyerhof;
pub mod pile_nspt;
pub mod pile_terzaghi;
pub mod plane;
mod polymer_wall;
pub mod profile;
pub mod project_store;
pub mod pushover;
pub mod quantity;
pub mod rc_axial;
pub mod rc_beam_diagonal;
pub mod rc_beam_diagonal_design;
pub mod rc_beam_shear_design;
mod rc_bending_report;
pub mod rc_bent_bar_design;
pub mod rc_column_shear;
pub mod rc_confinement;
pub mod rc_cracking;
pub mod rc_cyclic;
pub mod rc_cyclic_design;
pub mod rc_deformation;
pub mod rc_detailing;
mod rc_detailing_report;
pub mod rc_diaphragm;
pub mod rc_hinge;
pub mod rc_interaction;
pub mod rc_joint;
pub mod rc_joint_cracked;
pub mod rc_joint_cracked_design;
pub mod rc_joint_demand;
pub mod rc_joint_existing;
pub mod rc_joint_existing_design;
pub mod rc_joint_tension;
pub mod rc_joint_tension_design;
pub mod rc_longitudinal_design;
pub mod rc_punching;
pub mod rc_punching_design;
pub mod rc_redistribution;
pub mod rc_service;
pub mod rc_shear;
pub mod rc_shear_design;
pub mod rc_shear_no_reinforcement;
pub mod rc_sliding;
pub mod rc_sliding_design;
pub mod rc_stability;
pub mod rc_torsion;
pub mod rc_torsion_design;
pub mod rc_wall_compression;
pub mod rc_wall_confinement;
pub mod rc_wall_confinement_design;
pub mod rc_wall_curvature;
pub mod rc_wall_ductility;
pub mod rc_wall_flange;
pub mod rc_wall_model;
pub mod rc_wall_moment;
mod rc_wall_report;
pub mod rc_wall_shear;
pub mod rc_wall_shear_demand;
pub mod rc_wall_shear_design;
pub mod rc_wall_shear_diagram;
pub mod rebar_detail;
mod rebind;
pub mod redesign;
mod references;
pub mod results;
pub mod rib;
pub mod rib_output;
pub mod secondary;
pub mod section_fibre;
pub mod section_shape;
pub mod seismic_action;
pub mod seismic_combination;
pub mod seismic_demand;
pub mod seismic_input;
pub mod seismic_period;
pub mod seismic_project;
pub mod seismic_pushover;
pub mod seismic_verification;
pub mod shell;
pub mod shell_reinforcement;
mod shell_report;
pub mod shell_service;
mod shell_walls;
mod shell_zone_bars;
pub mod snow;
pub mod solver;
mod sparse;
pub mod spectrum;
pub mod stair;
pub mod static_seismic;
pub mod steel;
pub mod steel_beam_column;
mod steel_brace_balance;
pub mod steel_bracing;
pub mod steel_deflection;
pub mod steel_ductility;
pub mod steel_eccentric;
pub mod steel_effective;
pub mod steel_joint;
mod steel_k_bracing;
pub mod steel_link;
pub(crate) mod steel_moment_frame;
mod steel_pendulum;
pub mod storey;
pub mod summary;
pub mod timber;
pub mod timber_effective_length;
pub mod timber_size;
pub mod timber_stability;
pub mod time_history;
pub mod transform;
pub mod truss;
pub mod uniaxial;
mod unread_reinforcement;
pub mod validation;
pub mod verification;
pub mod wall_across;
mod wall_lintel;
pub mod wall_reinforcement;
pub mod wind;
mod wind_curved;
pub mod wrapping;

pub use crate::geom::V3;
pub use accidental_eccentricity::accidental_torques;
pub use align::{AlignmentError, align_nodes};
pub use assemble::{FloorMemberLoads, FloorPanel, floor_member_loads, set_levels, snap_to_columns, split_members};
pub use bimopen_structure_norm_api::SteelBracing;
pub use block::{
    BlockDefinition, BlockInstance, InsertedBlock, UpdatedBlocks, delete_block_definition, delete_block_instance, explode_block_instance, insert_block,
    update_block_instances,
};
pub use buckling::{BucklingResult, euler_buckling};
pub use cache::{
    ANALYSIS_CACHE_VERSION, AnalysisCacheData, VerificationElementSummary, analysis_cache, analysis_cache_from_json, analysis_cache_to_json, model_fingerprint,
    verification_summaries,
};
pub use capacity_curve::{CapacityPoint, DisplacementDemand, EquivalentBilinear};
pub use cleanup::{CleanupOptions, CleanupSummary, cleanup_counts, cleanup_model};
pub use code_combination::{
    ActionKind, CombinationAction, CombinationRule, PsiFactors, UseCategory, code_combination, code_combinations, exclusive_alternatives,
};
pub use column_hierarchy::{ColumnHierarchyCheck, ColumnHierarchyInput, check_column_hierarchy};
pub use combination::{CombinationTerm, CombinedResults, LoadCombination, combine_results, solve_combination};
pub use concrete_jacket::ConcreteJacketData;
pub use confinement::frp_confining_pressure;
pub use connection::ConnectionElement;
pub use connector::{ConnectorData, ConnectorKind};
pub use cover::CoverDefaults;
pub use custom_section::{CustomSectionData, CustomSectionError, PolygonProperties, custom_section, polygon_properties};
pub use drift::{DriftCheck, DriftInput, check_drift};
pub use durability::{DurabilityCheck, check_durability, environment_for_cracking};
pub use element_loads::{ElementLoads, ElementPointLoad, FloorLoad, PointLoadError};
pub use envelope::{EnvelopeMember, EnvelopeResults, EnvelopeShell, Extrema, envelope};
pub use envelope_design::{BeamDesign, EnvelopeDesign, design_beams_from_envelope, design_beams_with_seismic};
pub use error::{AnalysisError, EntityKind};
pub use fibre::{FibreCheck, check_fibre, check_frcm};
pub use floor::{FloorRecord, FloorSpanDirection, apply_floor_load};
pub use force_joint::{
    BoltPosition, ForceJointChecks, ForceJointData, ForceJointError, ForceJointPlateShape, ForceJointShearDirection, JointExposure, JointRibData, TStubData,
    WeldData, WeldOpeningData, WeldOpeningKind,
};
pub use force_joint_check::{
    AnchorBondCheck, AnchorBondInput, BasePlateBendingCheck, BasePlateBendingInput, BlockTearCheck, BlockTearInput, BoltInteractionCheck, BoltShearCheck,
    BoltShearInput, BoltTensionCheck, BoltTensionInput, ForceJointCheckSelection, ForceJointVerificationError, FullPenetrationWeldInput, NetSectionCheck,
    NetSectionInput, PlateBearingCheck, PlateBearingInput, PlatePunchingCheck, PlatePunchingInput, RibShearCheck, RibShearInput, SupportCompressionCheck,
    SupportCompressionInput, TStubCheck, TStubFailureMode, TStubInput, WeldCheckMode, WeldGroupCheck, WeldGroupInput, check_anchor_bond,
    check_base_plate_bending, check_block_tear, check_bolt_interaction, check_bolt_shear, check_bolt_tension, check_full_penetration_weld, check_net_section,
    check_plate_bearing, check_plate_punching, check_rib_shear, check_support_compression, check_t_stub, check_weld_group,
};
pub use force_joint_output::{
    ForceJointCheckReport, force_joint_check_fragment, force_joint_dxf, force_joint_html, force_joint_html_with_checks, force_joint_svg,
};
pub use foundation_bearing::{FoundationBearingCheck, FoundationBearingInput, check_foundation_bearing, foundation_inclination_factors};
pub use foundation_cpt::{FoundationCptCheck, FoundationCptInput, FoundationCptShape, FoundationCptSoil, check_foundation_cpt};
pub use foundation_differential::{FoundationDifferentialCheck, FoundationDifferentialInput, check_foundation_differential};
pub use foundation_effective::{FoundationEffectiveDimensions, FoundationEffectiveInput, foundation_effective_dimensions};
pub use foundation_effective_bearing::{FoundationEffectiveBearingCheck, FoundationEffectiveBearingInput, check_foundation_effective_bearing};
pub use foundation_factors::foundation_bearing_factors;
pub use foundation_impedance::{GazetasFoundationInput, GazetasFoundationStiffness, gazetas_rectangular_foundation, translate_foundation_impedance};
pub use foundation_nonlinear::{
    NonlinearFoundationData, NonlinearFoundationInput, NonlinearFoundationResponse, NonlinearFoundationResult, NonlinearFoundationSettings,
    nonlinear_foundation_response, nonlinear_foundation_settlement, solve_nonlinear_foundations,
};
pub use foundation_nspt::{FoundationNsptCheck, FoundationNsptInput, check_foundation_nspt};
pub use foundation_pressure::{FoundationPressureCheck, FoundationPressureInput, footing_base_reaction, footing_weight, foundation_contact_pressure};
pub use foundation_reinforcement::FoundationReinforcementData;
pub use foundation_rock::{FoundationRockCheck, FoundationRockInput, check_foundation_rock};
pub use foundation_settlement::{FoundationSettlementInput, FoundationSettlementLayer, FoundationSettlementResult, check_foundation_settlement};
pub use foundation_terzaghi_cpt::{FoundationTerzaghiCptCheck, FoundationTerzaghiCptInput, check_foundation_terzaghi_cpt};
pub use foundation_type::{FootingShape, FoundationData, NodeFoundationData};
pub use foundation_winkler::{FoundationWinklerCheck, FoundationWinklerInput, foundation_winkler_modulus};
pub use frcm::{
    frcm_beam_shear, frcm_confining_pressure, frcm_debonding_strain, frcm_fabric_strain, frcm_out_of_plane_moment, frcm_wall_crushing, frcm_wall_shear,
};
pub use frp::{frp_bond, frp_bond_note, frp_rupture_strain};
pub use frp_concrete::{frp_bond_width, frp_effective_stress, frp_round_shear_resistance, frp_shear_resistance, frp_torsion_resistance};
pub use frp_masonry::{frp_diagonal_shear_resistance, frp_wall_shear, frp_wall_shear_resistance};
pub use geometric_nonlinear::{GeometricThetaCheck, GeometricThetaError, GeometricThetaLevel, StoreyTheta, displacement_ductility, evaluate_geometric_theta};
pub use global_stability::{
    GlobalOverturningCheck, GlobalSlidingCheck, GlobalStabilityData, GlobalStabilityError, evaluate_global_overturning, evaluate_global_sliding,
};
pub use group::{ElementGroup, GroupError, GroupKind, create_member_group, create_shell_group};
pub use hinge_path::{CurveEnd, PathPoint};
pub use infill::{InfillData, InfillLayer};
pub use infill_arch::{InfillArchCheck, InfillArchInput, check_infill_arch_mechanism};
pub use infill_horizontal::{InfillHorizontalCheck, InfillHorizontalInput, check_infill_horizontal_load};
pub use infill_seismic::{InfillSeismicActionInput, InfillSeismicActionResult, check_infill_seismic_action};
pub use joist_floor::{JoistFloorData, JoistFloorGeneration, JoistFloorGenerationInput, generate_joist_floor};
pub use link::{LinkElement, LinkElementKind};
pub use load_case::arrange_load_cases;
pub use local_mechanism::{LocalMechanismData, LocalMechanismError, LocalMechanismResult, evaluate_local_mechanism};
pub use masonry::{
    MasonryBearingCheck, MasonryBearingSection, MasonryCheck, MasonryConcentratedLoad, MasonryCouplingBeamCheck, MasonryCouplingBeamDemand,
    MasonryCouplingBeamHold, MasonryCouplingBeamSection, MasonryCracking, MasonryDemand, MasonryFlexuralCheck, MasonryFlexuralDemand, MasonryFlexuralSection,
    MasonryInPlaneCheck, MasonryInPlaneDemand, MasonryInPlaneSection, MasonryMaterial, MasonrySection, check_confined_masonry_flexural,
    check_confined_masonry_section, check_held_masonry_coupling_beam, check_masonry_concentrated_load, check_masonry_coupling_beam, check_masonry_flexural,
    check_masonry_in_plane, check_masonry_section, masonry_shear_capacity,
};
pub use masonry_curve::MasonryRun;
pub use masonry_reinforced::MasonryReinforcementData;
pub use masonry_spandrel::{MasonrySpandrelData, MasonryTie, MasonryTieCapacity, MasonryTieKind};
pub use masonry_state::MasonryStateData;
pub use material_table::{ClassValues, class_of};
pub use mesh::{MeshError, Panel, PanelMesh, mesh_panel};
pub use model::{
    AnalysisModel, DeclaredBehaviour, DurabilityData, DurabilityEnvironment, ElasticFoundation, ExposureClass, GoverningWalls, LevelData, LoadCase, Material,
    MaterialData, MaterialKind, Member, MemberKind, MemberLoad, MemberLoadPoint, MemberPointLoad, MemberReinforcementData, Node, NodeLoad, PrestrainLoad,
    ProjectData, RebarLayerData, RebarSectionData, RigidLink, RigidLinkKind, Section, Shell, ShellEdgeLoad, ShellReinforcementZone, ShellSupport,
    ShellThermalLoad, SoilLayer, StiffnessFactor, StiffnessPoint, StirrupBlock, Stratigraphy, Support, SupportSettlement, SurfaceLoad, ThermalLoad,
};
pub use node_reinforcement::NodeReinforcementData;
pub use nonlinear_link::{
    CyclicLinkData, CyclicLinkResult, CyclicLinkStep, NonlinearLinkResult, NonlinearLinkSettings, solve_cyclic_links, solve_nonlinear_links,
};
pub use nonlinear_time_history::{NonlinearTimeHistoryResult, NonlinearTimeHistorySettings, solve_nonlinear_time_history};
pub use p_delta::{PDeltaModel, PDeltaResult, PDeltaSettings, solve_p_delta};
pub use pile_axial::{PileAxialAction, PileAxialCheck, PileAxialInput, PileInstallation, check_pile_axial_capacity};
pub use pile_bowles::{PileBowlesBaseCheck, PileBowlesBaseInput, pile_bowles_base_capacity};
pub use pile_broms_cohesive::{PileBromsCheck, PileBromsCohesiveInput, PileBromsMechanism, PileHead, check_pile_broms_cohesive};
pub use pile_broms_granular::{PileBromsGranularInput, check_pile_broms_granular};
pub use pile_cpt::{PileCptBaseInput, PileCptShaftLayer, pile_cpt_base_capacity, pile_cpt_shaft_capacity};
pub use pile_de_beer::pile_de_beer_unit_resistance;
pub use pile_hansen::{PileHansenBaseCheck, PileHansenBaseInput, pile_hansen_base_capacity};
pub use pile_kerisel::{PileKeriselBaseInput, PileKeriselShaftLayer, pile_kerisel_base_capacity, pile_kerisel_shaft_capacity};
pub use pile_lancellotta::{PileLancellottaBaseInput, PileLancellottaShaftLayer, pile_lancellotta_base_capacity, pile_lancellotta_shaft_capacity};
pub use pile_meyerhof::{PileMeyerhofBaseCheck, PileMeyerhofBaseInput, pile_meyerhof_base_capacity};
pub use pile_nspt::{PileNsptBaseInput, PileNsptShaftLayer, pile_nspt_base_capacity, pile_nspt_shaft_capacity};
pub use pile_terzaghi::{PileTerzaghiBaseInput, pile_terzaghi_base_capacity};
pub use plane::{PlaneDefinition, PlaneError, frame_from_nodes, plane_from_nodes};
pub use profile::{ProfileData, ProfileFilterOp, ProfileKind};
pub use project_store::{Rebound, StoreError, Unplaced};
pub use pushover::{
    CantileverPushoverPoint, FramePushoverPoint, FramePushoverSettings, PlasticHingeData, cantilever_pushover, fibre_hinge_material, frame_pushover,
    plastic_hinge_model, plastic_pushover,
};
pub use quantity::{QuantityChapter, QuantityReport, QuantityRow, material_quantities};
pub use rc::{RcDemand, RcMaterials, RcSectionCheck, RebarLayer, RectangularRcSection, check_rectangular_rc, rc_failure_domain};
pub use rc_axial::{
    RcAxialCheck, RcDuctilityClass, RcElementKind, RcWeakWallAxialRange, check_rc_seismic_axial, rc_minimum_eccentricity_moments,
    rc_weak_wall_dynamic_axial_range,
};
pub use rc_beam_diagonal::{RcBeamDiagonalCheck, RcBeamDiagonalInput, check_rc_beam_diagonal};
pub use rc_beam_diagonal_design::{RcBeamDiagonalBarLayout, RcBeamDiagonalDesignError, RcBeamDiagonalDesignResult, redesign_rc_beam_diagonal};
pub use rc_beam_shear_design::rc_beam_design_shear;
pub use rc_bent_bar_design::{RcBentBarDesignError, RcBentBarDesignResult, RcBentBarLayout, redesign_rc_bent_bars};
pub use rc_column_shear::rc_column_design_shear;
pub use rc_confinement::{RcConfinedCore, RcConfinement, RcConfinementDuctilityInput, check_rc_confinement_ductility};
pub use rc_cracking::{RcCrackingCheck, RcCrackingInput, RcEnvironment, check_rc_cracking, check_rc_pure_tension_cracking};
pub use rc_cyclic::{RcCyclicCheck, RcCyclicDemand, RcCyclicSection, RcElementImportance, check_rc_cyclic_shear};
pub use rc_cyclic_design::{RcCyclicDesignError, RcCyclicDesignResult, redesign_rc_cyclic_stirrups};
pub use rc_deformation::{RcDeformationInput, RcDeformationResult, RcDeformationStation, check_rc_deformation};
pub use rc_detailing::{check_rc_beam_detailing, check_rc_column_detailing, check_rc_wall_detailing, rc_confinement_mechanical_ratio, rc_greatest_bar_spacing};
pub use rc_diaphragm::{RcDiaphragmAction, rc_diaphragm_design_action};
pub use rc_hinge::{ChordRotation, HingeRefusal, JacketRefusal, SectionHinges};
pub use rc_interaction::{RcShearTorsionCheck, check_rc_shear_torsion};
pub use rc_joint::{RcJointCompressionCheck, RcJointCompressionInput, RcJointLocation, check_rc_joint_compression};
pub use rc_joint_cracked::{RcJointCrackedCheck, RcJointCrackedInput, check_rc_joint_cracked};
pub use rc_joint_cracked_design::{RcJointCrackedDesignError, RcJointCrackedDesignResult, redesign_rc_joint_cracked};
pub use rc_joint_demand::{RcJointDemand, RcJointDemandInput, rc_joint_shear_demand};
pub use rc_joint_existing::{RcJointExistingCheck, RcJointExistingInput, check_rc_joint_existing};
pub use rc_joint_existing_design::{RcJointExistingDesignError, RcJointExistingDesignResult, RcJointNormalBarLayout, redesign_rc_joint_existing};
pub use rc_joint_tension::{RcJointTensionCheck, RcJointTensionInput, check_rc_joint_tension};
pub use rc_joint_tension_design::{RcJointStirrupLayout, RcJointTensionDesignError, RcJointTensionDesignResult, redesign_rc_joint_tension};
pub use rc_longitudinal_design::{RcLongitudinalDesignError, RcLongitudinalDesignInput, RcLongitudinalDesignResult, redesign_rc_longitudinal};
pub use rc_polygon::{PolygonBar, PolygonRcSection, RcBiaxialCheck, check_polygon_rc, check_polygon_rc_biaxial, rc_moment_capacity, rc_polygon_domain};
pub use rc_punching::{
    RcPunchingCheck, RcPunchingFaceCheck, RcPunchingInput, RcPunchingReinforcedCheck, RcPunchingReinforcement, check_rc_punching_column_face,
    check_rc_punching_interior, check_rc_punching_reinforced,
};
pub use rc_punching_design::{RcPunchingDesignError, RcPunchingDesignResult, RcPunchingStirrupLayout, redesign_rc_punching_stirrups};
pub use rc_redistribution::{
    RcCouplingBeamRedistributionCheck, RcCouplingBeamRedistributionInput, RcWallRedistributionCheck, RcWallRedistributionInput,
    check_rc_coupling_beam_redistribution, check_rc_wall_redistribution,
};
pub use rc_service::{RcServiceCheck, RcServiceMaterials, check_rc_service, check_rc_service_nm};
pub use rc_shear::{RcBentBars, RcShearCheck, RcShearReinforcement, check_rc_shear};
pub use rc_shear_design::{RcShearDesignError, RcShearDesignResult, redesign_rc_shear};
pub use rc_shear_no_reinforcement::{RcShearNoReinforcementCheck, check_rc_shear_no_reinforcement};
pub use rc_sliding::{RcSlidingCheck, RcSlidingInput, check_rc_sliding};
pub use rc_sliding_design::{RcSlidingBarLayout, RcSlidingDesignError, RcSlidingDesignResult, redesign_rc_sliding_inclined};
pub use rc_stability::{RcStabilityCheck, RcStabilityInput, check_rc_stability};
pub use rc_torsion::{RcTorsionCheck, RcTorsionReinforcement, check_rc_torsion};
pub use rc_torsion_design::{
    RcTorsionDesignError, RcTorsionDesignResult, RcTorsionLongitudinalDesignResult, combine_shear_and_torsion_stirrups, redesign_rc_torsion_combined,
    redesign_rc_torsion_longitudinal, redesign_rc_torsion_stirrups,
};
pub use rc_wall_compression::{RcWallCompressionCheck, RcWallCompressionInput, check_rc_wall_compression};
pub use rc_wall_confinement::{RcWallConfinementCheck, RcWallConfinementInput, check_rc_wall_confinement};
pub use rc_wall_confinement_design::{RcConfinementDesignError, RcConfinementDesignResult, RcConfinementGeometry, redesign_rc_wall_confinement};
pub use rc_wall_curvature::{RcWallCurvatureCheck, RcWallCurvatureInput, check_rc_wall_curvature};
pub use rc_wall_ductility::{RcWallDuctilityCheck, RcWallDuctilityInput, check_rc_wall_ductility};
pub use rc_wall_flange::rc_wall_effective_flange_width;
pub use rc_wall_model::{
    RcWallKind, RcWallSectionDemand, RcWallStack, rc_wall_axial_demands, rc_wall_design_shear, rc_wall_ductility_input, rc_wall_shear_input, rc_wall_stack,
};
pub use rc_wall_moment::{RcWallMomentDiagramInput, RcWallMomentDiagramPoint, rc_wall_shifted_moment_at};
pub use rc_wall_shear::{RcWallShearCheck, RcWallShearInput, check_rc_wall_shear};
pub use rc_wall_shear_demand::{RcWallShearDemand, RcWallShearDemandInput, rc_wall_shear_demand, rc_weak_wall_shear_demand};
pub use rc_wall_shear_design::{
    RcWallShearDesignError, RcWallShearDesignResult, RcWallVerticalDesignResult, redesign_rc_wall_stirrups, redesign_rc_wall_vertical,
};
pub use rc_wall_shear_diagram::{RcWallShearDiagramInput, RcWallShearDiagramPoint, rc_wall_critical_height, rc_wall_shear_at};
pub use rebar_detail::{
    Bar, BarHost, BarRole, BarShape, Bond, MissingDetail, MissingReason, RebarModel, ScheduleRow, anchorage, detail_model, stirrup_positions,
};
pub use redesign::{Redesign, redesign, seed_minimum_reinforcement, verify_all};
pub use results::{MemberDeformation, MemberForces, member_deformation_at, member_forces_at, member_forces_at_combined};
pub use rib::{LongitudinalStiffener, RibBeyond, RibData, RibError, RibModel, RibPanelData};
pub use rib_output::{RibDrawingLine, RibDrawingRole, rib_drawing_lines, rib_dxf};
pub use secondary::{SecondaryDemand, SecondaryShare};
pub use section_fibre::{FibreResponse, FibreResponsePoint, SectionFibre, fibre_mesh, fibre_moment_curvature, fibre_response};
pub use section_shape::{SectionModuli, SectionShape};
pub use seismic_action::{LimitStateHazard, SeismicAction, SeismicSite, VerticalCause, vertical_component_causes};
pub use seismic_combination::{DirectionalFactors, SeismicCases, directional_factors, gravity_combinations, seismic_combinations};
pub use seismic_demand::{
    LimitStateDemand, MemberDemand, SeismicDemand, SeismicDemandInput, SeismicIssue, SeismicMethod, SignedState, UncarriedAnalysis, seismic_demand,
    uncarried_analyses,
};
pub use seismic_input::{load_masses, with_load_masses};
pub use seismic_period::seismic_period_from_displacement;
pub use seismic_project::{CaseAction, SeismicAnalysisData, verify_project_seismic};
pub use seismic_pushover::{PushoverDistribution, PushoverRun};
pub use seismic_verification::verify_seismic;
pub use shell::ShellResult;
pub use shell_reinforcement::{
    ColumnPlace, PunchingColumn, ShellAdditionalBars, ShellBaseFlexureCheck, ShellBaseFlexureInput, ShellBaseReinforcementData, ShellBaseReinforcementDesign,
    ShellBaseReinforcementError, ShellBaseReinforcementLayout, ShellBaseReinforcementLengths, ShellFace, ShellFaceReinforcementData, ShellPunchingBars,
    ShellPunchingCheck, ShellPunchingCheckInput, ShellPunchingError, ShellPunchingLayout, ShellPunchingLeg, ShellShearBars, ShellWallBaseReinforcementData,
    ShellWallInclinedBars, ShellWallReinforcementError, ShellWallReinforcementLayout, ShellWallZones, ShellZoneError, ShellZoneLayout, SpacedBars,
    check_shell_base_flexure, check_shell_punching, clip_reinforcement_line, redesign_shell_base_reinforcement, shell_base_reinforcement_lengths,
    shell_design_moments, shell_membrane_axial_compression,
};
pub use shell_service::{
    ShellBaseDeformationCheck, ShellBaseServiceCheck, ShellBaseServiceInput, ShellServiceData, ShellServiceFaceCheck, check_shell_base_deformation,
    check_shell_base_service,
};
pub use snow::{RoofShape, RoofSide, SnowExposure, SnowInput, apply_snow_loads, automatic_roof_assignments};
pub use solver::{
    AnalysisResult, GlobalBucklingResult, MemberResult, ModalMode, ModalResult, Results, Settings, elastic_support_forces_from_displacements,
    member_forces_from_displacements, shell_forces_from_displacements, shell_nodal_forces_from_displacements, solve, solve_buckling, solve_linear_static,
    solve_modal,
};
pub use spectrum::{
    DirectionalModes, ModalNodalResponse, ResponseSpectrum, ResponseSpectrumResult, SpectrumPoint, cqc_correlation, cqc_sum, modal_response,
    solve_response_spectrum,
};
pub use stair::{
    StairData, StairError, StairFlight, StairGeometry, StairMemberGeometry, StairParapet, StairPart, StairRecord, StairShellGeometry, StairTurn, stair_geometry,
};
pub use static_seismic::{SeismicDirection, StaticSeismicInput, StaticSeismicResult, seismic_mass, solve_static_seismic};
pub use steel::{
    IPlateSection, PlasticSteelSection, PlateStress, SteelBucklingCurve, SteelCheck, SteelClassification, SteelDemand, SteelLateralTorsionalCheck,
    SteelLateralTorsionalSection, SteelMaterial, SteelMomentDiagram, SteelPlasticCheck, SteelSection, SteelShearPanel, SteelShearPanelCheck,
    SteelShearPanelDemand, SteelStabilityCheck, SteelStabilitySection, check_steel_lateral_torsional, check_steel_plastic, check_steel_section,
    check_steel_shear_panel, check_steel_stability, classify_i_section, longitudinal_shear_buckling_coefficient, transverse_shear_buckling_coefficient,
};
pub use steel_beam_column::{
    SteelAxisBuckling, SteelBeamColumnCheck, SteelBeamColumnInput, SteelMemberRole, SteelSlendernessCheck, check_steel_beam_column, check_steel_slenderness,
    steel_critical_moment, steel_equivalent_moment, steel_equivalent_moment_linear, steel_i_warping_constant, steel_unstiffened_web_panel,
    steel_web_shear_buckling_due,
};
pub use steel_deflection::{SteelDeflectionCheck, SteelDeflectionInput, check_steel_deflection};
pub use steel_ductility::{BoundedRatio, SteelDuctileMember, SteelDuctilityCheck, SteelDuctilityClass, SteelDuctilityInput, check_steel_ductility};
pub use steel_eccentric::{SteelLinkMiddleStiffeners, SteelLinkStiffeners};
pub use steel_effective::{SteelEffectiveArea, SteelEffectiveBending, effective_i_section_bending, effective_i_section_compression};
pub use steel_joint::{SteelBraceJointCheck, SteelJoint, SteelJointHoles, SteelJointPlates, check_steel_brace_joint};
pub use steel_link::{
    SteelLinkHomogeneityCheck, SteelLinkKind, SteelLinkRotationCheck, SteelLinkRotationInput, check_steel_brace_homogeneity, check_steel_link_homogeneity,
    check_steel_link_rotation,
};
pub use storey::{DirectionResponse, Storey, StoreyDrift, directional_sum, storey_drift, storey_second_order, storeys};
pub use strengthened::{
    CompositeBand, CompositeLayer, StrengthenedBendingCheck, StrengthenedWall, StrengthenedWallCheck, WallStress, strengthened_bending_resistance,
};
pub use summary::{ElementSummary, ProjectSummary, ResultsCache, StoredResults, fingerprint, read_results};
pub use timber::{
    LoadDuration, TimberBeamCheck, TimberBeamSection, TimberCheck, TimberColumnCheck, TimberColumnSection, TimberCombinedCheck, TimberCombinedDemand,
    TimberCombinedSection, TimberDemand, TimberMaterial, TimberSection, TimberServiceClass, TimberServiceabilityCheck, TimberServiceabilityInput,
    TimberShearCheck, TimberShearDemand, TimberShearSection, check_timber_beam_stability, check_timber_column, check_timber_combined, check_timber_section,
    check_timber_serviceability, check_timber_shear_torsion,
};
pub use timber_effective_length::{
    TimberEffectiveLengthInference, TimberLengthInferenceOptions, dumonteil_effective_length_factor, infer_timber_effective_lengths,
};
pub use timber_size::{
    TimberBeamSizeCheck, TimberCombinedSizeCheck, TimberSectionSizeCheck, check_timber_beam_stability_with_size_factor, check_timber_combined_with_size_factor,
    check_timber_section_with_size_factor, timber_size_factor,
};
pub use timber_stability::{TimberStabilityCheck, TimberStabilityInput, check_timber_stability};
pub use time_history::{ModalNewmarkState, TimeHistoryInput, TimeHistoryResult, TimeHistorySample, newmark_modal_step, solve_time_history};
pub use transform::{DuplicateSummary, GeometryTransform, TransformError, TransformScope, append_model, duplicate_model, transform_model};
pub use truss::{PanelBrace, TrussData, TrussError, TrussGeometry, TrussMemberGeometry, TrussRecord, TrussRole, TrussStation, truss_geometry};
pub use uniaxial::{CyclicResponsePoint, UniaxialKind, UniaxialMaterial, cyclic_bilinear_response};
pub use unread_reinforcement::UncheckedWork;
pub use validation::{ValidationEntity, ValidationIssue, ValidationReport, ValidationSeverity, validate_model};
pub use verification::{
    FoundationSoilVerificationData, FoundationVerificationData, MemberVerificationData, PileGeotechnicalVerificationData, PileVerificationData,
    UnverifiedCheck, UnverifiedReason, VerificationCase, VerificationEntry, VerificationFamily, VerificationKind, VerificationLimitState, VerificationNote,
    VerificationReport, VerificationValue, verification_case_label, verify, verify_combination,
};
pub use wall_reinforcement::{
    VaultFace, WallAcross, WallComposite, WallEdgeBeam, WallHanging, WallLintel, WallMesh, WallPolymer, WallReinforcementData, WallStrips, WallVault,
};
pub use wind::{
    UncoveredRoof, WIND_GROUP, WindAssignments, WindCanopy, WindCanopyPitches, WindCanopyZone, WindDirection, WindDome, WindFace, WindInput, WindIssue,
    WindLoadError, WindLoads, WindOpenings, WindPitch, WindPitchRow, WindPitchZone, WindRoofPressure, WindRound, WindSide, WindVault, WindVaultZone,
    add_wind_cases, apply_wind_loads, automatic_wind_assignments,
};

pub use i18n::add_catalogs;
pub use wrapping::{SteelLapHold, WrappingData};

#[cfg(test)]
pub(crate) trait SampleMaterials {
    fn sample() -> Self;
}

#[cfg(test)]
impl SampleMaterials for RcMaterials {
    /// C25/30 and B450C.
    fn sample() -> Self {
        Self {
            concrete_design_strength: 14.17e6,
            steel_design_strength: 391.3e6,
            steel_elastic_modulus: 200.0e9,
            concrete_yield_strain: 0.002,
            concrete_ultimate_strain: 0.0035,
            steel_ultimate_strain: Some(0.01),
        }
    }
}
