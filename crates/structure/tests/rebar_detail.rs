// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bars placed from the reinforcement the calculation holds, against lengths worked out by hand.
//!
//! Concrete C25/30 and steel B450C throughout: fctm = 0.30·25^(2/3) = 2.56496 MPa,
//! fctd = 0.7·fctm/1.5 = 1.196981 MPa, fyd = 450/1.15 = 391.3043 MPa.
//! Good bond: fbd = 2.25·fctd = 2.693207 MPa; poor bond: 0.7 of it, 1.885245 MPa.
//! φ16, good bond: lb,rqd = 4 mm·391.3043/2.693207 = 581.173 mm; bent 0.7·lb = 406.821 mm;
//! lap 1.5·lb = 871.759 mm. φ12, poor bond: lb,rqd = 3 mm·391.3043/1.885245 = 622.685 mm;
//! bent 435.880 mm.
#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::geom::V3;
use bimopen_structure::rebar_detail::unit_weight;
use bimopen_structure::{
    AnalysisModel, BarHost, BarRole, BarShape, Bond, FoundationData, FoundationReinforcementData, Material, MaterialData, MaterialKind, Member, MemberKind,
    MemberReinforcementData, MissingReason, Node, NodeFoundationData, NodeReinforcementData, RcShearReinforcement, RebarLayerData, RebarSectionData, Section,
    ShellBaseReinforcementData, ShellWallBaseReinforcementData, Support, anchorage, class_of, detail_model,
};
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;

const LB16: f64 = 0.581_173;
const BENT16: f64 = 0.406_821;
const LAP16: f64 = 0.871_759;
const LB12_POOR: f64 = 0.622_685;
const BENT12_POOR: f64 = 0.435_880;
const TOLERANCE: f64 = 1.0e-4;

fn close(actual: f64, expected: f64, what: &str) {
    assert!((actual - expected).abs() < TOLERANCE, "{what}: {actual} against {expected}");
}

fn concrete() -> MaterialData {
    class_of("C25/30", &Ntc2018).expect("NTC 2018").expect("class").data
}

fn node(model: &mut AnalysisModel, x: f64, y: f64, z: f64, support: Support) -> usize {
    model.nodes.push(Node { name: format!("N{}", model.nodes.len() + 1), position: V3::new(x, y, z), support, springs: [0.0; 6], mass: [0.0; 6] });
    model.nodes.len() - 1
}

fn member(model: &mut AnalysisModel, start: usize, end: usize, section: usize, kind: MemberKind) -> usize {
    model.members.push(Member {
        name: format!("{}", model.members.len() + 1),
        start,
        end,
        material: 0,
        section,
        kind,
        releases: [[false; 3]; 2],
        foundation: None,
        source_element: None,
        angle: 0.0,
    });
    let index = model.members.len() - 1;
    model.member_covers.insert(index, 0.03);
    index
}

fn layer(depth: f64, diameter: f64, count: u32) -> RebarLayerData {
    RebarLayerData { position: 0.0, depth, diameter, count }
}

fn shear(spacing: f64) -> RcShearReinforcement {
    RcShearReinforcement { stirrup_diameter: 0.008, spacing, stirrup_legs_x: 2, stirrup_legs_y: 2, bent_bars: None, ..rc::stirrups() }
}

fn reinforce(model: &mut AnalysisModel, member: usize, layers: Vec<RebarLayerData>, spacing: f64) {
    model
        .member_reinforcement
        .insert(member, MemberReinforcementData { longitudinal: layers, shear: shear(spacing), stirrup_blocks: Vec::new(), longitudinal_sections: Vec::new() });
}

/// An empty model with one reinforced-concrete material and two sections: 30×30 (0) and 30×50 (1).
fn base() -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.materials.push(Material::concrete("C25/30"));
    model.project.material_data.insert(0, concrete());
    model.sections.push(Section::rectangular("30x30", 0.30, 0.30));
    model.sections.push(Section::rectangular("30x50", 0.30, 0.50));
    model
}

