// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Nonlinear static analysis of sway frames, by hand from the capacity curve to the checks at the target displacement.
//! NTC 2018 §7.3.4.2, Circolare 7/2019 §C7.3.4.2.
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::i18n::{Lang, add_catalogs, tr_in};
use bimopen_structure::{
    ActionKind, AnalysisModel, CapacityPoint, CombinationAction, CurveEnd, DriftLimitKind, EquivalentBilinear, LimitStateDemand, LoadCase, Material,
    MaterialData, MaterialKind, MemberVerificationData, NodeLoad, PlasticHingeData, PsiFactors, PushoverDistribution, ResponseSpectrum, RigidLink,
    RigidLinkKind, Section, SeismicAction, SeismicDemand, SeismicDemandInput, SeismicIssue, SeismicLimitState, SeismicMethod, Settings, SpectrumPoint, Support,
    UncarriedAnalysis, UniaxialKind, UniaxialMaterial, VerificationKind, VerificationLimitState, member_forces_at_combined, plastic_hinge_model,
    seismic_demand, verify_seismic,
};
use bimopen_structure_norm_api::{NonlinearRules, NormPlugin};
use bimopen_structure_norm_eurocode::Eurocode;
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use common::{close, member, node};

const HEIGHT: f64 = 3.0;
/// 30.0e9·0.3⁴/12.
const EI: f64 = 2.025e7;
/// Weight of a floor, and its mass.
const WEIGHT: f64 = 900.0e3;
const MASS: f64 = WEIGHT / 9.81;
const YIELD: f64 = 150.0e3;

/// A hinge of stiffness k that yields at 150 kNm and goes on for 0.02 rad to `last`.
fn hinge(stiffness: f64, last: f64) -> UniaxialMaterial {
    let d1 = YIELD / stiffness;
    UniaxialMaterial {
        kind: UniaxialKind::Bilinear,
        yield_deformation: d1,
        yield_force: YIELD,
        end_deformation: d1 + 0.02,
        end_force: last,
        ..Default::default()
    }
}

fn blank() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { elastic_modulus: 30.0e9, density: 0.0, ..Material::concrete("Massless") });
    model.sections.push(Section::rectangular("Square", 0.3, 0.3));
    model
}

/// Storeys of two columns joined by a beam hinged at both ends, moving in the plane x-z.
fn frame(storeys: usize, head: Support) -> AnalysisModel {
    let mut model = blank();
    for x in [0.0, 5.0] {
        node(&mut model, [x, 0.0, 0.0], Support::FIXED);
    }
    for storey in 1..=storeys {
        for x in [0.0, 5.0] {
            let top = node(&mut model, [x, 0.0, HEIGHT * storey as f64], head);
            model.node_loads.push(NodeLoad { case: 0, node: top, force: V3::new(0.0, 0.0, -WEIGHT / 2.0), moment: V3::ZERO });
            member(&mut model, top - 2, top, 0);
        }
        let beam = member(&mut model, 2 * storey, 2 * storey + 1, 0);
        model.members[beam].releases = [[false, true, true]; 2];
    }
    model
}

/// Cantilever columns with a hinge at the foot as flexible as the column: a top force F moves the head by F·h³/3EI and turns
/// the foot by F·h·h/(3EI/h), so K = 2·(3EI/h³)/2 = 2.25e6 N/m. The strength is 2·150/3 = 100 kN.
fn one_storey(last: f64) -> AnalysisModel {
    let mut model = frame(1, Support { uy: true, rx: true, rz: true, ..Support::FREE });
    model.project.uniaxial_materials = vec![hinge(3.0 * EI / HEIGHT, last)];
    for column in [0, 1] {
        model.project.member_plastic_hinges.insert(column, PlasticHingeData { end: 0, dof: 4, material: 0 });
    }
    model
}
const STIFFNESS: f64 = 3.0 * EI / 27.0;
const STRENGTH: f64 = 100.0e3;

fn state(limit_state: SeismicLimitState, acceleration: f64, tc: f64) -> SeismicAction {
    let flat = ResponseSpectrum { points: [0.01, 4.0].map(|period| SpectrumPoint { period, pseudo_acceleration: acceleration }).to_vec(), damping_ratio: 0.05 };
    let q = if limit_state == SeismicLimitState::LifeSafety { 3.0 } else { 1.0 };
    let design = flat.points.iter().map(|point| SpectrumPoint { pseudo_acceleration: point.pseudo_acceleration / q, ..*point }).collect();
    let design = ResponseSpectrum { points: design, damping_ratio: 0.05 };
    let elastic = [flat.clone(), flat];
    SeismicAction { limit_state, spectra: [design.clone(), design.clone(), design], elastic, behaviour: [q, q, 1.0], ag: 2.0, corner_periods: [tc, 3.0] }
}

