// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Five small complete buildings and the consistency checks they all have to pass.
//! The numbers the tests expect come from a separate direct-stiffness program and from hand formulas.
#![allow(dead_code)]

use bimopen_structure::{
    AnalysisModel, CombinationTerm, CombinedResults, FloorRecord, FloorSpanDirection, FoundationVerificationData, GeometryTransform, LoadCase, LoadCombination,
    Material, MaterialData, MaterialKind, Member, MemberForces, MemberKind, MemberLoad, MemberReinforcementData, MemberVerificationData, Node,
    NodeFoundationData, NodeLoad, ProfileData, ProfileKind, RcShearReinforcement, RebarLayerData, Results, RigidLink, RigidLinkKind, Section, Settings,
    Support, TransformScope, V3, VerificationEntry, VerificationKind, VerificationReport, apply_floor_load, combine_results, member_forces_at,
    member_forces_at_combined, solve, transform_model, verify_combination,
};
use bimopen_structure_norm_ntc2018::Ntc2018;
use std::f64::consts::PI;

pub const G: f64 = 9.81;

pub fn case(name: &str, self_weight_factor: f64) -> LoadCase {
    LoadCase { name: name.into(), self_weight_factor }
}

pub fn joint(model: &mut AnalysisModel, x: f64, y: f64, z: f64, support: Support) -> usize {
    let index = model.nodes.len();
    model.nodes.push(Node { name: format!("N{index}"), position: V3::new(x, y, z), support, springs: [0.0; 6], mass: [0.0; 6] });
    index
}

pub fn bar(model: &mut AnalysisModel, start: usize, end: usize, material: usize, section: usize, kind: MemberKind) -> usize {
    let index = model.members.len();
    let name = format!("M{index}");
    model.members.push(Member { name, start, end, material, section, kind, releases: [[false; 3]; 2], foundation: None, source_element: None, angle: 0.0 });
    index
}

/// A rectangle with the torsion constant of the Saint-Venant series.
pub fn rectangle(name: &str, width: f64, height: f64) -> Section {
    let (thin, long) = (width.min(height), width.max(height));
    let series = (0..30).map(|index| f64::from(2 * index + 1)).map(|n| (n * PI * long / 2.0 / thin).tanh() / n.powi(5)).sum::<f64>();
    let it = long * thin.powi(3) / 3.0 * (1.0 - 192.0 * thin / PI.powi(5) / long * series);
    Section { it, ..Section::rectangular(name, width, height) }
}

pub fn line(case: usize, member: usize, force: V3) -> MemberLoad {
    MemberLoad { case, member, global_force_per_length: force, ..MemberLoad::default() }
}

pub fn down(value: f64) -> V3 {
    V3::new(0.0, 0.0, -value)
}

pub fn push(model: &mut AnalysisModel, case: usize, node: usize, force: V3) {
    model.node_loads.push(NodeLoad { case, node, force, moment: V3::ZERO });
}

pub fn combination(name: &str, terms: &[(usize, f64)]) -> LoadCombination {
    LoadCombination { name: name.into(), terms: terms.iter().map(|(case, factor)| CombinationTerm { case: *case, factor: *factor }).collect() }
}

pub fn footing(model: &mut AnalysisModel, node: usize, width: f64, length: f64, capacity_pressure: f64) {
    let verification = Some(FoundationVerificationData { width, length, capacity_pressure });
    model.node_foundations.insert(node, NodeFoundationData { verification, cover: 0.045, ..NodeFoundationData::default() });
}

pub struct Concrete {
    pub model: AnalysisModel,
    /// Nodes [level][line y][line x].
    pub nodes: [[[usize; 3]; 2]; 3],
    pub masters: [usize; 2],
    pub columns: [[[usize; 3]; 2]; 2],
    /// X beams [storey][line y][bay].
    pub beams: [[[usize; 2]; 2]; 2],
}

/// Concrete frame of two bays (5 m) by one (4 m), storeys of 3.5 and 3.0 m; rigid floors with their master at
/// the centre; slabs spanning 4 m onto the X beams. Cases: own weight, slabs 5 kN/m², live load 2 kN/m²,
/// 100 + 200 kN along X, the same along Y, a couple of 100 kN·m on the roof.
pub fn concrete() -> Concrete {
    concrete_with(FloorSpanDirection::Y)
}

