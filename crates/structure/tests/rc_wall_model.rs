// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Expected values by hand from NTC 2018 §7.4.4.5, on walls cut into members storey by storey.
use bimopen_structure::{
    AnalysisModel, LevelData, Member, MemberKind, MemberReinforcementData, Node, RcShearReinforcement, RcWallKind, RcWallSectionDemand, RebarLayerData,
    ResponseSpectrum, Section, SpectrumPoint, Support, V3, rc_wall_axial_demands, rc_wall_design_shear, rc_wall_ductility_input, rc_wall_shear_input,
    rc_wall_stack,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() <= 1.0e-6 * expected.abs().max(1.0e-9), "{actual} instead of {expected}");
}

/// Wall 250×4000 from 1 m, four storeys of 3 m, one member each; the second is drawn from the top down. q = 3, T1 0.5 s, TC 0.4 s.
fn model() -> AnalysisModel {
    let mut model = AnalysisModel {
        nodes: (0..5)
            .map(|index| Node {
                name: String::new(),
                springs: [0.0; 6],
                mass: [0.0; 6],
                position: V3::new(2.0, 0.0, 1.0 + 3.0 * f64::from(index)),
                support: Support::default(),
            })
            .collect(),
        sections: vec![Section::rectangular("Wall", 0.25, 4.0), Section::rectangular("Other", 0.25, 1.0)],
        ..AnalysisModel::default()
    };
    model.members = (0..4)
        .map(|index| Member {
            name: format!("W{index}"),
            start: if index == 1 { 2 } else { index },
            end: if index == 1 { 1 } else { index + 1 },
            material: 0,
            section: 0,
            kind: MemberKind::Wall,
            releases: [[false; 3]; 2],
            foundation: None,
            source_element: None,
            angle: 0.0,
        })
        .collect();
    model.levels = (0..5).map(|index| LevelData { name: format!("L{index}"), height: 1.0 + 3.0 * f64::from(index), rigid_diaphragm: true }).collect();
    model.project.qx = 3.0;
    model.project.qy = 2.0;
    model.project.fundamental_period = Some(0.5);
    model.project.characteristic_period = Some(0.4);
    model.project.spectrum = ResponseSpectrum {
        points: [(0.1, 2.0), (0.4, 2.5), (0.5, 2.0), (4.0, 0.1)]
            .into_iter()
            .map(|(period, pseudo_acceleration)| SpectrumPoint { period, pseudo_acceleration })
            .collect(),
        damping_ratio: 0.05,
    };
    model
}

#[test]
fn a_wall_is_the_whole_stack_of_its_members() {
    let mut model = model();
    // A wall of another section on the same joints and a column above do not belong to it.
    model.members.push(Member { section: 1, name: "Other".into(), ..model.members[2].clone() });
    for member in 0..4 {
        let stack = rc_wall_stack(&model, member).expect("stack");
        assert_eq!(stack.members, [0, 1, 2, 3]);
        close(stack.base, 1.0);
        close(stack.height, 12.0);
        assert_eq!(stack.storey_count, 4);
        close(stack.storey_height, 3.0);
    }
    let stack = rc_wall_stack(&model, 0).expect("stack");
    close(stack.height_at(&model, 2, 1.0).expect("height"), 7.0);
    // The second member starts at its top, 6 m above the base.
    close(stack.height_at(&model, 1, 1.0).expect("height"), 5.0);
    assert!(stack.height_at(&model, 4, 0.0).is_err());
    // 12/4 = 3 > 2. hcr = max(4; 2) = 4, held at hs = 3 up to six storeys.
    assert!(stack.is_slender(4.0, &Ntc2018) == Ok(true) && stack.is_slender(6.0, &Ntc2018) == Ok(false));
    close(stack.dissipative_height(4.0, &Ntc2018).expect("hcr"), 3.0);
    // No levels: 4 m, within 2·lw and the height.
    model.levels.clear();
    close(rc_wall_stack(&model, 0).expect("stack").dissipative_height(4.0, &Ntc2018).expect("hcr"), 4.0);
}

