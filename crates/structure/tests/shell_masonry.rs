// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Masonry walls modelled with shells: the checks, the state and the works of the wall members.
mod common;
#[path = "common/masonry_wall.rs"]
mod masonry_wall;

use bimopen_structure::project_store::{from_bytes, to_bytes};
use bimopen_structure::{
    AnalysisModel, LevelData, MasonrySpandrelData, MasonryStateData, MasonryTie, MasonryTieCapacity, MasonryTieKind, MasonryWork, MasonryWorkKind, NodeLoad,
    Shell, Support, SurfaceLoad, V3, VerificationKind, VerificationLimitState, VerificationReport, WallComposite, WallMesh, WallReinforcementData,
    duplicate_model,
};
use bimopen_structure_norm_eurocode::Eurocode;
use common::{close, node};
use masonry_wall::{checked, checked_by, resistances, resistances_at, silent, wall as of_members};

const SEISMIC: VerificationLimitState = VerificationLimitState::Seismic;
const COLUMNS: usize = 4;

/// The wall of `masonry_wall` drawn with four shells a metre high for each of its `rows`, 120 kN down and `shear` along it at the top.
fn wall(shear: f64, rows: usize) -> AnalysisModel {
    let mut model = of_members(shear, SEISMIC);
    (model.nodes, model.members, model.sections, model.node_loads) = Default::default();
    for row in 0..=rows {
        for column in 0..=COLUMNS {
            let support = if row == 0 { Support::FIXED } else { Support::FREE };
            let added = node(&mut model, [2.0 * column as f64 / COLUMNS as f64, 0.0, row as f64], support);
            if row == rows {
                let share = if column % COLUMNS == 0 { 0.5 } else { 1.0 } / COLUMNS as f64;
                model.node_loads.push(NodeLoad { case: 0, node: added, force: V3::new(shear * share, 0.0, -120.0e3 * share), moment: V3::ZERO });
            }
        }
    }
    for row in 0..rows {
        for column in 0..COLUMNS {
            let first = row * (COLUMNS + 1) + column;
            let mut nodes = vec![first, first + 1, first + COLUMNS + 2, first + COLUMNS + 1];
            nodes.rotate_left(column % 2);
            model.shells.push(Shell { name: format!("G{}", model.shells.len()), nodes, material: 0, thickness: 0.25, foundation: None });
        }
    }
    model
}

fn storeys(heights: &[f64]) -> Vec<LevelData> {
    heights.iter().map(|height| LevelData { name: format!("{height}"), height: *height, rigid_diaphragm: false }).collect()
}

fn split_stone(model: &mut AnalysisModel) {
    let state = MasonryStateData {
        masonry: "SplitStone".into(),
        good_mortar: false,
        mortar_strength: None,
        courses: false,
        connected: false,
        interlocking: None,
        hollow_blocks: false,
    };
    model.project.shell_masonry_states = (0..model.shells.len()).map(|shell| (shell, state.clone())).collect();
}

fn work(model: &mut AnalysisModel, data: WallReinforcementData) {
    model.project.wall_reinforcement_types = vec![data];
    model.project.shell_wall_reinforcements = (0..model.shells.len()).map(|shell| (shell, 0)).collect();
}

fn plaster() -> WallReinforcementData {
    WallReinforcementData {
        name: "Intervento A".into(),
        works: vec![MasonryWork { kind: MasonryWorkKind::ReinforcedPlaster, both_faces: true, coefficient: None }],
        tied: true,
        composite: None,
    }
}

fn mesh() -> WallReinforcementData {
    let mesh = WallMesh { material: 1, layers: 2, faces: 2, amplification: 1.5, anchored: true, ..Default::default() };
    WallReinforcementData { composite: Some(WallComposite::Mesh(mesh)), ..Default::default() }
}

fn open(report: &VerificationReport, what: &str) -> Vec<Option<usize>> {
    report.not_verified.iter().filter(|check| check.reason.message().contains(what)).map(|check| check.shell).collect()
}

