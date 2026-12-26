// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The seismic demand of a one-storey sway frame, followed by hand from the load to the forces that the checks read.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::project_store::{from_bytes, to_bytes};
use bimopen_structure::{
    ActionKind, AnalysisError, AnalysisModel, CaseAction, CombinationAction, CombinationRule, DriftLimitKind, FoundationVerificationData, GeometricThetaLevel,
    LimitStateHazard, LoadCase, Material, MaterialData, MaterialKind, MemberVerificationData, NodeFoundationData, NodeLoad, PsiFactors, ResponseSpectrum,
    RigidLink, RigidLinkKind, Section, SeismicAction, SeismicAnalysisData, SeismicDemand, SeismicDemandInput, SeismicIssue, SeismicLimitState, SeismicMethod,
    SeismicSite, Settings, Shell, ShellBaseReinforcementData, ShellFaceReinforcementData, ShellWallBaseReinforcementData, SiteHazard, SpectrumPoint,
    SteelBucklingCurve, SteelLinkRotationInput, Support, UncarriedAnalysis, UnverifiedReason, UsageClass, UseCategory, VerificationKind,
    VerificationLimitState, VerificationReport, class_of, design_beams_with_seismic, member_forces_at, member_forces_at_combined, seed_minimum_reinforcement,
    seismic_demand, verify_project_seismic, verify_seismic,
};
use bimopen_structure_norm_api::{
    ActionRules, Answer, CapacityDesignRules, ChoiceId, CombinationRules, CompositeRules, ConcreteMemberRules, ConcreteRules, DeformationRules, DetailingRules,
    DurabilityRules, ExistingBuildingRules, FoundationRules, LateralForceRules, LimitStateSpectra, MasonryRules, MaterialRules, ModalMass, NonlinearRules,
    NormDescriptor, NormPlugin, NormRegistry, Refusal, SecondOrder, SeismicRules, SlabRules, SpectrumKind, SpectrumShape, SteelDesignRules, SteelRules,
    TimberRules, WindRoofRules,
};
use bimopen_structure_norm_eurocode::Eurocode;
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{close, member, node};

const HEIGHT: f64 = 3.0;
/// G + 0.3·Q on the frame: 810 + 0.3·300 = 900 kN.
const WEIGHT: f64 = 900.0e3;

/// Two cantilever columns 30 × 30 cm joined by a beam hinged at both ends, moving in the plane x-z.
/// k = 2·3EI/h³ = 6·2.025e7/27 = 4.5e6 N/m; m = 900 kN/g = 91743 kg; T = 2π·√(m/k) = 0.897 s.
fn frame() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.load_cases.push(LoadCase { name: "Q".into(), self_weight_factor: 0.0 });
    model.materials.push(Material { elastic_modulus: 30.0e9, density: 0.0, ..Material::concrete("Massless") });
    model.sections.push(Section::rectangular("Square", 0.3, 0.3));
    let in_plane = Support { uy: true, rx: true, rz: true, ..Support::FREE };
    for x in [0.0, 5.0] {
        node(&mut model, [x, 0.0, 0.0], Support::FIXED);
        node(&mut model, [x, 0.0, HEIGHT], in_plane);
    }
    member(&mut model, 0, 1, 0);
    member(&mut model, 2, 3, 0);
    let beam = member(&mut model, 1, 3, 0);
    model.members[beam].releases = [[false, true, true]; 2];
    for (case, load) in [(0, 810.0e3), (1, 300.0e3)] {
        for top in [1, 3] {
            model.node_loads.push(NodeLoad { case, node: top, force: V3::new(0.0, 0.0, -load / 2.0), moment: V3::ZERO });
        }
    }
    model
}

fn state(limit_state: SeismicLimitState, acceleration: f64, q: f64) -> SeismicAction {
    let flat = ResponseSpectrum { points: [0.01, 4.0].map(|period| SpectrumPoint { period, pseudo_acceleration: acceleration }).to_vec(), damping_ratio: 0.05 };
    let elastic = [flat.clone(), flat.clone()];
    SeismicAction { limit_state, spectra: [flat.clone(), flat.clone(), flat], elastic, behaviour: [q, q, 1.5], ag: 2.0, corner_periods: [0.4, 2.0] }
}

fn actions() -> [CombinationAction; 2] {
    let psi = PsiFactors { psi0: 0.7, psi1: 0.5, psi2: 0.3 };
    [CombinationAction::explicit(0, ActionKind::PermanentStructural, psi, 1.3, 1.0), CombinationAction::explicit(1, ActionKind::Variable, psi, 1.5, 0.0)]
}

fn input<'a>(actions: &'a [CombinationAction], limit_states: &'a [SeismicAction], method: SeismicMethod) -> SeismicDemandInput<'a> {
    SeismicDemandInput {
        actions,
        limit_states,
        method,
        modes: 1,
        vertical_declared: false,
        eccentricity: 0.05,
        infill: DriftLimitKind::FragileRigid,
        norm: &Ntc2018,
        settings: Settings::default(),
    }
}

/// Sd = 2 m/s²: V = m·Sd = 900 kN·2/9.81.
const SHEAR: f64 = WEIGHT * 2.0 / 9.81;

#[test]
fn the_spectrum_reaches_the_columns_with_every_pair_of_signs() {
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.0), state(SeismicLimitState::Damage, 1.0, 1.5)]);
    let demand = seismic_demand(&frame(), &input(&actions, &limits, SeismicMethod::Spectrum)).expect("demand");
    assert!(demand.complete(), "{:?}", demand.issues);
    close(demand.total_mass()[0], 1.0, 1.0e-6);
    let limit = &demand.limit_states[0];
    close(limit.periods[0], 2.0 * std::f64::consts::PI * (WEIGHT / 9.81 / 4.5e6_f64).sqrt(), 1.0e-6);
    // θ = P·μd·V/k/(V·h) = 900e3/(4.5e6·3) = 0.0667 with q = 1.
    close(limit.second_order[0][0].theta, 0.2 / 3.0, 1.0e-6);
    assert_eq!(limit.amplification, [1.0, 1.0]);
    // Foot of a column: M = V/2·h; N = −450 kN with Q, −405 kN without it (§2.5.3).
    let column = demand.member(0, 0).expect("column");
    let moment = SHEAR / 2.0 * HEIGHT;
    let mut found = Vec::new();
    for state in column.states() {
        let forces = column.forces(*state, 0.0).expect("forces");
        close(forces.moment_y.abs().max(forces.moment_z.abs()), moment, 1.0e-6);
        close(forces.shear_y.abs().max(forces.shear_z.abs()), SHEAR / 2.0, 1.0e-6);
        let main = if forces.moment_y.abs() > 1.0 { forces.moment_y } else { forces.moment_z };
        found.push(((forces.axial / 1.0e3).round() as i64, main > 0.0));
    }
    for pair in [(-405, true), (-405, false), (-450, true), (-450, false)] {
        assert!(found.contains(&pair), "{pair:?} not in {found:?}");
    }
    // Reactions follow the same rule: V/2 sideways, 405 and 450 kN upwards.
    let reactions: Vec<[f64; 6]> = column.states().iter().map(|state| demand.reactions(0, *state)[0]).collect();
    assert!(reactions.iter().all(|row| (row[0].abs() / (SHEAR / 2.0) - 1.0).abs() < 1.0e-6));
    close(reactions.iter().map(|row| row[2]).fold(0.0, f64::max), 450.0e3, 1.0e-6);
    close(reactions.iter().map(|row| row[2]).fold(f64::INFINITY, f64::min), 405.0e3, 1.0e-6);
    let envelope = demand.envelope(0);
    close(envelope.reactions[0][2].minimum, 405.0e3, 1.0e-6);
    close(envelope.reactions[0][0].maximum, SHEAR / 2.0, 1.0e-6);
    // Drift at the SLD: q·dr = 1.5·m·1.0/k over 3 m, limit 0.005 ([7.3.11a]).
    let drift = &demand.limit_states[1].drifts[0];
    close(drift.check.utilization, 1.5 * WEIGHT / 9.81 / 4.5e6 / HEIGHT / 0.005, 1.0e-6);
    assert!(!drift.check.satisfied);
    assert!(demand.limit_states[1].states.is_empty(), "class II asks only for stiffness at the SLD");
}

