// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Polymer sheets, reinforced mortar and steel jackets given round a member: the confinement of a column and the shear of a beam or a column in the
//! report.

use crate::frp::frp_sheet;
use crate::i18n::{tr, trf};
use crate::verification::{confidence_factor, missing};
use crate::{
    AnalysisError, AnalysisModel, ConfinedShape, EntityKind, FrcmConfinement, FrcmCore, FrcmShearJacket, FrpConfinement, FrpShearStrips, FrpSheet, FrpSupport,
    FrpSupportKind, FrpWrap, MaterialData, MaterialKind, MemberKind, RcShearCheck, StrengthenedMaterial, UnverifiedReason, VerificationCase, VerificationKind,
    VerificationLimitState, VerificationReport, frcm_beam_shear, frcm_confining_pressure, frp_bond, frp_bond_width, frp_confining_pressure,
    frp_round_shear_resistance, frp_shear_resistance,
};
use bimopen_structure_norm_api::{CompositeKind, ConfinedCompression, JacketedConcrete, NormPlugin, SteelJacket, WebWrap};
use serde::{Deserialize, Serialize};
use std::f64::consts::FRAC_PI_2;

/// Member, case, limit state and check a refusal is written under.
type Place = (usize, VerificationCase, VerificationLimitState, VerificationKind);

/// A wrap given to members: closed it confines a column and carries shear, in U it carries the shear of a beam. Zero means not given.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WrappingData {
    pub name: String,
    /// Fibre, reinforced mortar or steel.
    pub material: usize,
    pub layers: u32,
    /// All round; otherwise on the two sides and the soffit.
    pub closed: bool,
    /// Without gaps: the width of the strips and their spacing are not read.
    pub continuous: bool,
    pub strip_width: f64,
    /// Axis to axis, at right angles to the fibres.
    pub spacing: f64,
    /// Of the fibres to the axis of the member, in radians.
    pub fibre_angle: f64,
    pub corner_radius: f64,
    /// Height of web covered by a U, under the slab.
    pub web_height: f64,
    /// The ends of a U are held by devices: it works with the compressed side below too.
    pub anchored: bool,
    /// Of the whole jacket of reinforced mortar, and strength of its matrix.
    pub mortar_thickness: f64,
    pub mortar_strength: f64,
    /// Of the plates or the bands of a steel jacket, that reads neither layers nor fibres.
    pub steel_thickness: Option<f64>,
    /// Leg and thickness of the angles at its corners.
    pub steel_angle: Option<[f64; 2]>,
    /// Where the jacket holds the laps of the bars at the ends of the member.
    pub steel_lap: Option<SteelLapHold>,
}

/// Lengths from the end section.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SteelLapHold {
    /// Of the jacket without a break.
    pub length: f64,
    /// Rows of high-strength bolts that press the jacket on the faces.
    pub bolt_rows: Vec<f64>,
}

impl Default for WrappingData {
    fn default() -> Self {
        Self {
            name: tr("Fasciatura 1").into(),
            material: 0,
            layers: 0,
            closed: true,
            continuous: true,
            strip_width: 0.0,
            spacing: 0.0,
            fibre_angle: FRAC_PI_2,
            corner_radius: 0.0,
            web_height: 0.0,
            anchored: false,
            mortar_thickness: 0.0,
            mortar_strength: 0.0,
            steel_thickness: None,
            steel_angle: None,
            steel_lap: None,
        }
    }
}

pub(crate) fn is_seismic(limit_state: VerificationLimitState) -> bool {
    matches!(limit_state, VerificationLimitState::Seismic | VerificationLimitState::Damage)
}

pub(crate) fn has_steel_jacket(model: &AnalysisModel, member: usize) -> bool {
    let data = model.project.member_wrappings.get(&member).and_then(|wrap| model.project.wrapping_types.get(*wrap));
    let material = data.and_then(|data| model.project.material_data.get(&data.material));
    material.is_some_and(|material| material.kind == MaterialKind::Steel)
}

/// The greatest strengthened resistance over the bare one, where the code sets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Limit(Option<f64>);