fn permanent() -> [CombinationAction; 1] {
    [CombinationAction::explicit(0, ActionKind::PermanentStructural, PsiFactors { psi0: 0.0, psi1: 0.0, psi2: 0.0 }, 1.3, 1.0)]
}

fn demand_of(model: &AnalysisModel, limit_states: &[SeismicAction], modes: usize) -> SeismicDemand {
    demand_with(model, &permanent(), limit_states, modes)
}

fn demand_with(model: &AnalysisModel, actions: &[CombinationAction], limit_states: &[SeismicAction], modes: usize) -> SeismicDemand {
    demand_by(&Ntc2018, model, actions, limit_states, modes)
}

fn demand_by(norm: &dyn NormPlugin, model: &AnalysisModel, actions: &[CombinationAction], limit_states: &[SeismicAction], modes: usize) -> SeismicDemand {
    let input = SeismicDemandInput {
        actions,
        limit_states,
        method: SeismicMethod::Pushover,
        modes,
        vertical_declared: false,
        eccentricity: 0.05,
        infill: DriftLimitKind::FragileRigid,
        norm,
        settings: Settings::default(),
    };
    seismic_demand(model, &input).expect("demand")
}

/// The bending moment at the foot of a column.
fn foot_moment(demand: &SeismicDemand, limit: &LimitStateDemand, run: usize, column: usize) -> f64 {
    let combination = &demand.model.combinations[limit.combinations.start + run];
    let forces = member_forces_at_combined(&demand.model, combination, &demand.solved, column, 0.0).expect("forces");
    forces.moment_y.hypot(forces.moment_z)
}

#[test]
fn the_bilinear_system_of_a_curve_that_descends() {
    // Fbu = 100, elastic line through 60 at 0.03: k = 2000. The curve falls below 85 at 0.05 + 0.04·15/40 = 0.065.
    let curve = [(0.0, 0.0), (0.03, 60.0), (0.05, 100.0), (0.09, 60.0)].map(|(displacement, shear)| CapacityPoint { displacement, shear });
    let rule = Ntc2018.bilinear_rule().expect("rule");
    let system = EquivalentBilinear::new(&curve, 1.25, 8.0, rule).expect("system");
    // Area to 0.065: 2.5 + 0.015·92.5 = 3.8875 = Fy·(0.065 − Fy/4000), Fy = 130 − √(16900 − 15550).
    close(system.stiffness, 2000.0, 1.0e-12);
    close(system.ultimate, 0.065 / 1.25, 1.0e-12);
    close(system.yield_force, (130.0 - 1350.0_f64.sqrt()) / 1.25, 1.0e-12);
    close(system.period, 2.0 * std::f64::consts::PI * (8.0_f64 / 2000.0).sqrt(), 1.0e-12);
    // T* = 0.3974 s and Se = 15: d*e = 15·8/2000 = 0.06, q* = 15·8/F*y = 1.6085.
    let flat = ResponseSpectrum { points: [0.01, 4.0].map(|period| SpectrumPoint { period, pseudo_acceleration: 15.0 }).to_vec(), damping_ratio: 0.05 };
    let long = system.demand(&flat, 0.3, &Ntc2018).expect("long period");
    let q = 120.0 / system.yield_force;
    close(long.reduction, q, 1.0e-12);
    close(long.equivalent, 0.06, 1.0e-12);
    close(long.control, 0.075, 1.0e-12);
    let short = system.demand(&flat, 0.6, &Ntc2018).expect("short period");
    close(short.equivalent, 0.06 / q * (1.0 + (q - 1.0) * 0.6 / system.period), 1.0e-12);
    // Below its strength the system stays elastic whatever the period.
    let weak = ResponseSpectrum { points: flat.points.iter().map(|point| SpectrumPoint { pseudo_acceleration: 5.0, ..*point }).collect(), ..flat };
    close(system.demand(&weak, 0.6, &Ntc2018).expect("elastic").equivalent, 0.02, 1.0e-12);
    assert!(EquivalentBilinear::new(&curve[..1], 1.0, 1.0, rule).is_err());
}

