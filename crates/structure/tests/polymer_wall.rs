// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Polymer sheets given to a masonry wall of the model, CNR-DT 200 R1/2013 §5.4.1.2, by hand.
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
    AnalysisModel, Material, MaterialData, MaterialKind, VerificationKind, VerificationLimitState, WallAcross, WallComposite, WallLintel, WallPolymer,
    WallReinforcementData, WallStrips,
};
use bimopen_structure_norm_api::{FrpSupportKind, NormPlugin};
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::close;
use masonry_wall::{checked, checked_by, material, resistances, resistances_at, silent, wall};

/// One layer 200 × 0.165 mm at 0.60 m on each face, Ef = 230 GPa; bricks of 20 MPa, 250 mm wide, joints at 65 mm.
/// kb = √((3 − 4/9)/(1 + 4/9)) = 1.3301 and ΓFd = 1.3301·0.031·√(20·2) = 0.26077 N/mm: ffdd = 0.85·√(2·230000·0.26077/0.165)/1.2 = 603.97 MPa,
/// beyond the least length of 150 mm. The devices at the ends hold 20 kN, 606.06 MPa.
const UPRIGHT: WallStrips = WallStrips { layers: 1, width: 0.2, spacing: 0.6, block_across: 0.25, joint_spacing: Some(0.065), end_force: 20.0e3, beyond: 0.0 };
/// At 0.40 m; the rows are 65 mm and the joints 250 apart. kb = 1.1309, ΓFd = 0.22173: ffdd = 655.27 MPa.
const LEVEL: WallStrips = WallStrips { layers: 1, width: 0.2, spacing: 0.4, block_across: 0.065, joint_spacing: Some(0.25), end_force: 0.0, beyond: 0.0 };

fn glued(shear: f64, limit_state: VerificationLimitState, change: impl Fn(&mut WallPolymer)) -> AnalysisModel {
    let mut model = wall(shear, limit_state);
    let fibre = MaterialData { kind: MaterialKind::Fibre, fibre_thickness: 0.165e-3, ..material::data() };
    model.materials.push(Material { name: "Fibre".into(), ..model.materials[0].clone() });
    model.project.material_data.insert(2, fibre);
    model.project.material_data.get_mut(&0).expect("masonry").masonry_block_strength = Some(10.0e6);
    let mut polymer = WallPolymer {
        material: 2,
        both_faces: true,
        upright: UPRIGHT,
        load_factor: 1.5,
        block: Some(FrpSupportKind::Brick),
        block_compression: 20.0e6,
        ..Default::default()
    };
    change(&mut polymer);
    model.project.wall_reinforcement_types = vec![WallReinforcementData { composite: Some(WallComposite::Sheets(polymer)), ..Default::default() }];
    model.project.member_wall_reinforcements.insert(0, 0);
    model
}

const SEISMIC: VerificationLimitState = VerificationLimitState::Seismic;

#[track_caller]
fn left_open(model: &AnalysisModel, reason: &str) {
    let report = checked(model);
    assert!(report.entries.iter().all(|entry| entry.kind != VerificationKind::MasonryResistance));
    let messages: Vec<_> = report.not_verified.iter().map(|check| check.reason.message()).collect();
    assert!(messages.iter().any(|message| message.contains(reason)), "{messages:?}");
}

/// At the foot the strain is 606.06/230000 = 2.6350 ‰: 425·x − ΣT = 120 kN for x = 0.43816 m, C = 186.217 kN and M = 192.141 kN·m.
/// At half the height it is 1.5·603.97/230000 = 3.9389 ‰: x = 0.50659 m and 229.490 kN·m. Not held at the foot, nothing is added there.
#[test]
fn upright_sheets_carry_bending_where_something_holds_them() {
    let report = checked(&glued(20.0e3, SEISMIC, |_| ()));
    close(resistances_at(&report, 0.0)[1], 192_141.3, 1.0e-4);
    close(resistances_at(&report, 1.5)[1], 229_490.2, 1.0e-4);
    let free = checked(&glued(20.0e3, SEISMIC, |polymer| polymer.upright.end_force = 0.0));
    close(resistances_at(&free, 0.0)[1], 106_447.06, 1.0e-6);
    close(resistances_at(&free, 1.5)[1], 229_490.2, 1.0e-4);
    // Out of an earthquake half of the bare resistance at most is added.
    close(resistances(&glued(20.0e3, VerificationLimitState::Ultimate, |_| ()))[1], 1.5 * 106_447.06, 1.0e-6);
}