/// Two 3 m columns 30×30 five metres apart and a 30×50 beam on their tops.
fn portal() -> AnalysisModel {
    let mut model = base();
    let (a, b) = (node(&mut model, 0.0, 0.0, 0.0, Support::FIXED), node(&mut model, 0.0, 0.0, 3.0, Support::FREE));
    let (c, d) = (node(&mut model, 5.0, 0.0, 0.0, Support::FIXED), node(&mut model, 5.0, 0.0, 3.0, Support::FREE));
    for (start, end) in [(a, b), (c, d)] {
        let column = member(&mut model, start, end, 0, MemberKind::Column);
        reinforce(&mut model, column, vec![layer(0.045, 0.016, 2), layer(0.255, 0.016, 2)], 0.25);
    }
    let beam = member(&mut model, b, d, 1, MemberKind::Beam);
    reinforce(&mut model, beam, vec![layer(0.04, 0.012, 2), layer(0.46, 0.016, 3)], 0.25);
    model
}

#[test]
fn anchorage_and_lap_lengths_follow_the_code() {
    let data = concrete();
    let good = anchorage(&data, 0.016, Bond::Good, &Ntc2018).expect("valid");
    close(good.bond_stress / 1.0e6, 2.693_207, "fbd");
    close(good.basic, LB16, "lb,rqd");
    close(good.straight, LB16, "lbd");
    close(good.bent, BENT16, "bent");
    close(good.lap, LAP16, "lap");
    let poor = anchorage(&data, 0.012, Bond::Poor, &Ntc2018).expect("valid");
    close(poor.basic, LB12_POOR, "lb,rqd poor");
    close(poor.bent, BENT12_POOR, "bent poor");
    // C50/60, φ6: lb,rqd = 1.5 mm·391.3043/4.2753 = 137.29 mm; 0.7·lb = 96.1 mm < 100 mm minimum.
    let strong = class_of("C50/60", &Ntc2018).expect("NTC 2018").expect("class").data;
    let small = anchorage(&strong, 0.006, Bond::Good, &Ntc2018).expect("valid");
    close(small.basic, 0.137_29, "lb,rqd C50/60 φ6");
    close(small.bent, 0.100, "minimum anchorage");
    close(small.lap, 1.5 * 0.137_29, "lap C50/60 φ6");
    assert!(anchorage(&MaterialData { yield_strength: 0.0, ..data }, 0.016, Bond::Good, &Ntc2018).is_err());
}

#[test]
fn a_beam_on_two_columns_anchors_its_bars_with_bends_into_the_columns() {
    let model = portal();
    let rebar = detail_model(&model, &Ntc2018);
    let beam: Vec<_> = rebar.bars_of(BarHost::Member(2)).filter(|bar| bar.role == BarRole::Longitudinal).collect();
    assert_eq!(beam.len(), 5);
    // Each end: 15 cm to the column's far face less 3 cm cover, then a leg; 0.27 m straight in the column.
    let bottom: Vec<_> = beam.iter().filter(|bar| bar.diameter == 0.016).collect();
    assert_eq!(bottom.len(), 3);
    for bar in &bottom {
        assert_eq!(bar.shape, BarShape::Bent);
        let segments = bar.segments();
        close(segments[0], BENT16 - 0.27, "bottom leg");
        close(segments[1], 5.24, "bottom straight part");
        close(bar.length(), 5.24 + 2.0 * (BENT16 - 0.27), "bottom bar");
        // Bottom bars at 46 cm from the top: z = 3 + 0.25 − 0.46; their legs turn up.
        close(bar.points[1].z, 2.79, "bottom bar height");
        assert!(bar.points[0].z > bar.points[1].z);
    }
    for bar in beam.iter().filter(|bar| bar.diameter == 0.012) {
        close(bar.length(), 5.24 + 2.0 * (BENT12_POOR - 0.27), "top bar, poor bond");
        assert!(bar.points[0].z < bar.points[1].z, "top bars turn down");
    }
    // Bars spread over the width inside the stirrups: 15 − 3 − 0.8 − 0.8 = 10.4 cm from the axis.
    let mut sides: Vec<f64> = bottom.iter().map(|bar| bar.points[1].y).collect();
    sides.sort_by(f64::total_cmp);
    close(sides[0], -0.104, "first bar");
    close(sides[1], 0.0, "middle bar");
    close(sides[2], 0.104, "last bar");
}

