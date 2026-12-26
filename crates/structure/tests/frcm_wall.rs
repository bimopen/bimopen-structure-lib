// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Reinforced mortar given to a masonry wall of the model, from the assignment to the report.
#[path = "common/code.rs"]
#[allow(dead_code)]
mod code;
mod common;
#[path = "common/masonry_wall.rs"]
#[allow(dead_code)]
mod masonry_wall;
#[path = "common/other_code.rs"]
mod other_code;

use bimopen_structure::{
    AnalysisModel, GeometryTransform, MasonryWork, MasonryWorkKind, Node, Section, Shell, Support, TransformScope, UncheckedWork, V3, VaultFace,
    VerificationKind, VerificationLimitState, WallAcross, WallComposite, WallEdgeBeam, WallHanging, WallMesh, WallReinforcementData, WallStrips, WallVault,
    duplicate_model, transform_model,
};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_ntc2018::Ntc2018;
use code::Irregular;
use common::close;
use masonry_wall::{checked, checked_by, resistances, silent, wall};
use other_code::OtherMembers;

fn strengthen(model: &mut AnalysisModel, change: impl Fn(&mut WallMesh)) {
    let mut mesh = WallMesh { material: 1, layers: 2, faces: 2, amplification: 1.5, anchored: true, ..Default::default() };
    change(&mut mesh);
    model.project.wall_reinforcement_types = vec![WallReinforcementData { composite: Some(WallComposite::Mesh(mesh)), ..Default::default() }];
    model.project.member_wall_reinforcements.insert(0, 0);
}

#[test]
fn a_mesh_on_both_faces_carries_shear_and_bending() {
    let (seismic, still) = (VerificationLimitState::Seismic, VerificationLimitState::Ultimate);
    let bare = resistances(&wall(20.0e3, seismic));
    // x = 120/(0.85·2500·0.25) = 0.22588 m; M = 120·(2 − x)/2.
    close(bare[1], 106_447.06, 1.0e-6);

    let mut model = wall(20.0e3, seismic);
    strengthen(&mut model, |_| ());
    let strong = resistances(&model);
    // σ = 0.9·1.5·1500/1.5 = 1350 MPa; Vt,f = ½·2·0.05·2000·0.80·1350 = 108 kN.
    close(strong[0] - bare[0], 108.0e3, 1.0e-9);
    // End debonding at 900 MPa: 425·x − 45·(2 − x) = 120 kN, x = 0.446809 m, and the masonry is at 1.3 ‰.
    // M = 189.8936·(1 − 0.4·x) + 69.8936·(x + ⅔·(2 − x) − 1) = 189.663 kN·m.
    close(strong[1], 189_662.8, 1.0e-5);

    // Out of an earthquake half of the bare resistance at most is added.
    let mut model = wall(20.0e3, still);
    strengthen(&mut model, |_| ());
    let limited = resistances(&model);
    close(limited[0], 1.5 * bare[0], 1.0e-9);
    close(limited[1], 1.5 * bare[1], 1.0e-9);

    // One layer on one face, its upright fibres not held at the ends: 0.7·54 kN, and nothing in bending.
    let mut model = wall(20.0e3, seismic);
    strengthen(&mut model, |data| (data.layers, data.faces, data.anchored) = (1, 1, false));
    let weak = resistances(&model);
    close(weak[0] - bare[0], 37.8e3, 1.0e-9);
    close(weak[1], bare[1], 1.0e-12);
}

#[test]
fn a_mesh_never_exceeds_the_crushing_of_the_diagonal() {
    let mut model = wall(20.0e3, VerificationLimitState::Seismic);
    strengthen(&mut model, |data| data.layers = 10);
    // 0.25·2.5 MPa·0.25·2.00 m.
    close(resistances(&model)[0], 312.5e3, 1.0e-9);
}

#[test]
fn a_mesh_without_its_data_leaves_the_wall_not_verified_by_name() {
    let mut model = wall(20.0e3, VerificationLimitState::Seismic);
    strengthen(&mut model, |data| data.faces = 0);
    let report = checked(&model);
    assert!(report.entries.iter().all(|entry| entry.kind != VerificationKind::MasonryResistance));
    let messages = report.not_verified.iter().map(|check| check.reason.message()).collect::<Vec<_>>();
    assert!(messages.iter().any(|message| message.contains("Parete") && message.contains("strati e facce del rinforzo FRCM")), "{messages:?}");
}

