// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::i18n::tr;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConnectionElement {
    pub name: String,
    pub connector: usize,
    pub start: usize,
    pub end: usize,
}

impl Default for ConnectionElement {
    fn default() -> Self {
        Self { name: tr("Unione 1").into(), connector: 0, start: 0, end: 1 }
    }
}
