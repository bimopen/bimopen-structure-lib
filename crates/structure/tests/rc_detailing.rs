// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Expected values by hand from NTC 2018 §4.1.6 and §7.4.6.
use bimopen_structure::{
    PolygonBar, RcDuctilityClass, check_rc_beam_detailing, check_rc_column_detailing, check_rc_wall_detailing, rc_confinement_mechanical_ratio,
    rc_greatest_bar_spacing,
};
use bimopen_structure_norm_api::{
    ConcreteMemberRules, DetailingRules, RcBars, RcBeamDetailingInput, RcBeamJoint, RcColumnDetailingInput, RcDetailCheck, RcDetailRule as Rule, RcSeismicZone,
    RcStirrups, RcWallDetailingInput,
};
use bimopen_structure_norm_ntc2018::Ntc2018;

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() <= 1.0e-4 * expected.abs(), "{actual} instead of {expected}");
}

fn of(checks: &[RcDetailCheck], rule: Rule) -> RcDetailCheck {
    let found: Vec<_> = checks.iter().filter(|check| check.rule == rule).collect();
    assert_eq!(found.len(), 1, "{rule:?} must be checked once");
    found[0].clone()
}

fn failed(checks: &[RcDetailCheck]) -> Vec<Rule> {
    checks.iter().filter(|check| !check.satisfied).map(|check| check.rule).collect()
}

/// 300×500, d = 450 mm, C25/30 (fctm 2.56 MPa), B450C, 3Φ16 below and 2Φ16 above, Φ8/150 with two legs.
fn beam(seismic: Option<RcSeismicZone>) -> RcBeamDetailingInput {
    RcBeamDetailingInput {
        width: 0.30,
        height: 0.50,
        tension_width: 0.30,
        effective_depth: 0.45,
        concrete_area: 0.15,
        concrete_tensile_strength: 2.56e6,
        steel_yield_strength: 450.0e6,
        top: vec![RcBars { count: 2, diameter: 0.016 }],
        bottom: vec![RcBars { count: 3, diameter: 0.016 }],
        top_in_tension: false,
        compression_bars_counted: true,
        stirrups: RcStirrups { area: 100.53e-6, spacing: 0.15, diameter: 0.008 },
        seismic,
        steel_design_strength: 391.3e6,
        flat: false,
        joint: None,
        first_stirrup: None,
    }
}

fn high_zone() -> Option<RcSeismicZone> {
    Some(RcSeismicZone { ductility_class: RcDuctilityClass::High.id(), dissipative_zone: true })
}
fn medium_zone() -> Option<RcSeismicZone> {
    Some(RcSeismicZone { ductility_class: RcDuctilityClass::Medium.id(), dissipative_zone: true })
}
fn medium_span() -> Option<RcSeismicZone> {
    Some(RcSeismicZone { ductility_class: RcDuctilityClass::Medium.id(), dissipative_zone: false })
}

#[test]
fn beam_under_gravity_follows_chapter_four_alone() {
    let checks = check_rc_beam_detailing(&beam(None), &Ntc2018).expect("beam");
    assert_eq!(checks.len(), 6);
    assert!(failed(&checks).is_empty());
    // 0.26·2.56/450 = 0.0014791 > 0.0013; ·300·450 = 199.68 mm². 3Φ16 = 603.19 mm².
    let minimum = of(&checks, Rule::BeamTensionMinimum);
    close(minimum.limit, 199.68e-6);
    close(minimum.provided, 603.19e-6);
    close(minimum.utilization, 0.33104);
    // 0.04·300·500 = 6000 mm².
    close(of(&checks, Rule::BeamTensionMaximum).limit, 6000.0e-6);
    // 1.5·300 = 450 mm²/m against 100.53/0.15 = 670.2 mm²/m.
    close(of(&checks, Rule::BeamStirrupArea).limit, 450.0e-6);
    close(of(&checks, Rule::BeamStirrupArea).provided, 670.2e-6);
    // min(1/3 m, 0.8·450 = 360 mm) = 333.3 mm.
    close(of(&checks, Rule::BeamStirrupSpacing).limit, 0.33333);
    // 15·16 = 240 mm.
    close(of(&checks, Rule::BeamCompressedBarTies).limit, 0.240);
}