#[test]
fn lateral_forces_become_combinations_that_the_checks_can_run() {
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 2.0), state(SeismicLimitState::Damage, 1.0, 1.5)]);
    let demand = seismic_demand(&frame(), &input(&actions, &limits, SeismicMethod::LateralForces)).expect("demand");
    assert!(demand.complete(), "{:?}", demand.issues);
    let limit = &demand.limit_states[0];
    // θ = 2·0.0667 = 0.1333: the seismic effects grow by 1/(1 − 0.1333) (§7.3.1); λ = 1 with one storey.
    assert_eq!(limit.second_order[0][0].level, GeometricThetaLevel::Amplify);
    close(limit.amplification[0], 1.0 / (1.0 - 0.4 / 3.0), 1.0e-6);
    // Two sets of vertical loads × 32.
    assert_eq!(limit.combinations.len(), 64);
    let moment = |index: usize| {
        let forces = member_forces_at_combined(&demand.model, &demand.model.combinations[index], &demand.solved, 0, 0.0).expect("forces");
        if forces.moment_y.abs() > forces.moment_z.abs() { forces.moment_y } else { forces.moment_z }
    };
    let expected = SHEAR / 2.0 * HEIGHT / (1.0 - 0.4 / 3.0);
    close(limit.combinations.clone().map(moment).fold(0.0, f64::max), expected, 1.0e-6);
    close(limit.combinations.clone().map(moment).fold(0.0, f64::min), -expected, 1.0e-6);
}

#[test]
fn what_is_not_covered_is_said() {
    let actions = actions();
    // θ = 3.5·0.0667 = 0.2333: a nonlinear analysis is needed.
    let limits = [state(SeismicLimitState::LifeSafety, 2.0, 3.5)];
    let mut model = frame();
    model.project.usage = UsageClass::III;
    model.project.isolated = true;
    let issues = seismic_demand(&model, &input(&actions, &limits, SeismicMethod::Spectrum)).expect("demand").issues;
    assert!(issues.iter().any(|issue| matches!(issue, SeismicIssue::SecondOrder { axis: 0, theta, .. } if (theta - 0.7 / 3.0).abs() < 1.0e-6)));
    assert!(issues.contains(&SeismicIssue::DriftNotAssessed(SeismicLimitState::Operational)));
    assert!(issues.contains(&SeismicIssue::StrengthNotAssessed(SeismicLimitState::Damage)));
    assert!(issues.contains(&SeismicIssue::NotCarried(UncarriedAnalysis::Isolators)));
    // T1 = 0.897 s above 2.5·TC = 0.75 s: no lateral forces (§7.3.3.2).
    let mut stiff = state(SeismicLimitState::LifeSafety, 2.0, 1.0);
    stiff.corner_periods = [0.3, 2.0];
    let issues = seismic_demand(&frame(), &input(&actions, &[stiff], SeismicMethod::LateralForces)).expect("demand").issues;
    assert!(issues.iter().any(|issue| matches!(issue, SeismicIssue::LateralForcesNotAllowed { axis: 0, .. })));
}

/// Two storeys of the same frame with out-of-plane freedom kept away, for two modes.
fn two_storeys() -> AnalysisModel {
    let mut model = frame();
    let in_plane = model.nodes[1].support;
    for x in [0.0, 5.0] {
        node(&mut model, [x, 0.0, 2.0 * HEIGHT], in_plane);
    }
    member(&mut model, 1, 4, 0);
    member(&mut model, 3, 5, 0);
    let beam = member(&mut model, 4, 5, 0);
    model.members[beam].releases = [[false, true, true]; 2];
    for top in [4, 5] {
        model.node_loads.push(NodeLoad { case: 0, node: top, force: V3::new(0.0, 0.0, -450.0e3), moment: V3::ZERO });
    }
    model
}

#[test]
fn one_mode_of_two_does_not_carry_the_mass() {
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.0), state(SeismicLimitState::Damage, 1.0, 1.0)]);
    let model = two_storeys();
    let one = seismic_demand(&model, &input(&actions, &limits, SeismicMethod::Spectrum)).expect("one mode");
    assert!(one.total_mass()[0] < 0.85);
    assert!(one.issues.iter().any(|issue| matches!(issue, SeismicIssue::ParticipatingMass { axis: 0, .. })));
    let two = seismic_demand(&model, &SeismicDemandInput { modes: 2, ..input(&actions, &limits, SeismicMethod::Spectrum) }).expect("two modes");
    assert!(!two.issues.iter().any(|issue| matches!(issue, SeismicIssue::ParticipatingMass { .. })));
    // Along a column the moments are combined mode by mode at the section, not between the combined end values.
    let response = two.limit_states[0].responses[0].as_ref().expect("x");
    let column = two.member(0, 0).expect("column");
    for station in [0.0, 0.7, 1.9, HEIGHT] {
        let forces = |results: &bimopen_structure::Results| member_forces_at(&two.model, results, 0, station).expect("forces");
        let expected = response.modes.combined(|results| {
            forces(results).moment_y.abs().max(forces(results).moment_z.abs()).copysign(forces(results).moment_y + forces(results).moment_z)
        });
        let found = column.magnitudes(0, station);
        close(found[4].max(found[5]) / two.limit_states[0].amplification[0], expected, 1.0e-6);
    }
}

#[test]
fn a_mode_above_five_per_cent_may_be_left_out_even_with_the_whole_85() {
    // Masses 0.2·m at h and m at 2h on a cantilever: flexibility 1/3, 5/6, 8/3 in h³/EI, so λ² − 2.73333·λ + 0.0388889 = 0,
    // λ1 = 2.719031, φ = (0.314185, 1) and Γ²/M = 1.062837²/(1.019742·1.2) = 0.923127: the second mode has the other 7.7 %.
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.0), state(SeismicLimitState::Damage, 1.0, 1.0)]);
    let mut model = two_storeys();
    for load in model.node_loads.iter_mut().filter(|load| load.node < 4) {
        load.force.z *= 0.2;
    }
    let request = input(&actions, &limits, SeismicMethod::Spectrum);
    let one = seismic_demand(&model, &request).expect("one mode");
    close(one.total_mass()[0], 0.923127, 1.0e-4);
    assert!(!one.issues.iter().any(|issue| matches!(issue, SeismicIssue::ParticipatingMass { .. })));
    assert!(one.issues.iter().any(|issue| matches!(issue, SeismicIssue::ModesLeftOut { axis: 0, missing } if (missing - 0.076873).abs() < 1.0e-4)));
    let two = seismic_demand(&model, &SeismicDemandInput { modes: 2, ..request }).expect("two modes");
    assert!(!two.issues.iter().any(|issue| matches!(issue, SeismicIssue::ModesLeftOut { .. })));
}

#[test]
fn the_vertical_component_needs_a_cause_and_enough_ground_acceleration() {
    // §7.2.2 gives the cause, §3.2.3.1 the least ag of 0.15 g = 1.47 m/s²; the only mode computed is the sway, so the vertical mass is missing.
    let actions = actions();
    let demand = |ag: f64| {
        let limits = [SeismicAction { ag, ..state(SeismicLimitState::LifeSafety, 2.0, 1.0) }];
        seismic_demand(&frame(), &SeismicDemandInput { vertical_declared: true, ..input(&actions, &limits, SeismicMethod::Spectrum) }).expect("demand")
    };
    let strong = demand(1.48);
    assert!(strong.vertical);
    assert!(strong.issues.iter().any(|issue| matches!(issue, SeismicIssue::ParticipatingMass { axis: 2, .. })));
    assert!(!demand(1.47).vertical);
}

