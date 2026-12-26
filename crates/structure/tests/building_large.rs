// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Times on frames that grow to about two thousand nodes.
#[path = "common/buildings.rs"]
mod buildings;

use bimopen_structure::{AnalysisModel, Material, MemberKind, Settings, Support, V3, solve_buckling, solve_modal};
use buildings::*;
use std::time::Instant;

/// `bays` by `bays` of 5 m, storeys of 3 m, 10 kN/m on every beam and 5 kN along X on every joint.
fn tower(bays: usize, storeys: usize) -> AnalysisModel {
    let mut model = AnalysisModel { name: "tower".into(), ..AnalysisModel::default() };
    model.materials = vec![Material::concrete("C30/37")];
    model.sections = vec![rectangle("column", 0.50, 0.50), rectangle("beam", 0.30, 0.50)];
    let side = bays + 1;
    let at = |level: usize, row: usize, column: usize| level * side * side + row * side + column;
    for level in 0..=storeys {
        for row in 0..side {
            for column in 0..side {
                let support = if level == 0 { Support::FIXED } else { Support::FREE };
                let node = joint(&mut model, 5.0 * column as f64, 5.0 * row as f64, 3.0 * level as f64, support);
                if level > 0 {
                    push(&mut model, 0, node, V3::new(5.0e3, 0.0, 0.0));
                }
            }
        }
    }
    for level in 1..=storeys {
        for row in 0..side {
            for column in 0..side {
                bar(&mut model, at(level - 1, row, column), at(level, row, column), 0, 0, MemberKind::Column);
                for (next, inside) in [((row, column + 1), column < bays), ((row + 1, column), row < bays)] {
                    if inside {
                        let beam = bar(&mut model, at(level, row, column), at(level, next.0, next.1), 0, 1, MemberKind::Beam);
                        model.member_loads.push(line(0, beam, down(10.0e3)));
                    }
                }
            }
        }
    }
    model
}

/// Run alone, in release: cargo test --release --test building_large -- --ignored --nocapture
#[test]
#[ignore = "timing, in release"]
fn times_of_statics_modes_and_buckling() {
    for (bays, storeys) in [(2, 4), (4, 4), (6, 9), (9, 19)] {
        let model = tower(bays, storeys);
        println!("{} nodes, {} members", model.nodes.len(), model.members.len());
        let settings = Settings::default();
        let runs: [(&str, &dyn Fn() -> String); 3] = [
            ("statics", &|| format!("{:?}", bimopen_structure::solve(&model, &settings).map(|results| results.relative_residual))),
            ("3 modes", &|| format!("{:?}", solve_modal(&model, 3, &settings).map(|found| found.modes.iter().map(|mode| mode.period).collect::<Vec<_>>()))),
            ("buckling", &|| format!("{:?}", solve_buckling(&model, &settings).map(|found| (found.critical_multiplier, found.iterations)))),
        ];
        for (name, run) in runs {
            let start = Instant::now();
            let outcome = run();
            println!("  {name}: {:.2} s, {outcome}", start.elapsed().as_secs_f64());
        }
    }
}
