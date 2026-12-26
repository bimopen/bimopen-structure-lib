// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Calculation data kept with a building project.
//!
//! The analytical model is derived from the project's elements; what the user adds for the
//! analysis (load cases, loads, combinations, code settings, overrides) is stored in the
//! project's extension slot under [`NAMESPACE`], as a versioned envelope. A program without
//! this crate keeps the bytes untouched. Units are SI, as everywhere in the engine.

use std::fmt::{Display, Formatter};

use crate::i18n::trf;
use serde::{Deserialize, Serialize};

use crate::AnalysisModel;
pub use crate::rebind::{Rebound, Unplaced, rebind};

/// The extension namespace of the calculation data.
pub const NAMESPACE: &str = "bimopen.structure";
/// The envelope's format: the only one that is read.
pub const FORMAT: u32 = 1;

#[derive(Serialize)]
struct EnvelopeRef<'a> {
    format: u32,
    model: &'a AnalysisModel,
}

#[derive(Deserialize)]
struct Head {
    format: u32,
}

#[derive(Deserialize)]
struct Envelope {
    model: AnalysisModel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreError {
    Encode { detail: String },
    Decode { detail: String },
    OtherFormat { found: u32, supported: u32 },
}

impl StoreError {
    pub fn message(&self) -> String {
        match self {
            Self::Encode { detail } => trf("Dati di calcolo non scrivibili nel progetto: {detail}", &[("detail", detail)]),
            Self::Decode { detail } => trf("Dati di calcolo del progetto non leggibili: {detail}", &[("detail", detail)]),
            Self::OtherFormat { found, supported } => {
                trf("Dati di calcolo in formato {found}: questa versione legge il formato {supported}", &[("found", found), ("supported", supported)])
            }
        }
    }
}

impl Display for StoreError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for StoreError {}

/// The calculation data as bytes, to keep where the program likes.
pub fn to_bytes(model: &AnalysisModel) -> Result<Vec<u8>, StoreError> {
    serde_json::to_vec(&EnvelopeRef { format: FORMAT, model }).map_err(|error| StoreError::Encode { detail: error.to_string() })
}

/// Reads the calculation data back.
pub fn from_bytes(bytes: &[u8]) -> Result<AnalysisModel, StoreError> {
    Ok(opened::<Envelope>(bytes, FORMAT)?.model)
}

/// An envelope of the only format that is read.
pub(crate) fn opened<T: for<'a> Deserialize<'a>>(bytes: &[u8], supported: u32) -> Result<T, StoreError> {
    let failed = |error: serde_json::Error| StoreError::Decode { detail: error.to_string() };
    let head: Head = serde_json::from_slice(bytes).map_err(failed)?;
    if head.format != supported {
        return Err(StoreError::OtherFormat { found: head.format, supported });
    }
    serde_json::from_slice(bytes).map_err(failed)
}