#[test]
fn the_accidental_eccentricity_loads_the_corner_columns() {
    // Rigid floor 6 × 4 m on four cantilever columns, stiffness 0.6·k along x and k along y; V = 4·50 kN·2/9.81 in both directions.
    // Torsional stiffness about the centre 4·(0.6·2² + 1.0·3²)·k = 45.6·k. Torques 0.05·4·V = 0.2·V from x and 0.05·6·V = 0.3·V from y.
    // Along x a column takes V/4 + 0.2·V·(0.6·2)/45.6 from x and 0.3·V·(0.6·2)/45.6 from y; along y V/4 + 0.3·V·3/45.6 and 0.2·V·3/45.6.
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.load_cases.push(LoadCase { name: "Q".into(), self_weight_factor: 0.0 });
    model.materials.push(Material { density: 0.0, ..Material::concrete("Massless") });
    model.sections.push(Section { name: "Column".into(), area: 0.12, iy: 1.0e-3, iz: 0.6e-3, it: 1.0e-12, ..Default::default() });
    let centre = node(&mut model, [3.0, 2.0, HEIGHT], Support { uz: true, rx: true, ry: true, ..Support::FREE });
    let mut tops = Vec::new();
    for [x, y] in [[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]] {
        let base = node(&mut model, [x, y, 0.0], Support::FIXED);
        let top = node(&mut model, [x, y, HEIGHT], Support::FREE);
        member(&mut model, base, top, 0);
        model.rigid_links.push(RigidLink { master: centre, slave: top, kind: RigidLinkKind::Diaphragm });
        model.node_loads.push(NodeLoad { case: 0, node: top, force: V3::new(0.0, 0.0, -50.0e3), moment: V3::ZERO });
        tops.push(top);
    }
    for index in 0..4 {
        let beam = member(&mut model, tops[index], tops[(index + 1) % 4], 0);
        model.members[beam].releases = [[false, true, true]; 2];
    }
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.0), state(SeismicLimitState::Damage, 1.0, 1.0)]);
    let shear = 200.0e3 * 2.0 / 9.81;
    let along_x = 0.25 + (0.2 + 0.3 * 0.3) * 1.2 / 45.6;
    let along_y = 0.25 + (0.3 + 0.3 * 0.2) * 3.0 / 45.6;
    let spectrum = seismic_demand(&model, &SeismicDemandInput { modes: 3, ..input(&actions, &limits, SeismicMethod::Spectrum) }).expect("spectrum");
    assert!(spectrum.complete(), "{:?}", spectrum.issues);
    let lateral = seismic_demand(&model, &SeismicDemandInput { modes: 3, ..input(&actions, &limits, SeismicMethod::LateralForces) }).expect("lateral forces");
    assert!(lateral.complete(), "{:?}", lateral.issues);
    let combined: Vec<_> = lateral.model.combinations[lateral.limit_states[0].combinations.clone()]
        .iter()
        .map(|item| bimopen_structure::combine_results(item, &lateral.solved).expect("combined"))
        .collect();
    let signed = bimopen_structure::envelope(&[], &combined).expect("envelope");
    for corner in [1, 3, 5, 7] {
        for reactions in [&spectrum.envelope(0).reactions[corner], &signed.reactions[corner]] {
            for (axis, share) in [(0, along_x), (1, along_y)] {
                close(reactions[axis].maximum, share * shear, 1.0e-4);
                close(reactions[axis].minimum, -share * shear, 1.0e-4);
            }
        }
    }
}

/// The frame in steel with fy = 275 MPa.
fn steel_frame() -> AnalysisModel {
    let mut model = frame();
    model
        .project
        .material_data
        .insert(0, MaterialData { kind: MaterialKind::Steel, yield_strength: 275.0e6, gamma_m0: 1.05, gamma_m1: 1.05, ..MaterialData::default() });
    for member in 0..3 {
        // The columns are cantilevers, l0 = 2h; without a length their buckling is not verified.
        let design = MemberVerificationData {
            steel_shear_area: Some(0.075),
            steel_effective_length: Some(2.0 * HEIGHT),
            steel_curve: Some(SteelBucklingCurve::C),
            ..MemberVerificationData::default()
        };
        model.member_verification.insert(member, design);
    }
    model
}

#[test]
fn the_checks_read_the_seismic_demand() {
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.0), state(SeismicLimitState::Damage, 1.0, 1.5)]);
    for method in [SeismicMethod::Spectrum, SeismicMethod::LateralForces] {
        let demand = seismic_demand(&steel_frame(), &input(&actions, &limits, method)).expect("demand");
        let report = verify_seismic(&demand, &Ntc2018).expect("report");
        assert!(report.not_verified.is_empty(), "{:?}", report.not_verified);
        // Foot of a column, A = 0.09 m², Wpl = 0.3³/4 = 0.00675 m³, class 1: N/(A·fyd) + M/(Wpl·fyd), N = 450 kN, M = V/2·h, fyd = 275/1.05 MPa.
        let stress = 450.0e3 / 0.09 + SHEAR / 2.0 * HEIGHT / 0.00675;
        let foot: Vec<_> =
            report.entries.iter().filter(|entry| entry.member == 0 && entry.station == 0.0 && entry.kind == VerificationKind::SteelPlastic).collect();
        assert_eq!(foot.len(), 1, "one entry for each check and section");
        close(foot[0].utilization, stress / (275.0e6 / 1.05), 1.0e-6);
        assert_eq!(foot[0].limit_state, VerificationLimitState::Seismic);
        // The drift of the storey at the SLD, once: 1.5·m·1.0/k over 3 m against 0.005.
        let drifts: Vec<_> = report.entries.iter().filter(|entry| entry.kind == VerificationKind::GlobalDrift).collect();
        assert_eq!(drifts.len(), 1);
        close(drifts[0].utilization, 1.5 * WEIGHT / 9.81 / 4.5e6 / HEIGHT / 0.005, 1.0e-6);
        assert!(!drifts[0].satisfied && !report.satisfied());
    }
}

/// NTC 2018 table 7.3.III, classes III and IV: strength at the SLV and at the SLD, drift at the SLO against 2/3 of the limit.
#[test]
fn an_important_building_is_checked_at_three_limit_states() {
    let actions = actions();
    let limits = [state(SeismicLimitState::LifeSafety, 2.0, 1.0), state(SeismicLimitState::Damage, 1.0, 1.0), state(SeismicLimitState::Operational, 0.5, 1.0)];
    let mut model = steel_frame();
    model.project.usage = UsageClass::III;
    for method in [SeismicMethod::Spectrum, SeismicMethod::LateralForces] {
        let demand = seismic_demand(&model, &input(&actions, &limits, method)).expect("demand");
        let report = verify_seismic(&demand, &Ntc2018).expect("report");
        assert!(report.not_verified.is_empty(), "{:?}", report.not_verified);
        // Foot of a column as in the test above; the shear is proportional to Sd.
        for (limit_state, share) in [(VerificationLimitState::Seismic, 1.0), (VerificationLimitState::Damage, 0.5)] {
            let stress = 450.0e3 / 0.09 + share * SHEAR / 2.0 * HEIGHT / 0.00675;
            let foot = |entry: &&bimopen_structure::VerificationEntry| {
                entry.member == 0 && entry.station == 0.0 && entry.kind == VerificationKind::SteelPlastic && entry.limit_state == limit_state
            };
            let foot = report.entries.iter().find(foot).unwrap_or_else(|| panic!("strength at {limit_state:?}"));
            close(foot.utilization, stress / (275.0e6 / 1.05), 1.0e-6);
        }
        let drifts: Vec<_> = report.entries.iter().filter(|entry| entry.kind == VerificationKind::GlobalDrift).collect();
        assert_eq!(drifts.len(), 1);
        assert_eq!(drifts[0].limit_state, VerificationLimitState::Operational);
        close(drifts[0].utilization, 0.5 * WEIGHT / 9.81 / 4.5e6 / HEIGHT / (0.005 * 2.0 / 3.0), 1.0e-6);
    }
    let demand = seismic_demand(&model, &input(&actions, &limits[..1], SeismicMethod::Spectrum)).expect("demand");
    let missing: Vec<_> = verify_seismic(&demand, &Ntc2018).expect("report").not_verified.iter().map(|check| (check.kind, check.limit_state)).collect();
    let due = [(VerificationKind::GlobalDrift, VerificationLimitState::Operational), (VerificationKind::SeismicAnalysis, VerificationLimitState::Damage)];
    assert_eq!(missing, due);
}

/// A code that says nothing about λ and the vertical component, with its own share of the components and masses `mass` times
/// those of NTC 2018.
struct OtherCode {
    share: Option<f64>,
    mass: Option<f64>,
    /// Whether it says what a modal and a static analysis have to respect.
    limits: bool,
    /// Whether it says where the strength is checked.
    strength: bool,
    /// Whether it gives λ.
    lambda: bool,
}

