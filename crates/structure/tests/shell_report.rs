// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The reinforced-concrete shells of a model in the verification report.
#[path = "common/code.rs"]
#[allow(dead_code)]
mod code;
mod common;

use bimopen_structure::{
    AnalysisModel, ColumnPlace, Material, MaterialKind, NodeLoad, PunchingColumn, RcServiceMaterials, Shell, ShellBaseReinforcementData, ShellFace,
    ShellReinforcementZone, ShellShearBars, Support, V3, VerificationEntry, VerificationKind, VerificationLimitState, VerificationReport, class_of, solve,
    verify,
};
use bimopen_structure_norm_api::{NormPlugin, SlabRules};
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use code::Irregular;
use common::{close, node};

/// A strip 2 m long, 1 m wide and 20 cm thick, C25/30, held at one end and bent by `moment` at the other.
fn strip(moment: f64) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { poisson: 0.0, ..Material::concrete("C25/30") });
    model.project.material_data.insert(0, class_of("C25/30", &Ntc2018).expect("NTC 2018").expect("class").data);
    for (x, y, support) in [(0.0, 0.0, Support::FIXED), (2.0, 0.0, Support::FREE), (2.0, 1.0, Support::FREE), (0.0, 1.0, Support::FIXED)] {
        node(&mut model, [x, y, 0.0], support);
    }
    model.shells.push(Shell { name: "Striscia".into(), nodes: vec![0, 1, 2, 3], material: 0, thickness: 0.20, foundation: None });
    model.shell_covers.insert(0, 0.025);
    for node in [1, 2] {
        model.node_loads.push(NodeLoad { case: 0, node, force: V3::ZERO, moment: V3::new(0.0, -moment / 2.0, 0.0) });
    }
    model
}

fn report(model: &AnalysisModel) -> VerificationReport {
    report_by(model, &Ntc2018)
}

fn report_by(model: &AnalysisModel, code: &dyn NormPlugin) -> VerificationReport {
    let results = solve(model, &Default::default()).expect("solved");
    verify(model, &results, &Default::default(), code).expect("checked")
}

#[test]
fn a_shell_without_reinforcement_is_not_passed_over() {
    let checked = report(&strip(20.0e3));
    assert!(!checked.satisfied());
    assert!(checked.not_verified.iter().any(|check| check.reason.message().contains("Striscia")));
}

fn reinforced(moment: f64) -> AnalysisModel {
    let mut model = strip(moment);
    let base = ShellBaseReinforcementData { diameter: 0.012, spacing: [0.25; 2], ..Default::default() };
    model.project.shell_base_reinforcement.insert(0, base);
    model
}

/// Those of the first shell, without the direction that only the rounding of the solver bends.
fn entries(report: &VerificationReport, kind: VerificationKind) -> Vec<&VerificationEntry> {
    report.entries.iter().filter(|entry| entry.kind == kind && entry.shell == Some(0) && entry.utilization > 1.0e-9).collect()
}

#[test]
fn a_reinforced_shell_is_checked_in_bending() {
    let checked = report(&reinforced(20.0e3));
    assert!(checked.satisfied(), "{:?}", checked.not_verified);
    let [entry] = entries(&checked, VerificationKind::RcFlexure)[..] else { panic!("{:?}", checked.entries) };
    // As = 452.39 mm²/m, T = 452.39·391.3 = 177.0 kN, x = 177.0/(0.8095·14.17) = 15.43 mm, z = 169 − 0.416·15.43 = 162.6 mm:
    // MRd = 28.78 kN·m/m; the domain made of chords stays 1% inside.
    close(entry.values[1].value, 20.0e3, 1.0e-6);
    close(entry.utilization, 20.0 / 28.78, 1.2e-2);
    assert_eq!((entry.member, entry.node), (usize::MAX, None));
    // Turned over there are no bars in tension.
    let bare = report(&reinforced(-20.0e3));
    assert!(entries(&bare, VerificationKind::RcFlexure).iter().any(|entry| entry.utilization.is_infinite() && !entry.satisfied));
}

