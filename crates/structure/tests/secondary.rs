// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Members that carry weight alone in an earthquake: NTC 2018 §7.2.3, §7.3.3.3 and §7.8.5.
mod common;
#[path = "common/material.rs"]
mod material;

use bimopen_structure::*;
use bimopen_structure_norm_eurocode::Eurocode;
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{close, member, node};

const HEIGHT: f64 = 3.0;
const MASS: f64 = 900.0e3 / 9.81;
/// Two cantilevers of masonry 1.00 × 1.00 m, E = 3 GPa: 2·3EI/h³ = 6·3e9/12/27.
const WALLS: f64 = 6.0 * 3.0e9 / 12.0 / 27.0;

/// The two walls 6 m apart with a column of concrete in the middle, `side` wide, moving along x under rigid struts hinged at their ends.
fn building(side: f64) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    for (name, elastic_modulus) in [("Masonry", 3.0e9), ("Concrete", 30.0e9), ("Strut", 3.0e13)] {
        model.materials.push(Material { name: name.into(), elastic_modulus, poisson: 0.2, density: 0.0, ..Material::default() });
    }
    model.sections = vec![Section::rectangular("Wall", 1.0, 1.0), Section::rectangular("Column", side, side)];
    let masonry = MaterialData { kind: MaterialKind::Masonry, masonry_compression_strength: 5.0e6, masonry_safety_factor: 2.0, ..material::data() };
    let concrete = MaterialData { kind: MaterialKind::ReinforcedConcrete, ..material::data() };
    let strut = MaterialData { kind: MaterialKind::Generic, ..material::data() };
    model.project.material_data.extend([(0, masonry), (1, concrete), (2, strut)]);
    for x in [0.0, 6.0, 3.0] {
        node(&mut model, [x, 0.0, 0.0], Support::FIXED);
        let top = node(&mut model, [x, 0.0, HEIGHT], Support { uy: true, rx: true, rz: true, ..Support::FREE });
        model.node_loads.push(NodeLoad { case: 0, node: top, force: V3::new(0.0, 0.0, -300.0e3), moment: V3::ZERO });
        let upright = member(&mut model, top - 1, top, usize::from(x == 3.0));
        model.members[upright].kind = if x == 3.0 { MemberKind::Column } else { MemberKind::Wall };
        model.members[upright].material = usize::from(x == 3.0);
    }
    for (start, end) in [(1, 5), (5, 3)] {
        let strut = member(&mut model, start, end, 0);
        (model.members[strut].material, model.members[strut].kind) = (2, MemberKind::Beam);
        model.members[strut].releases = [[false, true, true]; 2];
    }
    model.project.q_from_code = true;
    model
}

fn secondary(side: f64) -> AnalysisModel {
    let mut model = building(side);
    model.member_verification.entry(2).or_default().secondary = true;
    model
}

/// Sd = 2 m/s² everywhere, q = 2, TC = 0.4 s.
fn shaken(model: &AnalysisModel, method: SeismicMethod, norm: &dyn bimopen_structure_norm_api::NormPlugin) -> SeismicDemand {
    let flat = ResponseSpectrum { points: [0.01, 4.0].map(|period| SpectrumPoint { period, pseudo_acceleration: 2.0 }).to_vec(), damping_ratio: 0.05 };
    let action = SeismicAction {
        limit_state: SeismicLimitState::LifeSafety,
        spectra: [flat.clone(), flat.clone(), flat.clone()],
        elastic: [flat.clone(), flat],
        behaviour: [2.0, 2.0, 1.5],
        ag: 2.0,
        corner_periods: [0.4, 2.0],
    };
    let psi = PsiFactors { psi0: 0.7, psi1: 0.5, psi2: 0.3 };
    let input = SeismicDemandInput {
        actions: &[CombinationAction::explicit(0, ActionKind::PermanentStructural, psi, 1.3, 1.0)],
        limit_states: &[action],
        method,
        modes: 1,
        vertical_declared: false,
        eccentricity: 0.0,
        infill: DriftLimitKind::OrdinaryMasonry,
        norm,
        settings: Settings::default(),
    };
    seismic_demand(model, &input).expect("demand")
}

const METHODS: [SeismicMethod; 2] = [SeismicMethod::Spectrum, SeismicMethod::LateralForces];

fn open(report: &VerificationReport, text: &str) -> bool {
    report.not_verified.iter().any(|check| check.reason.message().contains(text))
}