fn told(report: &VerificationReport, what: &str) -> usize {
    report.notes.iter().filter(|note| note.shell.is_some() && note.message.contains(what)).count()
}

/// x = 120/(0.85·2500·0.25) = 0.22588 m and M = 120·(2 − x)/2 = 106.447 kN·m; 60 kN·m leave 1.5 m compressed at the foot.
#[test]
fn a_wall_of_shells_has_the_checks_of_the_member() {
    let (shells, member) = (checked(&wall(20.0e3, 3)), checked(&of_members(20.0e3, SEISMIC)));
    let [shear, moment] = resistances_at(&shells, 0.0);
    close(shear, 60_937.5, 1.0e-3);
    close(moment, 106_447.06, 1.0e-6);
    assert!(shells.not_verified.is_empty(), "{:?}", shells.not_verified);
    assert!(shells.entries.iter().all(|entry| entry.shell == Some(0)));
    for expected in &member.entries {
        let same = |found: &&bimopen_structure::VerificationEntry| found.formula == expected.formula && (found.station - expected.station).abs() < 1.0e-9;
        let found = shells.entries.iter().find(same).unwrap_or_else(|| panic!("{expected:?}"));
        assert!((found.utilization - expected.utilization).abs() < 1.0e-3, "{found:?} {expected:?}");
    }
    assert_eq!(told(&shells, "parete in muratura di 12 gusci, altezza libera 3.00 m"), 1);
}

/// 1.5 for the plaster on both faces: 84.375 kN and 110.965 kN·m, as for the member.
#[test]
fn the_state_and_the_works_of_the_shells_are_those_of_the_wall() {
    let mut model = wall(20.0e3, 3);
    split_stone(&mut model);
    work(&mut model, plaster());
    let report = checked(&model);
    let [shear, moment] = resistances_at(&report, 0.0);
    close(shear, 84_375.0, 1.0e-3);
    close(moment, 110_964.7, 1.0e-6);
    assert!(report.not_verified.is_empty(), "{:?}", report.not_verified);
    assert_eq!(told(&report, "per 1.50 e a taglio per 1.50"), 1);

    let by_another = checked_by(&model, &Eurocode::default());
    assert!(silent(&by_another, VerificationKind::MasonryResistance, "state and strengthening of existing masonry"));

    model.project.shell_masonry_states.clear();
    let untyped = checked(&model);
    close(resistances_at(&untyped, 0.0)[1], 106_447.06, 1.0e-6);
    assert_eq!(open(&untyped, "rinforzo «Intervento A» assegnato, nessuna verifica ne tiene conto senza la tipologia"), [Some(0)]);

    // Not the same all over the wall.
    split_stone(&mut model);
    model.project.shell_masonry_states.get_mut(&7).expect("state").good_mortar = true;
    let mixed = checked(&model);
    assert_eq!(open(&mixed, "cambiano nella stessa parete").len(), 12);
    assert!(mixed.entries.is_empty());
}

/// The composites too: 108 kN more in shear.
#[test]
fn a_mesh_on_the_shells_is_read_as_on_the_member() {
    let mut model = wall(20.0e3, 3);
    work(&mut model, mesh());
    let mut member = of_members(20.0e3, SEISMIC);
    member.project.wall_reinforcement_types = vec![mesh()];
    member.project.member_wall_reinforcements.insert(0, 0);
    let (found, expected) = (resistances_at(&checked(&model), 0.0), resistances(&member));
    close(found[0], 168_937.5, 1.0e-3);
    close(found[0], expected[0], 1.0e-3);
    close(found[1], expected[1], 1.0e-6);
}

