// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Biaxial bending with axial force on the outline of the section.
mod common;

#[path = "common/rc.rs"]
mod rc;

use bimopen_structure::{PolygonBar, PolygonRcSection, RcDemand, check_polygon_rc, check_polygon_rc_biaxial};
use common::close;

const BAR: f64 = 314.0e-6;

fn rectangle(width: f64, height: f64, cover: f64) -> PolygonRcSection {
    let (x, y) = (width / 2.0, height / 2.0);
    let corner = |sx: f64, sy: f64| PolygonBar { x: sx * (x - cover), y: sy * (y - cover), area: BAR };
    PolygonRcSection {
        outline: vec![[-x, -y], [x, -y], [x, y], [-x, y]],
        bars: vec![corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)],
    }
}

#[test]
fn one_moment_alone_gives_the_plane_domain() {
    let section = rectangle(0.30, 0.50, 0.04);
    let turned = rectangle(0.50, 0.30, 0.04);
    let materials = rc::materials();
    for axial in [-100.0e3, 0.0, 400.0e3, 1_500.0e3] {
        let demand = RcDemand { axial_compression: axial, moment: 80.0e3 };
        let about_x = check_polygon_rc(&section, &materials, demand).expect("plane").utilization;
        close(check_polygon_rc_biaxial(&section, &materials, axial, 80.0e3, 0.0).expect("x").utilization, about_x, 1.0e-3);
        close(check_polygon_rc_biaxial(&section, &materials, axial, -80.0e3, 0.0).expect("x").utilization, about_x, 1.0e-3);
        let about_y = check_polygon_rc(&turned, &materials, demand).expect("plane").utilization;
        close(check_polygon_rc_biaxial(&section, &materials, axial, 0.0, 80.0e3).expect("y").utilization, about_y, 1.0e-3);
    }
}

#[test]
fn a_square_bent_along_its_diagonal_matches_the_hand_integral() {
    // Square a = 0.40, a bar in each corner, neutral axis on the diagonal through the two middle bars, which
    // carry nothing. With x the depth from the corner, x = a/√2 = 0.2828 and the chord is 2x at the axis.
    let (a, cover) = (0.40_f64, 0.05_f64);
    let materials = rc::materials();
    let fcd = materials.concrete_design_strength;
    let half = a / 2.0_f64.sqrt();
    // u from the neutral axis, chord 2(half − u), strain 0.0035·u/half: parabola up to u1 = 4/7·half, then fcd.
    let steps = 200_000;
    let (mut force, mut moment) = (0.0, 0.0);
    for step in 0..steps {
        let u = half * (f64::from(step) + 0.5) / f64::from(steps);
        let strain: f64 = 0.0035 * u / half;
        let stress = if strain < 0.002 { fcd * (1.0 - (1.0 - strain / 0.002).powi(2)) } else { fcd };
        let slice = stress * 2.0 * (half - u) * half / f64::from(steps);
        force += slice;
        moment += slice * u;
    }
    // The two bars on the diagonal of bending, at ±(a/2 − c)·√2 = ±0.2121: strain 0.0026, beyond fyd/Es = 0.00196.
    let lever = (a / 2.0 - cover) * 2.0_f64.sqrt();
    moment += 2.0 * BAR * materials.steel_design_strength * lever;
    let component = moment / 2.0_f64.sqrt();
    let check = check_polygon_rc_biaxial(&rectangle(a, a, cover), &materials, force, component, component).expect("diagonal");
    close(check.utilization, 1.0, 1.0e-3);
}

#[test]
fn a_round_section_resists_alike_in_every_direction() {
    let count = 72;
    let outline = (0..count).map(|side| std::f64::consts::TAU * f64::from(side) / f64::from(count)).map(|angle| [0.25 * angle.cos(), 0.25 * angle.sin()]);
    let bars =
        (0..12).map(|bar| std::f64::consts::TAU * f64::from(bar) / 12.0).map(|angle| PolygonBar { x: 0.20 * angle.cos(), y: 0.20 * angle.sin(), area: BAR });
    let section = PolygonRcSection { outline: outline.collect(), bars: bars.collect() };
    let materials = rc::materials();
    let straight = check_polygon_rc_biaxial(&section, &materials, 800.0e3, 150.0e3, 0.0).expect("straight").utilization;
    for degrees in [30.0_f64, 47.0, 120.0, 200.0, 305.0] {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let inclined = check_polygon_rc_biaxial(&section, &materials, 800.0e3, 150.0e3 * cos, 150.0e3 * sin).expect("inclined").utilization;
        close(inclined, straight, 5.0e-3);
    }
}

