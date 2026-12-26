// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::geom::V3;
use crate::i18n::tr;
use crate::{RcDuctilityClass, RcShearReinforcement, ResponseSpectrum, UsageClass, combination::LoadCombination};
use bimopen_structure_norm_api::{Answer, ChoiceId, ConstructionType, FibreSystem, NormPlugin, SeismicLayout, SeismicStructure, SeismicSystem};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Support {
    pub ux: bool,
    pub uy: bool,
    pub uz: bool,
    pub rx: bool,
    pub ry: bool,
    pub rz: bool,
}

impl Support {
    pub const FREE: Self = Self { ux: false, uy: false, uz: false, rx: false, ry: false, rz: false };
    pub const FIXED: Self = Self { ux: true, uy: true, uz: true, rx: true, ry: true, rz: true };
    pub const PINNED: Self = Self { ux: true, uy: true, uz: true, rx: false, ry: false, rz: false };

    pub fn get(self, dof: usize) -> bool {
        match dof {
            0 => self.ux,
            1 => self.uy,
            2 => self.uz,
            3 => self.rx,
            4 => self.ry,
            5 => self.rz,
            _ => false,
        }
    }

    pub fn set(&mut self, dof: usize, value: bool) {
        match dof {
            0 => self.ux = value,
            1 => self.uy = value,
            2 => self.uz = value,
            3 => self.rx = value,
            4 => self.ry = value,
            5 => self.rz = value,
            _ => {}
        }
    }

    pub fn count(self) -> usize {
        (0..6).filter(|&i| self.get(i)).count()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub name: String,
    pub position: V3,
    pub support: Support,
    pub springs: [f64; 6],
    pub mass: [f64; 6],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub name: String,
    pub elastic_modulus: f64,
    pub poisson: f64,
    pub density: f64,
    pub thermal_expansion: f64,
}

impl Default for Material {
    fn default() -> Self {
        Self { name: String::new(), elastic_modulus: 0.0, poisson: 0.0, density: 0.0, thermal_expansion: default_thermal_expansion() }
    }
}

fn default_thermal_expansion() -> f64 {
    1.0e-5
}

impl Material {
    pub fn shear_modulus(&self) -> f64 {
        self.elastic_modulus / (2.0 * (1.0 + self.poisson))
    }

    pub fn concrete(name: impl Into<String>) -> Self {
        Self { name: name.into(), elastic_modulus: 33.0e9, poisson: 0.2, density: 2500.0, ..Self::default() }
    }

    pub fn steel(name: impl Into<String>) -> Self {
        Self { name: name.into(), elastic_modulus: 210.0e9, poisson: 0.3, density: 7850.0, ..Self::default() }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub name: String,
    pub area: f64,
    pub iy: f64,
    pub iz: f64,
    pub it: f64,
    /// A/κ along the local y and z axes, for the slope due to shear; without them the members do not slide.
    pub shear_areas: Option<[f64; 2]>,
}

impl Section {
    pub(crate) fn is_valid(&self) -> bool {
        [self.area, self.iy, self.iz, self.it].into_iter().chain(self.shear_areas.into_iter().flatten()).all(|value| value > 0.0 && value.is_finite())
    }

    pub fn rectangular(name: impl Into<String>, width: f64, height: f64) -> Self {
        let area = width * height;
        let (thin, long) = (width.min(height), width.max(height));
        Self {
            name: name.into(),
            area,
            iy: width * height.powi(3) / 12.0,
            iz: height * width.powi(3) / 12.0,
            // Saint-Venant's series to within half a per cent.
            it: long * thin.powi(3) * (1.0 / 3.0 - 0.21 * thin / long * (1.0 - (thin / long).powi(4) / 12.0)),
            ..Self::default()
        }
    }

    pub fn circular(name: impl Into<String>, radius: f64) -> Self {
        Self {
            name: name.into(),
            area: std::f64::consts::PI * radius.powi(2),
            iy: std::f64::consts::PI * radius.powi(4) / 4.0,
            iz: std::f64::consts::PI * radius.powi(4) / 4.0,
            it: std::f64::consts::PI * radius.powi(4) / 2.0,
            ..Self::default()
        }
    }

    pub fn i_symmetric(name: impl Into<String>, width: f64, height: f64, flange_thickness: f64, web_thickness: f64) -> Self {
        let web_height = height - 2.0 * flange_thickness;
        Self {
            name: name.into(),
            area: 2.0 * width * flange_thickness + web_height * web_thickness,
            iy: (width * height.powi(3) - (width - web_thickness) * web_height.powi(3)) / 12.0,
            iz: (2.0 * flange_thickness * width.powi(3) + web_height * web_thickness.powi(3)) / 12.0,
            it: (2.0 * width * flange_thickness.powi(3) + web_height * web_thickness.powi(3)) / 3.0,
            ..Self::default()
        }
    }