impl OtherCode {
    fn limits(&self) -> Answer<Ntc2018> {
        if self.limits { Ok(Ntc2018) } else { Err(Refusal::not_covered("limits of the analysis")) }
    }
}

const SILENT: OtherCode = OtherCode { share: Some(0.3), mass: Some(1.0), limits: true, strength: true, lambda: true };

impl NormPlugin for OtherCode {
    fn descriptor(&self) -> NormDescriptor {
        Ntc2018.descriptor()
    }
}

impl CombinationRules for OtherCode {
    fn combination_action(&self, case: usize, kind: ActionKind, psi: PsiFactors) -> Answer<CombinationAction> {
        Ntc2018.combination_action(case, kind, psi)
    }

    fn action_factor(&self, action: &CombinationAction, rule: CombinationRule, leading: bool) -> Answer<f64> {
        Ntc2018.action_factor(action, rule, leading)
    }
}

impl ActionRules for OtherCode {}
impl ExistingBuildingRules for OtherCode {}
impl SeismicRules for OtherCode {
    fn strength_due(&self, usage: UsageClass, limit_state: SeismicLimitState) -> Answer<bool> {
        if self.strength { Ntc2018.strength_due(usage, limit_state) } else { Err(Refusal::not_covered("limit states of the strength")) }
    }

    fn directional_share(&self) -> Answer<f64> {
        self.share.ok_or_else(|| Refusal::not_covered("share of the components"))
    }

    fn seismic_mass_factor(&self, action: &CombinationAction) -> Answer<f64> {
        let mass = self.mass.ok_or_else(|| Refusal::not_covered("masses of the loads"))?;
        Ok(mass * Ntc2018.seismic_mass_factor(action)?)
    }

    fn modal_mass(&self) -> Answer<ModalMass> {
        self.limits()?.modal_mass()
    }

    fn admits_lateral_forces(&self, period: f64, corners: [f64; 2], regular: bool) -> Answer<bool> {
        self.limits()?.admits_lateral_forces(period, corners, regular)
    }

    fn static_seismic_lambda(&self, _: f64, _: Option<f64>, _: usize) -> Answer<f64> {
        if self.lambda { Ok(1.0) } else { Err(Refusal::not_covered("lambda of the lateral forces")) }
    }

    fn second_order(&self, theta: f64) -> Answer<SecondOrder> {
        self.limits()?.second_order(theta)
    }

    fn displacement_ductility(&self, behaviour_factor: f64, period: f64, corner_period: f64) -> Answer<f64> {
        Ntc2018.displacement_ductility(behaviour_factor, period, corner_period)
    }
}
impl CapacityDesignRules for OtherCode {}
impl CompositeRules for OtherCode {}
impl SlabRules for OtherCode {}
impl MasonryRules for OtherCode {}
impl SteelRules for OtherCode {}
impl SteelDesignRules for OtherCode {}
impl DeformationRules for OtherCode {}
impl MaterialRules for OtherCode {}
impl ConcreteRules for OtherCode {}
impl ConcreteMemberRules for OtherCode {}
impl DetailingRules for OtherCode {}
impl DurabilityRules for OtherCode {}
impl FoundationRules for OtherCode {}
impl NonlinearRules for OtherCode {}
impl LateralForceRules for OtherCode {
    fn lateral_force_shape(&self, height: f64) -> Answer<f64> {
        Ntc2018.lateral_force_shape(height)
    }
}

impl WindRoofRules for OtherCode {}
impl TimberRules for OtherCode {}

#[test]
fn a_lambda_that_the_code_does_not_give_refuses_the_lateral_forces_alone() {
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.0), state(SeismicLimitState::Damage, 1.0, 1.5)]);
    let silent = OtherCode { lambda: false, ..SILENT };
    let demand = |method, eccentricity| seismic_demand(&steel_frame(), &SeismicDemandInput { norm: &silent, eccentricity, ..input(&actions, &limits, method) });
    // The accidental torques are those of the lateral forces.
    for (method, eccentricity) in [(SeismicMethod::LateralForces, 0.0), (SeismicMethod::Spectrum, 0.05)] {
        let refused = demand(method, eccentricity).err();
        assert!(matches!(&refused, Some(AnalysisError::Norm { refusal }) if refusal.contains("lambda")), "{refused:?}");
    }
    demand(SeismicMethod::Spectrum, 0.0).expect("the modes need no λ");
}

#[test]
fn a_building_slower_than_the_spectrum_is_not_verified() {
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.0), state(SeismicLimitState::Damage, 1.0, 1.5)]);
    let mut slow = frame();
    // T = 0.897·√36 = 5.38 s, on spectra that end at 4 s.
    slow.materials[0].elastic_modulus /= 36.0;
    let beyond = |model: &AnalysisModel| {
        let demand = seismic_demand(model, &input(&actions, &limits, SeismicMethod::Spectrum)).expect("demand");
        let of =
            |issue: &SeismicIssue| if let SeismicIssue::PeriodBeyondSpectrum { axis, period, last } = issue { Some((*axis, *period, *last)) } else { None };
        demand.issues.iter().filter_map(of).collect::<Vec<_>>()
    };
    assert_eq!(beyond(&frame()), []);
    let found = beyond(&slow);
    assert_eq!((found.len(), found[0].0, found[0].2), (1, 0, 4.0));
    close(found[0].1, 6.0 * std::f64::consts::TAU * (WEIGHT / 9.81 / 4.5e6_f64).sqrt(), 1.0e-6);
}

#[test]
fn a_drift_limit_that_the_code_does_not_give_is_not_verified() {
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.0), state(SeismicLimitState::Damage, 1.0, 1.5)]);
    for method in [SeismicMethod::Spectrum, SeismicMethod::LateralForces] {
        let norm: &dyn NormPlugin = &SILENT;
        let demand = seismic_demand(&steel_frame(), &SeismicDemandInput { norm, ..input(&actions, &limits, method) }).expect("demand");
        assert_eq!(demand.limit_states.iter().map(|limit| limit.drifts.len()).sum::<usize>(), 0);
        assert!(demand.issues.contains(&SeismicIssue::DriftLimitNotGiven), "{:?}", demand.issues);
        let (kind, _) = SeismicIssue::DriftLimitNotGiven.check();
        assert_eq!(kind, VerificationKind::GlobalDrift);
    }
}

/// Without the rule no strength is checked, and the report names both limit states; what is asked of the drift stays.
#[test]
fn where_the_code_does_not_say_if_the_strength_is_due_it_is_not_verified() {
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.0), state(SeismicLimitState::Damage, 1.0, 1.5)]);
    let mute = OtherCode { strength: false, ..SILENT };
    for method in [SeismicMethod::Spectrum, SeismicMethod::LateralForces] {
        let open = |norm: &dyn NormPlugin| {
            let demand = seismic_demand(&steel_frame(), &SeismicDemandInput { norm, ..input(&actions, &limits, method) }).expect("demand");
            let report = verify_seismic(&demand, norm).expect("report");
            let named =
                |state| report.not_verified.iter().filter(|check| check.reason == UnverifiedReason::Seismic(SeismicIssue::StrengthNotGiven(state))).count();
            (demand.limit_states.iter().filter(|limit| limit.checks_strength).count(), named(SeismicLimitState::LifeSafety), named(SeismicLimitState::Damage))
        };
        assert_eq!((open(&mute), open(&SILENT)), ((0, 1, 1), (1, 0, 0)), "{method:?}");
    }
}

#[test]
fn limits_that_the_code_does_not_give_are_not_verified() {
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.0)]);
    let open = |norm: &dyn NormPlugin, method| {
        let demand = seismic_demand(&steel_frame(), &SeismicDemandInput { norm, ..input(&actions, &limits, method) }).expect("demand");
        assert_eq!(demand.limit_states[0].amplification, [1.0; 2]);
        let report = verify_seismic(&demand, &Ntc2018).expect("report");
        [SeismicIssue::ModalMassNotAssessed, SeismicIssue::LateralForcesNotAssessed, SeismicIssue::SecondOrderNotAssessed]
            .map(|issue| report.not_verified.iter().filter(|check| check.reason == UnverifiedReason::Seismic(issue)).count())
    };
    let silent = OtherCode { limits: false, ..SILENT };
    assert_eq!(open(&silent, SeismicMethod::Spectrum), [1, 0, 1]);
    assert_eq!(open(&silent, SeismicMethod::LateralForces), [0, 1, 1]);
    assert_eq!(open(&SILENT, SeismicMethod::Spectrum), [0; 3]);
}

