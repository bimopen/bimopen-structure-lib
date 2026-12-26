// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the code of the project says of a bolted steel joint, against a code that says something else.
#[path = "common/code.rs"]
mod code;
mod common;

use bimopen_structure::{
    BasePlateBendingInput, BlockTearInput, BoltPosition, ConnectorData, ConnectorKind, ForceJointData, ForceJointVerificationError, FullPenetrationWeldInput,
    JointRibData, NetSectionCheck, NetSectionInput, PlatePunchingInput, RibShearInput, TStubData, TStubInput, WeldCheckMode, check_base_plate_bending,
    check_block_tear, check_full_penetration_weld, check_net_section, check_plate_punching, check_rib_shear, check_t_stub,
};
use bimopen_structure_norm_api::{NormPlugin, Refusal};
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use common::close;

fn bolt() -> ConnectorData {
    let sizes = ConnectorData {
        length: 0.08,
        diameter: 0.02,
        area: 245.0e-6,
        yield_strength: 640.0e6,
        ultimate_strength: 800.0e6,
        nut_width: 0.03,
        ..ConnectorData::default()
    };
    ConnectorData { kind: ConnectorKind::Bolt, class: "8.8".into(), ..sizes }
}

/// Four bolts at ±100 mm in a plate 400×400×18, holes of 22 mm.
fn plate() -> ForceJointData {
    let bolts = [(-0.1, -0.1), (-0.1, 0.1), (0.1, -0.1), (0.1, 0.1)].map(|(x, y)| BoltPosition { x, y });
    ForceJointData { dimensions: [0.40; 2], thickness: 0.018, hole_allowance: Some(0.002), bolts: bolts.to_vec(), ..ForceJointData::default() }
}

#[test]
fn the_areas_of_block_tearing_are_those_of_the_code() {
    let data = plate();
    let connector = bolt();
    let input = BlockTearInput {
        data: &data,
        connector: &connector,
        ultimate_strength: 360.0e6,
        yield_strength: 235.0e6,
        gamma_m0: 1.0,
        gamma_m2: 1.0,
        total_shear: 1.0e5,
    };
    let own = check_block_tear(input, &Ntc2018).expect("NTC 2018");
    // (200 − 22)·18 and 2·(100 + 200 − 1.5·22)·18 mm².
    close(own.tension_area, 0.003_204, 1.0e-12);
    close(own.shear_area, 0.009_612, 1.0e-12);
    let input = BlockTearInput { data: &data, connector: &connector, ..input };
    let other = check_block_tear(input, &SampleCode).expect("sample code");
    // Gross: 200·18 and (100 + 200)·18 mm², at 300 and 100 MPa.
    close(other.tension_area, 0.003_6, 1.0e-12);
    close(other.shear_area, 0.005_4, 1.0e-12);
    close(other.resistance, 1.62e6, 1.0e-9);
}

#[test]
fn the_lever_arm_of_a_t_stub_is_that_of_the_code() {
    let sizes = TStubData { flange_width: 0.20, flange_thickness: 0.015, web_height: 0.10, web_thickness: 0.008, bolt_gauge: 0.10, ..TStubData::default() };
    let stub = TStubData { edge_distance: 0.05, effective_length: 0.20, effective_length_mode_2: 0.20, ..sizes };
    let (data, connector) = (ForceJointData { t_stubs: vec![stub], ..plate() }, bolt());
    let arm = |norm: &dyn NormPlugin| {
        let input = TStubInput { data: &data, connector: &connector, yield_strength: 235.0e6, gamma_m0: 1.0, gamma_m2: 1.25, total_tension: 8.0e4 };
        check_t_stub(input, norm).expect("answered").lever_arm
    };
    // Bolts 100 mm apart, web of 8 mm: 46 mm from the face of the web, 50 mm from its axis.
    close(arm(&Ntc2018), 0.046, 1.0e-12);
    close(arm(&SampleCode), 0.050, 1.0e-12);
}

