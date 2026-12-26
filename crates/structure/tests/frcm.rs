// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Fibre-reinforced mortar against the worked examples of CNR-DT 215/2018, §11.
mod common;

use bimopen_structure::{
    AnalysisError, CompositeBand, CompositeLayer, ConfinedShape, FibreExposure, FrcmConfinement, FrcmCore, FrcmShearJacket, FrcmSystem, RcMaterials,
    RebarLayer, RectangularRcSection, StrengthenedMaterial, StrengthenedWall, WallStress, frcm_beam_shear, frcm_confining_pressure, frcm_debonding_strain,
    frcm_fabric_strain, frcm_out_of_plane_moment, frcm_wall_crushing, frcm_wall_shear, strengthened_bending_resistance,
};
use bimopen_structure_norm_api::{CompositeKind, CompositeRules, ConfinedCompression, FibreType};
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::close;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

fn system(elastic_modulus: f64, thickness: f64, conventional_stress: f64, exposure: FibreExposure) -> FrcmSystem {
    FrcmSystem {
        elastic_modulus,
        thickness,
        conventional_stress,
        ultimate_stress: 2233.0e6,
        fabric_strain: 0.02,
        environment_factor: Ntc2018.composite_environment_factor(CompositeKind::Mortar, FibreType::Aramid, exposure).expect("factor"),
        partial_factor: 1.5,
    }
}

fn confined(material: StrengthenedMaterial, design_strength: f64, density: f64, effective_pressure: f64) -> f64 {
    let core = ConfinedCompression { kind: CompositeKind::Mortar, material, design_strength, density, effective_pressure };
    let confined = Ntc2018.confined_strength(&core).expect("strength");
    confined.strength / confined.model_factor
}

#[test]
fn the_walls_of_the_example_in_shear() {
    // §11.1.1: glass, 1000 MPa, 0.025 mm on each face, 1 m high; outside 16.0 kN, inside 18.0 kN.
    for (exposure, expected) in [(FibreExposure::External, 16.0e3), (FibreExposure::Internal, 18.0e3)] {
        let mesh = system(70.0e9, 0.025e-3, 1000.0e6, exposure);
        close(frcm_wall_shear(&mesh, 2, 1.0, false, 1.5, &Ntc2018).expect("shear"), expected, 1.0e-12);
        close(frcm_wall_shear(&mesh, 1, 1.0, true, 1.5, &Ntc2018).expect("one face"), 0.35 * expected, 1.0e-12);
    }
    close(frcm_wall_crushing(2.5e6, 0.25, 1.0, &Ntc2018).expect("crushing"), 156.25e3, 1.0e-12);
    close(frcm_wall_crushing(1.5e6, 0.40, 1.0, &Ntc2018).expect("crushing"), 150.0e3, 1.0e-12);
}

#[test]
fn the_wall_of_the_example_bends_in_its_plane() {
    // §11.1.2: H = 1500, t = 280, df = 1350 mm, t2f = 0.12 mm, εfd = 6 ‰, Ef = 200 GPa, fmd = 2.4 MPa, εm = 2 ‰, N = 150 kN.
    let elastic = WallStress::ElasticPlastic { strength: 2.4e6, strain: 0.002 };
    let block = WallStress::Block { stress: 0.85 * 2.4e6, share: 0.8 };
    for (stress, bare, axis, moment) in [(elastic, 94.87e3, 0.4655, 143.3e3), (block, 92.8e3, 0.4673, 139.7e3)] {
        let wall = StrengthenedWall {
            depth: 1.500,
            width: 0.280,
            stress,
            ultimate_strain: 0.0035,
            bands: vec![CompositeBand { from: 0.0, to: 1.350, area: 0.12e-3 * 1.350 }],
            composite_modulus: 200.0e9,
            composite_strain: 0.006,
        };
        let check = wall.resistance(150.0e3).expect("strengthened");
        assert!(check.composite_governs);
        close(check.neutral_axis, axis, 1.0e-3);
        close(check.masonry_strain, 0.00316, 6.0e-3);
        close(check.moment, moment, 1.0e-3);
        close(StrengthenedWall { bands: Vec::new(), ..wall }.resistance(150.0e3).expect("bare").moment, bare, 1.0e-3);
    }
}

