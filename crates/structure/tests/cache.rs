// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use bimopen_structure::{
    AnalysisModel, VerificationCase, VerificationEntry, VerificationKind, VerificationLimitState, VerificationReport, analysis_cache, analysis_cache_from_json,
    analysis_cache_to_json, model_fingerprint, solve, verification_summaries,
};

fn entry(utilization: f64, satisfied: bool, kind: VerificationKind) -> VerificationEntry {
    VerificationEntry {
        member: 0,
        node: None,
        shell: None,
        case: VerificationCase::LoadCase(0),
        limit_state: VerificationLimitState::Ultimate,
        station: 0.0,
        kind,
        utilization,
        satisfied,
        formula: "test".into(),
        values: Vec::new(),
    }
}

#[test]
fn fingerprint_is_deterministic_and_sensitive_to_model_changes() {
    let model = AnalysisModel::demo();
    let first = model_fingerprint(&model).expect("fingerprint");
    assert_eq!(model_fingerprint(&model.clone()).expect("clone fingerprint"), first);
    let mut metadata = model.clone();
    metadata.project.verification_fingerprint = Some(first.clone());
    metadata.project.verification_summaries = verification_summaries(&metadata, &VerificationReport::default());
    assert_eq!(model_fingerprint(&metadata).expect("metadata fingerprint"), first);
    let mut changed = model;
    changed.nodes[0].position.x += 0.01;
    assert_ne!(model_fingerprint(&changed).expect("changed fingerprint"), first);
    assert!(first.starts_with("fnv1a64-"));
}

#[test]
fn cache_roundtrip_preserves_results_report_and_governing_summary() {
    let model = AnalysisModel::demo();
    let report =
        VerificationReport { entries: vec![entry(0.2, true, VerificationKind::RcFlexure), entry(0.8, false, VerificationKind::RcShear)], ..Default::default() };
    let summaries = verification_summaries(&model, &report);
    assert_eq!(summaries.len(), model.members.len());
    assert_eq!(summaries[0].utilization, Some(0.8));
    assert_eq!(summaries[0].satisfied, Some(false));
    assert_eq!(summaries[0].governing.as_deref(), Some(VerificationKind::RcShear.label()));
    assert_eq!(summaries[1].utilization, None);
    assert_eq!(summaries[1].satisfied, None);
    let results = solve(&model, &Default::default()).expect("results");
    let cache = analysis_cache(&model, vec![results], Vec::new(), &report).expect("cache");
    let json = analysis_cache_to_json(&cache).expect("cache JSON");
    let restored = analysis_cache_from_json(&json).expect("reopened cache");
    assert_eq!(restored, cache);
    let unsupported = json.replace("\"schema_version\":1", "\"schema_version\":2");
    assert!(analysis_cache_from_json(&unsupported).is_err());
}

#[test]
fn cache_json_preserves_nonfinite_verification_values() {
    let model = AnalysisModel::demo();
    let mut extreme = entry(f64::INFINITY, false, VerificationKind::RcFlexure);
    extreme.values.push(bimopen_structure::VerificationValue { label: "test".into(), value: f64::NEG_INFINITY });
    let report = VerificationReport { entries: vec![extreme], ..Default::default() };
    let cache = analysis_cache(&model, Vec::new(), Vec::new(), &report).expect("nonfinite cache");
    let json = analysis_cache_to_json(&cache).expect("nonfinite JSON");
    assert!(json.contains("\"inf\""));
    assert!(json.contains("\"-inf\""));
    let restored = analysis_cache_from_json(&json).expect("reopened nonfinite cache");
    assert_eq!(restored.verification.entries[0].utilization, f64::INFINITY);
    assert_eq!(restored.verification.entries[0].values[0].value, f64::NEG_INFINITY);
    assert_eq!(restored.summaries[0].utilization, Some(f64::INFINITY));
}