#[test]
fn the_thickness_of_a_base_plate_is_that_of_the_code() {
    let data = ForceJointData { compression_cantilever: 0.04, compression_strength: 20.0e6, ..plate() };
    let input = BasePlateBendingInput { data: &data, yield_strength: 240.0e6, gamma_m0: 1.0 };
    // 40·√(3·20/240) = 20 mm: 20·40²/2 = 16000 N·mm/mm is 240·20²/6.
    close(check_base_plate_bending(input, &Ntc2018).expect("NTC 2018").required_thickness, 0.020, 1.0e-12);
    let other = check_base_plate_bending(input, &SampleCode).expect("sample code");
    close(other.required_thickness, 0.010, 1.0e-12);
    close(other.utilization, 0.010 / 0.018, 1.0e-12);
    let refusal = Refusal::not_covered("bending of base plates");
    assert_eq!(check_base_plate_bending(input, &code::Irregular(None)), Err(ForceJointVerificationError::Norm { refusal: refusal.to_string() }));
}

#[test]
fn a_bolt_is_pulled_through_the_diameter_of_the_code() {
    let (data, connector) = (plate(), bolt());
    let input = PlatePunchingInput { data: &data, connector: &connector, ultimate_strength: 360.0e6, gamma_m2: 1.25, total_tension: 8.0e4 };
    // Nut of 30 mm: (30 + 34.641016)/2.
    close(check_plate_punching(input, &Ntc2018).expect("NTC 2018").diameter, 0.032_320_508_076, 1.0e-10);
    let other = check_plate_punching(input, &SampleCode).expect("sample code");
    // 30·18·360/1.25.
    close(other.diameter, 0.030, 1.0e-12);
    close(other.resistance, 155_520.0, 1.0e-6);
}

fn section(norm: &dyn NormPlugin, total_tension: f64, total_shear: f64) -> NetSectionCheck {
    let (data, connector) = (plate(), bolt());
    let strengths = NetSectionInput {
        data: &data,
        connector: &connector,
        ultimate_strength: 360.0e6,
        yield_strength: 240.0e6,
        gamma_m0: 1.0,
        gamma_m2: 1.25,
        total_tension,
        total_shear,
    };
    check_net_section(strengths, norm).expect("answered")
}

/// 400·18 = 7200 mm² whole, (400 − 2·22)·18 = 6408 mm² short of the holes.
#[test]
fn the_resistances_of_a_plate_are_those_of_the_code() {
    let resistances = |check: NetSectionCheck| [check.resistance, check.net_shear_resistance, check.yield_resistance, check.gross_shear_resistance];
    let root = 3.0_f64.sqrt();
    for (norm, expected) in [
        (&Ntc2018 as &dyn NormPlugin, [1_660_953.6, 1_660_953.6 / root, 1_728_000.0, 1_728_000.0 / root]),
        (&SampleCode, [1_476_403.2, 738_201.6, 1_555_200.0, 864_000.0]),
    ] {
        for (own, expected) in resistances(section(norm, 0.0, 1.0e5)).into_iter().zip(expected) {
            close(own, expected, 1.0e-6);
        }
    }
}

#[test]
fn the_stiffeners_of_a_joint_shear_by_the_code() {
    let rib = JointRibData { position: 0.0, thickness: 0.010, height: 0.100, angle: 0.0 };
    let data = ForceJointData { ribs: vec![rib.clone(), rib], ..plate() };
    let input = RibShearInput { data: &data, yield_strength: 240.0e6, gamma_m0: 1.0, total_shear: 1.0e5 };
    // 2·10·100 mm² at 240/√3 and at 240/2 MPa.
    close(check_rib_shear(input, &Ntc2018).expect("NTC 2018").resistance, 480_000.0 / 3.0_f64.sqrt(), 1.0e-6);
    close(check_rib_shear(input, &SampleCode).expect("sample code").resistance, 240_000.0, 1.0e-6);
}

#[test]
fn a_full_penetration_weld_is_worth_what_the_code_says_of_the_part_it_joins() {
    let weld = |norm: &dyn NormPlugin| check_full_penetration_weld(FullPenetrationWeldInput { section: section(norm, 1.0e5, 0.0) }, norm).expect("answered");
    let own = weld(&Ntc2018);
    assert_eq!((own.mode, own.beta_w), (WeldCheckMode::FullPenetrationNetTension, 1.0));
    close(own.resistance, 1_660_953.6, 1.0e-6);
    let other = weld(&SampleCode);
    // 0.8 of 1476403.2 N.
    assert_eq!((other.mode, other.beta_w), (WeldCheckMode::FullPenetrationNetTension, 0.8));
    close(other.resistance, 1_181_122.56, 1.0e-6);
    close(other.utilization, 1.0e5 / 1_181_122.56, 1.0e-12);
}
