// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Members drawn one by one put together into a model, against hand values.
use bimopen_structure::element_loads::{ElementLoads, FloorLoad};
use bimopen_structure::geom::{V2, V3};
use bimopen_structure::{
    AnalysisModel, ElementGroup, FloorPanel, LoadCase, Material, Member, MemberKind, MemberLoad, MemberPointLoad, Node, NodeLoad, RibModel, RigidLink,
    RigidLinkKind, Section, Support, floor_member_loads, set_levels, snap_to_columns, split_members,
};

fn node(x: f64, y: f64, z: f64) -> Node {
    Node { name: String::new(), position: V3::new(x, y, z), support: Support::FREE, springs: [0.0; 6], mass: [0.0; 6] }
}

fn member(start: usize, end: usize, kind: MemberKind) -> Member {
    let releases = [[true, false, false], [false, true, false]];
    Member { name: String::new(), start, end, material: 0, section: 0, kind, releases, foundation: None, source_element: Some(start as u64), angle: 0.0 }
}

fn model(nodes: Vec<Node>, members: Vec<Member>) -> AnalysisModel {
    AnalysisModel {
        nodes,
        members,
        materials: vec![Material::concrete("C")],
        sections: vec![Section::rectangular("30x30", 0.30, 0.30)],
        load_cases: vec![LoadCase { name: "Q".into(), self_weight_factor: 0.0 }],
        ..AnalysisModel::default()
    }
}

#[test]
fn a_beam_drawn_to_a_columns_face_ends_on_its_axis() {
    let mut frame = model(
        vec![node(0.0, 0.0, 0.0), node(0.0, 0.0, 3.0), node(0.15, 0.0, 3.2), node(5.0, 0.0, 3.2)],
        vec![member(0, 1, MemberKind::Column), member(2, 3, MemberKind::Beam)],
    );
    assert_eq!(snap_to_columns(&mut frame), 1);
    assert_eq!(frame.nodes.len(), 3, "the beam's old end is gone");
    assert_eq!(frame.members[1].start, frame.members[0].end);
    assert_eq!(frame.nodes[frame.members[1].start].position, V3::new(0.0, 0.0, 3.0));
    assert_eq!(frame.nodes[frame.members[1].end].position, V3::new(5.0, 0.0, 3.2));
}

#[test]
fn what_names_the_nodes_after_a_beams_old_end_follows_them() {
    let mut frame = model(
        vec![node(0.0, 0.0, 0.0), node(0.0, 0.0, 3.0), node(0.15, 0.0, 3.2), node(5.0, 0.0, 3.2), node(2.5, 0.0, 3.2)],
        vec![member(0, 1, MemberKind::Column), member(2, 3, MemberKind::Beam)],
    );
    frame.node_loads.push(NodeLoad { case: 0, node: 3, force: V3::new(0.0, 0.0, -1000.0), moment: V3::ZERO });
    // The centre of a floor belongs to no member.
    frame.rigid_links.push(RigidLink { master: 4, slave: 3, kind: RigidLinkKind::Body });
    frame.node_levels.insert(3, 0);
    assert_eq!(snap_to_columns(&mut frame), 1);
    assert_eq!(frame.nodes.len(), 4);
    assert_eq!(frame.node_loads[0].node, 2);
    assert_eq!((frame.rigid_links[0].master, frame.rigid_links[0].slave), (3, 2));
    assert_eq!(frame.node_levels.keys().copied().collect::<Vec<_>>(), [2]);
}

#[test]
fn a_beam_far_from_a_column_stays_where_it_is() {
    let mut frame = model(
        vec![node(0.0, 0.0, 0.0), node(0.0, 0.0, 3.0), node(1.0, 0.0, 3.0), node(5.0, 0.0, 3.0)],
        vec![member(0, 1, MemberKind::Column), member(2, 3, MemberKind::Beam)],
    );
    let before = frame.clone();
    assert_eq!(snap_to_columns(&mut frame), 0);
    assert_eq!(frame, before);
}

#[test]
fn a_member_is_cut_where_others_end_on_it_and_keeps_its_end_releases() {
    let mut frame = model(
        vec![node(0.0, 0.0, 0.0), node(6.0, 0.0, 0.0), node(4.0, 0.0, 0.0), node(4.0, 3.0, 0.0), node(2.0, 0.0, 0.0), node(2.0, 3.0, 0.0)],
        vec![member(0, 1, MemberKind::Beam), member(2, 3, MemberKind::Beam), member(4, 5, MemberKind::Beam)],
    );
    assert_eq!(split_members(&mut frame), 2);
    let pieces: Vec<(usize, usize)> = frame.members[..3].iter().map(|piece| (piece.start, piece.end)).collect();
    assert_eq!(pieces, [(0, 4), (4, 2), (2, 1)]);
    assert_eq!(frame.members[0].releases, [[true, false, false], [false; 3]]);
    assert_eq!(frame.members[1].releases, [[false; 3]; 2]);
    assert_eq!(frame.members[2].releases, [[false; 3], [false, true, false]]);
    assert!(frame.members[..3].iter().all(|piece| piece.source_element == Some(0)));
}