#[test]
fn what_one_shell_lacks_does_not_stop_the_other() {
    let mut model = reinforced(20.0e3);
    model.shells.push(Shell { name: "Nuda".into(), ..model.shells[0].clone() });
    let mut walled = model.clone();
    walled.project.shell_wall_base_reinforcement.insert(1, Default::default());
    for model in [model, walled] {
        let checked = report(&model);
        assert_eq!(entries(&checked, VerificationKind::RcFlexure).len(), 1);
        let [open] = &checked.not_verified[..] else { panic!("{:?}", checked.not_verified) };
        assert!(open.shell == Some(1) && open.reason.message().starts_with("Nuda: "), "{open:?}");
    }
}

#[test]
fn a_shell_of_another_material_is_not_passed_over() {
    for (kind, reported) in [
        (Some(MaterialKind::Steel), VerificationKind::SteelElastic),
        (Some(MaterialKind::Timber), VerificationKind::TimberCombined),
        (Some(MaterialKind::Masonry), VerificationKind::MasonryResistance),
        (None, VerificationKind::RcFlexure),
    ] {
        let mut model = reinforced(20.0e3);
        match kind {
            Some(kind) => model.project.material_data.get_mut(&0).expect("data").kind = kind,
            None => model.project.material_data.clear(),
        }
        let checked = report(&model);
        assert!(checked.entries.is_empty() && !checked.satisfied());
        let [open] = &checked.not_verified[..] else { panic!("{:?}", checked.not_verified) };
        assert!((open.shell, open.kind) == (Some(0), reported) && open.reason.message().starts_with("Striscia: "), "{open:?}");
    }
}

#[test]
fn a_shell_in_service_needs_the_service_materials() {
    let mut model = reinforced(10.0e3);
    model.project.case_limit_states.insert(0, VerificationLimitState::ServiceQuasiPermanent);
    let bare = report(&model);
    assert!(bare.entries.is_empty() && bare.not_verified.len() == 1 && bare.not_verified[0].kind == VerificationKind::RcService);
    model.project.shell_service.materials =
        RcServiceMaterials { concrete_characteristic_strength: 25.0e6, steel_characteristic_strength: 450.0e6, modular_ratio: 15.0 };
    let checked = report(&model);
    assert!(checked.not_verified.is_empty(), "{:?}", checked.not_verified);
    // n·As = 6785.8 mm²/m: x = −6.786 + √(6.786² + 2·6.786·169) = 41.57 mm; σc = 2·M/(x·(d − x/3)) = 3.10 MPa; σs = n·σc·(d − x)/x = 142.5 MPa.
    let [stresses] = entries(&checked, VerificationKind::RcService)[..] else { panic!("{:?}", checked.entries) };
    close(stresses.values[1].value.abs(), 3.10e6, 5.0e-3);
    close(stresses.values[2].value.abs(), 142.5e6, 5.0e-3);
    let [cracks] = entries(&checked, VerificationKind::RcCracking)[..] else { panic!("{:?}", checked.entries) };
    assert!(cracks.values[0].value > 0.0);
}

#[test]
fn a_column_on_a_zone_is_checked_in_punching() {
    let mut model = reinforced(20.0e3);
    let zone = |place| ShellReinforcementZone {
        shell: 0,
        center_x: 1.0,
        center_y: 0.5,
        width: 0.5,
        height: 0.5,
        diameter: 0.012,
        spacing: [0.0; 2],
        anchorage: 0.0,
        face: None,
        column: Some(PunchingColumn { place, sides: [0.30; 2], shear_force: 100.0e3, ..Default::default() }),
    };
    model.project.shell_reinforcement.insert(0, vec![zone(ColumnPlace::Interior), zone(ColumnPlace::Edge)]);
    let checked = report(&model);
    // d = 200 − 25 − 12 = 163 mm: 100 kN on the face of the column, 4·300·163 mm², and on the perimeter at 2d; β = 1.15 inside.
    let [face] = entries(&checked, VerificationKind::RcPunchingFace)[..] else { panic!("{:?}", checked.entries) };
    close(face.values[0].value, 1.2, 1.0e-9);
    close(face.utilization * face.values[1].value, 1.15 * 100.0e3 / (1.2 * 0.163), 1.0e-6);
    let [interior] = entries(&checked, VerificationKind::RcPunching)[..] else { panic!("{:?}", checked.entries) };
    close(interior.values[0].value, 1.2 + 4.0 * std::f64::consts::PI * 0.163, 1.0e-9);
    // The check is written for interior columns: the zone on the edge stays open.
    let [open] = &checked.not_verified[..] else { panic!("{:?}", checked.not_verified) };
    assert_eq!((open.shell, open.kind), (Some(0), VerificationKind::RcPunching));
    // Φ20 above, every 125 mm in 0.50 m: 2513 mm²/m, spread on 0.30 + 6·0.155 = 1.23 m; d = 155 mm, k = 2.
    let dense = ShellReinforcementZone { diameter: 0.020, spacing: [0.125; 2], anchorage: 0.60, face: Some(ShellFace::Top), ..zone(ColumnPlace::Interior) };
    model.project.shell_reinforcement.insert(0, vec![dense]);
    let checked = report(&model);
    let [interior] = entries(&checked, VerificationKind::RcPunching)[..] else { panic!("{:?}", checked.entries) };
    let ratio = 8.0 * std::f64::consts::PI * 0.010_f64.powi(2) * (0.50 / 1.23) / 0.155;
    close(interior.values[1].value, 0.24 * (100.0 * ratio * 25.0).cbrt() * 1.0e6, 1.0e-6);
}

