// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Seismic action amplification for reinforced-concrete diaphragms in SI units.

use crate::{AnalysisError, EntityKind};
use bimopen_structure_norm_api::NormPlugin;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RcDiaphragmAction {
    pub amplification: f64,
    pub signed_action: f64,
    pub action: f64,
}

pub fn rc_diaphragm_design_action(analysis_action: f64, norm: &dyn NormPlugin) -> Result<RcDiaphragmAction, AnalysisError> {
    if !analysis_action.is_finite() {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }

    let amplification = norm.diaphragm_amplification()?;
    let signed_action = amplification * analysis_action;
    Ok(RcDiaphragmAction { amplification, signed_action, action: signed_action.abs() })
}