#[test]
fn what_the_demand_does_not_cover_is_not_verified() {
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.0)]);
    let mut model = steel_frame();
    model.project.isolated = true;
    let demand = seismic_demand(&model, &input(&actions, &limits, SeismicMethod::Spectrum)).expect("demand");
    let report = verify_seismic(&demand, &Ntc2018).expect("report");
    assert!(report.entries.iter().all(|entry| entry.satisfied));
    assert!(!report.satisfied());
    assert_eq!(report.not_verified.len(), demand.issues.len());
    for (issue, kind, limit_state) in [
        (SeismicIssue::DriftNotAssessed(SeismicLimitState::Damage), VerificationKind::GlobalDrift, VerificationLimitState::Damage),
        (SeismicIssue::NotCarried(UncarriedAnalysis::Isolators), VerificationKind::SeismicAnalysis, VerificationLimitState::Seismic),
    ] {
        let check = report.not_verified.iter().find(|check| check.reason == UnverifiedReason::Seismic(issue)).expect("issue");
        assert_eq!((check.member, check.kind, check.limit_state), (None, kind, limit_state));
    }
    assert!(SeismicIssue::ModesLeftOut { axis: 0, missing: 0.0769 }.message().contains("7.7%"));
}

#[test]
fn displacements_at_the_limit_state_of_life_safety_are_multiplied_by_the_ductility() {
    // T1 = 0.897 s ≥ TC: μd = q = 1.2 ([7.3.9]) and dE = 1.2·V/k ([7.3.8]); θ = 0.08 asks for nothing.
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.2)]);
    let demand = seismic_demand(&frame(), &input(&actions, &limits, SeismicMethod::Spectrum)).expect("demand");
    close(demand.displacement(0, |results| results.displacements[1][0].abs()), 1.2 * SHEAR / 4.5e6, 1.0e-6);
}

#[test]
fn links_and_footings_read_the_seismic_demand() {
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.2), state(SeismicLimitState::Damage, 1.0, 1.0)]);
    let mut model = steel_frame();
    model.member_verification.get_mut(&0).expect("column").steel_link = Some(SteelLinkRotationInput {
        length: HEIGHT,
        plastic_moment_capacity: 100.0e3,
        plastic_shear_capacity: 100.0e3,
        end_moment_ratio: 0.0,
        rotation_demand: 0.0,
    });
    let verification = Some(FoundationVerificationData { width: 5.0, length: 5.0, capacity_pressure: 1.0e6 });
    model.node_foundations.insert(0, NodeFoundationData { verification, ..NodeFoundationData::default() });
    for method in [SeismicMethod::Spectrum, SeismicMethod::LateralForces] {
        let report = verify_seismic(&seismic_demand(&model, &input(&actions, &limits, method)).expect("demand"), &Ntc2018).expect("report");
        // Cantilever: chord u/h less half of the top rotation 1.5·u/h, u = μd·V/k with μd = q = 1.2.
        let link = report.entries.iter().find(|entry| entry.kind == VerificationKind::SteelLinkRotation).expect("link");
        close(link.values[0].value, 0.25 * 1.2 * SHEAR / 4.5e6 / HEIGHT, 1.0e-6);
        // Footing 5 × 5 m: N/B² + 6·M/B³ with N = 450 kN and M = V/2·h, inside the kern also with 405 kN.
        let footing = report.entries.iter().find(|entry| entry.node == Some(0) && entry.kind == VerificationKind::FoundationPressure).expect("footing");
        close(footing.values[1].value, 450.0e3 / 25.0 + 6.0 * SHEAR / 2.0 * HEIGHT / 125.0, 1.0e-6);
    }
}

#[test]
fn a_beam_gets_bars_for_the_seismic_moments_of_both_signs() {
    // Portal with fixed feet and equal sections: k = h/L = 0.6 and the ends of the beam take ±(V·h/2)·3k/(6k + 1), with a shear 2M/L.
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.0)]);
    let mut model = frame();
    model.members[2].releases = [[false; 3]; 2];
    model.project.material_data.insert(0, class_of("C25/30", &Ntc2018).expect("NTC 2018").expect("class").data);
    seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered");
    let moment = SHEAR * HEIGHT / 2.0 * 1.8 / 4.6;
    for method in [SeismicMethod::Spectrum, SeismicMethod::LateralForces] {
        let mut designed = model.clone();
        let mut demand = seismic_demand(&model, &input(&actions, &limits, method)).expect("demand");
        let designs = design_beams_with_seismic(&mut designed, &[], &mut demand, &Ntc2018).expect("designs").beams;
        assert_eq!(designs.len(), 1);
        close(designs[0].sagging, moment, 1.0e-2);
        close(designs[0].hogging, moment, 1.0e-2);
        close(designs[0].shear, 2.0 * moment / 5.0, 1.0e-2);
        assert_eq!(demand.model.member_reinforcement, designed.member_reinforcement);
    }
}

#[test]
fn a_column_without_strength_leaves_the_seismic_checks_of_the_others() {
    let mut model = steel_frame();
    let mut soft = model.project.material_data[&0];
    soft.yield_strength = 0.0;
    model.materials.push(model.materials[0].clone());
    model.project.material_data.insert(1, soft);
    model.members[0].material = 1;
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.0)]);
    let demand = seismic_demand(&model, &input(&actions, &limits, SeismicMethod::Spectrum)).expect("demand");
    let report = verify_seismic(&demand, &Ntc2018).expect("report");
    let open = report.not_verified.iter().find(|check| check.member == Some(0) && check.kind == VerificationKind::SteelElastic).expect("left open");
    assert!(open.reason.message().contains(&model.members[0].name));
    assert!(report.entries.iter().any(|entry| entry.member == 1 && entry.kind == VerificationKind::SteelPlastic));
}

/// Two alternative snows of 100 and 300 kN: the heavier gives the masses, and no combination has both.
#[test]
fn the_heavier_of_two_alternative_loads_gives_the_masses() {
    let mut model = frame();
    model.load_cases.insert(1, LoadCase { name: "Light".into(), self_weight_factor: 0.0 });
    model.exclusive_cases = [1, 2].map(|case| (case, "snow".to_string())).into();
    model.node_loads.iter_mut().filter(|load| load.case == 1).for_each(|load| load.case = 2);
    for node in [1, 3] {
        model.node_loads.push(NodeLoad { case: 1, node, force: V3::new(0.0, 0.0, -50.0e3), moment: V3::ZERO });
    }
    let [permanent, snow] = actions();
    let actions = [permanent, snow, CombinationAction { case: 2, ..snow }];
    let limits = [state(SeismicLimitState::LifeSafety, 2.0, 1.0)];
    let demand = seismic_demand(&model, &input(&actions, &limits, SeismicMethod::LateralForces)).expect("demand");
    let cases: Vec<Vec<usize>> = demand.gravity.iter().map(|item| item.terms.iter().map(|term| term.case).collect()).collect();
    assert_eq!(cases, [vec![0, 2], vec![0, 1], vec![0]]);
    let single = seismic_demand(&frame(), &input(&self::actions(), &limits, SeismicMethod::LateralForces)).expect("demand");
    let shear = |demand: &bimopen_structure::SeismicDemand| -> f64 {
        let first = demand.limit_states[0].combinations.start;
        let combined = bimopen_structure::combine_results(&demand.model.combinations[first], &demand.solved).expect("combined");
        combined.reactions.iter().map(|reaction| reaction[0]).sum()
    };
    assert!(shear(&single).abs() > 1.0);
    close(shear(&demand), shear(&single), 1.0e-9);
    // The combinations name the alternative that gave the masses, with both methods, and only where there is one.
    let spectrum = seismic_demand(&model, &input(&actions, &limits, SeismicMethod::Spectrum)).expect("demand");
    for demand in [&demand, &spectrum] {
        assert_eq!(demand.mass_cases(), [2]);
        assert!(demand.model.combinations.iter().all(|item| item.name.starts_with("SLV [masse: Q] ")), "{:?}", demand.model.combinations[0].name);
    }
    assert!(single.mass_cases().is_empty());
    assert_eq!(single.model.combinations[0].name, "SLV 1");
}

