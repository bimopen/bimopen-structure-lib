// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What polymer sheets bring to a wall bent across its thickness.

use super::PolymerWall;
use crate::AnalysisError;
use crate::frcm_wall::BareWall;
use crate::wall_across::{AcrossRow, AcrossSection, AcrossWall, Sheets, Tie};
use crate::wrapping::is_seismic;
use bimopen_structure_norm_api::CompositeKind;

impl PolymerWall<'_> {
    pub(crate) fn across(
        &self,
        wall: &BareWall,
        section: &AcrossSection,
        compressed: &dyn Fn(f64, f64) -> Result<f64, AnalysisError>,
    ) -> Vec<Result<AcrossRow, AnalysisError>> {
        if self.spandrel || !is_seismic(self.limit_state) {
            return Vec::new();
        }
        AcrossWall { member: self.member, data: &self.data.across, sheets: self, norm: self.norm }.answers(wall, section, compressed)
    }
}

impl Sheets for PolymerWall<'_> {
    fn kind(&self) -> CompositeKind {
        CompositeKind::Polymer
    }

    fn block(&self) -> Result<[f64; 2], AnalysisError> {
        Ok([self.rules.masonry_strain, self.rules.block_share])
    }

    fn along_joints(&self, wall: &BareWall) -> Result<f64, AnalysisError> {
        Ok(self.strength_along_joints(wall))
    }

    fn has_upright(&self) -> bool {
        self.data.upright.layers > 0
    }

    fn has_level(&self) -> bool {
        self.data.level.layers > 0
    }

    fn anchorage(&self) -> Result<Option<f64>, AnalysisError> {
        Ok(None)
    }

    fn upright(&self, wall: &BareWall, to_end: f64) -> Result<Option<Tie>, AnalysisError> {
        let strips = self.centres(wall.length)?.len() as f64;
        let sheet = self.upright_at(wall, to_end)?;
        Ok(sheet.map(|(sheet, strain)| Tie { modulus: sheet.elastic_modulus, area: strips * sheet.area(), strain, spread: false }))
    }

    fn level(&self, wall: &BareWall, to_end: f64) -> Result<(Tie, f64), AnalysisError> {
        let strips = &self.data.level;
        let glued = self.glued(strips, strips.spacing)?;
        let height = self.rules.top_strip * wall.height;
        let area = glued.0.area() * height / strips.spacing;
        Ok((Tie { modulus: glued.0.elastic_modulus, area, strain: self.strain(strips, &glued, to_end)?, spread: false }, height))
    }

    fn band(&self) -> Result<Tie, AnalysisError> {
        let (sheet, bond) = self.glued_band()?;
        Ok(Tie { modulus: sheet.elastic_modulus, area: sheet.area(), strain: self.norm.polymer_design_strain(&sheet, &bond, 0.0, 0.0)?, spread: false })
    }

    fn band_end(&self, beyond: f64) -> Result<f64, AnalysisError> {
        let (sheet, bond) = self.glued_band()?;
        Ok((sheet.area() * self.norm.polymer_end_stress(&bond, beyond)?).max(self.data.across.band.end_force))
    }

    fn resistance(&self, _: &dyn Fn() -> Result<f64, AnalysisError>, strengthened: f64) -> Result<f64, AnalysisError> {
        Ok(strengthened / self.rules.model_factor)
    }
}
