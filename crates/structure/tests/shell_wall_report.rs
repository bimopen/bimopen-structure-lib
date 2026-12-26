// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Walls modelled with shells that have wall reinforcement, in the verification report.
mod common;

use bimopen_structure::{
    AnalysisModel, LevelData, Material, MaterialData, MaterialKind, MemberKind, MemberReinforcementData, NodeLoad, RcShearReinforcement, RebarLayerData,
    ResponseSpectrum, Section, Shell, ShellWallBaseReinforcementData, SpectrumPoint, Support, UncheckedWork, V3, VerificationEntry, VerificationKind,
    VerificationLimitState, VerificationReport, class_of, solve, verify,
};
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{close, member, node};

/// A cantilever wall of C25/30, 2 m long, 3 m high and 20 cm thick, `columns` shells wide and three high, 100 kN sideways and 200 kN down
/// at the top; Φ12/20 upright and Φ8/20 level on both faces, cover 4.5 cm.
fn wall(columns: usize) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material::concrete("C25/30"));
    model.project.material_data.insert(0, class_of("C25/30", &Ntc2018).expect("covered").expect("class").data);
    for row in 0..=3 {
        for column in 0..=columns {
            let x = 2.0 * column as f64 / columns as f64;
            node(&mut model, [x, 0.0, f64::from(row)], if row == 0 { Support::FIXED } else { Support::FREE });
            if row == 3 {
                let share = if column == 0 || column == columns { 0.5 } else { 1.0 } / columns as f64;
                model.node_loads.push(NodeLoad {
                    case: 0,
                    node: model.nodes.len() - 1,
                    force: V3::new(100.0e3 * share, 0.0, -200.0e3 * share),
                    moment: V3::ZERO,
                });
            }
        }
    }
    for row in 0..3 {
        for column in 0..columns {
            let first = row * (columns + 1) + column;
            // Every other shell starts from another corner: its axes are not those of the wall.
            let mut nodes = vec![first, first + 1, first + columns + 2, first + columns + 1];
            nodes.rotate_left(column % 2);
            let index = model.shells.len();
            model.shells.push(Shell { name: format!("W{index}"), nodes, material: 0, thickness: 0.20, foundation: None });
            model.shell_covers.insert(index, 0.045);
            let bars = ShellWallBaseReinforcementData {
                vertical_diameter: 0.012,
                vertical_spacing: 0.20,
                horizontal_diameter: 0.008,
                horizontal_spacing: 0.20,
                ..Default::default()
            };
            model.project.shell_wall_base_reinforcement.insert(index, bars);
        }
    }
    model
}

fn report(model: &AnalysisModel) -> VerificationReport {
    let results = solve(model, &Default::default()).expect("solved");
    verify(model, &results, &Default::default(), &Ntc2018).expect("checked")
}

/// The entries of the wall, without those of the strips of its shells.
fn of_wall(report: &VerificationReport, kind: VerificationKind) -> impl Iterator<Item = &VerificationEntry> {
    report.entries.iter().filter(move |entry| entry.kind == kind && !entry.formula.contains("Faccia"))
}

fn at_foot(report: &VerificationReport, kind: VerificationKind) -> &VerificationEntry {
    of_wall(report, kind).filter(|entry| entry.shell == Some(0) && entry.station == 0.0).last().expect("checked at the foot")
}

fn read(entry: &VerificationEntry, name: &str) -> f64 {
    entry.values.iter().find(|value| value.label.starts_with(name)).expect("in the report").value
}

fn refusals(report: &VerificationReport, text: &str) -> usize {
    report.not_verified.iter().filter(|check| check.shell.is_some() && check.reason.message().contains(text)).count()
}

#[test]
fn a_wall_of_shells_is_checked_as_the_wall_it_makes() {
    for columns in [1, 2, 4] {
        in_balance(&report(&wall(columns)));
    }
}

/// The checks of the wall hold the loads at its top whatever the mesh.
fn in_balance(checked: &VerificationReport) {
    assert!(checked.entries.iter().all(|entry| entry.satisfied), "{:?}", checked.entries.iter().filter(|entry| !entry.satisfied).collect::<Vec<_>>());
    // The shells have no datum for the ties between the two meshes: nothing else is open.
    assert_eq!((checked.not_verified.len(), refusals(checked, "legature")), (3, 3), "{:?}", checked.not_verified);
    let bending = at_foot(checked, VerificationKind::RcFlexure);
    // N = 200 kN and M = 100 kN · 3 m; ten bars Φ12 a face in 1.91 m: 20·113.1 mm² = 2261.9 mm².
    close(read(bending, "N ["), 200.0e3, 1.0e-6);
    close(read(bending, "My [").abs(), 300.0e3, 1.0e-3);
    close(read(bending, "Armatura"), 2261.9e-6, 1.0e-4);
    let shear = at_foot(checked, VerificationKind::RcShear);
    close(read(shear, "V ["), 100.0e3, 1.0e-3);
    // Once a row, not once a shell.
    let feet = of_wall(checked, VerificationKind::RcFlexure).filter(|entry| entry.station == 0.0).count();
    assert_eq!(feet, 3);
}

