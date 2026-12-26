// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A part of an arch or of a barrel vault with a mesh along its curve.

use super::{BareWall, FrcmWall};
use crate::i18n::tr;
use crate::verification::missing;
use crate::wall_across::{AcrossRow, AcrossWall, MOMENTS, SHEARS, Sheets, Tie, row, strained_state};
use crate::{AnalysisError, VaultFace, WallVault};

/// The forces of a section across the thickness; a positive moment pulls the face on the negative side of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct VaultSection {
    pub station: f64,
    pub axial_compression: f64,
    pub moment: f64,
    pub shear: f64,
}

/// The mesh on the face that a section pulls.
struct Pulled {
    face: VaultFace,
    tie: Tie,
    radius: f64,
}

const STRESSES: [&str; 2] = ["Tensione di distacco [Pa]", "Tensione resistente al distacco [Pa]"];

impl FrcmWall<'_> {
    pub(crate) fn is_vault(&self) -> bool {
        self.data.vault.is_some()
    }

    /// `towards_centre` is the distance of the centre of the curve from the axis of the member, along the side of the thickness, and `beside` are the
    /// sections just before and after this one.
    pub(crate) fn vault(
        &self,
        wall: &BareWall,
        section: &VaultSection,
        beside: &[VaultSection; 2],
        towards_centre: &dyn Fn(crate::V3) -> f64,
        compressed: &dyn Fn(f64, f64) -> Result<f64, AnalysisError>,
    ) -> Vec<Result<AcrossRow, AnalysisError>> {
        let Some(vault) = &self.data.vault else { return Vec::new() };
        let Some(centre) = vault.centre.map(towards_centre).filter(|centre| centre.abs() > wall.thickness / 2.0) else {
            return vec![Err(missing(self.member, "centro di curvatura della volta, fuori dal suo spessore"))];
        };
        let bent = self.bent_vault(wall, vault, centre, section, compressed).map_or_else(|error| vec![Err(error)], |rows| rows.map(Ok).into());
        let bonded = self.bonded(wall, vault, centre, section, beside).map_or_else(|error| vec![Err(error)], |rows| rows.into_iter().map(Ok).collect());
        bent.into_iter().chain(bonded).collect()
    }

    /// The mesh on a face, with the strain of its end, that a vault may have anywhere.
    fn on_face(&self, wall: &BareWall, vault: &WallVault, face: VaultFace) -> Result<Option<Tie>, AnalysisError> {
        let layers = if self.one_face {
            let strengthened = vault.face.ok_or_else(|| missing(self.member, "faccia della volta con la rete"))?;
            if strengthened == face { f64::from(self.layers) * self.system.thickness } else { 0.0 }
        } else {
            self.one_face()?
        };
        if layers == 0.0 {
            return Ok(None);
        }
        if !self.anchored {
            return Err(missing(self.member, "ancoraggio della rete oltre gli estremi del tratto di volta"));
        }
        let area = layers * self.covered(wall, vault)? * wall.length;
        Ok(Some(Tie { modulus: self.system.elastic_modulus, area, strain: self.strains()?[1], spread: false }))
    }

    /// Share of the face under the mesh.
    fn covered(&self, wall: &BareWall, vault: &WallVault) -> Result<f64, AnalysisError> {
        let (width, spacing) = (vault.strip_width, vault.strip_spacing);
        if width == 0.0 && spacing == 0.0 {
            return Ok(1.0);
        }
        if !(width > 0.0 && spacing >= width) {
            return Err(missing(self.member, "larghezza e passo delle strisce"));
        }
        Ok(width / self.norm.mortar_vault_spacing(wall.thickness, width, spacing)?)
    }

    fn pulled_face(&self, wall: &BareWall, vault: &WallVault, centre: f64, moment: f64) -> Result<Option<Pulled>, AnalysisError> {
        let face = if moment * centre < 0.0 { VaultFace::Intrados } else { VaultFace::Extrados };
        let half = if face == VaultFace::Intrados { -wall.thickness / 2.0 } else { wall.thickness / 2.0 };
        Ok(self.on_face(wall, vault, face)?.map(|tie| Pulled { face, tie, radius: centre.abs() + half }))
    }

    fn bent_vault(
        &self,
        wall: &BareWall,
        vault: &WallVault,
        centre: f64,
        section: &VaultSection,
        compressed: &dyn Fn(f64, f64) -> Result<f64, AnalysisError>,
    ) -> Result<[AcrossRow; 2], AnalysisError> {
        let axial = section.axial_compression;
        if axial < 0.0 {
            return Err(missing(self.member, "compressione nel tratto di volta"));
        }
        let mesh = self.pulled_face(wall, vault, centre, section.moment)?.map(|pulled| pulled.tie);
        let state = self.vault_slice(wall, mesh, axial)?;
        let bare = if axial > 0.0 { self.vault_slice(wall, None, axial)?.moment } else { 0.0 };
        let resistance = self.limited(bare, self.resistance(&|| Ok(bare), state.moment)?)?;
        let shear = compressed(state.neutral_axis.min(wall.thickness), state.compression)?;
        Ok([
            row(tr("Volta rinforzata: flessione con sforzo normale"), section.moment.abs(), resistance, MOMENTS),
            row(tr("Volta rinforzata: taglio sulla parte compressa"), section.shear.abs(), shear, SHEARS),
        ])
    }

    fn vault_slice(&self, wall: &BareWall, mesh: Option<Tie>, axial: f64) -> Result<crate::StrengthenedWallCheck, AnalysisError> {
        let across = AcrossWall { member: self.member, data: &self.data.across, sheets: self, norm: self.norm };
        across.slice(wall, [wall.length, wall.design_strength], mesh, axial)
    }

    /// What the mesh pulls to balance the moment of a section, on this face.
    fn pull_on(&self, wall: &BareWall, section: &VaultSection, centre: f64, pulled: &Pulled) -> Result<f64, AnalysisError> {
        let on_intrados = section.moment * centre < 0.0;
        let axial = section.axial_compression.max(0.0);
        if on_intrados != (pulled.face == VaultFace::Intrados) || section.moment == 0.0 {
            return Ok(0.0);
        }
        let at = |strain| self.vault_slice(wall, Some(Tie { strain, ..pulled.tie }), axial);
        Ok(strained_state(section.moment.abs(), pulled.tie.strain, &at)?.map_or(0.0, |state| state.compression - axial))
    }

    /// The bond of the mesh: at the intrados as the mortar cracks, for the curve alone, and under the loads for the curve and the change of the pull.
    fn bonded(
        &self,
        wall: &BareWall,
        vault: &WallVault,
        centre: f64,
        section: &VaultSection,
        beside: &[VaultSection; 2],
    ) -> Result<Vec<AcrossRow>, AnalysisError> {
        if vault.support_tension <= 0.0 {
            return Err(missing(self.member, "resistenza a trazione minima tra la matrice e il supporto della volta"));
        }
        let rules = self.norm.mortar_vault()?;
        let bond = vault.support_tension / rules.support_factor;
        let mut rows = Vec::new();
        if let Some(tie) = self.on_face(wall, vault, VaultFace::Intrados)?.filter(|_| section.station == 0.0) {
            let cracked = if vault.transition_stress > 0.0 { vault.transition_stress } else { self.system.ultimate_stress / rules.transition_divisor };
            let glued = self.covered(wall, vault)? * wall.length;
            let radial = cracked * tie.area / ((centre.abs() - wall.thickness / 2.0) * glued);
            rows.push(row(tr("Volta rinforzata: distacco per curvatura alla fessurazione della matrice"), radial, bond, STRESSES));
        }
        if let Some(pulled) = self.pulled_face(wall, vault, centre, section.moment)? {
            let glued = self.covered(wall, vault)? * wall.length;
            let [before, after] = [self.pull_on(wall, &beside[0], centre, &pulled)?, self.pull_on(wall, &beside[1], centre, &pulled)?];
            let along = (after - before) / (beside[1].station - beside[0].station) / glued;
            // At the extrados the curve presses the mesh on the masonry.
            let radial = match pulled.face {
                VaultFace::Intrados => self.pull_on(wall, section, centre, &pulled)? / (pulled.radius * glued),
                VaultFace::Extrados => 0.0,
            };
            rows.push(row(tr("Volta rinforzata: distacco sotto i carichi"), radial / 2.0 + (radial / 2.0).hypot(along), bond, STRESSES));
        }
        Ok(rows)
    }
}
