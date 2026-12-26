// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Strength classes of concrete, steel and timber, and their partial factors.

use crate::Ntc2018;
use bimopen_structure_norm_api::{
    Answer, ClassStrength, ConcreteDesign, ConcreteFactors, MaterialClass, MaterialRules, RebarSteel, Refusal, SteelFactors, TimberProduct,
};

/// fy and fu of the structural steels, in MPa, thickness up to 40 mm: NTC 2018 Tab. 4.2.I.
const STEELS: [(&str, f64, f64); 6] =
    [("S235", 235.0, 360.0), ("S275", 275.0, 430.0), ("S355", 355.0, 510.0), ("S420", 420.0, 520.0), ("S450", 440.0, 550.0), ("S460", 460.0, 540.0)];

/// Timber classes: fm, ft0, fc0, fv (MPa), E0 mean, E0 5 % (MPa), mean density (kg/m³).
const TIMBERS: [(&str, [f64; 7]); 13] = [
    ("C16", [16.0, 8.5, 17.0, 3.2, 8000.0, 5400.0, 370.0]),
    ("C18", [18.0, 10.0, 18.0, 3.4, 9000.0, 6000.0, 380.0]),
    ("C20", [20.0, 11.5, 19.0, 3.6, 9500.0, 6400.0, 400.0]),
    ("C22", [22.0, 13.0, 20.0, 3.8, 10000.0, 6700.0, 410.0]),
    ("C24", [24.0, 14.5, 21.0, 4.0, 11000.0, 7400.0, 420.0]),
    ("C27", [27.0, 16.5, 22.0, 4.0, 11500.0, 7700.0, 430.0]),
    ("C30", [30.0, 19.0, 24.0, 4.0, 12000.0, 8000.0, 460.0]),
    ("GL24H", [24.0, 19.2, 24.0, 3.5, 11500.0, 9600.0, 420.0]),
    ("GL28H", [28.0, 22.3, 28.0, 3.5, 12600.0, 10500.0, 460.0]),
    ("GL32H", [32.0, 25.6, 32.0, 3.5, 14200.0, 11800.0, 490.0]),
    ("GL24C", [24.0, 17.0, 21.5, 3.5, 11000.0, 9100.0, 400.0]),
    ("GL28C", [28.0, 19.5, 24.0, 3.5, 12500.0, 10400.0, 420.0]),
    ("GL32C", [32.0, 19.5, 24.5, 3.5, 13500.0, 11200.0, 440.0]),
];

impl MaterialRules for Ntc2018 {
    fn material_class(&self, word: &str) -> Answer<Option<MaterialClass>> {
        let word = word.to_uppercase();
        Ok(concrete(&word).or_else(|| steel(&word)).or_else(|| timber(&word)))
    }

    /// B450C, Tab. 11.3.Ia. The modulus is in no text of these standards: Circolare 7/2019 §C4.1.2.2.5 only allows 210 GPa for the
    /// stresses in service under short actions.
    fn rebar_steel(&self) -> Answer<RebarSteel> {
        Ok(RebarSteel { yielding: 450.0e6, ultimate: 540.0e6, elastic_modulus: 200.0e9 })
    }

    /// Tab. 4.2.VII, but for the bridges.
    fn steel_factors(&self) -> Answer<SteelFactors> {
        Ok(SteelFactors { section: 1.05, stability: 1.05, fracture: 1.25 })
    }

    /// §4.1.2.1.1.1 and §4.1.2.1.1.3.
    fn concrete_factors(&self) -> Answer<ConcreteFactors> {
        Ok(ConcreteFactors { concrete: 1.5, rebar: 1.15 })
    }

    /// [4.1.3], §11.2.10.2 and §4.1.2.1.2.1, up to C90/105 of Tab. 4.1.I. The bars follow the
    /// model (b) of fig. 4.1.3, §4.1.2.1.2.2: elastic, then plastic without end; εud = 0.9·εuk is of the model (a), which hardens.
    fn concrete_design(&self, strength: f64) -> Answer<ConcreteDesign> {
        let strength = strength / 1.0e6;
        if strength > 90.0 {
            return Err(Refusal::not_covered("concrete above C90/105"));
        }
        let [yield_strain, ultimate_strain] = if strength <= 50.0 {
            [0.002, 0.0035]
        } else {
            let ultimate = 0.0026 + 0.035 * ((90.0 - strength) / 100.0).powi(4);
            // At C90/105 the rounded figures would put the first strain 5·10⁻⁷ beyond the second.
            [(0.002 + 0.000085 * (strength - 50.0).powf(0.53)).min(ultimate), ultimate]
        };
        Ok(ConcreteDesign { long_term_factor: 0.85, tensile_fractile: 0.7, yield_strain, ultimate_strain, rebar_ultimate_strain: None })
    }