impl Limit {
    pub(crate) fn of(
        kind: CompositeKind,
        material: StrengthenedMaterial,
        limit_state: VerificationLimitState,
        norm: &dyn NormPlugin,
    ) -> Result<Self, AnalysisError> {
        Ok(Self(norm.composite_resistance_limit(kind, material, is_seismic(limit_state))?))
    }

    pub(crate) fn apply(self, bare: f64, strengthened: f64) -> f64 {
        self.0.map_or(strengthened, |limit| strengthened.min(limit * bare))
    }
}

/// The rectangular web of a section in shear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WrappedWeb {
    pub width: f64,
    pub height: f64,
    pub effective_depth: f64,
    /// Compressed along its lower side, where a U is closed.
    pub compressed_below: bool,
    pub cot_theta: f64,
}

/// The strength of a confined core, for a compression that keeps the whole section compressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ConfinedCore {
    pub strength: f64,
    round: bool,
    /// Greatest eccentricities along the height and the width.
    reach: [f64; 2],
}

impl ConfinedCore {
    /// Small eccentricity: the resultant within the kernel of the section.
    pub(crate) fn holds(&self, axial_compression: f64, moment_y: f64, moment_z: f64) -> bool {
        let [along_height, along_width] = [moment_y / self.reach[0], moment_z / self.reach[1]].map(f64::abs);
        let sum = if self.round { along_height.hypot(along_width) } else { along_height + along_width };
        axial_compression > 0.0 && sum <= axial_compression
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Wrapping<'a> {
    element: &'a str,
    data: &'a WrappingData,
    material: &'a MaterialData,
    support: &'a MaterialData,
    confidence_factor: f64,
    /// Of the masonry, in kg/m³.
    density: f64,
    limit: Limit,
    column: bool,
    norm: &'a dyn NormPlugin,
}

/// None of a steel jacket.
fn composite(material: &MaterialData) -> Option<CompositeKind> {
    match material.kind {
        MaterialKind::Fibre => Some(CompositeKind::Polymer),
        MaterialKind::Frcm => Some(CompositeKind::Mortar),
        _ => None,
    }
}

/// Sizes, spacings or a shape out of what the rules cover.
pub(crate) fn refused<T>() -> Result<T, AnalysisError> {
    Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 })
}

impl<'a> Wrapping<'a> {
    /// The wrap a check of the member reads, where the code lets it carry the action. The walls of concrete have checks of their own; a
    /// U does nothing for masonry.
    pub(crate) fn of(
        model: &'a AnalysisModel,
        member_index: usize,
        limit_state: VerificationLimitState,
        norm: &'a dyn NormPlugin,
    ) -> Result<Option<Self>, AnalysisError> {
        let Some(kind) = model.project.member_wrappings.get(&member_index) else { return Ok(None) };
        let Some(member) = model.members.get(member_index) else { return Ok(None) };
        let support = model.project.material_data.get(&member.material);
        let Some(support) = support.filter(|support| matches!(support.kind, MaterialKind::ReinforcedConcrete | MaterialKind::Masonry)) else { return Ok(None) };
        let data = model.project.wrapping_types.get(*kind).ok_or_else(|| missing(member, "tipologia della fasciatura"))?;
        let material = model
            .project
            .material_data
            .get(&data.material)
            .filter(|material| matches!(material.kind, MaterialKind::Fibre | MaterialKind::Frcm | MaterialKind::Steel));
        let material = material.ok_or_else(|| missing(member, "materiale della fasciatura"))?;
        let (strengthened, read) = match support.kind {
            MaterialKind::Masonry => (StrengthenedMaterial::Masonry, data.closed),
            _ => (StrengthenedMaterial::Concrete, member.kind != MemberKind::Wall),
        };
        let kind = composite(material);
        let steel = kind.is_none();
        let seismic = |kind| norm.composite_under_earthquake(kind, strengthened);
        // The steel jackets are of the concrete alone.
        if !read || steel && support.kind == MaterialKind::Masonry || is_seismic(limit_state) && !kind.map_or(Ok(true), seismic)? {
            return Ok(None);
        }
        if steel {
            if !support.existing_material {
                return Err(missing(member, "materiale esistente, per la camicia in acciaio"));
            }
            if !(data.steel_thickness.is_some_and(|thickness| thickness > 0.0) && material.yield_strength > 0.0 && material.gamma_m0 > 0.0) {
                return Err(missing(member, "spessore e resistenza della camicia in acciaio"));
            }
        } else if data.layers == 0 {
            return Err(missing(member, "strati della fasciatura"));
        }
        if !data.continuous && !(data.strip_width > 0.0 && data.spacing > 0.0) {
            return Err(missing(member, "larghezza e passo delle strisce"));
        }
        Ok(Some(Self {
            element: &member.name,
            data,
            material,
            support,
            confidence_factor: confidence_factor(model, support),
            density: model.materials.get(member.material).map_or(0.0, |material| material.density),
            limit: kind.map_or(Ok(Limit(None)), |kind| Limit::of(kind, strengthened, limit_state, norm))?,
            column: member.kind == MemberKind::Column,
            norm,
        }))
    }