#[test]
fn low_strength_concrete_falls_back_on_the_fixed_ratio() {
    // C12/15: fctm = 1.57 MPa, 0.26·1.57/450 = 0.000907 < 0.0013: 0.0013·300·450 = 175.5 mm².
    let input = RcBeamDetailingInput { concrete_tensile_strength: 1.57e6, bottom: vec![RcBars { count: 2, diameter: 0.010 }], ..beam(None) };
    let minimum = of(&check_rc_beam_detailing(&input, &Ntc2018).expect("beam"), Rule::BeamTensionMinimum);
    close(minimum.limit, 175.5e-6);
    // 2Φ10 = 157.08 mm².
    close(minimum.utilization, 175.5 / 157.08);
    assert!(!minimum.satisfied);
}

#[test]
fn beam_without_stirrups_or_bars_fails_and_does_not_error() {
    let input = RcBeamDetailingInput { stirrups: RcStirrups::default(), bottom: Vec::new(), ..beam(None) };
    let checks = check_rc_beam_detailing(&input, &Ntc2018).expect("beam");
    assert_eq!(failed(&checks), [Rule::BeamTensionMinimum, Rule::BeamStirrupArea, Rule::BeamStirrupSpacing, Rule::BeamCompressedBarTies]);
    assert!(of(&checks, Rule::BeamStirrupSpacing).utilization.is_infinite());
    assert!(check_rc_beam_detailing(&RcBeamDetailingInput { width: f64::NAN, ..beam(None) }, &Ntc2018).is_err());
}

#[test]
fn hogging_moment_exchanges_the_two_faces() {
    let input = RcBeamDetailingInput { top_in_tension: true, ..beam(None) };
    close(of(&check_rc_beam_detailing(&input, &Ntc2018).expect("beam"), Rule::BeamTensionMinimum).provided, 402.12e-6);
}

#[test]
fn dissipative_beam_limits_depend_on_the_class() {
    let high = check_rc_beam_detailing(&beam(high_zone()), &Ntc2018).expect("beam");
    // ρ = 603.19/150000 = 0.0040212; 1.4/450 = 0.0031111; ρcomp = 402.12/150000 = 0.0026808, + 3.5/450 = 0.0104586.
    close(of(&high, Rule::SeismicBeamTensionMinimum).limit, 0.003_111_1);
    close(of(&high, Rule::SeismicBeamTensionMaximum).limit, 0.010_458_6);
    close(of(&high, Rule::SeismicBeamCompressionMinimum).limit, 0.002_010_6);
    // CD"A": min(112.5; 175; 6·16 = 96; 24·8 = 192) = 96 mm. CD"B": min(112.5; 225; 128; 192) = 112.5 mm.
    close(of(&high, Rule::SeismicBeamStirrupSpacing).limit, 0.096);
    assert_eq!(failed(&high), [Rule::SeismicBeamStirrupSpacing]);
    let medium = check_rc_beam_detailing(&beam(medium_zone()), &Ntc2018).expect("beam");
    close(of(&medium, Rule::SeismicBeamStirrupSpacing).limit, 0.1125);
    // Outside the dissipative zone ρcomp needs a quarter of ρ and the stirrups follow §4.1.6 only.
    let span = check_rc_beam_detailing(&beam(medium_span()), &Ntc2018).expect("beam");
    close(of(&span, Rule::SeismicBeamCompressionMinimum).limit, 0.001_005_3);
    assert!(span.iter().all(|check| check.rule != Rule::SeismicBeamStirrupSpacing));
    assert!(failed(&span).is_empty());
}

