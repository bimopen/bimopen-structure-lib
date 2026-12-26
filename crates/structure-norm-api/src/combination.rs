// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The combinations that several codes write with the same words.

use crate::{ActionKind, CombinationAction, CombinationRule};

/// The factor of an action where one variable load leads and the others go with it: NTC 2018 [2.5.1]-[2.5.6], and EN 1990 with
/// expression 6.10 and the quasi-permanent value of the leading load beside an accidental action.
pub fn leading_action_factor(action: &CombinationAction, rule: CombinationRule, leading: bool) -> f64 {
    let gamma = if action.favourable { action.gamma_favourable } else { action.gamma_unfavourable };
    let present = |own| if rule == own { 1.0 } else { 0.0 };
    match action.kind {
        ActionKind::PermanentStructural | ActionKind::PermanentNonStructural | ActionKind::Prestress if rule == CombinationRule::Fundamental => gamma,
        ActionKind::PermanentStructural | ActionKind::PermanentNonStructural | ActionKind::Prestress => 1.0,
        ActionKind::Variable => match rule {
            CombinationRule::Fundamental => gamma * if leading { 1.0 } else { action.psi.psi0 },
            CombinationRule::Characteristic if leading => 1.0,
            CombinationRule::Characteristic => action.psi.psi0,
            CombinationRule::Frequent if leading => action.psi.psi1,
            CombinationRule::Frequent | CombinationRule::QuasiPermanent | CombinationRule::Seismic | CombinationRule::Accidental => action.psi.psi2,
        },
        ActionKind::Seismic => present(CombinationRule::Seismic),
        ActionKind::Accidental => present(CombinationRule::Accidental),
    }
}
