// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Time of the whole verification of three buildings with NTC 2018 compiled in and loaded, in alternated pairs.
#[path = "../../structure/tests/common/buildings.rs"]
mod buildings;

use bimopen_structure::{seed_minimum_reinforcement, verify_all};
use bimopen_structure_norm_api::NormPlugin;
use bimopen_structure_norm_host::LoadedNorm;
use bimopen_structure_norm_ntc2018::Ntc2018;
use std::time::Instant;

const PAIRS: usize = 5;

fn main() {
    let path = std::env::args().nth(1).expect("the component of NTC 2018");
    let module = std::fs::read(path).expect("component");
    let start = Instant::now();
    let loaded = LoadedNorm::load("NTC 2018", &module).expect("loaded");
    println!("loading {:.0} ms", start.elapsed().as_secs_f64() * 1.0e3);
    for (name, mut model) in [("concrete", buildings::concrete().model), ("shed", buildings::shed().model), ("house", buildings::house().model)] {
        let solved = buildings::all(&model);
        seed_minimum_reinforcement(&mut model, &Ntc2018).expect("covered");
        let time = |norm: &dyn NormPlugin| {
            let start = Instant::now();
            verify_all(&model, &solved, norm).expect("report");
            start.elapsed().as_secs_f64() * 1.0e3
        };
        let mut pairs: Vec<[f64; 2]> = (0..PAIRS).map(|_| [time(&Ntc2018), time(&loaded)]).collect();
        pairs.sort_by(|a, b| (a[1] / a[0]).total_cmp(&(b[1] / b[0])));
        let [compiled, through] = pairs[PAIRS / 2];
        println!("{name}: compiled {compiled:.1} ms, loaded {through:.1} ms, ratio {:.2}", through / compiled);
    }
}