#[test]
fn one_storey_follows_the_descending_branch_to_its_target() {
    let model = one_storey(YIELD / 2.0);
    let limits = [state(SeismicLimitState::LifeSafety, 1.3, 0.4), state(SeismicLimitState::Damage, 0.5, 0.4), state(SeismicLimitState::Collapse, 1.3, 2.0)];
    let demand = demand_of(&model, &limits, 1);
    let limit = &demand.limit_states[0];
    // Two distributions and two senses; no plan depth, so no eccentricity.
    assert_eq!(limit.pushover.len(), 4);
    // A hinge loses 3750 kNm/rad: 15 % of the strength after 0.006 rad, when the columns are back to 0.85·100 kN/4500 kN/m.
    let first = STRENGTH / STIFFNESS;
    let last = 0.85 * STRENGTH / (2.0 * STIFFNESS) + (YIELD / (3.0 * EI / HEIGHT) + 0.006) * HEIGHT;
    // d* = Se·m/K = 0.0530 m is past the peak: V falls in a line between the two.
    let target = 1.3 * MASS / STIFFNESS;
    let shear = STRENGTH * (1.0 - 0.15 * (target - first) / (last - first));
    for (index, run) in limit.pushover.iter().enumerate() {
        assert_eq!((run.axis, run.end), (0, CurveEnd::StrengthLost));
        assert_eq!(run.curve.len(), 3);
        close(run.curve[1].displacement, first, 1.0e-6);
        close(run.curve[1].shear, STRENGTH, 1.0e-6);
        close(run.curve[2].displacement, last, 1.0e-6);
        close(run.curve[2].shear, 0.85 * STRENGTH, 1.0e-6);
        close(run.bilinear.participation, 1.0, 1.0e-6);
        close(run.bilinear.mass, MASS, 1.0e-6);
        close(run.demand.control, target, 1.0e-6);
        close(foot_moment(&demand, limit, index, 0), shear / 2.0 * HEIGHT, 1.0e-6);
        close(run.rotations[0].abs(), (target - shear / (2.0 * STIFFNESS)) / HEIGHT, 1.0e-6);
        let combination = &demand.model.combinations[limit.combinations.start + index];
        let head: f64 = combination
            .terms
            .iter()
            .map(|term| term.factor * demand.solved.iter().find(|(case, _)| *case == term.case).expect("case").1.displacements[2][0])
            .sum();
        close(head, if run.positive { target } else { -target }, 1.0e-6);
    }
    // T1 above 1.3·TC: the storey forces of the dynamic analysis are mandatory.
    let kinds = [0, 2].map(|run| limit.pushover[run].distribution);
    assert_eq!(kinds, [PushoverDistribution::StoreyForces, PushoverDistribution::UniformAcceleration]);
    // Drift at the SLD, without q: 0.5·m/K over 3 m against 0.005.
    close(demand.limit_states[1].drifts[0].check.utilization, 0.5 * MASS / STIFFNESS / HEIGHT / 0.005, 1.0e-6);
    // θ = P·d/(V·h) = 0.175 and the analysis is of first order.
    let theta = WEIGHT * target / (shear * HEIGHT);
    close(limit.second_order[0][0].theta, theta, 1.0e-6);
    assert!(
        demand.issues.iter().any(|issue| matches!(issue, SeismicIssue::PushoverSecondOrder { axis: 0, theta: found, .. } if (found - theta).abs() < 1.0e-6))
    );
    assert!(!demand.issues.contains(&SeismicIssue::NotCarried(UncarriedAnalysis::Pushover)), "{:?}", demand.issues);
    // With TC = 2 s the short period asks for 0.0597 m, more than the ultimate 0.0591 m.
    let collapse = &demand.limit_states[2].pushover[0];
    let area = STRENGTH * first / 2.0 + 0.925 * STRENGTH * (last - first);
    let yielding = STIFFNESS * (last - (last * last - 2.0 * area / STIFFNESS).sqrt());
    let (q, period) = (1.3 * MASS / yielding, 2.0 * std::f64::consts::PI * (MASS / STIFFNESS).sqrt());
    close(collapse.demand.control, target / q * (1.0 + (q - 1.0) * 2.0 / period), 1.0e-6);
    let report = verify_seismic(&demand, &Ntc2018).expect("report");
    let entry = |limit_state, node: bool| {
        let of = |entry: &&bimopen_structure::VerificationEntry| {
            (entry.kind, entry.limit_state, entry.node.is_some()) == (VerificationKind::SeismicAnalysis, limit_state, node)
        };
        report.entries.iter().find(of).expect("entry")
    };
    let displacement = entry(VerificationLimitState::Collapse, true);
    close(displacement.utilization, collapse.demand.control / last, 1.0e-6);
    assert!(displacement.utilization > 1.0 && !displacement.satisfied);
    assert!(!entry(VerificationLimitState::Collapse, false).satisfied, "the target is past the curve");
    let hinge = entry(VerificationLimitState::Seismic, false);
    close(hinge.utilization, limit.pushover[0].rotations[0].abs() / model.project.uniaxial_materials[0].end_deformation, 1.0e-6);
    assert!(hinge.satisfied && entry(VerificationLimitState::Seismic, true).satisfied);
}