/// Reinforcements that no check reads are said by name, on what carries them; the bare checks stay.
#[test]
fn an_unread_reinforcement_is_named_on_its_element() {
    let said = |model: &AnalysisModel| {
        let report = checked(model);
        let unread = report.not_verified.iter().filter(|check| check.reason.message().contains("nessuna verifica ne tiene conto"));
        (report.entries.len(), unread.map(|check| (check.member, check.node, check.shell, check.reason.message())).collect::<Vec<_>>())
    };
    let bare = said(&wall(20.0e3, VerificationLimitState::Seismic));
    assert!(bare.1.is_empty());
    for kind in [MasonryWorkKind::ReinforcedPlaster, MasonryWorkKind::ShearConnectors, MasonryWorkKind::Injections, MasonryWorkKind::ReinforcedRepointing] {
        let mut model = wall(20.0e3, VerificationLimitState::Seismic);
        model.project.wall_reinforcement_types = vec![WallReinforcementData {
            name: "Intervento A".into(),
            works: vec![MasonryWork { kind, both_faces: true, coefficient: None }],
            ..Default::default()
        }];
        model.project.member_wall_reinforcements.insert(0, 0);
        let (entries, unread) = said(&model);
        assert_eq!(entries, bare.0);
        assert_eq!(
            unread,
            [(Some(0), None, None, "Parete: rinforzo «Intervento A» assegnato, nessuna verifica ne tiene conto senza la tipologia della muratura".to_string())]
        );
    }
    let mut model = wall(20.0e3, VerificationLimitState::Seismic);
    strengthen(&mut model, |_| ());
    assert!(said(&model).1.is_empty(), "the mortar is read");
    model.project.unchecked_works = vec![UncheckedWork { name: "Fasce".into(), nodes: vec![1], ..Default::default() }];
    let (_, unread) = said(&model);
    assert_eq!(unread, [(None, Some(1), None, "Testa: rinforzo «Fasce» assegnato, nessuna verifica ne tiene conto".to_string())]);
    // A service case asks no resistance.
    model.project.case_limit_states.insert(0, VerificationLimitState::Service);
    assert!(said(&model).1.is_empty());
}

#[test]
fn an_unread_reinforcement_of_a_slab_is_named_on_its_shell() {
    let mut model = wall(20.0e3, VerificationLimitState::Seismic);
    for (name, x, y) in [("A", 5.0, 0.0), ("B", 6.0, 0.0), ("C", 6.0, 1.0), ("D", 5.0, 1.0)] {
        model.nodes.push(Node { name: name.into(), position: V3::new(x, y, 0.0), support: Support::FIXED, springs: [0.0; 6], mass: [0.0; 6] });
    }
    model.shells.push(Shell { name: "Solaio".into(), nodes: vec![2, 3, 4, 5], thickness: 0.2, material: 0, foundation: None });
    model.project.unchecked_works = vec![UncheckedWork { name: "Soletta".into(), shells: vec![0], ..Default::default() }];
    let expected = "Solaio: rinforzo «Soletta» assegnato, nessuna verifica ne tiene conto";
    assert!(checked(&model).not_verified.iter().any(|check| check.shell == Some(0) && check.reason.message() == expected));
}

#[test]
fn a_code_silent_on_the_mesh_leaves_the_wall_not_verified() {
    let code = Irregular(Some(1.0));
    let bare = checked_by(&wall(20.0e3, VerificationLimitState::Seismic), &code);
    let mut model = wall(20.0e3, VerificationLimitState::Seismic);
    strengthen(&mut model, |_| ());
    let report = checked_by(&model, &code);
    for kind in [VerificationKind::MasonryResistance, VerificationKind::MasonryInPlane] {
        assert!(bare.entries.iter().any(|entry| entry.kind == kind), "{kind:?}: {:?}", bare.not_verified);
        assert!(report.entries.iter().all(|entry| entry.kind != kind), "{kind:?}");
    }
    assert!(silent(&report, VerificationKind::MasonryResistance, "debonding of reinforced mortar"), "{:?}", report.not_verified);
    assert!(silent(&report, VerificationKind::MasonryInPlane, "debonding of reinforced mortar"), "{:?}", report.not_verified);
}

