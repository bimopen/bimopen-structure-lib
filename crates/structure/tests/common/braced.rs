// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Small steel frames of S235 in the XZ plane whose forces are read off a sheet of paper: braced, eccentrically braced and moment resisting.
#![allow(dead_code)]

use crate::buildings::{bar, case, combination, down, joint, line, push, shed};
use bimopen_structure::{
    ActionKind, AnalysisModel, CaseAction, CombinationAction, DriftLimitKind, Material, MemberKind, MemberVerificationData, ProfileData, ProfileKind,
    PsiFactors, ResponseSpectrum, Section, SeismicAction, SeismicAnalysisData, SeismicDemand, SeismicDemandInput, SeismicLimitState, SeismicMethod, Settings,
    SpectrumPoint, SteelAxisBuckling, SteelBracing, SteelBucklingCurve, SteelDuctilityClass, SteelDuctilityInput, SteelLinkRotationInput, Support, V3,
    VerificationKind, VerificationLimitState, VerificationReport, seismic_demand, verify_seismic,
};
use bimopen_structure_norm_api::NormPlugin;

pub const KINDS: [VerificationKind; 5] = [
    VerificationKind::SteelBracedFrame,
    VerificationKind::SteelBraceHomogeneity,
    VerificationKind::SteelBraceAnalysis,
    VerificationKind::SteelChevronBeam,
    VerificationKind::SteelBraceJoint,
];

pub struct Braced {
    pub model: AnalysisModel,
    pub beams: Vec<usize>,
    pub columns: Vec<usize>,
    pub braces: Vec<usize>,
}

/// Sections: tube 300 × 20, tube 114.3 × 5, I 300 × 150. Cases: vertical loads, earthquake along X; both signs of it at the SLV.
fn blank(name: &str) -> AnalysisModel {
    let mut model = AnalysisModel { name: name.into(), ..AnalysisModel::default() };
    model.materials = vec![Material::steel("S235")];
    model.project.material_data.insert(0, shed().model.project.material_data[&0]);
    for (diameter, thickness) in [(0.3, 0.02), (0.1143, 0.005)] {
        section(&mut model, diameter, thickness);
    }
    model.sections.push(Section::i_symmetric("I 300", 0.15, 0.30, 0.0107, 0.0071));
    let dimensions = [0.30, 0.15, 0.0107, 0.0071];
    model.project.profile_data.insert(2, ProfileData { kind: ProfileKind::I, dimensions, ..Default::default() });
    model.load_cases = vec![case("G", 0.0), case("E", 0.0)];
    model.combinations = vec![combination("ULS", &[(0, 1.3)]), combination("E+", &[(0, 1.0), (1, 1.0)]), combination("E-", &[(0, 1.0), (1, -1.0)])];
    for index in [1, 2] {
        model.project.combination_limit_states.insert(index, VerificationLimitState::Seismic);
    }
    let action = |case, kind| CaseAction { case, kind, category: None, storey_factor: None };
    model.project.seismic_analysis = Some(SeismicAnalysisData {
        actions: vec![action(0, ActionKind::PermanentStructural), action(1, ActionKind::Seismic)],
        method: SeismicMethod::LateralForces,
        modes: 3,
        vertical_declared: false,
        irregular_infills: false,
        infill: DriftLimitKind::FragileRigid,
    });
    model
}

fn section(model: &mut AnalysisModel, diameter: f64, thickness: f64) -> usize {
    let index = model.sections.len();
    model.sections.push(Section::circular_tube("tube", diameter / 2.0, thickness));
    let dimensions = [diameter, diameter, thickness, thickness];
    model.project.profile_data.insert(index, ProfileData { kind: ProfileKind::CircularTube, dimensions, ..Default::default() });
    index
}

pub fn tube(model: &mut AnalysisModel, member: usize, diameter: f64, thickness: f64) {
    model.members[member].section = section(model, diameter, thickness);
}

fn buckling(length: f64) -> MemberVerificationData {
    MemberVerificationData {
        steel_curve: Some(SteelBucklingCurve::A),
        steel_effective_length: Some(length),
        laterally_restrained: true,
        ..MemberVerificationData::default()
    }
}

/// In the plane of the frame alone, the feet pinned.
fn plane(foot: bool) -> Support {
    Support { ux: foot, uz: foot, uy: true, rx: true, ry: false, rz: true }
}