/// h/t is of the storey: 3/0.25 = 12 between the levels, 24 without them.
#[test]
fn the_free_height_is_between_the_levels() {
    let slenderness = |report: &VerificationReport, shell: usize| {
        let entry = report.entries.iter().find(|entry| entry.shell == Some(shell) && entry.kind == VerificationKind::MasonryResistance).expect("checked");
        entry.values.iter().find(|value| value.label.starts_with("Snellezza")).expect("slenderness").value
    };
    let mut model = wall(5.0e3, 6);
    let whole = checked(&model);
    close(slenderness(&whole, 0), 24.0, 1.0e-9);
    assert!(!whole.satisfied());
    model.levels = storeys(&[0.0, 3.0, 6.0]);
    let by_storey = checked(&model);
    for foot in [0, 12] {
        close(slenderness(&by_storey, foot), 12.0, 1.0e-9);
    }
    assert_eq!(told(&by_storey, "altezza libera 3.00 m"), 2);

    // Load and shear on 3.5 m above a level that cuts the third row: 5·3.5 = 17.5 kN·m on the 106.447 of the whole section.
    model.levels = storeys(&[0.0, 2.5, 6.0]);
    let cut = checked(&model);
    assert!(cut.not_verified.is_empty(), "{:?}", cut.not_verified);
    close(slenderness(&cut, 0), 10.0, 1.0e-9);
    close(slenderness(&cut, 8), 14.0, 1.0e-9);
    let foot = cut.entries.iter().find(|entry| entry.shell == Some(8) && entry.kind == VerificationKind::MasonryInPlane && entry.station == 0.0);
    close(foot.expect("cut").utilization, 17.5 / 106.447_06, 1.0e-3);
    // A push along the wall within the shell that the level cuts: the cut does not know it.
    model.surface_loads.push(SurfaceLoad { case: 0, shell: 9, pressure: 1.0e3, direction: Some(V3::new(1.0, 0.0, 0.0)) });
    assert_eq!(open(&checked(&model), "un livello taglia un guscio con carichi").len(), 24);
}

/// 4 m by 3, with a door of 1 m by 2 in the middle, on rollers; 240 kN down, and 50 kN at each side that press the masonry over the door.
fn with_a_door() -> AnalysisModel {
    let mut model = of_members(0.0, SEISMIC);
    (model.nodes, model.members, model.sections, model.node_loads) = Default::default();
    let at = |column: usize, row: usize| row * 9 + column;
    for row in 0..=6 {
        for column in 0..=8 {
            let in_the_door = row < 4 && column == 4;
            let rolling = Support { ux: row == 0 && column == 0, uy: true, uz: row == 0, rx: true, ry: false, rz: true };
            let support = if in_the_door { Support::FIXED } else { rolling };
            let added = node(&mut model, [0.5 * column as f64, 0.0, 0.5 * row as f64], support);
            let down = if row == 6 { -30.0e3 * if column % 8 == 0 { 0.5 } else { 1.0 } } else { 0.0 };
            let across = if row == 5 && column % 8 == 0 { if column == 0 { 50.0e3 } else { -50.0e3 } } else { 0.0 };
            model.node_loads.push(NodeLoad { case: 0, node: added, force: V3::new(across, 0.0, down), moment: V3::ZERO });
        }
    }
    for (row, column) in (0..6).flat_map(|row| (0..8).map(move |column| (row, column))).filter(|(row, column)| *row >= 4 || !(3..5).contains(column)) {
        let nodes = vec![at(column, row), at(column + 1, row), at(column + 1, row + 1), at(column, row + 1)];
        model.shells.push(Shell { name: format!("P{row}{column}"), nodes, material: 0, thickness: 0.25, foundation: None });
    }
    model
}

fn named(model: &AnalysisModel, name: &str) -> Option<usize> {
    model.shells.iter().position(|shell| shell.name == name)
}

#[track_caller]
fn of(report: &VerificationReport, shell: Option<usize>, kind: VerificationKind, station: f64, label: &str) -> f64 {
    let entry = report.entries.iter().find(|entry| entry.shell == shell && entry.kind == kind && (entry.station - station).abs() < 1.0e-6);
    let entry = entry.unwrap_or_else(|| panic!("{:?}", report.not_verified));
    entry.values.iter().find(|value| value.label.starts_with(label)).expect("value").value
}