/// Under 60 kN·m the masonry alone has 1.5 m compressed: (1.5·0.25·300 + 0.4·120)/2 = 80.25 kN. Under 180 its resultant is out of the wall, and
/// with the 2.2331 ‰ that the moment asks x = 0.41590 m with 1.7 MPa, 0.65 of friction at the cap of the blocks: 0.41590·0.25·650/2 = 33.792 kN.
#[test]
fn upright_sheets_alone_leave_more_masonry_compressed() {
    close(resistances(&glued(20.0e3, SEISMIC, |_| ()))[0], 80.25e3, 1.0e-6);
    close(resistances(&glued(60.0e3, SEISMIC, |_| ()))[0], 33_792.0, 1.0e-4);
    let free = resistances(&glued(60.0e3, SEISMIC, |polymer| polymer.upright.end_force = 0.0));
    assert_eq!(free[0], 0.0);
}

/// d = 1.90 m, ε = 1.5·655.27/230000 = 4.2735 ‰: 0.6·1.9·230e6·4.2735e-3·2·0.165e-3·0.5/1.2 = 154.07 kN, 88.952 with φ = 30°, on 80.25; within
/// 0.3·1.25·0.25·1.9 = 178.125 kN. Under 150 kN·m the tie has (192.141 − 150)/(0.3·1.9) = 73.932 kN, on 0.36107·0.25·650/2 = 29.337.
#[test]
fn level_strips_make_a_truss_with_the_upright_ones() {
    let truss = |shear, change: fn(&mut WallPolymer)| {
        glued(shear, SEISMIC, |polymer| {
            (polymer.level, polymer.joint_friction_angle) = (LEVEL, 30.0_f64.to_radians());
            change(polymer);
        })
    };
    close(resistances(&truss(20.0e3, |_| ()))[0], 80.25e3 + 88_952.0, 1.0e-4);
    close(resistances(&truss(50.0e3, |_| ()))[0], 29_337.0 + 73_932.0, 1.0e-4);
    // From 45° the joints take nothing away, and the struts crush first; with 4 MPa along the joints they do not.
    close(resistances(&truss(20.0e3, |polymer| polymer.joint_friction_angle = 1.0))[0], 178.125e3, 1.0e-6);
    let hard = truss(20.0e3, |polymer| (polymer.joint_friction_angle, polymer.compression_along_joints) = (1.0, 4.0e6));
    close(resistances(&hard)[0], 80.25e3 + 154.07e3, 1.0e-4);
    // Not held at the foot, the upright strips close no truss there.
    close(resistances(&truss(20.0e3, |polymer| polymer.upright.end_force = 0.0))[0], 80.25e3, 1.0e-6);
    left_open(&truss(20.0e3, |polymer| polymer.joint_friction_angle = 0.0), "angolo d'attrito dei giunti");
    left_open(&truss(20.0e3, |polymer| polymer.upright.layers = 0), "strisce verticali che chiudono il traliccio");
}

/// tan α = 3/2: ffdd/(Ef·sin α·cos α) = 5.690 ‰ over 5: 80.25 + 0.005·0.83205·0.30769·230e6·66e-6 = 99.682 kN; bending is that of the masonry.
#[test]
fn a_pair_of_diagonals_resists_with_the_drift_of_the_masonry() {
    let crossed = |ties| {
        glued(20.0e3, SEISMIC, |polymer| {
            polymer.diagonal = polymer.upright;
            (polymer.upright.layers, polymer.floor_ties) = (0, ties);
        })
    };
    let [shear, moment] = resistances(&crossed(true));
    close(shear, 99_681.6, 1.0e-5);
    close(moment, 106_447.06, 1.0e-6);
    left_open(&crossed(false), "cordoli o catene ai piani");
}

/// pf ≤ 3·0.25 + 0.2 = 0.95 m.
#[test]
fn what_the_sheets_lack_is_said_by_name() {
    let lacking = |reason, change: fn(&mut WallPolymer)| left_open(&glued(20.0e3, SEISMIC, change), reason);
    lacking("materiale delle fibre sulla parete", |polymer| polymer.material = 1);
    lacking("tipo di blocco della muratura", |polymer| polymer.block = None);
    lacking("resistenza media dei blocchi", |polymer| polymer.block_compression = 0.0);
    lacking("coefficiente del distacco intermedio", |polymer| polymer.load_factor = 0.0);
    lacking("rinforzo uguale sulle due facce", |polymer| polymer.both_faces = false);
    lacking("strisce di rinforzo della parete", |polymer| polymer.upright.layers = 0);
    lacking("dimensione dei blocchi attraverso le strisce", |polymer| polymer.upright.block_across = 0.0);
    lacking("larghezza e passo delle strisce", |polymer| polymer.upright.spacing = 0.1);
    lacking("CNR-DT 200 R1/2013 (5.18)", |polymer| polymer.upright.spacing = 0.96);
}