fn pinned(model: &mut AnalysisModel, start: usize, end: usize, section: usize, kind: MemberKind, length: f64) -> usize {
    let index = bar(model, start, end, 0, section, kind);
    model.members[index].name = format!("{kind:?} {index}");
    model.members[index].releases = [[false, true, true]; 2];
    model.member_verification.insert(index, buckling(length));
    index
}

fn brace(model: &mut AnalysisModel, start: usize, end: usize, bracing: SteelBracing) -> usize {
    let length = (model.nodes[end].position - model.nodes[start].position).len();
    let index = pinned(model, start, end, 1, MemberKind::Brace, length);
    let ductility = SteelDuctilityInput {
        axial_demand: 0.0,
        axial_capacity: 1.0,
        section_class: 1,
        ductility_class: SteelDuctilityClass::B,
        q0: 4.0,
        bracing: Some(bracing),
    };
    model.member_verification.get_mut(&index).expect("data").steel_ductility = Some(ductility);
    index
}

/// Bays of 4 × 3 m one on the other, each with the diagonal that pulls when the top is pushed: those of the X that work, and no others.
/// G: 100 kN on each column; E: 100 kN on the top left.
pub fn storeys(count: usize) -> Braced {
    let mut model = blank("crossed");
    let nodes: Vec<_> = (0..=count)
        .map(|level| {
            [0.0, 4.0].map(|x| {
                let node = joint(&mut model, x, 0.0, 3.0 * level as f64, plane(level == 0));
                // Nothing turns the pins.
                model.nodes[node].support.ry = true;
                node
            })
        })
        .collect();
    let (mut beams, mut columns, mut braces) = (Vec::new(), Vec::new(), Vec::new());
    for pair in nodes.windows(2) {
        let [[left, right], [above, corner]] = [pair[0], pair[1]];
        columns.extend([(left, above), (right, corner)].map(|(start, end)| pinned(&mut model, start, end, 0, MemberKind::Column, 3.0)));
        beams.push(pinned(&mut model, above, corner, 0, MemberKind::Beam, 4.0));
        braces.push(brace(&mut model, left, corner, SteelBracing::Crossed));
    }
    for node in nodes[count] {
        push(&mut model, 0, node, down(100.0e3));
    }
    push(&mut model, 1, nodes[count][0], V3::new(100.0e3, 0.0, 0.0));
    Braced { model, beams, columns, braces }
}

pub fn crossed() -> Braced {
    storeys(1)
}

/// The diagonal that the bay of [`crossed`] leaves out.
pub fn other_diagonal(model: &mut AnalysisModel) -> usize {
    brace(model, 1, 2, SteelBracing::Crossed)
}

/// Both diagonals of the bay of [`crossed`], each in two pieces that meet in the middle.
pub fn halves(model: &mut AnalysisModel) {
    let middle = joint(model, 2.0, 0.0, 1.5, Support { ry: true, ..plane(false) });
    let lower = model.members.iter().position(|member| member.kind == MemberKind::Brace).expect("diagonal");
    let upper = std::mem::replace(&mut model.members[lower].end, middle);
    for (start, end) in [(middle, upper), (1, middle), (middle, 2)] {
        brace(model, start, end, SteelBracing::Crossed);
    }
}

/// A bay of 6 × 3 m with two diagonals at 45° under the middle of the beam, that is one from column to column.
/// G: 10 kN/m on the beam; E: 100 kN on the top left.
pub fn chevron() -> Braced {
    let mut model = blank("chevron");
    let [left, right] = [0.0, 6.0].map(|x| joint(&mut model, x, 0.0, 0.0, Support { ry: true, ..plane(true) }));
    let [above, corner] = [0.0, 6.0].map(|x| joint(&mut model, x, 0.0, 3.0, Support { ry: true, ..plane(false) }));
    let middle = joint(&mut model, 3.0, 0.0, 3.0, plane(false));
    let columns = [(left, above), (right, corner)].map(|(start, end)| pinned(&mut model, start, end, 0, MemberKind::Column, 3.0)).to_vec();
    let beams = [(above, middle), (middle, corner)].map(|(start, end)| pinned(&mut model, start, end, 2, MemberKind::Beam, 3.0)).to_vec();
    for (half, end) in beams.iter().zip([1, 0]) {
        model.members[*half].releases[end] = [false; 3];
        let strong = SteelAxisBuckling { effective_length: 6.0, curve: SteelBucklingCurve::A };
        model.member_verification.get_mut(half).expect("data").steel_strong_axis_buckling = Some(strong);
        model.member_loads.push(line(0, *half, down(10.0e3)));
    }
    let braces = [left, right].map(|foot| brace(&mut model, foot, middle, SteelBracing::Chevron)).to_vec();
    push(&mut model, 1, above, V3::new(100.0e3, 0.0, 0.0));
    Braced { model, beams, columns, braces }
}