/// Each pier has 120 kN on 1.50 m: x = 120/531.25 = 0.225882 m and M = 120·(1.5 − x)/2 = 76.4471 kN·m; the band above 240 kN on 4 m:
/// x = 0.451765 m and 425.788 kN·m. The spandrel, 1 m high on 1 m, is pressed by 50 kN: x = 0.0941176 m, M = 22.6471 kN·m, and Vt = 1·0.25·150 = 37.5 kN is
/// less than 2·M/1 = 45.294.
#[test]
fn a_door_leaves_two_piers_a_band_and_a_spandrel() {
    let mut model = with_a_door();
    let report = checked(&model);
    let [left, right, band, beam] = ["P00", "P05", "P40", "P43"].map(|name| named(&model, name));
    for pier in [left, right] {
        for station in [0.0, 2.0] {
            close(of(&report, pier, VerificationKind::MasonryInPlane, station, "M "), 76_447.1, 1.0e-5);
        }
        close(of(&report, pier, VerificationKind::MasonryResistance, 0.0, "Snellezza"), 12.0, 1.0e-9);
        assert!(report.entries.iter().all(|entry| entry.shell != pier || entry.station < 2.001));
    }
    close(of(&report, band, VerificationKind::MasonryInPlane, 3.0, "M "), 425_788.2, 1.0e-5);
    close(of(&report, beam, VerificationKind::MasonryInPlane, 0.5, "M "), 22_647.1, 1.0e-4);
    close(of(&report, beam, VerificationKind::MasonryCoupling, 0.5, "V "), 37_500.0, 1.0e-6);
    assert!(report.not_verified.is_empty(), "{:?}", report.not_verified);
    assert_eq!((told(&report, "tratto di parete"), told(&report, "fascia in muratura alta 1.00 m, luce 1.00 m")), (3, 1));

    // A level through the spandrel leaves the masonry on both sides of it, and not the spandrel.
    model.levels = storeys(&[0.0, 2.75, 3.0]);
    let cut = checked(&model);
    assert_eq!(open(&cut, "fascia tagliata da un livello"), [beam]);
    close(of(&cut, left, VerificationKind::MasonryInPlane, 0.0, "M "), 76_447.1, 1.0e-5);
}

/// ½·2·0.05·1500·0.80·1350 = 81 kN more on a pier 2 m high; the band, longer than high, is without it, by name.
#[test]
fn a_mesh_counts_on_the_piers_that_it_crosses() {
    let mut model = with_a_door();
    let bare = checked(&model);
    work(&mut model, mesh());
    let report = checked(&model);
    let [pier, band] = ["P00", "P40"].map(|name| named(&model, name));
    let shear = |report: &VerificationReport, shell, station| of(report, shell, VerificationKind::MasonryResistance, station, "V ");
    close(shear(&report, pier, 1.0) - shear(&bare, pier, 1.0), 81.0e3, 1.0e-6);
    close(shear(&report, band, 3.0), shear(&bare, band, 3.0), 1.0e-9);
    assert_eq!(open(&report, "rinforzo composito non contato"), [band]);
    // On the piers alone it has no anchorage past them.
    let above = 4 * 6..model.shells.len();
    model.project.shell_wall_reinforcements.retain(|shell, _| !above.contains(shell));
    let short = checked(&model);
    close(shear(&short, pier, 1.0), shear(&bare, pier, 1.0), 1.0e-9);
    assert!(open(&short, "rinforzo composito non contato").contains(&pier));
}

/// A window on the ground has a sill that is no spandrel; one out of line leaves the masonry between them without a span.
#[test]
fn sills_and_openings_out_of_line_are_told() {
    let holed = |holes: &[usize]| {
        let mut model = wall(5.0e3, 6);
        let mut index = 0;
        model.shells.retain(|_| (!holes.contains(&index), index += 1).0);
        checked(&model)
    };
    let sill = holed(&[5]);
    assert_eq!((told(&sill, "poggia a terra"), told(&sill, "fascia in muratura")), (1, 1));
    assert_eq!(open(&holed(&[5, 6, 14]), "fascia tra aperture sfalsate").len(), 2);
    assert!(open(&holed(&[4]), "con aperture rettangolari").len() == 23);
    assert!(open(&holed(&[5, 6, 10]), "con aperture rettangolari").len() == 21);
}