/// Two storeys that fail in the lower one.
fn soft_storey() -> AnalysisModel {
    // Heads that do not turn: 12EI/h³ each column. Hinges of 6EI/h at both ends of the lower ones halve theirs, so that
    // k1 = 9e6 = k and k2 = 2k. With equal masses λ² − 5λ + 2 = 0 and φ = (2/(3 − λ), 1).
    let mut model = frame(2, Support { uy: true, rx: true, ry: true, rz: true, ..Support::FREE });
    model.project.uniaxial_materials = vec![hinge(6.0 * EI / HEIGHT, YIELD)];
    for column in [0, 1] {
        model.project.member_plastic_hinges.insert(column, PlasticHingeData { end: 0, dof: 4, material: 0 });
        model.project.member_further_hinges.insert(column, vec![PlasticHingeData { end: 1, dof: 4, material: 0 }]);
    }
    model
}

#[test]
fn two_storeys_have_two_distributions_and_a_soft_storey() {
    let model = soft_storey();
    let k = 12.0 * EI / 27.0;
    let lambda = (5.0 - 17.0_f64.sqrt()) / 2.0;
    let low = 2.0 / (3.0 - lambda);
    let demand = demand_of(&model, &[state(SeismicLimitState::LifeSafety, 2.5, 0.8), state(SeismicLimitState::Collapse, 2.5, 0.8)], 2);
    let limit = &demand.limit_states[0];
    close(limit.periods[0], 2.0 * std::f64::consts::PI * (MASS / (k * lambda)).sqrt(), 1.0e-6);
    let kinds: Vec<_> = limit.pushover.iter().map(|run| (run.distribution, run.positive)).collect();
    let (mode, uniform) = (PushoverDistribution::FundamentalMode, PushoverDistribution::UniformAcceleration);
    assert_eq!(kinds, [(mode, true), (mode, false), (uniform, true), (uniform, false)]);
    let participation = (1.0 + low) / (1.0 + low * low);
    // Strength: four hinges of 150 kNm over 3 m.
    let strength = 4.0 * YIELD / HEIGHT;
    for (index, run) in limit.pushover.iter().enumerate() {
        // Share of the base shear in the upper storey.
        let upper = if run.distribution == mode { 1.0 / (1.0 + low) } else { 0.5 };
        let flexibility = 1.0 / k + upper / (2.0 * k);
        close(run.bilinear.participation, participation, 1.0e-6);
        close(run.bilinear.mass, (1.0 + low) * MASS, 1.0e-6);
        close(run.bilinear.stiffness, 1.0 / flexibility, 1.0e-6);
        // The curve is already elastic and perfectly plastic.
        close(run.bilinear.yield_force, strength / participation, 1.0e-6);
        assert!(matches!(run.end, CurveEnd::HingeUltimate { .. }));
        close(run.bilinear.ultimate * participation, strength * flexibility + 0.02 * HEIGHT, 1.0e-6);
        let control = participation * 2.5 * run.bilinear.mass * flexibility;
        close(run.demand.control, control, 1.0e-6);
        // Beyond the yield displacement only the lower storey moves.
        let plastic = (control - strength * flexibility) / HEIGHT;
        assert_eq!(run.rotations.len(), 4);
        for rotation in &run.rotations {
            close(rotation.abs(), YIELD / (6.0 * EI / HEIGHT) + plastic, 1.0e-6);
        }
        close(foot_moment(&demand, limit, index, 0), YIELD, 1.0e-6);
        close(foot_moment(&demand, limit, index, 3), upper * strength / 2.0 * HEIGHT / 2.0, 1.0e-6);
    }
}

/// The floor of the next two tests.
fn plate() -> AnalysisModel {
    // Four cantilever columns at the corners of 5 × 4 m under a rigid floor with its mass in the middle. The hinges halve
    // the stiffness along x alone: K/2 and K. e = 0.05·4 = 0.2 m, so a column takes V/4 + 0.2·V·2/2/(4·(2²/2 + 2.5²)).
    let mut model = blank();
    let centre = node(&mut model, [2.5, 2.0, HEIGHT], Support { uz: true, rx: true, ry: true, ..Support::FREE });
    model.node_loads.push(NodeLoad { case: 0, node: centre, force: V3::new(0.0, 0.0, -WEIGHT), moment: V3::ZERO });
    for [x, y] in [[0.0, 0.0], [5.0, 0.0], [5.0, 4.0], [0.0, 4.0]] {
        let foot = node(&mut model, [x, y, 0.0], Support::FIXED);
        let head = node(&mut model, [x, y, HEIGHT], Support::FREE);
        let column = member(&mut model, foot, head, 0);
        model.members[column].releases[0][0] = true;
        model.rigid_links.push(RigidLink { master: centre, slave: head, kind: RigidLinkKind::Diaphragm });
        model.project.member_plastic_hinges.insert(column, PlasticHingeData { end: 0, dof: 4, material: 0 });
    }
    for [a, b] in [[2, 4], [4, 6], [6, 8], [8, 2]] {
        let beam = member(&mut model, a, b, 0);
        model.members[beam].releases = [[true; 3], [false, true, true]];
    }
    model.project.uniaxial_materials = vec![hinge(3.0 * EI / HEIGHT, YIELD)];
    model
}

