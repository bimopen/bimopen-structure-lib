// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The polymer sheets given to a masonry member, in its checks in the plane.

mod lintel;
mod sheets;

use crate::frcm_wall::BareWall;
use crate::frp::frp_sheet;
use crate::verification::{confidence_factor, missing};
use crate::wall_across::strained_state;
use crate::wrapping::Limit;
use crate::{
    AnalysisError, AnalysisModel, CompositeBand, EntityKind, FrpBond, FrpSheet, FrpSupport, MasonryCouplingBeamCheck, MasonryCouplingBeamDemand, MaterialData,
    MaterialKind, Member, StrengthenedMaterial, StrengthenedWall, StrengthenedWallCheck, VerificationLimitState, WallPolymer, WallStress, WallStrips, frp_bond,
    frp_diagonal_shear_resistance, frp_wall_shear, frp_wall_shear_resistance,
};
use bimopen_structure_norm_api::{CompositeKind, FrpSupportKind, FrpWallRules, NormPlugin};

pub(crate) struct PolymerWall<'a> {
    member: &'a Member,
    data: &'a WallPolymer,
    fibre: &'a MaterialData,
    block: FrpSupportKind,
    rules: FrpWallRules,
    confidence_factor: f64,
    /// Along the wall, of the section from the nearer end.
    to_end: f64,
    limit_state: VerificationLimitState,
    spandrel: bool,
    norm: &'a dyn NormPlugin,
}

/// The section that a shear is checked in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BentWall {
    /// Resistance in bending without the sheets.
    pub bare: f64,
    pub moment: f64,
    pub axial_compression: f64,
}

/// A beam between two openings: its masonry works along the joints.
pub(crate) fn on_a_spandrel(model: &AnalysisModel, member: usize) -> bool {
    model.member_verification.get(&member).is_some_and(|design| design.masonry_coupling)
}

fn invalid() -> AnalysisError {
    AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 }
}

impl<'a> PolymerWall<'a> {
    pub(crate) fn of(
        model: &'a AnalysisModel,
        member_index: usize,
        limit_state: VerificationLimitState,
        to_end: f64,
        norm: &'a dyn NormPlugin,
    ) -> Result<Option<Self>, AnalysisError> {
        let member = &model.members[member_index];
        let kind = model.project.member_wall_reinforcements.get(&member_index).and_then(|kind| model.project.wall_reinforcement_types.get(*kind));
        let Some(data) = kind.and_then(|kind| kind.sheets()) else { return Ok(None) };
        let fibre = model.project.material_data.get(&data.material).filter(|material| material.kind == MaterialKind::Fibre);
        let fibre = fibre.ok_or_else(|| missing(member, "materiale delle fibre sulla parete"))?;
        if data.upright.layers + data.level.layers + data.diagonal.layers == 0 {
            return Err(missing(member, "strisce di rinforzo della parete"));
        }
        let block = data.block.filter(|block| *block != FrpSupportKind::Concrete).ok_or_else(|| missing(member, "tipo di blocco della muratura"))?;
        if data.block_compression == 0.0 {
            return Err(missing(member, "resistenza media dei blocchi"));
        }
        if data.load_factor == 0.0 {
            return Err(missing(member, "coefficiente del distacco intermedio"));
        }
        if !data.both_faces {
            return Err(missing(member, "rinforzo uguale sulle due facce"));
        }
        let masonry = model.project.material_data.get(&member.material).ok_or_else(|| missing(member, "materiale"))?;
        let confidence_factor = confidence_factor(model, masonry);
        Ok(Some(Self {
            member,
            data,
            fibre,
            block,
            rules: norm.polymer_wall()?,
            confidence_factor,
            to_end,
            limit_state,
            spandrel: on_a_spandrel(model, member_index),
            norm,
        }))
    }

    fn limited(&self, bare: f64, strengthened: f64) -> Result<f64, AnalysisError> {
        Ok(Limit::of(CompositeKind::Polymer, StrengthenedMaterial::Masonry, self.limit_state, self.norm)?.apply(bare, strengthened))
    }