#[test]
fn where_the_bars_of_a_beam_are_poorly_bonded_is_of_the_code() {
    // The sample code: 45φ within 10 cm of the upper face, 20φ below. The column has room for 27 cm straight.
    for (depth, length) in [(0.04, 5.24 + 2.0 * (45.0 * 0.012 - 0.27)), (0.12, 4.70 + 2.0 * 20.0 * 0.012)] {
        let mut model = portal();
        reinforce(&mut model, 2, vec![layer(depth, 0.012, 2)], 0.25);
        let rebar = detail_model(&model, &SampleCode);
        let bars: Vec<_> = rebar.bars_of(BarHost::Member(2)).filter(|bar| bar.role == BarRole::Longitudinal).collect();
        assert_eq!(bars.len(), 2);
        bars.iter().for_each(|bar| close(bar.length(), length, "upper bar"));
    }
}

#[test]
fn the_bars_of_a_beam_stop_at_their_own_cover_in_a_post_of_timber() {
    let mut model = portal();
    model.project.material_data.insert(1, MaterialData { kind: MaterialKind::Timber, ..MaterialData::default() });
    for post in [0, 1] {
        model.members[post].material = 1;
        model.member_covers.remove(&post);
    }
    model.member_covers.insert(2, 0.04);
    let rebar = detail_model(&model, &Ntc2018);
    let bars = rebar.bars_of(BarHost::Member(2)).filter(|bar| bar.role == BarRole::Longitudinal);
    let far = bars.flat_map(|bar| bar.points.iter().map(|point| point.x)).fold(0.0, f64::max);
    close(far, 5.15 - 0.04, "far face less the cover");
}

#[test]
fn column_bars_bend_into_the_beam_and_a_bare_base_is_reported() {
    let model = portal();
    let rebar = detail_model(&model, &Ntc2018);
    let bars: Vec<_> = rebar.bars_of(BarHost::Member(0)).filter(|bar| bar.role == BarRole::Longitudinal).collect();
    assert_eq!(bars.len(), 4);
    for bar in &bars {
        // Up into the 50 cm beam: 25 − 3 = 22 cm, then the 5φ leg (0.407 < 0.47 m of room).
        close(bar.length(), 3.0 + 0.22 + 0.08, "column bar");
        close(bar.points[0].z, 0.0, "bar starts at the base node");
    }
    let bases: Vec<_> = rebar.missing.iter().filter(|missing| missing.reason == MissingReason::BaseAnchorage).collect();
    assert_eq!(bases.len(), 2);
    assert!(bases[0].message().contains('1'));
}

#[test]
fn stirrups_follow_the_blocks_with_hooks_of_ten_diameters() {
    let model = portal();
    let rebar = detail_model(&model, &Ntc2018);
    let stirrups: Vec<_> = rebar.bars_of(BarHost::Member(2)).filter(|bar| bar.role == BarRole::Stirrup).collect();
    // Between the column faces (15 cm from each node): the first 5 cm from the face at 0.20 m,
    // then every 25 cm up to 4.70 m, and one more 5 cm from the far face at 4.80 m: 20 stirrups.
    // Axis 3.4 cm from the faces: 23.2 × 43.2 cm plus 2·8 cm.
    assert_eq!(stirrups.len(), 20);
    let stations: Vec<f64> = stirrups.iter().map(|bar| bar.points[1].x).collect();
    close(stations[0], 0.20, "first stirrup");
    close(stations[1] - stations[0], 0.25, "design spacing");
    close(stations[18], 4.70, "last regular stirrup");
    close(stations[19], 4.80, "last stirrup");
    assert!(stirrups.iter().all(|bar| bar.shape == BarShape::Stirrup && bar.points.len() == 7));
    close(stirrups[0].length(), 2.0 * (0.232 + 0.432) + 0.16, "beam stirrup");
    let column: Vec<_> = rebar.bars_of(BarHost::Member(0)).filter(|bar| bar.role == BarRole::Stirrup).collect();
    // From 5 cm over the base to 5 cm under the beam's face (25 cm under the node): 0.05 … 2.55, 2.70.
    assert_eq!(column.len(), 12);
    close(column[0].length(), 4.0 * 0.232 + 0.16, "column stirrup");
}

