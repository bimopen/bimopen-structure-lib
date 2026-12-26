// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Versioned, deterministic analysis cache and per-element verification summaries.

use crate::{AnalysisError, AnalysisModel, CombinedResults, EntityKind, Results, VerificationReport};
use serde::{Deserialize, Serialize};

pub const ANALYSIS_CACHE_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VerificationElementSummary {
    pub member: usize,
    pub name: String,
    #[serde(with = "option_nonfinite_f64")]
    pub utilization: Option<f64>,
    pub satisfied: Option<bool>,
    pub governing: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnalysisCacheData {
    pub schema_version: u32,
    pub fingerprint: String,
    pub results: Vec<Results>,
    pub combinations: Vec<CombinedResults>,
    pub verification: VerificationReport,
    pub summaries: Vec<VerificationElementSummary>,
}

pub fn model_fingerprint(model: &AnalysisModel) -> Result<String, AnalysisError> {
    let mut canonical = model.clone();
    canonical.project.verification_fingerprint = None;
    canonical.project.verification_summaries.clear();
    let encoded = serde_json::to_vec(&canonical).map_err(|_| AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 })?;
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in encoded {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    Ok(format!("fnv1a64-{hash:016x}"))
}

pub fn verification_summaries(model: &AnalysisModel, report: &VerificationReport) -> Vec<VerificationElementSummary> {
    model
        .members
        .iter()
        .enumerate()
        .map(|(member, data)| {
            let entries = report.entries.iter().filter(|entry| entry.member == member).collect::<Vec<_>>();
            let governing = report.governing(member);
            let complete = report.not_verified.iter().all(|check| check.member != Some(member));
            VerificationElementSummary {
                member,
                name: data.name.clone(),
                utilization: governing.map(|entry| entry.utilization),
                satisfied: (!entries.is_empty() || !complete).then(|| complete && entries.iter().all(|entry| entry.satisfied)),
                governing: governing.map(|entry| entry.kind.label().into()),
            }
        })
        .collect()
}

pub fn analysis_cache(
    model: &AnalysisModel,
    results: Vec<Results>,
    combinations: Vec<CombinedResults>,
    verification: &VerificationReport,
) -> Result<AnalysisCacheData, AnalysisError> {
    Ok(AnalysisCacheData {
        schema_version: ANALYSIS_CACHE_VERSION,
        fingerprint: model_fingerprint(model)?,
        results,
        combinations,
        verification: verification.clone(),
        summaries: verification_summaries(model, verification),
    })
}

pub fn analysis_cache_to_json(cache: &AnalysisCacheData) -> Result<String, AnalysisError> {
    serde_json::to_string(cache).map_err(|_| AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 })
}

pub fn analysis_cache_from_json(json: &str) -> Result<AnalysisCacheData, AnalysisError> {
    let cache: AnalysisCacheData = serde_json::from_str(json).map_err(|_| AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 })?;
    if cache.schema_version != ANALYSIS_CACHE_VERSION {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    Ok(cache)
}

pub(crate) mod nonfinite_f64 {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
        if value.is_nan() {
            serializer.serialize_str("NaN")
        } else if *value == f64::INFINITY {
            serializer.serialize_str("inf")
        } else if *value == f64::NEG_INFINITY {
            serializer.serialize_str("-inf")
        } else {
            serializer.serialize_f64(*value)
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
        use serde::de::Error;
        value_from_json(serde_json::Value::deserialize(deserializer)?).map_err(D::Error::custom)
    }

    pub(crate) fn value_from_json(value: serde_json::Value) -> Result<f64, String> {
        match value {
            serde_json::Value::Number(number) => number.as_f64().ok_or_else(|| "invalid number".into()),
            serde_json::Value::String(text) => match text.as_str() {
                "NaN" => Ok(f64::NAN),
                "inf" => Ok(f64::INFINITY),
                "-inf" => Ok(f64::NEG_INFINITY),
                _ => text.parse::<f64>().map_err(|error| error.to_string()),
            },
            serde_json::Value::Null => Ok(f64::NAN),
            _ => Err("expected a number or a non-finite marker".into()),
        }
    }
}

pub(crate) mod option_nonfinite_f64 {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(value: &Option<f64>, serializer: S) -> Result<S::Ok, S::Error> {
        match value {
            Some(value) => super::nonfinite_f64::serialize(value, serializer),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<f64>, D::Error> {
        use serde::de::Error;
        let value = Option::<serde_json::Value>::deserialize(deserializer)?;
        match value {
            Some(value) => super::nonfinite_f64::value_from_json(value).map(Some).map_err(D::Error::custom),
            None => Ok(None),
        }
    }
}