#[test]
fn what_names_the_members_follows_the_pieces_they_are_cut_into() {
    let mut frame = model(
        vec![node(0.0, 0.0, 0.0), node(6.0, 0.0, 0.0), node(4.0, 0.0, 0.0), node(4.0, 3.0, 0.0), node(2.0, 0.0, 0.0), node(2.0, 3.0, 0.0)],
        vec![member(0, 1, MemberKind::Beam), member(2, 3, MemberKind::Beam), member(4, 5, MemberKind::Beam)],
    );
    let load = |member: usize| MemberLoad { member, global_force_per_length: V3::new(0.0, 0.0, -1000.0), ..Default::default() };
    frame.member_loads = vec![load(1), load(0)];
    // At 5 m of the first member: 1 m along its last piece.
    frame.member_point_loads = vec![MemberPointLoad { member: 0, station: 5.0, ..Default::default() }];
    frame.member_covers = [(0, 0.03), (2, 0.05)].into();
    frame.project.member_ribs = [(0, RibModel::uniform(4, 6.0, 0.012).expect("ribs")), (1, RibModel::default())].into();
    frame.project.groups = vec![ElementGroup { members: vec![0, 2], ..Default::default() }];
    assert_eq!(split_members(&mut frame), 2);
    assert_eq!(frame.member_loads.iter().map(|load| load.member).collect::<Vec<_>>(), [3, 0, 1, 2]);
    let place = &frame.member_point_loads[0];
    assert!(place.member == 2 && (place.station - 1.0).abs() < 1.0e-9, "{place:?}");
    assert_eq!(frame.member_covers, [(0, 0.03), (1, 0.03), (2, 0.03), (4, 0.05)].into());
    assert_eq!(frame.project.member_ribs.keys().copied().collect::<Vec<_>>(), [0, 1, 2, 3]);
    assert!([0, 1, 2].iter().all(|piece| frame.project.member_ribs[piece].panels[0].panel.stiffened));
    assert_eq!(frame.project.groups[0].members, [0, 1, 2, 4]);
}

#[test]
fn levels_are_sorted_and_take_the_nodes_at_their_height() {
    let mut frame = model(vec![node(0.0, 0.0, 0.0), node(0.0, 0.0, 3.0), node(0.0, 0.0, 1.5)], Vec::new());
    set_levels(&mut frame, vec![("First".into(), 3.0), ("Ground".into(), 0.0)]);
    assert_eq!(frame.levels.iter().map(|level| level.name.as_str()).collect::<Vec<_>>(), ["Ground", "First"]);
    assert_eq!(frame.node_levels.iter().map(|(node, level)| (*node, *level)).collect::<Vec<_>>(), [(0, 0), (1, 1)]);
}

/// A 4 × 5 m floor spanning along x: each of the two 5 m beams takes q·4/2 per metre.
#[test]
fn a_floor_loads_the_beams_across_its_span() {
    let frame = model(
        vec![node(0.0, 0.0, 3.0), node(0.0, 5.0, 3.0), node(4.0, 0.0, 3.0), node(4.0, 5.0, 3.0)],
        vec![member(0, 1, MemberKind::Beam), member(2, 3, MemberKind::Beam)],
    );
    let outline = vec![V2::new(0.0, 0.0), V2::new(4.0, 0.0), V2::new(4.0, 5.0), V2::new(0.0, 5.0)];
    let floor = FloorPanel { element: 9, outline, elevation: 3.0, span: Some(V2::new(1.0, 0.0)), raft: false };
    let loads = ElementLoads {
        point_loads: Vec::new(),
        floor_loads: vec![FloorLoad { case: 0, element: 9, pressure: 3_000.0 }, FloorLoad { case: 0, element: 10, pressure: 1.0 }],
    };
    let out = floor_member_loads(&frame, &[floor], &loads);
    assert_eq!(out.not_distributed, [10]);
    assert!(out.unsupported.abs() < 1.0e-6);
    assert_eq!(out.member_loads.len(), 2);
    for load in &out.member_loads {
        assert!((load.global_force_per_length.z + 6_000.0).abs() < 1.0e-6, "{load:?}");
    }
}