    /// The same, with what is missing written in the report. The wrap of a concrete member is read once for bending and shear: a code
    /// silent on it leaves both open.
    pub(crate) fn read(model: &'a AnalysisModel, place: Place, report: &mut VerificationReport, norm: &'a dyn NormPlugin) -> Option<Self> {
        let (member, case, limit_state, kind) = place;
        Self::of(model, member, limit_state, norm).unwrap_or_else(|error| {
            let shear = matches!(error, AnalysisError::Norm { .. }) && kind == VerificationKind::RcFlexure;
            for kind in [Some(kind), shear.then_some(VerificationKind::RcShear)].into_iter().flatten() {
                report.cannot_verify(member, case, limit_state, kind, UnverifiedReason::refused(&model.members[member].name, &error));
            }
            None
        })
    }

    /// The confined core of a column round, rectangular or, without `round`, of a shape the rules do not cover.
    pub(crate) fn confinement(
        &self,
        place: Place,
        round: Option<bool>,
        sides: [f64; 2],
        strength: f64,
        report: &mut VerificationReport,
    ) -> Option<ConfinedCore> {
        let core = if let Some(round) = round { self.core(round, sides, strength) } else { refused() };
        core.unwrap_or_else(|error| {
            let (member, case, limit_state, kind) = place;
            report.cannot_verify(member, case, limit_state, kind, self.reason(&error));
            None
        })
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.data.closed
    }

    /// Why a check goes on without the wrap.
    pub(crate) fn reason(&self, error: &AnalysisError) -> UnverifiedReason {
        let AnalysisError::Norm { refusal } = error else { return self.out_of_limits() };
        let values: [(&str, &dyn std::fmt::Display); 3] = [("element", &self.element), ("name", &self.data.name), ("reason", refusal)];
        UnverifiedReason::Refused { message: trf("{element}: fasciatura «{name}» non considerata: {reason}", &values) }
    }

    fn web_wrap(&self, compressed_below: bool) -> WebWrap {
        WebWrap { kind: self.kind(), closed: self.data.closed, beam: !self.column, compressed_below, anchored: self.data.anchored }
    }

    pub(crate) fn out_of_limits(&self) -> UnverifiedReason {
        let message = trf(
            "{element}: fasciatura «{name}» con dati mancanti o fuori dai limiti di applicazione; la verifica è quella senza",
            &[("element", &self.element), ("name", &self.data.name)],
        );
        UnverifiedReason::Refused { message }
    }

    fn sheet(&self, width: f64) -> FrpSheet {
        frp_sheet(self.material, self.data.layers, width)
    }

    fn kind(&self) -> CompositeKind {
        composite(self.material).unwrap_or(CompositeKind::Mortar)
    }