#[test]
fn walls_that_cannot_be_followed_are_errors() {
    let mut twin = model();
    twin.members.push(twin.members[2].clone());
    assert!(rc_wall_stack(&twin, 0).is_err());
    let mut column = model();
    column.members[0].kind = MemberKind::Column;
    assert!(rc_wall_stack(&column, 0).is_err());
    assert_eq!(rc_wall_stack(&column, 1).expect("wall above").members, [1, 2, 3]);
    assert!(rc_wall_stack(&column, 99).is_err());
    // The upper storeys turned a right angle are another wall, turned half round they read the moments the other way.
    let mut turned = model();
    turned.members[2].angle = std::f64::consts::FRAC_PI_2;
    turned.members[3].angle = std::f64::consts::FRAC_PI_2;
    assert_eq!(rc_wall_stack(&turned, 0).expect("lower").members, [0, 1]);
    assert_eq!(rc_wall_stack(&turned, 3).expect("upper").members, [2, 3]);
    turned.members[2].angle = std::f64::consts::PI;
    assert!(rc_wall_stack(&turned, 0).is_err());
}

#[test]
fn flange_follows_the_height_left_above() {
    let stack = rc_wall_stack(&model(), 0).expect("stack");
    // min(lf 3.5; 0.25·12 = 3; d/2 = 4) at the base; 0.25·(12 − 6) = 1.5 at 6 m; web 2 m away: 1.
    close(stack.effective_flange_width(3.5, 8.0, 0.0, &Ntc2018).expect("flange"), 3.0);
    close(stack.effective_flange_width(3.5, 8.0, 6.0, &Ntc2018).expect("flange"), 1.5);
    close(stack.effective_flange_width(3.5, 2.0, 0.0, &Ntc2018).expect("flange"), 1.0);
}

#[test]
fn bending_demand_covers_the_analysis_and_moves_up() {
    let stack = rc_wall_stack(&model(), 0).expect("stack");
    let diagram = [(0.0, -1200.0), (3.0, -1000.0), (6.0, -500.0), (9.0, -200.0), (12.0, 0.0)];
    // Line from 1200 at the base through 1000 at 3 m: top 1200 − 200·12/3 = 400; at 6 m 800 ≥ 500, at 9 m 600 ≥ 200.
    // Moved up by hcr = 3: 1200 up to 3 m, then the value 3 m below: 1000 at 6 m, 600 at 12 m.
    for (height, expected) in [(0.0, 1200.0), (3.0, 1200.0), (6.0, 1000.0), (12.0, 600.0)] {
        close(stack.bending_demand(4.0, &diagram, height, &Ntc2018).expect("moment"), expected);
    }
    // Greatest moment above the base: the line starts from it.
    let bulged = [(0.0, 1000.0), (3.0, 1200.0), (12.0, 0.0)];
    close(stack.bending_demand(4.0, &bulged, 0.0, &Ntc2018).expect("moment"), 1200.0);
    // Squat, 12/8 = 1.5: the analysis, 750 halfway between 1000 and 500.
    close(stack.bending_demand(8.0, &diagram, 4.5, &Ntc2018).expect("moment"), 750.0);
    assert!(stack.bending_demand(4.0, &diagram[1..], 3.0, &Ntc2018).is_err());
    assert!(stack.bending_demand(4.0, &[], 3.0, &Ntc2018).is_err());
}

#[test]
fn design_shear_by_kind_of_wall() {
    let mut model = model();
    let stack = rc_wall_stack(&model, 0).expect("stack");
    let shear = |model: &AnalysisModel, kind, length| {
        rc_wall_design_shear(model, &stack, kind, length, -100.0e3, 1000.0, 1250.0, &Ntc2018).expect("shear").design_shear
    };
    // Slender, q = 3: 3·√((1.2/3·1.25)² + 0.1·(2.5/2)²) = 3·√(0.25 + 0.15625) = 1.912132.
    close(shear(&model, RcWallKind::Dissipative, 4.0), 191_213.2);
    // Squat: 1.2·1.25 = 1.5. Weakly reinforced: (3 + 1)/2 = 2.
    close(shear(&model, RcWallKind::Dissipative, 8.0), 150.0e3);
    close(shear(&model, RcWallKind::WeaklyReinforced, 4.0), 200.0e3);
    // No moment at the base: no more than q.
    close(rc_wall_design_shear(&model, &stack, RcWallKind::Dissipative, 4.0, 100.0e3, 0.0, 1250.0, &Ntc2018).expect("shear").amplification, 3.0);
    model.project.non_dissipative = true;
    close(shear(&model, RcWallKind::Dissipative, 4.0), 100.0e3);
    model.project.non_dissipative = false;
    model.project.fundamental_period = None;
    assert!(rc_wall_design_shear(&model, &stack, RcWallKind::Dissipative, 4.0, 1.0, 1.0, 1.0, &Ntc2018).is_err());
}