pub fn concrete_with(span_direction: FloorSpanDirection) -> Concrete {
    let mut model = AnalysisModel { name: "concrete".into(), ..AnalysisModel::default() };
    model.materials = vec![Material { elastic_modulus: 31_475.8e6, ..Material::concrete("C25/30") }];
    model.project.material_data.insert(0, MaterialData { concrete_strength: 25.0e6, concrete_tensile_strength: 2.565e6, ..MaterialData::c30_37_b450c() });
    model.sections = vec![rectangle("column 30x40", 0.30, 0.40), rectangle("beam 30x50", 0.30, 0.50), rectangle("beam 30x40", 0.30, 0.40)];
    model.load_cases = vec![case("G1", 1.0), case("G2", 0.0), case("Q", 0.0), case("Ex", 0.0), case("Ey", 0.0), case("T", 0.0)];
    let mut nodes = [[[0; 3]; 2]; 3];
    for (level, z) in [0.0, 3.5, 6.5].into_iter().enumerate() {
        for (row, y) in [0.0, 4.0].into_iter().enumerate() {
            for (column, x) in [0.0, 5.0, 10.0].into_iter().enumerate() {
                nodes[level][row][column] = joint(&mut model, x, y, z, if level == 0 { Support::FIXED } else { Support::FREE });
            }
        }
    }
    let held = Support { uz: true, rx: true, ry: true, ..Support::FREE };
    let masters = [3.5, 6.5].map(|z| joint(&mut model, 5.0, 2.0, z, held));
    let mut columns = [[[0; 3]; 2]; 2];
    let mut beams = [[[0; 2]; 2]; 2];
    for storey in 0..2 {
        for row in 0..2 {
            for column in 0..3 {
                columns[storey][row][column] = bar(&mut model, nodes[storey][row][column], nodes[storey + 1][row][column], 0, 0, MemberKind::Column);
            }
        }
    }
    for storey in 0..2 {
        let floor = nodes[storey + 1];
        for row in 0..2 {
            for bay in 0..2 {
                beams[storey][row][bay] = bar(&mut model, floor[row][bay], floor[row][bay + 1], 0, 1, MemberKind::Beam);
            }
        }
        for (front, back) in floor[0].into_iter().zip(floor[1]) {
            bar(&mut model, front, back, 0, 2, MemberKind::Beam);
        }
        for node in floor.into_iter().flatten() {
            model.rigid_links.push(RigidLink { master: masters[storey], slave: node, kind: RigidLinkKind::Diaphragm });
        }
        for bay in 0..2 {
            for (load_case, pressure) in [(1, -5.0e3), (2, -2.0e3)] {
                let z = model.nodes[floor[0][0]].position.z;
                let master = joint(&mut model, 2.5 + 5.0 * bay as f64, 2.0, z, Support::FREE);
                let corners = vec![floor[0][bay], floor[0][bay + 1], floor[1][bay + 1], floor[1][bay]];
                model.project.floors.push(FloorRecord { master, nodes: corners, load_case, pressure, span_direction, rotation: 0.0 });
                apply_floor_load(&mut model, master).expect("floor load");
            }
        }
    }
    for (load_case, direction) in [(3, V3::new(1.0, 0.0, 0.0)), (4, V3::new(0.0, 1.0, 0.0))] {
        push(&mut model, load_case, masters[0], direction * 100.0e3);
        push(&mut model, load_case, masters[1], direction * 200.0e3);
    }
    for row in nodes[2] {
        push(&mut model, 5, row[0], V3::new(0.0, -5.0e3, 0.0));
        push(&mut model, 5, row[2], V3::new(0.0, 5.0e3, 0.0));
    }

    let shear = RcShearReinforcement {
        area: 2.0 * PI * 0.008_f64.powi(2) / 4.0,
        spacing: 0.20,
        cot_theta: 2.0,
        strut_strength_factor: 0.5,
        ..RcShearReinforcement::default()
    };
    let layer = |depth: f64, count: u32| RebarLayerData { position: 0.0, depth, diameter: 0.016, count };
    for index in 0..model.members.len() {
        let longitudinal = match model.members[index].section {
            0 => vec![layer(0.05, 3), layer(0.20, 2), layer(0.35, 3)],
            1 => vec![layer(0.044, 4), layer(0.456, 4)],
            _ => vec![layer(0.044, 4), layer(0.356, 4)],
        };
        model.member_covers.insert(index, 0.028);
        let reinforcement = MemberReinforcementData { longitudinal, shear, stirrup_blocks: Vec::new(), longitudinal_sections: Vec::new() };
        model.member_reinforcement.insert(index, reinforcement);
    }
    for node in nodes[0].into_iter().flatten() {
        footing(&mut model, node, 2.0, 2.0, 250.0e3);
    }
    model.combinations = vec![combination("ULS", &[(0, 1.3), (1, 1.5), (2, 1.5)]), combination("seismic X", &[(0, 1.0), (1, 1.0), (2, 0.3), (3, 1.0)])];
    model.project.combination_limit_states.insert(1, bimopen_structure::VerificationLimitState::Seismic);
    Concrete { model, nodes, masters, columns, beams }
}

/// A bar with a ball joint at each end, free to twist at the first.
fn hinged(model: &mut AnalysisModel, start: usize, end: usize, section: usize) -> usize {
    let index = bar(model, start, end, 0, section, MemberKind::Beam);
    model.members[index].releases = [[true; 3], [false, true, true]];
    index
}

pub struct Shed {
    pub model: AnalysisModel,
    /// Nodes [frame][base, eaves, ridge, eaves, base].
    pub nodes: [[usize; 5]; 3],
    pub columns: [[usize; 2]; 3],
    pub rafters: [[usize; 2]; 3],
    pub rods: [usize; 8],
}