    /// The steel round a rectangular member; none when the wrap is a composite.
    fn steel_jacket(&self, sides: [f64; 2]) -> Result<Option<SteelJacket>, AnalysisError> {
        if composite(self.material).is_some() {
            return Ok(None);
        }
        if !self.data.closed {
            return refused();
        }
        let [band_height, spacing] = self.strips(1.0);
        Ok(Some(SteelJacket {
            sides,
            thickness: self.data.steel_thickness.unwrap_or(0.0),
            band_height,
            spacing,
            corner_radius: self.data.corner_radius,
            angle: self.data.steel_angle.unwrap_or([0.0; 2]),
            yield_strength: self.material.yield_strength / self.material.gamma_m0,
        }))
    }

    /// Width and spacing of the strips; `whole` is the width of a sheet without gaps.
    fn strips(&self, whole: f64) -> [f64; 2] {
        if self.data.continuous { [whole; 2] } else { [self.data.strip_width, self.data.spacing] }
    }

    /// The concrete of a rectangular member within a steel jacket, up to its greatest strain, and what holds the laps of its bars; none
    /// of a composite.
    pub(crate) fn steel_core(&self, sides: [f64; 2]) -> Result<Option<(JacketedConcrete, Option<&SteelLapHold>)>, AnalysisError> {
        let Some(jacket) = self.steel_jacket(sides)? else { return Ok(None) };
        let concrete = self.norm.steel_jacketed_concrete(&jacket, self.support.concrete_strength / self.confidence_factor)?;
        Ok(Some((concrete, self.data.steel_lap.as_ref())))
    }

    /// The core of a column of concrete or masonry with a design strength; none under a U. `sides` are width and height.
    fn core(&self, round: bool, sides: [f64; 2], design_strength: f64) -> Result<Option<ConfinedCore>, AnalysisError> {
        if !self.data.closed {
            return Ok(None);
        }
        let [width, height] = sides;
        if let Some(jacket) = self.steel_jacket(sides)? {
            if round {
                return refused();
            }
            let existing = self.support.concrete_strength / self.confidence_factor;
            let strength = design_strength * self.norm.steel_jacket_confinement(&jacket, existing)?;
            return Ok(Some(ConfinedCore { strength, round, reach: [height / 6.0, width / 6.0] }));
        }
        let shape = if round { ConfinedShape::Round { diameter: width } } else { ConfinedShape::Rectangular { sides, corner_radius: self.data.corner_radius } };
        let masonry = self.support.kind == MaterialKind::Masonry;
        let material = if masonry { StrengthenedMaterial::Masonry } else { StrengthenedMaterial::Concrete };
        if masonry && self.density <= 0.0 || !self.turns(round)? {
            return refused();
        }
        let effective_pressure = if self.kind() == CompositeKind::Polymer {
            let [strip, spacing] = self.strips(1.0);
            let sheet = self.sheet(strip);
            let jacket = FrpConfinement { shape, spacing, fibre_angle: FRAC_PI_2 - self.data.fibre_angle };
            let strain = self.norm.polymer_confinement_strain(&sheet)?;
            frp_confining_pressure(&jacket, &sheet, strain, material, self.norm)?
        } else {
            // A jacket without gaps, its fibres across the axis.
            if !self.data.continuous || (self.data.fibre_angle - FRAC_PI_2).abs() > 1.0e-9 {
                return refused();
            }
            let jacket =
                FrcmConfinement { shape, layers: self.data.layers, mortar_thickness: self.data.mortar_thickness, mortar_strength: self.data.mortar_strength };
            let core = if masonry { FrcmCore::Masonry(design_strength) } else { FrcmCore::Concrete(design_strength) };
            frcm_confining_pressure(&jacket, &crate::frcm::frcm_system(self.material), core, self.norm)?
        };
        let core = ConfinedCompression { kind: self.kind(), material, design_strength, density: self.density, effective_pressure };
        let confined = self.norm.confined_strength(&core)?;
        let strength = self.limit.apply(design_strength, (confined.strength / confined.model_factor).max(design_strength));
        let kernel = if round { [width / 8.0; 2] } else { [height / 6.0, width / 6.0] };
        let reach = kernel.map(|reach| reach * confined.kernel_share);
        Ok(Some(ConfinedCore { strength, round, reach }))
    }

