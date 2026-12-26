// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Capacity design comes from the code of practice of the project: where it is silent the check is named and left open.
#[path = "common/buildings.rs"]
mod buildings;
#[path = "common/code.rs"]
mod code;

use bimopen_structure::{
    AnalysisModel, MaterialData, MaterialKind, RcBeamDiagonalInput, RcCouplingBeamRedistributionInput, RcDuctilityClass, RcJointCrackedInput,
    RcJointTensionInput, SteelDuctilityClass, SteelDuctilityInput, SteelLinkRotationInput, UnverifiedReason, VerificationKind, VerificationReport,
    rc_joint::{RcJointCompressionInput, RcJointLocation},
    redesign, verify_all,
};
use bimopen_structure_norm_api::{CapacityDesignRules, JointStrut, NormPlugin, SteelLinkSection, WallShearGrowth, WallWeb};
use bimopen_structure_norm_ntc2018::Ntc2018;
use buildings::{all, concrete, near};

/// The first column has a joint, the first beam diagonals and a redistribution, each with the data of its checks.
fn frame() -> (AnalysisModel, [usize; 2]) {
    let building = concrete();
    let mut model = building.model;
    let (column, beam) = (building.columns[0][0][0], building.beams[0][0][0]);
    let (location, ductility_class) = (RcJointLocation::Exterior, RcDuctilityClass::High);
    let design = model.member_verification.entry(column).or_default();
    design.rc_joint_compression = Some(RcJointCompressionInput {
        shear_demand: 0.0,
        concrete_design_strength: 14.17e6,
        concrete_characteristic_strength: 25.0e6,
        column_width: 0.30,
        beam_width: 0.30,
        column_depth: 0.40,
        reinforcement_depth: 0.30,
        normalized_axial_force: 0.1,
        location,
    });
    design.rc_joint_tension = Some(RcJointTensionInput {
        stirrup_area: 6.0e-4,
        stirrup_strength: 391.3e6,
        upper_beam_area: 8.0e-4,
        lower_beam_area: 8.0e-4,
        longitudinal_strength: 391.3e6,
        normalized_axial_force: 0.1,
        location,
        ductility_class,
    });
    design.rc_joint_cracked = Some(RcJointCrackedInput {
        shear_demand: 0.0,
        effective_width: 0.30,
        reinforcement_depth: 0.30,
        joint_depth: 0.41,
        concrete_tensile_strength: 1.2e6,
        concrete_design_strength: 14.17e6,
        normalized_axial_force: 0.1,
        stirrup_area: 6.0e-4,
        stirrup_strength: 391.3e6,
    });
    let design = model.member_verification.entry(beam).or_default();
    design.rc_diagonal = Some(RcBeamDiagonalInput {
        minimum_shear: 0.0,
        maximum_shear: 0.0,
        concrete_tensile_strength: 1.2e6,
        web_width: 0.30,
        effective_depth: 0.45,
        diagonal_area: 4.0e-4,
        longitudinal_strength: 391.3e6,
        ductility_class,
    });
    design.rc_coupling_redistribution =
        Some(RcCouplingBeamRedistributionInput { original_action: 0.0, redistributed_action: 1.0e4, original_base_axial: 0.0, redistributed_base_axial: 0.0 });
    (model, [column, beam])
}

fn checked(model: &AnalysisModel, norm: &dyn NormPlugin) -> VerificationReport {
    verify_all(model, &all(model), norm).expect("report")
}

/// Every check in `kinds` has a result by the code that covers it, and is open under its own name by the one that does not.
fn silent_is_open(model: &AnalysisModel, kinds: &[(usize, VerificationKind, &str)]) {
    let (covered, silent) = (checked(model, &Ntc2018), checked(model, &code::Irregular(None)));
    for &(member, kind, subject) in kinds {
        assert!(covered.entries.iter().any(|entry| entry.member == member && entry.kind == kind), "{kind:?}");
        assert!(silent.entries.iter().all(|entry| entry.member != member || entry.kind != kind), "{kind:?}");
        let named = |reason: &UnverifiedReason| matches!(reason, UnverifiedReason::Refused { message } if message.contains(subject));
        assert!(
            silent.not_verified.iter().any(|check| check.member == Some(member) && check.kind == kind && named(&check.reason)),
            "{kind:?} {:?}",
            silent.not_verified.iter().filter(|check| check.member == Some(member)).collect::<Vec<_>>()
        );
    }
}

#[test]
fn concrete_checks_without_a_rule_are_not_verified() {
    let (model, [column, beam]) = frame();
    silent_is_open(
        &model,
        &[
            (column, VerificationKind::RcSeismicAxial, "seismic axial force"),
            (column, VerificationKind::RcJointCompression, "compression of concrete beam-column joints"),
            (column, VerificationKind::RcJointTension, "stirrups of concrete beam-column joints"),
            (column, VerificationKind::RcJointCracked, "stirrups of concrete beam-column joints"),
            (beam, VerificationKind::RcBeamDiagonal, "diagonal bars"),
            (beam, VerificationKind::RcCouplingRedistribution, "redistribution between concrete walls"),
        ],
    );
}

