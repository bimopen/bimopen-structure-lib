// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Point loads along elements and floor loads carried to the beams, against hand values.
use bimopen_structure::element_loads::{ElementLoads, ElementPointLoad, FloorLoad, PointLoadError, distribute, expand, from_bytes, to_bytes};
use bimopen_structure::geom::{V2, V3};
use bimopen_structure::{AnalysisModel, LoadCase, Material, Member, MemberKind, MemberLoad, Node, Section, Settings, Support, member_forces_at, solve};

fn node(x: f64, y: f64, z: f64, support: Support) -> Node {
    Node { name: String::new(), position: V3::new(x, y, z), support, springs: [0.0; 6], mass: [0.0; 6] }
}

fn member(start: usize, end: usize, element: u64) -> Member {
    Member {
        name: String::new(),
        start,
        end,
        material: 0,
        section: 0,
        kind: MemberKind::Beam,
        releases: [[false; 3]; 2],
        foundation: None,
        source_element: Some(element),
        angle: 0.0,
    }
}

fn base() -> AnalysisModel {
    AnalysisModel {
        materials: vec![Material::concrete("C")],
        sections: vec![Section::rectangular("30x50", 0.30, 0.50)],
        load_cases: vec![LoadCase { name: "Q".into(), self_weight_factor: 0.0 }],
        ..AnalysisModel::default()
    }
}

/// A 6 m beam on two supports, free to rotate about the horizontal axis across it.
fn simple_beam() -> AnalysisModel {
    let hinge = Support { ux: true, uy: true, uz: true, rx: true, ry: false, rz: false };
    let roller = Support { ux: false, uy: true, uz: true, rx: false, ry: false, rz: false };
    AnalysisModel { nodes: vec![node(0.0, 0.0, 0.0, hinge), node(6.0, 0.0, 0.0, roller)], members: vec![member(0, 1, 7)], ..base() }
}

fn point(ratio: f64) -> ElementPointLoad {
    ElementPointLoad { case: 0, element: 7, ratio, force: V3::new(0.0, 0.0, -12_000.0), moment: V3::ZERO }
}

#[test]
fn a_point_load_at_midspan_gives_the_textbook_reactions_and_moment() {
    let expanded = expand(&simple_beam(), &[point(0.5)]).expect("valid load");
    assert_eq!(expanded.model.members.len(), 2);
    assert_eq!(expanded.origin, [0, 0]);
    let results = solve(&expanded.model, &Settings::default()).expect("solved");
    let (left, right) = (results.node_reaction(0).expect("left")[2], results.node_reaction(1).expect("right")[2]);
    assert!((left - 6_000.0).abs() < 1.0 && (right - 6_000.0).abs() < 1.0, "{left} {right}");
    // M = P·L/4 = 18 kN·m under the load.
    let moment = member_forces_at(&expanded.model, &results, 0, 3.0).expect("forces").moment_y;
    assert!((moment.abs() - 18_000.0).abs() < 1.0, "{moment}");
}

#[test]
fn a_point_load_at_a_quarter_shares_the_reactions_three_to_one() {
    let expanded = expand(&simple_beam(), &[point(0.25)]).expect("valid load");
    let results = solve(&expanded.model, &Settings::default()).expect("solved");
    let (left, right) = (results.node_reaction(0).expect("left")[2], results.node_reaction(1).expect("right")[2]);
    assert!((left - 9_000.0).abs() < 1.0 && (right - 3_000.0).abs() < 1.0, "{left} {right}");
}

#[test]
fn loads_at_the_ends_go_on_the_nodes_and_two_loads_cut_twice() {
    let ends = expand(&simple_beam(), &[point(0.0), point(1.0)]).expect("valid loads");
    assert_eq!(ends.model.members.len(), 1);
    assert_eq!(ends.model.node_loads.iter().map(|load| load.node).collect::<Vec<_>>(), [0, 1]);
    let two = expand(&simple_beam(), &[point(0.5), point(0.75)]).expect("valid loads");
    assert_eq!(two.model.members.len(), 3);
    assert_eq!(two.origin, [0, 0, 0]);
    let cut_at: Vec<f64> = two.model.node_loads.iter().map(|load| two.model.nodes[load.node].position.x).collect();
    assert!((cut_at[0] - 3.0).abs() < 1.0e-9 && (cut_at[1] - 4.5).abs() < 1.0e-9, "{cut_at:?}");
}

