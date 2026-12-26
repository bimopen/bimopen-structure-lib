// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Strength classes and partial factors of the materials, in SI units. A project stores the values it takes from here.

use crate::{Answer, Refusal};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialClass {
    /// As the code writes it.
    pub name: String,
    pub elastic_modulus: f64,
    pub poisson: f64,
    pub density: f64,
    pub thermal_expansion: f64,
    pub strength: ClassStrength,
}

/// Characteristic strengths, but for the mean tensile one of the concrete.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ClassStrength {
    Concrete { cylinder: f64, mean_tensile: f64 },
    Steel { yielding: f64, ultimate: f64 },
    Timber { product: TimberProduct, bending: f64, tension: f64, compression: f64, shear: f64, elastic_modulus_05: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimberProduct {
    Solid,
    GluedLaminated,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RebarSteel {
    pub yielding: f64,
    pub ultimate: f64,
    pub elastic_modulus: f64,
}

/// γM0, γM1 and γM2 of the members of steel.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SteelFactors {
    pub section: f64,
    pub stability: f64,
    pub fracture: f64,
}

/// γc and γs.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConcreteFactors {
    pub concrete: f64,
    pub rebar: f64,
}

/// What the ultimate strength of a section of reinforced concrete is computed with, for one class of concrete.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConcreteDesign {
    /// αcc, of the compression strength under loads of long duration.
    pub long_term_factor: f64,
    /// Characteristic tensile strength over the mean one.
    pub tensile_fractile: f64,
    /// εc2, where the stress stops growing.
    pub yield_strain: f64,
    /// εcu
    pub ultimate_strain: f64,
    /// Of the bars in tension; none where the code lets them stretch without end.
    pub rebar_ultimate_strain: Option<f64>,
}

pub trait MaterialRules {
    /// The class that a word names, `None` when it is not one of the code.
    fn material_class(&self, word: &str) -> Answer<Option<MaterialClass>> {
        let _ = word;
        Err(Refusal::not_covered("strength classes of the materials"))
    }

    /// The steel of the bars that goes with the classes of concrete.
    fn rebar_steel(&self) -> Answer<RebarSteel> {
        Err(Refusal::not_covered("steel of the reinforcing bars"))
    }

    fn steel_factors(&self) -> Answer<SteelFactors> {
        Err(Refusal::not_covered("partial factors of structural steel"))
    }

    fn concrete_factors(&self) -> Answer<ConcreteFactors> {
        Err(Refusal::not_covered("partial factors of concrete and bars"))
    }

    /// `strength` is the characteristic one on cylinder.
    fn concrete_design(&self, strength: f64) -> Answer<ConcreteDesign> {
        let _ = strength;
        Err(Refusal::not_covered("limit strains and long-term strength of concrete"))
    }

    /// Mean tensile strength of the concrete of a characteristic `strength` on cylinder, for a project that does not give it.
    fn concrete_tensile_strength(&self, strength: f64) -> Answer<f64> {
        let _ = strength;
        Err(Refusal::not_covered("tensile strength of concrete"))
    }

    fn timber_factor(&self, product: TimberProduct) -> Answer<f64> {
        let _ = product;
        Err(Refusal::not_covered("partial factor of timber"))
    }
}
