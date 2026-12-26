// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The shape of a section, recovered from the project's data, against textbook formulas.
mod common;

#[path = "common/material.rs"]
mod material;

use bimopen_structure::{
    AnalysisModel, MaterialData, MaterialKind, ProfileData, ProfileKind, Section, SectionShape, Settings, Support, UnverifiedReason, VerificationKind,
    custom_section, solve, verify,
};
use bimopen_structure_norm_ntc2018::Ntc2018;
use bimopen_structure_norm_sample::SampleCode;
use common::{close, member, node};

const STEEL: f64 = 235.0e6;

fn shape(kind: ProfileKind, height: f64, width: f64, flange: f64, web: f64) -> SectionShape {
    let mut model = AnalysisModel::default();
    let profile = ProfileData { kind, dimensions: [height, width, flange, web], ..Default::default() };
    model.sections.push(profile.calculate("section").expect("dimensions"));
    model.project.profile_data.insert(0, profile);
    SectionShape::of(&model, 0).expect("a section made from its own profile has its shape")
}

#[test]
fn moduli_follow_the_textbook_formulas() {
    let (h, b, tf, tw) = (0.30_f64, 0.15_f64, 0.0107_f64, 0.0071_f64);
    let hw = h - 2.0 * tf;
    let plastic = shape(ProfileKind::I, h, b, tf, tw).moduli().plastic.expect("symmetric");
    close(plastic[0], b * tf * (h - tf) + tw * hw.powi(2) / 4.0, 1.0e-9);
    close(plastic[1], tf * b.powi(2) / 2.0 + hw * tw.powi(2) / 4.0, 1.0e-9);
    let channel = shape(ProfileKind::Channel, h, b, tf, tw).moduli();
    close(channel.plastic.expect("symmetric")[0], b * tf * (h - tf) + tw * hw.powi(2) / 4.0, 1.0e-9);
    let tube = shape(ProfileKind::RectangularTube, 0.20, 0.10, 0.006, 0.006).moduli();
    close(tube.plastic.expect("symmetric")[0], (0.10 * 0.20_f64.powi(2) - 0.088 * 0.188_f64.powi(2)) / 4.0, 1.0e-9);
    close(tube.elastic[0], (0.10 * 0.20_f64.powi(3) - 0.088 * 0.188_f64.powi(3)) / 12.0 / 0.10, 1.0e-9);
    // (D³ − d³)/6 within the 144 sides of the outline.
    let pipe = shape(ProfileKind::CircularTube, 0.20, 0.20, 0.006, 0.006).moduli();
    close(pipe.plastic.expect("symmetric")[0], (0.20_f64.powi(3) - 0.188_f64.powi(3)) / 6.0, 2.0e-3);
    let bar = shape(ProfileKind::Rectangle, 0.50, 0.30, 0.01, 0.01).moduli();
    close(bar.plastic.expect("symmetric")[0], 0.30 * 0.50_f64.powi(2) / 4.0, 1.0e-9);
    close(bar.elastic[1], 0.50 * 0.30_f64.powi(2) / 6.0, 1.0e-9);
    assert!(shape(ProfileKind::Angle, 0.10, 0.10, 0.01, 0.01).moduli().plastic.is_none());
}

#[test]
fn an_equal_angle_has_its_weak_axis_at_forty_five_degrees() {
    let angle = shape(ProfileKind::Angle, 0.10, 0.10, 0.01, 0.01);
    close(angle.iy, angle.iz, 1.0e-12);
    close(angle.minimum_inertia(), angle.iy - angle.iyz.abs(), 1.0e-12);
    assert!(angle.iyz < 0.0, "the legs lie in the second and fourth quadrants from the centroid");
}

#[test]
fn shear_stresses_of_solid_sections_are_the_classical_ones() {
    let bar = shape(ProfileKind::Rectangle, 0.50, 0.30, 0.01, 0.01);
    close(bar.unit_shear_stress(1), 1.5 / 0.15, 1.0e-3);
    let round = shape(ProfileKind::Circle, 0.20, 0.20, 0.01, 0.01);
    close(round.unit_shear_stress(1), 4.0 / 3.0 / (std::f64::consts::PI * 0.01), 3.0e-3);
}

