// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Punching of slabs over interior columns: EN 1992-1-1 §6.4, that NTC 2018 §4.1.2.3.5.4 recalls.

use crate::concrete_shear::{least_strength, size_factor};
use bimopen_structure_norm_api::{Answer, RcPunchingBars, RcPunchingFaceResistance, RcPunchingResistance, RcPunchingSection, Refusal};

/// β of an interior column, §6.4.3(6).
const INTERIOR: f64 = 1.15;

/// vRd,max on the perimeter of the column, §6.4.5(3), with ν of [6.6N].
pub fn column_face(slab: &RcPunchingSection) -> RcPunchingFaceResistance {
    let fck = slab.concrete_characteristic_strength / 1.0e6;
    let nu = 0.6 * (1.0 - fck / 250.0);
    RcPunchingFaceResistance {
        perimeter: 2.0 * (slab.column[0] + slab.column[1]),
        capacity: 0.5 * nu * slab.concrete_design_strength,
        eccentricity_factor: INTERIOR,
    }
}

/// vRd,c of [6.47] on the perimeter at 2d with rounded corners, §6.4.2 (fig. 6.13): u1 = 2(c1 + c2) + 2π·2d.
pub fn interior(slab: &RcPunchingSection) -> Answer<RcPunchingResistance> {
    let limit = 0.2 * slab.concrete_design_strength;
    if slab.average_compression > limit {
        return Err(Refusal::out_of_range("average compression of the slab", slab.average_compression, [0.0, limit], "NTC 2018 §4.1.2.3.5.1"));
    }
    let size_factor = size_factor(slab.effective_depth);
    let reinforcement_ratio = (slab.reinforcement_ratios[0].min(0.02) * slab.reinforcement_ratios[1].min(0.02)).sqrt();
    let fck = slab.concrete_characteristic_strength / 1.0e6;
    let compression = slab.average_compression / 1.0e6;
    let base = 0.18 * size_factor * (100.0 * reinforcement_ratio * fck).cbrt() / slab.concrete_safety_factor + 0.1 * compression;
    let vmin = least_strength(size_factor, fck);
    let minimum_capacity = (vmin + 0.1 * compression) * 1.0e6;
    Ok(RcPunchingResistance {
        perimeter: 2.0 * (slab.column[0] + slab.column[1]) + 4.0 * std::f64::consts::PI * slab.effective_depth,
        size_factor,
        reinforcement_ratio,
        capacity: (base * 1.0e6).max(minimum_capacity),
        minimum_capacity,
        eccentricity_factor: INTERIOR,
    })
}

/// [6.52]: vRd,cs = 0.75·vRd,c + 1.5·(d/sr)·Asw·fywd,ef·sin α/(u1·d), fywd,ef = 250 + 0.25·d ≤ fywd in MPa and mm.
pub fn bars(effective_depth: f64, steel_design_strength: f64) -> RcPunchingBars {
    let steel_strength = (250.0e6 + 0.25 * effective_depth * 1000.0 * 1.0e6).min(steel_design_strength);
    RcPunchingBars { concrete_share: 0.75, row_factor: 1.5, steel_strength }
}