/// Steel shed: three gable frames of 12 m in the YZ planes x = 0, 5, 10, pinned at the base, eaves at 5 m and
/// ridge at 6.2 m; hinged ties along X at the eaves and at the ridge; crossed rods in the first bay, walls and roof.
/// Cases: own weight, snow 4.8 kN/m on plan, wind along Y, uplift 6 kN/m on plan, 32 kN along X.
pub fn shed() -> Shed {
    let mut model = AnalysisModel { name: "shed".into(), ..AnalysisModel::default() };
    model.materials = vec![Material::steel("S235")];
    model.project.material_data.insert(
        0,
        MaterialData {
            kind: MaterialKind::Steel,
            yield_strength: 235.0e6,
            ultimate_strength: 360.0e6,
            gamma_m0: 1.05,
            gamma_m1: 1.05,
            gamma_m2: 1.25,
            ..MaterialData::default()
        },
    );
    let profile = |kind, height, width, flange, web| ProfileData { kind, dimensions: [height, width, flange, web], ..Default::default() };
    model.sections = vec![
        Section::i_symmetric("column", 0.24, 0.23, 0.012, 0.0075),
        Section::i_symmetric("rafter", 0.15, 0.30, 0.0107, 0.0071),
        Section { name: "tie".into(), area: 18.7e-4, iy: 2.9e-6, iz: 2.9e-6, it: 4.5e-6, ..Default::default() },
        Section::circular("rod", 0.010),
    ];
    model.project.profile_data.insert(0, profile(ProfileKind::I, 0.23, 0.24, 0.012, 0.0075));
    model.project.profile_data.insert(1, profile(ProfileKind::I, 0.30, 0.15, 0.0107, 0.0071));
    model.load_cases = vec![case("G1", 1.0), case("S", 0.0), case("Wy", 0.0), case("Up", 0.0), case("Wx", 0.0)];
    let base = Support { rz: true, ..Support::PINNED };
    let nodes: [[usize; 5]; 3] = [0.0, 5.0, 10.0].map(|x| {
        [(0.0, 0.0), (0.0, 5.0), (6.0, 6.2), (12.0, 5.0), (12.0, 0.0)].map(|(y, z)| joint(&mut model, x, y, z, if z == 0.0 { base } else { Support::FREE }))
    });
    let columns = nodes.map(|n| [(n[0], n[1]), (n[4], n[3])].map(|(a, b)| bar(&mut model, a, b, 0, 0, MemberKind::Column)));
    let rafters = nodes.map(|n| [(n[1], n[2]), (n[2], n[3])].map(|(a, b)| bar(&mut model, a, b, 0, 1, MemberKind::Beam)));
    for frame in 0..2 {
        for (start, end) in nodes[frame].into_iter().zip(nodes[frame + 1]).skip(1).take(3) {
            hinged(&mut model, start, end, 2);
        }
    }
    let crossed =
        [((0, 0), (1, 1)), ((0, 1), (1, 0)), ((0, 4), (1, 3)), ((0, 3), (1, 4)), ((0, 1), (1, 2)), ((0, 2), (1, 1)), ((0, 3), (1, 2)), ((0, 2), (1, 3))];
    let rods = crossed.map(|(a, b)| hinged(&mut model, nodes[a.0][a.1], nodes[b.0][b.1], 3));
    let on_plan = 6.0 / 6.0_f64.hypot(1.2);
    for frame in 0..3 {
        let share = if frame == 1 { 1.0 } else { 0.5 };
        for rafter in rafters[frame] {
            model.member_loads.push(line(1, rafter, down(4.8e3 * share * on_plan)));
            model.member_loads.push(line(3, rafter, down(-6.0e3 * share * on_plan)));
        }
        model.member_loads.push(line(2, columns[frame][0], V3::new(0.0, 3.0e3 * share, 0.0)));
        model.member_loads.push(line(2, columns[frame][1], V3::new(0.0, 1.5e3 * share, 0.0)));
        for (point, force) in [(1, 10.0e3), (3, 10.0e3), (2, 12.0e3)] {
            if frame == 0 {
                push(&mut model, 4, nodes[0][point], V3::new(force, 0.0, 0.0));
            }
        }
        for point in [0, 4] {
            footing(&mut model, nodes[frame][point], 1.2, 1.2, 200.0e3);
        }
    }
    let weak_axis = MemberVerificationData {
        steel_curve: Some(bimopen_structure::SteelBucklingCurve::C),
        steel_effective_length: Some(5.0),
        ..MemberVerificationData::default()
    };
    for column in columns.into_iter().flatten() {
        model.member_verification.insert(column, weak_axis.clone());
    }
    model.combinations = vec![combination("snow and wind", &[(0, 1.3), (1, 1.5), (2, 0.9)]), combination("uplift", &[(0, 1.0), (3, 1.5)])];
    Shed { model, nodes, columns, rafters, rods }
}

