// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! FRP on masonry against the worked example of CNR-DT 200 R1/2013, Appendix H.
mod common;

use bimopen_structure::{
    CompositeBand, ConfinedShape, FibreSystem, FrpBond, FrpConfinement, FrpSheet, FrpSupport, FrpSupportKind, StrengthenedMaterial, StrengthenedWall,
    WallStress, frp_bond, frp_bond_note, frp_confining_pressure, frp_diagonal_shear_resistance, frp_rupture_strain, frp_wall_shear, frp_wall_shear_resistance,
};
use bimopen_structure_norm_api::{CompositeKind, CompositeRules, ConfinedCompression, NormPlugin};
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use common::close;
use std::f64::consts::FRAC_PI_4;

/// Tab. 14-2 and 14-3.
const SHEET: FrpSheet = FrpSheet {
    elastic_modulus: 230.0e9,
    thickness: 0.165e-3,
    width: 0.100,
    ultimate_strain: 0.0175,
    environment_factor: 0.95,
    rupture_factor: 1.1,
    debonding_factor: 1.2,
};

/// The example takes b = 250 mm, the strip and what it spreads over, and no joints within the optimal length.
fn on_bricks(load_factor: f64) -> FrpBond {
    with_joints(Some(0.25), load_factor, &Ntc2018)
}

fn with_joints(joint_spacing: Option<f64>, load_factor: f64, code: &dyn NormPlugin) -> FrpBond {
    let support =
        FrpSupport { kind: FrpSupportKind::Brick, compression_strength: 38.0e6, tension_strength: 3.8e6, confidence_factor: 1.0, width: 0.250, joint_spacing };
    frp_bond(&SHEET, &support, FibreSystem::InSitu, load_factor, code).expect("bond")
}

#[test]
fn debonding_from_the_masonry_of_the_example() {
    let bond = on_bricks(2.0);
    close(bond.shape_factor, 1.363, 1.0e-3);
    close(bond.fracture_energy, 507.7, 1.0e-3);
    close(bond.bond_strength, 2.5e6, 2.0e-2);
    close(bond.optimal_length, 0.150, 1.0e-12);
    close(bond.end_stress, 991.0e6, 1.0e-3);
    close(bond.intermediate_stress, 1982.0e6, 1.0e-3);
    close(frp_rupture_strain(&SHEET, &Ntc2018).expect("rupture"), 0.0151, 2.0e-3);
    close(Ntc2018.polymer_design_strain(&SHEET, &bond, 0.0, 0.0).expect("strain"), 0.0086, 3.0e-3);
    close(bond.end_stress / SHEET.elastic_modulus, 0.0043, 3.0e-3);
}

/// §5.3.2(3): 85 % where the joints are nearer than the optimal length, here 150 mm.
#[test]
fn near_joints_of_the_masonry_reduce_the_debonding_stress() {
    let far = with_joints(Some(0.150), 2.0, &Ntc2018);
    assert_eq!((far.joint_factor, far.joints_assumed), (1.0, false));
    assert_eq!(frp_bond_note(&far), None);
    let near = with_joints(Some(0.149), 2.0, &Ntc2018);
    close(near.end_stress, 0.85 * far.end_stress, 1.0e-12);
    close(near.intermediate_stress, 0.85 * far.intermediate_stress, 1.0e-12);
    assert_eq!((near.optimal_length, near.joints_assumed), (far.optimal_length, false));
    assert_eq!(frp_bond_note(&near), None);
    // Not given: the reduced value, and it is said.
    let unknown = with_joints(None, 2.0, &Ntc2018);
    assert_eq!((unknown.end_stress, unknown.joints_assumed), (near.end_stress, true));
    assert!(frp_bond_note(&unknown).expect("note").contains("85 %"));
    // Another code has another distance and another share.
    close(with_joints(Some(0.9), 1.0, &SampleCode).end_stress, 0.5 * with_joints(Some(1.0), 1.0, &SampleCode).end_stress, 1.0e-12);
    assert!(frp_bond_note(&with_joints(None, 1.0, &SampleCode)).expect("note").contains("50 %"));
}

#[test]
fn a_spacing_of_joints_without_meaning_is_refused() {
    for spacing in [0.0, -0.1, f64::NAN] {
        let support = FrpSupport {
            kind: FrpSupportKind::Brick,
            compression_strength: 38.0e6,
            tension_strength: 3.8e6,
            confidence_factor: 1.0,
            width: 0.25,
            joint_spacing: Some(spacing),
        };
        assert!(frp_bond(&SHEET, &support, FibreSystem::InSitu, 1.0, &Ntc2018).is_err(), "{spacing}");
    }
}

/// A pier 2 m long, with strips on both faces 10 cm from its ends; the one in compression does not work.
fn pier(thickness: f64, strain: f64) -> StrengthenedWall {
    StrengthenedWall {
        depth: 2.0,
        width: thickness,
        stress: WallStress::Block { stress: 4.0e6, share: 0.8 },
        ultimate_strain: 0.0035,
        bands: vec![CompositeBand { from: 1.9, to: 1.9, area: 2.0 * SHEET.area() }],
        composite_modulus: SHEET.elastic_modulus,
        composite_strain: strain,
    }
}