/// The strengthened wall under an earthquake, with what `change` says of the forces across it.
fn pushed(across: WallAcross, change: impl Fn(&mut WallMesh)) -> AnalysisModel {
    let mut model = wall(0.0, VerificationLimitState::Seismic);
    strengthen(&mut model, |data| {
        (data.anchored, data.compression_along_joints, data.across) = (false, 2.5e6, across);
        change(data);
    });
    model
}

/// Utilization, demand and resistance of the row of `formula` at a station.
#[track_caller]
fn across(model: &AnalysisModel, code: &dyn NormPlugin, station: f64, formula: &str) -> Vec<[f64; 2]> {
    let report = checked_by(model, code);
    let of = |entry: &&bimopen_structure::VerificationEntry| {
        entry.kind == VerificationKind::MasonryAcross && (entry.station - station).abs() < 1.0e-9 && entry.formula.contains(formula)
    };
    let found: Vec<_> = report.entries.iter().filter(of).map(|entry| [entry.values[0].value, entry.values[1].value]).collect();
    assert!(!found.is_empty(), "{formula}: {:?}", report.not_verified);
    found
}

#[track_caller]
fn lacking(model: &AnalysisModel, datum: &str) {
    let report = checked(model);
    assert!(report.not_verified.iter().any(|check| check.kind == VerificationKind::MasonryAcross && check.reason.message().contains(datum)), "{datum}");
}

/// The hinge at half the height has 6.5712 kN·m as under polymer sheets. There one layer of 0.05 mm over 2 m at 1350 MPa pulls 135 kN:
/// x = 255/(0.85·2500·2·0.8) = 0.075 m, 41.100 kN·m against the bare 13.306, and with half of the difference 27.203. The joint compressed over 0.075 m has 0.065·5/2 = 0.1625 MPa,
/// the limit of the blocks.
#[test]
fn a_mesh_bends_across_the_wall_between_two_floors() {
    let held = WallAcross { ratio: 1.5, held_at_top: true, ..Default::default() };
    let [demand, resistance] = across(&pushed(held, |_| ()), &Ntc2018, 1.5, "flessione fuori piano")[0];
    close(demand, 6_571.2, 1.0e-4);
    close(resistance, 27_202.9, 1.0e-4);
    let [demand, resistance] = across(&pushed(held, |_| ()), &Ntc2018, 1.5, "taglio fuori piano")[0];
    close(demand, 5_551.8, 1.0e-4);
    close(resistance, 24.375e3, 1.0e-4);
    // Another code: 750 MPa and a quarter of the difference: 195 kN, x = 0.057353 m, 29.276 kN·m.
    let other = across(&pushed(held, |_| ()), &OtherMembers, 1.5, "flessione fuori piano")[0];
    close(other[1], 13_305.9 + (29_276.5 - 13_305.9) / 4.0, 1.0e-3);
    lacking(&pushed(WallAcross { ratio: 0.0, ..held }, |_| ()), "rapporto tra carichi orizzontali e verticali");
    lacking(&pushed(held, |data| data.layers = 3), "rinforzo uguale sulle due facce");
    lacking(&pushed(held, |data| (data.layers, data.faces) = (1, 1)), "rinforzo uguale sulle due facce");
}

/// 60 kN at 0.50 m: 20.777 kN·m there on 26.844; 0.30 m from the foot 6.8636 on 22.580, the mesh at 900 MPa for its end. Held past the ends,
/// this last section is not asked for.
#[test]
fn a_mesh_is_checked_where_it_ends() {
    let vault = WallAcross { ratio: 1.5, held_at_top: true, thrust: 60.0e3, thrust_height: 0.5, ..Default::default() };
    let foot = across(&pushed(vault, |_| ()), &Ntc2018, 0.0, "flessione fuori piano");
    assert_eq!(foot.len(), 2);
    for (found, expected) in foot.iter().zip([[20_777.2, 26_843.6], [6_863.6, 22_579.7]]) {
        close(found[0], expected[0], 1.0e-4);
        close(found[1], expected[1], 1.0e-4);
    }
    close(across(&pushed(vault, |_| ()), &Ntc2018, 3.0, "flessione fuori piano")[0][0], 6_532.5, 1.0e-4);
    assert_eq!(across(&pushed(vault, |data| data.anchored = true), &Ntc2018, 0.0, "flessione fuori piano").len(), 1);
}