#[test]
fn a_trapezoidal_load_keeps_its_shape_across_the_cut() {
    let mut model = simple_beam();
    model.member_loads.push(MemberLoad {
        case: 0,
        member: 0,
        global_force_per_length: V3::new(0.0, 0.0, -1_000.0),
        global_force_per_length_end: Some(V3::new(0.0, 0.0, -4_000.0)),
        ..MemberLoad::default()
    });
    let expanded = expand(&model, &[ElementPointLoad { force: V3::ZERO, ..point(1.0 / 3.0) }]).expect("valid load");
    let loads = &expanded.model.member_loads;
    assert_eq!(loads.len(), 2);
    assert_eq!(loads[0].global_force_per_length.z, -1_000.0);
    assert!((loads[0].global_force_per_length_end.expect("end").z + 2_000.0).abs() < 1.0e-9);
    assert!((loads[1].global_force_per_length.z + 2_000.0).abs() < 1.0e-9);
    assert_eq!(loads[1].global_force_per_length_end.expect("end").z, -4_000.0);
    // The total is the trapezoid's: (1 + 4)/2 · 6 = 15 kN.
    let results = solve(&expanded.model, &Settings::default()).expect("solved");
    let total = results.node_reaction(0).expect("left")[2] + results.node_reaction(1).expect("right")[2];
    assert!((total - 15_000.0).abs() < 1.0, "{total}");
}

#[test]
fn wrong_point_loads_are_typed_errors() {
    let model = simple_beam();
    assert_eq!(expand(&model, &[ElementPointLoad { element: 99, ..point(0.5) }]), Err(PointLoadError::UnknownElement { element: 99 }));
    assert_eq!(expand(&model, &[point(1.5)]), Err(PointLoadError::InvalidRatio { element: 7 }));
    assert_eq!(expand(&model, &[ElementPointLoad { case: 3, ..point(0.5) }]), Err(PointLoadError::InvalidCase { case: 3 }));
}

/// Four beams around a 5 × 6 m bay at 3 m.
fn bay() -> AnalysisModel {
    AnalysisModel {
        nodes: vec![
            node(0.0, 0.0, 3.0, Support::FIXED),
            node(5.0, 0.0, 3.0, Support::FIXED),
            node(5.0, 6.0, 3.0, Support::FIXED),
            node(0.0, 6.0, 3.0, Support::FIXED),
        ],
        members: vec![member(0, 1, 1), member(1, 2, 2), member(3, 2, 3), member(0, 3, 4)],
        ..base()
    }
}

const RECTANGLE: [V2; 4] = [V2 { x: 0.0, y: 0.0 }, V2 { x: 5.0, y: 0.0 }, V2 { x: 5.0, y: 6.0 }, V2 { x: 0.0, y: 6.0 }];

#[test]
fn a_one_way_floor_loads_the_two_beams_across_its_span() {
    // 5 kN/m² spanning 6 m: 5 · 6 / 2 = 15 kN/m on each beam along x, nothing on the others.
    let result = distribute(&bay(), 0, 5_000.0, &RECTANGLE, 3.0, V2::new(0.0, 1.0));
    assert_eq!(result.member_loads.iter().map(|load| load.member).collect::<Vec<_>>(), [0, 2]);
    for load in &result.member_loads {
        assert!((load.global_force_per_length.z + 15_000.0).abs() < 1.0e-6);
        assert!((load.global_force_per_length_end.expect("end").z + 15_000.0).abs() < 1.0e-6);
    }
    assert!((result.applied - 150_000.0).abs() < 1.0e-3, "{}", result.applied);
    assert!(result.unsupported < 1.0e-3);
}

#[test]
fn an_edge_without_a_beam_is_reported_as_unsupported() {
    let mut model = bay();
    model.members.remove(2);
    let result = distribute(&model, 0, 5_000.0, &RECTANGLE, 3.0, V2::new(0.0, 1.0));
    assert!((result.applied - 75_000.0).abs() < 1.0e-3);
    assert!((result.unsupported - 75_000.0).abs() < 1.0e-3);
    // Beams at another height do not carry the floor.
    assert!(distribute(&bay(), 0, 5_000.0, &RECTANGLE, 6.0, V2::new(0.0, 1.0)).member_loads.is_empty());
}