#[test]
fn shells_are_checked_in_every_state_of_the_spectrum() {
    // A strip 1 m wide, 2 m high and 20 cm thick held at its foot, with 100 kN at its top: V = 100·2/9.81 = 20.387 kN,
    // and the moment of the element, at mid-height, is V·1 m.
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.load_cases.push(LoadCase { name: "Q".into(), self_weight_factor: 0.0 });
    model.materials.push(Material { density: 0.0, poisson: 0.0, ..Material::concrete("Massless") });
    model.project.material_data.insert(0, class_of("C25/30", &Ntc2018).expect("NTC 2018").expect("class").data);
    for (y, z, support) in [(0.0, 0.0, Support::FIXED), (1.0, 0.0, Support::FIXED), (1.0, 2.0, Support::FREE), (0.0, 2.0, Support::FREE)] {
        node(&mut model, [0.0, y, z], support);
    }
    model.shells.push(Shell { name: "Striscia".into(), nodes: vec![0, 1, 2, 3], material: 0, thickness: 0.20, foundation: None });
    for top in [2, 3] {
        model.node_loads.push(NodeLoad { case: 0, node: top, force: V3::new(0.0, 0.0, -50.0e3), moment: V3::ZERO });
    }
    let mesh = ShellFaceReinforcementData { diameter: 0.012, spacing: [0.25; 2] };
    let base = ShellBaseReinforcementData { diameter: mesh.diameter, spacing: mesh.spacing, top: Some(mesh), ..Default::default() };
    model.project.shell_base_reinforcement.insert(0, base);
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.0)]);
    let input = SeismicDemandInput { modes: 2, eccentricity: 0.0, ..input(&actions, &limits, SeismicMethod::Spectrum) };
    let report = verify_seismic(&seismic_demand(&model, &input).expect("demand"), &Ntc2018).expect("report");
    let bent: Vec<_> = report.entries.iter().filter(|entry| entry.shell == Some(0) && entry.kind == VerificationKind::RcFlexure).collect();
    let greatest = |sign: f64| bent.iter().map(|entry| sign * entry.values[1].value).fold(0.0, f64::max);
    for sign in [1.0, -1.0] {
        close(greatest(sign), 100.0e3 * 2.0 / 9.81, 1.0e-3);
    }
}

#[test]
fn a_code_silent_on_the_vertical_component_leaves_it_not_verified() {
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.0)]);
    let issues = |norm: &dyn NormPlugin, vertical_declared| {
        let request = SeismicDemandInput { norm, vertical_declared, ..input(&actions, &limits, SeismicMethod::Spectrum) };
        let demand = seismic_demand(&frame(), &request).expect("demand");
        (demand.issues.contains(&SeismicIssue::VerticalNotAssessed), demand.vertical)
    };
    assert_eq!((issues(&SILENT, false), issues(&SILENT, true), issues(&Ntc2018, false)), ((true, false), (false, true), (false, false)));
}

#[test]
fn the_shares_and_the_masses_are_those_of_the_code() {
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.0)]);
    let demand = |norm: &dyn NormPlugin| seismic_demand(&frame(), &SeismicDemandInput { norm, ..input(&actions, &limits, SeismicMethod::Spectrum) });
    let half = demand(&OtherCode { share: Some(0.5), mass: Some(0.25), ..SILENT }).expect("demand");
    // A quarter of the mass: half the period and a quarter of the shear; half of it with y leading.
    close(half.limit_states[0].periods[0], std::f64::consts::PI * (WEIGHT / 9.81 / 4.5e6_f64).sqrt(), 1.0e-6);
    let shear = |leading| half.member(0, 0).expect("column").magnitudes(leading, 0.0).map(f64::abs)[1..3].iter().copied().fold(0.0, f64::max);
    close(shear(0), SHEAR / 4.0 / 2.0, 1.0e-6);
    close(shear(1), SHEAR / 4.0 / 4.0, 1.0e-6);
    for (code, missing) in [(OtherCode { share: None, ..SILENT }, "share of the components"), (OtherCode { mass: None, ..SILENT }, "masses of the loads")] {
        assert!(demand(&code).expect_err("refused").message().contains(missing));
    }
}

#[test]
fn a_prestress_pushes_down_and_has_no_mass() {
    // NTC 2018 [2.5.7] has no P, [2.5.5] has it: 200 kN more on the columns, the same period.
    let mut model = frame();
    model.load_cases.push(LoadCase { name: "P".into(), self_weight_factor: 0.0 });
    for node in [1, 3] {
        model.node_loads.push(NodeLoad { case: 2, node, force: V3::new(0.0, 0.0, -100.0e3), moment: V3::ZERO });
    }
    let actions = [actions().as_slice(), &[CombinationAction::explicit(2, ActionKind::Prestress, PsiFactors::default(), 1.0, 1.0)]].concat();
    let limits = [state(SeismicLimitState::LifeSafety, 2.0, 1.0)];
    let demand = seismic_demand(&model, &input(&actions, &limits, SeismicMethod::Spectrum)).expect("demand");
    close(demand.limit_states[0].periods[0], 2.0 * std::f64::consts::PI * (WEIGHT / 9.81 / 4.5e6_f64).sqrt(), 1.0e-6);
    close(demand.vertical_loads[0].reactions[0][2], 550.0e3, 1.0e-6);
}

#[test]
fn the_demand_of_a_project_takes_the_spectra_of_its_site() {
    let mut registry = NormRegistry::default();
    registry.register(Ntc2018).expect("NTC 2018");
    let mut model = frame();
    model.project.spectrum =
        ResponseSpectrum { points: [0.01, 4.0].map(|period| SpectrumPoint { period, pseudo_acceleration: 99.0 }).to_vec(), damping_ratio: 0.05 };
    assert_eq!(SeismicSite::of(&model, &registry).err(), Some(Refusal::missing("seismic hazard of the site")));
    // q = 2.5·0.8 = 2 along x, irregular in elevation.
    model.project.q_from_code = true;
    model.project.behaviour[0].q0 = 2.5;
    model.project.behaviour[1].q0 = 2.5;
    model.project.regular_elevation = false;
    let hazard = SiteHazard { ag: 2.0, f0: 2.5, tc_star: 0.3 };
    model.project.site_hazards = vec![
        LimitStateHazard { limit_state: SeismicLimitState::LifeSafety, hazard, behaviour: None },
        LimitStateHazard { limit_state: SeismicLimitState::Damage, hazard: SiteHazard { ag: 1.0, ..hazard }, behaviour: Some([1.5, 1.2]) },
    ];
    let model: AnalysisModel = serde_json::from_str(&serde_json::to_string(&model).expect("saved")).expect("reopened");
    let site = SeismicSite::of(&model, &registry).expect("site");
    assert_eq!(site.limit_states.iter().map(|action| action.behaviour).collect::<Vec<_>>(), [[2.0, 2.0, 1.5], [1.5, 1.2, 1.2]]);
    assert!((site.model.project.spectrum.evaluate(0.2).expect("plateau") - 5.0).abs() < 1.0e-12);
    let actions = actions();
    let request = SeismicDemandInput { norm: site.norm.as_ref(), ..input(&actions, &site.limit_states, SeismicMethod::Spectrum) };
    let demand = seismic_demand(&site.model, &request).expect("demand");
    // Rigid ground, T = 0.897 s beyond TC = 0.3 s: Sd = 2·2.5·(0.3/T)/2, over dE = μd·m·Sd/k with μd = q = 2.
    let period = std::f64::consts::TAU * (WEIGHT / 9.81 / 4.5e6).sqrt();
    let expected = 2.0 * WEIGHT / 9.81 * (2.5 * 0.3 / period) / 4.5e6;
    // θ = P·dE/(V·h) with dE = μd·V/k: 2·P/(k·h) = 0.133, between 0.1 and 0.2: 1/(1 − θ).
    let theta = 2.0 * WEIGHT / (4.5e6 * HEIGHT);
    close(demand.displacement(0, |results| results.displacements[1][0].abs()), expected / (1.0 - theta), 1.0e-3);
}