/// A free top: a band of one layer, 200 mm, holds 5.9001 kN with 0.05·200·1350 = 13.5 kN, and at its ends, glued over 0.30 m, with 9.0; under 0.30 m
/// with nothing but its devices. A strip of a metre between walls 4 m apart: 0.66218·16/8 = 1.3244 kN·m on half of 14.731 and 1.3244 kN on 11.912.
#[test]
fn a_mesh_ties_a_free_top_and_bends_between_the_walls_across() {
    let band = WallStrips { layers: 1, width: 0.2, ..Default::default() };
    let free = WallAcross { ratio: 0.15, band, band_height: 2.8, band_beyond: 0.3, walls_thickness: 0.3, between_walls: 4.0, ..Default::default() };
    let model = pushed(free, |_| ());
    for (formula, expected) in [
        ("trazione della fascia", [5_900.1, 13.5e3]),
        ("distacco della fascia", [5_900.1, 9.0e3]),
        ("flessione della fascia di sommità", [1_324.4, 7_365.4]),
        ("taglio della fascia di sommità", [1_324.4, 11_911.8]),
    ] {
        let [demand, resistance] = across(&model, &Ntc2018, 0.0, formula)[0];
        close(demand, expected[0], 1.0e-4);
        close(resistance, expected[1], 1.0e-4);
    }
    let held = WallStrips { end_force: 7.0e3, ..band };
    let short = pushed(WallAcross { band_beyond: 0.2, band: held, ..free }, |_| ());
    close(across(&short, &Ntc2018, 0.0, "distacco della fascia")[0][1], 7.0e3, 1.0e-9);
    lacking(&model, "raggio di arrotondamento");
    lacking(&model, "resistenza dei muri ortogonali tirati");
    lacking(&pushed(free, |data| data.compression_along_joints = 0.0), "lungo i giunti");
}

/// Four layers in the joints of the top 200 mm, no mesh on the faces. The 33.0406 kN·m that the wall lacks are held at 2.90 m: 5.6967 kN at each end
/// on 4·0.05·250·1350 = 67.5 kN. Between walls 4 m apart 5.6967·4/4 on half of 2.6604 kN·m: the masonry, 1.25 MPa along its joints, crushes with
/// (t − x)/x = √(170/70), x = 97.718 mm, and 0.0977·0.20·150 kPa = 2.9315 kN in shear.
#[test]
fn an_edge_beam_with_mesh_in_its_joints_holds_a_free_top() {
    let across_it = WallAcross { ratio: 0.15, between_walls: 4.0, ..Default::default() };
    let beam = WallEdgeBeam { layers: 4, height: 0.2, overlap: 0.4, pinned: true };
    let model = |across, edge_beam| pushed(across, move |data| (data.layers, data.faces, data.edge_beam) = (0, 0, edge_beam));
    for (formula, expected) in [
        ("FRCM: trazione", [5_696.7, 67.5e3]),
        ("sovrapposizione", [0.30, 0.40]),
        ("FRCM: flessione", [5_696.7, 1_330.2]),
        ("FRCM: taglio", [5_696.7, 2_931.5]),
    ] {
        let [demand, resistance] = across(&model(across_it, beam), &Ntc2018, 0.0, formula)[0];
        close(demand, expected[0], 1.0e-4);
        close(resistance, expected[1], 1.0e-4);
    }
    close(across(&model(across_it, beam), &OtherMembers, 0.0, "sovrapposizione")[0][0], 0.50, 1.0e-9);
    lacking(&model(across_it, WallEdgeBeam { pinned: false, ..beam }), "imperniature verticali");
    lacking(&model(across_it, WallEdgeBeam { overlap: 0.0, ..beam }), "sovrapposizione del tessuto");
    lacking(&model(across_it, WallEdgeBeam { height: 0.0, ..beam }), "altezza del cordolo");
    lacking(&model(WallAcross { between_walls: 0.0, ..across_it }, beam), "distanza tra i muri ortogonali");
    lacking(&model(WallAcross { ratio: 0.0, ..across_it }, beam), "rapporto tra carichi");
}