#[test]
fn a_redesign_without_a_rule_leaves_the_member_and_says_why() {
    let (mut model, [column, _]) = frame();
    let report = checked(&model, &Ntc2018);
    let left = redesign(&mut model, &report, &code::Irregular(None)).expect("redesigned").left;
    assert!(left.iter().any(|(member, reason)| *member == column && reason.contains("stirrups of concrete beam-column joints")), "{left:?}");
}

#[test]
fn steel_checks_without_a_rule_are_not_verified() {
    let mut model = concrete().model;
    let beam = concrete().beams[0][0][0];
    let steel = model.materials.len();
    model.materials.push(bimopen_structure::Material::steel("S235"));
    model.project.material_data.insert(
        steel,
        MaterialData {
            kind: MaterialKind::Steel,
            yield_strength: 235.0e6,
            ultimate_strength: 360.0e6,
            gamma_m0: 1.05,
            gamma_m1: 1.05,
            gamma_m2: 1.25,
            ..MaterialData::c30_37_b450c()
        },
    );
    model.members[beam].material = steel;
    let design = model.member_verification.entry(beam).or_default();
    design.steel_ductility =
        Some(SteelDuctilityInput { axial_demand: 0.0, axial_capacity: 1.0, section_class: 1, ductility_class: SteelDuctilityClass::A, q0: 5.0, bracing: None });
    design.steel_link = Some(SteelLinkRotationInput {
        length: 1.0,
        plastic_moment_capacity: 100.0e3,
        plastic_shear_capacity: 50.0e3,
        end_moment_ratio: 0.0,
        rotation_demand: 0.0,
    });
    design.steel_overstrength = Some(vec![1.0, 1.1]);
    silent_is_open(
        &model,
        &[(beam, VerificationKind::SteelDuctility, "dissipative steel members"), (beam, VerificationKind::SteelLinkHomogeneity, "links of eccentric bracings")],
    );
}

#[test]
fn the_rules_of_the_module_by_hand() {
    let (high, medium) = ("High".into(), "Medium".into());
    assert_eq!(
        [(true, &high), (false, &high), (true, &medium), (false, &medium)].map(|(wall, class)| Ntc2018.seismic_axial_ratio(wall, class).expect("limit")),
        [0.35, 0.55, 0.40, 0.65]
    );
    // [7.4.9]: η = 0.48·(1 − 25/250) = 0.432; bj = min(0.40, 0.30 + 0.20) = 0.40; 0.432·14e6·0.40·0.30·√(1 − 0.108/0.432) = 628 527 N.
    let joint = JointStrut {
        interior: false,
        characteristic_strength: 25.0e6,
        design_strength: 14.0e6,
        column_width: 0.30,
        beam_width: 0.40,
        column_depth: 0.40,
        reinforcement_depth: 0.30,
        axial_ratio: 0.108,
    };
    let strut = Ntc2018.joint_strut(&joint).expect("joint");
    near("bj", strut.effective_width, 0.40, 1.0, 1.0e-12);
    near("Vjbd", strut.capacity, 628_526.6, 628_526.6, 1.0e-5);
    // [7.4.14]: 3·√((1.2/3·1.5)² + 0.1·2²) = 3·√0.76 = 2.6153; [7.4.15]: 1.2·1.5 = 1.8.
    let slender = WallShearGrowth { slender: true, behaviour_factor: 3.0, overstrength: 1.2, moment_ratio: 1.5, spectrum_ratio: 2.0 };
    near("slender", Ntc2018.wall_shear_amplification(&slender).expect("slender"), 2.615_339, 1.0, 1.0e-6);
    near("squat", Ntc2018.wall_shear_amplification(&WallShearGrowth { slender: false, ..slender }).expect("squat"), 1.8, 1.0, 1.0e-12);
    assert!(Ntc2018.wall_shear_amplification(&WallShearGrowth { behaviour_factor: 1.4, ..slender }).is_err());
    // [7.4.16]: 0.75·0.002·400e6·0.20·1.0·3.0 = 360 kN; [7.4.17]: 0.002·400e6·0.20·0.8·3.0 = 384 kN against 0.001·… − 50 = 142 kN.
    let web = WallWeb {
        shear_ratio: 1.0,
        length: 3.0,
        thickness: 0.20,
        horizontal_ratio: 0.002,
        vertical_ratio: 0.001,
        bar_strength: 400.0e6,
        axial_compression: -50.0e3,
        dissipative: true,
    };
    let bars = Ntc2018.wall_web(&web).expect("web");
    assert!(!bars.truss && !bars.concrete_counts);
    for (value, expected) in [(bars.horizontal_bars, 360.0e3), (bars.vertical_demand, 384.0e3), (bars.vertical_capacity, 142.0e3)] {
        near("web", value, expected, expected, 1.0e-12);
    }
    // Tab. 7.5.I has no q0 of 2 or less.
    assert_eq!(Ntc2018.dissipative_steel_class(&high, 4.5), Ok(1));
    assert_eq!(Ntc2018.dissipative_steel_class(&medium, 4.0), Ok(2));
    assert!(Ntc2018.dissipative_steel_class(&medium, 2.0).is_err());
    // e between 0.8·2 = 1.6 and 1.5·2 = 3.0 m: at 2.3 m half way, 0.05 rad.
    near("link", Ntc2018.steel_link_limits(2.3, 2.0, 0.0).expect("link").rotation, 0.05, 1.0, 1.0e-12);
}