/// The wall as the beam of 3 m between two openings, 2 m high, its strips along the axis and 0.30 m past its ends.
fn spandrel(limit_state: VerificationLimitState, change: impl Fn(&mut WallPolymer)) -> AnalysisModel {
    let mut model = glued(20.0e3, limit_state, |polymer| {
        (polymer.upright.end_force, polymer.upright.beyond) = (0.0, 0.3);
        change(polymer);
    });
    model.member_verification.entry(0).or_default().masonry_coupling = true;
    model
}

fn coupling<'a>(report: &'a bimopen_structure::VerificationReport, formula: &str) -> &'a bimopen_structure::VerificationEntry {
    let found = report.entries.iter().find(|entry| entry.kind == VerificationKind::MasonryCoupling && entry.formula.contains(formula));
    found.unwrap_or_else(|| panic!("{formula}: {:?}", report.not_verified))
}

/// Along the joints fmd = 1.25 MPa: with 120 kN and 3.9389 ‰, x = 0.91919 m and M = 179.034 kN·m at the ends, 60 kN·m on it. The shear is within
/// Vt = 2·0.25·150 = 75 kN and 2·179.034/3 = 119.36; past the piers nothing glued, 106.447 kN·m of the bare masonry.
#[test]
fn the_sheets_along_a_spandrel_carry_its_bending() {
    let report = checked(&spandrel(SEISMIC, |_| ()));
    close(resistances_at(&report, 0.0)[1], 179_034.4, 1.0e-3);
    let ends = coupling(&report, "trave di accoppiamento");
    close(ends.utilization, 60.0 / 179.034, 1.0e-3);
    close(ends.values[0].value, 75.0e3, 1.0e-6);
    close(coupling(&checked(&spandrel(SEISMIC, |polymer| polymer.upright.beyond = 0.0)), "trave di accoppiamento").utilization, 60.0 / 106.447, 1.0e-3);
    let across = checked(&spandrel(SEISMIC, |polymer| (polymer.level, polymer.joint_friction_angle) = (LEVEL, 1.0)));
    assert!(coupling(&across, "trave di accoppiamento").values[0].value > 75.0e3);
    assert!(report.not_verified.iter().all(|check| !check.reason.message().contains("nessuna verifica ne tiene conto")));
}

#[track_caller]
fn across(model: &AnalysisModel, formula: &str) -> f64 {
    let report = checked(model);
    let entry = report.entries.iter().find(|entry| {
        entry.kind == VerificationKind::MasonryAcross
            && entry.formula.contains(formula)
            && [0.0, 1.5].iter().any(|station| (entry.station - station).abs() < 1.0e-9)
    });
    entry.unwrap_or_else(|| panic!("{formula}: {:?}", report.not_verified)).utilization
}

/// W = 26.487 kN and αs = 1.5; at half the height (5.14) gives 14.3134 kN and (5.15) 21.4702 − 14.8989 = 6.5712 kN·m. The four strips of a face
/// pull 119.586 kN: x = 239.586/3400 = 0.070467 m and MRd = 239.586·(0.125 − 0.028187) + 119.586·0.125 = 38.143 kN·m.
/// V = 19.8653 − 14.3134 = 5.5518 kN over 0.070467·2·650/2 = 45.803.
#[test]
fn a_wall_between_two_floors_bends_across_with_its_upright_sheets() {
    let held = |ratio| glued(0.0, SEISMIC, |polymer| polymer.across = WallAcross { ratio, held_at_top: true, ..Default::default() });
    close(across(&held(1.5), "flessione fuori piano"), 6.5712 / 38.143, 1.0e-3);
    close(across(&held(1.5), "taglio fuori piano"), 5.5518 / 45.803, 1.0e-3);
    // With little push the wall stands by its load.
    assert_eq!(across(&held(0.1), "flessione fuori piano"), 0.0);
    let report = checked(&held(0.0));
    assert!(report.not_verified.iter().any(|check| check.reason.message().contains("rapporto tra carichi orizzontali e verticali")));
}