#[test]
fn a_triangular_floor_gives_triangular_loads_that_add_up_to_its_weight() {
    // Legs 4 m along x and 3 m along y, strips along y: the leg on x carries q·(3 − 0.75 x)/2.
    let triangle = [V2::new(0.0, 0.0), V2::new(4.0, 0.0), V2::new(0.0, 3.0)];
    let model = AnalysisModel {
        nodes: vec![node(0.0, 0.0, 0.0, Support::FIXED), node(4.0, 0.0, 0.0, Support::FIXED), node(0.0, 3.0, 0.0, Support::FIXED)],
        members: vec![member(0, 1, 1), member(1, 2, 2), member(2, 0, 3)],
        ..base()
    };
    let result = distribute(&model, 0, 2_000.0, &triangle, 0.0, V2::new(0.0, 1.0));
    assert_eq!(result.member_loads.len(), 2);
    let leg = &result.member_loads[0];
    assert!((leg.global_force_per_length.z + 3_000.0).abs() < 1.0, "{}", leg.global_force_per_length.z);
    assert!(leg.global_force_per_length_end.expect("end").z.abs() < 1.0);
    // Area 6 m² · 2 kN/m² = 12 kN, half on the leg and half on the hypotenuse.
    assert!((result.applied - 12_000.0).abs() < 1.0, "{}", result.applied);
    assert!(result.unsupported < 1.0);
}

#[test]
fn loads_on_elements_round_trip() {
    let loads = ElementLoads { point_loads: vec![point(0.4)], floor_loads: vec![FloorLoad { case: 0, element: 12, pressure: 2_000.0 }] };
    assert_eq!(from_bytes(&to_bytes(&loads).expect("encoded")).expect("readable"), loads);
    assert!(from_bytes(b"garbage").is_err());
}

#[test]
fn the_masses_of_the_loads_go_to_the_nodes_with_their_factors() {
    use bimopen_structure::{load_masses, with_load_masses};
    let mut model = simple_beam();
    model.load_cases.push(LoadCase { name: "G2".into(), self_weight_factor: 0.0 });
    // 10 kN/m of variable load with psi2 = 0.3 and a triangular permanent load up to 6 kN/m.
    model.member_loads.push(MemberLoad { case: 0, member: 0, global_force_per_length: V3::new(0.0, 0.0, -10_000.0), ..MemberLoad::default() });
    model.member_loads.push(MemberLoad {
        case: 1,
        member: 0,
        global_force_per_length: V3::ZERO,
        global_force_per_length_end: Some(V3::new(0.0, 0.0, -6_000.0)),
        ..MemberLoad::default()
    });
    let masses = load_masses(&model, &[(1, 1.0), (0, 0.3)]);
    // Variable: 0.3·60 kN, half each; permanent triangle of 18 kN: one third and two thirds.
    assert!((masses[0] - (0.3 * 30_000.0 + 6_000.0) / 9.81).abs() < 1.0e-6, "{}", masses[0]);
    assert!((masses[1] - (0.3 * 30_000.0 + 12_000.0) / 9.81).abs() < 1.0e-6, "{}", masses[1]);
    // An upward load adds no mass.
    model.node_loads.push(bimopen_structure::NodeLoad { case: 0, node: 0, force: V3::new(0.0, 0.0, 5_000.0), moment: V3::ZERO });
    assert_eq!(load_masses(&model, &[(1, 1.0), (0, 0.3)]), masses);
    let loaded = with_load_masses(&model, &[(1, 1.0), (0, 0.3)]);
    assert_eq!(loaded.nodes[1].mass[..3], [masses[1]; 3]);
    assert_eq!(loaded.nodes[1].mass[3..], [0.0; 3]);
}

#[test]
fn both_pieces_of_a_cut_member_keep_its_reinforcement_and_cover() {
    let mut model = simple_beam();
    let reinforcement = model.member_reinforcement(0);
    model.member_reinforcement.insert(0, reinforcement.clone());
    model.member_covers.insert(0, 0.04);
    let expanded = expand(&model, &[point(0.5)]).expect("expanded");
    assert_eq!(expanded.model.members.len(), 2);
    for piece in 0..2 {
        assert_eq!(expanded.model.member_reinforcement.get(&piece), Some(&reinforcement));
        assert_eq!(expanded.model.member_covers.get(&piece), Some(&0.04));
    }
}

