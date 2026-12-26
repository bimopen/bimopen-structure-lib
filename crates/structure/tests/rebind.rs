// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Stored calculation data on a model derived again with its elements in another order, or with some gone.
mod common;

use std::collections::BTreeMap;

use bimopen_structure::geom::V3;
use bimopen_structure::project_store::rebind;
use bimopen_structure::*;

const COUNT: usize = 3;

/// The places of the elements in a model: the same everywhere, or the last first.
#[derive(Clone, Copy)]
struct Order {
    reversed: bool,
}

impl Order {
    fn of(self, count: usize, index: usize) -> usize {
        if self.reversed { count - 1 - index } else { index }
    }

    /// Of a member, a shell, a section, a material or a level.
    fn at(self, index: usize) -> usize {
        self.of(COUNT, index)
    }

    /// Of a node: two for each member and four for each shell.
    fn node(self, index: usize) -> usize {
        self.of(6 * COUNT, index)
    }

    fn list<T>(self, mut items: Vec<T>) -> Vec<T> {
        if self.reversed {
            items.reverse();
        }
        items
    }
}

const STORED: Order = Order { reversed: false };
const DERIVED: Order = Order { reversed: true };

/// Three beams, elements 10, 11 and 12, and three shells apart from one another.
fn derived(order: Order) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    let mut nodes = Vec::new();
    for index in 0..6 * COUNT {
        let mut one = AnalysisModel::default();
        let row = (index / 2) as f64;
        common::node(&mut one, [(index % 2) as f64 * 6.0, 4.0 * row, 3.0], Support::FREE);
        nodes.push(Node { name: format!("N{index}"), ..one.nodes.remove(0) });
    }
    model.nodes = order.list(nodes);
    model.materials =
        order.list((0..COUNT).map(|index| Material { elastic_modulus: 30.0e9 + index as f64, ..Material::concrete(format!("C{index}")) }).collect());
    model.sections = order.list((0..COUNT).map(|index| Section::rectangular(format!("S{index}"), 0.3, 0.4 + 0.1 * index as f64)).collect());
    model.levels = order.list((0..COUNT).map(|index| LevelData { name: format!("L{index}"), height: 3.0 * index as f64, rigid_diaphragm: false }).collect());
    let mut members = Vec::new();
    for index in 0..COUNT {
        let mut one = AnalysisModel::default();
        common::member(&mut one, order.node(2 * index), order.node(2 * index + 1), order.at(index));
        let member = one.members.remove(0);
        members.push(Member { name: format!("M{index}"), material: order.at(index), source_element: Some(10 + index as u64), ..member });
    }
    model.members = order.list(members);
    let shell = |index: usize| {
        let first = 2 * COUNT + 4 * index;
        let nodes = [first, first + 1, first + 3, first + 2].map(|node| order.node(node)).to_vec();
        Shell { name: format!("W{index}"), nodes, material: order.at(index), thickness: 0.2, foundation: None }
    };
    model.shells = order.list((0..COUNT).map(shell).collect());
    model
}