/// 2 mm of mortar of 3 GPa: Eh·th = 230000·0.165 + 3000·2 = 43950 N/mm, bh = 204 mm on 454, kb = 1.32660 and ΓFd = 0.26010:
/// at half the height the strain is 1.5·0.85·√(2·0.26010/43950)/1.2 = 3.6554 ‰, x = 0.49220 m and M = 221.620 kN·m, not 229.490.
#[test]
fn a_levelling_mortar_comes_off_with_the_sheet() {
    let half = |thickness, modulus, code: &dyn NormPlugin| {
        let model = glued(20.0e3, SEISMIC, |polymer| {
            (polymer.levelling_thickness, polymer.levelling_modulus, polymer.upright.spacing) = (thickness, modulus, 0.5);
        });
        resistances_at(&checked_by(&model, code), 1.5)[1]
    };
    let model = glued(20.0e3, SEISMIC, |polymer| (polymer.levelling_thickness, polymer.levelling_modulus) = (2.0e-3, 3.0e9));
    close(resistances_at(&checked(&model), 1.5)[1], 221.620e3, 1.0e-3);
    assert!(half(2.0e-3, 3.0e9, &Ntc2018) < half(0.0, 0.0, &Ntc2018));
    // Another code leaves the mortar out.
    close(half(2.0e-3, 3.0e9, &other_code::OtherMembers), half(0.0, 0.0, &other_code::OtherMembers), 1.0e-12);
    left_open(&glued(20.0e3, SEISMIC, |polymer| polymer.levelling_thickness = 2.0e-3), "strato di regolarizzazione");
}

/// 1.3·17.658·0.25 = 5.7389 kN/m² and L = 3 m: M = 5.7389·27/24 = 6.4562 kN·m on 137.509, without axial force. 20 kN/m with an arm of 1.50 m pull
/// 20·9/(8·1.5) = 15 kN on 4·2·33·905.96 = 239.17: 0.046951 and 0.10967.
#[test]
fn the_sheets_over_an_opening_hold_the_masonry_and_the_load_above() {
    let over = |load, arm| spandrel(VerificationLimitState::Ultimate, |polymer| polymer.lintel = WallLintel { load, arm });
    let report = checked(&over(20.0e3, 1.5));
    close(coupling(&report, "muratura sospesa").utilization, 0.046951, 1.0e-3);
    close(coupling(&report, "carichi sovrastanti").utilization, 0.10967, 1.0e-3);
    // Another code: γ = 1.5, w·L³/12 and q·L²/(10·h*).
    let other = checked_by(&over(20.0e3, 1.5), &other_code::OtherMembers);
    close(coupling(&other, "muratura sospesa").values[0].value, 1.5 * 17_658.0 * 0.25 * 27.0 / 12.0, 1.0e-6);
    close(coupling(&other, "carichi sovrastanti").values[0].value, 12.0e3, 1.0e-6);
    for (load, arm, reason) in [(0.0, 1.5, "carico di progetto sull'architrave"), (20.0e3, 2.5, "braccio interno dell'architrave")] {
        assert!(checked(&over(load, arm)).not_verified.iter().any(|check| check.reason.message().contains(reason)));
    }
}

/// 3 kN at 1.00 m from the foot, told in the row of the foot: Pi = 8.829 and Ps = 17.658 kN, N = 120 − 8.829 = 111.171, and (5.14) with Qd gives
/// [1·(2·3 + 1.5·8.829) + 1.5·17.658·4 − 0.25·120]/6 = 15.8653 kN. M = 15.8653·2 − 1.5·17.658·1 = 5.2435 kN·m over
/// 230.757·(0.125 − 0.027148) + 14.9483 = 37.528; V = 26.487 + 3 − 15.8653 = 13.6217 kN over 0.067870·2·650/2 = 44.115.
/// At half the height the push is above: Hc = 14.3134 + 1 and M = 6.5712 + 1.5.
#[test]
fn a_vault_pushes_a_wall_between_its_floors() {
    let pushed = |thrust, thrust_height| {
        glued(0.0, SEISMIC, |polymer| polymer.across = WallAcross { ratio: 1.5, held_at_top: true, thrust, thrust_height, ..Default::default() })
    };
    close(across(&pushed(3.0e3, 1.0), "flessione fuori piano"), 5.2435 / 37.528, 1.0e-3);
    close(across(&pushed(3.0e3, 1.0), "taglio fuori piano"), 13.6217 / 44.115, 1.0e-3);
    let report = checked(&pushed(3.0e3, 1.0));
    let half = report.entries.iter().find(|entry| entry.kind == VerificationKind::MasonryAcross && (entry.station - 1.5).abs() < 1.0e-9);
    close(half.expect("half").utilization, 8.0712 / 38.143, 1.0e-3);
    for wrong in [0.0, 3.0] {
        assert!(checked(&pushed(3.0e3, wrong)).not_verified.iter().any(|check| check.reason.message().contains("spinta orizzontale")));
    }
}

