// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The force joints of a model in the verification report.
mod common;

use bimopen_structure::{
    AnalysisModel, BoltPosition, ConnectorData, ForceJointData, MaterialData, MaterialKind, Section, Support, UnverifiedCheck, UnverifiedReason,
    VerificationReport, solve, verify,
};
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{member, node};

/// M16 with holes of 17 mm in a plate 300×300×18: 20.4 = 1.2·17 ≤ e ≤ 4·18 + 40 = 112 mm, NTC 2018 Tab. 4.2.XVIII.
fn joint(name: &str, node: usize, x: f64) -> ForceJointData {
    let bolts = [(-x, -0.06), (-x, 0.06), (x, -0.06), (x, 0.06)].map(|(x, y)| BoltPosition { x, y });
    ForceJointData { name: name.into(), node, dimensions: [0.30, 0.30], thickness: 0.018, bolts: bolts.to_vec(), ..ForceJointData::default() }
}

fn report(connector: ConnectorData, joints: Vec<ForceJointData>) -> VerificationReport {
    let mut model = AnalysisModel::default();
    model.sections.push(Section::rectangular("30x30", 0.30, 0.30));
    node(&mut model, [0.0; 3], Support::FIXED);
    node(&mut model, [1.0, 0.0, 0.0], Support::FIXED);
    member(&mut model, 0, 1, 0);
    // Declared without strengths, the member has nothing to check.
    model.project.material_data.insert(0, MaterialData { kind: MaterialKind::Generic, ..Default::default() });
    model.project.connector_types = vec![connector];
    model.force_joints = joints;
    let results = solve(&model, &Default::default()).expect("solved");
    verify(&model, &results, &Default::default(), &Ntc2018).expect("checked")
}

fn bolt() -> ConnectorData {
    ConnectorData {
        class: "8.8".into(),
        length: 0.06,
        diameter: 0.016,
        area: 157.0e-6,
        yield_strength: 640.0e6,
        ultimate_strength: 800.0e6,
        nut_width: 0.024,
        ..ConnectorData::default()
    }
}

#[test]
fn a_joint_with_misplaced_bolts_is_refused_under_its_own_name() {
    // 150 − 60 = 90 mm from the edge, 150 − 135 = 15 mm; the third is outside the plate.
    let checked = report(bolt(), vec![joint("Buona", 0, 0.06), joint("Bordo", 0, 0.135), joint("Fuori", 1, 0.25)]);
    let refused = |check: &UnverifiedCheck| (check.node, check.reason.message());
    let found: Vec<_> = checked.not_verified.iter().map(refused).collect();
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].0 == Some(0) && found[0].1.starts_with("Bordo: Bullone 1: fascia di rispetto"), "{found:?}");
    assert!(found[1].0 == Some(1) && found[1].1.starts_with("Fuori: Bullone 1: posizione fuori"), "{found:?}");
    assert!(!checked.satisfied());
    assert!(report(bolt(), vec![joint("Buona", 0, 0.06)]).satisfied());
}

#[test]
fn a_joint_without_its_connector_stays_open() {
    let bare = report(ConnectorData::default(), vec![joint("Vuota", 0, 0.06)]);
    let absent = report(bolt(), vec![ForceJointData { connector: 4, ..joint("Vuota", 0, 0.06) }]);
    for checked in [bare, absent] {
        let [check] = &checked.not_verified[..] else { panic!("{:?}", checked.not_verified) };
        assert!(check.node == Some(0) && matches!(&check.reason, UnverifiedReason::Refused { message } if message.starts_with("Vuota: ")), "{check:?}");
    }
}
