// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The reinforced mortar given to a masonry member, in its checks in the plane and across it.

mod edge_beam;
mod vault;

pub(crate) use vault::VaultSection;

use crate::verification::missing;
use crate::wall_across::{AcrossRow, AcrossSection, AcrossWall, Sheets, Tie};
use crate::wall_lintel::hanging_rows;
use crate::wrapping::{Limit, is_seismic};
use crate::{
    AnalysisError, AnalysisModel, CompositeBand, EntityKind, FrcmSystem, MasonryCouplingBeamCheck, MasonryCouplingBeamDemand, MaterialKind, Member,
    StrengthenedMaterial, StrengthenedWall, StrengthenedWallCheck, VerificationLimitState, WallHanging, WallMesh, WallStress, frcm_debonding_strain,
    frcm_fabric_strain, frcm_wall_crushing, frcm_wall_shear,
};
use bimopen_structure_norm_api::{CompositeKind, NormPlugin};

pub(crate) struct FrcmWall<'a> {
    member: &'a Member,
    data: &'a WallMesh,
    system: FrcmSystem,
    layers: u32,
    one_face: bool,
    anchored: bool,
    amplification: f64,
    /// Its masonry works along the joints.
    spandrel: bool,
    limit_state: VerificationLimitState,
    norm: &'a dyn NormPlugin,
}

/// A part of an arch or of a vault with a mesh along it.
pub(crate) fn on_a_vault(model: &AnalysisModel, member: usize) -> bool {
    let kind = model.project.member_wall_reinforcements.get(&member).and_then(|kind| model.project.wall_reinforcement_types.get(*kind));
    kind.and_then(|kind| kind.mesh()).is_some_and(|mesh| mesh.vault.is_some())
}

/// The wall without its reinforcement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BareWall {
    pub length: f64,
    pub thickness: f64,
    pub height: f64,
    pub design_strength: f64,
    /// Of the masonry.
    pub safety_factor: f64,
}

impl<'a> FrcmWall<'a> {
    pub(crate) fn of(
        model: &'a AnalysisModel,
        member_index: usize,
        limit_state: VerificationLimitState,
        norm: &'a dyn NormPlugin,
    ) -> Result<Option<Self>, AnalysisError> {
        let member = &model.members[member_index];
        let Some(kind) = model.project.member_wall_reinforcements.get(&member_index) else { return Ok(None) };
        let data = model.project.wall_reinforcement_types.get(*kind).ok_or_else(|| missing(member, "tipologia rinforzo parete"))?;
        let Some(data) = data.mesh() else { return Ok(None) };
        let material = model.project.material_data.get(&data.material).filter(|material| material.kind == MaterialKind::Frcm);
        let system = crate::frcm::frcm_system(material.ok_or_else(|| missing(member, "materiale FRCM"))?);
        // An edge beam may be all that the wall has.
        let on_faces = data.layers > 0 || data.edge_beam.layers == 0;
        if on_faces && (data.layers == 0 || !(1..=2).contains(&data.faces)) {
            return Err(missing(member, "strati e facce del rinforzo FRCM"));
        }
        if data.amplification == 0.0 {
            return Err(missing(member, "coefficiente di amplificazione FRCM"));
        }
        Ok(Some(Self {
            member,
            data,
            system,
            layers: data.layers,
            one_face: data.faces == 1,
            anchored: data.anchored,
            amplification: data.amplification,
            spandrel: crate::polymer_wall::on_a_spandrel(model, member_index),
            limit_state,
            norm,
        }))
    }

    fn limited(&self, bare: f64, strengthened: f64) -> Result<f64, AnalysisError> {
        Ok(Limit::of(CompositeKind::Mortar, StrengthenedMaterial::Masonry, self.limit_state, self.norm)?.apply(bare, strengthened))
    }

    /// Vt,R = Vt + Vt,f, within the crushing of the diagonal.
    pub(crate) fn shear(&self, wall: &BareWall, bare: f64) -> Result<f64, AnalysisError> {
        if self.layers == 0 {
            return Ok(bare);
        }
        let added = frcm_wall_shear(&self.system, self.layers, wall.length.min(wall.height), self.one_face, self.amplification, self.norm)?;
        Ok(self.limited(bare, bare + added)?.min(frcm_wall_crushing(wall.design_strength, wall.thickness, wall.length, self.norm)?))
    }