#[test]
fn seismic_beam_geometry_and_through_bars() {
    // 180 wide, 800 deep: b/h = 0.225; 4Φ12 count as no bar of 14 mm.
    let input = RcBeamDetailingInput {
        width: 0.18,
        height: 0.80,
        tension_width: 0.18,
        effective_depth: 0.75,
        concrete_area: 0.144,
        top: vec![RcBars { count: 4, diameter: 0.012 }],
        ..beam(medium_span())
    };
    let checks = check_rc_beam_detailing(&input, &Ntc2018).expect("beam");
    assert_eq!(failed(&checks), [Rule::SeismicBeamWidth, Rule::SeismicBeamWidthRatio, Rule::SeismicBeamTopBars]);
    let edge = RcBeamDetailingInput { top: vec![RcBars { count: 1, diameter: 0.014 }, RcBars { count: 1, diameter: 0.020 }], ..beam(medium_span()) };
    assert!(of(&check_rc_beam_detailing(&edge, &Ntc2018).expect("beam"), Rule::SeismicBeamTopBars).satisfied);
}

/// 300×300 with 8Φ16, fyd 391.3 MPa, Φ8/150.
fn column(axial_compression: f64, seismic: Option<RcSeismicZone>) -> RcColumnDetailingInput {
    RcColumnDetailingInput {
        least_side: 0.30,
        concrete_area: 0.09,
        axial_compression,
        longitudinal_design_strength: 391.3e6,
        stirrup_design_strength: 391.3e6,
        bars: vec![RcBars { count: 8, diameter: 0.016 }],
        bar_spacing: 0.108,
        tied_bar_spacing: Some(0.108),
        confinement_ratio: Some(0.10),
        stirrups: RcStirrups { area: 100.53e-6, spacing: 0.15, diameter: 0.008 },
        seismic,
        primary: true,
        base_zone: false,
    }
}

#[test]
fn column_minimum_takes_the_greater_of_axial_force_and_area() {
    // 0.10·1.5e6/391.3 = 383.34 mm² > 0.003·90000 = 270 mm².
    let checks = check_rc_column_detailing(&column(1.5e6, None), &Ntc2018).expect("column");
    close(of(&checks, Rule::ColumnMinimum).limit, 383.34e-6);
    close(of(&checks, Rule::ColumnMinimum).provided, 1608.5e-6);
    close(of(&checks, Rule::ColumnMaximum).limit, 3600.0e-6);
    // min(12·16 = 192; 250) mm.
    close(of(&checks, Rule::ColumnStirrupSpacing).limit, 0.192);
    close(of(&checks, Rule::ColumnStirrupDiameter).limit, 0.006);
    assert_eq!(checks.len(), 6);
    assert!(failed(&checks).is_empty());
    let tension = check_rc_column_detailing(&column(-1.0e6, None), &Ntc2018).expect("column");
    close(of(&tension, Rule::ColumnMinimum).limit, 270.0e-6);
}

#[test]
fn column_stirrups_follow_the_thinnest_and_the_thickest_bar() {
    let bars = vec![RcBars { count: 4, diameter: 0.028 }, RcBars { count: 4, diameter: 0.010 }];
    let input = RcColumnDetailingInput { bars, stirrups: RcStirrups { area: 56.55e-6, spacing: 0.15, diameter: 0.006 }, ..column(1.0e6, None) };
    let checks = check_rc_column_detailing(&input, &Ntc2018).expect("column");
    close(of(&checks, Rule::ColumnStirrupSpacing).limit, 0.120);
    close(of(&checks, Rule::ColumnStirrupDiameter).limit, 0.007);
    assert_eq!(failed(&checks), [Rule::ColumnBarDiameter, Rule::ColumnStirrupSpacing, Rule::ColumnStirrupDiameter]);
}