#[test]
fn the_accidental_eccentricity_loads_one_side_first() {
    let demand = demand_of(&plate(), &[state(SeismicLimitState::LifeSafety, 1.0, 0.4)], 2);
    assert!(!demand.issues.contains(&SeismicIssue::TorsionallyFlexible));
    let runs: Vec<_> = demand.limit_states[0].pushover.iter().filter(|run| run.axis == 0 && !run.at_extremity).collect();
    assert_eq!(runs.len(), 8, "{:?}", demand.issues);
    let share = 0.25 + 0.2 * 2.0 / 2.0 / (4.0 * (2.0 + 6.25));
    for run in &runs {
        close(run.curve[1].shear, YIELD / HEIGHT / share, 1.0e-6);
    }
    // The two sides of the eccentricity turn the most the hinges of opposite sides of the plan.
    let most = |run: usize| if runs[run].rotations[0].abs() > runs[run].rotations[2].abs() { 0 } else { 2 };
    assert_ne!(most(0), most(1));
    // No hinge works along y: the structure stays elastic and nothing is missing there.
    assert!(!demand.issues.contains(&SeismicIssue::PushoverNoCollapse { axis: 1 }), "{:?}", demand.issues);
    assert!(demand.issues.contains(&SeismicIssue::DuctilityNotAssessed));
}

#[test]
fn the_worst_control_point_of_the_last_level_is_taken() {
    let model = plate();
    let demand = demand_of(&model, &[state(SeismicLimitState::LifeSafety, 1.0, 0.4)], 2);
    let limit = &demand.limit_states[0];
    let share = 0.2 * 2.0 / 2.0 / (4.0 * (2.0 + 6.25));
    let column = 1.5 * EI / 27.0;
    let runs: Vec<_> = limit.pushover.iter().filter(|run| run.axis == 0 && run.positive && run.eccentricity_positive).collect();
    // The centre of mass and the two edges along x, for each distribution.
    assert_eq!(runs.len(), 6);
    let mut reached: Vec<f64> = runs[..3].iter().map(|run| run.demand.control).collect();
    reached.sort_by(f64::total_cmp);
    for run in &runs {
        assert_eq!((run.at_extremity, run.control.z), (run.control.y != 2.0, HEIGHT));
        // The mode is a translation: every point has Γ = 1 and m* = m.
        close(run.bilinear.participation, 1.0, 1.0e-6);
        close(run.bilinear.mass, MASS, 1.0e-6);
    }
    // Elastic at the target: d = Se·m/k, with 1/k the displacement of the point for a unit base shear.
    for (reached, share) in reached.into_iter().zip([0.25 - share, 0.25, 0.25 + share]) {
        close(reached, MASS * share / column, 1.0e-6);
    }
    let report = verify_seismic(&demand, &Ntc2018).expect("report");
    let entries: Vec<_> = report.entries.iter().filter(|entry| entry.kind == VerificationKind::SeismicAnalysis && entry.node.is_some()).collect();
    let worst = limit.pushover.iter().map(|run| run.utilization()).fold(0.0, f64::max);
    close(entries.iter().map(|entry| entry.utilization).fold(0.0, f64::max), worst, 1.0e-12);
    assert!(limit.pushover.iter().filter(|run| !run.at_extremity).all(|run| run.utilization() < worst - 1.0e-6));
}

/// A second floor of `sides` on the plate, on four columns, with a mass of its own.
fn upper_floor(sides: [f64; 2], weight: f64) -> AnalysisModel {
    let mut model = plate();
    let held = Support { uz: true, rx: true, ry: true, ..Support::FREE };
    let centre = node(&mut model, [2.5, 2.0, 2.0 * HEIGHT], held);
    model.node_loads.push(NodeLoad { case: 0, node: centre, force: V3::new(0.0, 0.0, -weight), moment: V3::ZERO });
    let mut heads = Vec::new();
    for [x, y] in [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]] {
        let [x, y] = [2.5 + x * sides[0], 2.0 + y * sides[1]];
        let foot = node(&mut model, [x, y, HEIGHT], held);
        let head = node(&mut model, [x, y, 2.0 * HEIGHT], Support::FREE);
        let column = member(&mut model, foot, head, 0);
        model.members[column].releases[0][0] = true;
        model.rigid_links.push(RigidLink { master: 0, slave: foot, kind: RigidLinkKind::Diaphragm });
        model.rigid_links.push(RigidLink { master: centre, slave: head, kind: RigidLinkKind::Diaphragm });
        heads.push(head);
    }
    for side in 0..4 {
        let beam = member(&mut model, heads[side], heads[(side + 1) % 4], 0);
        model.members[beam].releases = [[true; 3], [false, true, true]];
    }
    model
}