    /// MRd at an axial compression, with the strain for debonding from the end, since the moment is greatest at the
    /// ends of a wall. Fibres not anchored add nothing.
    pub(crate) fn moment(&self, wall: &BareWall, bare: f64, axial_compression: f64) -> Result<f64, AnalysisError> {
        // Without a bare resistance the axial force alone already crushes the wall, or there is none.
        if self.layers == 0 || !self.anchored || (bare == 0.0 && axial_compression > 0.0) {
            return Ok(bare);
        }
        let strengthened = self.bent(wall, self.strains()?[1], axial_compression)?;
        self.limited(bare, strengthened.moment)
    }

    /// The wall as deep as it is long, with the mesh all over it.
    fn bent(&self, wall: &BareWall, strain: f64, axial_compression: f64) -> Result<StrengthenedWallCheck, AnalysisError> {
        let [ultimate_strain, share] = self.block()?;
        let strength = if self.spandrel { self.along_joints(wall)? } else { wall.design_strength };
        StrengthenedWall {
            depth: wall.length,
            width: wall.thickness,
            stress: WallStress::Block { stress: self.norm.masonry_stress_block()? * strength, share },
            ultimate_strain,
            bands: vec![CompositeBand { from: 0.0, to: wall.length, area: self.fibres(wall) }],
            composite_modulus: self.system.elastic_modulus,
            composite_strain: strain,
        }
        .resistance(axial_compression)
        .map_err(|_| AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 })
    }

    fn fibres(&self, wall: &BareWall) -> f64 {
        f64::from(self.layers) * self.system.thickness * wall.length
    }

    /// The bending and the shear of a spandrel with its mesh.
    pub(crate) fn coupling(
        &self,
        wall: &BareWall,
        demand: &MasonryCouplingBeamDemand,
        bare: &MasonryCouplingBeamCheck,
    ) -> Result<MasonryCouplingBeamCheck, AnalysisError> {
        let moment = self.moment(wall, bare.flexural.moment_capacity, demand.axial_compression)?;
        bare.strengthened(demand, moment, self.shear(wall, bare.diagonal_shear_capacity)?, wall.height, self.norm)
    }

    /// What hangs over an opening, out of an earthquake: the greatest moment is away from the ends of the mesh.
    pub(crate) fn lintel(&self, wall: &BareWall) -> Vec<Result<AcrossRow, AnalysisError>> {
        if !self.spandrel || self.layers == 0 || is_seismic(self.limit_state) {
            return Vec::new();
        }
        self.hanging(wall).map_or_else(|error| vec![Err(error)], |rows| rows.map(Ok).into())
    }

    fn hanging(&self, wall: &BareWall) -> Result<[AcrossRow; 2], AnalysisError> {
        let WallHanging { moment, pull } = self.data.hanging;
        if moment <= 0.0 {
            return Err(missing(self.member, "momento di progetto della muratura sospesa sull'architrave"));
        }
        if pull <= 0.0 {
            return Err(missing(self.member, "trazione di progetto dei carichi sopra l'architrave"));
        }
        let strain = self.strain_at(wall.height / 2.0)?.ok_or_else(|| missing(self.member, "ancoraggio della rete alle estremità dell'architrave"))?;
        let tie = self.fibres(wall) * self.system.elastic_modulus * strain;
        Ok(hanging_rows([moment, pull], [self.bent(wall, strain, 0.0)?.moment, tie]))
    }

    /// εfd along the mesh, away from its ends, and at one of them; the fabric does not break before.
    fn strains(&self) -> Result<[f64; 2], AnalysisError> {
        let along = frcm_debonding_strain(&self.system, self.amplification, self.norm)?;
        let fabric = frcm_fabric_strain(&self.system, self.norm)?;
        Ok([along.min(fabric), frcm_debonding_strain(&self.system, 1.0, self.norm)?.min(fabric)])
    }

    /// Of a section with this length of mesh past it; none that nothing holds.
    fn strain_at(&self, to_end: f64) -> Result<Option<f64>, AnalysisError> {
        let anchorage = crate::frcm::wall_rules(self.norm)?.anchorage;
        let [along, end] = self.strains()?;
        Ok(if to_end > anchorage * (1.0 + 1.0e-9) {
            Some(along)
        } else if self.anchored || to_end >= anchorage * (1.0 - 1.0e-9) {
            Some(end)
        } else {
            None
        })
    }

    /// Thickness of the fibres on one face.
    fn one_face(&self) -> Result<f64, AnalysisError> {
        if self.one_face || !self.layers.is_multiple_of(2) {
            return Err(missing(self.member, "rinforzo uguale sulle due facce"));
        }
        Ok(f64::from(self.layers / 2) * self.system.thickness)
    }

    pub(crate) fn across(
        &self,
        wall: &BareWall,
        section: &AcrossSection,
        compressed: &dyn Fn(f64, f64) -> Result<f64, AnalysisError>,
    ) -> Vec<Result<AcrossRow, AnalysisError>> {
        if self.spandrel || !is_seismic(self.limit_state) {
            return Vec::new();
        }
        let across = AcrossWall { member: self.member, data: &self.data.across, sheets: self, norm: self.norm };
        if self.data.edge_beam.layers > 0 && !self.data.across.held_at_top {
            return self.under_edge_beam(&across, wall, section);
        }
        across.answers(wall, section, compressed)
    }
}

