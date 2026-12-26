// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Slabs and walls of reinforced concrete with a mesh of two directions. NTC 2018 §4.1.6.1.4 and §4.1.2.3.5.4 leave to EN 1992-1-1 what
//! they do not write.

use crate::Ntc2018;
use bimopen_structure_norm_api::{Answer, SlabMoments, SlabPlainSection, SlabPunchedDepth, SlabPunchedMesh, SlabRules};

fn bottom_moments(moments: [f64; 3]) -> [f64; 2] {
    let twist = moments[2].abs();
    let design = [moments[0] + twist, moments[1] + twist];
    match (design[0] < 0.0, design[1] < 0.0) {
        (true, true) => [0.0; 2],
        (true, false) if design[1] > 0.0 => [0.0, (moments[1] + (moments[2].powi(2) / moments[0]).abs()).max(0.0)],
        (false, true) if design[0] > 0.0 => [(moments[0] + (moments[2].powi(2) / moments[1]).abs()).max(0.0), 0.0],
        _ => design.map(|moment| moment.max(0.0)),
    }
}

fn top_moments(moments: [f64; 3]) -> [f64; 2] {
    let twist = moments[2].abs();
    let design = [moments[0] - twist, moments[1] - twist];
    match (design[0] > 0.0, design[1] > 0.0) {
        (true, true) => [0.0; 2],
        (true, false) if design[1] < 0.0 => [0.0, (moments[1] - (moments[2].powi(2) / moments[0]).abs()).min(0.0)],
        (false, true) if design[0] < 0.0 => [(moments[0] - (moments[2].powi(2) / moments[1]).abs()).min(0.0), 0.0],
        _ => design.map(|moment| moment.min(0.0)),
    }
}

impl SlabRules for Ntc2018 {
    /// The balance of EN 1992-1-1 annex F on each face, as Wood and Armer write it for moments.
    fn slab_design_moments(&self, moments: [f64; 3]) -> Answer<SlabMoments> {
        Ok(SlabMoments { bottom: bottom_moments(moments), top: top_moments(moments) })
    }

    /// EN 1992-1-1 annex F: the reinforcement carries nx + |nxy| and ny + |nxy|; when one direction is compressed beyond |nxy| it takes
    /// no reinforcement force, its concrete compression grows to |n|·(1 + (nxy/n)²) and the other direction carries n + nxy²/|n_compressed|.
    /// With both directions compressed beyond |nxy| the concrete carries the whole tensor and the axial forces are used as they are.
    fn slab_design_membrane(&self, forces: [f64; 3]) -> Answer<[f64; 2]> {
        let shear = forces[2].abs();
        let design = [forces[0] + shear, forces[1] + shear];
        Ok(match (design[0] < 0.0, design[1] < 0.0) {
            (true, true) => [forces[0], forces[1]],
            (true, false) => {
                let transfer = forces[2].powi(2) / forces[0].abs();
                [forces[0] - transfer, forces[1] + transfer]
            }
            (false, true) => {
                let transfer = forces[2].powi(2) / forces[1].abs();
                [forces[0] + transfer, forces[1] - transfer]
            }
            (false, false) => design,
        })
    }

    /// NTC 2018 [4.1.18a]: the resistance is of the bars in tension, and the concrete gives none, §4.1.2.3.4.1.
    fn slab_plain_moment(&self, _: &SlabPlainSection) -> Answer<f64> {
        Ok(0.0)
    }

    /// φeq = Σn·φ²/Σn·φ, Circolare [C4.1.8].
    fn slab_equivalent_diameter(&self, area: f64, perimeter: f64) -> Answer<f64> {
        Ok(4.0 * area / perimeter)
    }

    /// EN 1992-1-1 §6.4.2(1): the mean of the depths of the two layers, at c + φ/2 and c + 3φ/2; ρl of §6.4.4(1).
    fn slab_punched_depth(&self, mesh: &SlabPunchedMesh) -> Answer<SlabPunchedDepth> {
        let effective_depth = mesh.thickness - mesh.cover - mesh.diameter;
        Ok(SlabPunchedDepth { effective_depth, reinforcement_ratios: mesh.area.map(|area| area / effective_depth) })
    }

    /// EN 1992-1-1 §6.4.4(1): the column and 3d on each side.
    fn slab_punched_width(&self, side: f64, effective_depth: f64) -> Answer<f64> {
        Ok(side + 6.0 * effective_depth)
    }
}