/// From the bytes of a project to the report: every number of the analysis comes from the file and from the code it names.
#[test]
fn a_saved_project_is_verified_for_the_earthquake_of_its_site() {
    let mut registry = NormRegistry::default();
    registry.register(Ntc2018).expect("NTC 2018");
    let verified = |model: &AnalysisModel| {
        let model = from_bytes(&to_bytes(model).expect("saved")).expect("reopened");
        verify_project_seismic(&model, &registry, Settings::default())
    };
    let refused = |model: &AnalysisModel| verified(model).expect_err("refused").message();
    let mut model = steel_frame();
    assert!(refused(&model).contains("seismic hazard of the site"));
    let hazard = SiteHazard { ag: 2.0, f0: 2.5, tc_star: 0.3 };
    model.project.site_hazards = vec![
        LimitStateHazard { limit_state: SeismicLimitState::LifeSafety, hazard, behaviour: None },
        LimitStateHazard { limit_state: SeismicLimitState::Damage, hazard: SiteHazard { ag: 0.5, ..hazard }, behaviour: None },
    ];
    assert!(refused(&model).contains("seismic analysis of the project"));
    let case = |case, kind, category| CaseAction { case, kind, category, storey_factor: None };
    model.project.seismic_analysis = Some(SeismicAnalysisData {
        actions: vec![case(0, ActionKind::PermanentStructural, None), case(1, ActionKind::Variable, None)],
        method: SeismicMethod::Spectrum,
        modes: 1,
        vertical_declared: false,
        irregular_infills: false,
        infill: DriftLimitKind::FragileRigid,
    });
    assert!(refused(&model).contains("category of use of the load case 2"));
    // Dwellings, ψ2 = 0.3: the 900 kN of the frame.
    model.project.seismic_analysis.as_mut().expect("choices").actions[1].category = Some(UseCategory::A);
    let (demand, report) = verified(&model).expect("verified");
    assert!(report.not_verified.is_empty(), "{:?}", report.not_verified);
    // Rigid ground, q = 1, T = 0.897 s between TC = 0.3 s and TD: Sd = ag·2.5·0.3/T, on a spectrum sampled every 0.05 s.
    let period = std::f64::consts::TAU * (WEIGHT / 9.81 / 4.5e6).sqrt();
    let acceleration = |ag: f64| ag * 2.5 * 0.3 / period;
    let entry = |kind, station: f64| report.entries.iter().find(|entry| entry.member == 0 && entry.kind == kind && entry.station == station).expect("checked");
    let stress = 450.0e3 / 0.09 + WEIGHT * acceleration(2.0) / 9.81 / 2.0 * HEIGHT / 0.00675;
    let foot = entry(VerificationKind::SteelPlastic, 0.0);
    close(foot.utilization, stress / (275.0e6 / 1.05), 2.0e-3);
    assert_eq!(foot.limit_state, VerificationLimitState::Seismic);
    let drift = report.entries.iter().find(|entry| entry.kind == VerificationKind::GlobalDrift).expect("drift");
    close(drift.utilization, WEIGHT / 9.81 * acceleration(0.5) / 4.5e6 / HEIGHT / 0.005, 2.0e-3);
    // The names of the combinations of the project keep their place.
    assert!(demand.model.combinations.starts_with(&model.combinations));
    // A code that is not registered is refused by name, and NTC 2018 does not take its place.
    model.project.norm_id = "en.eurocode".into();
    assert!(refused(&model).contains("en.eurocode"));
}

/// The steel frame with dwellings on it, as saved: 0 the permanent loads, 1 the variable ones.
fn saved_frame() -> AnalysisModel {
    let mut model = steel_frame();
    let hazard = SiteHazard { ag: 2.0, f0: 2.5, tc_star: 0.3 };
    model.project.site_hazards = [SeismicLimitState::LifeSafety, SeismicLimitState::Damage]
        .map(|limit_state| LimitStateHazard {
            limit_state,
            hazard: SiteHazard { ag: if limit_state == SeismicLimitState::Damage { 0.5 } else { 2.0 }, ..hazard },
            behaviour: None,
        })
        .into();
    model.project.seismic_analysis = Some(SeismicAnalysisData {
        actions: vec![
            CaseAction { case: 0, kind: ActionKind::PermanentStructural, category: None, storey_factor: None },
            CaseAction { case: 1, kind: ActionKind::Variable, category: Some(UseCategory::A), storey_factor: None },
        ],
        method: SeismicMethod::Spectrum,
        modes: 1,
        vertical_declared: false,
        irregular_infills: false,
        infill: DriftLimitKind::FragileRigid,
    });
    model
}

fn checked(model: &AnalysisModel, code: impl NormPlugin + 'static) -> Result<(SeismicDemand, VerificationReport), AnalysisError> {
    let mut registry = NormRegistry::default();
    registry.register(code).expect("registered");
    verify_project_seismic(model, &registry, Settings::default())
}

/// The masses of the Eurocodes, whose module has no spectra yet, on the hazards of NTC 2018.
struct EurocodeMasses;

impl NormPlugin for EurocodeMasses {
    fn descriptor(&self) -> NormDescriptor {
        Ntc2018.descriptor()
    }
}

impl CombinationRules for EurocodeMasses {
    fn combination_action(&self, case: usize, kind: ActionKind, psi: PsiFactors) -> Answer<CombinationAction> {
        Eurocode::default().combination_action(case, kind, psi)
    }

    fn use_category_factors(&self, category: UseCategory) -> Answer<PsiFactors> {
        Eurocode::default().use_category_factors(category)
    }

    fn action_factor(&self, action: &CombinationAction, rule: CombinationRule, leading: bool) -> Answer<f64> {
        Eurocode::default().action_factor(action, rule, leading)
    }
}

impl SeismicRules for EurocodeMasses {
    fn strength_due(&self, usage: UsageClass, limit_state: SeismicLimitState) -> Answer<bool> {
        Eurocode::default().strength_due(usage, limit_state)
    }

    fn topographic_factor(&self, category: &ChoiceId) -> Answer<f64> {
        Ntc2018.topographic_factor(category)
    }

    fn limit_state_spectra(&self, limit_state: SeismicLimitState, structural: Option<&ChoiceId>, behaviour: [f64; 2]) -> Answer<LimitStateSpectra> {
        Ntc2018.limit_state_spectra(limit_state, structural, behaviour)
    }

    fn horizontal_spectrum_shape(&self, hazard: SiteHazard, soil: &ChoiceId, topographic: f64) -> Answer<SpectrumShape> {
        Ntc2018.horizontal_spectrum_shape(hazard, soil, topographic)
    }

    fn vertical_spectrum_shape(&self, hazard: SiteHazard, soil: &ChoiceId, topographic: f64) -> Answer<SpectrumShape> {
        Ntc2018.vertical_spectrum_shape(hazard, soil, topographic)
    }

    fn spectral_acceleration(&self, shape: &SpectrumShape, hazard: SiteHazard, kind: SpectrumKind, period: f64) -> Answer<f64> {
        Ntc2018.spectral_acceleration(shape, hazard, kind, period)
    }

    fn elevation_regularity_factor(&self, regular: bool, _: bool) -> Answer<f64> {
        Eurocode::default().elevation_regularity_factor(regular, false)
    }

    fn directional_share(&self) -> Answer<f64> {
        Eurocode::default().directional_share()
    }

    fn accidental_eccentricity(&self, irregular_infills: bool) -> Answer<f64> {
        Eurocode::default().accidental_eccentricity(irregular_infills)
    }

    fn seismic_mass_factor(&self, action: &CombinationAction) -> Answer<f64> {
        Eurocode::default().seismic_mass_factor(action)
    }

    fn modal_mass(&self) -> Answer<ModalMass> {
        Eurocode::default().modal_mass()
    }

    fn admits_lateral_forces(&self, period: f64, corners: [f64; 2], regular: bool) -> Answer<bool> {
        Eurocode::default().admits_lateral_forces(period, corners, regular)
    }