#[test]
fn an_edge_that_goes_back_gives_no_curve() {
    // Hinges on the edge y = 4 alone, that lose 1.5e7 N·m/rad: with the columns in series each has −6.4e6 N/m, against
    // 2.25e6 N/m of the others in both directions. The far edge moves by u and the near one by −u/2.
    let mut model = plate();
    model.project.member_plastic_hinges.retain(|column, _| *column >= 2);
    let d1 = YIELD / (3.0 * EI / HEIGHT);
    model.project.uniaxial_materials = vec![UniaxialMaterial {
        kind: UniaxialKind::Bilinear,
        yield_deformation: d1,
        yield_force: YIELD,
        end_deformation: d1 + 0.0095,
        end_force: 7.5e3,
        ..Default::default()
    }];
    let demand = demand_of(&model, &[state(SeismicLimitState::LifeSafety, 1.0, 0.4)], 2);
    assert!(demand.issues.contains(&SeismicIssue::PushoverControlPoint { axis: 0 }), "{:?}", demand.issues);
    let runs: Vec<_> = demand.limit_states[0].pushover.iter().filter(|run| run.axis == 0).collect();
    assert_eq!(runs.iter().filter(|run| !run.at_extremity).count(), 8);
    assert!(runs.iter().all(|run| run.end != CurveEnd::Unstable && !(run.at_extremity && run.control.y == 0.0)));
}

#[test]
fn a_turret_is_not_the_last_level() {
    let level = |sides: [f64; 2], weight: f64| {
        let demand = demand_of(&upper_floor(sides, weight), &[state(SeismicLimitState::LifeSafety, 1.0, 0.4)], 4);
        let runs = &demand.limit_states[0].pushover;
        assert!(!runs.is_empty(), "{:?}", demand.issues);
        assert!(runs.iter().all(|run| run.control.z == runs[0].control.z));
        (runs[0].control.z, demand.issues.contains(&SeismicIssue::TurretLeftOut { level: 2.0 * HEIGHT }))
    };
    // A twentieth of the plan and of the mass.
    assert_eq!(level([1.0, 1.0], WEIGHT / 20.0), (HEIGHT, true));
    // A light floor as large as the one below, and a small one that is heavy.
    assert_eq!(level([5.0, 4.0], WEIGHT / 20.0), (2.0 * HEIGHT, false));
    assert_eq!(level([1.0, 1.0], WEIGHT / 2.0), (2.0 * HEIGHT, false));
}

#[test]
fn a_floor_that_turns_before_it_moves_wants_the_adaptive_distribution() {
    // Half the mass 6 m away on each side of the centre along x: the radius of gyration, 6 m, is above that of the stiffness,
    // √(33·K/4K) = 2.9 m.
    let mut model = plate();
    model.node_loads.clear();
    for x in [-3.5, 8.5] {
        let far = node(&mut model, [x, 2.0, HEIGHT], Support { uz: true, rx: true, ry: true, ..Support::FREE });
        model.rigid_links.push(RigidLink { master: 0, slave: far, kind: RigidLinkKind::Diaphragm });
        model.node_loads.push(NodeLoad { case: 0, node: far, force: V3::new(0.0, 0.0, -WEIGHT / 2.0), moment: V3::ZERO });
    }
    let limits = [state(SeismicLimitState::LifeSafety, 1.0, 0.4)];
    let demand = demand_of(&model, &limits, 3);
    assert!(demand.issues.contains(&SeismicIssue::TorsionallyFlexible), "{:?}", demand.issues);
    // A code that never asks for it.
    let demand = demand_by(&SampleCode, &model, &permanent(), &limits, 3);
    assert!(!demand.limit_states[0].pushover.is_empty());
    assert!(!demand.issues.contains(&SeismicIssue::TorsionallyFlexible), "{:?}", demand.issues);
}