#[test]
fn the_wall_of_the_example_bends_out_of_its_plane() {
    // §11.2, a metre of wall 400 mm thick, carbon 0.047 mm on one face, fmd = 2 MPa, block 0.85·fmd over 0.7·yn.
    let mesh = system(242.2e9, 0.047e-3, 0.0052 * 242.2e9, FibreExposure::Internal);
    let (along, end) = (frcm_debonding_strain(&mesh, 1.5, &Ntc2018).expect("along"), frcm_debonding_strain(&mesh, 1.0, &Ntc2018).expect("end"));
    close(along, 0.0047, 5.0e-3);
    close(end, 0.00312, 1.0e-9);
    let wall = |strain: f64| StrengthenedWall {
        depth: 0.400,
        width: 1.0,
        stress: WallStress::Block { stress: 0.85 * 2.0e6, share: 0.7 },
        ultimate_strain: 0.0035,
        bands: vec![CompositeBand { from: 0.400, to: 0.400, area: 47.0e-6 }],
        composite_modulus: 242.2e9,
        composite_strain: strain,
    };
    // N, εfd, yn, M0d and MRd; the example rounds yn to the centimetre in its moments.
    for (axial, strain, mesh_governs, axis, bare, expected) in
        [(110.0e3, along, true, 0.137, 18.4e3, 26.7e3), (290.0e3, along, false, 0.261, 33.3e3, 35.7e3), (110.0e3, end, true, 0.122, 18.4e3, 24.2e3)]
    {
        let check = wall(strain).resistance(axial).expect("strengthened");
        assert_eq!(check.composite_governs, mesh_governs);
        close(check.neutral_axis, axis, 5.0e-3);
        let own = StrengthenedWall { bands: Vec::new(), ..wall(strain) }.resistance(axial).expect("bare").moment;
        close(own, bare, 3.0e-3);
        close(frcm_out_of_plane_moment(own, check.moment, &Ntc2018).expect("moment"), expected, 1.0e-2);
        // σn of the shear strength: 1.19 MPa.
        close(check.compression / check.neutral_axis, 0.85 * 2.0e6 * 0.7, 1.0e-9);
    }
}

#[test]
fn the_columns_of_the_examples_carry_more() {
    // §11.3.1: 250 × 250 mm of bricks, corners 30 mm, fmd = 3.2/1.2 MPa, 1800 kg/m³: 197.55 kN.
    let glass = FrcmSystem { fabric_strain: 0.0164, ..system(95.0e9, 0.03e-3, 1000.0e6, FibreExposure::External) };
    let shape = ConfinedShape::Rectangular { sides: [0.25, 0.25], corner_radius: 0.030 };
    let jacket = FrcmConfinement { shape, layers: 1, mortar_thickness: 0.010, mortar_strength: 10.0e6 };
    let strength = 3.2e6 / 1.2;
    let pressure = frcm_confining_pressure(&jacket, &glass, FrcmCore::Masonry(strength), &Ntc2018).expect("pressure");
    close(shape.area() * confined(StrengthenedMaterial::Masonry, strength, 1800.0, pressure), 197.55e3, 1.0e-3);
    // §11.3.2: round, 400 mm, of stone, basalt and 15 mm of mortar: fl = 0.1513 MPa, 693.22 kN.
    let basalt = system(85.0e9, 0.089e-3, 1000.0e6, FibreExposure::External);
    let shape = ConfinedShape::Round { diameter: 0.400 };
    let jacket = FrcmConfinement { shape, layers: 1, mortar_thickness: 0.015, mortar_strength: 13.0e6 };
    let strength = 5.0e6 / 1.2;
    let pressure = frcm_confining_pressure(&jacket, &basalt, FrcmCore::Masonry(strength), &Ntc2018).expect("pressure");
    close(pressure, 0.1513e6, 1.0e-3);
    close(shape.area() * confined(StrengthenedMaterial::Masonry, strength, 1700.0, pressure), 693.22e3, 1.0e-3);
    // §11.5: round, 300 mm, of concrete, carbon: 1.03 MN. Its kmat, 0.16, is 0.1326 by (5.11).
    let carbon = FrcmSystem { fabric_strain: 0.0081, ..system(245.0e9, 0.047e-3, 1000.0e6, FibreExposure::Internal) };
    let shape = ConfinedShape::Round { diameter: 0.300 };
    let jacket = FrcmConfinement { shape, layers: 2, mortar_thickness: 0.020, mortar_strength: 30.0e6 };
    let strength = 20.0e6 / 1.8;
    let pressure = frcm_confining_pressure(&jacket, &carbon, FrcmCore::Concrete(strength), &Ntc2018).expect("pressure");
    // ρmat·fc,mat/fcd = 0.26667·2.7 = 0.72; 0.217·0.72^1.5·0.00486 = 6.4431e-4; fl = 2·2·0.047·245000·6.4431e-4/300 MPa.
    close(pressure, 0.098_923e6, 1.0e-5);
    close(shape.area() * confined(StrengthenedMaterial::Concrete, strength, 0.0, pressure) + 615.75e-6 * 232.0e6, 1.03e6, 1.5e-2);
    // A sharp corner cuts the mesh.
    let sharp = FrcmConfinement { shape: ConfinedShape::Rectangular { sides: [0.25, 0.25], corner_radius: 0.010 }, ..jacket };
    let refused = frcm_confining_pressure(&sharp, &carbon, FrcmCore::Concrete(strength), &Ntc2018);
    assert!(matches!(&refused, Err(AnalysisError::Norm { refusal }) if refusal.contains("corner radius")), "{refused:?}");
}

