// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The summary of a run and the results cache.
use bimopen_structure::summary::summarize;
use bimopen_structure::{
    AnalysisModel, ProjectSummary, ResultsCache, Settings, VerificationCase, VerificationEntry, VerificationKind, VerificationLimitState, VerificationReport,
    fingerprint, solve,
};

fn entry(member: usize, kind: VerificationKind, utilization: f64) -> VerificationEntry {
    VerificationEntry {
        member,
        node: None,
        shell: None,
        case: VerificationCase::LoadCase(0),
        limit_state: VerificationLimitState::Ultimate,
        station: 0.0,
        kind,
        utilization,
        satisfied: utilization <= 1.0,
        formula: String::new(),
        values: Vec::new(),
    }
}

/// The demo model with its first two members as pieces of element 10 and the third as 11.
fn model() -> AnalysisModel {
    let mut model = AnalysisModel::demo();
    for (index, member) in model.members.iter_mut().enumerate() {
        member.source_element = match index {
            0 | 1 => Some(10),
            2 => Some(11),
            _ => None,
        };
    }
    model
}

#[test]
fn the_summary_takes_the_governing_check_over_the_pieces_of_an_element() {
    let report = VerificationReport {
        entries: vec![
            entry(0, VerificationKind::RcShear, 0.40),
            entry(1, VerificationKind::RcFlexure, 1.07),
            entry(0, VerificationKind::RcTorsion, 0.90),
            entry(2, VerificationKind::RcShear, 0.55),
            entry(3, VerificationKind::RcShear, 2.00),
        ],
        ..Default::default()
    };
    let summary = summarize(&model(), &report);
    assert_eq!(summary.len(), 2, "members without a project element are left out");
    assert_eq!((summary[0].element, summary[0].kind, summary[0].utilization, summary[0].satisfied), (10, VerificationKind::RcFlexure, 1.07, false));
    assert_eq!((summary[1].element, summary[1].kind, summary[1].satisfied), (11, VerificationKind::RcShear, true));
}

#[test]
fn an_element_fails_when_any_of_its_checks_fails_even_if_another_governs() {
    let mut failed = entry(0, VerificationKind::RcShear, 0.30);
    failed.satisfied = false;
    let report = VerificationReport { entries: vec![failed, entry(1, VerificationKind::RcFlexure, 0.80)], ..Default::default() };
    let summary = summarize(&model(), &report);
    assert_eq!((summary[0].kind, summary[0].utilization, summary[0].satisfied), (VerificationKind::RcFlexure, 0.80, false));
}

#[test]
fn the_summary_round_trips_and_knows_when_it_is_stale() {
    let mut model = model();
    let report = VerificationReport { entries: vec![entry(0, VerificationKind::RcShear, 0.40)], ..Default::default() };
    let summary = ProjectSummary::new(&model, &report);
    let read = ProjectSummary::from_bytes(&summary.to_bytes().expect("encoded")).expect("readable");
    assert_eq!(read, summary);
    assert_eq!(read.element(10).map(|element| element.utilization), Some(0.40));
    assert!(read.is_current(&model));
    model.nodes[0].position.z += 0.01;
    assert!(!read.is_current(&model));
}

#[test]
fn the_fingerprint_is_stable_and_follows_every_input() {
    let model = model();
    assert_eq!(fingerprint(&model), fingerprint(&model.clone()));
    let mut heavier = model.clone();
    heavier.load_cases[0].self_weight_factor += 0.1;
    assert_ne!(fingerprint(&model), fingerprint(&heavier));
}

#[test]
fn cached_results_come_back_equal_and_are_refused_for_another_model() {
    let mut model = model();
    let results = solve(&model, &Settings::default()).expect("solved");
    let report = VerificationReport { entries: vec![entry(0, VerificationKind::SteelElastic, 0.25)], ..Default::default() };
    let bytes = ResultsCache::new(&model, vec![results.clone()], vec![report.clone()]).to_bytes().expect("encoded");
    let cache = ResultsCache::from_bytes(&bytes, &model).expect("readable").expect("current");
    assert_eq!(cache.results[0].displacements, results.displacements);
    assert_eq!(cache.results[0].reactions, results.reactions);
    assert_eq!(cache.results[0].member_end_forces(0), results.member_end_forces(0));
    assert_eq!(cache.reports, vec![report]);
    model.nodes[0].position.x += 1.0;
    assert!(ResultsCache::from_bytes(&bytes, &model).expect("readable").is_none());
    assert!(ResultsCache::from_bytes(b"{}", &model).is_err());
}

#[test]
fn kept_results_come_back_equal_and_go_stale_when_the_model_changes() {
    use bimopen_structure::{StoredResults, read_results};
    let mut model = model();
    let results = solve(&model, &Settings::default()).expect("solved");
    let bytes = ResultsCache::new(&model, vec![results.clone()], Vec::new()).to_bytes().expect("encoded");
    let StoredResults::Current(cache) = read_results(&bytes, &model) else { panic!("current results") };
    assert_eq!(cache.results[0].displacements, results.displacements);
    assert_eq!(cache.results[0].reactions, results.reactions);
    for member in 0..model.members.len() {
        assert_eq!(cache.results[0].member_end_forces(member), results.member_end_forces(member));
    }
    model.load_cases[0].self_weight_factor = 2.0;
    assert!(matches!(read_results(&bytes, &model), StoredResults::Stale));
    assert!(matches!(read_results(b"{\"format\": 99, \"data\": {}}", &model), StoredResults::Unreadable(_)));
    assert!(matches!(read_results(b"garbage", &model), StoredResults::Unreadable(_)));
}