    /// The strips of one face with their debonding, `spacing` that of the strips.
    fn glued(&self, strips: &WallStrips, spacing: f64) -> Result<(FrpSheet, FrpBond), AnalysisError> {
        if !(strips.width > 0.0 && spacing >= strips.width) {
            return Err(missing(self.member, "larghezza e passo delle strisce"));
        }
        if strips.block_across == 0.0 {
            return Err(missing(self.member, "dimensione dei blocchi attraverso le strisce"));
        }
        let sheet = frp_sheet(self.fibre, strips.layers, strips.width);
        let (level, modulus) = (self.data.levelling_thickness, self.data.levelling_modulus);
        if level < 0.0 || (level > 0.0 && modulus <= 0.0) {
            return Err(missing(self.member, "spessore e modulo elastico dello strato di regolarizzazione"));
        }
        let peeled = if level > 0.0 { self.norm.polymer_levelled(&sheet, level, modulus)? } else { sheet };
        let given = |value: f64, share: f64| if value > 0.0 { value } else { share * self.data.block_compression };
        let support = FrpSupport {
            kind: self.block,
            compression_strength: self.data.block_compression,
            tension_strength: given(self.data.block_tension, self.rules.block_tension),
            confidence_factor: self.confidence_factor,
            width: (peeled.width + strips.block_across).min(spacing).max(peeled.width),
            joint_spacing: strips.joint_spacing,
        };
        let bond = frp_bond(&peeled, &support, self.fibre.fibre_system, self.data.load_factor, self.norm)?;
        // The sheet strains with the mortar.
        let share = sheet.elastic_modulus / peeled.elastic_modulus;
        Ok((sheet, FrpBond { end_stress: share * bond.end_stress, intermediate_stress: share * bond.intermediate_stress, ..bond }))
    }

    /// The band round the top of a wall that nothing holds there.
    fn glued_band(&self) -> Result<(FrpSheet, FrpBond), AnalysisError> {
        let band = &self.data.across.band;
        self.glued(band, band.width + band.block_across)
    }

    /// εfd of a section with a length of sheet glued beyond it, or held at the end by devices.
    fn strain(&self, strips: &WallStrips, (sheet, bond): &(FrpSheet, FrpBond), beyond: f64) -> Result<f64, AnalysisError> {
        let between = self.norm.polymer_design_strain(sheet, bond, 0.0, 0.0)?;
        if beyond >= bond.optimal_length {
            return Ok(between);
        }
        let end = self.norm.polymer_end_stress(bond, beyond)?.max(strips.end_force / sheet.area());
        Ok(between.min(end / sheet.elastic_modulus))
    }

    /// The upright sheets with their strain in the section, none where nothing holds them.
    fn upright_at(&self, wall: &BareWall, to_end: f64) -> Result<Option<(FrpSheet, f64)>, AnalysisError> {
        let strips = &self.data.upright;
        if strips.layers == 0 {
            return Ok(None);
        }
        let spacing = if self.spandrel { strips.spacing } else { self.norm.polymer_upright_spacing(wall.thickness, strips.width, strips.spacing)? };
        let glued = self.glued(strips, spacing)?;
        let strain = self.strain(strips, &glued, to_end + strips.beyond)?;
        Ok((strain > 1.0e-9).then_some((glued.0, strain)))
    }

    /// Centres of the upright strips along the wall.
    fn centres(&self, length: f64) -> Result<Vec<f64>, AnalysisError> {
        let WallStrips { width, spacing, .. } = self.data.upright;
        if width > length {
            return Err(invalid());
        }
        let gaps = ((length - width) / spacing + 1.0e-9).floor();
        Ok((0..=gaps as usize).map(|strip| length / 2.0 + (strip as f64 - gaps / 2.0) * spacing).collect())
    }

    fn bent(&self, wall: &BareWall, sheet: &FrpSheet, strain: f64, axial_compression: f64) -> Result<StrengthenedWallCheck, AnalysisError> {
        let band = |centre: f64| CompositeBand {
            from: (centre - sheet.width / 2.0).max(0.0),
            to: (centre + sheet.width / 2.0).min(wall.length),
            area: 2.0 * sheet.area(),
        };
        StrengthenedWall {
            depth: wall.length,
            width: wall.thickness,
            stress: WallStress::Block { stress: self.norm.masonry_stress_block()? * self.along_axis(wall), share: self.rules.block_share },
            ultimate_strain: self.rules.masonry_strain,
            bands: self.centres(wall.length)?.into_iter().map(band).collect(),
            composite_modulus: sheet.elastic_modulus,
            composite_strain: strain,
        }
        .resistance(axial_compression)
        .map_err(|_| invalid())
    }

    /// MRd at an axial compression; `bare` is that of the masonry alone.
    pub(crate) fn moment(&self, wall: &BareWall, bare: f64, axial_compression: f64) -> Result<f64, AnalysisError> {
        let Some((sheet, strain)) = self.upright_at(wall, self.to_end)? else { return Ok(bare) };
        // Without a bare resistance the axial force alone already crushes the wall, or there is none.
        if bare == 0.0 && axial_compression > 0.0 {
            return Ok(bare);
        }
        let strengthened = self.bent(wall, &sheet, strain, axial_compression)?.moment / self.rules.model_factor;
        self.limited(bare, strengthened.max(bare))
    }

