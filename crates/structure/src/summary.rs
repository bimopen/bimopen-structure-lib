// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a run leaves behind: the summary kept in the project and the results cache.
//!
//! The project keeps, for every element that was checked, its governing check and
//! utilisation, with a fingerprint of the model they were computed on: enough to colour the
//! elements and to tell whether the run is still current, without the engine's results. The
//! full results and check reports are not part of the project; [`ResultsCache`] turns them
//! into bytes for a file next to it and refuses them when the model has changed.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::project_store::{StoreError, opened};
use crate::{AnalysisModel, Results, VerificationKind, VerificationLimitState, VerificationReport};

/// The extension namespace of the summary.
pub const NAMESPACE: &str = "bimopen.structure.summary";
/// The only format that is written and read.
pub const FORMAT: u32 = 1;

/// The governing check of a project element, over all the members derived from it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ElementSummary {
    pub element: u64,
    pub utilization: f64,
    pub satisfied: bool,
    pub kind: VerificationKind,
    pub limit_state: VerificationLimitState,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectSummary {
    /// The fingerprint of the model the checks ran on.
    pub fingerprint: u64,
    pub elements: Vec<ElementSummary>,
}

impl ProjectSummary {
    pub fn new(model: &AnalysisModel, report: &VerificationReport) -> Self {
        Self { fingerprint: fingerprint(model), elements: summarize(model, report) }
    }

    /// The run is still the model's: nothing the analysis reads has changed since.
    pub fn is_current(&self, model: &AnalysisModel) -> bool {
        self.fingerprint == fingerprint(model)
    }

    pub fn element(&self, element: u64) -> Option<&ElementSummary> {
        self.elements.iter().find(|summary| summary.element == element)
    }
}

/// A number that changes when anything the analysis reads changes (FNV-1a of the model's
/// serialised form). It is stable for one version of the engine, which is what a cache needs.
pub fn fingerprint(model: &AnalysisModel) -> u64 {
    let bytes = serde_json::to_vec(model).unwrap_or_default();
    bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3))
}

/// The governing check of every project element with checked members, by element. An element with a check
/// that was due and could not be run is not satisfied.
pub fn summarize(model: &AnalysisModel, report: &VerificationReport) -> Vec<ElementSummary> {
    let mut governing: BTreeMap<u64, ElementSummary> = BTreeMap::new();
    let checked = report.entries.iter().map(|entry| (entry.member, entry.utilization, entry.satisfied, entry.kind, entry.limit_state));
    let unverified = report.not_verified.iter().filter_map(|check| Some((check.member?, 0.0, false, check.kind, check.limit_state)));
    for (member, utilization, satisfied, kind, limit_state) in checked.chain(unverified) {
        let Some(element) = model.members.get(member).and_then(|member| member.source_element) else { continue };
        let candidate = ElementSummary { element, utilization, satisfied, kind, limit_state };
        governing
            .entry(element)
            .and_modify(|current| {
                let satisfied = current.satisfied && candidate.satisfied;
                if candidate.utilization > current.utilization {
                    *current = candidate;
                }
                current.satisfied = satisfied;
            })
            .or_insert(candidate);
    }
    governing.into_values().collect()
}

#[derive(Serialize, Deserialize)]
struct Envelope<T> {
    format: u32,
    data: T,
}

fn encode<T: Serialize>(data: &T) -> Result<Vec<u8>, StoreError> {
    serde_json::to_vec(&Envelope { format: FORMAT, data }).map_err(|error| StoreError::Encode { detail: error.to_string() })
}

fn decode<T: for<'a> Deserialize<'a>>(bytes: &[u8]) -> Result<T, StoreError> {
    Ok(opened::<Envelope<T>>(bytes, FORMAT)?.data)
}

impl ProjectSummary {
    pub fn to_bytes(&self) -> Result<Vec<u8>, StoreError> {
        encode(self)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, StoreError> {
        decode(bytes)
    }
}

/// The results of a run, to keep in a file next to the project.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResultsCache {
    pub fingerprint: u64,
    /// One per solved load case.
    pub results: Vec<Results>,
    /// One per verified case or combination.
    pub reports: Vec<VerificationReport>,
}

impl ResultsCache {
    pub fn new(model: &AnalysisModel, results: Vec<Results>, reports: Vec<VerificationReport>) -> Self {
        Self { fingerprint: fingerprint(model), results, reports }
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, StoreError> {
        encode(self)
    }

    /// Reads a cache; `None` when it was computed on a model that has since changed.
    pub fn from_bytes(bytes: &[u8], model: &AnalysisModel) -> Result<Option<Self>, StoreError> {
        let cache: Self = decode(bytes)?;
        Ok((cache.fingerprint == fingerprint(model)).then_some(cache))
    }
}

/// The results kept from an earlier run, as found when they are opened.
#[derive(Clone, Debug)]
pub enum StoredResults {
    /// The run was made on this very model: its results stand.
    Current(Box<ResultsCache>),
    /// The model changed since the run: the results are not up to date.
    Stale,
    /// The results cannot be read: damaged, or written by a newer version.
    Unreadable(StoreError),
}

/// Reads the results kept for `model`, the model the analysis solves.
pub fn read_results(bytes: &[u8], model: &AnalysisModel) -> StoredResults {
    match ResultsCache::from_bytes(bytes, model) {
        Ok(Some(cache)) => StoredResults::Current(Box::new(cache)),
        Ok(None) => StoredResults::Stale,
        Err(error) => StoredResults::Unreadable(error),
    }
}