/// Every datum that names an element by its index, on the first or the last, that the other order moves.
fn assign(model: &mut AnalysisModel, order: Order) {
    let (first, last) = (order.at(0), order.at(2));
    let (node, other) = (order.node(0), order.node(5));
    let p = &mut model.project;
    p.material_data = [(first, MaterialData { concrete_strength: 33.0e6, ..MaterialData::c30_37_b450c() })].into();
    p.profile_data = [(first, ProfileData { dimensions: [0.3, 0.4, 0.0, 0.0], ..ProfileData::default() })].into();
    p.custom_sections = [(last, CustomSectionData { points: vec![[0.0, 0.0], [0.3, 0.0], [0.3, 0.6], [0.0, 0.6]], grid: 20 })].into();

    p.frame_pushover = FramePushoverSettings { control_node: other, steps: 7, ..Default::default() };
    p.cyclic_links = CyclicLinkData { control_node: node, deformation_history: "0 1".into(), ..Default::default() };

    p.foundation_types = vec![FoundationData { material: last, half_side: 0.4, ..Default::default() }];
    let sheets = WallPolymer { material: first, ..Default::default() };
    p.wall_reinforcement_types = vec![WallReinforcementData { name: "A".into(), composite: Some(WallComposite::Sheets(sheets)), ..Default::default() }];
    p.wrapping_types = vec![WrappingData { name: "A".into(), material: last, ..Default::default() }];

    p.shell_reinforcement = [(first, vec![zone(first)])].into();
    p.shell_base_reinforcement = [(first, ShellBaseReinforcementData { material: last, ..Default::default() })].into();
    p.shell_wall_base_reinforcement = [(first, ShellWallBaseReinforcementData { material: last, ..Default::default() })].into();
    p.snow_roof_assignments = [(first, RoofSide::Second)].into();
    p.wind_assignments = [(first, WindSide::Leeward)].into();
    p.shell_wall_reinforcements = [(first, 0)].into();
    let state = MasonryStateData {
        masonry: "A".into(),
        good_mortar: true,
        mortar_strength: None,
        courses: false,
        connected: false,
        interlocking: None,
        hollow_blocks: false,
    };
    p.shell_masonry_states = [(first, state)].into();
    p.shell_masonry_spandrels = [(first, MasonrySpandrelData { carried: true, ..Default::default() })].into();
    p.secondary_shells = [first].into();
    p.local_mechanisms = vec![LocalMechanismData { shell: last, element_period: 0.2, ..Default::default() }];

    p.member_ribs = [(first, RibModel::default())].into();
    p.member_plastic_hinges = [(first, hinge(0))].into();
    p.member_further_hinges = [(first, vec![hinge(1)])].into();
    p.member_section_hinges = [(first, SectionHinges { ends: [true, false], ..Default::default() })].into();
    p.unchecked_works = vec![UncheckedWork { name: "A".into(), members: vec![first], nodes: vec![node], shells: vec![first] }];
    p.member_wall_reinforcements = [(first, 0)].into();
    p.member_wrappings = [(first, 0)].into();

    p.verification_summaries =
        vec![VerificationElementSummary { member: last, name: "M2".into(), utilization: Some(0.5), satisfied: Some(true), governing: None }];
    p.groups = vec![ElementGroup { members: vec![first, order.at(1)], shells: vec![last], ..group() }];
    p.stairs =
        vec![StairRecord { data: StairData { section: last, ..Default::default() }, nodes: vec![node, other], members: vec![first], shells: vec![last] }];
    p.trusses =
        vec![TrussRecord { data: TrussData { sections: [first, last, first, last], ..Default::default() }, nodes: vec![other], members: vec![last, first] }];
    p.floors = vec![FloorRecord {
        master: node,
        nodes: vec![other, order.node(1)],
        load_case: 0,
        pressure: -2000.0,
        span_direction: Default::default(),
        rotation: 0.0,
    }];

    model.nodes[node].support = Support::FIXED;
    model.node_loads = vec![NodeLoad { case: 0, node: other, force: V3::new(0.0, 0.0, -1.0), moment: V3::ZERO }];
    model.support_settlements = vec![SupportSettlement { case: 0, node, displacement: [0.001; 6] }];
    model.member_loads = vec![MemberLoad { member: last, source_floor: Some(node), ..Default::default() }];
    model.member_point_loads = vec![MemberPointLoad { member: first, station: 2.0, ..Default::default() }];
    model.thermal_loads = vec![ThermalLoad { case: 0, member: last, uniform: 15.0, gradient: 0.0, depth: 0.3 }];
    model.shell_edge_loads = vec![edge_load(last)];
    model.block_instances = vec![BlockInstance { block: 0, origin: V3::ZERO, nodes: vec![node, other], members: vec![last], shells: vec![first] }];
    model.member_reinforcement = [(first, bars())].into();
    model.prestrain_loads = vec![PrestrainLoad { member: last, ..Default::default() }];
    model.surface_loads = vec![SurfaceLoad { shell: last, pressure: -1.0, ..Default::default() }];
    model.shell_thermal_loads = vec![ShellThermalLoad { case: 0, shell: last, uniform: 10.0 }];
    model.shell_supports = vec![ShellSupport { shell: last, edge: Some(1), support: Support::FIXED }];
    model.links = vec![LinkElement { start: node, end: other, ..Default::default() }];
    model.connections = vec![ConnectionElement { start: other, end: node, ..Default::default() }];
    model.rigid_links = vec![RigidLink { master: node, slave: other, kind: RigidLinkKind::Body }];
    model.force_joints = vec![ForceJointData { node: other, plate_material: last, ..Default::default() }];
    for map in [&mut model.member_stiffness, &mut model.member_stratigraphy] {
        map.insert(first, 0);
    }
    model.node_foundations = [(node, NodeFoundationData { rotation: 0.3, ..Default::default() })].into();
    model.foundation_reinforcement = [(node, FoundationReinforcementData { material: last, ..Default::default() })].into();
    model.node_reinforcement = [(node, NodeReinforcementData { material: last, ..Default::default() })].into();
    model.member_covers = [(first, 0.045)].into();
    model.member_verification = [(first, MemberVerificationData::default())].into();
    model.shell_covers = [(first, 0.05)].into();
}

fn zone(shell: usize) -> ShellReinforcementZone {
    ShellReinforcementZone {
        shell,
        center_x: 1.0,
        center_y: 1.0,
        width: 1.0,
        height: 1.0,
        diameter: 0.012,
        spacing: [0.2, 0.0],
        anchorage: 0.0,
        face: None,
        column: None,
    }
}

fn bars() -> MemberReinforcementData {
    MemberReinforcementData { longitudinal: Vec::new(), shear: RcShearReinforcement::default(), stirrup_blocks: Vec::new(), longitudinal_sections: Vec::new() }
}

fn edge_load(shell: usize) -> ShellEdgeLoad {
    let force = V3::new(0.0, 0.0, -1.0);
    ShellEdgeLoad { case: 0, shell, edge: 2, global_start: force, global_end: force, local_start: V3::ZERO, local_end: None }
}

fn hinge(end: usize) -> PlasticHingeData {
    PlasticHingeData { end, dof: 4, material: 0 }
}

fn group() -> ElementGroup {
    ElementGroup { name: "G".into(), kind: Default::default(), members: Vec::new(), shells: Vec::new() }
}

/// The fields that two models have different.
fn different(found: &AnalysisModel, wanted: &AnalysisModel) -> Vec<String> {
    let fields = |model: &AnalysisModel| {
        let all = serde_json::to_value(model).expect("values");
        let mut fields: BTreeMap<String, serde_json::Value> = BTreeMap::new();
        for (name, value) in all.as_object().expect("model") {
            match value.as_object().filter(|_| name == "project") {
                Some(project) => fields.extend(project.iter().map(|(name, value)| (format!("project.{name}"), value.clone()))),
                None => drop(fields.insert(name.clone(), value.clone())),
            }
        }
        fields
    };
    let (found, wanted) = (fields(found), fields(wanted));
    wanted.keys().filter(|name| found.get(*name) != wanted.get(*name)).cloned().collect()
}

/// The names of what was left out of a field, in order.
fn lost(rebound: &Rebound, data: &str) -> Vec<(EntityKind, String)> {
    rebound.unplaced.iter().filter(|lost| lost.data == data).map(|lost| (lost.entity, lost.name.clone())).collect()
}