/// The wall as the beam of 3 m between two openings, 2 m high, 1.25 MPa along its joints.
fn spandrel(shear: f64, limit_state: VerificationLimitState, change: impl Fn(&mut WallMesh)) -> AnalysisModel {
    let mut model = wall(shear, limit_state);
    strengthen(&mut model, |data| {
        data.compression_along_joints = 2.5e6;
        change(data);
    });
    model.member_verification.entry(0).or_default().masonry_coupling = true;
    model
}

#[track_caller]
fn coupling<'a>(report: &'a bimopen_structure::VerificationReport, formula: &str) -> &'a bimopen_structure::VerificationEntry {
    let found = report.entries.iter().find(|entry| entry.kind == VerificationKind::MasonryCoupling && entry.formula.contains(formula));
    found.unwrap_or_else(|| panic!("{formula}: {:?}", report.not_verified))
}

/// At the ends 900 MPa: 212.5·x − 45·(2 − x) = 120 kN, x = 0.815534 m, M = 173.301·(1 − 0.4·x) + 53.301·(x + ⅔·(2 − x) − 1) = 149.024 kN·m, with
/// 60 on it; the shear is within 75 + 108 = 183 kN and 2·149.024/3 = 99.350.
#[test]
fn a_mesh_on_a_spandrel_works_with_the_masonry_along_its_joints() {
    let seismic = VerificationLimitState::Seismic;
    let report = checked(&spandrel(20.0e3, seismic, |_| ()));
    let ends = coupling(&report, "trave di accoppiamento");
    close(ends.utilization, 60.0 / 149.024, 1.0e-4);
    close(ends.values[0].value, 99.350e3, 1.0e-4);
    assert!(report.entries.iter().all(|entry| entry.kind != VerificationKind::MasonryAcross));
    let open = checked(&spandrel(20.0e3, seismic, |data| data.compression_along_joints = 0.0));
    assert!(open.not_verified.iter().any(|check| check.kind == VerificationKind::MasonryCoupling && check.reason.message().contains("lungo i giunti")));
}

/// Away from the ends 1350 MPa, no axial force: 212.5·x = 67.5·(2 − x), x = 0.482143 m, M = 102.455·(0.6·x + ⅔·(2 − x)) = 133.314 kN·m, and a
/// pull of 0.2·1350 = 270 kN. 6.4562 kN·m and 15 kN take 0.048429 and 0.055556.
#[test]
fn a_mesh_over_an_opening_holds_what_the_engineer_says() {
    let over = |moment, pull| spandrel(0.0, VerificationLimitState::Ultimate, |data| data.hanging = WallHanging { moment, pull });
    let report = checked(&over(6_456.2, 15.0e3));
    close(coupling(&report, "muratura sospesa").utilization, 0.048429, 1.0e-4);
    close(coupling(&report, "carichi sovrastanti").utilization, 0.103985, 1.0e-4);
    // Another code: 750 MPa.
    let other = checked_by(&over(6_456.2, 15.0e3), &OtherMembers);
    close(coupling(&other, "carichi sovrastanti").values[1].value, 150.0e3, 1.0e-9);
    for (moment, pull, datum) in [(0.0, 15.0e3, "momento di progetto della muratura sospesa"), (6_456.2, 0.0, "trazione di progetto dei carichi")] {
        assert!(checked(&over(moment, pull)).not_verified.iter().any(|check| check.reason.message().contains(datum)));
    }
}