    /// VRd: `masonry` is that without the sheets, `compressed` that of a length under its compression.
    pub(crate) fn shear(
        &self,
        wall: &BareWall,
        section: &BentWall,
        masonry: f64,
        compressed: &dyn Fn(f64, f64) -> Result<f64, AnalysisError>,
    ) -> Result<f64, AnalysisError> {
        if self.data.diagonal.layers > 0 {
            return self.limited(masonry, self.diagonal(wall, masonry)?);
        }
        let upright = self.upright_at(wall, self.to_end)?;
        let level = &self.data.level;
        if level.layers > 0 && self.data.upright.layers == 0 {
            return Err(missing(self.member, "strisce verticali che chiudono il traliccio"));
        }
        // Pulled along, or where nothing holds the upright sheets, there is neither the added compression nor the tie of the truss.
        let Some((sheet, strain)) = upright.filter(|_| section.axial_compression >= 0.0) else { return Ok(masonry) };
        let resistance = self.moment(wall, section.bare, section.axial_compression)?;
        let friction = if resistance > 0.0 { masonry.max(self.friction(wall, section, (&sheet, strain), compressed)?) } else { masonry };
        if level.layers == 0 {
            return self.limited(masonry, friction);
        }
        if self.data.joint_friction_angle == 0.0 {
            return Err(missing(self.member, "angolo d'attrito dei giunti"));
        }
        let glued = self.glued(level, level.spacing)?;
        let depth = self.centres(wall.length)?.last().copied().ok_or_else(invalid)?;
        let strips = frp_wall_shear(&glued.0, self.strain(level, &glued, wall.length / 2.0)?, depth, level.spacing, self.norm)?;
        let strips = strips * self.norm.polymer_joint_friction(self.data.joint_friction_angle)?;
        // What the moment leaves to the tie of the truss.
        let tie = (resistance - section.moment.abs()).max(0.0) / (self.norm.polymer_panel_shear()?.moment_shift * depth);
        self.limited(masonry, frp_wall_shear_resistance(friction, strips.min(tie), self.strength_along_joints(wall), wall.thickness, depth, self.norm)?)
    }

    /// Design strength of the masonry along the axis of the member.
    fn along_axis(&self, wall: &BareWall) -> f64 {
        if self.spandrel { self.strength_along_joints(wall) } else { wall.design_strength }
    }

    /// What presses a part of a section in shear: the friction of the joints needs a compression across them.
    pub(crate) fn pressing(&self, compression: f64) -> f64 {
        if self.spandrel { 0.0 } else { compression }
    }

    /// The bending and the shear of a spandrel with its sheets.
    pub(crate) fn coupling(
        &self,
        wall: &BareWall,
        demand: &MasonryCouplingBeamDemand,
        bare: &MasonryCouplingBeamCheck,
        compressed: &dyn Fn(f64, f64) -> Result<f64, AnalysisError>,
    ) -> Result<MasonryCouplingBeamCheck, AnalysisError> {
        let MasonryCouplingBeamDemand { axial_compression, moment, .. } = *demand;
        let moment_capacity = self.moment(wall, bare.flexural.moment_capacity, axial_compression)?;
        let bent = BentWall { bare: bare.flexural.moment_capacity, moment, axial_compression };
        let diagonal = self.shear(wall, &bent, bare.diagonal_shear_capacity, compressed)?;
        bare.strengthened(demand, moment_capacity, diagonal, wall.height, self.norm)
    }

    /// Whether level strips cross the diagonal cracks of the wall.
    pub(crate) fn crosses_cracks(&self) -> bool {
        self.data.level.layers > 0
    }

    /// Design strength of the masonry along its joints.
    fn strength_along_joints(&self, wall: &BareWall) -> f64 {
        let given = self.data.compression_along_joints;
        if given > 0.0 { given / wall.safety_factor } else { self.rules.strength_along_joints * wall.design_strength }
    }

    /// Friction on the part that the moment leaves compressed, with the pull that the moment asks of the upright sheets.
    fn friction(
        &self,
        wall: &BareWall,
        section: &BentWall,
        (sheet, greatest): (&FrpSheet, f64),
        compressed: &dyn Fn(f64, f64) -> Result<f64, AnalysisError>,
    ) -> Result<f64, AnalysisError> {
        let at = |strain: f64| self.bent(wall, sheet, strain, section.axial_compression);
        let Some(state) = strained_state(section.moment.abs(), greatest, &at)? else { return Ok(0.0) };
        compressed(state.neutral_axis.min(wall.length), state.compression)
    }

    /// The pair of strips from corner to corner, on both faces.
    fn diagonal(&self, wall: &BareWall, masonry: f64) -> Result<f64, AnalysisError> {
        if !self.data.floor_ties {
            return Err(missing(self.member, "cordoli o catene ai piani"));
        }
        if self.data.level.layers > 0 {
            return Err(missing(self.member, "strisce orizzontali o diagonali, non entrambe"));
        }
        let strips = &self.data.diagonal;
        let glued = self.glued(strips, strips.width + strips.block_across)?;
        let stress = self.norm.polymer_end_stress(&glued.1, wall.length.hypot(wall.height) / 2.0)?;
        let angle = wall.height.atan2(wall.length);
        frp_diagonal_shear_resistance(masonry, glued.0.elastic_modulus, 2.0 * glued.0.area(), stress, angle, self.norm)
    }
}