#[test]
fn every_index_follows_its_element_when_the_order_changes() {
    let (mut stored, fresh, mut expected) = (derived(STORED), derived(DERIVED), derived(DERIVED));
    assign(&mut stored, STORED);
    assign(&mut expected, DERIVED);
    let rebound = rebind(&stored, &fresh);
    assert_eq!(rebound.unplaced, vec![]);
    assert_eq!((rebound.dropped_loads, rebound.dropped_assignments), (0, 0));
    assert_eq!(different(&rebound.model, &expected), Vec::<String>::new());
    assert_eq!(rebound.model, expected);
    // And back again.
    assert_eq!(rebind(&rebound.model, &derived(STORED)).model, stored);
}

#[test]
fn what_finds_no_element_is_named_and_goes_to_no_other() {
    let (mut stored, mut fresh) = (derived(STORED), derived(DERIVED));
    assign(&mut stored, STORED);
    // The first beam, with its first node, and the last shell are gone.
    let (member, shell, node) = (DERIVED.at(0), DERIVED.at(2), DERIVED.node(0));
    assert_eq!((member, shell, node), (2, 0, 17));
    fresh.members.remove(member);
    fresh.shells.remove(shell);
    fresh.nodes.remove(node);
    fresh.levels.remove(DERIVED.at(2));
    let rebound = rebind(&stored, &fresh);
    let (model, project) = (&rebound.model, &rebound.model.project);

    let beam = vec![(EntityKind::Member, "M0".to_string())];
    for data in ["member_plastic_hinges", "member_further_hinges", "member_section_hinges", "member_covers", "member_verification", "unchecked_works", "groups"]
    {
        assert!(lost(&rebound, data).contains(&beam[0]), "{data}");
    }
    assert_eq!(lost(&rebound, "member_point_loads"), beam);
    assert!(project.member_plastic_hinges.is_empty() && project.member_further_hinges.is_empty() && project.member_section_hinges.is_empty());
    assert!(model.member_covers.is_empty() && model.member_verification.is_empty() && model.member_point_loads.is_empty());

    let wall = vec![(EntityKind::Shell, "W2".to_string())];
    assert_eq!(lost(&rebound, "surface_loads"), wall);
    assert_eq!(lost(&rebound, "local_mechanisms"), wall);
    assert_eq!(lost(&rebound, "shell_supports"), wall);
    assert!(model.surface_loads.is_empty() && project.local_mechanisms.is_empty() && model.shell_supports.is_empty());

    let point = vec![(EntityKind::Node, "N0".to_string())];
    for data in ["nodes", "support_settlements", "cyclic_links", "node_foundations", "node_reinforcement", "links", "connections", "rigid_links", "floors"] {
        assert_eq!(lost(&rebound, data), point, "{data}");
    }
    assert!(model.node_foundations.is_empty() && model.links.is_empty() && project.floors.is_empty());
    assert!(model.nodes.iter().all(|node| node.support == Support::FREE));
    assert!(project.cyclic_links.control_node >= model.nodes.len(), "no other node takes its place");

    // The middle beam stays in its group.
    assert_eq!(project.groups[0].members, vec![1]);

    // The settlement of the node, the point load of the beam; pressure, warming and edge load of the shell.
    assert_eq!(rebound.dropped_loads, 5);
    let message = rebound.unplaced_message().expect("a message");
    for name in ["M0", "W2", "N0"] {
        assert!(message.contains(name), "{message}");
    }
}

#[test]
fn a_material_or_a_section_only_a_catalogue_names_comes_along() {
    let (mut stored, mut fresh) = (derived(STORED), derived(DERIVED));
    assign(&mut stored, STORED);
    // The project has no more the first beam and shell, nor their material and section.
    fresh.members.remove(2);
    fresh.shells.remove(2);
    fresh.materials.remove(2);
    fresh.sections.remove(2);
    let model = rebind(&stored, &fresh).model;
    let project = &model.project;
    let material = project.wall_reinforcement_types[0].sheets().expect("sheets").material;
    assert_eq!((material, &model.materials[2]), (2, &stored.materials[0]));
    assert_eq!(project.material_data.get(&2), stored.project.material_data.get(&0));
    assert_eq!((project.trusses[0].data.sections[0], &model.sections[2]), (2, &stored.sections[0]));
    assert_eq!(project.profile_data.get(&2), stored.project.profile_data.get(&0));
    assert_eq!((model.materials.len(), model.sections.len()), (3, 3));
}

#[test]
fn a_type_as_it_is_born_follows_its_material_too() {
    let mut stored = derived(STORED);
    stored.node_foundations = [(0, NodeFoundationData::default())].into();
    assert_eq!(stored.project.foundation_types[0].material, 0);
    let model = rebind(&stored, &derived(DERIVED)).model;
    assert_eq!(model.materials[model.project.foundation_types[0].material].name, "C0");
}

#[test]
fn a_section_with_new_numbers_keeps_its_name_and_not_its_old_shape() {
    let (mut stored, mut fresh) = (derived(STORED), derived(DERIVED));
    assign(&mut stored, STORED);
    fresh.sections[0] = Section::rectangular("S2", 0.3, 0.8);
    let rebound = rebind(&stored, &fresh);
    assert_eq!(rebound.model.project.trusses[0].data.sections[1], 0);
    assert!(rebound.model.project.custom_sections.is_empty());
    assert_eq!(lost(&rebound, "custom_sections"), vec![(EntityKind::Section, "S2".to_string())]);
}

#[test]
fn the_stored_shape_of_a_section_takes_the_place_of_the_one_derived() {
    let (mut stored, mut fresh) = (derived(STORED), derived(DERIVED));
    assign(&mut stored, STORED);
    // Section S2, a polygon in the stored model, is a rectangle in the derived one.
    fresh.project.profile_data = [(0, ProfileData { dimensions: [0.3, 0.6, 0.0, 0.0], ..ProfileData::default() })].into();
    let project = rebind(&stored, &fresh).model.project;
    assert_eq!(project.custom_sections.get(&0), stored.project.custom_sections.get(&2));
    assert_eq!(project.profile_data.get(&0), None);
}