#[test]
fn a_rolled_profile_with_its_fillets_keeps_its_catalogue_inertia() {
    // IPE 300 as standardised (EN 10365): A = 53.81 cm², Iy = 8356 cm⁴, Iz = 603.8 cm⁴, Wel,y = 557.1 cm³.
    let mut model = AnalysisModel::default();
    model.sections.push(Section { name: "IPE 300".into(), area: 53.81e-4, iy: 8356.0e-8, iz: 603.8e-8, it: 20.12e-8, ..Default::default() });
    model.project.profile_data.insert(0, ProfileData { kind: ProfileKind::I, dimensions: [0.30, 0.15, 0.0107, 0.0071], ..Default::default() });
    let shape = SectionShape::of(&model, 0).expect("the fillets are within the tolerance");
    close(shape.moduli().elastic[0], 557.1e-6, 1.0e-3);
}

#[test]
fn a_tube_with_equal_wall_areas_keeps_its_two_shear_areas_apart() {
    // 200 wide, 100 high, walls 5 and 10 mm: A = 2·200·5 + 2·90·10 = 3800 mm²; A·b/(b+h) = 2533 and
    // A·h/(b+h) = 1267 mm² (NTC 2018 [4.2.22]), the first limited by its walls, 2·200·5 = 2000.
    let areas = shape(ProfileKind::RectangularTube, 0.100, 0.200, 0.005, 0.010).shear_areas(&Ntc2018).expect("covered").expect("tube");
    close(areas[0], 2.0e-3, 1.0e-12);
    close(areas[1], 3.8e-3 / 3.0, 1.0e-12);
}

#[test]
fn classes_follow_the_tables_of_the_standard() {
    let beam = shape(ProfileKind::I, 0.30, 0.15, 0.0107, 0.0071);
    // Web 278.6/7.1 = 39.2: ≤ 72 in bending, between 38 and 42 in pure compression.
    assert_eq!(beam.steel_class(0.0, 50.0e3, 0.0, STEEL, &Ntc2018).expect("class"), Some(1));
    assert_eq!(beam.steel_class(200.0e3, 0.0, 0.0, STEEL, &Ntc2018).expect("class"), Some(3));
    assert_eq!(beam.steel_class(-200.0e3, 0.0, 0.0, STEEL, &Ntc2018).expect("class"), Some(1), "nothing is compressed");
    // N = 200 kN with bending: α = 0.5(1 + 200/(278.6·7.1·0.235)) = 0.715 and 396/(13α − 1) = 47.7.
    assert_eq!(beam.steel_class(200.0e3, 50.0e3, 0.0, STEEL, &Ntc2018).expect("class"), Some(1));
    // Web 1000/8 = 125 over the 124 of pure bending.
    assert_eq!(shape(ProfileKind::I, 1.04, 0.30, 0.020, 0.008).steel_class(0.0, 1.0e5, 0.0, STEEL, &Ntc2018).expect("class"), Some(4));
    // d/t = 54.75, between 50 and 70.
    assert_eq!(shape(ProfileKind::CircularTube, 0.219, 0.219, 0.004, 0.004).steel_class(1.0e4, 0.0, 0.0, STEEL, &Ntc2018).expect("class"), Some(2));
    // Walls 190/5 = 38 and 90/5 = 18 in compression.
    assert_eq!(shape(ProfileKind::RectangularTube, 0.20, 0.10, 0.005, 0.005).steel_class(1.0e4, 0.0, 0.0, STEEL, &Ntc2018).expect("class"), Some(2));
    // h/t = 10 ≤ 15 and (b + h)/2t = 10 ≤ 11.5; then L 100×6: 16.7 > 15.
    assert_eq!(shape(ProfileKind::Angle, 0.10, 0.10, 0.010, 0.010).steel_class(1.0e4, 0.0, 0.0, STEEL, &Ntc2018).expect("class"), Some(3));
    assert_eq!(shape(ProfileKind::Angle, 0.10, 0.10, 0.006, 0.006).steel_class(1.0e4, 0.0, 0.0, STEEL, &Ntc2018).expect("class"), Some(4));
}