#[test]
fn both_moments_ask_more_than_the_greater_one_alone() {
    let section = rectangle(0.30, 0.50, 0.04);
    let materials = rc::materials();
    let alone = check_polygon_rc_biaxial(&section, &materials, 500.0e3, 90.0e3, 0.0).expect("alone").utilization;
    let both = check_polygon_rc_biaxial(&section, &materials, 500.0e3, 90.0e3, 50.0e3).expect("both");
    assert!(both.utilization > 1.2 * alone, "{} against {alone}", both.utilization);
    close(both.capacity_moment_y / both.capacity_moment_x, 50.0 / 90.0, 1.0e-9);
}

#[test]
fn a_centred_force_is_measured_against_the_squash_load() {
    let section = rectangle(0.30, 0.50, 0.04);
    let materials = rc::materials();
    // All at ε = 0.002: 0.15·fcd + 4 bars at 0.002·200 GPa = 400 → fyd = 391.3 MPa.
    let squash = 0.15 * materials.concrete_design_strength + 4.0 * BAR * materials.steel_design_strength;
    close(check_polygon_rc_biaxial(&section, &materials, squash, 0.0, 0.0).expect("squash").utilization, 1.0, 1.0e-3);
    let tension = 4.0 * BAR * materials.steel_design_strength;
    close(check_polygon_rc_biaxial(&section, &materials, -tension, 0.0, 0.0).expect("tension").utilization, 1.0, 1.0e-3);
}

#[test]
fn a_centred_tension_on_unequal_steel_is_held_by_the_weaker_side_twice() {
    // Two bars above and four below at ±0.21 m, no moment: both sides pull alike, so N = 2·(2 bars)·fyd,
    // the lower steel at half its strength.
    let mut section = rectangle(0.30, 0.50, 0.04);
    section.bars[0].area = 2.0 * BAR;
    section.bars[1].area = 2.0 * BAR;
    let materials = rc::materials();
    let capacity = 4.0 * BAR * materials.steel_design_strength;
    close(check_polygon_rc_biaxial(&section, &materials, -capacity, 0.0, 0.0).expect("tension").utilization, 1.0, 1.0e-4);
    // Bars below only: whatever the smallest force, the check has an answer.
    section.bars.truncate(2);
    for (axial, moment) in [(-1.0e-9, 0.0), (0.0, -1.0e-9), (1.0e-9, 1.0e-9), (-1.0e-9, 1.0e-12), (2.8e-8, -2.1e-9)] {
        let check = check_polygon_rc_biaxial(&section, &materials, axial, moment, 0.0).expect("small force");
        assert!(check.satisfied && check.utilization >= 0.0, "{axial} {moment}: {}", check.utilization);
    }
}

#[test]
fn a_plane_demand_on_one_sided_steel_agrees_with_the_plane_domain_in_every_direction() {
    // A wall 0.20 × 2.00 with bars in its upper half only: its squash load is off its centroid.
    let mut section = rectangle(0.20, 2.00, 0.04);
    section.bars = [0.96, 0.64].into_iter().flat_map(|y| [-0.044, 0.044].map(|x| PolygonBar { x, y, area: 201.0e-6 })).collect();
    let materials = rc::materials();
    for (axial, moment) in [(78.5e3, 3.76e3), (78.5e3, -3.76e3), (5.0e6, 0.1e6), (5.0e6, 0.3e6), (-50.0e3, -20.0e3), (-50.0e3, -60.0e3), (0.0, -100.0e3)] {
        let plane = check_polygon_rc(&section, &materials, RcDemand { axial_compression: axial, moment }).expect("plane").utilization;
        close(check_polygon_rc_biaxial(&section, &materials, axial, moment, 0.0).expect("turned").utilization, plane, 2.0e-3);
        let skew = check_polygon_rc_biaxial(&section, &materials, axial, moment, 1.0e-3 * moment).expect("skew").utilization;
        close(skew, plane, 2.0e-2);
    }
}
