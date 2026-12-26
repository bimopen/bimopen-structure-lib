// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Mechanical values of the structural materials by strength class.
//!
//! A project material names its class in its name or in its material class («C25/30»,
//! «S355», «GL24h»); the code of the project turns the class into the values the analysis and the checks
//! need, and the project stores them. Units are SI: pascals, kg/m³, 1/K.

use crate::model::{Material, MaterialData, MaterialKind};
use bimopen_structure_norm_api::{Answer, ClassStrength, ConcreteFactors, MaterialClass, NormPlugin, RebarSteel, SteelFactors, TimberProduct};

/// The values of a strength class.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassValues {
    /// The class as the codes write it.
    pub class: String,
    pub elastic_modulus: f64,
    pub poisson: f64,
    pub density: f64,
    pub thermal_expansion: f64,
    pub data: MaterialData,
}

impl ClassValues {
    /// The analysis material of this class under a project material's name.
    pub fn material(&self, name: impl Into<String>) -> Material {
        Material {
            name: name.into(),
            elastic_modulus: self.elastic_modulus,
            poisson: self.poisson,
            density: self.density,
            thermal_expansion: self.thermal_expansion,
        }
    }
}

/// The class of the code named in a text and its values; `None` when the text names no class that the code knows.
pub fn class_of(text: &str, norm: &dyn NormPlugin) -> Answer<Option<ClassValues>> {
    for word in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '/')).filter(|word| !word.is_empty()) {
        if let Some(class) = norm.material_class(word)? {
            return values(class, norm).map(Some);
        }
    }
    Ok(None)
}

fn values(class: MaterialClass, norm: &dyn NormPlugin) -> Answer<ClassValues> {
    let MaterialClass { name, elastic_modulus, poisson, density, thermal_expansion, strength } = class;
    let data = match strength {
        ClassStrength::Concrete { cylinder, mean_tensile } => {
            let RebarSteel { yielding, ultimate, elastic_modulus } = norm.rebar_steel()?;
            MaterialData {
                kind: MaterialKind::ReinforcedConcrete,
                concrete_strength: cylinder,
                concrete_tensile_strength: mean_tensile,
                yield_strength: yielding,
                ultimate_strength: ultimate,
                rebar_elastic_modulus: elastic_modulus,
                ..MaterialData::default()
            }
        }
        ClassStrength::Steel { yielding, ultimate } => {
            MaterialData { kind: MaterialKind::Steel, yield_strength: yielding, ultimate_strength: ultimate, ..MaterialData::default() }
        }
        ClassStrength::Timber { bending, tension, compression, shear, elastic_modulus_05, .. } => MaterialData {
            kind: MaterialKind::Timber,
            timber_bending_strength: bending,
            timber_bending_strength_z: bending,
            timber_tension_strength: tension,
            timber_compression_strength: compression,
            timber_shear_strength: shear,
            timber_elastic_modulus_05: elastic_modulus_05,
            ..MaterialData::default()
        },
    };
    let product = if let ClassStrength::Timber { product, .. } = strength { product } else { TimberProduct::Solid };
    Ok(ClassValues { class: name, elastic_modulus, poisson, density, thermal_expansion, data: data.with_factors(norm, product)? })
}

impl MaterialData {
    /// The same strengths with the partial factors that the code proposes for the kind of the material; `product` counts for timber
    /// alone. Masonry and the fibres take theirs from the project: it depends on the execution and on the system.
    pub fn with_factors(self, norm: &dyn NormPlugin, product: TimberProduct) -> Answer<Self> {
        Ok(match self.kind {
            MaterialKind::Steel => {
                let SteelFactors { section, stability, fracture } = norm.steel_factors()?;
                Self { gamma_m0: section, gamma_m1: stability, gamma_m2: fracture, ..self }
            }
            MaterialKind::ReinforcedConcrete => {
                let ConcreteFactors { concrete, rebar } = norm.concrete_factors()?;
                Self { gamma_concrete: concrete, gamma_rebar: rebar, ..self }
            }
            MaterialKind::Timber => Self { timber_safety_factor: norm.timber_factor(product)?, ..self },
            MaterialKind::Generic | MaterialKind::Masonry | MaterialKind::Fibre | MaterialKind::Frcm | MaterialKind::Frc => self,
        })
    }

    /// Whether the project gives the partial factors that the checks of this kind of material divide by.
    pub(crate) fn has_factors(&self) -> bool {
        let given = |factors: &[f64]| factors.iter().all(|factor| factor.is_finite() && *factor > 0.0);
        match self.kind {
            MaterialKind::Steel => given(&[self.gamma_m0, self.gamma_m1]),
            MaterialKind::ReinforcedConcrete => given(&[self.gamma_concrete, self.gamma_rebar]),
            MaterialKind::Timber => given(&[self.timber_safety_factor]),
            MaterialKind::Masonry => given(&[self.masonry_safety_factor]),
            MaterialKind::Generic | MaterialKind::Fibre | MaterialKind::Frcm | MaterialKind::Frc => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bimopen_structure_norm_ntc2018::Ntc2018;

    fn found(text: &str) -> ClassValues {
        class_of(text, &Ntc2018).expect("covered").expect("class")
    }

    #[test]
    fn concrete_classes_follow_the_code_formulas() {
        let c25 = found("Calcestruzzo C25/30 gettato in opera");
        assert_eq!(c25.class, "C25/30");
        // Ecm = 22000·(33/10)^0.3 = 31476 MPa; fctm = 0.30·25^(2/3) = 2.565 MPa.
        assert!((c25.elastic_modulus / 1.0e6 - 31_476.0).abs() < 1.0, "{}", c25.elastic_modulus);
        assert!((c25.data.concrete_tensile_strength / 1.0e6 - 2.565).abs() < 1.0e-3);
        assert_eq!(c25.data.concrete_strength, 25.0e6);
        assert_eq!(c25.data.kind, MaterialKind::ReinforcedConcrete);
        let c60 = found("c60/75");
        assert!((c60.data.concrete_tensile_strength / 1.0e6 - 2.12 * (7.8f64).ln()).abs() < 1.0e-9);
    }

    #[test]
    fn steel_and_timber_classes_are_read_from_names() {
        let steel = found("Acciaio S355JR");
        assert_eq!((steel.class.as_str(), steel.data.yield_strength, steel.data.ultimate_strength), ("S355", 355.0e6, 510.0e6));
        assert_eq!(steel.elastic_modulus, 210.0e9);
        let glulam = found("Legno lamellare GL24h");
        assert_eq!((glulam.class.as_str(), glulam.data.kind), ("GL24h", MaterialKind::Timber));
        assert_eq!((glulam.elastic_modulus, glulam.data.timber_elastic_modulus_05, glulam.density), (11_500.0e6, 9_600.0e6, 420.0));
        let solid = found("Abete C24");
        assert_eq!((solid.data.timber_bending_strength, solid.data.timber_shear_strength), (24.0e6, 4.0e6));
        assert_eq!(solid.material("Abete").elastic_modulus, 11_000.0e6);
    }

    #[test]
    fn texts_without_a_class_give_nothing() {
        for text in ["Calcestruzzo", "Acciaio", "S3550", "C24/20", "Laterizio", "GL24"] {
            assert_eq!(class_of(text, &Ntc2018), Ok(None), "{text}");
        }
    }
}