#[test]
fn a_drawn_polygon_has_the_axes_of_the_other_sections() {
    let mut model = AnalysisModel::default();
    let index = custom_section(&mut model, "drawn", &[[0.0, 0.0], [0.30, 0.0], [0.30, 0.50], [0.0, 0.50]], 16).expect("section");
    let (drawn, plain) = (&model.sections[index], Section::rectangular("plain", 0.30, 0.50));
    close(drawn.iy, plain.iy, 1.0e-9);
    close(drawn.iz, plain.iz, 1.0e-9);
}

#[test]
fn a_section_without_a_known_shape_is_not_verified() {
    let mut model = AnalysisModel::default();
    let plain = Section { name: "numbers only".into(), area: 53.81e-4, iy: 8356.0e-8, iz: 603.8e-8, it: 20.12e-8, ..Default::default() };
    model.sections.push(plain);
    node(&mut model, [0.0, 0.0, 0.0], Support::FIXED);
    node(&mut model, [2.0, 0.0, 0.0], Support::FREE);
    member(&mut model, 0, 1, 0);
    let settings = Settings::default();
    for (kind, check) in [(MaterialKind::Steel, VerificationKind::SteelElastic), (MaterialKind::Timber, VerificationKind::TimberCombined)] {
        model.project.material_data.insert(0, MaterialData { kind, ..material::data() });
        let report = verify(&model, &solve(&model, &settings).expect("solution"), &settings, &Ntc2018).expect("report");
        assert!(report.entries.iter().all(|entry| entry.kind != check));
        assert!(report.not_verified.iter().any(|item| item.member == Some(0) && item.kind == check && item.reason == UnverifiedReason::UnknownShape));
        assert!(!report.satisfied());
    }
}

/// Shear areas of the deflection, As = I²/∮(S²/t)ds with S the first moment met along the middle line.
#[test]
fn the_shear_areas_of_the_deflection_follow_the_shape() {
    let areas = |kind: ProfileKind, height: f64, width: f64, flange: f64, web: f64| {
        let shape = shape(kind, height, width, flange, web);
        let areas = shape.deflection_shear_areas().expect("areas");
        areas.map(|value| value / shape.area)
    };
    let [across, upright] = areas(ProfileKind::Rectangle, 0.50, 0.30, 0.1, 0.1);
    close(across, 5.0 / 6.0, 1.0e-12);
    close(upright, 5.0 / 6.0, 1.0e-12);
    close(areas(ProfileKind::Circle, 0.40, 0.40, 0.1, 0.1)[1], 0.9, 1.0e-12);
    // A thin square box, side 1 and wall t: I = 2t/3 and ∮S²/t = 4t/15, As = 5/3·t of an area 4t.
    close(areas(ProfileKind::RectangularTube, 1.0, 1.0, 1.0e-4, 1.0e-4)[1], 5.0 / 12.0, 1.0e-3);
    // A thin round tube works by half.
    close(areas(ProfileKind::CircularTube, 1.0, 1.0, 1.0e-4, 1.0e-4)[0], 0.5, 1.0e-3);
    // A thin I with flanges as wide as it is high, all of wall t: upright I = 7t/12, ∮S²/t = 1/24 + 41/120 = 23/60 t,
    // As = 245/276·t; across, two rectangles, 5/3·t. The area is 3t.
    let [across, upright] = areas(ProfileKind::I, 1.0, 1.0, 1.0e-4, 1.0e-4);
    close(upright, 245.0 / 276.0 / 3.0, 1.0e-3);
    close(across, 5.0 / 9.0, 1.0e-3);
    // A shape without a formula says so.
    assert!(shape(ProfileKind::Angle, 0.10, 0.10, 0.01, 0.01).deflection_shear_areas().is_none());
}

/// 150×1 mm at 100 MPa: 40·ε² = 160 for the reference steel of the sample, 400 MPa; 235 MPa would give 94, 141 and 188.
#[test]
fn the_class_of_a_tube_goes_by_the_reference_steel_of_the_code() {
    let tube = shape(ProfileKind::CircularTube, 0.150, 0.150, 0.001, 0.001);
    assert_eq!(tube.steel_class(1.0e4, 0.0, 0.0, 100.0e6, &SampleCode), Ok(Some(1)));
}