    pub fn tee(name: impl Into<String>, width: f64, height: f64, flange_thickness: f64, web_thickness: f64) -> Self {
        let web_height = height - flange_thickness;
        let flange_area = width * flange_thickness;
        let web_area = web_height * web_thickness;
        let area = flange_area + web_area;
        let flange_centroid = flange_thickness / 2.0;
        let web_centroid = flange_thickness + web_height / 2.0;
        let centroid = (flange_area * flange_centroid + web_area * web_centroid) / area;
        Self {
            name: name.into(),
            area,
            iy: width * flange_thickness.powi(3) / 12.0
                + flange_area * (centroid - flange_centroid).powi(2)
                + web_thickness * web_height.powi(3) / 12.0
                + web_area * (web_centroid - centroid).powi(2),
            iz: (flange_thickness * width.powi(3) + web_height * web_thickness.powi(3)) / 12.0,
            it: (width * flange_thickness.powi(3) + web_height * web_thickness.powi(3)) / 3.0,
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemberKind {
    Beam,
    Column,
    Brace,
    Truss,
    Wall,
    Foundation,
    Pile,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ElasticFoundation {
    pub normal_modulus: f64,
    pub tangent_modulus: f64,
    pub contact_width: f64,
    pub contact_height: f64,
    pub contact_faces: [bool; 6],
}

impl Default for ElasticFoundation {
    fn default() -> Self {
        Self { normal_modulus: 0.0, tangent_modulus: 0.0, contact_width: 0.0, contact_height: 0.0, contact_faces: [true; 6] }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub name: String,
    pub start: usize,
    pub end: usize,
    pub material: usize,
    pub section: usize,
    pub kind: MemberKind,
    pub releases: [[bool; 3]; 2],
    pub foundation: Option<ElasticFoundation>,
    pub source_element: Option<u64>,
    /// Turn of the section about the member's own axis, in radians, counter-clockwise seen from its end.
    pub angle: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LoadCase {
    pub name: String,
    pub self_weight_factor: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NodeLoad {
    pub case: usize,
    pub node: usize,
    pub force: V3,
    pub moment: V3,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SupportSettlement {
    pub case: usize,
    pub node: usize,
    pub displacement: [f64; 6],
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MemberPointLoad {
    pub case: usize,
    pub member: usize,
    pub station: f64,
    pub global_force: V3,
    pub local_force: V3,
    pub global_moment: V3,
    pub local_moment: V3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MemberLoadPoint {
    pub fraction: f64,
    pub force: V3,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MemberLoad {
    pub case: usize,
    pub member: usize,
    pub global_force_per_length: V3,
    pub global_force_per_length_end: Option<V3>,
    pub global_force_per_length_points: Vec<MemberLoadPoint>,
    pub local_force_per_length: V3,
    pub local_force_per_length_end: Option<V3>,
    pub local_force_per_length_points: Vec<MemberLoadPoint>,
    pub torsion_per_length: f64,
    pub torsion_per_length_end: Option<f64>,
    pub global_moment_per_length: V3,
    pub global_moment_per_length_end: Option<V3>,
    pub local_moment_per_length: V3,
    pub local_moment_per_length_end: Option<V3>,
    pub source_floor: Option<usize>,
}

impl MemberLoad {
    pub fn global_force_at(&self, fraction: f64) -> V3 {
        interpolated_member_force(
            self.global_force_per_length,
            self.global_force_per_length_end.unwrap_or(self.global_force_per_length),
            &self.global_force_per_length_points,
            fraction,
        )
    }

    pub fn local_force_at(&self, fraction: f64) -> V3 {
        interpolated_member_force(
            self.local_force_per_length,
            self.local_force_per_length_end.unwrap_or(self.local_force_per_length),
            &self.local_force_per_length_points,
            fraction,
        )
    }
}

pub(crate) fn valid_member_load_points(points: &[MemberLoadPoint]) -> bool {
    let mut previous = 0.0;
    points.iter().all(|point| {
        let valid = point.fraction.is_finite()
            && point.fraction > previous
            && point.fraction < 1.0
            && [point.force.x, point.force.y, point.force.z].into_iter().all(f64::is_finite);
        previous = point.fraction;
        valid
    })
}

fn interpolated_member_force(start: V3, end: V3, points: &[MemberLoadPoint], fraction: f64) -> V3 {
    let mut previous_fraction = 0.0;
    let mut previous = start;
    for point in points {
        let width = point.fraction - previous_fraction;
        if fraction <= point.fraction && width > 0.0 {
            return previous + (point.force - previous) * ((fraction - previous_fraction) / width);
        }
        previous_fraction = point.fraction;
        previous = point.force;
    }
    let width = 1.0 - previous_fraction;
    if width > 0.0 { previous + (end - previous) * ((fraction - previous_fraction) / width) } else { end }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThermalLoad {
    pub case: usize,
    pub member: usize,
    pub uniform: f64,
    /// How much warmer the face towards local +z is than the opposite one, over `depth`.
    pub gradient: f64,
    pub depth: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PrestrainLoad {
    pub case: usize,
    pub member: usize,
    pub strain: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RigidLinkKind {
    Body,
    Diaphragm,
    Partial([bool; 6]),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RigidLink {
    pub master: usize,
    pub slave: usize,
    pub kind: RigidLinkKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shell {
    pub name: String,
    pub nodes: Vec<usize>,
    pub material: usize,
    pub thickness: f64,
    pub foundation: Option<ElasticFoundation>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SurfaceLoad {
    pub case: usize,
    pub shell: usize,
    pub pressure: f64,
    pub direction: Option<V3>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShellThermalLoad {
    pub case: usize,
    pub shell: usize,
    pub uniform: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShellEdgeLoad {
    pub case: usize,
    pub shell: usize,
    pub edge: usize,
    pub global_start: V3,
    pub global_end: V3,
    pub local_start: V3,
    pub local_end: Option<V3>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShellSupport {
    pub shell: usize,
    pub edge: Option<usize>,
    pub support: Support,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaterialKind {
    #[default]
    Generic,
    Steel,
    ReinforcedConcrete,
    Timber,
    Masonry,
    Fibre,
    Frcm,
    Frc,
}

/// Zero means not given: the checks refuse it. `class_of` and `MaterialData::with_factors` take the values from the code of the project.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialData {
    pub kind: MaterialKind,
    pub existing_material: bool,
    pub confidence_factor_override: Option<f64>,
    pub yield_strength: f64,
    pub ultimate_strength: f64,
    pub gamma_m0: f64,
    pub gamma_m1: f64,
    pub gamma_m2: f64,
    pub concrete_strength: f64,
    /// Mean value fctm.
    pub concrete_tensile_strength: f64,
    pub gamma_concrete: f64,
    pub gamma_rebar: f64,
    pub rebar_elastic_modulus: f64,
    pub timber_tension_strength: f64,
    pub timber_compression_strength: f64,
    pub timber_bending_strength: f64,
    pub timber_bending_strength_z: f64,
    pub timber_shear_strength: f64,
    pub timber_elastic_modulus_05: f64,
    /// Mean shear modulus, for deflections; without it they are not verified.
    pub timber_shear_modulus: Option<f64>,
    pub timber_safety_factor: f64,
    pub masonry_compression_strength: f64,
    /// fvk0, without vertical stress: the checks add 0.4·σn.
    pub masonry_shear_strength: f64,
    /// fb of the blocks in the direction of the load, for the limit 0.065·fb of fvk, over 0.7 on mean values.
    pub masonry_block_strength: Option<f64>,
    /// fhk in compression along the joints, for the spandrels.
    pub masonry_horizontal_strength: Option<f64>,
    /// Mean τ0 of an existing masonry that cracks along the diagonal, without vertical stress, for the spandrels.
    pub masonry_diagonal_strength: Option<f64>,
    /// Mean values of a new masonry, for the nonlinear analyses: compression.
    pub masonry_mean_compression_strength: Option<f64>,
    /// fvm0; without it the code takes it from fvk0.
    pub masonry_mean_shear_strength: Option<f64>,
    /// fhm in compression along the joints, for the spandrels.
    pub masonry_mean_horizontal_strength: Option<f64>,
    pub masonry_safety_factor: f64,
    pub fibre_system: FibreSystem,
    pub fibre_elastic_modulus: f64,
    pub fibre_environment_factor: f64,
    pub fibre_gamma: f64,
    pub fibre_gamma_delamination: f64,
    pub fibre_thickness: f64,
    pub fibre_strength: f64,
    pub fibre_strain: f64,
    pub frcm_conventional_limit: f64,
    pub frcm_ultimate_stress: f64,
}

impl Default for MaterialData {
    fn default() -> Self {
        Self {
            kind: MaterialKind::Steel,
            existing_material: true,
            confidence_factor_override: None,
            yield_strength: 0.0,
            ultimate_strength: 0.0,
            gamma_m0: 0.0,
            gamma_m1: 0.0,
            gamma_m2: 0.0,
            concrete_strength: 0.0,
            concrete_tensile_strength: 0.0,
            gamma_concrete: 0.0,
            gamma_rebar: 0.0,
            rebar_elastic_modulus: 0.0,
            timber_tension_strength: 0.0,
            timber_compression_strength: 0.0,
            timber_bending_strength: 0.0,
            timber_bending_strength_z: 0.0,
            timber_shear_strength: 0.0,
            timber_elastic_modulus_05: 0.0,
            timber_shear_modulus: None,
            timber_safety_factor: 0.0,
            masonry_compression_strength: 0.0,
            masonry_shear_strength: 0.0,
            masonry_block_strength: None,
            masonry_horizontal_strength: None,
            masonry_diagonal_strength: None,
            masonry_mean_compression_strength: None,
            masonry_mean_shear_strength: None,
            masonry_mean_horizontal_strength: None,
            masonry_safety_factor: 0.0,
            fibre_system: FibreSystem::default(),
            fibre_elastic_modulus: 0.0,
            fibre_environment_factor: 0.0,
            fibre_gamma: 0.0,
            fibre_gamma_delamination: 0.0,
            fibre_thickness: 0.0,
            fibre_strength: 0.0,
            fibre_strain: 0.0,
            frcm_conventional_limit: 0.0,
            frcm_ultimate_stress: 0.0,
        }
    }
}

impl MaterialData {
    /// Mean tensile strength of the concrete: the given one, or the one that the code gives to its characteristic strength.
    pub fn concrete_mean_tensile_strength(&self, norm: &dyn NormPlugin) -> Answer<f64> {
        if self.concrete_tensile_strength > 0.0 { Ok(self.concrete_tensile_strength) } else { norm.concrete_tensile_strength(self.concrete_strength) }
    }

    /// The characteristic tensile strength of the concrete over γc.
    pub fn concrete_design_tensile_strength(&self, norm: &dyn NormPlugin) -> Answer<f64> {
        Ok(norm.concrete_design(self.concrete_strength)?.tensile_fractile * self.concrete_mean_tensile_strength(norm)? / self.gamma_concrete)
    }

    /// A sample, for the demo and the tests.
    pub fn c30_37_b450c() -> Self {
        Self {
            kind: MaterialKind::ReinforcedConcrete,
            concrete_strength: 30.0e6,
            concrete_tensile_strength: 2.896e6,
            yield_strength: 450.0e6,
            ultimate_strength: 540.0e6,
            gamma_concrete: 1.5,
            gamma_rebar: 1.15,
            rebar_elastic_modulus: 200.0e9,
            ..Default::default()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RebarLayerData {
    pub position: f64,
    pub depth: f64,
    pub diameter: f64,
    pub count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StirrupBlock {
    pub start: f64,
    pub spacing: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RebarSectionData {
    pub start: f64,
    pub layers: Vec<RebarLayerData>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MemberReinforcementData {
    pub longitudinal: Vec<RebarLayerData>,
    pub shear: RcShearReinforcement,
    pub stirrup_blocks: Vec<StirrupBlock>,
    pub longitudinal_sections: Vec<RebarSectionData>,
}

impl MemberReinforcementData {
    pub fn sections(&self) -> Vec<RebarSectionData> {
        if self.longitudinal_sections.is_empty() {
            vec![RebarSectionData { start: 0.0, layers: self.longitudinal.clone() }, RebarSectionData { start: 1.0, layers: self.longitudinal.clone() }]
        } else {
            self.longitudinal_sections.clone()
        }
    }

    pub fn layers_at(&self, station: f64) -> Vec<RebarLayerData> {
        let sections = self.sections();
        sections.iter().rfind(|section| section.start <= station).or_else(|| sections.first()).map(|section| section.layers.clone()).unwrap_or_default()
    }

    pub fn blocks(&self) -> Vec<StirrupBlock> {
        if self.stirrup_blocks.is_empty() { vec![StirrupBlock { start: 0.0, spacing: self.shear.spacing }] } else { self.stirrup_blocks.clone() }
    }

    pub fn shear_at(&self, station: f64) -> RcShearReinforcement {
        let mut shear = self.shear;
        let blocks = self.blocks();
        if let Some(block) = blocks.iter().rfind(|block| block.start <= station).or_else(|| blocks.first()) {
            shear.spacing = block.spacing;
        }
        shear.stirrup_diameter = shear.stirrup_bar_diameter();
        shear
    }

    pub fn stirrup_stations(&self, length: f64) -> Vec<f64> {
        if !length.is_finite() || length <= 0.0 {
            return Vec::new();
        }
        let blocks = self.blocks();
        let mut stations = Vec::new();
        for (index, block) in blocks.iter().enumerate() {
            let start = block.start.clamp(0.0, 1.0);
            let end = blocks.get(index + 1).map_or(1.0, |next| next.start.clamp(0.0, 1.0));
            if !block.spacing.is_finite() || block.spacing <= 0.0 || end <= start {
                continue;
            }
            let intervals = (((end - start) * length / block.spacing).ceil() as usize).clamp(1, 1000);
            for step in 0..=intervals {
                stations.push(start + (end - start) * step as f64 / intervals as f64);
            }
        }
        stations.sort_by(f64::total_cmp);
        stations.dedup_by(|a, b| (*a - *b).abs() < 1.0e-9);
        stations
    }
}

/// Bars added to the mesh of a shell over a rectangle in plan.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShellReinforcementZone {
    pub shell: usize,
    pub center_x: f64,
    pub center_y: f64,
    /// Along X.
    pub width: f64,
    /// Along Y.
    pub height: f64,
    pub diameter: f64,
    /// Between the bars along X and between those along Y; zero where there are none.
    pub spacing: [f64; 2],
    /// Of every bar beyond each edge of the rectangle.
    pub anchorage: f64,
    /// Where its bars are: without it the checks do not count them.
    pub face: Option<crate::ShellFace>,
    /// The column at its centre.
    pub column: Option<crate::PunchingColumn>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DurabilityEnvironment {
    NoRisk,
    #[default]
    Carbonation,
    Chlorides,
    SeaWater,
}

/// Exposure class (UNI EN 206).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExposureClass {
    X0,
    XC1,
    XC2,
    XC3,
    XC4,
    XD1,
    XD2,
    XD3,
    XS1,
    XS2,
    XS3,
    XA1,
    XA2,
    XA3,
    XF1,
    XF2,
    XF3,
    XF4,
}

impl ExposureClass {
    /// The id the module of the code knows it by: its name in EN 206.
    pub fn id(self) -> bimopen_structure_norm_api::ChoiceId {
        format!("{self:?}").as_str().into()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DurabilityData {
    pub name: String,
    pub environment: DurabilityEnvironment,
    /// Zero takes the nominal cover of the code.
    pub minimum_cover: f64,
    /// The exact exposure class; when absent the most severe class of `environment` is assumed.
    pub exposure_class: Option<ExposureClass>,
}

impl Default for DurabilityData {
    fn default() -> Self {
        Self { name: tr("Durabilità 1").into(), environment: DurabilityEnvironment::Carbonation, minimum_cover: 0.0, exposure_class: None }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StiffnessPoint {
    pub axial_ratio: f64,
    pub factor: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StiffnessFactor {
    pub name: String,
    pub axial: f64,
    pub bending: f64,
    pub curve: Vec<StiffnessPoint>,
}

impl Default for StiffnessFactor {
    fn default() -> Self {
        Self { name: tr("Fattore 1").into(), axial: 1.0, bending: 1.0, curve: Vec::new() }
    }
}

impl StiffnessFactor {
    pub fn factor_at(&self, axial_ratio: f64) -> Option<f64> {
        if !axial_ratio.is_finite()
            || self.curve.iter().any(|point| !point.axial_ratio.is_finite() || point.axial_ratio < 0.0 || !point.factor.is_finite() || point.factor <= 0.0)
        {
            return None;
        }
        if self.curve.is_empty() {
            return self.bending.is_finite().then_some(self.bending);
        }
        let mut points = self.curve.clone();
        points.sort_by(|a, b| a.axial_ratio.total_cmp(&b.axial_ratio));
        if axial_ratio <= points[0].axial_ratio {
            return Some(points[0].factor);
        }
        if axial_ratio >= points[points.len() - 1].axial_ratio {
            return Some(points[points.len() - 1].factor);
        }
        points.windows(2).find_map(|pair| {
            let [a, b] = pair else { return None };
            (axial_ratio >= a.axial_ratio && axial_ratio <= b.axial_ratio).then(|| {
                let fraction = if b.axial_ratio == a.axial_ratio { 0.0 } else { (axial_ratio - a.axial_ratio) / (b.axial_ratio - a.axial_ratio) };
                a.factor + (b.factor - a.factor) * fraction
            })
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SoilLayer {
    pub name: String,
    pub thickness: f64,
    pub unit_weight: f64,
    pub effective_unit_weight: f64,
    pub friction_angle: f64,
    pub drained_cohesion: f64,
    pub undrained_cohesion: f64,
    pub elastic_modulus: f64,
    pub shear_modulus: f64,
    pub oedometric_modulus: f64,
}

impl Default for SoilLayer {
    fn default() -> Self {
        Self {
            name: tr("Strato 1").into(),
            thickness: 0.0,
            unit_weight: 0.0,
            effective_unit_weight: 0.0,
            friction_angle: 0.0,
            drained_cohesion: 0.0,
            undrained_cohesion: 0.0,
            elastic_modulus: 0.0,
            shear_modulus: 0.0,
            oedometric_modulus: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stratigraphy {
    pub name: String,
    pub layers: Vec<SoilLayer>,
}

impl Default for Stratigraphy {
    fn default() -> Self {
        Self { name: tr("Colonna 1").into(), layers: vec![SoilLayer::default()] }
    }
}

impl Stratigraphy {
    pub fn weighted_foundation_moduli(&self) -> Option<(f64, f64)> {
        if self.layers.is_empty()
            || self.layers.iter().any(|layer| {
                !layer.thickness.is_finite()
                    || layer.thickness <= 0.0
                    || !layer.elastic_modulus.is_finite()
                    || layer.elastic_modulus < 0.0
                    || !layer.shear_modulus.is_finite()
                    || layer.shear_modulus < 0.0
            })
        {
            return None;
        }
        let thickness: f64 = self.layers.iter().map(|layer| layer.thickness).sum();
        let normal = self.layers.iter().map(|layer| layer.elastic_modulus * layer.thickness).sum::<f64>() / thickness;
        let tangent = self.layers.iter().map(|layer| layer.shear_modulus * layer.thickness).sum::<f64>() / thickness;
        (normal.is_finite() && tangent.is_finite()).then_some((normal, tangent))
    }
}

fn default_stratigraphies() -> Vec<Stratigraphy> {
    vec![Stratigraphy::default()]
}

/// The walls that govern the collapse of a structure.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GoverningWalls {
    /// Prevailing height over length.
    pub slenderness: f64,
    /// What q0 is multiplied by for the way they collapse: kw.
    pub factor: f64,
}

/// What a project declares of its structure along a direction, where q comes from the code.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeclaredBehaviour {
    pub structure: SeismicStructure,
    pub system: SeismicSystem,
    pub layout: SeismicLayout,
    pub q0: f64,
    /// αu/α1.
    pub overstrength_ratio: f64,
    pub walls: Option<GoverningWalls>,
}

impl Default for DeclaredBehaviour {
    fn default() -> Self {
        let (structure, system, layout) = Default::default();
        Self { structure, system, layout, q0: 1.0, overstrength_ratio: 1.0, walls: None }
    }
}

impl DeclaredBehaviour {
    /// `regularity` is the factor of the code for the regularity in elevation.
    pub fn factor(&self, regularity: f64) -> f64 {
        self.q0 * regularity * self.overstrength_ratio * self.walls.map_or(1.0, |walls| walls.factor)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectData {
    /// The id of the code of practice.
    pub norm_id: String,
    pub seismic: bool,
    pub usage: UsageClass,
    pub ductility: RcDuctilityClass,
    pub existing_building: crate::ExistingBuildingData,
    pub p_delta: crate::PDeltaSettings,
    pub frame_pushover: crate::FramePushoverSettings,
    pub nonlinear_links: crate::NonlinearLinkSettings,
    pub cyclic_links: crate::CyclicLinkData,
    pub nonlinear_foundations: crate::NonlinearFoundationSettings,
    pub non_dissipative: bool,
    /// One of `SeismicRules::structural_behaviours`; without it q has only the limits common to all.
    pub structural_behaviour: Option<ChoiceId>,
    pub construction_type: ConstructionType,
    /// Years; zero takes that of the code for `construction_type`.
    pub nominal_life: f64,
    pub q_from_code: bool,
    pub qx: f64,
    pub qy: f64,
    pub qz: f64,
    /// Along x and y, read where `q_from_code`.
    pub behaviour: [DeclaredBehaviour; 2],
    pub isolated: bool,
    pub regular_elevation: bool,
    pub regular_plan: bool,
    /// Without it the spectra follow the code of the project.
    pub spectrum_norm_id: Option<String>,
    /// The hazard of the site at each limit state to analyse; without it the analyses take the spectra they are given.
    pub site_hazards: Vec<crate::LimitStateHazard>,
    /// How the earthquake of `site_hazards` is analysed.
    pub seismic_analysis: Option<crate::SeismicAnalysisData>,
    /// One of `SeismicRules::soil_categories`.
    pub soil_category: ChoiceId,
    /// One of `SeismicRules::topographic_categories`.
    pub topographic_category: ChoiceId,
    pub topographic_factor: f64,
    pub geometric_seismic_multiplier: f64,
    pub spectrum: ResponseSpectrum,
    pub time_history: crate::TimeHistoryInput,
    pub nonlinear_time_history: crate::NonlinearTimeHistorySettings,
    pub timber_service_class: crate::TimberServiceClass,
    pub timber_load_duration: crate::LoadDuration,
    pub fundamental_period: Option<f64>,
    pub characteristic_period: Option<f64>,
    pub case_limit_states: BTreeMap<usize, crate::VerificationLimitState>,
    pub combination_limit_states: BTreeMap<usize, crate::VerificationLimitState>,
    pub material_data: BTreeMap<usize, MaterialData>,
    pub rebar_layers: Vec<RebarLayerData>,
    pub shear_reinforcement: RcShearReinforcement,
    pub shell_reinforcement: BTreeMap<usize, Vec<ShellReinforcementZone>>,
    pub shell_base_reinforcement: BTreeMap<usize, crate::ShellBaseReinforcementData>,
    pub shell_service: crate::ShellServiceData,
    pub shell_wall_base_reinforcement: BTreeMap<usize, crate::ShellWallBaseReinforcementData>,
    pub cover_defaults: crate::CoverDefaults,
    pub durability: DurabilityData,
    pub stiffness_factors: Vec<StiffnessFactor>,
    pub stratigraphies: Vec<Stratigraphy>,
    pub uniaxial_materials: Vec<crate::UniaxialMaterial>,
    pub snow: crate::SnowInput,
    pub snow_case: usize,
    pub snow_roof_assignments: BTreeMap<usize, crate::RoofSide>,
    pub wind: crate::WindInput,
    pub wind_case: usize,
    pub wind_assignments: BTreeMap<usize, crate::WindSide>,
    pub profile_data: BTreeMap<usize, crate::ProfileData>,
    pub infill_types: Vec<crate::InfillData>,
    pub local_mechanisms: Vec<crate::LocalMechanismData>,
    pub global_stability: crate::GlobalStabilityData,
    pub connector_types: Vec<crate::ConnectorData>,
    pub foundation_types: Vec<crate::FoundationData>,
    pub blocks: Vec<crate::BlockDefinition>,
    pub verification_fingerprint: Option<String>,
    pub verification_summaries: Vec<crate::VerificationElementSummary>,
    pub groups: Vec<crate::ElementGroup>,
    pub frames: Vec<crate::PlaneDefinition>,
    pub work_planes: Vec<crate::PlaneDefinition>,
    pub custom_sections: BTreeMap<usize, crate::CustomSectionData>,
    pub member_ribs: BTreeMap<usize, crate::RibModel>,
    pub member_plastic_hinges: BTreeMap<usize, crate::PlasticHingeData>,
    /// Hinges of a member beyond the first: the other end, the other axis.
    pub member_further_hinges: BTreeMap<usize, Vec<crate::PlasticHingeData>>,
    /// Hinges that the seismic pushover adds with the laws of the sections.
    pub member_section_hinges: BTreeMap<usize, crate::SectionHinges>,
    /// The floors are infinitely stiff, or the model is one wall: the pushover of a masonry may then leave out the state of the piers of each
    /// storey.
    pub masonry_piers_left_out: bool,
    /// The reinforced masonry is designed by capacity: the shear of its walls comes from their bending resistance.
    pub masonry_capacity_design: bool,
    pub member_wall_reinforcements: BTreeMap<usize, usize>,
    /// Type of wrap of each member.
    pub member_wrappings: BTreeMap<usize, usize>,
    pub shell_wall_reinforcements: BTreeMap<usize, usize>,
    /// What is done on elements and no check reads: the report names it on each of them.
    pub unchecked_works: Vec<crate::UncheckedWork>,
    /// Of the existing masonry of each shell.
    pub shell_masonry_states: BTreeMap<usize, crate::MasonryStateData>,
    /// Of the masonry shells between two openings one above the other, or over an opening.
    pub shell_masonry_spandrels: BTreeMap<usize, crate::MasonrySpandrelData>,
    /// Shells that carry weight alone: the earthquake is of the other members.
    pub secondary_shells: BTreeSet<usize>,
    pub stairs: Vec<crate::StairRecord>,
    pub trusses: Vec<crate::TrussRecord>,
    pub floors: Vec<crate::FloorRecord>,
    pub wrapping_types: Vec<crate::WrappingData>,
    pub wall_reinforcement_types: Vec<crate::WallReinforcementData>,
}

impl Default for ProjectData {
    fn default() -> Self {
        Self {
            norm_id: "it.ntc2018".into(),
            seismic: true,
            usage: UsageClass::II,
            ductility: RcDuctilityClass::High,
            existing_building: crate::ExistingBuildingData::default(),
            p_delta: crate::PDeltaSettings::default(),
            frame_pushover: crate::FramePushoverSettings::default(),
            nonlinear_links: crate::NonlinearLinkSettings::default(),
            cyclic_links: crate::CyclicLinkData::default(),
            nonlinear_foundations: crate::NonlinearFoundationSettings::default(),
            non_dissipative: false,
            structural_behaviour: None,
            construction_type: ConstructionType::Ordinary,
            nominal_life: 0.0,
            q_from_code: false,
            qx: 1.0,
            qy: 1.0,
            qz: 1.0,
            behaviour: Default::default(),
            isolated: false,
            regular_elevation: true,
            regular_plan: true,
            spectrum_norm_id: None,
            site_hazards: Vec::new(),
            seismic_analysis: None,
            soil_category: "A".into(),
            topographic_category: "T1".into(),
            topographic_factor: 1.0,
            geometric_seismic_multiplier: 1.0,
            spectrum: default_spectrum(),
            time_history: crate::TimeHistoryInput::default(),
            nonlinear_time_history: crate::NonlinearTimeHistorySettings::default(),
            timber_service_class: crate::TimberServiceClass::default(),
            timber_load_duration: crate::LoadDuration::default(),
            fundamental_period: None,
            characteristic_period: None,
            case_limit_states: BTreeMap::new(),
            combination_limit_states: BTreeMap::new(),
            material_data: BTreeMap::new(),
            rebar_layers: Vec::new(),
            shear_reinforcement: RcShearReinforcement::default(),
            shell_reinforcement: BTreeMap::new(),
            shell_base_reinforcement: BTreeMap::new(),
            shell_service: crate::ShellServiceData::default(),
            shell_wall_base_reinforcement: BTreeMap::new(),
            cover_defaults: crate::CoverDefaults::default(),
            durability: DurabilityData::default(),
            stiffness_factors: default_stiffness_factors(),
            stratigraphies: default_stratigraphies(),
            uniaxial_materials: default_uniaxial_materials(),
            snow: Default::default(),
            snow_case: 0,
            snow_roof_assignments: BTreeMap::new(),
            wind: Default::default(),
            wind_case: 0,
            wind_assignments: BTreeMap::new(),
            profile_data: BTreeMap::new(),
            infill_types: default_infill_types(),
            local_mechanisms: Vec::new(),
            global_stability: Default::default(),
            connector_types: default_connector_types(),
            foundation_types: default_foundation_types(),
            blocks: Vec::new(),
            verification_fingerprint: None,
            verification_summaries: Vec::new(),
            groups: Vec::new(),
            frames: Vec::new(),
            work_planes: Vec::new(),
            custom_sections: Default::default(),
            member_ribs: Default::default(),
            member_plastic_hinges: Default::default(),
            member_further_hinges: Default::default(),
            member_section_hinges: Default::default(),
            masonry_piers_left_out: false,
            masonry_capacity_design: false,
            member_wrappings: Default::default(),
            member_wall_reinforcements: Default::default(),
            shell_wall_reinforcements: Default::default(),
            unchecked_works: Vec::new(),
            shell_masonry_states: Default::default(),
            secondary_shells: Default::default(),
            shell_masonry_spandrels: Default::default(),
            stairs: Vec::new(),
            trusses: Vec::new(),
            floors: Vec::new(),
            wrapping_types: Vec::new(),
            wall_reinforcement_types: Vec::new(),
        }
    }
}

fn default_foundation_types() -> Vec<crate::FoundationData> {
    vec![crate::FoundationData::default()]
}

fn default_connector_types() -> Vec<crate::ConnectorData> {
    vec![crate::ConnectorData::default()]
}

fn default_infill_types() -> Vec<crate::InfillData> {
    vec![crate::InfillData::default()]
}

fn default_uniaxial_materials() -> Vec<crate::UniaxialMaterial> {
    vec![crate::UniaxialMaterial::default()]
}

fn default_stiffness_factors() -> Vec<StiffnessFactor> {
    vec![StiffnessFactor::default()]
}

/// Empty until the site or the user gives it, with its damping.
fn default_spectrum() -> ResponseSpectrum {
    ResponseSpectrum { points: Vec::new(), damping_ratio: 0.0 }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LevelData {
    pub name: String,
    pub height: f64,
    /// Its nodes move in plan as one plate.
    pub rigid_diaphragm: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnalysisModel {
    pub name: String,
    pub project: ProjectData,
    pub nodes: Vec<Node>,
    pub materials: Vec<Material>,
    pub sections: Vec<Section>,
    pub members: Vec<Member>,
    pub load_cases: Vec<LoadCase>,
    /// Group of the load cases that are alternatives, as the states of the wind or of the snow: a combination takes one of a group.
    pub exclusive_cases: BTreeMap<usize, String>,
    pub combinations: Vec<LoadCombination>,
    pub node_loads: Vec<NodeLoad>,
    pub support_settlements: Vec<SupportSettlement>,
    pub member_loads: Vec<MemberLoad>,
    pub member_point_loads: Vec<MemberPointLoad>,
    pub thermal_loads: Vec<ThermalLoad>,
    pub prestrain_loads: Vec<PrestrainLoad>,
    pub rigid_links: Vec<RigidLink>,
    pub links: Vec<crate::LinkElement>,
    pub connections: Vec<crate::ConnectionElement>,
    pub force_joints: Vec<crate::ForceJointData>,
    pub shells: Vec<Shell>,
    pub block_instances: Vec<crate::BlockInstance>,
    pub surface_loads: Vec<SurfaceLoad>,
    pub shell_thermal_loads: Vec<ShellThermalLoad>,
    pub shell_edge_loads: Vec<ShellEdgeLoad>,
    pub shell_supports: Vec<ShellSupport>,
    pub levels: Vec<LevelData>,
    pub node_levels: BTreeMap<usize, usize>,
    pub member_stiffness: BTreeMap<usize, usize>,
    pub member_stratigraphy: BTreeMap<usize, usize>,
    pub node_foundations: BTreeMap<usize, crate::NodeFoundationData>,
    pub foundation_reinforcement: BTreeMap<usize, crate::FoundationReinforcementData>,
    pub node_reinforcement: BTreeMap<usize, crate::NodeReinforcementData>,
    pub member_covers: BTreeMap<usize, f64>,
    /// Where the section of a project element sits from its axis (m): [left, up], looking from
    /// the start to the end. Keyed by the element, so every piece of a cut member shares it.
    pub element_section_offsets: BTreeMap<u64, [f64; 2]>,
    pub member_reinforcement: BTreeMap<usize, MemberReinforcementData>,
    pub member_verification: BTreeMap<usize, crate::MemberVerificationData>,
    pub shell_covers: BTreeMap<usize, f64>,
}

impl Default for AnalysisModel {
    fn default() -> Self {
        Self {
            name: tr("Modello strutturale").into(),
            project: ProjectData::default(),
            nodes: Vec::new(),
            materials: Vec::new(),
            sections: Vec::new(),
            members: Vec::new(),
            load_cases: vec![LoadCase { name: tr("Permanenti").into(), self_weight_factor: 1.0 }],
            exclusive_cases: BTreeMap::new(),
            combinations: Vec::new(),
            node_loads: Vec::new(),
            support_settlements: Vec::new(),
            member_loads: Vec::new(),
            member_point_loads: Vec::new(),
            thermal_loads: Vec::new(),
            prestrain_loads: Vec::new(),
            rigid_links: Vec::new(),
            links: Vec::new(),
            connections: Vec::new(),
            force_joints: Vec::new(),
            shells: Vec::new(),
            block_instances: Vec::new(),
            surface_loads: Vec::new(),
            shell_thermal_loads: Vec::new(),
            shell_edge_loads: Vec::new(),
            shell_supports: Vec::new(),
            levels: default_levels(),
            node_levels: BTreeMap::new(),
            member_stiffness: BTreeMap::new(),
            member_stratigraphy: BTreeMap::new(),
            node_foundations: BTreeMap::new(),
            foundation_reinforcement: BTreeMap::new(),
            node_reinforcement: BTreeMap::new(),
            member_covers: BTreeMap::new(),
            element_section_offsets: BTreeMap::new(),
            member_reinforcement: BTreeMap::new(),
            member_verification: BTreeMap::new(),
            shell_covers: BTreeMap::new(),
        }
    }
}

fn default_levels() -> Vec<LevelData> {
    vec![LevelData { name: tr("Livello 1").into(), height: 0.0, rigid_diaphragm: false }]
}

impl AnalysisModel {
    pub fn member_reinforcement(&self, index: usize) -> MemberReinforcementData {
        self.member_reinforcement.get(&index).cloned().unwrap_or_else(|| MemberReinforcementData {
            longitudinal: self.project.rebar_layers.clone(),
            shear: self.project.shear_reinforcement,
            stirrup_blocks: Vec::new(),
            longitudinal_sections: Vec::new(),
        })
    }

    pub fn level_elevation(&self, level: usize) -> f64 {
        self.levels.iter().take(level.saturating_add(1)).map(|level| level.height).sum()
    }

    /// The load cases that act on something: loads, imposed strains and settlements, or the weight of the model.
    pub fn loaded_cases(&self) -> BTreeSet<usize> {
        let weights = self.load_cases.iter().enumerate().filter(|(_, case)| case.self_weight_factor != 0.0).map(|(index, _)| index);
        weights
            .chain(self.node_loads.iter().map(|load| load.case))
            .chain(self.support_settlements.iter().map(|load| load.case))
            .chain(self.member_loads.iter().map(|load| load.case))
            .chain(self.member_point_loads.iter().map(|load| load.case))
            .chain(self.thermal_loads.iter().map(|load| load.case))
            .chain(self.prestrain_loads.iter().map(|load| load.case))
            .chain(self.surface_loads.iter().map(|load| load.case))
            .chain(self.shell_thermal_loads.iter().map(|load| load.case))
            .chain(self.shell_edge_loads.iter().map(|load| load.case))
            .collect()
    }

    pub fn is_nonstructural_floor_master(&self, node: usize) -> bool {
        if !self.project.floors.iter().any(|floor| floor.master == node) {
            return false;
        }
        let Some(data) = self.nodes.get(node) else { return false };
        if data.support.count() > 0
            || data.springs.iter().any(|value| *value != 0.0)
            || data.mass.iter().any(|value| *value != 0.0)
            || self.node_foundations.contains_key(&node)
            || self.node_loads.iter().any(|load| load.node == node)
            || self.support_settlements.iter().any(|settlement| settlement.node == node)
        {
            return false;
        }
        !self.members.iter().any(|member| member.start == node || member.end == node)
            && !self.shells.iter().any(|shell| shell.nodes.contains(&node))
            && !self.rigid_links.iter().any(|link| link.master == node || link.slave == node)
            && !self.links.iter().any(|link| link.start == node || link.end == node)
            && !self.connections.iter().any(|connection| connection.start == node || connection.end == node)
    }

    pub fn support_at(&self, node: usize) -> Support {
        let mut support = self.nodes.get(node).map_or(Support::FREE, |node| node.support);
        for restraint in &self.shell_supports {
            let Some(shell) = self.shells.get(restraint.shell) else { continue };
            let applies = match restraint.edge {
                Some(edge) if edge < shell.nodes.len() => shell.nodes[edge] == node || shell.nodes[(edge + 1) % shell.nodes.len()] == node,
                Some(_) => false,
                None => shell.nodes.contains(&node),
            };
            if applies {
                for dof in 0..6 {
                    support.set(dof, support.get(dof) || restraint.support.get(dof));
                }
            }
        }
        support
    }

    pub fn demo() -> Self {
        let mut model = Self { name: tr("Telaio dimostrativo").into(), ..Self::default() };
        model.materials.push(Material::concrete(tr("C30/37 — valori dimostrativi")));
        model.project.material_data.insert(0, MaterialData::c30_37_b450c());
        model.project.stratigraphies[0].layers[0] = SoilLayer {
            thickness: 3.0,
            unit_weight: 18_000.0,
            effective_unit_weight: 10_000.0,
            friction_angle: 30.0_f64.to_radians(),
            elastic_modulus: 20.0e6,
            shear_modulus: 8.0e6,
            oedometric_modulus: 20.0e6,
            ..SoilLayer::default()
        };
        model.sections.push(Section::rectangular("30 × 30 cm", 0.30, 0.30));
        model.sections.push(Section::rectangular("30 × 50 cm", 0.30, 0.50));
        model.levels.push(LevelData { name: tr("Livello 2").into(), height: 3.0, rigid_diaphragm: false });
        for z in [0.0, 3.0] {
            for (x, y) in [(0.0, 0.0), (5.0, 0.0), (5.0, 5.0), (0.0, 5.0)] {
                let index = model.nodes.len();
                model.nodes.push(Node {
                    name: format!("N{}", index + 1),
                    position: V3::new(x, y, z),
                    support: if z == 0.0 { Support::FIXED } else { Support::FREE },
                    springs: [0.0; 6],
                    mass: [0.0; 6],
                });
                model.node_levels.insert(index, usize::from(z > 0.0));
            }
        }
        model.project.foundation_types[0] = crate::FoundationData { half_side: 1.5, height: 0.6, ..Default::default() };
        let footing_bars = crate::FoundationReinforcementData { diameter: 0.016, spacing: [0.20; 2], ..Default::default() };
        for node in 0..4 {
            model.node_foundations.insert(
                node,
                crate::NodeFoundationData {
                    verification: Some(crate::FoundationVerificationData { width: 3.0, length: 3.0, capacity_pressure: 500_000.0 }),
                    soil_verification: Some(crate::FoundationSoilVerificationData {
                        depth: 1.0,
                        surcharge: 0.0,
                        shape_factors: [1.0; 3],
                        settlement_limit: 0.025,
                        time: 31_557_600.0,
                        instantaneous_settlement: 0.0,
                        differential_limit: 0.001,
                        base_friction_angle: 25.0_f64.to_radians(),
                    }),
                    ..Default::default()
                },
            );
            model.foundation_reinforcement.insert(node, footing_bars.clone());
        }
        for i in 0..4 {
            model.members.push(Member {
                name: format!("P{}", i + 1),
                start: i,
                end: i + 4,
                material: 0,
                section: 0,
                kind: MemberKind::Column,
                releases: [[false; 3]; 2],
                foundation: None,
                source_element: None,
                angle: 0.0,
            });
        }
        for (i, (a, b)) in [(4, 5), (5, 6), (6, 7), (7, 4)].into_iter().enumerate() {
            model.members.push(Member {
                name: format!("T{}", i + 1),
                start: a,
                end: b,
                material: 0,
                section: 1,
                kind: MemberKind::Beam,
                releases: [[false; 3]; 2],
                foundation: None,
                source_element: None,
                angle: 0.0,
            });
        }
        // Two-leg φ8 stirrups every 100 mm: 2 · 50.27 mm².
        model.project.shear_reinforcement = RcShearReinforcement { area: 100.5e-6, spacing: 0.10, stirrup_diameter: 0.008, ..Default::default() };
        for member in 0..model.members.len() {
            let back_depth = if member < 4 { 0.24 } else { 0.44 };
            model.member_covers.insert(member, 0.06);
            model.member_reinforcement.insert(
                member,
                MemberReinforcementData {
                    longitudinal: vec![
                        RebarLayerData { position: 0.0, depth: 0.06, diameter: 0.016, count: 2 },
                        RebarLayerData { position: 0.0, depth: back_depth, diameter: 0.016, count: 2 },
                    ],
                    shear: model.project.shear_reinforcement,
                    stirrup_blocks: Vec::new(),
                    longitudinal_sections: Vec::new(),
                },
            );
        }
        model.load_cases[0].self_weight_factor = 0.0;
        model.node_loads.push(NodeLoad { case: 0, node: 5, force: V3::new(10_000.0, 0.0, -50_000.0), moment: V3::ZERO });
        model
    }

    pub fn bounds(&self) -> Option<(V3, V3)> {
        let first = self.nodes.first()?.position;
        let mut lo = first;
        let mut hi = first;
        for node in &self.nodes[1..] {
            lo.x = lo.x.min(node.position.x);
            lo.y = lo.y.min(node.position.y);
            lo.z = lo.z.min(node.position.z);
            hi.x = hi.x.max(node.position.x);
            hi.y = hi.y.max(node.position.y);
            hi.z = hi.z.max(node.position.z);
        }
        Some((lo, hi))
    }
}

#[cfg(test)]
mod stratigraphy_tests {
    use super::{SoilLayer, Stratigraphy};

    #[test]
    fn weighted_moduli_use_layer_thicknesses() {
        let layers = vec![
            SoilLayer { thickness: 2.0, elastic_modulus: 10.0, shear_modulus: 4.0, ..SoilLayer::default() },
            SoilLayer { thickness: 1.0, elastic_modulus: 20.0, shear_modulus: 10.0, ..SoilLayer::default() },
        ];
        let stratigraphy = Stratigraphy { layers, ..Default::default() };
        let (normal, tangent) = stratigraphy.weighted_foundation_moduli().expect("valid layers");
        assert!((normal - 40.0 / 3.0).abs() < 1.0e-12);
        assert!((tangent - 6.0).abs() < 1.0e-12);
    }

    #[test]
    fn invalid_or_empty_layers_do_not_produce_moduli() {
        let mut stratigraphy = Stratigraphy { layers: Vec::new(), ..Stratigraphy::default() };
        assert_eq!(stratigraphy.weighted_foundation_moduli(), None);
        stratigraphy.layers.push(SoilLayer::default());
        stratigraphy.layers[0].thickness = 0.0;
        assert_eq!(stratigraphy.weighted_foundation_moduli(), None);
        stratigraphy.layers[0].thickness = f64::NAN;
        assert_eq!(stratigraphy.weighted_foundation_moduli(), None);
        stratigraphy.layers[0].thickness = 1.0;
        stratigraphy.layers[0].elastic_modulus = -1.0;
        assert_eq!(stratigraphy.weighted_foundation_moduli(), None);
    }
}

#[cfg(test)]
mod stiffness_curve_tests {
    use super::{StiffnessFactor, StiffnessPoint};

    #[test]
    fn stiffness_curve_interpolates_and_clamps() {
        let factor = StiffnessFactor {
            curve: vec![
                StiffnessPoint { axial_ratio: 0.5, factor: 0.7 },
                StiffnessPoint { axial_ratio: 0.0, factor: 0.5 },
                StiffnessPoint { axial_ratio: 0.3, factor: 0.5 },
            ],
            ..StiffnessFactor::default()
        };
        assert_eq!(factor.factor_at(-0.1), Some(0.5));
        assert_eq!(factor.factor_at(0.4), Some(0.6));
        assert_eq!(factor.factor_at(0.8), Some(0.7));
        assert_eq!(factor.factor_at(1.0), Some(0.7));
        assert_eq!(factor.factor_at(f64::NAN), None);
    }

    #[test]
    fn empty_curve_preserves_constant_factor() {
        let factor = StiffnessFactor { bending: 0.75, ..StiffnessFactor::default() };
        assert_eq!(factor.factor_at(0.3), Some(0.75));
    }
}