/// q = 3, T1 = 0.5 s, TC = 0.4 s, one storey a row.
fn under_the_earthquake(mut model: AnalysisModel) -> AnalysisModel {
    model.levels = (0..=3).map(|index| LevelData { name: format!("L{index}"), height: f64::from(index), rigid_diaphragm: false }).collect();
    let project = &mut model.project;
    project.case_limit_states.insert(0, VerificationLimitState::Seismic);
    (project.qx, project.qy) = (3.0, 2.0);
    (project.fundamental_period, project.characteristic_period) = (Some(0.5), Some(0.4));
    let points = [(0.1, 2.0), (0.4, 2.5), (0.5, 2.0), (4.0, 0.1)];
    let points = points.map(|(period, pseudo_acceleration)| SpectrumPoint { period, pseudo_acceleration }).to_vec();
    project.spectrum = ResponseSpectrum { points, damping_ratio: 0.05 };
    model
}

/// The same wall drawn with one member a row.
fn with_members() -> AnalysisModel {
    let mut model = wall(4);
    (model.nodes, model.shells, model.node_loads) = Default::default();
    model.project.shell_wall_base_reinforcement.clear();
    model.shell_covers.clear();
    model.sections.push(Section::rectangular("Wall", 0.20, 2.0));
    for row in 0..=3 {
        node(&mut model, [1.0, 0.0, f64::from(row)], if row == 0 { Support::FIXED } else { Support::FREE });
    }
    model.node_loads.push(NodeLoad { case: 0, node: 3, force: V3::new(100.0e3, 0.0, -200.0e3), moment: V3::ZERO });
    for row in 0..3 {
        let index = member(&mut model, row, row + 1, 0);
        (model.members[index].kind, model.members[index].angle) = (MemberKind::Wall, -std::f64::consts::FRAC_PI_2);
        // Ten pairs every 20 cm, the first at 10 cm from the edge; two Φ8 every 20 cm.
        let longitudinal = (0..10).map(|bar| RebarLayerData { position: 0.0, depth: 0.1 + 0.2 * f64::from(bar), diameter: 0.012, count: 2 }).collect();
        let shear = RcShearReinforcement { area: 100.53e-6, spacing: 0.20, stirrup_diameter: 0.008, ..Default::default() };
        let bars = MemberReinforcementData { longitudinal, shear, stirrup_blocks: Vec::new(), longitudinal_sections: Vec::new() };
        model.member_reinforcement.insert(index, bars);
        model.member_covers.insert(index, 0.045);
    }
    model
}

#[test]
fn a_wall_of_shells_has_the_seismic_checks_of_the_same_wall_of_members() {
    let shells = report(&under_the_earthquake(wall(4)));
    let members = report(&under_the_earthquake(with_members()));
    let member = |kind| members.entries.iter().rfind(|entry| entry.kind == kind && entry.member == 0 && entry.station == 0.0).expect("checked");
    for (kind, names) in [
        (VerificationKind::RcWallShear, ["V amplificato", "V capacità", "N ["]),
        (VerificationKind::RcFlexure, ["My [", "My capacità", "N ["]),
        (VerificationKind::RcSeismicAxial, ["N [", "N capacità", "Coefficiente"]),
    ] {
        for name in names {
            close(read(at_foot(&shells, kind), name).abs(), read(member(kind), name).abs(), 2.0e-3);
        }
    }
    assert!(of_wall(&shells, VerificationKind::RcWallCompression).next().is_some());
    // What is not checked on shells is named once, at the base.
    assert_eq!(refusals(&shells, "scorrimento"), 1);
    let named = |report: &VerificationReport, kind| report.notes.iter().any(|note| note.not_asked.contains(&kind));
    assert!(named(&members, VerificationKind::RcSliding) && !named(&shells, VerificationKind::RcSliding));
    // The q typed in is told of the building; every other note is of a shell.
    let (of_shells, of_building): (Vec<_>, Vec<_>) = shells.notes.iter().partition(|note| note.shell.is_some());
    assert!(of_shells.iter().all(|note| note.member.is_none()), "{of_shells:?}");
    assert!(of_building.len() == 1 && of_building[0].message.contains("q è dato già composto"), "{of_building:?}");
}