#[test]
fn identical_bars_share_a_mark_and_the_schedule_adds_them_up() {
    let model = portal();
    let rebar = detail_model(&model, &Ntc2018);
    let schedule = rebar.schedule();
    assert_eq!(schedule.len(), 5, "column bars, column stirrups, beam top, beam bottom, beam stirrups");
    let column = schedule.iter().find(|row| row.role == BarRole::Longitudinal && row.count == 8).expect("column bars");
    close(column.length, 3.30, "column bar length");
    close(column.weight, 8.0 * 3.30 * unit_weight(0.016), "column bars weight");
    close(unit_weight(0.016), 1.578_336, "φ16 per metre");
    let stirrups = schedule.iter().find(|row| row.role == BarRole::Stirrup && row.count == 24).expect("column stirrups");
    close(stirrups.total_length, 24.0 * 1.088, "column stirrups length");
    let total: f64 = schedule.iter().map(|row| row.weight).sum();
    close(total, rebar.total_weight(), "total weight");
    assert!(rebar.bars.iter().all(|bar| bar.mark > 0));
}

#[test]
fn collinear_beams_lap_their_bars_and_free_ends_stop_at_the_cover() {
    let mut model = base();
    let (a, b, c) =
        (node(&mut model, 0.0, 0.0, 0.0, Support::PINNED), node(&mut model, 5.0, 0.0, 0.0, Support::PINNED), node(&mut model, 10.0, 0.0, 0.0, Support::PINNED));
    for (start, end) in [(a, b), (b, c)] {
        let beam = member(&mut model, start, end, 1, MemberKind::Beam);
        reinforce(&mut model, beam, vec![layer(0.46, 0.016, 2)], 0.25);
    }
    let rebar = detail_model(&model, &Ntc2018);
    let first: Vec<f64> = rebar.bars_of(BarHost::Member(0)).filter(|bar| bar.role == BarRole::Longitudinal).map(|bar| bar.length()).collect();
    let second: Vec<f64> = rebar.bars_of(BarHost::Member(1)).filter(|bar| bar.role == BarRole::Longitudinal).map(|bar| bar.length()).collect();
    assert_eq!((first.len(), second.len()), (2, 2));
    // The first beam carries its bars a lap length into the second; both stop 3 cm short of the free ends.
    close(first[0], 5.0 - 0.03 + LAP16, "lapping bar");
    close(second[0], 5.0 - 0.03, "lapped bar");
}

#[test]
fn more_bars_over_part_of_a_beam_become_additional_bars_anchored_past_the_change() {
    let mut model = base();
    let (a, b) = (node(&mut model, 0.0, 0.0, 0.0, Support::PINNED), node(&mut model, 5.0, 0.0, 0.0, Support::PINNED));
    let beam = member(&mut model, a, b, 1, MemberKind::Beam);
    let stretch = |start: f64, top: u32| RebarSectionData { start, layers: vec![layer(0.04, 0.012, top), layer(0.46, 0.016, 2)] };
    model.member_reinforcement.insert(
        beam,
        MemberReinforcementData {
            longitudinal: Vec::new(),
            shear: shear(0.25),
            stirrup_blocks: Vec::new(),
            longitudinal_sections: vec![stretch(0.0, 4), stretch(0.25, 2), stretch(0.75, 4), stretch(1.0, 4)],
        },
    );
    let rebar = detail_model(&model, &Ntc2018);
    let top: Vec<_> = rebar.bars_of(BarHost::Member(0)).filter(|bar| bar.diameter == 0.012).collect();
    let continuous: Vec<_> = top.iter().filter(|bar| bar.role == BarRole::Longitudinal).collect();
    let additional: Vec<_> = top.iter().filter(|bar| bar.role == BarRole::Additional).collect();
    assert_eq!((continuous.len(), additional.len()), (2, 4));
    close(continuous[0].length(), 4.94, "continuous top bar");
    // From the cover at the end to 1.25 m plus the anchorage of a top bar (poor bond).
    for bar in &additional {
        close(bar.length(), 1.25 + LB12_POOR - 0.03, "additional top bar");
    }
    let marks: std::collections::BTreeSet<u32> = additional.iter().map(|bar| bar.mark).collect();
    assert_eq!(marks.len(), 1);
    // The additional bars fill the inner places, the continuous ones the corners.
    let corners: Vec<f64> = continuous.iter().map(|bar| bar.points[0].y.abs()).collect();
    assert!(corners.iter().all(|y| (y - 0.106).abs() < TOLERANCE), "{corners:?}");
}