#[test]
fn a_long_period_asks_for_the_storey_forces_of_the_modes() {
    // The soft storey with T1 = 0.96 s above 1.3·0.4: shears of the two modes with a flat spectrum, Vi = Γ·S·Σm·φ.
    let model = soft_storey();
    let demand = demand_of(&model, &[state(SeismicLimitState::LifeSafety, 2.5, 0.4)], 2);
    let run = &demand.limit_states[0].pushover[0];
    assert_eq!(run.distribution, PushoverDistribution::StoreyForces);
    let lambda = [5.0 - 17.0_f64.sqrt(), 5.0 + 17.0_f64.sqrt()].map(|twice| twice / 2.0);
    let shears = lambda.map(|lambda| {
        let low = 2.0 / (3.0 - lambda);
        let participation = (1.0 + low) / (1.0 + low * low);
        [participation * (1.0 + low), participation]
    });
    // [7.3.5b] with ξ = 5 %.
    let beta = (lambda[0] / lambda[1]).sqrt();
    let rho = 8.0 * 0.0025 * (1.0 + beta) * beta.powf(1.5) / ((1.0 - beta * beta).powi(2) + 0.01 * beta * (1.0 + beta).powi(2));
    let combined = |storey: usize| {
        let [first, second] = shears.map(|mode| mode[storey]);
        (first * first + second * second + 2.0 * rho * first * second).sqrt()
    };
    let k = 12.0 * EI / 27.0;
    close(run.bilinear.stiffness, k / (1.0 + combined(1) / combined(0) / 2.0), 1.0e-6);
}

#[test]
fn a_section_in_a_hinge_is_checked_by_its_rotation_alone() {
    let mut model = one_storey(YIELD);
    model
        .project
        .material_data
        .insert(0, MaterialData { kind: MaterialKind::Steel, yield_strength: 275.0e6, gamma_m0: 1.05, gamma_m1: 1.05, ..Default::default() });
    for member in 0..3 {
        model.member_verification.insert(member, MemberVerificationData { steel_shear_area: Some(0.075), ..Default::default() });
    }
    let demand = demand_of(&model, &[state(SeismicLimitState::LifeSafety, 1.3, 0.4)], 1);
    let report = verify_seismic(&demand, &Ntc2018).expect("report");
    let bending = |station: f64| {
        let of = |entry: &&bimopen_structure::VerificationEntry| {
            entry.member == 0 && entry.kind == VerificationKind::SteelPlastic && (entry.station - station).abs() < 1.0e-9
        };
        report.entries.iter().find(of)
    };
    assert!(bending(0.0).is_none());
    // A tenth above: N/(A·fyd) + 0.9·My/(Wpl·fyd).
    let stress = WEIGHT / 2.0 / 0.09 + 0.9 * YIELD / 0.00675;
    close(bending(0.3).expect("above the hinge").utilization, stress / (275.0e6 / 1.05), 1.0e-6);
}

#[test]
fn what_the_pushover_cannot_do_is_said() {
    let limits = [state(SeismicLimitState::LifeSafety, 1.0, 0.4)];
    // Without the method the hinges reach no check.
    assert!(bimopen_structure::seismic_demand::uncarried_analyses(&one_storey(YIELD)).contains(&UncarriedAnalysis::Pushover));
    // A weight that the hinges alone cannot hold: 100 kN at the end of an arm of 2 m on each head.
    let mut model = one_storey(YIELD);
    for head in [2, 3] {
        model.node_loads.push(NodeLoad { case: 0, node: head, force: V3::ZERO, moment: V3::new(0.0, 200.0e3, 0.0) });
    }
    let demand = demand_of(&model, &limits, 1);
    assert!(demand.issues.contains(&SeismicIssue::PushoverNotRun { axis: 0 }), "{:?}", demand.issues);
    let report = verify_seismic(&demand, &Ntc2018).expect("report");
    assert!(report.not_verified.iter().any(|check| check.kind == VerificationKind::SeismicAnalysis));
    // A beam of 25 m asks for the vertical component (§7.2.2).
    let mut model = one_storey(YIELD);
    for node in [1, 3] {
        model.nodes[node].position.x = 25.0;
    }
    assert!(demand_of(&model, &limits, 1).issues.contains(&SeismicIssue::PushoverVertical));
}

#[test]
fn a_member_has_a_hinge_at_each_end() {
    let mut model = one_storey(YIELD);
    model.project.member_further_hinges.insert(0, vec![PlasticHingeData { end: 1, dof: 4, material: 0 }]);
    let hinged = plastic_hinge_model(&model).expect("hinges");
    assert_eq!((hinged.nodes.len(), hinged.links.len()), (model.nodes.len() + 3, 3));
    assert!(hinged.members[0].start >= model.nodes.len() && hinged.members[0].end >= model.nodes.len());
}

#[test]
fn the_operational_limit_state_has_a_name_in_every_language() {
    add_catalogs();
    let names = [(Lang::En, "OLS"), (Lang::De, "GZB"), (Lang::Fr, "ELO"), (Lang::Es, "ELO"), (Lang::Ar, "SLO")];
    for (language, name) in names {
        assert_eq!(tr_in(language, "SLO"), name);
        assert_ne!(tr_in(language, "SLO"), tr_in(language, "SLD"));
    }
}

