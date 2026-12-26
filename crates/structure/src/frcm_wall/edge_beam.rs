// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The beam of masonry with a mesh in its joints at the top of a wall that no floor holds there.

use super::{BareWall, FrcmWall};
use crate::AnalysisError;
use crate::i18n::tr;
use crate::verification::missing;
use crate::wall_across::{AcrossRow, AcrossSection, AcrossWall, MOMENTS, SHEARS, Sheets, Tie, pull, row};

impl FrcmWall<'_> {
    /// The beam bends between the walls across, whose own beams, of the same mesh, tie its ends.
    pub(super) fn under_edge_beam(&self, across: &AcrossWall, wall: &BareWall, section: &AcrossSection) -> Vec<Result<AcrossRow, AnalysisError>> {
        if section.above < wall.height * (1.0 - 1.0e-9) {
            return Vec::new();
        }
        let tied = self.tied(across, wall, section).map_or_else(|error| vec![Err(error)], |rows| rows.map(Ok).into());
        let bent = self.bent_beam(across, wall, section).map_or_else(|error| vec![Err(error)], |rows| rows.map(Ok).into());
        tied.into_iter().chain(bent).collect()
    }

    fn tie(&self, wall: &BareWall) -> Result<Tie, AnalysisError> {
        let area = f64::from(self.data.edge_beam.layers) * self.system.thickness * wall.thickness;
        Ok(Tie { modulus: self.system.elastic_modulus, area, strain: self.strains()?[0], spread: true })
    }

    fn pulled(&self, across: &AcrossWall, wall: &BareWall, section: &AcrossSection) -> Result<f64, AnalysisError> {
        if across.data.ratio == 0.0 {
            return Err(missing(self.member, "rapporto tra carichi orizzontali e verticali"));
        }
        let height = self.data.edge_beam.height;
        if !(height > 0.0 && height < wall.height) {
            return Err(missing(self.member, "altezza del cordolo di sommità"));
        }
        let [turning, standing] = across.turned(wall, section);
        Ok(pull(turning - standing, wall.height - height / 2.0))
    }

    fn tied(&self, across: &AcrossWall, wall: &BareWall, section: &AcrossSection) -> Result<[AcrossRow; 2], AnalysisError> {
        let (beam, pull) = (&self.data.edge_beam, self.pulled(across, wall, section)?);
        if !beam.pinned {
            return Err(missing(self.member, "imperniature verticali del cordolo di sommità"));
        }
        if beam.overlap <= 0.0 {
            return Err(missing(self.member, "sovrapposizione del tessuto agli incroci del cordolo di sommità"));
        }
        let least = self.norm.mortar_beam_overlap(wall.thickness)?;
        Ok([
            row(tr("Cordolo di sommità con FRCM: trazione"), pull, self.tie(wall)?.force(), ["Trazione [N]", "Trazione resistente [N]"]),
            row(tr("Cordolo di sommità con FRCM: sovrapposizione agli incroci"), least, beam.overlap, ["Sovrapposizione minima [m]", "Sovrapposizione [m]"]),
        ])
    }

    /// Between the walls across, under what the wall pushes on it.
    fn bent_beam(&self, across: &AcrossWall, wall: &BareWall, section: &AcrossSection) -> Result<[AcrossRow; 2], AnalysisError> {
        let (pull, span) = (self.pulled(across, wall, section)?, across.data.between_walls);
        if span == 0.0 {
            return Err(missing(self.member, "distanza tra i muri ortogonali"));
        }
        let height = self.data.edge_beam.height;
        let state = across.slice(wall, [height, self.along_joints(wall)?], Some(self.tie(wall)?), 0.0)?;
        // Without compression the bare beam has no moment.
        let resistance = self.resistance(&|| Ok(0.0), state.moment)?;
        let shear = state.neutral_axis.min(wall.thickness) * height * section.cohesion;
        Ok([
            row(tr("Cordolo di sommità con FRCM: flessione fuori piano"), pull * span / 4.0, resistance, MOMENTS),
            row(tr("Cordolo di sommità con FRCM: taglio fuori piano"), pull, shear, SHEARS),
        ])
    }
}