#[test]
fn a_plate_mesh_covers_both_faces_and_is_not_yet_verified() {
    let mut model = base();
    for (x, y) in [(0.0, 0.0), (4.0, 0.0), (4.0, 3.0), (0.0, 3.0)] {
        node(&mut model, x, y, 0.0, Support::FIXED);
    }
    model.shells.push(bimopen_structure::Shell { name: "S1".into(), nodes: vec![0, 1, 2, 3], material: 0, thickness: 0.20, foundation: None });
    model.shell_covers.insert(0, 0.03);
    model.project.shell_base_reinforcement.insert(0, ShellBaseReinforcementData { diameter: 0.012, spacing: [0.25, 0.25], angle: 0.0, ..Default::default() });
    let rebar = detail_model(&model, &Ntc2018);
    // Along x: 3 m less covers = 2.94 m → 12 bars of 3.94 m; along y: 3.94 m → 16 bars of 2.94 m; two faces.
    assert_eq!(rebar.bars.len(), 56);
    close(rebar.bars.iter().map(|bar| bar.length()).sum(), 2.0 * (12.0 * 3.94 + 16.0 * 2.94), "mesh length");
    assert!(rebar.bars.iter().all(|bar| !bar.verified && bar.role == BarRole::Mesh));
    let schedule = rebar.schedule();
    assert_eq!(schedule.iter().map(|row| row.count).collect::<Vec<_>>(), [24, 32]);
    // Direction 1 outermost: 10 − 3 − 0.6 cm from the mid-plane; direction 2 one diameter inside.
    let heights: std::collections::BTreeSet<i64> = rebar.bars.iter().map(|bar| (bar.points[0].z * 1000.0).round() as i64).collect();
    assert_eq!(heights.into_iter().collect::<Vec<_>>(), [-64, -52, 52, 64]);
}

#[test]
fn a_wall_mesh_has_horizontal_bars_outside_the_vertical_ones() {
    let mut model = base();
    for (x, z) in [(0.0, 0.0), (4.0, 0.0), (4.0, 3.0), (0.0, 3.0)] {
        node(&mut model, x, 0.0, z, Support::FIXED);
    }
    model.shells.push(bimopen_structure::Shell { name: "W1".into(), nodes: vec![0, 1, 2, 3], material: 0, thickness: 0.25, foundation: None });
    model.shell_covers.insert(0, 0.03);
    model.project.shell_wall_base_reinforcement.insert(
        0,
        ShellWallBaseReinforcementData {
            horizontal_diameter: 0.010,
            horizontal_spacing: 0.20,
            vertical_diameter: 0.012,
            vertical_spacing: 0.15,
            ..Default::default()
        },
    );
    let rebar = detail_model(&model, &Ntc2018);
    // Horizontal: 2.94/0.20 → 15 bars of 3.94 m; vertical: 3.94/0.15 → 27 bars of 2.94 m; two faces.
    let horizontal: Vec<_> = rebar.bars.iter().filter(|bar| bar.diameter == 0.010).collect();
    let vertical: Vec<_> = rebar.bars.iter().filter(|bar| bar.diameter == 0.012).collect();
    assert_eq!((horizontal.len(), vertical.len()), (30, 54));
    close(horizontal[0].length(), 3.94, "horizontal bar");
    close(vertical[0].length(), 2.94, "vertical bar");
    // 12.5 − 3 − 0.5 = 9 cm from the mid-plane; vertical ones 12.5 − 3 − 1 − 0.6 = 7.9 cm.
    assert!(horizontal.iter().all(|bar| (bar.points[0].y.abs() - 0.090).abs() < TOLERANCE));
    assert!(vertical.iter().all(|bar| (bar.points[0].y.abs() - 0.079).abs() < TOLERANCE));
}