    fn concrete_tensile_strength(&self, strength: f64) -> Answer<f64> {
        Ok(mean_tensile_strength(strength / 1.0e6) * 1.0e6)
    }

    /// Tab. 4.4.III, column A.
    fn timber_factor(&self, product: TimberProduct) -> Answer<f64> {
        Ok(match product {
            TimberProduct::Solid => 1.50,
            TimberProduct::GluedLaminated => 1.45,
        })
    }
}

/// fctm from fck, both in MPa: [11.2.3a] and [11.2.3b].
fn mean_tensile_strength(fck: f64) -> f64 {
    if fck <= 50.0 { 0.30 * fck.powf(2.0 / 3.0) } else { 2.12 * (1.0 + (fck + 8.0) / 10.0).ln() }
}

/// «C25/30»: cylinder and cube strength in MPa.
fn concrete(word: &str) -> Option<MaterialClass> {
    let (cylinder, cube) = word.strip_prefix('C')?.split_once('/')?;
    let (fck, rck): (f64, f64) = (cylinder.parse().ok()?, cube.parse().ok()?);
    if !(8.0..=90.0).contains(&fck) || rck <= fck {
        return None;
    }
    let fcm = fck + 8.0;
    Some(MaterialClass {
        name: word.to_owned(),
        // [11.2.5].
        elastic_modulus: 22.0e9 * (fcm / 10.0).powf(0.3),
        poisson: 0.2,
        density: 2500.0,
        thermal_expansion: 1.0e-5,
        strength: ClassStrength::Concrete { cylinder: fck * 1.0e6, mean_tensile: mean_tensile_strength(fck) * 1.0e6 },
    })
}

/// The modulus and the ratio of Poisson are of NTC 2008 §11.3.4.1: the 2018 edition gives them no more.
fn steel(word: &str) -> Option<MaterialClass> {
    let (class, fy, fu) = STEELS.iter().find(|steel| word.starts_with(steel.0) && !word[steel.0.len()..].starts_with(|c: char| c.is_ascii_digit()))?;
    Some(MaterialClass {
        name: (*class).to_owned(),
        elastic_modulus: 210.0e9,
        poisson: 0.3,
        density: 7850.0,
        thermal_expansion: 1.2e-5,
        strength: ClassStrength::Steel { yielding: fy * 1.0e6, ultimate: fu * 1.0e6 },
    })
}

fn timber(word: &str) -> Option<MaterialClass> {
    let (class, [bending, tension, compression, shear, modulus, modulus_05, density]) = TIMBERS.iter().find(|timber| timber.0 == word)?;
    let glued = class.starts_with("GL");
    Some(MaterialClass {
        name: if glued { format!("GL{}{}", &class[2..4], class[4..].to_lowercase()) } else { (*class).to_owned() },
        elastic_modulus: modulus * 1.0e6,
        poisson: 0.3,
        density: *density,
        thermal_expansion: 5.0e-6,
        strength: ClassStrength::Timber {
            product: if glued { TimberProduct::GluedLaminated } else { TimberProduct::Solid },
            bending: bending * 1.0e6,
            tension: tension * 1.0e6,
            compression: compression * 1.0e6,
            shear: shear * 1.0e6,
            elastic_modulus_05: modulus_05 * 1.0e6,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_strains_fall_with_the_strong_classes() {
        // C80/95: 0.20 % + 0.0085 %·30^0.53 = 0.2516 % and 0.26 % + 3.5 %·0.1⁴ = 0.26035 %.
        for (strength, yielding, ultimate) in [(25.0, 0.002, 0.0035), (50.0, 0.002, 0.0035), (80.0, 0.0025156, 0.0026035), (90.0, 0.0026, 0.0026)] {
            let found = Ntc2018.concrete_design(strength * 1.0e6).expect("class");
            assert_eq!(found.rebar_ultimate_strain, None);
            assert!((found.yield_strain - yielding).abs() < 5.0e-7 && (found.ultimate_strain - ultimate).abs() < 1.0e-9, "C{strength}: {found:?}");
        }
        assert!(matches!(Ntc2018.concrete_design(95.0e6), Err(Refusal::NotCovered { .. })));
    }
}
