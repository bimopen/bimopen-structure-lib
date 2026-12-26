// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The masonry with a composite over an opening.

use crate::i18n::tr;
use crate::verification::value;
use crate::wall_across::AcrossRow;

/// The moment and the pull of what hangs, on the resistances of the same composite.
pub(crate) fn hanging_rows([moment, pull]: [f64; 2], [resistance, tie]: [f64; 2]) -> [AcrossRow; 2] {
    let bending = moment / resistance;
    [
        AcrossRow {
            ratio: bending,
            formula: tr("Architrave rinforzato: momento della muratura sospesa/capacità"),
            values: vec![value("Momento [N·m]", moment), value("M capacità [N·m]", resistance)],
        },
        // One sheet for both.
        AcrossRow {
            ratio: bending + pull / tie,
            formula: tr("Architrave rinforzato: trazione dei carichi sovrastanti con il momento/capacità"),
            values: vec![value("Trazione [N]", pull), value("Trazione resistente [N]", tie), value("Quota del momento [-]", bending)],
        },
    ]
}