/// A beam 6 m long, element 7, cut at these distances.
fn cut(at: &[f64]) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    model.sections.push(Section::rectangular("S", 0.3, 0.5));
    let mut last = common::node(&mut model, [0.0; 3], Support::FREE);
    for x in at.iter().chain(&[6.0]) {
        let next = common::node(&mut model, [*x, 0.0, 0.0], Support::FREE);
        let member = common::member(&mut model, last, next, 0);
        model.members[member].source_element = Some(7);
        last = next;
    }
    model
}

#[test]
fn a_beam_now_cut_keeps_its_hinges_at_its_ends_and_its_loads_where_they_are() {
    let mut stored = cut(&[]);
    stored.project.member_plastic_hinges.insert(0, hinge(0));
    stored.project.member_further_hinges.insert(0, vec![hinge(1)]);
    stored.project.member_section_hinges.insert(0, SectionHinges::default());
    stored.member_point_loads = vec![MemberPointLoad { member: 0, station: 5.0, ..Default::default() }];
    stored.member_covers.insert(0, 0.04);
    let rebound = rebind(&stored, &cut(&[2.0, 4.0]));
    assert_eq!(rebound.unplaced, vec![]);
    let project = &rebound.model.project;
    // One hinge at each end of the element and none at the cuts.
    let all: Vec<(usize, usize)> = project
        .member_plastic_hinges
        .iter()
        .map(|(member, hinge)| (*member, hinge.end))
        .chain(project.member_further_hinges.iter().flat_map(|(member, hinges)| hinges.iter().map(|hinge| (*member, hinge.end))))
        .collect();
    assert_eq!(all, vec![(0, 0), (2, 1)]);
    let ends: Vec<_> = project.member_section_hinges.iter().map(|(member, hinges)| (*member, hinges.ends)).collect();
    assert_eq!(ends, vec![(0, [true, false]), (2, [false, true])]);
    // 5 m from the start is 1 m into the third piece.
    let loads: Vec<_> = rebound.model.member_point_loads.iter().map(|load| (load.member, load.station)).collect();
    assert_eq!(loads, vec![(2, 1.0)]);
    assert_eq!(rebound.model.member_covers, [(0, 0.04), (1, 0.04), (2, 0.04)].into());
}

#[test]
fn a_beam_cut_otherwise_gives_each_piece_the_data_of_the_one_it_covers() {
    let mut stored = cut(&[1.0, 5.0]);
    stored.member_covers = [(0, 0.01), (1, 0.02), (2, 0.03)].into();
    stored.project.member_plastic_hinges.insert(1, hinge(0));
    let rebound = rebind(&stored, &cut(&[3.0]));
    // Each half covers 1 m of an end piece and 2 m of the middle one.
    assert_eq!(rebound.model.member_covers, [(0, 0.02), (1, 0.02)].into());
    assert_eq!(lost(&rebound, "member_covers"), vec![(EntityKind::Member, "M1".to_string()), (EntityKind::Member, "M3".to_string())]);
    // The hinge was 1 m from the start, where there is no longer an end.
    assert!(rebound.model.project.member_plastic_hinges.is_empty());
    assert_eq!(lost(&rebound, "member_plastic_hinges"), vec![(EntityKind::Member, "M2".to_string())]);
}

#[test]
fn what_only_the_project_has_stays_with_its_own_catalogue() {
    let (stored, mut fresh) = (derived(STORED), derived(DERIVED));
    let stiffness = StiffnessFactor { name: "Fondazioni".into(), ..StiffnessFactor::default() };
    fresh.project.stiffness_factors.push(stiffness.clone());
    fresh.member_stiffness.insert(1, 1);
    let mut stored = stored;
    stored.project.stiffness_factors = vec![StiffnessFactor::default(), StiffnessFactor { name: "Travi".into(), ..StiffnessFactor::default() }];
    let model = rebind(&stored, &fresh).model;
    assert_eq!(model.project.stiffness_factors[1].name, "Travi");
    assert_eq!(model.project.stiffness_factors.get(model.member_stiffness[&1]), Some(&stiffness));
}

/// Two cuts of the beam of 6 m: whole, and in pieces of 2 and 4 m, the second given first.
fn two_and_four() -> AnalysisModel {
    let mut model = cut(&[2.0]);
    model.members.reverse();
    model
}

fn down(z: f64) -> V3 {
    V3::new(0.0, 0.0, z)
}

/// The downward load at a place of the pieces laid one after the other, from the start of the element.
fn load_at(model: &AnalysisModel, x: f64) -> f64 {
    let on = |load: &MemberLoad| {
        let member = &model.members[load.member];
        let [start, end] = [member.start, member.end].map(|node| model.nodes[node].position.x);
        if x > start && x < end { load.global_force_at((x - start) / (end - start)).z } else { 0.0 }
    };
    model.member_loads.iter().map(on).sum()
}

fn load(member: usize, start: f64, end: f64) -> MemberLoad {
    MemberLoad { member, global_force_per_length: down(start), global_force_per_length_end: Some(down(end)), ..Default::default() }
}