/// The wall as the first 3 m of a vault, its foot at the springing, with a layer at the intrados and the centre 2.00 m on that side: 120 kN and
/// 6 kN at the head, 18 kN·m at the springing. `turned` has the same thickness along the other side of the section.
fn vault(limit_state: VerificationLimitState, turned: bool, change: impl Fn(&mut WallMesh)) -> AnalysisModel {
    let mut model = wall(0.0, limit_state);
    let push = V3::new(if turned { 0.0 } else { 6.0e3 }, if turned { 6.0e3 } else { 0.0 }, -120.0e3);
    model.node_loads[0].force = push;
    if turned {
        model.sections[0] = Section::rectangular("Volta", 2.0, 0.25);
    }
    let centre = Some(if turned { V3::new(0.0, -2.0, 0.0) } else { V3::new(-2.0, 0.0, 0.0) });
    strengthen(&mut model, |data| {
        (data.layers, data.faces) = (1, 1);
        data.vault = Some(WallVault { centre, face: Some(VaultFace::Intrados), support_tension: 0.3e6, ..Default::default() });
        change(data);
    });
    model
}

fn with(change: impl Fn(&mut WallVault)) -> impl Fn(&mut WallMesh) {
    move |data| change(data.vault.as_mut().expect("vault"))
}

/// The mesh at 900 MPa pulls 90 kN: x = 210/(0.85·2500·2·0.8) = 0.061765 m, 32.312 kN·m on 13.306 of the bare section, half of the difference:
/// 22.809; x·2·162.5 kPa = 20.074 kN in shear. As the mortar cracks 3000/1.8 MPa on 0.05 mm pull 44.444 kPa at a radius of 1.875 m, on 300/1.5.
/// 18 kN·m ask 21.410 kN of the mesh, and 27.683 kN more for each metre: σr = 5.7094, τr = 13.842, together 16.988 kPa.
#[test]
fn a_mesh_at_the_intrados_holds_a_vault() {
    let seismic = VerificationLimitState::Seismic;
    for turned in [false, true] {
        let model = vault(seismic, turned, |_| ());
        for (formula, expected) in [
            ("flessione con sforzo normale", [18.0e3, 22_808.8]),
            ("taglio sulla parte compressa", [6.0e3, 20_073.5]),
            ("fessurazione della matrice", [44_444.4, 200.0e3]),
            ("distacco sotto i carichi", [16_987.7, 200.0e3]),
        ] {
            let [demand, resistance] = across(&model, &Ntc2018, 0.0, formula)[0];
            close(demand, expected[0], 1.0e-4);
            close(resistance, expected[1], 1.0e-4);
        }
        let report = checked(&model);
        assert!(report.entries.iter().all(|entry| entry.kind != VerificationKind::MasonryFlexural), "the check of a wall between two floors");
        assert!(report.not_verified.is_empty(), "{:?}", report.not_verified);
    }
    // Out of an earthquake half of the bare moment at most is added.
    let still = vault(VerificationLimitState::Ultimate, false, with(|_| ()));
    close(across(&still, &Ntc2018, 0.0, "flessione")[0][1], 1.5 * 13_305.9, 1.0e-4);
    // Another code: 750 MPa and a quarter, x = 195/3400 m, 19.901 + 9.375 = 29.276 kN·m; 3000/2.5 MPa on 300/2.
    let other = across(&vault(seismic, false, |_| ()), &OtherMembers, 0.0, "flessione")[0][1];
    close(other, 13_305.9 + (29_276.5 - 13_305.9) / 4.0, 1.0e-4);
    let cracked = across(&vault(seismic, false, |_| ()), &OtherMembers, 0.0, "fessurazione")[0];
    close(cracked[0], 32.0e3, 1.0e-9);
    close(cracked[1], 150.0e3, 1.0e-9);
}