    fn static_seismic_lambda(&self, period: f64, characteristic_period: Option<f64>, levels: usize) -> Answer<f64> {
        Eurocode::default().static_seismic_lambda(period, characteristic_period, levels)
    }

    fn second_order(&self, theta: f64) -> Answer<SecondOrder> {
        Eurocode::default().second_order(theta)
    }

    fn displacement_ductility(&self, behaviour_factor: f64, period: f64, corner_period: f64) -> Answer<f64> {
        Eurocode::default().displacement_ductility(behaviour_factor, period, corner_period)
    }
}

impl ActionRules for EurocodeMasses {}
impl ExistingBuildingRules for EurocodeMasses {}
impl CapacityDesignRules for EurocodeMasses {}
impl CompositeRules for EurocodeMasses {}
impl SlabRules for EurocodeMasses {}
impl MasonryRules for EurocodeMasses {}
impl SteelRules for EurocodeMasses {}
impl SteelDesignRules for EurocodeMasses {}
impl DeformationRules for EurocodeMasses {}
impl ConcreteRules for EurocodeMasses {}
impl ConcreteMemberRules for EurocodeMasses {}
impl DetailingRules for EurocodeMasses {}
impl DurabilityRules for EurocodeMasses {}
impl MaterialRules for EurocodeMasses {}
impl FoundationRules for EurocodeMasses {}
impl NonlinearRules for EurocodeMasses {}
impl LateralForceRules for EurocodeMasses {
    fn lateral_force_shape(&self, height: f64) -> Answer<f64> {
        Eurocode::default().lateral_force_shape(height)
    }
}

impl WindRoofRules for EurocodeMasses {}
impl TimberRules for EurocodeMasses {}

#[test]
fn the_storey_factor_of_a_load_reaches_the_masses_of_the_eurocodes() {
    let mut model = saved_frame();
    // Not given, nothing is guessed.
    let refusal = checked(&model, EurocodeMasses).expect_err("refused").message();
    assert!(refusal.contains("φ of EN 1998-1 table 4.2"), "{refusal}");
    model.project.seismic_analysis.as_mut().expect("choices").actions[1].storey_factor = Some(0.5);
    let reopened = from_bytes(&to_bytes(&model).expect("saved")).expect("reopened");
    let (demand, _) = checked(&reopened, EurocodeMasses).expect("verified");
    // 810 + 0.5·0.3·300 = 855 kN.
    close(demand.limit_states[0].periods[0], std::f64::consts::TAU * (855.0e3 / 9.81 / 4.5e6_f64).sqrt(), 1.0e-6);
}

#[test]
fn a_loaded_case_that_nobody_listed_is_named() {
    let mut model = saved_frame();
    let load = model.node_loads.iter().find(|load| load.case == 1).cloned().expect("variable load");
    for name in ["Q2", "empty", "weight"] {
        model.load_cases.push(LoadCase { name: name.into(), self_weight_factor: if name == "weight" { 1.0 } else { 0.0 } });
    }
    model.node_loads.push(NodeLoad { case: 2, ..load });
    let (demand, report) = checked(&model, Ntc2018).expect("verified");
    assert_eq!(demand.issues, [2, 4].map(|case| SeismicIssue::CaseNotListed { case }));
    let messages: Vec<_> = report.not_verified.iter().map(|check| check.reason.message()).collect();
    assert!(messages.iter().any(|message| message.contains("Condizione di carico 3")), "{messages:?}");
}

#[test]
fn a_case_listed_twice_or_out_of_range_is_refused_by_name() {
    for (case, message) in [(1, "load case 2 listed twice"), (2, "load case 3 of the seismic analysis")] {
        let mut model = saved_frame();
        let listed = &mut model.project.seismic_analysis.as_mut().expect("choices").actions;
        listed.push(CaseAction { case, kind: ActionKind::PermanentNonStructural, category: None, storey_factor: None });
        let refusal = checked(&model, Ntc2018).expect_err("refused").message();
        assert!(refusal.contains(message), "{refusal}");
    }
}

#[test]
fn a_structural_behaviour_bounds_the_q_of_the_project_and_agrees_with_its_checks() {
    let mut registry = NormRegistry::default();
    registry.register(Ntc2018).expect("NTC 2018");
    let mut model = frame();
    let hazard = SiteHazard { ag: 2.0, f0: 2.5, tc_star: 0.3 };
    model.project.site_hazards = vec![LimitStateHazard { limit_state: SeismicLimitState::LifeSafety, hazard, behaviour: None }];
    let behaviour = |model: &AnalysisModel| SeismicSite::of(model, &registry).map(|site| site.limit_states[0].behaviour);
    // Nothing is said: the q of 1.2 is kept.
    (model.project.qx, model.project.qy) = (1.2, 1.2);
    assert_eq!(behaviour(&model), Ok([1.2, 1.2, 1.5]));
    model.project.structural_behaviour = Some("dissipative".into());
    assert!(matches!(behaviour(&model), Err(Refusal::NotAdmitted { .. })));
    model.project.structural_behaviour = Some("non-dissipative".into());
    assert!(matches!(behaviour(&model), Err(Refusal::InvalidDatum { .. })), "the checks still dissipate");
    model.project.non_dissipative = true;
    assert_eq!(behaviour(&model), Ok([1.0, 1.0, 1.5]));
    model.project.site_hazards[0].behaviour = Some([1.5, 1.5]);
    assert_eq!(behaviour(&model), Ok([1.5; 3]));
    // Without the SLV there is no spectrum for the walls, rather than that of another state.
    model.project.site_hazards[0] = LimitStateHazard { limit_state: SeismicLimitState::Damage, hazard, behaviour: None };
    assert!(SeismicSite::of(&model, &registry).expect("site").model.project.spectrum.points.is_empty());
}

#[test]
fn a_wall_of_shells_is_bent_by_the_spectrum_as_a_whole() {
    // 2 m long, 2 m high, two shells by two, 200 kN at its top: V = 200·2/9.81 = 40.77 kN and M = V·2 m at the foot, but for
    // the little mass of the higher modes.
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.load_cases.push(LoadCase { name: "Q".into(), self_weight_factor: 0.0 });
    model.materials.push(Material { density: 0.0, ..Material::concrete("Massless") });
    model.project.material_data.insert(0, class_of("C25/30", &Ntc2018).expect("covered").expect("class").data);
    for z in [0.0, 1.0, 2.0] {
        for x in [0.0, 1.0, 2.0] {
            let index = node(&mut model, [x, 0.0, z], if z == 0.0 { Support::FIXED } else { Support { uy: true, ..Support::FREE } });
            if z == 2.0 {
                let force = V3::new(0.0, 0.0, if x == 1.0 { -100.0e3 } else { -50.0e3 });
                model.node_loads.push(NodeLoad { case: 0, node: index, force, moment: V3::ZERO });
            }
        }
    }
    for first in [0, 1, 3, 4] {
        let index = model.shells.len();
        model.shells.push(Shell {
            name: format!("W{index}"),
            nodes: vec![first, first + 1, first + 4, first + 3],
            material: 0,
            thickness: 0.20,
            foundation: None,
        });
        let [vertical_diameter, horizontal_diameter] = [0.012, 0.008];
        let bars =
            ShellWallBaseReinforcementData { vertical_diameter, vertical_spacing: 0.2, horizontal_diameter, horizontal_spacing: 0.2, ..Default::default() };
        model.project.shell_wall_base_reinforcement.insert(index, bars);
    }
    let (actions, limits) = (actions(), [state(SeismicLimitState::LifeSafety, 2.0, 1.0)]);
    let input = SeismicDemandInput { modes: 4, eccentricity: 0.0, ..input(&actions, &limits, SeismicMethod::Spectrum) };
    let report = verify_seismic(&seismic_demand(&model, &input).expect("demand"), &Ntc2018).expect("report");
    let foot = |entry: &&bimopen_structure::VerificationEntry| {
        entry.shell == Some(0) && entry.station == 0.0 && entry.kind == VerificationKind::RcFlexure && !entry.formula.contains("Faccia")
    };
    let greatest = report.entries.iter().filter(foot).map(|entry| entry.values[1].value.abs()).fold(0.0, f64::max);
    close(greatest, 200.0e3 * 2.0 / 9.81 * 2.0, 1.0e-2);
}
