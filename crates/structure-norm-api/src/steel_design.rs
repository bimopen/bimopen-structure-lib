// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a code writes of steel beside its resistances.

use crate::{Answer, Refusal};

/// Of the steel of structures, whatever its grade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelConstants {
    pub elastic_modulus: f64,
    pub poisson: f64,
}

/// Equal flats along a web, on one side of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelFlatStiffeners {
    pub count: u32,
    /// Out of the web.
    pub width: f64,
    pub thickness: f64,
}

pub trait SteelDesignRules {
    /// Isl, the second moment of area that the shear coefficient of a stiffened web takes.
    fn steel_stiffeners_inertia(&self, stiffeners: SteelFlatStiffeners) -> Answer<f64> {
        let _ = stiffeners;
        Err(Refusal::not_covered("longitudinal stiffeners of steel webs"))
    }

    fn steel_constants(&self) -> Answer<SteelConstants> {
        Err(Refusal::not_covered("elastic constants of steel"))
    }

    /// Short name of the text that the checks of the joints follow, for the title of their report.
    fn steel_joint_text(&self) -> Answer<String> {
        Err(Refusal::not_covered("text of the steel joints"))
    }

    /// What multiplies the elastic critical moment of a beam under uniform moment.
    fn steel_critical_moment_factor(&self) -> Answer<f64> {
        Err(Refusal::not_covered("critical moment of steel beams"))
    }
}