/// 1.1·γov, NTC 2018 §7.5.1: 1.375 for S235, S275 and S355, 1.265 for S420 and S460, thicker than 40 mm too; it names no other steel.
/// [7.5.2] for S355 with M0 1.05 and M2 1.25: 1.1·1.25/1.05·355/510 = 0.91153.
#[test]
fn the_rules_of_the_braced_frames_by_hand() {
    let growth = |strength: f64| Ntc2018.dissipative_steel_overstrength(strength * 1.0e6);
    for strength in [235.0, 275.0, 355.0, 335.0] {
        near("1.1·γov", growth(strength).expect("named"), 1.375, 1.0, 1.0e-12);
    }
    for strength in [420.0, 460.0, 430.0] {
        near("1.1·γov", growth(strength).expect("named"), 1.265, 1.0, 1.0e-12);
    }
    assert!(growth(440.0).is_err() && growth(500.0).is_err());
    near("net area", Ntc2018.bolted_brace_net_area(355.0e6, 510.0e6, [1.05, 1.25]).expect("net area"), 0.911_531, 1.0, 1.0e-6);
}

/// I 300 × 150 × 10.7 × 7.1 at 223.81 MPa: M = 223.81e6·0.15·0.0107·0.2893 = 103.921 kN·m, V = 223.81e6/√3·0.0071·0.2893 = 265.415 kN. With
/// N/Npl = 0.6, M·0.4 and V·√(1 − 0.36) = 0.8·V. e ≤ 1.6·M/V, by 1.15 − 0.5·0.5 = 0.9 with R = 2·0.25. Stiffeners 10 × 67.9 mm.
#[test]
fn the_rules_of_the_links_by_hand() {
    let section = SteelLinkSection { height: 0.30, width: 0.15, flange: 0.0107, web: 0.0071, strength: 235.0e6 / 1.05 };
    let link = Ntc2018.steel_link_resistance(&section).expect("resistance");
    near("Ml", link.moment, 103.921e3, 103.921e3, 1.0e-5);
    near("Vl", link.shear, 265.415e3, 265.415e3, 1.0e-5);
    assert_eq!(Ntc2018.steel_link_left_by_axial(0.15), Ok([1.0; 2]));
    let [moment, shear] = Ntc2018.steel_link_left_by_axial(-0.6).expect("shares");
    near("M left", moment, 0.4, 1.0, 1.0e-12);
    near("V left", shear, 0.8, 1.0, 1.0e-12);
    assert_eq!(Ntc2018.steel_link_greatest_length(0.1, 9.0, 0.25, 0.4), Ok(None));
    near("e", Ntc2018.steel_link_greatest_length(0.2, 1.0, 0.25, 0.4).expect("length").expect("bound"), 0.64, 1.0, 1.0e-12);
    near("e", Ntc2018.steel_link_greatest_length(0.2, 2.0, 0.25, 0.4).expect("length").expect("bound"), 0.576, 1.0, 1.0e-12);
    assert_eq!(Ntc2018.steel_link_hardening(), Ok(1.5));
    assert_eq!(Ntc2018.dissipative_steel_shear_ratio(), Ok(0.5));
    // (135 − 30)/90, whatever the signs.
    assert_eq!(Ntc2018.steel_beam_overstrength(135.0, -30.0, 90.0), Ok(105.0 / 90.0));
    let long = Ntc2018.steel_link_stiffening(&section, false, true, 4.0).expect("stiffeners");
    near("ts", long.thickness, 0.010, 1.0, 1.0e-12);
    near("bs", long.width, 0.0679, 1.0, 1.0e-12);
    assert_eq!((long.height_share, long.both_sides, long.weld_shares), (1.0, true, [1.0, 0.25]));
    near("1.5·b", long.greatest_distance.expect("bound"), 0.225, 1.0, 1.0e-12);
    let short = Ntc2018.steel_link_stiffening(&section, true, false, 1.0).expect("stiffeners");
    assert_eq!((short.height_share, short.both_sides, short.greatest_distance), (0.75, false, None));
    let deep = SteelLinkSection { height: 0.60, web: 0.012, ..section };
    let deep = Ntc2018.steel_link_stiffening(&deep, true, false, 1.0).expect("stiffeners");
    assert_eq!((deep.height_share, deep.both_sides, deep.thickness), (1.0, true, 0.012));
}
