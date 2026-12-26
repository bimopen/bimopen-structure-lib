// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The masonry with polymer sheets over an opening.

use super::PolymerWall;
use crate::AnalysisError;
use crate::frcm_wall::BareWall;
use crate::verification::missing;
use crate::wall_across::AcrossRow;
use crate::wall_lintel::hanging_rows;
use crate::wrapping::is_seismic;
use bimopen_structure_norm_api::{ActionKind, PsiFactors};

impl PolymerWall<'_> {
    /// The moment of the masonry that hangs, and with it the pull of the load above, on the strips along the spandrel; `weight` for each square metre.
    pub(crate) fn lintel(&self, wall: &BareWall, weight: f64) -> Vec<Result<AcrossRow, AnalysisError>> {
        if !self.spandrel || is_seismic(self.limit_state) {
            return Vec::new();
        }
        self.hanging(wall, weight).map_or_else(|error| vec![Err(error)], |rows| rows.into_iter().map(Ok).collect())
    }

    fn hanging(&self, wall: &BareWall, weight: f64) -> Result<[AcrossRow; 2], AnalysisError> {
        let (data, strips, span) = (&self.data.lintel, &self.data.upright, wall.height);
        if strips.layers == 0 {
            return Err(missing(self.member, "strisce lungo l'asse dell'architrave"));
        }
        if data.load <= 0.0 {
            return Err(missing(self.member, "carico di progetto sull'architrave"));
        }
        if !(data.arm > 0.0 && data.arm <= span.min(wall.length)) {
            return Err(missing(self.member, "braccio interno dell'architrave, entro la luce e l'altezza della fascia"));
        }
        let permanent = self.norm.combination_action(0, ActionKind::PermanentStructural, PsiFactors::default())?;
        let [moment, pull] = self.norm.polymer_lintel(permanent.gamma_unfavourable * weight, data.load, span, data.arm)?;
        let glued = self.glued(strips, strips.spacing)?;
        let strain = self.strain(strips, &glued, span / 2.0 + strips.beyond)?;
        let resistance = self.bent(wall, &glued.0, strain, 0.0)?.moment / self.rules.model_factor;
        let tie = self.centres(wall.length)?.len() as f64 * 2.0 * glued.0.area() * glued.0.elastic_modulus * strain;
        Ok(hanging_rows([moment, pull], [resistance, tie]))
    }
}