#[test]
fn the_heavier_of_two_alternative_loads_gives_the_masses_of_the_runs() {
    let mut model = one_storey(YIELD);
    let snow = |case: usize, weight: f64| [2, 3].map(|node| NodeLoad { case, node, force: V3::new(0.0, 0.0, -weight / 2.0), moment: V3::ZERO });
    for (case, (name, weight)) in [("Light", 100.0e3), ("Heavy", 300.0e3)].into_iter().enumerate() {
        model.load_cases.push(LoadCase { name: name.into(), self_weight_factor: 0.0 });
        model.node_loads.extend(snow(case + 1, weight));
        model.exclusive_cases.insert(case + 1, "snow".into());
    }
    let psi = PsiFactors { psi0: 0.7, psi1: 0.5, psi2: 0.3 };
    let snows = [1, 2].map(|case| CombinationAction::explicit(case, ActionKind::Variable, psi, 1.5, 0.0));
    let actions = [CombinationAction::explicit(0, ActionKind::PermanentStructural, psi, 1.3, 1.0), snows[0], snows[1]];
    let limits = [state(SeismicLimitState::LifeSafety, 0.5, 0.4)];
    let demand = demand_with(&model, &actions, &limits, 1);
    let cases: Vec<Vec<usize>> = demand.gravity.iter().map(|item| item.terms.iter().map(|term| term.case).collect()).collect();
    assert_eq!((cases, demand.mass_cases()), (vec![vec![0, 2], vec![0, 1], vec![0]], vec![2]));
    let limit = &demand.limit_states[0];
    // Two distributions, two senses and three vertical loads; one mass for all: 900 + 0.3 · 300 = 990 kN.
    assert_eq!(limit.pushover.len(), 12);
    let mass = 990.0e3 / 9.81;
    for (run, combination) in limit.pushover.iter().zip(&demand.model.combinations[limit.combinations.clone()]) {
        close(run.bilinear.mass, mass, 1.0e-6);
        close(run.demand.control, 0.5 * mass / STIFFNESS, 1.0e-6);
        assert_eq!(combination.terms.iter().filter(|term| [1, 2].contains(&term.case)).count(), usize::from(run.gravity < 2));
        // The forces of a run are the weights of the same masses.
        let push =
            demand.model.node_loads.iter().filter(|load| combination.terms.iter().any(|term| term.case == load.case)).map(|load| load.force.x).sum::<f64>();
        close(push, 990.0e3, 1.0e-6);
        assert!(combination.name.starts_with("SLV [masse: Heavy] P"), "{}", combination.name);
    }
}

#[test]
fn the_strength_that_may_be_lost_is_that_of_the_code() {
    let model = one_storey(YIELD / 2.0);
    let demand = demand_by(&SampleCode, &model, &permanent(), &[state(SeismicLimitState::LifeSafety, 0.2, 0.4)], 1);
    // Invented: 0.70 of the strength is left after 0.012 rad.
    let last = 0.70 * STRENGTH / (2.0 * STIFFNESS) + (YIELD / (3.0 * EI / HEIGHT) + 0.012) * HEIGHT;
    let runs = &demand.limit_states[0].pushover;
    assert!(!runs.is_empty(), "{:?}", demand.issues);
    for run in runs {
        assert_eq!(run.end, CurveEnd::StrengthLost);
        close(run.bilinear.ultimate, last, 1.0e-6);
    }
}

#[test]
fn the_elastic_branch_crosses_the_curve_where_the_code_says() {
    // Invented: half of 80, at 0.01; at 0.6 the secant would be 48/0.018.
    let curve = [(0.0, 0.0), (0.01, 40.0), (0.05, 80.0), (0.09, 80.0)].map(|(displacement, shear)| CapacityPoint { displacement, shear });
    let system = EquivalentBilinear::new(&curve, 1.0, 1.0, SampleCode.bilinear_rule().expect("rule")).expect("system");
    close(system.stiffness, 4000.0, 1.0e-12);
}

#[test]
fn a_pushover_on_which_the_code_is_silent_is_not_run_and_not_verified() {
    let code = Eurocode::default();
    let demand = demand_by(&code, &one_storey(YIELD / 2.0), &permanent(), &[state(SeismicLimitState::LifeSafety, 1.3, 0.4)], 1);
    assert!(demand.limit_states[0].pushover.is_empty());
    let report = verify_seismic(&demand, &code).expect("report");
    let open = |missing: &bimopen_structure::UnverifiedCheck| missing.reason.message().contains("regole dell'analisi statica non lineare");
    assert!(report.not_verified.iter().any(open), "{:?}", report.not_verified);
}