#[test]
fn a_footing_carries_its_mesh_and_the_column_bars_end_in_it_with_feet() {
    let mut model = base();
    let (a, b) = (node(&mut model, 0.0, 0.0, 0.0, Support::FIXED), node(&mut model, 0.0, 0.0, 3.0, Support::FREE));
    let column = member(&mut model, a, b, 0, MemberKind::Column);
    reinforce(&mut model, column, vec![layer(0.045, 0.016, 2), layer(0.255, 0.016, 2)], 0.25);
    model.project.foundation_types = vec![FoundationData { half_side: 1.0, height: 0.6, ..FoundationData::default() }];
    model.node_foundations.insert(a, NodeFoundationData { foundation: 0, offset: [0.0, 0.0], rotation: 0.0, cover: 0.05, ..NodeFoundationData::default() });
    model
        .foundation_reinforcement
        .insert(a, FoundationReinforcementData { diameter: 0.014, spacing: [0.20, 0.20], angle: 0.0, top: false, ..Default::default() });
    let rebar = detail_model(&model, &Ntc2018);
    // A 2 m square, 5 cm cover: 1.9 m of room → 10 bars of 1.9 m each way, all one mark.
    let mesh: Vec<_> = rebar.bars_of(BarHost::Node(a)).collect();
    assert_eq!(mesh.len(), 20);
    assert!(mesh.iter().all(|bar| (bar.length() - 1.9).abs() < TOLERANCE && bar.mark == mesh[0].mark));
    let lowest = mesh.iter().map(|bar| bar.points[0].z).fold(f64::INFINITY, f64::min);
    close(lowest, -0.6 + 0.05 + 0.007, "bottom bars");
    // Column bars: down 0.6 − 0.05 − 2·0.014 = 0.522 m, a 5φ foot, up to 3 cm under the free top.
    for bar in rebar.bars_of(BarHost::Member(column)).filter(|bar| bar.role == BarRole::Longitudinal) {
        close(bar.length(), 3.0 - 0.03 + 0.522 + 0.08, "column bar with foot");
        close(bar.points[1].z, -0.522, "foot level");
    }
    assert!(rebar.missing.iter().all(|missing| missing.reason != MissingReason::BaseAnchorage));
}

#[test]
fn joint_stirrups_fill_the_depth_of_the_beam_around_the_node() {
    let mut model = portal();
    model.node_reinforcement.insert(1, NodeReinforcementData { diameter: 0.010, spacing: 0.125, legs_x: 2, legs_y: 2, ..NodeReinforcementData::default() });
    let rebar = detail_model(&model, &Ntc2018);
    let joint: Vec<_> = rebar.bars_of(BarHost::Node(1)).collect();
    // 50 cm at 12.5 cm: 5 stirrups from 2.75 to 3.25 m; 23 × 23 cm axis plus 2·10 cm hooks.
    assert_eq!(joint.len(), 5);
    close(joint[0].length(), 4.0 * 0.23 + 0.20, "joint stirrup");
    let heights: Vec<f64> = joint.iter().map(|bar| bar.points[1].z).collect();
    close(heights[0], 2.75, "first joint stirrup");
    close(heights[4], 3.25, "last joint stirrup");
}

#[test]
fn what_the_data_does_not_place_is_reported() {
    let mut model = portal();
    model.member_reinforcement.get_mut(&2).expect("beam").shear.bent_bars = Some(Default::default());
    model.node_reinforcement.insert(0, NodeReinforcementData::default());
    model.sections.push(Section { name: "zero".into(), area: 0.0, iy: 0.0, iz: 0.0, it: 0.0, ..Default::default() });
    let odd = member(&mut model, 0, 2, 2, MemberKind::Beam);
    let rebar = detail_model(&model, &Ntc2018);
    let reasons: Vec<MissingReason> = rebar.missing.iter().map(|missing| missing.reason).collect();
    assert!(reasons.contains(&MissingReason::BentBars));
    assert!(reasons.contains(&MissingReason::JointWithoutMembers));
    assert!(reasons.contains(&MissingReason::Section));
    assert_eq!(rebar.bars_of(BarHost::Member(odd)).count(), 0);
}

#[test]
fn stirrup_blocks_keep_their_design_spacing() {
    use bimopen_structure::{StirrupBlock, stirrup_positions};
    let mut model = portal();
    let beam = model.member_reinforcement.get_mut(&2).expect("beam");
    // Densified ends: 10 cm over the first and last fifth, 23 cm in between (not a divisor of the span).
    beam.stirrup_blocks =
        vec![StirrupBlock { start: 0.0, spacing: 0.10 }, StirrupBlock { start: 0.2, spacing: 0.23 }, StirrupBlock { start: 0.8, spacing: 0.10 }];
    let stations = stirrup_positions(&model, 2, &Ntc2018).expect("covered");
    // Each stirrup takes the spacing of the block it stands in: 0.20, 0.30 … 1.00 (9 at 10 cm);
    // from 1.00 at 23 cm: 1.23 … 3.99 (13), the last still before 4.00 m; from 3.99 at 23 cm to
    // 4.22, then at 10 cm 4.32 … 4.72 (5); 4.82 would pass 4.80, so the last stands at 4.80: 29.
    close(stations[0], 0.20, "first");
    close(stations[8], 1.00, "end of the first block");
    close(stations[9], 1.23, "first of the middle block");
    close(stations[21], 3.99, "last at 23 cm inside the middle block");
    close(stations[22], 4.22, "first in the last block");
    close(stations[23], 4.32, "back to 10 cm");
    close(stations[stations.len() - 1], 4.80, "last");
    assert_eq!(stations.len(), 29);
    for pair in stations[..28].windows(2) {
        let spacing = pair[1] - pair[0];
        assert!((spacing - 0.10).abs() < 1.0e-9 || (spacing - 0.23).abs() < 1.0e-9, "{spacing}");
    }
}

