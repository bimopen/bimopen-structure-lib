// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! NTC 2018 §4.2 with Circolare 2019 §C4.2: steel beside its resistances.

use crate::Ntc2018;
use bimopen_structure_norm_api::{Answer, SteelConstants, SteelDesignRules, SteelFlatStiffeners};

impl SteelDesignRules for Ntc2018 {
    /// EN 1993-1-5 §A.3, out of the plane of the web: b³·t/3 of each flat about the face of the web. The strip of web that works
    /// with it is left out, which lowers kτ: the safe side.
    fn steel_stiffeners_inertia(&self, stiffeners: SteelFlatStiffeners) -> Answer<f64> {
        Ok(f64::from(stiffeners.count) * stiffeners.thickness * stiffeners.width.powi(3) / 3.0)
    }

    /// §4.2.1.1.
    fn steel_constants(&self) -> Answer<SteelConstants> {
        Ok(SteelConstants { elastic_modulus: 210.0e9, poisson: 0.3 })
    }

    /// §4.2.8 sends to EN 1993-1-8 for what it does not write.
    fn steel_joint_text(&self) -> Answer<String> {
        Ok("EC3".into())
    }

    /// ψ of Circolare [C4.2.30] is 1: the diagram of the moments enters through the factor f of [4.2.51] and [4.2.52], and ψ would
    /// count it twice.
    fn steel_critical_moment_factor(&self) -> Answer<f64> {
        Ok(1.0)
    }
}