#[test]
fn dissipative_column_limits_depend_on_the_class() {
    let high = check_rc_column_detailing(&column(1.0e6, high_zone()), &Ntc2018).expect("column");
    // CD"A": min(300/3; 125; 6·16) = 96 mm; Φst ≥ max(6; 0.4·16) = 6.4 mm; tied bars within 150 mm.
    close(of(&high, Rule::SeismicColumnStirrupSpacing).limit, 0.096);
    close(of(&high, Rule::SeismicColumnStirrupDiameter).limit, 0.0064);
    close(of(&high, Rule::SeismicColumnTiedBarSpacing).limit, 0.15);
    // ρ = 1608.5/90000 = 1.787%.
    close(of(&high, Rule::SeismicColumnMinimum).utilization, 0.01 / 0.017_872);
    assert_eq!(failed(&high), [Rule::SeismicColumnStirrupSpacing]);
    // CD"B": min(300/2; 175; 8·16 = 128) = 128 mm; Φst ≥ 6 mm; 200 mm.
    let medium = check_rc_column_detailing(&column(1.0e6, medium_zone()), &Ntc2018).expect("column");
    close(of(&medium, Rule::SeismicColumnStirrupSpacing).limit, 0.128);
    close(of(&medium, Rule::SeismicColumnStirrupDiameter).limit, 0.006);
    // The root of fyd,l/fyd,st: weaker stirrups at 220 MPa give 0.4·16·√(391.3/220) = 8.535 mm.
    let weak = RcColumnDetailingInput { stirrup_design_strength: 220.0e6, ..column(1.0e6, high_zone()) };
    close(of(&check_rc_column_detailing(&weak, &Ntc2018).expect("column"), Rule::SeismicColumnStirrupDiameter).limit, 0.008_535_4);
}

#[test]
fn data_missing_in_a_dissipative_column_are_declared() {
    let input = RcColumnDetailingInput { tied_bar_spacing: None, confinement_ratio: None, ..column(1.0e6, medium_zone()) };
    assert_eq!(Ntc2018.column_detailing_missing(&input).expect("covered"), [Rule::SeismicColumnTiedBarSpacing, Rule::SeismicColumnConfinement]);
    let given = check_rc_column_detailing(&input, &Ntc2018).expect("column");
    assert!(given.iter().all(|check| !matches!(check.rule, Rule::SeismicColumnTiedBarSpacing | Rule::SeismicColumnConfinement)));
    assert!(Ntc2018.column_detailing_missing(&column(1.0e6, medium_zone())).expect("covered").is_empty());
    assert!(Ntc2018.column_detailing_missing(&RcColumnDetailingInput { seismic: None, ..input }).expect("covered").is_empty());
}

#[test]
fn wall_minimum_reinforcement_and_thickness() {
    // 200 mm, two faces Φ8/200: 2·50.265/(200·200) = 0.25133%.
    let input = RcWallDetailingInput {
        thickness: 0.20,
        storey_clear_height: 3.0,
        inclined_coupling_bars: false,
        compressed_beyond_two_per_mille: false,
        vertical_diameter: 0.008,
        vertical_spacing: 0.20,
        horizontal_diameter: 0.008,
        horizontal_spacing: 0.20,
        faces: 2,
        ties_per_square_metre: 9.0,
    };
    let checks = check_rc_wall_detailing(&input, &Ntc2018).expect("wall");
    close(of(&checks, Rule::SeismicWallVerticalMinimum).provided, 0.002_513_3);
    close(of(&checks, Rule::SeismicWallThickness).limit, 0.15);
    close(of(&checks, Rule::SeismicWallBarDiameter).limit, 0.020);
    assert!(failed(&checks).is_empty());
    // 5 m clear: 5/20 = 25 cm; 0.5% where the concrete passes 0.2%; one face halves both ratios to 0.12566%.
    let poor = RcWallDetailingInput { storey_clear_height: 5.0, compressed_beyond_two_per_mille: true, faces: 1, ties_per_square_metre: 4.0, ..input };
    let checks = check_rc_wall_detailing(&poor, &Ntc2018).expect("wall");
    close(of(&checks, Rule::SeismicWallThickness).limit, 0.25);
    close(of(&checks, Rule::SeismicWallVerticalMinimum).utilization, 0.005 / 0.001_256_6);
    assert_eq!(
        failed(&checks),
        [Rule::SeismicWallThickness, Rule::SeismicWallVerticalMinimum, Rule::SeismicWallHorizontalMinimum, Rule::SeismicWallFaces, Rule::SeismicWallTies]
    );
}