/// The greatest bending of a member at its foot or head.
fn bending(demand: &SeismicDemand, member: usize, station: f64) -> f64 {
    let forces = demand.strength_forces(member, &[station]).expect("forces");
    forces[0].iter().map(|forces| forces.moment_y.hypot(forces.moment_z)).fold(0.0, f64::max)
}

/// 3·30e9·0.3⁴/12/27 = 2.25e6 N/m over 55.56e6 is 4.05 %; a column of 42 cm has 15.56 %.
#[test]
fn the_share_of_the_stiffness_is_held_to_fifteen_in_a_hundred() {
    for (side, share) in [(0.30, 0.0405), (0.42, 0.155_585)] {
        let demand = shaken(&secondary(side), SeismicMethod::Spectrum, &Ntc2018);
        let shares = &demand.secondary.as_ref().expect("secondary").shares;
        assert_eq!(shares.len(), 1);
        close(shares[0].ratio[0], share, 2.0e-4);
        assert_eq!(shares[0].ratio[1], 0.0);
        let report = verify_seismic(&demand, &Ntc2018).expect("report");
        let row = report.entries.iter().find(|entry| entry.formula.contains("rigidezza/limite")).expect("row");
        assert_eq!((row.satisfied, row.node), (share < 0.15, Some(1)));
        close(row.utilization, share / 0.15, 2.0e-4);
    }
}

/// The masonry takes the whole earthquake: V = m·Sd, half on each wall, V·h/2 at its foot, with the column or without.
/// The column leans by δ = 1.25·μd·V/k, μd = 1 + (q − 1)·TC/T, and its weight of 300 kN bends it by N·δ.
#[test]
fn the_masonry_takes_the_whole_earthquake_and_the_column_leans() {
    let base_shear = MASS * 2.0;
    let period = 2.0 * std::f64::consts::PI * (MASS / WALLS).sqrt();
    let lean = 1.25 * (1.0 + 0.4 / period) * base_shear / WALLS;
    for method in METHODS {
        let demand = shaken(&secondary(0.42), method, &Ntc2018);
        close(demand.limit_states[0].periods[0], period, 1.0e-3);
        close(bending(&demand, 0, 0.0), base_shear * HEIGHT / 2.0, 1.0e-3);
        close(bending(&demand, 2, 0.0), 300.0e3 * lean, 2.0e-3);
        // Counted, it takes its share away from the walls.
        let counted = shaken(&building(0.42), method, &Ntc2018);
        close(bending(&counted, 0, 0.0), base_shear * HEIGHT / 2.0 / 1.155_585, 2.0e-3);
        assert!(counted.secondary.is_none());
    }
    // Hinged at its head it is straight there; hinged at both ends it does not bend.
    let mut model = secondary(0.42);
    model.members[2].releases[1] = [false, true, true];
    assert!(bending(&shaken(&model, SeismicMethod::Spectrum, &Ntc2018), 2, HEIGHT) < 1.0);
    model.members[2].releases[0] = [false, true, true];
    model.nodes[5].support.ry = true;
    assert!(bending(&shaken(&model, SeismicMethod::Spectrum, &Ntc2018), 2, 0.0) < 1.0);
}

/// §7.8.5: the column beside the masonry is refused, and admitted when it is secondary; what §7.2.3 asks and is not checked is named.
#[test]
fn a_secondary_column_beside_the_masonry_is_admitted_and_the_rest_is_named() {
    let together = "NTC 2018 §7.8.5";
    for method in METHODS {
        let report = |model: &AnalysisModel| verify_seismic(&shaken(model, method, &Ntc2018), &Ntc2018).expect("report");
        assert!(open(&report(&building(0.3)), together));
        let said = report(&secondary(0.3));
        assert!(!open(&said, together), "{:?}", said.not_verified);
        for text in ["quota di resistenza", "collegamenti", "regolarità dichiarata"] {
            assert!(open(&said, text), "{text}");
        }
        assert!(!open(&said, "solo se il loro contributo è favorevole") && !open(&said, "la duttilità per seguire"));
    }
    let mut model = secondary(0.3);
    model.project.existing_building.enabled = true;
    model.project.material_data.get_mut(&0).expect("masonry").existing_material = true;
    let report = verify_seismic(&shaken(&model, SeismicMethod::Spectrum, &Ntc2018), &Ntc2018).expect("report");
    assert!(open(&report, "solo se il loro contributo è favorevole") && !open(&report, "§8.7.3"));
    // Of steel nothing says that it follows the displacements.
    let mut model = secondary(0.3);
    model.project.material_data.get_mut(&1).expect("column").kind = MaterialKind::Steel;
    assert!(open(&verify_seismic(&shaken(&model, SeismicMethod::Spectrum, &Ntc2018), &Ntc2018).expect("report"), "la duttilità per seguire"));
    let report = verify_seismic(&shaken(&secondary(0.3), SeismicMethod::Spectrum, &Eurocode::default()), &Eurocode::default()).expect("report");
    assert!(open(&report, "members that carry weight alone"));
}