/// Strips of 200 mm each 500: 36 kN, x = 156/3400 m and 21.137 kN·m, 17.221 with half of the difference; the pull is on 0.80 m of width.
/// At the extrados the mesh is on the compressed face: 13.306 kN·m, and no bond to check; with the centre on the other side it is pulled and the
/// curve presses it: τr alone.
#[test]
fn the_mesh_of_a_vault_works_on_the_face_that_opens() {
    let seismic = VerificationLimitState::Seismic;
    let strips = vault(seismic, false, with(|vault| (vault.strip_width, vault.strip_spacing) = (0.2, 0.5)));
    close(across(&strips, &Ntc2018, 0.0, "flessione")[0][1], 17_221.4, 1.0e-4);
    close(across(&strips, &Ntc2018, 0.0, "fessurazione")[0][0], 44_444.4, 1.0e-4);
    lacking(&vault(seismic, false, with(|vault| (vault.strip_width, vault.strip_spacing) = (0.2, 0.96))), "CNR-DT 215/2018 (4.21)");

    let closed = vault(seismic, false, with(|vault| vault.face = Some(VaultFace::Extrados)));
    close(across(&closed, &Ntc2018, 0.0, "flessione")[0][1], 13_305.9, 1.0e-4);
    assert!(checked(&closed).entries.iter().all(|entry| !entry.formula.contains("distacco")));

    let other_side = with(|vault| (vault.centre, vault.face) = (Some(V3::new(2.0, 0.0, 0.0)), Some(VaultFace::Extrados)));
    close(across(&vault(seismic, false, other_side), &Ntc2018, 0.0, "sotto i carichi")[0][0], 13_841.7, 1.0e-4);
}

#[test]
fn what_a_vault_lacks_is_said_by_name() {
    let seismic = VerificationLimitState::Seismic;
    let open = |datum, change: fn(&mut WallVault)| lacking(&vault(seismic, false, with(change)), datum);
    open("centro di curvatura", |vault| vault.centre = None);
    open("faccia della volta", |vault| vault.face = None);
    open("resistenza a trazione minima", |vault| vault.support_tension = 0.0);
    open("larghezza e passo", |vault| vault.strip_width = 0.2);
    lacking(&vault(seismic, false, |data| data.anchored = false), "ancoraggio della rete oltre gli estremi");
}

/// The centre of the curve goes with the vault: turned by 90° and moved, or copied elsewhere, it has the same results.
#[test]
fn the_centre_of_a_vault_moves_with_it() {
    let model = vault(VerificationLimitState::Seismic, false, |_| ());
    let whole = |model: &AnalysisModel, member: usize| {
        let found: Vec<_> =
            checked(model).entries.into_iter().filter(|entry| entry.kind == VerificationKind::MasonryAcross && entry.member == member).collect();
        found.iter().map(|entry| entry.utilization).collect::<Vec<_>>()
    };
    let same = |found: Vec<f64>| {
        let expected = whole(&model, 0);
        assert_eq!(found.len(), expected.len());
        found.iter().zip(expected).for_each(|(found, expected)| close(*found, expected, 1.0e-6));
    };
    let mut turned = model.clone();
    let turn = GeometryTransform::rotation(V3::ZERO, V3::new(0.0, 0.0, 1.0), std::f64::consts::FRAC_PI_2).expect("turn");
    transform_model(&mut turned, TransformScope::All, turn.then_translate(V3::new(7.0, 0.0, 0.0))).expect("turned");
    same(whole(&turned, 0));
    let mut copied = model.clone();
    duplicate_model(&mut copied, GeometryTransform::translation(V3::new(7.0, 0.0, 0.0))).expect("copied");
    same(whole(&copied, 0));
    same(whole(&copied, 1));
}

/// With a confidence factor of 1.25 the masonry along its joints has 1/1.25 = 0.8 MPa and it is the masonry that gives way, at 3.5 ‰ with the
/// mesh of 200 GPa at 3.5·(2 − x)/x: 170·x − 35·(2 − x)²/x = 120 kN, x = 0.946967 m, M = 160.984·(1 − 0.4·x) + 40.984·(x + ⅔·(2 − x) − 1) =
/// 126.602 kN·m.
#[test]
fn the_confidence_factor_is_of_the_masonry_and_not_of_the_mesh() {
    let existing = |mut model: AnalysisModel| {
        model.project.existing_building.enabled = true;
        model.project.existing_building.confidence_factor = 1.25;
        checked(&model)
    };
    let seismic = VerificationLimitState::Seismic;
    close(coupling(&existing(spandrel(20.0e3, seismic, |_| ())), "trave di accoppiamento").utilization, 60.0 / 126.602, 1.0e-4);
}