pub struct House {
    pub model: AnalysisModel,
    pub bases: [[usize; 3]; 2],
    pub gable_bases: [usize; 2],
    pub eaves: [[usize; 5]; 2],
    pub ridge_nodes: [usize; 5],
    pub piers: [[usize; 3]; 2],
    pub gables: [usize; 2],
    pub rings: Vec<usize>,
    pub ridge: [usize; 4],
    pub rafters: [[usize; 5]; 2],
}

/// House of 8 x 6 m: masonry piers 100x30 cm, 3 m high along the eaves and 4.5 m at the gables, concrete ring beams
/// 30x25, timber ridge 20x40 on the gables with a joint at each end, rafters 10x20 every 2 m hinged at both ends.
/// Cases: own weight, roofing 1.0 kN/m² on the slope, snow 1.2 kN/m² on plan, wind 1.0 kN/m² along Y.
pub fn house() -> House {
    let mut model = AnalysisModel { name: "house".into(), ..AnalysisModel::default() };
    let material = |name: &str, elastic_modulus, poisson, density| Material { name: name.into(), elastic_modulus, poisson, density, ..Material::default() };
    model.materials = vec![
        material("masonry", 1.5e9, 0.25, 1800.0),
        material("C25/30", 31_475.8e6, 0.2, 2500.0),
        material("GL24h", 11.6e9, 0.3, 420.0),
        material("C24", 11.0e9, 0.3, 420.0),
    ];
    let masonry = MaterialData {
        kind: MaterialKind::Masonry,
        masonry_compression_strength: 5.0e6,
        masonry_shear_strength: 0.2e6,
        masonry_safety_factor: 2.2,
        ..MaterialData::default()
    };
    let timber = MaterialData {
        kind: MaterialKind::Timber,
        timber_bending_strength: 24.0e6,
        timber_bending_strength_z: 24.0e6,
        timber_compression_strength: 21.0e6,
        timber_tension_strength: 14.5e6,
        timber_elastic_modulus_05: 7.4e9,
        timber_shear_strength: 4.0e6,
        timber_safety_factor: 1.5,
        ..MaterialData::default()
    };
    for (index, data) in
        [masonry, MaterialData { concrete_strength: 25.0e6, concrete_tensile_strength: 2.565e6, ..MaterialData::c30_37_b450c() }, timber, timber]
            .into_iter()
            .enumerate()
    {
        model.project.material_data.insert(index, data);
    }
    model.project.timber_load_duration = bimopen_structure::LoadDuration::Short;
    // The local z of a standing member is the global Y.
    model.sections = vec![
        rectangle("pier along X", 1.0, 0.30),
        rectangle("pier along Y", 0.30, 1.0),
        rectangle("ring 30x25", 0.30, 0.25),
        rectangle("ridge 20x40", 0.20, 0.40),
        rectangle("rafter 10x20", 0.10, 0.20),
    ];
    model.load_cases = vec![case("G1", 1.0), case("G2", 0.0), case("S", 0.0), case("Wy", 0.0)];
    let rows = [0.0, 6.0];
    let bases = rows.map(|y| [0.0, 4.0, 8.0].map(|x| joint(&mut model, x, y, 0.0, Support::FIXED)));
    let eaves = rows.map(|y| [0.0, 2.0, 4.0, 6.0, 8.0].map(|x| joint(&mut model, x, y, 3.0, Support::FREE)));
    let gable_bases = [0.0, 8.0].map(|x| joint(&mut model, x, 3.0, 0.0, Support::FIXED));
    let ridge_nodes = [0.0, 2.0, 4.0, 6.0, 8.0].map(|x| joint(&mut model, x, 3.0, 4.5, Support::FREE));
    let piers = [0, 1].map(|row| [0, 1, 2].map(|place| bar(&mut model, bases[row][place], eaves[row][2 * place], 0, 0, MemberKind::Wall)));
    let gables = [0, 1].map(|side| bar(&mut model, gable_bases[side], ridge_nodes[4 * side], 0, 1, MemberKind::Wall));
    model.project.cover_defaults.members = 0.040;
    let mut rings = Vec::new();
    for eave in eaves {
        for pair in eave.windows(2) {
            rings.push(bar(&mut model, pair[0], pair[1], 1, 2, MemberKind::Beam));
        }
    }
    for ring in &rings {
        let longitudinal = [0.04, 0.21].map(|depth| RebarLayerData { position: 0.0, depth, diameter: 0.016, count: 2 }).to_vec();
        let shear = RcShearReinforcement {
            area: 2.0 * PI * 0.008_f64.powi(2) / 4.0,
            spacing: 0.20,
            cot_theta: 2.0,
            strut_strength_factor: 0.5,
            ..RcShearReinforcement::default()
        };
        let reinforcement = MemberReinforcementData { longitudinal, shear, stirrup_blocks: Vec::new(), longitudinal_sections: Vec::new() };
        model.member_reinforcement.insert(*ring, reinforcement);
        model.member_covers.insert(*ring, 0.045);
    }
    let ridge = [0, 1, 2, 3].map(|bay| bar(&mut model, ridge_nodes[bay], ridge_nodes[bay + 1], 2, 3, MemberKind::Beam));
    model.members[ridge[0]].releases[0] = [false, true, true];
    model.members[ridge[3]].releases[1] = [false, true, true];
    let rafters = [0, 1].map(|row| [0, 1, 2, 3, 4].map(|place| bar(&mut model, eaves[row][place], ridge_nodes[place], 3, 4, MemberKind::Beam)));
    let on_plan = 3.0 / 3.0_f64.hypot(1.5);
    for row in rafters {
        for (place, rafter) in row.into_iter().enumerate() {
            model.members[rafter].releases = [[true, true, true], [false, true, true]];
            let strip = if place % 4 == 0 { 1.0 } else { 2.0 };
            model.member_loads.push(line(1, rafter, down(1.0e3 * strip)));
            model.member_loads.push(line(2, rafter, down(1.2e3 * strip * on_plan)));
        }
    }
    for (pier, strip) in piers[0].into_iter().zip([2.0, 4.0, 2.0]) {
        model.member_loads.push(line(3, pier, V3::new(0.0, 1.0e3 * strip, 0.0)));
    }
    model.combinations = vec![combination("ULS", &[(0, 1.3), (1, 1.5), (2, 1.5)])];
    House { model, bases, gable_bases, eaves, ridge_nodes, piers, gables, rings, ridge, rafters }
}