#[test]
fn a_cut_member_keeps_the_corners_of_its_loads_and_its_bars_where_they_are() {
    let mut model = simple_beam();
    let corner = |fraction: f64| bimopen_structure::MemberLoadPoint { fraction, force: V3::new(0.0, 0.0, -8.0) };
    model.member_loads = vec![MemberLoad {
        global_force_per_length_points: vec![corner(0.25), corner(0.75)],
        global_force_per_length_end: Some(V3::ZERO),
        ..MemberLoad::default()
    }];
    let mut bars = model.member_reinforcement(0);
    bars.stirrup_blocks = vec![bimopen_structure::StirrupBlock { start: 0.0, spacing: 0.1 }, bimopen_structure::StirrupBlock { start: 0.75, spacing: 0.2 }];
    model.member_reinforcement.insert(0, bars);
    let pieces = expand(&model, &[point(0.5)]).expect("expanded").model;
    // Half way each piece is at the corner; the stirrups change half way along the second.
    let halves: Vec<f64> = pieces.member_loads.iter().map(|load| load.global_force_at(0.5).z).collect();
    assert_eq!(halves, vec![-8.0, -8.0]);
    let ends: Vec<f64> = pieces.member_loads.iter().flat_map(|load| [load.global_force_at(0.0).z, load.global_force_at(1.0).z]).collect();
    assert_eq!(ends, vec![0.0, -8.0, -8.0, 0.0]);
    let spacing = |piece: usize, station: f64| pieces.member_reinforcement[&piece].shear_at(station).spacing;
    assert_eq!([spacing(0, 0.9), spacing(1, 0.4), spacing(1, 0.6)], [0.1, 0.1, 0.2]);
}

#[test]
fn a_cut_member_has_its_hinges_at_its_ends_and_its_ribs_and_point_loads_where_they_are() {
    use bimopen_structure::{MemberPointLoad, PlasticHingeData, RibModel, SectionHinges};
    // 6 m, cut at 1.5 and then at 4.5 m.
    let mut model = simple_beam();
    let hinge = |end: usize| PlasticHingeData { end, dof: 4, material: 0 };
    model.project.member_plastic_hinges.insert(0, hinge(1));
    model.project.member_further_hinges.insert(0, vec![hinge(0)]);
    model.project.member_section_hinges.insert(0, SectionHinges::default());
    // Ribs at 2 and 4 m.
    model.project.member_ribs.insert(0, RibModel::uniform(4, 6.0, 0.012).expect("ribs"));
    let load = |station: f64| MemberPointLoad { member: 0, station, global_force: V3::new(0.0, 0.0, -station), ..Default::default() };
    model.member_point_loads = vec![load(1.0), load(3.0), load(5.0)];
    let pieces = expand(&model, &[point(0.25), point(0.75)]).expect("expanded").model;
    let along = |member: usize| [pieces.members[member].start, pieces.members[member].end].map(|node| pieces.nodes[node].position.x);
    let project = &pieces.project;

    let first = project.member_plastic_hinges.iter().map(|(member, hinge)| (*member, *hinge));
    let further = project.member_further_hinges.iter().flat_map(|(member, hinges)| hinges.iter().map(|hinge| (*member, *hinge)));
    let mut hinges: Vec<f64> = first.chain(further).map(|(member, hinge)| along(member)[hinge.end]).collect();
    hinges.sort_by(f64::total_cmp);
    assert_eq!(hinges, vec![0.0, 6.0]);
    let of_section = project.member_section_hinges.iter().flat_map(|(member, hinges)| (0..2).filter(|end| hinges.ends[*end]).map(|end| along(*member)[end]));
    let mut ends: Vec<f64> = of_section.collect();
    ends.sort_by(f64::total_cmp);
    assert_eq!(ends, vec![0.0, 6.0]);

    let mut ribs = Vec::new();
    for (member, model) in &project.member_ribs {
        let [start, end] = along(*member);
        ribs.extend(model.sections.iter().filter(|section| section.thickness.is_some()).map(|section| start + section.start * (end - start)));
    }
    ribs.sort_by(f64::total_cmp);
    assert!(ribs.len() == 2 && (ribs[0] - 2.0).abs() < 1.0e-9 && (ribs[1] - 4.0).abs() < 1.0e-9, "{ribs:?}");

    assert_eq!(pieces.member_point_loads.len(), 3);
    for load in &pieces.member_point_loads {
        let place = along(load.member)[0] + load.station;
        assert!((place + load.global_force.z).abs() < 1.0e-9 && place <= along(load.member)[1], "{place}");
    }
}