/// αs = 0.15, N = 93.513 kN at the top and the band at 2.80 m: 0.15·(26.487·1.5 + 93.513·3) − 120·0.125 = 33.040 kN·m over 5.60 m are 5.9001 kN
/// for each side. The band tears at 33·1.5·655.27 = 32.436 kN and comes off 100 mm of the walls across at 33·655.27·8/9 = 19.221.
/// A wedge weighs 17.658·0.30·0.10714·1.5 = 0.85137 kN: 48.551 kN·m over 15.487.
#[test]
fn a_band_ties_a_free_top_to_the_walls_across() {
    let free = |change: fn(&mut WallAcross)| {
        let band = WallStrips { spacing: 0.0, ..LEVEL };
        let mut across = WallAcross { ratio: 0.15, walls_thickness: 0.3, band, band_height: 2.8, band_beyond: 0.1, ..Default::default() };
        change(&mut across);
        glued(0.0, SEISMIC, move |polymer| polymer.across = across)
    };
    close(across(&free(|_| ()), "trazione della fascia"), 5.9001 / 32.436, 1.0e-3);
    close(across(&free(|_| ()), "distacco della fascia"), 5.9001 / 19.221, 1.0e-3);
    close(across(&free(|_| ()), "cuneo"), 48.551 / 15.487, 1.0e-3);
    let rows = |model: &AnalysisModel| checked(model).entries.iter().filter(|entry| entry.kind == VerificationKind::MasonryAcross).count();
    assert_eq!([rows(&free(|_| ())), rows(&free(|across| across.ring = true)), rows(&free(|across| across.band_beyond = 0.0))], [3, 1, 1]);
    let lacking = |reason: &str, model: &AnalysisModel| assert!(checked(model).not_verified.iter().any(|check| check.reason.message().contains(reason)));
    lacking("lunghezza della fascia sui muri ortogonali", &free(|across| across.band_beyond = 0.0));
    lacking("fascia in sommità della parete", &free(|across| across.band.layers = 0));
}

/// 20 mm at least; 30 for another code.
#[test]
fn the_corners_under_the_band_are_rounded() {
    let model = |band_radius| {
        let band = WallStrips { spacing: 0.0, ..LEVEL };
        let across = WallAcross { ratio: 0.15, band, band_height: 2.8, ring: true, band_radius, ..Default::default() };
        glued(0.0, SEISMIC, move |polymer| polymer.across = across)
    };
    close(across(&model(0.025), "raggio degli spigoli"), 20.0 / 25.0, 1.0e-3);
    let satisfied = |radius, code: &dyn NormPlugin| {
        let report = checked_by(&model(radius), code);
        report.entries.iter().find(|entry| entry.formula.contains("raggio degli spigoli")).expect("radius").satisfied
    };
    assert_eq!([satisfied(0.02, &Ntc2018), satisfied(0.015, &Ntc2018), satisfied(0.02, &other_code::OtherMembers)], [true, false, false]);
    assert!(checked(&model(0.0)).not_verified.iter().any(|check| check.reason.message().contains("raggio di arrotondamento")));
}

/// q = 0.15·26.487/6 on 1.50 m of height is 0.99326 kN/m: over 4.00 m 1.9865 kN·m and 1.9865 kN. The strips pull 121.63 kN on 1.0625 MPa:
/// x = 0.095399 m, MRd = 121.63·(0.25 − 0.038160) = 25.767 kN·m, VRd = 0.095399·1.5·150 = 21.465 kN.
#[test]
fn the_strip_at_a_free_top_spans_between_the_walls_across() {
    let model = |between_walls| {
        glued(0.0, SEISMIC, |polymer| {
            (polymer.level, polymer.joint_friction_angle, polymer.across) = (LEVEL, 1.0, WallAcross { ratio: 0.15, between_walls, ..Default::default() })
        })
    };
    close(across(&model(4.0), "flessione della fascia di sommità"), 1.9865 / 25.767, 1.0e-3);
    close(across(&model(4.0), "taglio della fascia di sommità"), 1.9865 / 21.465, 1.0e-3);
    let said = |model: &AnalysisModel, reason: &str| checked(model).not_verified.iter().any(|check| check.reason.message().contains(reason));
    assert!(said(&model(4.0), "resistenza dei muri ortogonali tirati dal pannello") && said(&model(0.0), "distanza tra i muri ortogonali"));
}