#[test]
fn dissipative_lengths() {
    close(Ntc2018.dissipative_beam_length(0.50, &RcDuctilityClass::High.id()).expect("covered"), 0.75);
    close(Ntc2018.dissipative_beam_length(0.50, &RcDuctilityClass::Medium.id()).expect("covered"), 0.50);
    // max(300; 3000/6 = 500; 450) mm; 1.2 m < 3·0.5 m: the whole column.
    close(Ntc2018.dissipative_column_length(0.30, 3.0).expect("covered"), 0.50);
    close(Ntc2018.dissipative_column_length(0.30, 2.4).expect("covered"), 0.45);
    close(Ntc2018.dissipative_column_length(0.50, 1.2).expect("covered"), 1.2);
}

#[test]
fn confinement_of_a_square_core() {
    // Core 240×240, two Φ8 legs each way every 100 mm: 50.265·4·240/(240²·100) = 0.0083776; ·391.3/14.17 = 0.23134.
    close(rc_confinement_mechanical_ratio([0.24, 0.24], [2, 2], 50.265e-6, 0.10, 391.3e6, 14.17e6), 0.231_34);
    // Eight tied bars 108 mm apart: αn = 1 − 8·108²/(6·240²) = 0.73; αs = (1 − 100/480)² = 0.626736.
    close(Ntc2018.confined_share([0.24, 0.24], &[0.108; 8], 0.10).expect("covered"), 0.457_517);
    // Round core 400 mm: (1 − 100/800)² = 0.765625 with hoops, 0.875 with a spiral.
    close(Ntc2018.round_confined_share(0.40, 0.10, false).expect("covered"), 0.765_625);
    close(Ntc2018.round_confined_share(0.40, 0.10, true).expect("covered"), 0.875);
}

#[test]
fn greatest_spacing_runs_along_the_perimeter() {
    let bar = |x: f64, y: f64| PolygonBar { x, y, area: 1.0e-4 };
    // Three bars above and below, none on the sides 0.40 m high.
    let mut bars: Vec<_> = [-0.1, 0.0, 0.1].into_iter().flat_map(|x| [bar(x, -0.2), bar(x, 0.2)]).collect();
    close(rc_greatest_bar_spacing(&bars).expect("cage"), 0.40);
    // Side bars at mid-height halve it; one in the middle of the core changes nothing.
    bars.extend([bar(-0.1, 0.0), bar(0.1, 0.0), bar(0.0, 0.05)]);
    close(rc_greatest_bar_spacing(&bars).expect("cage"), 0.20);
    assert!(rc_greatest_bar_spacing(&[bar(0.0, 0.0), bar(0.1, 0.0), bar(0.2, 0.0)]).is_none());
}