/// A load case solved with the stiffness of all keeps the refusal, and says why.
#[test]
fn an_analysis_that_counts_them_does_not_admit_them() {
    let mut model = secondary(0.3);
    model.project.case_limit_states.insert(0, VerificationLimitState::Seismic);
    let settings = Settings { load_case: 0, ..Settings::default() };
    let report = verify(&model, &solve(&model, &settings).expect("solved"), &settings, &Ntc2018).expect("report");
    assert!(open(&report, "NTC 2018 §7.8.5") && open(&report, "in questa analisi hanno la loro rigidezza"));
}

/// A wall of concrete shells: without the datum it takes nearly all, with it nothing; what stands on it stays up.
#[test]
fn a_secondary_wall_of_shells_leaves_the_earthquake_to_the_masonry() {
    let mut model = building(0.3);
    let corners = [[1.0, 0.0], [2.0, 0.0], [2.0, HEIGHT], [1.0, HEIGHT]].map(|[x, z]| {
        let support = if z == 0.0 { Support::FIXED } else { Support { uy: true, rx: true, rz: true, ..Support::FREE } };
        node(&mut model, [x, 0.0, z], support)
    });
    model.shells.push(Shell { name: "Setto".into(), nodes: corners.to_vec(), material: 1, thickness: 0.2, foundation: None });
    let strut = member(&mut model, 1, corners[3], 0);
    (model.members[strut].material, model.members[strut].kind) = (2, MemberKind::Beam);
    model.members[strut].releases = [[false, true, true]; 2];
    let whole = MASS * 2.0 * HEIGHT / 2.0;
    assert!(bending(&shaken(&model, SeismicMethod::Spectrum, &Ntc2018), 0, 0.0) < 0.5 * whole);
    model.member_verification.entry(2).or_default().secondary = true;
    model.project.secondary_shells.insert(0);
    let demand = shaken(&model, SeismicMethod::Spectrum, &Ntc2018);
    close(bending(&demand, 0, 0.0), whole, 2.0e-3);
    assert_eq!(demand.limit_states[0].responses[0].as_ref().expect("x").modes.modes[0].members.len(), model.members.len());
    let report = verify_seismic(&demand, &Ntc2018).expect("report");
    assert!(open(&report, "Setto: guscio secondario") && !open(&report, "§7.8.5"));
    let row = report.entries.iter().find(|entry| entry.formula.contains("rigidezza/limite")).expect("row");
    assert!(!row.satisfied);
    let kept: AnalysisModel = serde_json::from_str(&serde_json::to_string(&model).expect("written")).expect("read");
    assert_eq!(kept, model);
    // A copy has it on its own shell.
    let mut twice = model.clone();
    append_model(&mut twice, &model, GeometryTransform::translation(V3::new(0.0, 9.0, 0.0))).expect("copied");
    assert_eq!(twice.project.secondary_shells, [0, 1].into());
}

/// A pier with bars beside two without makes two systems, unless it carries weight alone.
#[test]
fn a_secondary_masonry_is_no_system_of_the_building() {
    let bars = MasonryReinforcementData {
        edge_area: 2.0e-4,
        edge_distance: 0.1,
        shear_area: 4.0e-5,
        shear_spacing: 0.4,
        yield_strength: 450.0e6,
        characteristic_yield_strength: Some(517.5e6),
        face_distance: Some(0.125),
        elastic_modulus: 200.0e9,
    };
    for alone in [false, true] {
        let mut model = building(0.42);
        (model.members[2].material, model.members[2].kind) = (0, MemberKind::Wall);
        let design = model.member_verification.entry(2).or_default();
        (design.masonry_reinforcement, design.secondary) = (Some(bars), alone);
        let report = verify_seismic(&shaken(&model, SeismicMethod::Spectrum, &Ntc2018), &Ntc2018).expect("report");
        assert_eq!(open(&report, "walls of more systems of masonry"), !alone);
    }
}