pub struct Frame {
    pub model: AnalysisModel,
    /// Nodes [level][corner], the corners at (0, 0), (5, 0), (0, 4), (5, 4).
    pub nodes: [[usize; 4]; 3],
    pub columns: [[usize; 4]; 2],
}

/// One bay of 5 × 4 m on four columns, two storeys of 3 m, with the hierarchy of columns and beams asked at every node. Sections: the
/// columns, the beams along X, those along Y. Cases: own weight, 10 kN/m on the beams along X, 5 and 10 kN along X on each node.
fn frame(name: &str, material: Material, data: MaterialData, sections: [Section; 3], design: &MemberVerificationData) -> Frame {
    let mut model = AnalysisModel { name: name.into(), materials: vec![material], sections: sections.to_vec(), ..AnalysisModel::default() };
    model.project.material_data.insert(0, data);
    model.load_cases = vec![case("G1", 1.0), case("Q", 0.0), case("Ex", 0.0)];
    let nodes = [0.0, 3.0, 6.0].map(|z| {
        [(0.0, 0.0), (5.0, 0.0), (0.0, 4.0), (5.0, 4.0)].map(|(x, y)| joint(&mut model, x, y, z, if z == 0.0 { Support::FIXED } else { Support::FREE }))
    });
    let columns = [0, 1].map(|storey| [0, 1, 2, 3].map(|corner| bar(&mut model, nodes[storey][corner], nodes[storey + 1][corner], 0, 0, MemberKind::Column)));
    for column in columns.into_iter().flatten() {
        model.member_verification.insert(column, design.clone());
    }
    for (floor, force) in [(nodes[1], 5.0e3), (nodes[2], 10.0e3)] {
        for (start, end) in [(0, 1), (2, 3)] {
            let beam = bar(&mut model, floor[start], floor[end], 0, 1, MemberKind::Beam);
            model.member_loads.push(line(1, beam, down(10.0e3)));
        }
        for (start, end) in [(0, 2), (1, 3)] {
            bar(&mut model, floor[start], floor[end], 0, 2, MemberKind::Beam);
        }
        for node in floor {
            push(&mut model, 2, node, V3::new(force, 0.0, 0.0));
        }
    }
    model.combinations = vec![combination("seismic X", &[(0, 1.0), (1, 0.3), (2, 1.0)])];
    model.project.combination_limit_states.insert(0, bimopen_structure::VerificationLimitState::Seismic);
    Frame { model, nodes, columns }
}

/// The frame of S235 profiles: H 200 × 200 columns bent about their weak axis by the beams along X.
pub fn steel_frame() -> Frame {
    let sizes = [("column", 0.200, 0.200, 0.0150, 0.0090), ("beam X", 0.200, 0.100, 0.0085, 0.0056), ("beam Y", 0.160, 0.082, 0.0074, 0.0050)];
    let sections = sizes.map(|(name, height, width, flange, web)| Section::i_symmetric(name, width, height, flange, web));
    let design = MemberVerificationData {
        steel_curve: Some(bimopen_structure::SteelBucklingCurve::C),
        steel_effective_length: Some(3.0),
        steel_hierarchy: true,
        ..MemberVerificationData::default()
    };
    let data = shed().model.project.material_data[&0];
    let mut frame = frame("steel frame", Material::steel("S235"), data, sections, &design);
    for (section, (_, height, width, flange, web)) in sizes.into_iter().enumerate() {
        let profile = ProfileData { kind: ProfileKind::I, dimensions: [height, width, flange, web], ..Default::default() };
        frame.model.project.profile_data.insert(section, profile);
    }
    frame
}