#[test]
fn the_piers_of_the_example_in_bending() {
    // Tab. 14-4, 14-5, 14-8, 14-9, 14-12 and 14-13: t, N, εfd, MRd bare and strengthened.
    let rows = [
        (0.5, 133.38e3, 0.0151, 128.93e3, 335.8e3),
        (0.5, 115.73e3, 0.0086, 112.38e3, 231.6e3),
        (0.5, 80.41e3, 0.0086, 78.79e3, 199.1e3),
        (0.375, 84.04e3, 0.0086, 81.69e3, 200.6e3),
        (0.25, 52.72e3, 0.0086, 51.33e3, 169.8e3),
        (0.25, 26.23e3, 0.0043, 25.89e3, 86.5e3),
        (0.5, 434.71e3, 0.0151, 387.47e3, 577.0e3),
        (0.5, 417.05e3, 0.0086, 373.57e3, 482.9e3),
        (0.375, 252.33e3, 0.0086, 231.11e3, 342.7e3),
    ];
    for (thickness, axial, strain, bare, strengthened) in rows {
        let wall = pier(thickness, strain);
        let check = wall.resistance(axial).expect("strengthened");
        assert!(check.composite_governs);
        close(check.moment, strengthened, 5.0e-3);
        let check = StrengthenedWall { bands: Vec::new(), ..wall }.resistance(axial).expect("bare");
        close(check.moment, bare, 1.0e-3);
        close(check.compression, axial, 1.0e-6);
    }
}

#[test]
fn the_piers_of_the_example_in_shear() {
    // Tab. 14-18: strips every 500 mm, d = 1.90 m. The example takes fmd for fhmd.
    let composite = frp_wall_shear(&SHEET, 0.0086, 1.90, 0.500, &Ntc2018).expect("shear");
    close(composite, 124.02e3, 1.0e-3);
    close(frp_wall_shear_resistance(57.7e3, composite, 4.0e6, 0.5, 1.90, &Ntc2018).expect("resistance"), 181.7e3, 1.0e-3);
    close(frp_wall_shear_resistance(1.2e6, composite, 4.0e6, 0.5, 1.90, &Ntc2018).expect("resistance"), 1140.0e3, 1.0e-12);
    assert!(frp_wall_shear(&SHEET, 0.02, 1.90, 0.500, &Ntc2018).is_err());
}

#[test]
fn a_diagonal_strip_works_up_to_its_debonding() {
    // 45°: δ/H = 2·ffdd/Ef = 0.008 is held to 0.005, V = Vm + 0.005·Ef·A/(2√2).
    let area = 66.0e-6;
    let whole = frp_diagonal_shear_resistance(50.0e3, 230.0e9, area, 920.0e6, FRAC_PI_4, &Ntc2018).expect("whole");
    close(whole, 50.0e3 + 0.005 * 230.0e9 * area / 8.0_f64.sqrt(), 1.0e-12);
    // ffdd = 460 MPa: δ/H = 0.004, four fifths of both.
    let less = frp_diagonal_shear_resistance(50.0e3, 230.0e9, area, 460.0e6, FRAC_PI_4, &Ntc2018).expect("less");
    close(less, 0.8 * whole, 1.0e-12);
}

#[test]
fn a_wrapped_masonry_column_carries_more() {
    // Round, 400 mm: ρf = 4·0.165/400, fl = ½·ρf·Ef·0.004 = 0.759 MPa. fmd = 4 MPa, 1800 kg/m³:
    // fmcd = 4·(1 + 1.8·√0.18975) = 7.13634 MPa.
    let sheet = FrpSheet { width: 1.0, ..SHEET };
    let round = FrpConfinement { shape: ConfinedShape::Round { diameter: 0.40 }, spacing: 1.0, fibre_angle: 0.0 };
    let pressure = frp_confining_pressure(&round, &sheet, 0.004, StrengthenedMaterial::Masonry, &Ntc2018).expect("pressure");
    close(pressure, 0.759e6, 1.0e-12);
    let core = ConfinedCompression {
        kind: CompositeKind::Polymer,
        material: StrengthenedMaterial::Masonry,
        design_strength: 4.0e6,
        density: 1800.0,
        effective_pressure: pressure,
    };
    let confined = Ntc2018.confined_strength(&core).expect("strength");
    close(confined.strength, 7.136_34e6, 1.0e-5);
    close(confined.model_factor, 1.10, 0.0);
    // 300 × 400 mm: (5.47) divides by the greater side, 2·tf·Ef·ε/0.40, and kH = 1 − (240² + 340²)/(3·120000) = 0.51889.
    let shape = ConfinedShape::Rectangular { sides: [0.30, 0.40], corner_radius: 0.030 };
    let column = FrpConfinement { shape, ..round };
    close(frp_confining_pressure(&column, &sheet, 0.004, StrengthenedMaterial::Masonry, &Ntc2018).expect("pressure"), 0.518_889 * 0.759e6, 1.0e-6);
}