#[test]
fn a_distributed_load_stays_where_it_is_when_the_beam_is_cut() {
    // From 0 to 6 kN/m along 6 m: x kN/m at x; and a trapezium with its corners at 1.5 and 4.5 m.
    let mut stored = cut(&[]);
    let corner = |fraction: f64| MemberLoadPoint { fraction, force: down(-9.0) };
    stored.member_loads = vec![load(0, 0.0, -6.0), MemberLoad { global_force_per_length_points: vec![corner(0.25), corner(0.75)], ..load(0, 0.0, 0.0) }];
    stored.member_loads[1].case = 1;
    let rebound = rebind(&stored, &two_and_four());
    assert_eq!(rebound.unplaced, vec![]);
    let of = |case: usize| AnalysisModel {
        member_loads: rebound.model.member_loads.iter().filter(|load| load.case == case).cloned().collect(),
        ..rebound.model.clone()
    };
    assert_eq!(rebound.model.member_loads.len(), 4);
    for (x, triangle, trapezium) in [(1.0, -1.0, -6.0), (1.5, -1.5, -9.0), (1.9, -1.9, -9.0), (2.1, -2.1, -9.0), (4.5, -4.5, -9.0), (5.5, -5.5, -3.0)] {
        assert!((load_at(&of(0), x) - triangle).abs() < 1.0e-9, "triangle at {x}");
        assert!((load_at(&of(1), x) - trapezium).abs() < 1.0e-9, "trapezium at {x}");
    }
    let counts: Vec<usize> = of(1).member_loads.iter().map(|load| load.global_force_per_length_points.len()).collect();
    assert_eq!(counts, vec![1, 1], "one corner on each piece");
}

#[test]
fn loads_of_two_pieces_stay_on_their_stretch_of_the_whole_beam() {
    let mut stored = cut(&[2.0]);
    stored.member_loads = vec![load(0, -1.0, -1.0), load(1, -5.0, -5.0)];
    let rebound = rebind(&stored, &cut(&[]));
    assert_eq!((rebound.unplaced.as_slice(), rebound.model.member_loads.len()), (&[][..], 1));
    for (x, value) in [(0.5, -1.0), (1.99, -1.0), (2.01, -5.0), (5.9, -5.0)] {
        assert!((load_at(&rebound.model, x) - value).abs() < 1.0e-9, "{x}");
    }
    // 1·2 + 5·4 = 22 kN in all, with moment 1·2·1 + 5·4·4 = 82 kNm about the start: 82/6 at the end.
    let mut model = rebound.model.clone();
    model.load_cases = vec![LoadCase { name: "G".into(), self_weight_factor: 0.0 }];
    model.materials = vec![Material { elastic_modulus: 30.0e9, poisson: 0.2, ..Material::default() }];
    model.nodes[0].support = Support { ux: true, uy: true, uz: true, rx: true, ry: false, rz: true };
    model.nodes[1].support = Support { ux: false, uy: true, uz: true, rx: true, ry: false, rz: true };
    let results = solve(&model, &Settings::default()).expect("solved");
    let reactions = [0, 1].map(|node| results.node_reaction(node).expect("reaction")[2]);
    assert!((reactions[1] - 82.0 / 6.0).abs() < 1.0e-5 && (reactions[0] + reactions[1] - 22.0).abs() < 1.0e-5, "{reactions:?}");
    // The same load on both pieces is one load of the whole beam.
    stored.member_loads = vec![load(0, -1.0, -3.0), load(1, -3.0, -7.0)];
    let whole = rebind(&stored, &cut(&[])).model.member_loads;
    assert_eq!(whole, vec![load(0, -1.0, -7.0)]);
}

#[test]
fn a_torsion_that_a_member_cannot_have_is_named() {
    let mut stored = cut(&[2.0]);
    stored.member_loads = vec![MemberLoad { torsion_per_length: 3.0, ..load(0, -1.0, -1.0) }, load(1, -1.0, -1.0)];
    let rebound = rebind(&stored, &cut(&[]));
    assert_eq!(lost(&rebound, "member_loads"), vec![(EntityKind::Member, "M1".to_string())]);
    assert_eq!(rebound.dropped_loads, 1);
    assert_eq!(rebound.model.member_loads, vec![MemberLoad { global_force_per_length: down(-1.0), ..Default::default() }]);
}

fn layer(count: u32) -> Vec<RebarLayerData> {
    vec![RebarLayerData { position: 0.0, depth: 0.45, diameter: 0.016, count }]
}

/// Three bars, from 1.5 m five and from 4.5 m two; stirrups at 10 cm, from 1.5 m at 20.
fn varied() -> MemberReinforcementData {
    let section = |start: f64, count: u32| RebarSectionData { start, layers: layer(count) };
    MemberReinforcementData {
        longitudinal_sections: vec![section(0.0, 3), section(0.25, 5), section(0.75, 2)],
        stirrup_blocks: vec![StirrupBlock { start: 0.0, spacing: 0.1 }, StirrupBlock { start: 0.25, spacing: 0.2 }],
        ..bars()
    }
}

/// Bars and stirrup spacing at a place of the element.
fn bars_at(model: &AnalysisModel, x: f64) -> (u32, f64) {
    let along = |member: &Member| [member.start, member.end].map(|node| model.nodes[node].position.x);
    let index = model.members.iter().position(|member| x > along(member)[0] && x < along(member)[1]).expect("a piece");
    let [start, end] = along(&model.members[index]);
    let (bars, station) = (&model.member_reinforcement[&index], (x - start) / (end - start));
    (bars.layers_at(station)[0].count, bars.shear_at(station).spacing)
}

#[test]
fn bars_stay_where_they_are_when_the_beam_is_cut_and_joined() {
    let mut stored = cut(&[]);
    stored.member_reinforcement.insert(0, varied());
    let along = [(1.4, (3, 0.1)), (1.6, (5, 0.2)), (1.9, (5, 0.2)), (2.1, (5, 0.2)), (4.4, (5, 0.2)), (4.6, (2, 0.2))];
    let split = rebind(&stored, &two_and_four());
    assert_eq!(split.unplaced, vec![]);
    let joined = rebind(&split.model, &cut(&[]));
    assert_eq!(joined.unplaced, vec![]);
    for (x, bars) in along {
        assert_eq!(bars_at(&split.model, x), bars, "cut, {x}");
        assert_eq!(bars_at(&joined.model, x), bars, "joined, {x}");
    }
    assert_eq!(joined.model.member_reinforcement[&0].longitudinal_sections, varied().longitudinal_sections);
}