impl Sheets for FrcmWall<'_> {
    fn kind(&self) -> CompositeKind {
        CompositeKind::Mortar
    }

    fn block(&self) -> Result<[f64; 2], AnalysisError> {
        let rules = crate::frcm::wall_rules(self.norm)?;
        Ok([rules.masonry_strain, rules.block_share])
    }

    fn along_joints(&self, wall: &BareWall) -> Result<f64, AnalysisError> {
        let given = self.data.compression_along_joints;
        if given > 0.0 { Ok(given / wall.safety_factor) } else { Err(missing(self.member, "resistenza a compressione della muratura lungo i giunti")) }
    }

    fn has_upright(&self) -> bool {
        self.layers > 0
    }

    fn has_level(&self) -> bool {
        self.layers > 0
    }

    fn anchorage(&self) -> Result<Option<f64>, AnalysisError> {
        Ok(if self.anchored { None } else { Some(crate::frcm::wall_rules(self.norm)?.anchorage) })
    }

    fn upright(&self, wall: &BareWall, to_end: f64) -> Result<Option<Tie>, AnalysisError> {
        let area = self.one_face()? * wall.length;
        Ok(self.strain_at(to_end)?.map(|strain| Tie { modulus: self.system.elastic_modulus, area, strain, spread: false }))
    }

    /// A strip of a metre, whose mesh goes on to the walls across.
    fn level(&self, _: &BareWall, to_end: f64) -> Result<(Tie, f64), AnalysisError> {
        let strain = self.strain_at(to_end)?.unwrap_or(0.0);
        Ok((Tie { modulus: self.system.elastic_modulus, area: self.one_face()?, strain, spread: false }, 1.0))
    }

    fn band(&self) -> Result<Tie, AnalysisError> {
        let band = &self.data.across.band;
        if band.width <= 0.0 {
            return Err(missing(self.member, "larghezza della fascia in sommità"));
        }
        Ok(Tie {
            modulus: self.system.elastic_modulus,
            area: f64::from(band.layers) * self.system.thickness * band.width,
            strain: self.strains()?[0],
            spread: false,
        })
    }

    fn band_end(&self, beyond: f64) -> Result<f64, AnalysisError> {
        let end = Tie { strain: self.strains()?[1], ..self.band()? };
        let held = if beyond >= crate::frcm::wall_rules(self.norm)?.anchorage { end.force() } else { 0.0 };
        Ok(held.max(self.data.across.band.end_force))
    }

    fn resistance(&self, bare: &dyn Fn() -> Result<f64, AnalysisError>, strengthened: f64) -> Result<f64, AnalysisError> {
        let bare = bare()?;
        crate::frcm_out_of_plane_moment(bare, strengthened.max(bare), self.norm)
    }
}