/// A bay of 4 × 3 m whose diagonals, from the foot and from the top of the column on the left, meet in the middle of that on the right.
/// G: 100 kN on each column; E: 100 kN on the top left.
pub fn k_bay() -> Braced {
    let mut model = blank("K");
    let held = |foot: bool| Support { ry: true, ..plane(foot) };
    let [left, right] = [0.0, 4.0].map(|x| joint(&mut model, x, 0.0, 0.0, held(true)));
    let [above, corner] = [0.0, 4.0].map(|x| joint(&mut model, x, 0.0, 3.0, held(false)));
    let middle = joint(&mut model, 4.0, 0.0, 1.5, plane(false));
    let columns = [(left, above), (right, middle), (middle, corner)].map(|(start, end)| pinned(&mut model, start, end, 0, MemberKind::Column, 3.0)).to_vec();
    model.members[columns[1]].releases[1] = [false; 3];
    model.members[columns[2]].releases[0] = [false; 3];
    let beams = vec![pinned(&mut model, above, corner, 0, MemberKind::Beam, 4.0)];
    let braces = [left, above].map(|start| brace(&mut model, start, middle, SteelBracing::Single)).to_vec();
    for node in [above, corner] {
        push(&mut model, 0, node, down(100.0e3));
    }
    push(&mut model, 1, above, V3::new(100.0e3, 0.0, 0.0));
    Braced { model, beams, columns, braces }
}

pub const FRAME_KINDS: [VerificationKind; 5] = [
    VerificationKind::SteelFrameBeam,
    VerificationKind::SteelFrameColumn,
    VerificationKind::SteelBeamJoint,
    VerificationKind::SteelNodePanel,
    VerificationKind::SteelColumnBase,
];

pub const LINK_KINDS: [VerificationKind; 6] = [
    VerificationKind::SteelLinkResistance,
    VerificationKind::SteelLinkStiffeners,
    VerificationKind::SteelLinkBuckling,
    VerificationKind::SteelLinkHomogeneity,
    VerificationKind::SteelLinkFrame,
    VerificationKind::SteelLinkJoint,
];

pub struct Portal {
    pub model: AnalysisModel,
    pub beam: usize,
    pub columns: [usize; 2],
}

/// A portal of 6 × 3 m, the beam I 300 × 150 fixed to columns H 300 × 300 × 19 × 11 with the web in its plane; the feet pinned, or held.
/// G: 100 kN on each column and 20 kN along X on the top left; E: 60 kN there.
pub fn portal(held: bool) -> Portal {
    let mut model = blank("portal");
    model.sections.push(Section::i_symmetric("H 300", 0.30, 0.30, 0.019, 0.011));
    let dimensions = [0.30, 0.30, 0.019, 0.011];
    model.project.profile_data.insert(3, ProfileData { kind: ProfileKind::I, dimensions, ..Default::default() });
    let [left, right] = [0.0, 6.0].map(|x| joint(&mut model, x, 0.0, 0.0, Support { ry: held, ..plane(true) }));
    let [above, corner] = [0.0, 6.0].map(|x| joint(&mut model, x, 0.0, 3.0, plane(false)));
    let columns = [(left, above), (right, corner)].map(|(start, end)| pinned(&mut model, start, end, 3, MemberKind::Column, 3.0));
    for column in columns {
        model.members[column].releases = [[false; 3]; 2];
        model.members[column].angle = std::f64::consts::FRAC_PI_2;
    }
    let beam = pinned(&mut model, above, corner, 2, MemberKind::Beam, 6.0);
    model.members[beam].releases = [[false; 3]; 2];
    for node in [above, corner] {
        push(&mut model, 0, node, down(100.0e3));
    }
    push(&mut model, 0, above, V3::new(20.0e3, 0.0, 0.0));
    push(&mut model, 1, above, V3::new(60.0e3, 0.0, 0.0));
    Portal { model, beam, columns }
}