/// The strip pushed up at its free end by `shear`, which bends its centre by as much.
fn pushed(shear: f64, base: ShellBaseReinforcementData) -> AnalysisModel {
    let mut model = strip(0.0);
    for load in &mut model.node_loads {
        load.force.z = shear / 2.0;
    }
    model.project.shell_base_reinforcement.insert(0, base);
    model
}

#[test]
fn the_shear_across_a_shell_is_carried_without_stirrups() {
    let base = ShellBaseReinforcementData { diameter: 0.012, spacing: [0.25; 2], ..Default::default() };
    let checked = report(&pushed(20.0e3, base.clone()));
    let [entry] = entries(&checked, VerificationKind::RcShear)[..] else { panic!("{:?}", checked.entries) };
    // d = 169 mm, k = 2: 0.24·(100·0.002677·25)^(1/3) = 0.452 < vmin = 0.035·2^1.5·√25 = 0.4950 MPa, 83.65 kN/m.
    close(entry.values[1].value, 83.65e3, 1.0e-3);
    close(entry.utilization, 20.0 / 83.65, 1.0e-3);
    // Φ16/100 and Φ16/250 turned by 30°, d = 167 mm: ρ = 1.204% and 0.4816%, 124.67 and 91.86 kN/m; the shear is 0.866 and 0.5 of 20 kN/m.
    let turned = ShellBaseReinforcementData { diameter: 0.016, spacing: [0.10, 0.25], angle: std::f64::consts::FRAC_PI_6, ..base.clone() };
    let checked = report(&pushed(20.0e3, turned));
    let [entry] = entries(&checked, VerificationKind::RcShear)[..] else { panic!("{:?}", checked.entries) };
    close(entry.values[1].value, 124.67e3, 1.0e-3);
    close(entry.values[2].value, 91.86e3, 1.0e-3);
    close(entry.utilization, (0.8660 * 20.0 / 124.67_f64).hypot(0.5 * 20.0 / 91.86), 1.0e-3);
    // Beyond it the check fails.
    let failed = report(&pushed(100.0e3, base));
    assert!(entries(&failed, VerificationKind::RcShear).iter().any(|entry| !entry.satisfied));
}