#[test]
fn weakly_reinforced_walls_breathe() {
    let mut model = model();
    // q = 3 > 2: 500 ± 0.5·400.
    assert_eq!(rc_wall_axial_demands(&model, RcWallKind::WeaklyReinforced, 500.0, 400.0, &Ntc2018).expect("axial"), [300.0, 700.0]);
    assert_eq!(rc_wall_axial_demands(&model, RcWallKind::Dissipative, 500.0, 400.0, &Ntc2018).expect("axial"), [500.0]);
    model.project.qx = 2.0;
    assert_eq!(rc_wall_axial_demands(&model, RcWallKind::WeaklyReinforced, 500.0, 400.0, &Ntc2018).expect("axial"), [500.0]);
}

#[test]
fn ductility_reads_the_project() {
    let input = rc_wall_ductility_input(&model(), 1000.0, 1250.0, &Ntc2018).expect("input");
    assert_eq!((input.period, input.characteristic_period, input.behaviour_factor), (0.5, 0.4, 3.0));
    // q0 = 3·1000/1250 = 2.4, T1 ≥ TC: 1.2·(2·2.4 − 1) = 4.56.
    close(bimopen_structure::check_rc_wall_ductility(&input, &Ntc2018).expect("ductility").curvature_demand, 4.56);
}

#[test]
fn web_shear_counts_the_bars_in_tension_and_those_of_the_web() {
    let mut model = model();
    let layer = |depth, count, diameter| RebarLayerData { position: 0.0, depth, diameter, count };
    // Edges max(0.2·4; 1.5·0.25) = 0.8 m: the web is 2.4 m, with 6 pairs of Φ12; 6Φ20 at each edge.
    let mut longitudinal = vec![layer(0.1, 6, 0.020), layer(3.9, 6, 0.020)];
    longitudinal.extend([1.0, 1.4, 1.8, 2.2, 2.6, 3.0].map(|depth| layer(depth, 2, 0.012)));
    let shear = RcShearReinforcement { area: 157.08e-6, spacing: 0.20, ..RcShearReinforcement::default() };
    model.member_reinforcement.insert(1, MemberReinforcementData { longitudinal, shear, stirrup_blocks: Vec::new(), longitudinal_sections: Vec::new() });
    let stack = rc_wall_stack(&model, 0).expect("stack");
    let demand = |station| RcWallSectionDemand { station, moment: 1.0e6, axial_compression: 5.0e5, shear: 4.0e5 };
    let input = rc_wall_shear_input(&model, &stack, 1, [0.25, 4.0], &demand(1.0), &Ntc2018).expect("input");
    // Half in tension: 6·314.159 + 3 layers·2·113.097 = 2563.54 mm². Web: 12·113.097/(250·2400) = 0.226195%.
    close(input.vertical_area, 2_563.540e-6);
    close(input.vertical_ratio, 0.002_261_947);
    // 157.08/(250·200) = 0.31416%.
    close(input.horizontal_ratio, 0.003_141_6);
    // The member hangs from 6 m: 1 m below is at 5 m, over hcr = 3; its foot is at 3 m.
    assert!(!input.critical_region);
    assert!(rc_wall_shear_input(&model, &stack, 1, [0.25, 4.0], &demand(3.0), &Ntc2018).expect("input").critical_region);
    // Shorter than its two edges: no web.
    assert!(rc_wall_shear_input(&model, &stack, 1, [0.25, 0.7], &demand(1.0), &Ntc2018).is_err());
}
