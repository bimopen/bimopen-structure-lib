// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Pin-jointed structures: joints that spin without moving anything are no mechanism, and no mode.
mod common;

use bimopen_structure::{
    AnalysisModel, Material, MemberKind, ResponseSpectrum, Section, SeismicDirection, Settings, SpectrumPoint, StaticSeismicInput, Support, solve_modal,
    solve_response_spectrum, solve_static_seismic,
};
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{close, member, node};

const AREA: f64 = 0.01;
const TIP_MASS: f64 = 5000.0;

#[derive(Clone, Copy, Debug)]
enum Bars {
    Truss,
    /// Members with both ends hinged in bending: they keep their torsion and their polar mass.
    Hinged,
    HingedWithoutMass,
}

const KINDS: [Bars; 3] = [Bars::Truss, Bars::Hinged, Bars::HingedWithoutMass];

fn joints(points: &[[f64; 3]], supported: usize, bars: Bars) -> AnalysisModel {
    let mut model = AnalysisModel::default();
    let steel = Material::steel("Steel");
    let density = if matches!(bars, Bars::HingedWithoutMass) { 0.0 } else { steel.density };
    model.materials.push(Material { density, ..steel });
    model.sections.push(Section { name: "A".into(), area: AREA, iy: 1.0e-4, iz: 2.0e-4, it: 1.0e-4, ..Default::default() });
    for (index, point) in points.iter().enumerate() {
        node(&mut model, *point, if index < supported { Support::PINNED } else { Support::FREE });
    }
    model
}

fn bar(model: &mut AnalysisModel, start: usize, end: usize, bars: Bars) {
    let index = member(model, start, end, 0);
    match bars {
        Bars::Truss => model.members[index].kind = MemberKind::Truss,
        Bars::Hinged | Bars::HingedWithoutMass => model.members[index].releases = [[false, true, true]; 2],
    }
}

/// Three legs from a circle of radius 2 m to a joint 3 m above its centre.
fn tripod(bars: Bars) -> AnalysisModel {
    let side = 3.0_f64.sqrt();
    let mut model = joints(&[[2.0, 0.0, 0.0], [-1.0, side, 0.0], [-1.0, -side, 0.0], [0.0, 0.0, 3.0]], 3, bars);
    model.nodes[3].mass[..3].fill(TIP_MASS);
    for foot in 0..3 {
        bar(&mut model, foot, 3, bars);
    }
    model
}

/// ω² of the joint along X (as along Y) and along Z: K = EA/L·Σ n·nᵀ = EA/L·(3/2·(2/L)², 3·(3/L)²) with L = √13 m;
/// M = 5000 kg and a third of the mass of each leg.
fn squares(model: &AnalysisModel) -> [f64; 2] {
    let length = 13.0_f64.sqrt();
    let mass = TIP_MASS + model.materials[0].density * AREA * length;
    let axial = model.materials[0].elastic_modulus * AREA / length;
    [1.5 * 4.0 / 13.0, 3.0 * 9.0 / 13.0].map(|share| axial * share / mass)
}

fn spectrum() -> ResponseSpectrum {
    ResponseSpectrum { points: [0.001, 4.0].map(|period| SpectrumPoint { period, pseudo_acceleration: 2.0 }).to_vec(), damping_ratio: 0.05 }
}

#[test]
fn a_spatial_truss_has_its_modes_and_its_spectrum() {
    for bars in KINDS {
        let model = tripod(bars);
        let [sway, bounce] = squares(&model);
        let modes = solve_modal(&model, 3, &Settings::default()).unwrap_or_else(|error| panic!("{bars:?}: {error}")).modes;
        for (mode, expected) in modes.iter().zip([sway, sway, bounce]) {
            close(mode.angular_frequency.powi(2), expected, 1.0e-6);
        }
        let result = solve_response_spectrum(&model, 3, &spectrum(), 0.05, &Settings::default()).unwrap_or_else(|error| panic!("{bars:?}: {error}"));
        for (axis, square) in [sway, sway, bounce].into_iter().enumerate() {
            close(result.combined[axis][3][axis], 2.0 / square, 1.0e-6);
        }
        let input = StaticSeismicInput {
            case: 0,
            weight_case: 0,
            direction: SeismicDirection::X,
            period: None,
            characteristic_period: None,
            lambda: Some(1.0),
            spectrum: spectrum(),
        };
        let period = solve_static_seismic(&model, &input, &Ntc2018).unwrap_or_else(|error| panic!("{bars:?}: {error}")).period;
        close(period, 2.0 * std::f64::consts::PI / sway.sqrt(), 1.0e-6);
    }
}

/// A box of four columns, beams and roof hinged, a diagonal in each side and in the roof.
fn braced_box(bars: Bars) -> AnalysisModel {
    let corners = [[0.0, 0.0], [5.0, 0.0], [5.0, 4.0], [0.0, 4.0]];
    let points = [0.0, 3.0].iter().flat_map(|z| corners.map(|[x, y]| [x, y, *z])).collect::<Vec<_>>();
    let mut model = joints(&points, 4, bars);
    for corner in 0..4 {
        let next = (corner + 1) % 4;
        model.nodes[corner + 4].mass[..3].fill(TIP_MASS);
        bar(&mut model, corner, corner + 4, bars);
        bar(&mut model, corner + 4, next + 4, bars);
        bar(&mut model, corner, next + 4, Bars::Truss);
    }
    bar(&mut model, 4, 6, Bars::Truss);
    model
}

/// Hinged members and trusses move alike: the torsion of a member that only spins changes nothing.
#[test]
fn a_braced_frame_has_the_modes_of_its_truss() {
    let periods = |bars| {
        let model = braced_box(bars);
        let modes = solve_modal(&model, 6, &Settings::default()).unwrap_or_else(|error| panic!("{bars:?}: {error}")).modes;
        let result = solve_response_spectrum(&model, 6, &spectrum(), 0.05, &Settings::default()).unwrap_or_else(|error| panic!("{bars:?}: {error}"));
        assert!(result.combined[0][6][0] > 0.0);
        modes.iter().map(|mode| mode.period).collect::<Vec<_>>()
    };
    for (hinged, truss) in periods(Bars::Hinged).into_iter().zip(periods(Bars::Truss)) {
        close(hinged, truss, 1.0e-6);
    }
    assert!(periods(Bars::HingedWithoutMass).iter().all(|period| period.is_finite()));
}