#[test]
fn what_makes_no_wall_stays_open_on_its_shells() {
    // A corner cut away.
    let mut cut = wall(4);
    cut.shells.pop();
    cut.project.shell_wall_base_reinforcement.remove(&11);
    cut.nodes[19].support = Support::FIXED;
    let cut = report(&cut);
    assert!(of_wall(&cut, VerificationKind::RcFlexure).next().is_none() && refusals(&cut, "non è un rettangolo") == 11, "{:?}", cut.not_verified);
}

fn notes(report: &VerificationReport, text: &str) -> usize {
    report.notes.iter().filter(|note| note.shell.is_some() && note.message.contains(text)).count()
}

#[test]
fn the_bars_of_each_shell_of_a_row_are_counted_where_they_are() {
    let mut model = wall(4);
    for shell in [0, 4, 8] {
        model.project.shell_wall_base_reinforcement.get_mut(&shell).expect("bars").vertical_diameter = 0.016;
    }
    let checked = report(&model);
    // Φ16 on the first half metre, 0.355 m from the cover to half a spacing before the Φ12: two a face; Φ12 on the rest, 1.355 m: seven.
    let area = std::f64::consts::FRAC_PI_4 * (4.0 * 0.016_f64.powi(2) + 14.0 * 0.012_f64.powi(2));
    close(read(at_foot(&checked, VerificationKind::RcFlexure), "Armatura"), area, 1.0e-9);
}

#[test]
fn the_ties_given_are_checked() {
    let with_ties = |ties: [f64; 4]| {
        let mut model = wall(4);
        for (shell, bars) in &mut model.project.shell_wall_base_reinforcement {
            bars.ties_per_square_metre = Some(ties[shell % 4]);
        }
        report(&model)
    };
    // NTC 2018 §7.4.6.2.4: nine a square metre.
    let enough = with_ties([9.0; 4]);
    assert!(enough.satisfied(), "{:?}", enough.not_verified);
    // The shell with fewest speaks for the row.
    for few in [with_ties([9.0, 9.0, 4.0, 9.0]), with_ties([0.0; 4])] {
        assert_eq!(few.not_verified.len(), 0);
        assert!(few.entries.iter().any(|entry| entry.kind == VerificationKind::RcDetailing && !entry.satisfied && entry.shell == Some(0)));
    }
}

#[test]
fn the_limits_of_a_wall_of_shells_are_written_in_the_report() {
    let alone = report(&wall(4));
    assert_eq!((notes(&alone, "metà altezza"), notes(&alone, "ali"), alone.notes.len()), (1, 0, 1));
    // A return wall at the far end, without bars of its own.
    let mut model = wall(4);
    let corners = [4, 9, 14, 19].map(|end| (end, model.nodes[end].position.z));
    let far = corners.map(|(end, z)| (end, node(&mut model, [2.0, 1.0, z], if z == 0.0 { Support::FIXED } else { Support::FREE })));
    for pair in far.windows(2) {
        let nodes = vec![pair[0].0, pair[0].1, pair[1].1, pair[1].0];
        model.shells.push(Shell { name: "Return".into(), nodes, material: 0, thickness: 0.20, foundation: None });
    }
    assert_eq!(notes(&report(&model), "ali"), 1);
}

#[test]
fn the_thickest_level_bar_of_a_row_is_within_its_limit() {
    let with_one = |diameter: f64| {
        let mut model = wall(4);
        model.project.shell_wall_base_reinforcement.get_mut(&2).expect("bars").horizontal_diameter = diameter;
        report(&model)
    };
    // NTC 2018 §7.4.6.2.4: a tenth of the thickness at most, 20 mm here.
    let refused = |report: &VerificationReport| report.entries.iter().any(|entry| entry.kind == VerificationKind::RcDetailing && !entry.satisfied);
    assert!(!refused(&with_one(0.020)));
    assert!(refused(&with_one(0.024)));
}

/// A tie on a member of the model is not of the piece of wall with the same place in the list.
#[test]
fn what_is_given_to_the_members_stays_on_them() {
    let mut model = wall(4);
    model.materials.push(Material::concrete("Post"));
    model.project.material_data.insert(1, MaterialData { kind: MaterialKind::Generic, ..model.project.material_data[&0] });
    model.sections.push(Section::rectangular("Post", 0.30, 0.30));
    let foot = node(&mut model, [5.0, 0.0, 0.0], Support::FIXED);
    let head = node(&mut model, [5.0, 0.0, 3.0], Support::FREE);
    let post = member(&mut model, foot, head, 0);
    model.members[post].material = 1;
    model.project.unchecked_works = vec![UncheckedWork { name: "T".into(), members: vec![post], ..Default::default() }];
    let checked = report(&model);
    let named: Vec<_> = checked.not_verified.iter().filter(|check| check.reason.message().contains("rinforzo «T»")).collect();
    assert_eq!(named.iter().map(|check| (check.member, check.shell)).collect::<Vec<_>>(), [(Some(post), None)]);
}