#[test]
fn the_shear_bars_of_a_shell_carry_what_the_concrete_alone_does_not() {
    let with_bars = |shear: f64, diameter: f64, spacing: [f64; 2]| {
        let bars = ShellShearBars { diameter, spacing };
        report(&pushed(shear, ShellBaseReinforcementData { diameter: 0.012, spacing: [0.25; 2], shear: Some(bars), ..Default::default() }))
    };
    let only = |report: &VerificationReport| match entries(report, VerificationKind::RcShear)[..] {
        [entry] => entry.clone(),
        _ => panic!("{:?}", report.entries),
    };
    // One Φ12 on 25 × 25 cm, NTC 2018 [4.1.27] with cot θ = 1: 0.9·0.169·(113.1/0.25²)·391.3 = 107.70 kN/m.
    let checked = only(&with_bars(100.0e3, 0.012, [0.25; 2]));
    close(checked.values[1].value, 107.70e3, 1.0e-3);
    close(checked.utilization, 100.0 / 107.70, 1.0e-3);
    // Φ20 at every bar: the struts of [4.1.28] govern, 0.9·0.169·0.5·14.17/2 = 538.7 kN/m, against 299.2 of the bars; Φ30 passes them.
    close(only(&with_bars(200.0e3, 0.020, [0.25; 2])).values[1].value, 299.2e3, 1.0e-3);
    close(only(&with_bars(200.0e3, 0.030, [0.25; 2])).values[1].value, 538.7e3, 1.0e-3);
    // At every second bar of one direction 53.85 kN/m: the concrete alone resists more.
    close(only(&with_bars(100.0e3, 0.012, [0.50, 0.25])).utilization, 100.0 / 83.65, 1.0e-3);
    // Declared without their measures they stay open by name, and only where the concrete is not enough.
    let missing = |report: &VerificationReport| {
        report
            .not_verified
            .iter()
            .any(|check| check.kind == VerificationKind::RcShear && check.shell == Some(0) && check.reason.message().contains("armatura a taglio"))
    };
    let open = with_bars(100.0e3, 0.0, [0.0; 2]);
    assert!(entries(&open, VerificationKind::RcShear).is_empty() && missing(&open), "{:?}", open.not_verified);
    let enough = with_bars(20.0e3, 0.0, [0.0; 2]);
    assert!(only(&enough).satisfied && !missing(&enough));
}

#[test]
fn the_additional_bars_of_a_zone_are_counted_on_their_face() {
    let zone = ShellReinforcementZone {
        shell: 0,
        center_x: 1.0,
        center_y: 0.5,
        width: 1.0,
        height: 1.0,
        diameter: 0.012,
        spacing: [0.25, 0.0],
        anchorage: 0.36,
        face: Some(ShellFace::Bottom),
        column: None,
    };
    let checked = |moment: f64, zone: ShellReinforcementZone, angle: f64| {
        let mut model = reinforced(moment);
        model.project.shell_base_reinforcement.get_mut(&0).expect("mesh").angle = angle;
        model.project.shell_reinforcement.insert(0, vec![zone]);
        report(&model)
    };
    let bending = |report: &VerificationReport| entries(report, VerificationKind::RcFlexure).iter().map(|entry| entry.utilization).fold(0.0, f64::max);
    // Four more Φ12 a metre: As = 904.8 mm²/m, T = 354.0 kN, x = 30.87 mm, z = 156.2 mm, MRd = 55.29 kN·m/m.
    let counted = checked(20.0e3, zone, 0.0);
    assert!(counted.not_verified.is_empty(), "{:?}", counted.not_verified);
    close(bending(&counted), 20.0 / 55.29, 1.2e-2);
    // Above, they carry the moment of the opposite sign as the mesh does below.
    let above = ShellReinforcementZone { face: Some(ShellFace::Top), spacing: [0.25; 2], ..zone };
    let turned_over = checked(-20.0e3, above, 0.0);
    assert!(turned_over.satisfied(), "{turned_over:?}");
    // The mesh, 31 mm from the compressed face, is pulled too: x = 23.80 mm, MRd = 30.19 kN·m/m.
    close(bending(&turned_over), 20.0 / 30.19, 1.0e-3);
    // Without a face, or with 112 mm beyond the centre, they are left out and the report says so; away from the centre they are not its bars.
    let no_face = ShellReinforcementZone { face: None, ..zone };
    let too_short = ShellReinforcementZone { width: 0.20, anchorage: 0.012, ..zone };
    for (left_out, why) in [(no_face, "manca la faccia"), (too_short, "ancoraggio insufficiente")] {
        let open = checked(20.0e3, left_out, 0.0);
        close(bending(&open), 20.0 / 28.78, 1.2e-2);
        let [check] = &open.not_verified[..] else { panic!("{:?}", open.not_verified) };
        assert!(check.shell == Some(0) && check.reason.message().contains("zona 1") && check.reason.message().contains(why), "{check:?}");
    }
    assert!(
        checked(20.0e3, zone, 0.3)
            .not_verified
            .iter()
            .any(|check| check.reason.message().contains("zona 1") && check.reason.message().contains("oblique alla rete"))
    );
    let away = checked(20.0e3, ShellReinforcementZone { center_x: 1.9, width: 0.20, ..zone }, 0.0);
    assert!(away.not_verified.is_empty());
    close(bending(&away), 20.0 / 28.78, 1.2e-2);
}

