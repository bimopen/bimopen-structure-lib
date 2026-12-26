// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::i18n::tr;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkElementKind {
    #[default]
    Generic,
    Rigid,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkElement {
    pub name: String,
    pub kind: LinkElementKind,
    pub start: usize,
    pub end: usize,
    pub materials: [Option<usize>; 6],
    /// It carries an isolated structure: its laws stay in `materials`.
    pub isolator: bool,
}

impl Default for LinkElement {
    fn default() -> Self {
        Self { name: tr("Link 1").into(), kind: LinkElementKind::Generic, start: 0, end: 1, materials: [Some(0); 6], isolator: false }
    }
}