/// A column of 3 m, the tube 300 × 20, held at its foot, of an effective length of 6 m; `leaning`, a pinned one beside it that a pinned beam of 4 m
/// ties to it. G: 100 kN on each; E: 60 kN on the top.
pub fn cantilever(leaning: bool) -> (AnalysisModel, usize) {
    let mut model = blank("cantilever");
    let foot = joint(&mut model, 0.0, 0.0, 0.0, Support { ry: true, ..plane(true) });
    let top = joint(&mut model, 0.0, 0.0, 3.0, plane(false));
    let column = pinned(&mut model, foot, top, 0, MemberKind::Column, 6.0);
    model.members[column].releases = [[false; 3]; 2];
    push(&mut model, 0, top, down(100.0e3));
    push(&mut model, 1, top, V3::new(60.0e3, 0.0, 0.0));
    if leaning {
        let [low, high] = [0.0, 3.0].map(|z| joint(&mut model, 4.0, 0.0, z, Support { ry: true, ..plane(z == 0.0) }));
        pinned(&mut model, low, high, 0, MemberKind::Column, 3.0);
        pinned(&mut model, top, high, 0, MemberKind::Beam, 4.0);
        push(&mut model, 0, high, down(100.0e3));
    }
    (model, column)
}

/// The same frame again 50 m away, turned by 90° on plan, with `share` of the earthquake; the members keep their order after those of the first.
pub fn turned(model: &mut AnalysisModel, share: f64) {
    let (nodes, members) = (model.nodes.len(), model.members.len());
    let turn = |vector: V3| V3::new(-vector.y, vector.x, vector.z);
    for index in 0..nodes {
        let (at, held) = (turn(model.nodes[index].position), model.nodes[index].support);
        joint(model, 50.0 + at.x, at.y, at.z, Support { ux: held.uy, uy: held.ux, rx: held.ry, ry: held.rx, ..held });
    }
    for index in 0..members {
        let mut member = model.members[index].clone();
        (member.start, member.end) = (member.start + nodes, member.end + nodes);
        member.name = format!("{} turned", member.name);
        if member.kind == MemberKind::Column {
            member.angle += std::f64::consts::FRAC_PI_2;
        }
        model.members.push(member);
        let design = model.member_verification[&index].clone();
        model.member_verification.insert(index + members, design);
    }
    for load in model.node_loads.clone() {
        push(model, load.case, load.node + nodes, turn(load.force) * if load.case == 1 { share } else { 1.0 });
    }
}

/// A diagonal beside the portal, in its plane.
pub fn braced_bay(model: &mut AnalysisModel) -> usize {
    let foot = joint(model, 9.0, 0.0, 0.0, Support { ry: true, ..plane(true) });
    brace(model, 3, foot, SteelBracing::Single)
}

/// A bay of 6 × 3 m braced to a beam, one from column to column, with a link of `length` in the middle. G: 100 kN on each column;
/// E: 60 kN on each top. The link has V = 120·3/6 = 60 kN and M = V·e/2 at its ends, of opposite sign, and no axial force.
pub fn eccentric(length: f64) -> Eccentric {
    let mut model = blank("eccentric");
    let held = |foot: bool| Support { ry: true, ..plane(foot) };
    let [left, right] = [0.0, 6.0].map(|x| joint(&mut model, x, 0.0, 0.0, held(true)));
    let [above, corner] = [0.0, 6.0].map(|x| joint(&mut model, x, 0.0, 3.0, held(false)));
    let [near, far] = [3.0 - length / 2.0, 3.0 + length / 2.0].map(|x| joint(&mut model, x, 0.0, 3.0, plane(false)));
    let columns = [(left, above), (right, corner)].map(|(start, end)| pinned(&mut model, start, end, 0, MemberKind::Column, 3.0));
    let outside = 3.0 - length / 2.0;
    let beams = [(above, near), (far, corner)].map(|(start, end)| pinned(&mut model, start, end, 2, MemberKind::Beam, outside));
    let link = pinned(&mut model, near, far, 2, MemberKind::Beam, length);
    model.members[beams[0]].releases[1] = [false; 3];
    model.members[beams[1]].releases[0] = [false; 3];
    model.members[link].releases = [[false; 3]; 2];
    let braces = [(left, near), (right, far)].map(|(start, end)| pinned(&mut model, start, end, 0, MemberKind::Brace, outside.hypot(3.0)));
    model.member_verification.get_mut(&link).expect("data").steel_link = Some(link_input());
    for node in [above, corner] {
        push(&mut model, 0, node, down(100.0e3));
        push(&mut model, 1, node, V3::new(60.0e3, 0.0, 0.0));
    }
    Eccentric { model, link, beams, columns, braces }
}