#[test]
fn the_face_of_a_zone_is_set_or_refused() {
    let mut model = reinforced(20.0e3);
    let zone = ShellReinforcementZone {
        shell: 0,
        center_x: 1.0,
        center_y: 0.5,
        width: 1.0,
        height: 1.0,
        diameter: 0.012,
        spacing: [0.25, 0.0],
        anchorage: 0.0,
        face: None,
        column: None,
    };
    model.project.shell_reinforcement.insert(0, vec![zone]);
    let before = model.clone();
    for (shell, index) in [(0, 1), (7, 0)] {
        let refused = model.set_shell_zone_face(shell, index, ShellFace::Bottom).expect_err("no such zone");
        assert!(refused.message().contains("inesistente"), "{}", refused.message());
    }
    assert_eq!(model, before);
    model.set_shell_zone_face(0, 0, ShellFace::Bottom).expect("set");
    let saved = serde_json::to_string(&model).expect("saved");
    let opened: AnalysisModel = serde_json::from_str(&saved).expect("opened");
    assert_eq!(opened.project.shell_reinforcement[&0][0].face, Some(ShellFace::Bottom));
}

#[test]
fn the_forces_of_a_mesh_are_those_of_the_code() {
    let (moments, forces) = ([10.0e3, -5.0e3, 6.0e3], [-300.0e3, 50.0e3, 100.0e3]);
    let ntc = Ntc2018.slab_design_moments(moments).expect("NTC 2018");
    assert_eq!((ntc.bottom[0], ntc.top[0]), (16.0e3, 0.0));
    let sample = SampleCode.slab_design_moments(moments).expect("sample");
    assert_eq!((sample.bottom, sample.top), ([22.0e3, 7.0e3], [-2.0e3, -17.0e3]));
    close(Ntc2018.slab_design_membrane(forces).expect("NTC 2018")[0], -333.333_333e3, 1.0e-6);
    assert_eq!(SampleCode.slab_design_membrane(forces), Ok([-100.0e3, 250.0e3]));
}

#[test]
fn a_shell_pressed_and_sheared_in_its_plane_is_bent_with_the_axial_force_of_the_code() {
    let mut model = reinforced(20.0e3);
    for load in &mut model.node_loads {
        load.force = V3::new(-150.0e3, 50.0e3, 0.0);
    }
    let results = solve(&model, &Default::default()).expect("solved");
    let [pull, _, shear] = results.shells[0].membrane_forces;
    close(pull, -300.0e3, 1.0e-6);
    assert!((shear.abs() - 100.0e3).abs() < 200.0, "{shear}");
    let axial = |code: &dyn NormPlugin| {
        let checked = report_by(&model, code);
        let entries = entries(&checked, VerificationKind::RcFlexure);
        entries.iter().find(|entry| (entry.values[1].value - 20.0e3).abs() < 1.0).map(|entry| entry.values[0].value).expect("bent along x")
    };
    // About 100 kN/m by the sample code and 333 by EN 1992-1-1 annex F.
    close(axial(&SampleCode), -(pull + 2.0 * shear.abs()), 1.0e-9);
    close(axial(&Ntc2018), -(pull + shear.powi(2) / pull), 1.0e-9);
}

#[test]
fn a_face_without_bars_resists_what_the_code_gives_it() {
    let model = reinforced(-10.0e3);
    assert!(entries(&report(&model), VerificationKind::RcFlexure).iter().any(|entry| entry.utilization.is_infinite()));
    // 3 MPa·(0.20 m)²/6 = 20 kN·m/m.
    let checked = report_by(&model, &SampleCode);
    let entries = entries(&checked, VerificationKind::RcFlexure);
    let bare = entries.iter().find(|entry| entry.values[1].value < -1.0).expect("bare face");
    assert!(bare.satisfied);
    close(bare.values[3].value, -20.0e3, 1.0e-12);
    close(bare.utilization, 0.5, 1.0e-6);
}