/// 0.40 m up to 1 m: x = 120/850 = 0.141176 m and 111.529 kN·m, above the 106.447 of 0.25 m; h/t = 7.5 and 12.
#[test]
fn a_wall_that_changes_along_a_straight_line_is_checked_by_parts() {
    let mut model = wall(20.0e3, 3);
    model.shells[..4].iter_mut().for_each(|shell| shell.thickness = 0.40);
    let report = checked(&model);
    for (shell, station, moment, slenderness) in [(Some(0), 0.0, 111_529.4, 7.5), (Some(4), 1.0, 106_447.06, 12.0)] {
        close(of(&report, shell, VerificationKind::MasonryInPlane, station, "M "), moment, 1.0e-5);
        close(of(&report, shell, VerificationKind::MasonryResistance, station, "Snellezza"), slenderness, 1.0e-9);
    }
    // One half declared of split stone as it is: 60 kN on 1 m, x = 0.112941 m and 26.6118 kN·m each.
    let mut model = wall(0.0, 3);
    split_stone(&mut model);
    model.project.shell_masonry_states.retain(|shell, _| shell % COLUMNS < 2);
    let report = checked(&model);
    for half in [Some(0), Some(2)] {
        close(of(&report, half, VerificationKind::MasonryInPlane, 0.0, "M "), 26_611.8, 1.0e-4);
    }
}

#[test]
fn a_leaning_wall_is_named_and_one_in_service_has_no_check() {
    let mut service = wall(20.0e3, 3);
    service.project.case_limit_states.insert(0, VerificationLimitState::Service);
    let report = checked(&service);
    assert!(report.entries.is_empty() && report.not_verified.is_empty(), "{:?}", report.not_verified);
    let mut leaning = wall(20.0e3, 3);
    leaning.nodes.iter_mut().for_each(|node| node.position.y = 0.3 * node.position.z);
    let report = checked(&leaning);
    assert_eq!(open(&report, "sole pareti verticali").len(), 12);
}

#[test]
fn the_state_goes_with_its_shells() {
    let mut model = wall(20.0e3, 3);
    split_stone(&mut model);
    assert_eq!(from_bytes(&to_bytes(&model).expect("written")).expect("read").project.shell_masonry_states, model.project.shell_masonry_states);
    let aside = bimopen_structure::GeometryTransform::translation(V3::new(0.0, 5.0, 0.0));
    duplicate_model(&mut model, aside).expect("copied");
    assert_eq!(model.project.shell_masonry_states.len(), 24);
}

/// The spandrel of the door pulled by 10 kN, with a bar of 80 kN: 70·0.5·(1 − 70/265.625) = 25.7765 kN·m, and 37.5 kN of the masonry.
#[test]
fn a_bond_beam_holds_the_spandrel_over_a_door() {
    let mut model = with_a_door();
    model.node_loads.iter_mut().for_each(|load| load.force.x *= -0.2);
    let bare = checked(&model);
    model.project.material_data.get_mut(&0).expect("masonry").masonry_horizontal_strength = Some(2.5e6);
    let tie = MasonryTie { kind: MasonryTieKind::BondBeam, capacity: MasonryTieCapacity::Force(80.0e3), held: true };
    let data = MasonrySpandrelData { tie: Some(tie), ..Default::default() };
    let over = ["P43", "P44", "P53", "P54"].map(|name| named(&model, name).expect("shell"));
    model.project.shell_masonry_spandrels = over.into_iter().map(|shell| (shell, data)).collect();
    let report = checked(&model);
    let beam = Some(over[0]);
    assert_eq!(of(&bare, beam, VerificationKind::MasonryInPlane, 0.5, "M "), 0.0);
    close(of(&report, beam, VerificationKind::MasonryInPlane, 0.5, "M "), 25_776.5, 1.0e-4);
    close(of(&report, beam, VerificationKind::MasonryCoupling, 0.5, "V "), 37_500.0, 1.0e-6);
    assert_eq!((told(&report, "sorretta da un cordolo"), told(&report, "conta solo se la sorregge")), (1, 0));
    for (shell, kept) in [("P00", 2.0), ("P40", 3.0)] {
        let moment = |report| of(report, named(&model, shell), VerificationKind::MasonryInPlane, kept, "M ");
        close(moment(&report), moment(&bare), 1.0e-9);
    }

    model.project.shell_masonry_spandrels.insert(0, data);
    model.project.shell_masonry_spandrels.remove(&over[3]);
    let uneven = checked(&model);
    assert_eq!(open(&uneven, "cambiano nella stessa fascia"), [beam]);
    assert_eq!(told(&uneven, "il guscio non è tra due aperture né sopra una"), 1);
}