#[test]
fn what_falls_outside_a_trimmed_beam_is_named() {
    // The first metre and the last two are gone: five bars from half a metre, the two at 4.5 m outside.
    let mut stored = cut(&[]);
    stored.member_reinforcement.insert(0, varied());
    stored.member_loads = vec![load(0, -2.0, -2.0), load(0, 0.0, -6.0)];
    stored.member_point_loads =
        vec![MemberPointLoad { member: 0, station: 3.0, ..Default::default() }, MemberPointLoad { member: 0, station: 5.0, ..Default::default() }];
    let mut fresh = cut(&[]);
    (fresh.nodes[0].position.x, fresh.nodes[1].position.x) = (1.0, 4.0);
    let rebound = rebind(&stored, &fresh);
    let beam = vec![(EntityKind::Member, "M1".to_string())];
    assert_eq!(lost(&rebound, "member_reinforcement"), beam);
    assert_eq!((bars_at(&rebound.model, 1.4), bars_at(&rebound.model, 1.6), bars_at(&rebound.model, 3.9)), ((3, 0.1), (5, 0.2), (5, 0.2)));
    // The uniform load loses nothing but its length; the other its ends, and a point load.
    assert_eq!((lost(&rebound, "member_loads"), lost(&rebound, "member_point_loads")), (beam.clone(), beam));
    assert_eq!(rebound.dropped_loads, 2);
    assert!((load_at(&rebound.model, 3.0) + 5.0).abs() < 1.0e-9);
    assert_eq!(rebound.model.member_point_loads[0].station, 2.0);
    // Grown by a metre, it goes on as at its end.
    fresh.nodes[0].position.x = 0.0;
    fresh.nodes[1].position.x = 7.0;
    let grown = rebind(&stored, &fresh);
    assert_eq!((grown.unplaced.as_slice(), bars_at(&grown.model, 6.5)), (&[][..], (2, 0.2)));
    assert!((load_at(&grown.model, 3.0) + 5.0).abs() < 1.0e-9 && (load_at(&grown.model, 6.5) + 8.0).abs() < 1.0e-9);
}

/// Where the ribs are along the element.
fn ribs(model: &AnalysisModel) -> Vec<f64> {
    let mut places = Vec::new();
    for (index, ribs) in &model.project.member_ribs {
        ribs.validate().expect("a model of ribs");
        let [start, end] = [model.members[*index].start, model.members[*index].end].map(|node| model.nodes[node].position.x);
        places.extend(ribs.sections.iter().filter(|section| section.thickness.is_some()).map(|section| start + section.start * (end - start)));
        for (panel, ends) in ribs.panels.iter().zip(ribs.sections.windows(2)) {
            // Where the element is cut a panel goes on, up to its rib.
            let past = |side: usize, place: f64| {
                let open = ends[side].start == place && ends[side].thickness.is_none();
                ribs.beyond[side].filter(|_| open).map_or(0.0, |beyond| beyond.width)
            };
            let width = (ends[1].start - ends[0].start) * (end - start) + past(0, 0.0) + past(1, 1.0);
            assert!((panel.panel.panel_width - width).abs() < 1.0e-9);
        }
    }
    places.sort_by(f64::total_cmp);
    places.into_iter().map(|place| (place * 1.0e6).round() / 1.0e6).collect()
}

#[test]
fn ribs_stay_where_they_are_and_are_not_repeated() {
    // Ribs at 2 and 4 m, and two more in the panel between them, at 2.667 and 3.333.
    let mut stored = cut(&[]);
    let mut model = RibModel::uniform(4, 6.0, 0.012).expect("ribs");
    model.insert_ribs_at(6.0, &[2.0 + 2.0 / 3.0, 4.0 - 2.0 / 3.0], 0.012).expect("two more");
    stored.project.member_ribs.insert(0, model);
    let places = vec![2.0, 2.666667, 3.333333, 4.0];
    assert_eq!(ribs(&stored), places);
    for cuts in [&[2.0][..], &[3.0], &[1.0, 2.5, 5.0]] {
        let split = rebind(&stored, &cut(cuts));
        assert_eq!((split.unplaced.as_slice(), ribs(&split.model)), (&[][..], places.clone()), "{cuts:?}");
        let panels = |model: &AnalysisModel| -> Vec<(f64, bool)> {
            let panels = model.project.member_ribs.values().flat_map(|ribs| &ribs.panels);
            panels.map(|panel| ((panel.panel.panel_width * 1.0e6).round() / 1.0e6, panel.panel.stiffened)).collect()
        };
        // Each panel is as wide and as stiffened as before the cuts.
        assert!(panels(&split.model).iter().all(|panel| panels(&stored).contains(panel)), "{cuts:?} {:?}", panels(&split.model));
        let joined = rebind(&split.model, &cut(&[]));
        assert_eq!(panels(&joined.model), panels(&stored));
        assert_eq!((joined.unplaced.as_slice(), ribs(&joined.model)), (&[][..], places.clone()), "joined, {cuts:?}");
        // No false panel is left at the cuts.
        assert_eq!(joined.model.project.member_ribs[&0].sections.iter().filter(|section| section.thickness.is_none()).count(), 2, "{cuts:?}");
    }
    let mut trimmed = cut(&[]);
    trimmed.nodes[1].position.x = 3.0;
    let rebound = rebind(&stored, &trimmed);
    assert_eq!(ribs(&rebound.model), vec![2.0, 2.666667]);
    assert_eq!(lost(&rebound, "member_ribs"), vec![(EntityKind::Member, "M1".to_string())]);
}