#[test]
fn beam_at_a_column() {
    // fctm 2.56, fyd 391.3, νd 0.2, ρcomp/ρ = 402.12/603.19 = 0.666667, column 300 wide and 400 deep.
    // CD"B" inside: 400·0.0569179/(1 + 0.75·2/3·0.666667 = 1.333333) = 17.0754 mm, enough for Φ16; outside 22.767 mm.
    let joint = RcBeamJoint { column_width: 0.30, column_depth: 0.40, normalized_axial: 0.2, interior: true };
    let input = RcBeamDetailingInput { joint: Some(joint), first_stirrup: Some(0.05), ..beam(medium_zone()) };
    let checks = check_rc_beam_detailing(&input, &Ntc2018).expect("beam");
    close(of(&checks, Rule::SeismicBeamJointBars).limit, 0.017_075_4);
    close(of(&checks, Rule::SeismicBeamJointBars).provided, 0.016);
    assert!(of(&checks, Rule::SeismicBeamJointBars).satisfied && of(&checks, Rule::SeismicBeamFirstStirrup).satisfied);
    assert!(checks.iter().all(|check| check.rule != Rule::SeismicFlatBeamWidth));
    assert!(Ntc2018.beam_detailing_missing(&input).expect("covered").is_empty());
    let outside = RcBeamDetailingInput { joint: Some(RcBeamJoint { interior: false, ..joint }), first_stirrup: Some(0.06), ..input.clone() };
    let checks = check_rc_beam_detailing(&outside, &Ntc2018).expect("beam");
    close(of(&checks, Rule::SeismicBeamJointBars).limit, 0.022_767);
    close(of(&checks, Rule::SeismicBeamFirstStirrup).utilization, 1.2);
    // CD"A" inside: 22.767/1.2/(1 + 0.75·0.666667 = 1.5) = 12.648 mm: Φ16 slips.
    let high = RcBeamDetailingInput { seismic: high_zone(), ..input };
    assert!(!of(&check_rc_beam_detailing(&high, &Ntc2018).expect("beam"), Rule::SeismicBeamJointBars).satisfied);
}

#[test]
fn flat_beam_stays_near_the_column() {
    let flat = |column_width| RcBeamDetailingInput {
        width: 0.80,
        height: 0.25,
        tension_width: 0.80,
        effective_depth: 0.21,
        concrete_area: 0.20,
        flat: true,
        joint: Some(RcBeamJoint { column_width, column_depth: 0.40, normalized_axial: 0.2, interior: true }),
        ..beam(medium_span())
    };
    let limit = |column_width| of(&check_rc_beam_detailing(&flat(column_width), &Ntc2018).expect("beam"), Rule::SeismicFlatBeamWidth);
    // bc 0.60: min(0.60 + 0.25; 1.20) = 0.85 m. bc 0.20: min(0.45; 0.40) = 0.40 m.
    close(limit(0.60).limit, 0.85);
    assert!(limit(0.60).satisfied);
    close(limit(0.20).limit, 0.40);
    close(limit(0.20).utilization, 2.0);
}

#[test]
fn data_missing_in_a_dissipative_beam_are_declared() {
    let flat = RcBeamDetailingInput { flat: true, ..beam(medium_zone()) };
    assert_eq!(
        Ntc2018.beam_detailing_missing(&flat).expect("covered"),
        [Rule::SeismicFlatBeamWidth, Rule::SeismicBeamJointBars, Rule::SeismicBeamFirstStirrup]
    );
    assert_eq!(Ntc2018.beam_detailing_missing(&beam(medium_zone())).expect("covered"), [Rule::SeismicBeamJointBars, Rule::SeismicBeamFirstStirrup]);
    assert!(Ntc2018.beam_detailing_missing(&beam(medium_span())).expect("covered").is_empty());
    assert!(Ntc2018.beam_detailing_missing(&RcBeamDetailingInput { flat: true, ..beam(None) }).expect("covered").is_empty());
}

#[test]
fn least_confinement_depends_on_the_place_of_the_column() {
    let ratio = |primary, base_zone, seismic| {
        let input = RcColumnDetailingInput { primary, base_zone, ..column(1.0e6, seismic) };
        let checks = check_rc_column_detailing(&input, &Ntc2018).expect("column");
        checks.into_iter().find(|check| check.rule == Rule::SeismicColumnConfinement).map(|check| check.limit)
    };
    // 0.12 at the base in CD"A" only; 0.08 at the ends of every other primary column; nothing for secondary ones.
    assert_eq!(ratio(true, true, high_zone()), Some(0.12));
    assert_eq!(ratio(true, false, high_zone()), Some(0.08));
    assert_eq!(ratio(true, true, medium_zone()), Some(0.08));
    assert_eq!(ratio(false, true, high_zone()), None);
    let secondary = RcColumnDetailingInput { primary: false, confinement_ratio: None, ..column(1.0e6, high_zone()) };
    assert!(Ntc2018.column_detailing_missing(&secondary).expect("covered").is_empty());
}