    /// A closed wrap turns round corners that are rounded enough.
    fn turns(&self, round: bool) -> Result<bool, AnalysisError> {
        if round || !self.data.closed {
            return Ok(true);
        }
        let least = self.norm.composite_corner_radius(self.kind())?;
        Ok(self.data.corner_radius >= least * (1.0 - 1.0e-12))
    }

    /// VRd,f on a web.
    fn web_addition(&self, web: &WrappedWeb) -> Result<f64, AnalysisError> {
        if let Some(jacket) = self.steel_jacket([web.width, web.height])? {
            return Ok(self.norm.steel_jacket_shear(&jacket, web.effective_depth, web.cot_theta)?);
        }
        let data = self.data;
        let strut_angle = (1.0 / web.cot_theta).atan();
        let web_height = if data.closed { web.height } else { data.web_height };
        if !(web_height > 0.0 && web_height <= web.height && self.turns(false)?) {
            return refused();
        }
        let closed = self.norm.composite_web_closed(&self.web_wrap(web.compressed_below))?;
        if self.material.kind == MaterialKind::Frcm {
            let [strip, spacing] = self.strips(1.0);
            if strip > spacing || self.support.concrete_strength < self.norm.mortar_least_concrete()? {
                return refused();
            }
            let jacket =
                FrcmShearJacket { effective_depth: web.effective_depth, web_height, fibre_angle: data.fibre_angle, strut_angle, covered: strip / spacing };
            return frcm_beam_shear(&crate::frcm::frcm_system(self.material), data.layers, &jacket, self.norm);
        }
        let wrap = if closed { FrpWrap::Closed { corner_radius: data.corner_radius } } else { FrpWrap::U };
        let mut strips = FrpShearStrips {
            wrap,
            spacing: 0.0,
            fibre_angle: data.fibre_angle,
            strut_angle,
            web_width: web.width,
            web_height,
            effective_depth: web.effective_depth,
        };
        // A sheet without gaps is as wide as the crack it crosses.
        let [strip, spacing] = self.strips(frp_bond_width(&strips, &self.sheet(0.0), self.norm)?);
        strips.spacing = spacing;
        let sheet = self.sheet(strip);
        let support = FrpSupport {
            kind: FrpSupportKind::Concrete,
            compression_strength: self.support.concrete_strength,
            tension_strength: self.support.concrete_mean_tensile_strength(self.norm)?,
            confidence_factor: self.confidence_factor,
            width: frp_bond_width(&strips, &sheet, self.norm)?,
            joint_spacing: None,
        };
        frp_shear_resistance(&strips, &sheet, &frp_bond(&sheet, &support, self.material.fibre_system, 1.0, self.norm)?, self.norm)
    }

    /// VRd = min(VRd,s + VRd,f; VRd,c), not under the bare one, and what the wrap adds to the stirrups.
    pub(crate) fn web_shear(&self, web: &WrappedWeb, bare: &RcShearCheck) -> Result<[f64; 2], AnalysisError> {
        self.shear(self.web_addition(web)?, bare)
    }

    /// The same of a round section, wrapped without gaps with fibres across the axis.
    pub(crate) fn round_shear(&self, diameter: f64, cot_theta: f64, bare: &RcShearCheck) -> Result<[f64; 2], AnalysisError> {
        self.shear(self.round_addition(diameter, cot_theta)?, bare)
    }

    fn round_addition(&self, diameter: f64, cot_theta: f64) -> Result<f64, AnalysisError> {
        let across = (self.data.fibre_angle - FRAC_PI_2).abs() < 1.0e-9;
        if composite(self.material) != Some(CompositeKind::Polymer) || !self.data.closed || !self.data.continuous || !across {
            return refused();
        }
        frp_round_shear_resistance(diameter, &self.sheet(1.0), (1.0 / cot_theta).atan(), self.norm)
    }

    fn shear(&self, added: f64, bare: &RcShearCheck) -> Result<[f64; 2], AnalysisError> {
        let strengthened = (bare.transverse_capacity + added).min(bare.concrete_capacity);
        Ok([self.limit.apply(bare.capacity, strengthened), added])
    }
}