/// Bricks with φ = 0.8 and fbd = 10 MPa. 120 kN on 0.375 m² are 0.32 MPa: ft = 0.15 + 0.577·0.16/0.8 = 0.2654 MPa, x = 0.2654/1.3279 = 0.199864 m and
/// M = 0.25·1327.9·x·(1 − x)/2 = 26.5443 kN·m.
#[test]
fn the_stress_of_the_piers_beside_a_spandrel_is_read_from_the_shells() {
    let mut model = with_a_door();
    model.node_loads.iter_mut().for_each(|load| load.force.x = 0.0);
    let state = MasonryStateData {
        masonry: "SolidBricks".into(),
        good_mortar: false,
        mortar_strength: None,
        courses: false,
        connected: false,
        interlocking: Some(0.8),
        hollow_blocks: false,
    };
    model.project.shell_masonry_states = (0..model.shells.len()).map(|shell| (shell, state.clone())).collect();
    let data = model.project.material_data.get_mut(&0).expect("masonry");
    (data.masonry_horizontal_strength, data.masonry_block_strength) = (Some(2.5e6), Some(20.0e6));
    let beam = named(&model, "P43");
    let report = checked(&model);
    close(of(&report, beam, VerificationKind::MasonryInPlane, 0.5, "M "), 26_544.3, 1.0e-4);
    assert_eq!(told(&report, "letta dai gusci, la minore dei due: 0.320 MPa"), 1);

    // More on the left pier: the right one counts, as the ground feels it.
    let loaded = model.nodes.iter().position(|node| node.position == V3::new(0.5, 0.0, 2.0)).expect("node");
    model.node_loads.push(NodeLoad { case: 0, node: loaded, force: V3::new(0.0, 0.0, -90.0e3), moment: V3::ZERO });
    let solved = bimopen_structure::solve(&model, &Default::default()).expect("solved");
    let at_foot = |right: bool| {
        let feet = (0..model.nodes.len()).filter(|node| model.nodes[*node].position.z == 0.0 && (model.nodes[*node].position.x > 2.0) == right);
        feet.map(|node| solved.reactions[node][2]).sum::<f64>()
    };
    assert!(at_foot(false) > at_foot(true) + 50.0e3);
    let least = format!("la minore dei due: {:.3} MPa", at_foot(true) / 0.375 / 1.0e6);
    assert_eq!(told(&checked(&model), &least), 1, "{least}");

    // The one given stays.
    let given = MasonrySpandrelData { pier_stress: Some(0.32e6), ..Default::default() };
    model.project.shell_masonry_spandrels = ["P43", "P44", "P53", "P54"].map(|name| (named(&model, name).expect("shell"), given)).into();
    let report = checked(&model);
    close(of(&report, beam, VerificationKind::MasonryInPlane, 0.5, "M "), 26_544.3, 0.02);
    assert_eq!(told(&report, "letta dai gusci"), 0);
}