#[test]
fn both_pieces_of_a_cut_member_have_what_the_member_has_of_its_own() {
    use bimopen_structure::{MemberVerificationData, UncheckedWork};
    let mut model = simple_beam();
    model.member_verification.insert(0, MemberVerificationData { steel_shear_area: Some(0.002), ..Default::default() });
    let project = &mut model.project;
    project.unchecked_works = vec![UncheckedWork { name: "Tie".into(), members: vec![0], ..Default::default() }];
    for map in [&mut project.member_wall_reinforcements, &mut project.member_wrappings] {
        map.insert(0, 2);
    }
    let pieces = expand(&model, &[point(0.5)]).expect("expanded").model;
    assert_eq!(pieces.members.len(), 2);
    let project = &pieces.project;
    assert_eq!(pieces.member_verification.get(&1), model.member_verification.get(&0));
    assert_eq!(project.unchecked_works[0].members, [0, 1]);
    for map in [&project.member_wall_reinforcements, &project.member_wrappings] {
        assert_eq!(*map, [(0, 2), (1, 2)].into());
    }
}

#[test]
fn both_pieces_of_a_cut_member_are_in_its_groups() {
    use bimopen_structure::{BlockInstance, ElementGroup};
    let mut model = simple_beam();
    model.nodes.push(node(9.0, 0.0, 0.0, Support::FIXED));
    model.members.push(member(1, 2, 8));
    model.project.groups = vec![ElementGroup { members: vec![0, 1], ..Default::default() }, ElementGroup { members: vec![1], ..Default::default() }];
    model.block_instances = vec![BlockInstance { nodes: vec![0, 1], members: vec![0], ..Default::default() }];
    let pieces = expand(&model, &[point(0.5)]).expect("expanded").model;
    assert_eq!(pieces.project.groups[0].members, [0, 2, 1]);
    assert_eq!(pieces.project.groups[1].members, [1]);
    assert_eq!(pieces.block_instances[0].members, [0, 2]);
    // A load on a member that is not there is still refused, not left out.
    model.member_loads = vec![MemberLoad { member: 3, ..Default::default() }];
    let pieces = expand(&model, &[point(0.5)]).expect("expanded").model;
    assert!(pieces.member_loads.len() == 1 && solve(&pieces, &Settings::default()).is_err());
}

#[test]
fn a_rib_at_a_cut_stays_between_the_ends_of_the_member() {
    use bimopen_structure::RibModel;
    let panels = |model: &AnalysisModel, member: usize| -> Vec<(f64, bool)> {
        let panels = &model.project.member_ribs[&member].panels;
        panels.iter().map(|panel| ((panel.panel.panel_width * 1.0e6).round() / 1.0e6, panel.panel.stiffened)).collect()
    };
    let mut model = simple_beam();
    // One rib at 3 m, where the member is cut: it stiffens the panels on both sides.
    model.project.member_ribs.insert(0, RibModel::uniform(3, 6.0, 0.012).expect("ribs"));
    let pieces = expand(&model, &[point(0.5)]).expect("expanded").model;
    assert_eq!([panels(&pieces, 0), panels(&pieces, 1)], [vec![(3.0, true)], vec![(3.0, true)]]);
    // A cut in a panel leaves it as wide as it was, from the rib to the end of the member.
    let pieces = expand(&model, &[point(0.75), point(0.9)]).expect("expanded").model;
    assert_eq!(panels(&pieces, 0), vec![(3.0, true), (3.0, true)]);
    assert_eq!([panels(&pieces, 1), panels(&pieces, 2)], [vec![(3.0, true)], vec![(3.0, true)]]);
    // Ribs at the ends of the member alone stiffen no piece of it.
    let mut ends = RibModel::default();
    ends.insert_ribs_at(6.0, &[0.0, 6.0], 0.012).expect("ribs");
    model.project.member_ribs.insert(0, ends);
    let pieces = expand(&model, &[point(0.5)]).expect("expanded").model;
    assert_eq!([panels(&pieces, 0), panels(&pieces, 1)], [vec![(6.0, false)], vec![(6.0, false)]]);
}