/// The frame of C25/30: columns 30 × 40 with a bar of 20 mm at each corner, beams 30 × 40 with three bars of 16 mm above and two below;
/// every bar has its centre at 50 mm from the faces.
pub fn concrete_frame() -> Frame {
    let Concrete { model: other, .. } = concrete();
    let sections = [rectangle("column", 0.30, 0.40), rectangle("beam X", 0.30, 0.40), rectangle("beam Y", 0.30, 0.40)];
    let design = MemberVerificationData { rc_hierarchy: true, ..MemberVerificationData::default() };
    let mut frame = frame("concrete frame", other.materials[0].clone(), other.project.material_data[&0], sections, &design);
    let layer = |depth: f64, diameter: f64, count: u32| RebarLayerData { position: 0.0, depth, diameter, count };
    for index in 0..frame.model.members.len() {
        let column = frame.model.members[index].kind == MemberKind::Column;
        let longitudinal = if column { vec![layer(0.05, 0.020, 2), layer(0.35, 0.020, 2)] } else { vec![layer(0.05, 0.016, 3), layer(0.35, 0.016, 2)] };
        let shear = RcShearReinforcement { stirrup_diameter: 0.008, ..other.member_reinforcement[&index].shear };
        frame.model.member_covers.insert(index, if column { 0.032 } else { 0.034 });
        let reinforcement = MemberReinforcementData { longitudinal, shear, stirrup_blocks: Vec::new(), longitudinal_sections: Vec::new() };
        frame.model.member_reinforcement.insert(index, reinforcement);
    }
    frame
}

pub fn solved(model: &AnalysisModel, load_case: usize) -> Results {
    solve(model, &Settings { load_case, ..Settings::default() }).unwrap_or_else(|error| panic!("{} case {load_case}: {error:?}", model.name))
}

pub fn all(model: &AnalysisModel) -> Vec<(usize, Results)> {
    (0..model.load_cases.len()).map(|index| (index, solved(model, index))).collect()
}

/// Agreement of two numbers within a share of the size that matters.
pub fn near(what: &str, actual: f64, expected: f64, scale: f64, tolerance: f64) {
    assert!((actual - expected).abs() <= tolerance * scale.abs(), "{what}: actual {actual}, expected {expected}, allowed {}", tolerance * scale.abs());
}

pub fn near_all(what: &str, actual: &[f64], expected: &[f64], tolerance: f64) {
    assert_eq!(actual.len(), expected.len(), "{what}");
    let scale = expected.iter().fold(0.0_f64, |scale, value| scale.max(value.abs()));
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        near(&format!("{what}[{index}]"), *actual, *expected, scale, tolerance);
    }
}

/// Resultant of the loads of a case and its moment about the origin, from the loads alone.
pub fn applied(model: &AnalysisModel, load_case: usize) -> [V3; 2] {
    let mut total = [V3::ZERO; 2];
    let mut add = |force: V3, at: V3, moment: V3| {
        total[0] = total[0] + force;
        total[1] = total[1] + at.cross(force) + moment;
    };
    for member in &model.members {
        let (a, b) = (model.nodes[member.start].position, model.nodes[member.end].position);
        let weight = G * model.load_cases[load_case].self_weight_factor * model.materials[member.material].density * model.sections[member.section].area;
        add(down(weight * (b - a).len()), (a + b) * 0.5, V3::ZERO);
    }
    for load in model.member_loads.iter().filter(|load| load.case == load_case) {
        assert!(load.global_force_per_length_end.is_none() && load.local_force_per_length.len() == 0.0, "only uniform global loads here");
        let member = &model.members[load.member];
        let (a, b) = (model.nodes[member.start].position, model.nodes[member.end].position);
        add(load.global_force_per_length * (b - a).len(), (a + b) * 0.5, V3::ZERO);
    }
    for load in model.node_loads.iter().filter(|load| load.case == load_case) {
        add(load.force, model.nodes[load.node].position, load.moment);
    }
    total
}

/// Loads and reactions balance, force and moment, in every case.
pub fn check_equilibrium(model: &AnalysisModel) {
    for load_case in 0..model.load_cases.len() {
        let [force, moment] = applied(model, load_case);
        let results = solved(model, load_case);
        let (mut reaction, mut turning) = (V3::ZERO, V3::ZERO);
        for (node, value) in model.nodes.iter().zip(&results.reactions) {
            let own = V3::new(value[0], value[1], value[2]);
            reaction = reaction + own;
            turning = turning + node.position.cross(own) + V3::new(value[3], value[4], value[5]);
        }
        let what = format!("{} case {load_case}", model.name);
        let size = force.len().max(moment.len()).max(1.0);
        near(&format!("{what} force"), (force + reaction).len(), 0.0, size, 1.0e-7);
        near(&format!("{what} moment"), (moment + turning).len(), 0.0, size, 1.0e-6);
    }
}