/// The link of 1 m between the diagonal and the column on the right, to which it is fixed and which rolls on its foot: V = 120·3/6 = 60 kN
/// and M = 60 kN·m at the diagonal, none at the column.
pub fn beside_a_column() -> (AnalysisModel, usize) {
    let mut model = blank("link at a column");
    let held = |foot: bool| Support { ry: true, ..plane(foot) };
    let left = joint(&mut model, 0.0, 0.0, 0.0, held(true));
    let right = joint(&mut model, 6.0, 0.0, 0.0, Support { ux: false, ..plane(true) });
    let above = joint(&mut model, 0.0, 0.0, 3.0, held(false));
    let [near, corner] = [5.0, 6.0].map(|x| joint(&mut model, x, 0.0, 3.0, plane(false)));
    pinned(&mut model, left, above, 0, MemberKind::Column, 3.0);
    let column = pinned(&mut model, right, corner, 0, MemberKind::Column, 3.0);
    let beam = pinned(&mut model, above, near, 2, MemberKind::Beam, 5.0);
    let link = pinned(&mut model, near, corner, 2, MemberKind::Beam, 1.0);
    pinned(&mut model, left, near, 0, MemberKind::Brace, 5.0_f64.hypot(3.0));
    model.members[column].releases = [[false; 3]; 2];
    model.members[beam].releases[1] = [false; 3];
    model.members[link].releases = [[false; 3]; 2];
    model.member_verification.get_mut(&link).expect("data").steel_link = Some(link_input());
    push(&mut model, 0, above, down(100.0e3));
    push(&mut model, 1, above, V3::new(120.0e3, 0.0, 0.0));
    (model, link)
}

pub struct Eccentric {
    pub model: AnalysisModel,
    pub link: usize,
    pub beams: [usize; 2],
    pub columns: [usize; 2],
    pub braces: [usize; 2],
}

/// Of the I 300 × 150: b·tf·(h − tf) and tw·(h − tf)/√3 by 235/1.05.
pub fn link_input() -> SteelLinkRotationInput {
    SteelLinkRotationInput { length: 0.0, plastic_moment_capacity: 103.921e3, plastic_shear_capacity: 265.410e3, end_moment_ratio: 0.0, rotation_demand: 0.0 }
}

/// The seismic checks of a frame on a flat spectrum of 2 m/s², q = 4.
pub fn shaken(model: &AnalysisModel, method: SeismicMethod, norm: &dyn NormPlugin) -> VerificationReport {
    verify_seismic(&demanded(model, method, norm), norm).expect("verified")
}

pub fn demanded(model: &AnalysisModel, method: SeismicMethod, norm: &dyn NormPlugin) -> SeismicDemand {
    let points = [0.01, 4.0].map(|period| SpectrumPoint { period, pseudo_acceleration: 2.0 }).to_vec();
    let spectrum = ResponseSpectrum { points, damping_ratio: 0.05 };
    let action = SeismicAction {
        limit_state: SeismicLimitState::LifeSafety,
        spectra: [spectrum.clone(), spectrum.clone(), spectrum.clone()],
        elastic: [spectrum.clone(), spectrum],
        behaviour: [4.0, 4.0, 1.5],
        ag: 1.0,
        corner_periods: [0.5, 2.4],
    };
    let input = SeismicDemandInput {
        actions: &[CombinationAction::explicit(0, ActionKind::PermanentStructural, PsiFactors::default(), 1.3, 1.0)],
        limit_states: &[action],
        method,
        modes: 3,
        vertical_declared: false,
        eccentricity: 0.0,
        infill: DriftLimitKind::FragileRigid,
        norm,
        settings: Settings::default(),
    };
    seismic_demand(model, &input).expect("demand")
}
