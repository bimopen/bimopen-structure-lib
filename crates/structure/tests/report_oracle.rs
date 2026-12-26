// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The reports and the designs of whole buildings, to the last bit: moving a rule elsewhere must leave them as they are.
#[path = "common/braced.rs"]
mod braced;
#[path = "common/buildings.rs"]
mod buildings;
#[path = "common/oracle.rs"]
mod oracle;

#[test]
fn the_reports_are_the_same_to_the_last_bit() {
    oracle::compare(&bimopen_structure_norm_ntc2018::Ntc2018);
}