/// The case that carries the factored loads of a combination at once gives the combined results.
pub fn check_superposition(model: &AnalysisModel) {
    let results = all(model);
    for terms in &model.combinations {
        let combined = combine_results(terms, &results).expect("combined");
        let mut single = model.clone();
        let own_weight = terms.terms.iter().map(|term| term.factor * model.load_cases[term.case].self_weight_factor).sum();
        single.load_cases = vec![case("all", own_weight)];
        let factor = |index: usize| terms.terms.iter().filter(|term| term.case == index).map(|term| term.factor).sum::<f64>();
        for load in &mut single.member_loads {
            load.global_force_per_length = load.global_force_per_length * factor(load.case);
            load.case = 0;
        }
        for load in &mut single.node_loads {
            (load.force, load.moment) = (load.force * factor(load.case), load.moment * factor(load.case));
            load.case = 0;
        }
        for floor in &mut single.project.floors {
            floor.load_case = 0;
        }
        let once = solved(&single, 0);
        same_nodes(&format!("{} superposition", model.name), model.nodes.len(), &once, &combined, |vector| vector, |vector| vector);
        for member in 0..model.members.len() {
            for share in [0.0, 0.3, 1.0] {
                let station = share * length(model, member);
                let direct = member_forces_at(&single, &once, member, station).expect("forces");
                let summed = member_forces_at_combined(model, terms, &results, member, station).expect("combined forces");
                near_all(&format!("{} member {member} at {share}", model.name), &numbers(direct), &numbers(summed), 1.0e-5);
            }
        }
    }
}

pub fn length(model: &AnalysisModel, member: usize) -> f64 {
    let member = &model.members[member];
    (model.nodes[member.end].position - model.nodes[member.start].position).len()
}

pub fn numbers(forces: MemberForces) -> [f64; 6] {
    [forces.axial, forces.shear_y, forces.shear_z, forces.torsion, forces.moment_y, forces.moment_z]
}

pub trait Nodal {
    fn displacements(&self) -> &[[f64; 6]];
    fn reactions(&self) -> &[[f64; 6]];
}

impl Nodal for Results {
    fn displacements(&self) -> &[[f64; 6]] {
        &self.displacements
    }
    fn reactions(&self) -> &[[f64; 6]] {
        &self.reactions
    }
}

impl Nodal for CombinedResults {
    fn displacements(&self) -> &[[f64; 6]] {
        &self.displacements
    }
    fn reactions(&self) -> &[[f64; 6]] {
        &self.reactions
    }
}

/// The first `count` nodes move and react alike once the second results are carried over by the two maps,
/// one for forces and displacements, one for moments and rotations.
pub fn same_nodes(what: &str, count: usize, first: &impl Nodal, second: &impl Nodal, vector: impl Fn(V3) -> V3, axial: impl Fn(V3) -> V3) {
    for (kind, one, two) in [("displacement", first.displacements(), second.displacements()), ("reaction", first.reactions(), second.reactions())] {
        for (offset, map) in [(0, &vector as &dyn Fn(V3) -> V3), (3, &axial)] {
            let part = |values: &[f64; 6]| V3::new(values[offset], values[offset + 1], values[offset + 2]);
            let scale = two[..count].iter().fold(0.0_f64, |scale, values| scale.max(part(values).len()));
            // Forces that cancel out are noise of the greatest one of the case.
            let floor = if kind == "reaction" { 1.0 } else { 1.0e-7 };
            for node in 0..count {
                let distance = (part(&one[node]) - map(part(&two[node]))).len();
                assert!(distance <= 1.0e-5 * scale.max(floor), "{what}: {kind} {offset} of node {node}: {:?} against {:?}", one[node], two[node]);
            }
        }
    }
}

/// Turned in plan by the angle, the building gives the same results turned by the angle.
pub fn check_rotation(model: &AnalysisModel, degrees: f64) {
    let mut turned = model.clone();
    let transform = GeometryTransform::rotation(V3::new(1.0, 2.0, 0.0), V3::new(0.0, 0.0, 1.0), degrees.to_radians()).expect("rotation");
    transform_model(&mut turned, TransformScope::All, transform).expect("turned");
    for load_case in 0..model.load_cases.len() {
        let what = format!("{} turned by {degrees}, case {load_case}", model.name);
        same_nodes(&what, model.nodes.len(), &solved(&turned, load_case), &solved(model, load_case), |v| transform.vector(v), |v| transform.vector(v));
    }
}

/// Seen in a mirror across the plane x = 0, forces mirror and moments mirror with the opposite sign.
pub fn check_mirror(model: &AnalysisModel) {
    let mut other = model.clone();
    let transform = GeometryTransform::mirror_vertical(V3::ZERO, V3::new(0.0, 1.0, 0.0)).expect("mirror");
    transform_model(&mut other, TransformScope::All, transform).expect("mirrored");
    for load_case in 0..model.load_cases.len() {
        let what = format!("{} mirrored, case {load_case}", model.name);
        same_nodes(&what, model.nodes.len(), &solved(&other, load_case), &solved(model, load_case), |v| transform.vector(v), |v| transform.vector(v) * -1.0);
    }
}