#[test]
fn an_analysis_that_was_set_names_the_control_node_it_lost() {
    // A pushover is set by its hinges too, whatever its settings.
    let model = |hinged: bool, steps: usize, control: usize| {
        let mut model = derived(STORED);
        model.project.frame_pushover = FramePushoverSettings { control_node: control, steps, ..Default::default() };
        if hinged {
            model.project.member_plastic_hinges.insert(1, hinge(0));
        }
        model
    };
    let born = FramePushoverSettings::default();
    let mut fresh = derived(STORED);
    let gone = Node { position: V3::new(50.0, 50.0, 50.0), ..fresh.nodes[born.control_node].clone() };
    fresh.nodes[born.control_node] = gone;
    let name = vec![(EntityKind::Node, format!("N{}", born.control_node))];
    for (stored, wanted) in [
        (model(true, born.steps, born.control_node), name.clone()),
        (model(false, born.steps + 1, born.control_node), name),
        (model(false, born.steps, born.control_node), vec![]),
    ] {
        let rebound = rebind(&stored, &fresh);
        assert_eq!(lost(&rebound, "frame_pushover"), wanted);
        assert!(rebound.model.project.frame_pushover.control_node >= fresh.nodes.len());
    }
}

#[test]
fn the_outcome_of_a_check_that_no_longer_holds_is_named() {
    let mut stored = cut(&[]);
    stored.project.verification_summaries =
        vec![VerificationElementSummary { member: 0, name: "M1".into(), utilization: Some(0.5), satisfied: Some(true), governing: None }];
    let rebound = rebind(&stored, &cut(&[3.0]));
    assert!(rebound.model.project.verification_summaries.is_empty());
    assert_eq!(lost(&rebound, "verification_summaries"), vec![(EntityKind::Member, "M1".to_string())]);
}

#[test]
fn a_datum_carried_past_its_end_is_named() {
    let mut stored = cut(&[]);
    stored.member_reinforcement.insert(0, varied());
    stored.member_loads = vec![load(0, -2.0, -2.0)];
    stored.project.member_ribs.insert(0, RibModel::uniform(4, 6.0, 0.012).expect("ribs"));
    let grown = |length: f64| {
        let mut fresh = cut(&[3.0]);
        fresh.nodes[2].position.x = length;
        rebind(&stored, &fresh)
    };
    // As long as it was: nothing is said.
    assert_eq!((grown(6.0).adapted, grown(6.0).unplaced), (vec![], vec![]));
    let rebound = grown(7.0);
    let mut data: Vec<(EntityKind, &str, &str)> = rebound.adapted.iter().map(|data| (data.entity, data.name.as_str(), data.data)).collect();
    data.sort_by_key(|(_, _, data)| *data);
    let named = |data| (EntityKind::Member, "M1", data);
    assert_eq!(data, vec![named("member_loads"), named("member_reinforcement"), named("member_ribs")]);
    assert!(rebound.adapted_message().is_some_and(|message| message.contains("M1")) && grown(6.0).adapted_message().is_none());
}

#[test]
fn stirrups_that_give_way_and_a_torsion_left_out_are_named() {
    let mut stored = cut(&[2.0]);
    let kind =
        |diameter: f64| MemberReinforcementData { shear: RcShearReinforcement { stirrup_diameter: diameter, spacing: 0.1, ..Default::default() }, ..bars() };
    stored.member_reinforcement = [(0, kind(0.008)), (1, kind(0.010))].into();
    stored.member_loads = vec![MemberLoad { torsion_per_length: 3.0, ..load(1, -1.0, -1.0) }];
    let rebound = rebind(&stored, &cut(&[]));
    assert_eq!(rebound.model.member_reinforcement[&0].shear.stirrup_diameter, 0.010);
    assert_eq!(lost(&rebound, "member_reinforcement"), vec![(EntityKind::Member, "M1".to_string())]);
    assert_eq!(lost(&rebound, "member_loads"), vec![(EntityKind::Member, "M2".to_string())]);
}

fn block_of(model: &AnalysisModel) -> BlockDefinition {
    BlockDefinition::new("B", V3::ZERO, model)
}

#[test]
fn a_block_leaves_out_nothing_that_is_on_its_elements() {
    let mut source = derived(STORED);
    assign(&mut source, STORED);
    source.project.case_limit_states = [(0, VerificationLimitState::Service)].into();
    let mut model = AnalysisModel { load_cases: Vec::new(), ..Default::default() };
    let types = &mut model.project;
    (types.stiffness_factors, types.stratigraphies, types.connector_types) = Default::default();
    (types.foundation_types, types.infill_types, types.uniaxial_materials) = Default::default();
    model.project.blocks.push(block_of(&source));
    insert_block(&mut model, 0, V3::ZERO).expect("block");
    source.members.iter_mut().for_each(|member| member.source_element = None);
    // The settings of the project, its levels, the results of the checks, and the blocks themselves.
    let not_of_an_element = ["levels", "block_instances", "project.blocks", "project.verification_summaries", "project.frame_pushover", "project.cyclic_links"];
    let wrong: Vec<String> = different(&model, &source).into_iter().filter(|field| !not_of_an_element.contains(&field.as_str())).collect();
    assert_eq!(wrong, Vec::<String>::new());
}

