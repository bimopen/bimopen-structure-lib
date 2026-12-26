// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
mod common;

use bimopen_structure::geom::V3;
use bimopen_structure::{AnalysisModel, Material, Shell, Support, SurfaceLoad, shell_design_moments, solve};
use bimopen_structure_norm_ntc2018::Ntc2018;
use common::{close, node};

/// A 4 m strip simply supported at its ends, one metre wide, in eight squares of 0.5 × 1 m.
#[test]
fn a_sagging_slab_asks_for_its_bottom_steel() {
    let (span, load, cells) = (4.0, 5_000.0, 8);
    let mut model = AnalysisModel::default();
    model.load_cases[0].self_weight_factor = 0.0;
    model.materials.push(Material { poisson: 0.0, ..Material::concrete("Concrete") });
    for column in 0..=cells {
        let end = column == 0 || column == cells;
        for y in [0.0, 1.0] {
            let support = Support { ux: true, uy: true, uz: end, rx: true, rz: true, ..Support::FREE };
            node(&mut model, [span * column as f64 / cells as f64, y, 0.0], support);
        }
    }
    for cell in 0..cells {
        let nodes = vec![2 * cell, 2 * cell + 2, 2 * cell + 3, 2 * cell + 1];
        model.shells.push(Shell { name: format!("S{cell}"), nodes, material: 0, thickness: 0.2, foundation: None });
        model.surface_loads.push(SurfaceLoad { case: 0, shell: cell, pressure: load, direction: Some(V3::new(0.0, 0.0, -1.0)) });
    }
    let results = solve(&model, &Default::default()).expect("simply supported strip");
    for (cell, shell) in results.shells.iter().enumerate() {
        // The mean of q·x·(L − x)/2 between the two sides of the element.
        let (a, b) = (span * cell as f64 / cells as f64, span * (cell + 1) as f64 / cells as f64);
        let primitive = |x: f64| load * (span * x * x / 4.0 - x.powi(3) / 6.0);
        let moment = (primitive(b) - primitive(a)) / (b - a);
        assert!((shell.plate_moments[0] - moment).abs() < 0.03 * load * span * span / 8.0, "{} against {moment}", shell.plate_moments[0]);
        let design = shell_design_moments(shell.plate_moments, 0.0, &Ntc2018).expect("design moments");
        close(design.bottom[0], shell.plate_moments[0], 1.0e-9);
        assert!(design.top[0].abs() < 1.0e-6);
    }
}