/// The code minimum on a portal whose beam hangs from its top (the default justification):
/// every bar inside its member's outline, closer stirrups at the ends, joint stirrups at the
/// beam's real depth.
#[test]
fn the_seeded_cage_lies_inside_the_members_and_closes_up_at_the_ends() {
    let mut model = base();
    let (a, b) = (node(&mut model, 0.0, 0.0, 0.0, Support::FIXED), node(&mut model, 0.0, 0.0, 3.0, Support::FREE));
    let (c, d) = (node(&mut model, 5.0, 0.0, 0.0, Support::FIXED), node(&mut model, 5.0, 0.0, 3.0, Support::FREE));
    let columns = [member(&mut model, a, b, 0, MemberKind::Column), member(&mut model, c, d, 0, MemberKind::Column)];
    let beam = member(&mut model, b, d, 1, MemberKind::Beam);
    model.members[beam].source_element = Some(9);
    model.element_section_offsets.insert(9, [0.0, -0.25]);
    bimopen_structure::seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered");
    let rebar = detail_model(&model, &Ntc2018);

    for column in columns {
        let x = model.nodes[model.members[column].start].position.x;
        let stirrups: Vec<_> = rebar.bars.iter().filter(|bar| bar.host == BarHost::Member(column) && bar.role == BarRole::Stirrup).collect();
        assert!(!stirrups.is_empty(), "column {column} has stirrups");
        for point in stirrups.iter().flat_map(|bar| bar.points.iter()) {
            assert!((point.x - x).abs() <= 0.15 - 0.03 && point.y.abs() <= 0.15 - 0.03, "column stirrup inside the cover: {point:?}");
        }
    }
    let beam_bars: Vec<_> = rebar.bars.iter().filter(|bar| bar.host == BarHost::Member(beam)).collect();
    for bar in beam_bars.iter().filter(|bar| bar.role != BarRole::Longitudinal) {
        for point in &bar.points {
            assert!(point.z <= 3.0 - 0.03 + 1.0e-9 && point.z >= 2.5 + 0.03 - 1.0e-9, "beam stirrup within the hanging section: {point:?}");
        }
    }
    for bar in beam_bars.iter().filter(|bar| bar.role == BarRole::Longitudinal) {
        let z = bar.points.iter().map(|point| point.z).fold(f64::NAN, f64::max);
        assert!(z < 3.0 && z > 2.5, "beam bar within the section: {z}");
    }
    let stations = bimopen_structure::rebar_detail::stirrup_positions(&model, beam, &Ntc2018).expect("covered");
    let (end, middle) = (stations[1] - stations[0], stations[stations.len() / 2 + 1] - stations[stations.len() / 2]);
    assert!(end < middle - 1.0e-6, "closer at the ends: {end} vs {middle}");
    // The columns' bars stop under the top of the hanging beam.
    for column in columns {
        let top =
            rebar.bars.iter().filter(|bar| bar.host == BarHost::Member(column)).flat_map(|bar| bar.points.iter()).map(|point| point.z).fold(f64::NAN, f64::max);
        assert!(top <= 3.0 - 0.03 + 1.0e-9, "column bars inside the beam: top {top}");
    }
    let joint: Vec<_> = rebar.bars.iter().filter(|bar| bar.role == BarRole::JointStirrup).collect();
    assert!(!joint.is_empty(), "joint stirrups seeded");
    for point in joint.iter().flat_map(|bar| bar.points.iter()) {
        assert!(point.z <= 3.0 + 1.0e-9 && point.z >= 2.5 - 1.0e-9, "joint stirrups across the beam's depth: {point:?}");
    }
}