#[test]
fn the_beam_of_the_example_in_bending() {
    // §11.4.1: 600 × 300 mm, d = 270 mm, 1379 mm², hf = 304 mm; the bars in compression are left out. εfd = 0.0050,
    // ε0 = 0.0006: x = 75 mm, εc = 0.0018, 104.0 kN·m.
    let carbon = FrcmSystem { fabric_strain: 2005.0 / 220.0e3, ..system(220.0e9, 0.055e-3, 1214.0e6, FibreExposure::Internal) };
    let strain = frcm_debonding_strain(&carbon, 1.5, &Ntc2018).expect("strain").min(frcm_fabric_strain(&carbon, &Ntc2018).expect("fabric"));
    close(strain, 0.0050, 1.0e-2);
    let section = RectangularRcSection { width: 0.600, height: 0.300, reinforcement: vec![RebarLayer { area: 1379.0e-6, depth: 0.270 }] };
    let materials = RcMaterials {
        concrete_design_strength: 14.8e6,
        steel_design_strength: 281.0e6,
        steel_elastic_modulus: 210.0e9,
        concrete_yield_strain: 0.002,
        concrete_ultimate_strain: 0.0035,
        steel_ultimate_strain: Some(0.01),
    };
    let layer = CompositeLayer { elastic_modulus: 220.0e9, area: 0.600 * 0.055e-3, depth: 0.304, design_strain: strain, initial_strain: 0.0006 };
    let check = strengthened_bending_resistance(&section, &materials, &layer, 0.0).expect("bending");
    assert!(check.composite_governs);
    close(check.neutral_axis, 0.075, 1.0e-2);
    close(check.concrete_strain, 0.0018, 2.0e-2);
    close(check.moment, 104.0e3, 5.0e-3);
}

#[test]
fn the_beam_of_the_example_in_shear() {
    // §11.4.2: a U of 0.070 mm at 45°, d = 270 mm: ffed = 489.2 MPa, VRd,f = 11.10 kN.
    let carbon = system(220.0e9, 0.070e-3, 1150.0e6, FibreExposure::Internal);
    let jacket = FrcmShearJacket { effective_depth: 0.270, web_height: 0.300, fibre_angle: FRAC_PI_4, strut_angle: FRAC_PI_4, covered: 1.0 };
    close(frcm_beam_shear(&carbon, 1, &jacket, &Ntc2018).expect("shear"), 11.10e3, 1.0e-3);
    // A web of 150 mm with upright fibres: half the anchorage, ½·(1 − 1/6)·690 = 287.5 MPa.
    let low = FrcmShearJacket { web_height: 0.150, fibre_angle: FRAC_PI_2, ..jacket };
    close(frcm_beam_shear(&carbon, 1, &low, &Ntc2018).expect("shear"), 0.243 * 287.5e6 * 2.0 * 0.070e-3 / 1.5, 1.0e-9);
}

#[test]
fn the_composite_adds_half_at_most() {
    let limit = |material, seismic| Ntc2018.composite_resistance_limit(CompositeKind::Mortar, material, seismic);
    assert_eq!(limit(StrengthenedMaterial::Masonry, false), Ok(Some(1.5)));
    assert_eq!(limit(StrengthenedMaterial::Masonry, true), Ok(None));
    // On concrete §5 has no exception.
    assert_eq!(limit(StrengthenedMaterial::Concrete, true), Ok(Some(1.5)));
    // α·σlim,conv is held to σu: 1.5·1600 to 2233 MPa.
    let strong = system(200.0e9, 0.05e-3, 1600.0e6, FibreExposure::Internal);
    close(frcm_debonding_strain(&strong, 1.5, &Ntc2018).expect("strain"), 0.9 * 2233.0e6 / (1.5 * 200.0e9), 1.0e-12);
    let refused = frcm_debonding_strain(&strong, 2.0, &Ntc2018);
    assert!(matches!(&refused, Err(AnalysisError::Norm { refusal }) if refusal.contains("amplification")), "{refused:?}");
}
