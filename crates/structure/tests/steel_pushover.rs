// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Capacity design of steel at the target of a pushover: NTC 2018 §7.2.2 and §7.5.4–7.5.6.
#[path = "common/braced.rs"]
mod braced;
#[path = "common/buildings.rs"]
mod buildings;
#[path = "common/other_code.rs"]
mod other_code;

use bimopen_structure::{
    AnalysisModel, PlasticHingeData, SeismicMethod, UniaxialKind, UniaxialMaterial, VerificationCase, VerificationEntry, VerificationKind, VerificationReport,
    verify_seismic,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_ntc2018::Ntc2018;
use braced::{FRAME_KINDS, KINDS, LINK_KINDS, chevron, crossed, demanded, eccentric, portal, shaken};
use other_code::OtherMembers;

fn close(actual: f64, expected: f64) {
    assert!((actual / expected - 1.0).abs() < 5.0e-3, "{actual} for {expected}");
}

fn of<'a>(report: &'a VerificationReport, kinds: &'a [VerificationKind]) -> impl Iterator<Item = &'a VerificationEntry> {
    report.entries.iter().filter(move |entry| kinds.contains(&entry.kind))
}

/// Without a hinge the target of a building of one storey has the forces of the static analysis on the same spectrum, 2 m/s² · 200 kN/g = 40.8 kN,
/// and every check of the hierarchy is the same, but for the beam that shortens between two heads.
#[track_caller]
fn as_lateral_forces(model: &AnalysisModel, kinds: &[VerificationKind], norm: &dyn NormPlugin) {
    let mut model = model.clone();
    // The static analysis counts the lower half of the columns too.
    model.materials[0].density = 0.0;
    let [run, lateral] = [SeismicMethod::Pushover, SeismicMethod::LateralForces].map(|method| demanded(&model, method, &Ntc2018));
    let [pushed, still] = [&run, &lateral].map(|demand| verify_seismic(demand, norm).expect("verified"));
    // The pushover has no combination with a part of the earthquake along X.
    let whole = |entry: &&VerificationEntry| match entry.case {
        VerificationCase::Combination(index) => lateral.model.combinations[index].terms.iter().all(|term| term.factor.abs() == 1.0),
        VerificationCase::LoadCase(_) => false,
    };
    let mut compared = 0;
    for entry in of(&still, kinds).filter(whole) {
        let same =
            |other: &&VerificationEntry| (other.member, other.kind, &other.formula, other.station) == (entry.member, entry.kind, &entry.formula, entry.station);
        let other = of(&pushed, kinds).find(same).unwrap_or_else(|| panic!("{entry:?}: {:?}", pushed.not_verified));
        assert!((other.utilization - entry.utilization).abs() <= 2.0e-2 * entry.utilization.abs().max(1.0e-3), "{other:?} for {entry:?}");
        compared += 1;
    }
    assert!(compared > 0);
    let reasons = |report: &VerificationReport| {
        let own = report.not_verified.iter().filter(|open| kinds.contains(&open.kind));
        let mut reasons: Vec<_> = own.map(|open| format!("{:?} {:?} {}", open.member, open.kind, open.reason.message())).collect();
        reasons.sort();
        reasons.dedup();
        reasons
    };
    assert_eq!(reasons(&pushed), reasons(&still));
}

#[test]
fn an_elastic_target_is_checked_as_the_lateral_forces() {
    for norm in [&Ntc2018 as &dyn NormPlugin, &OtherMembers] {
        as_lateral_forces(&portal(false).model, &FRAME_KINDS, norm);
    }
    as_lateral_forces(&portal(true).model, &FRAME_KINDS, &Ntc2018);
    as_lateral_forces(&crossed().model, &KINDS, &Ntc2018);
    as_lateral_forces(&chevron().model, &KINDS, &Ntc2018);
    as_lateral_forces(&eccentric(0.4).model, &LINK_KINDS, &Ntc2018);
}

/// The corners have 30 kN·m of G. A hinge of 60 kN·m at both ends of the beam turns when the earthquake adds 30 one way; the other way it would
/// want 90 and has 61.18. Ω = (134.755 − 30)/61.18 = 1.71224, 1.1·1.25·Ω = 2.35433. The column on the right, pushed to the left, has
/// N = 110 − 2.35433·20.39 = 61.99 kN; to the right, N = 110 + 2.35433·10 = 133.54 and M = 30 + 2.35433·30 = 100.63 kN·m.
/// The bending of the beam is of its hinges: what is left is the shear, 57.28 kN of 265.41 against 0.50.
#[test]
fn beyond_the_hinges_of_the_beams_the_columns_are_checked_with_the_least_overstrength() {
    let mut portal = portal(false);
    portal.model.materials[0].density = 0.0;
    let stiff = 60.0e3 / 1.0e-6;
    let law = UniaxialMaterial {
        kind: UniaxialKind::Bilinear,
        yield_deformation: 60.0e3 / stiff,
        yield_force: 60.0e3,
        end_deformation: 0.05,
        end_force: 60.06e3,
        ..Default::default()
    };
    portal.model.project.uniaxial_materials = vec![law];
    portal.model.project.member_plastic_hinges.insert(portal.beam, PlasticHingeData { end: 0, dof: 4, material: 0 });
    portal.model.project.member_further_hinges.insert(portal.beam, vec![PlasticHingeData { end: 1, dof: 4, material: 0 }]);
    let report = shaken(&portal.model, SeismicMethod::Pushover, &Ntc2018);
    let beam: Vec<_> = of(&report, &[VerificationKind::SteelFrameBeam]).filter(|entry| entry.formula.contains("cerniera della trave")).collect();
    assert_eq!(beam.len(), 2, "{:?}", report.not_verified);
    for entry in beam {
        close(entry.utilization, 0.43164);
    }
    let column =
        of(&report, &[VerificationKind::SteelFrameColumn]).find(|entry| entry.member == portal.columns[1] && entry.formula.contains("Telai: colonna quando"));
    let said = &column.expect("column").values;
    let least = said.iter().find(|value| value.label.contains('Ω')).expect("overstrength");
    close(least.value, 1.71224);
    assert!(report.entries.iter().any(|entry| entry.kind == VerificationKind::SeismicAnalysis && entry.member == portal.beam));
}