#[test]
fn a_block_joins_the_catalogues_by_content() {
    let mut source = derived(STORED);
    assign(&mut source, STORED);
    let vault = WallVault { centre: Some(V3::new(3.0, 0.0, 1.0)), ..Default::default() };
    let mesh = |vault| WallReinforcementData {
        name: "V".into(),
        composite: Some(WallComposite::Mesh(WallMesh { vault, ..Default::default() })),
        ..Default::default()
    };
    source.project.wall_reinforcement_types.push(mesh(Some(vault)));
    source.project.member_wall_reinforcements.insert(1, 1);
    let mut model = AnalysisModel::default();
    // Other types before those of the block, and in the block one that nothing has.
    let types = &mut model.project;
    types.foundation_types.push(FoundationData { name: "Other".into(), ..Default::default() });
    types.wrapping_types.push(WrappingData { name: "Other".into(), ..Default::default() });
    types.wall_reinforcement_types.push(WallReinforcementData { name: "Other".into(), ..Default::default() });
    types.connector_types.insert(0, ConnectorData { name: "Other".into(), ..Default::default() });
    types.stiffness_factors.insert(0, StiffnessFactor { name: "Other".into(), ..Default::default() });
    types.stratigraphies.insert(0, Stratigraphy { name: "Other".into(), layers: Vec::new() });
    source.project.wrapping_types.push(WrappingData { name: "Unused".into(), ..Default::default() });
    model.materials.push(Material::steel("Other"));
    model.project.blocks.push(block_of(&source));
    insert_block(&mut model, 0, V3::ZERO).expect("block");
    let sizes = |project: &ProjectData| {
        let on_walls = [project.wrapping_types.len(), project.wall_reinforcement_types.len()];
        (project.foundation_types.len(), on_walls, project.connector_types.len(), project.stiffness_factors.len(), project.stratigraphies.len())
    };
    assert_eq!(sizes(&model.project), (3, [2, 3], 2, 2, 2));
    insert_block(&mut model, 0, V3::ZERO).expect("again");
    assert_eq!(sizes(&model.project), (3, [2, 3], 2, 2, 2));
    let project = &model.project;
    let foundation = &project.foundation_types[model.node_foundations[&0].foundation];
    assert_eq!((foundation.half_side, foundation.material, foundation.stratigraphy), (0.4, 3, 1));
    assert_eq!((model.connections[0].connector, model.force_joints[0].connector, model.force_joints[0].plate_material), (1, 1, 3));
    assert_eq!((model.member_stiffness[&0], model.member_stratigraphy[&0]), (1, 1));
    let wrapping = &project.wrapping_types[project.member_wrappings[&0]];
    assert_eq!((wrapping.name.as_str(), wrapping.material), ("A", 3));
    assert_eq!(project.wall_reinforcement_types[project.shell_wall_reinforcements[&0]].name, "A");
    assert_eq!((model.node_reinforcement[&0].material, model.foundation_reinforcement[&0].material), (3, 3));
    // The centre of a vault moves with it.
    insert_block(&mut model, 0, V3::new(0.0, 9.0, 0.0)).expect("elsewhere");
    let held = model.project.member_wall_reinforcements[&(2 * COUNT + 1)];
    let Some(WallComposite::Mesh(mesh)) = model.project.wall_reinforcement_types[held].composite else { panic!("a mesh") };
    assert_eq!(mesh.vault.and_then(|vault| vault.centre), Some(V3::new(3.0, 9.0, 1.0)));
}

#[test]
fn what_a_block_cannot_bring_is_named_and_an_index_of_nothing_is_refused() {
    let mut source = derived(STORED);
    assign(&mut source, STORED);
    source.node_levels = [(0, 1), (2, 2), (4, 2)].into();
    source.element_section_offsets = [(11, [0.0, 0.1]), (12, [0.0; 2])].into();
    source.project.case_limit_states = [(0, VerificationLimitState::Service)].into();
    let mut model = AnalysisModel { levels: vec![source.levels[1].clone()], ..Default::default() };
    let empty = model.clone();
    model.project.blocks.push(block_of(&source));
    let told = |unplaced: &[Unplaced]| unplaced.iter().map(|lost| (lost.data, lost.name.clone())).collect::<Vec<_>>();
    let case = source.load_cases[0].name.clone();
    // The load case was there already, without a limit state.
    let wanted = [("element_section_offsets", "M1"), ("block_instances", "1"), ("node_levels", "L2"), ("case_limit_states", case.as_str())];
    let wanted = wanted.map(|(data, name)| (data, name.to_string()));
    assert_eq!(told(&insert_block(&mut model, 0, V3::ZERO).expect("block").unplaced), wanted);
    assert_eq!(model.node_levels, [(0, 0)].into());
    assert_eq!(told(&update_block_instances(&mut model, 0).expect("update").unplaced), wanted);
    // Of what goes with its elements nothing is left empty.
    assert_eq!((model.project.groups.len(), model.project.stairs.len(), model.project.trusses.len(), model.project.floors.len()), (1, 1, 1, 1));
    delete_block_instance(&mut model, 0).expect("delete");
    let kept = &model.project;
    assert_eq!((kept.groups.len(), kept.stairs.len(), kept.trusses.len(), kept.floors.len()), (0, 0, 0, 0));
    // Higher than it was, no node is at the height of its level.
    assert!(told(&insert_block(&mut model, 0, V3::new(0.0, 0.0, 3.0)).expect("raised").unplaced).contains(&("node_levels", "L1".to_string())));

    let changes: [fn(&mut AnalysisModel); 6] = [
        |block| block.project.member_wrappings.extend([(0, 9)]),
        |block| block.project.shell_masonry_spandrels.extend([(9, MasonrySpandrelData::default())]),
        |block| block.node_foundations.extend([(99, NodeFoundationData::default())]),
        |block| block.force_joints[0].connector = 9,
        |block| block.project.foundation_types[0].stratigraphy = 9,
        |block| block.project.secondary_shells.extend([9]),
    ];
    for change in changes {
        let mut model = empty.clone();
        let mut block = block_of(&source);
        change(&mut block.model);
        model.project.blocks.push(block);
        let before = model.clone();
        assert!(insert_block(&mut model, 0, V3::ZERO).is_err());
        assert_eq!(model, before);
    }
}