/// Each wall across has the 1.9865 kN of the end of the strip.
#[test]
fn the_walls_across_bear_the_pull_of_the_strip_at_the_top() {
    let model = glued(0.0, SEISMIC, |polymer| {
        let across = WallAcross { ratio: 0.15, between_walls: 4.0, junction_resistance: 5.0e3, ..Default::default() };
        (polymer.level, polymer.joint_friction_angle, polymer.across) = (LEVEL, 1.0, across);
    });
    close(across(&model, "muri ortogonali tirati dalla fascia"), 1.9865 / 5.0, 1.0e-3);
    assert!(checked(&model).not_verified.iter().all(|check| !check.reason.message().contains("muri ortogonali")));
}

/// The moment over 1.25, and strips at 2·0.25 m at most.
#[test]
fn another_code_has_its_own_rules_for_the_sheets() {
    let moment = |spacing| {
        let model = glued(20.0e3, SEISMIC, |polymer| polymer.upright.spacing = spacing);
        let bent = |code: &dyn NormPlugin| {
            let report = checked_by(&model, code);
            let entry = report.entries.iter().find(|entry| entry.kind == VerificationKind::MasonryInPlane && entry.station == 0.0);
            entry.map(|entry| entry.values.iter().find(|value| value.label.starts_with("M ")).expect("moment").value)
        };
        [bent(&Ntc2018), bent(&other_code::OtherMembers)]
    };
    let [ntc, other] = moment(0.5).map(|moment| moment.expect("checked"));
    close(other, ntc / 1.25, 1.0e-9);
    assert!(moment(0.6)[1].is_none());
}

#[test]
fn a_code_silent_on_the_sheets_leaves_the_wall_not_verified() {
    let report = checked_by(&glued(20.0e3, SEISMIC, |_| ()), &code::Irregular(Some(1.0)));
    assert!(report.entries.iter().all(|entry| entry.kind != VerificationKind::MasonryResistance));
    assert!(silent(&report, VerificationKind::MasonryResistance, "masonry walls strengthened with polymer sheets"), "{:?}", report.not_verified);
}

/// Strengths of the masonry and of its blocks 1.25 times greater over a factor of 1.25: the same wall, that has the factor once in each strength.
#[test]
fn the_confidence_factor_is_counted_once_with_the_sheets() {
    let of = |factor: f64| {
        let mut model = spandrel(SEISMIC, |polymer| {
            (polymer.level, polymer.joint_friction_angle) = (LEVEL, 1.0);
            (polymer.block_compression, polymer.compression_along_joints) = (factor * 20.0e6, factor * 2.0e6);
        });
        let masonry = model.project.material_data.get_mut(&0).expect("masonry");
        for strength in [&mut masonry.masonry_compression_strength, &mut masonry.masonry_shear_strength] {
            *strength *= factor;
        }
        masonry.masonry_block_strength = Some(factor * 10.0e6);
        model.project.existing_building.enabled = factor != 1.0;
        model.project.existing_building.confidence_factor = factor;
        checked(&model)
    };
    let (bare, existing) = (of(1.0), of(1.25));
    assert_eq!(bare.entries.len(), existing.entries.len());
    for (one, other) in bare.entries.iter().zip(&existing.entries) {
        close(other.utilization, one.utilization, 1.0e-9);
    }
}

/// 1.5·τ0d = 45 kPa: the pier cracks at 37.7492 kN and slides at 80.25. Upright strips do not cross the cracks; level ones add to the least.
#[test]
fn only_level_strips_cross_the_diagonal_cracks() {
    let shear = |level: Option<WallStrips>, diagonal: Option<f64>| {
        let mut model = glued(20.0e3, SEISMIC, |polymer| {
            if let Some(level) = level {
                (polymer.level, polymer.joint_friction_angle) = (level, 1.0);
            }
        });
        model.project.material_data.get_mut(&0).expect("masonry").masonry_diagonal_strength = diagonal;
        resistances(&model)[0]
    };
    close(shear(None, Some(60.0e3)), 37_749.2, 1.0e-5);
    close(shear(Some(LEVEL), None) - shear(Some(LEVEL), Some(60.0e3)), 80_250.0 - 37_749.2, 1.0e-5);
}