#[test]
fn a_column_punches_the_slab_on_the_depth_and_the_bars_of_the_code() {
    let mut model = reinforced(20.0e3);
    let zone = |anchorage| ShellReinforcementZone {
        shell: 0,
        center_x: 1.0,
        center_y: 0.5,
        width: 0.5,
        height: 0.5,
        diameter: 0.020,
        spacing: [0.125; 2],
        anchorage,
        face: Some(ShellFace::Top),
        column: Some(PunchingColumn { sides: [0.30; 2], shear_force: 100.0e3, ..Default::default() }),
    };
    model.project.shell_reinforcement.insert(0, vec![zone(0.70)]);
    let checked = report_by(&model, &SampleCode);
    let [interior] = entries(&checked, VerificationKind::RcPunching)[..] else { panic!("{:?} {:?}", checked.entries, checked.not_verified) };
    // d = 200 − 25 − 10 = 165 mm; half of eight Φ20 in 0.50 m, spread on 0.30 + 2·0.165 = 0.63 m.
    let ratio = 8.0 * std::f64::consts::PI * 0.010_f64.powi(2) * (0.50 / 0.63) / 0.165 / 2.0;
    close(interior.values[0].value, 1.2 + 8.0 * 0.165, 1.0e-9);
    close(interior.values[1].value, 0.5e6 + 100.0e6 * ratio, 1.0e-9);
    // A slab of 20 cm bonds its upper bars poorly by this code alone: 45Φ = 90 cm, and the bars go on for 25 + 60.
    model.project.shell_reinforcement.insert(0, vec![zone(0.60)]);
    let checked = report_by(&model, &SampleCode);
    let [interior] = entries(&checked, VerificationKind::RcPunching)[..] else { panic!("{:?} {:?}", checked.entries, checked.not_verified) };
    close(interior.values[1].value, 0.5e6, 1.0e-9);
    assert!(checked.not_verified.iter().any(|check| check.kind == VerificationKind::RcPunching), "{:?}", checked.not_verified);
    assert!(report(&model).not_verified.iter().all(|check| check.kind != VerificationKind::RcPunching));
}

#[test]
fn a_code_silent_on_slabs_leaves_them_not_verified_by_name() {
    let checked = report_by(&reinforced(20.0e3), &Irregular(None));
    assert!(checked.entries.iter().all(|entry| entry.shell.is_none()), "{:?}", checked.entries);
    for kind in [VerificationKind::RcFlexure, VerificationKind::RcShear] {
        let said = |message: String| message.ends_with("not covered by the code: design moments of a slab with twisting moment");
        assert!(checked.not_verified.iter().any(|check| check.kind == kind && said(check.reason.message())), "{kind:?}: {:?}", checked.not_verified);
    }
}

/// Circolare 7/2019 [C4.1.6]: αe = Es/Ecm, 200/31.476 for C25/30. With the 15 of the stresses the cracks would be narrower.
#[test]
fn the_cracks_of_a_shell_take_the_ratio_of_the_moduli() {
    let mut model = reinforced(30.0e3);
    model.materials[0].elastic_modulus = 31.476e9;
    model.project.case_limit_states.insert(0, VerificationLimitState::ServiceQuasiPermanent);
    model.project.shell_service.materials =
        RcServiceMaterials { concrete_characteristic_strength: 25.0e6, steel_characteristic_strength: 450.0e6, ..Default::default() };
    let mut width = |modular_ratio: f64| {
        model.project.shell_service.cracking.modular_ratio = modular_ratio;
        let checked = report(&model);
        let notes = checked.notes.iter().map(|note| (note.shell, note.message.clone())).collect::<Vec<_>>();
        (entries(&checked, VerificationKind::RcCracking)[0].values[0].value, notes)
    };
    let ((own, none), (given, same), (wide, notes)) = (width(0.0), width(200.0 / 31.476), width(15.0));
    // A project saved with 15 keeps it, and the report says it.
    assert!(none.is_empty() && same.is_empty());
    let [(Some(0), note)] = &notes[..] else { panic!("{notes:?}") };
    assert!(note.starts_with("Striscia: ") && note.contains("15.00") && note.contains("6.35"), "{note}");
    close(own, given, 1.0e-12);
    assert!(own > 1.01 * wide, "{own} {wide}");
}