/// Drawn from the other end, a member gives the same diagrams read backwards: its lateral axis turns over.
pub fn check_reversed(model: &AnalysisModel) {
    let mut other = model.clone();
    for member in &mut other.members {
        (member.start, member.end) = (member.end, member.start);
        member.releases.swap(0, 1);
    }
    for load_case in 0..model.load_cases.len() {
        let (first, second) = (solved(&other, load_case), solved(model, load_case));
        same_nodes(&format!("{} reversed, case {load_case}", model.name), model.nodes.len(), &first, &second, |v| v, |v| v);
        let size =
            (0..model.members.len()).fold(1.0_f64, |size, index| second.members[index].local_end_forces.iter().fold(size, |size, value| size.max(value.abs())));
        for member in 0..model.members.len() {
            let whole = length(model, member);
            for share in [0.0, 0.25, 0.6, 1.0] {
                let back = numbers(member_forces_at(&other, &first, member, whole * (1.0 - share)).expect("forces"));
                let forth = numbers(member_forces_at(model, &second, member, whole * share).expect("forces"));
                for (index, sign) in [1.0, 1.0, -1.0, 1.0, 1.0, -1.0].into_iter().enumerate() {
                    near(&format!("{} reversed member {member} at {share}, action {index}", model.name), back[index], sign * forth[index], size, 1.0e-5);
                }
            }
        }
    }
}

/// Every member but the trusses cut into three: the same joints move alike and the forces pass through the cuts.
pub fn cut_in_three(model: &AnalysisModel) -> AnalysisModel {
    let mut cut = model.clone();
    for index in 0..model.members.len() {
        let whole = model.members[index].clone();
        if whole.kind == MemberKind::Truss {
            continue;
        }
        let (a, b) = (model.nodes[whole.start].position, model.nodes[whole.end].position);
        let inner = [1.0, 2.0].map(|third| a + (b - a) * (third / 3.0)).map(|at| joint(&mut cut, at.x, at.y, at.z, Support::FREE));
        cut.members[index].end = inner[0];
        cut.members[index].releases[1] = [false; 3];
        for (start, end, last) in [(inner[0], inner[1], false), (inner[1], whole.end, true)] {
            let piece = bar(&mut cut, start, end, whole.material, whole.section, whole.kind);
            if last {
                cut.members[piece].releases[1] = whole.releases[1];
            }
            let loads = model.member_loads.iter().filter(|load| load.member == index).cloned().map(|load| MemberLoad { member: piece, ..load });
            cut.member_loads.extend(loads);
        }
    }
    cut
}

pub fn check_subdivision(model: &AnalysisModel) {
    let cut = cut_in_three(model);
    for load_case in 0..model.load_cases.len() {
        let (first, second) = (solved(&cut, load_case), solved(model, load_case));
        same_nodes(&format!("{} cut in three, case {load_case}", model.name), model.nodes.len(), &first, &second, |v| v, |v| v);
        let size = second.members.iter().flat_map(|member| member.local_end_forces).fold(1.0_f64, |size, value| size.max(value.abs()));
        for member in (0..model.members.len()).filter(|member| model.members[*member].kind != MemberKind::Truss) {
            let at = length(model, member) / 3.0;
            let piece = numbers(member_forces_at(&cut, &first, member, length(&cut, member)).expect("forces"));
            let whole = numbers(member_forces_at(model, &second, member, at).expect("forces"));
            for index in 0..6 {
                near(&format!("{} cut member {member}, action {index}", model.name), piece[index], whole[index], size, 1.0e-5);
            }
        }
    }
}

pub fn check_everything(model: &AnalysisModel) {
    check_equilibrium(model);
    check_superposition(model);
    check_rotation(model, 180.0);
    check_mirror(model);
    check_reversed(model);
    check_subdivision(model);
}

pub fn report(model: &AnalysisModel, index: usize) -> VerificationReport {
    verify_combination(model, &model.combinations[index], index, &all(model), &Ntc2018).expect("the report of the whole building")
}

pub fn worst(report: &VerificationReport, member: usize, kind: VerificationKind) -> &VerificationEntry {
    report
        .entries
        .iter()
        .filter(|entry| entry.member == member && entry.node.is_none() && entry.kind == kind)
        .max_by(|a, b| a.utilization.total_cmp(&b.utilization))
        .unwrap_or_else(|| panic!("no {kind:?} for member {member}"))
}

pub fn at_node(report: &VerificationReport, node: usize, kind: VerificationKind) -> &VerificationEntry {
    report.entries.iter().find(|entry| entry.node == Some(node) && entry.kind == kind).unwrap_or_else(|| panic!("no {kind:?} for node {node}"))
}
