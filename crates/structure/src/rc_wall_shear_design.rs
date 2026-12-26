// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Horizontal stirrup redesign for reinforced-concrete walls in SI units.

use crate::i18n::tr;
use crate::rc_detailing::{BAR_DIAMETERS, STIRRUP_DIAMETERS};
use crate::rc_wall_model::rc_wall_bars;
use crate::{
    AnalysisError, RcLongitudinalDesignInput, RcMaterials, RcShearReinforcement, RcWallShearCheck, RcWallShearInput, RebarLayerData, check_rc_wall_shear,
};
use bimopen_structure_norm_api::NormPlugin;
use std::fmt::{Display, Formatter};

/// Rows of vertical bars nearer than this are tried only where the code asks for them: the concrete does not pass.
const LEAST_ROW_SPACING: f64 = 0.10;

#[derive(Clone, Debug, PartialEq)]
pub struct RcWallShearDesignResult {
    pub initial_utilization: f64,
    pub iterations: usize,
    pub stirrup_diameter: f64,
    pub reinforcement: RcShearReinforcement,
    pub check: RcWallShearCheck,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RcWallShearDesignError {
    InvalidInput,
    /// The code of the project does not give the check.
    Refused(String),
    VerticalGoverning,
    HorizontalGoverning,
    NoValidLayout,
}

impl RcWallShearDesignError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidInput => tr("Riprogettazione parete: dati di sezione o armatura non validi").into(),
            Self::Refused(reason) => reason.clone(),
            Self::VerticalGoverning => tr("Riprogettazione parete: aumentare prima l'armatura verticale; le staffe orizzontali non governano").into(),
            Self::HorizontalGoverning => tr("Riprogettazione parete: aumentare prima le staffe orizzontali; l'armatura verticale non governa").into(),
            Self::NoValidLayout => tr("Riprogettazione parete: nessun layout di staffe orizzontali disponibile soddisfa la verifica").into(),
        }
    }
}

impl Display for RcWallShearDesignError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for RcWallShearDesignError {}

impl From<AnalysisError> for RcWallShearDesignError {
    fn from(error: AnalysisError) -> Self {
        if matches!(error, AnalysisError::Norm { .. }) { Self::Refused(error.message()) } else { Self::InvalidInput }
    }
}

pub fn redesign_rc_wall_stirrups(
    input: &RcWallShearInput,
    materials: &RcMaterials,
    concrete_characteristic_strength: f64,
    concrete_safety_factor: f64,
    reinforcement: &RcShearReinforcement,
    norm: &dyn NormPlugin,
) -> Result<RcWallShearDesignResult, RcWallShearDesignError> {
    if reinforcement.stirrup_legs_x == 0
        || reinforcement.stirrup_legs_y == 0
        || !reinforcement.stirrup_diameter.is_finite()
        || reinforcement.stirrup_diameter <= 0.0
    {
        return Err(RcWallShearDesignError::InvalidInput);
    }
    let initial = check_rc_wall_shear(input, materials, concrete_characteristic_strength, concrete_safety_factor, norm)?;
    let initial_utilization = initial.horizontal_utilization.max(initial.vertical_utilization);
    if initial.satisfied {
        return Ok(RcWallShearDesignResult {
            initial_utilization,
            iterations: 0,
            stirrup_diameter: reinforcement.stirrup_diameter,
            reinforcement: *reinforcement,
            check: initial,
        });
    }
    if initial.vertical_utilization > 1.0 {
        return Err(RcWallShearDesignError::VerticalGoverning);
    }
    let mut diameters = vec![reinforcement.stirrup_diameter];
    for diameter in STIRRUP_DIAMETERS {
        if !diameters.contains(&diameter) {
            diameters.push(diameter);
        }
    }
    // ρh = Ash/(bw·s) counts only the horizontal bars crossing the web, i.e. the
    // legs that run along the wall length (one per face): stirrup_legs_x, spread across the thickness.
    // Adding the legs across the thickness (stirrup_legs_y) would double ρh for a two-face mesh.
    let legs = reinforcement.stirrup_legs_x;
    let mut iterations = 0;
    for diameter in diameters {
        let area = f64::from(legs) * std::f64::consts::PI * diameter.powi(2) / 4.0;
        for millimetres in (25..=300).rev() {
            let mut candidate = *reinforcement;
            candidate.stirrup_diameter = diameter;
            candidate.area = area;
            candidate.spacing = f64::from(millimetres) / 1000.0;
            let mut candidate_input = *input;
            candidate_input.horizontal_ratio = area / (input.wall_thickness * candidate.spacing);
            iterations += 1;
            let check = check_rc_wall_shear(&candidate_input, materials, concrete_characteristic_strength, concrete_safety_factor, norm)?;
            if check.satisfied {
                return Ok(RcWallShearDesignResult { initial_utilization, iterations, stirrup_diameter: diameter, reinforcement: candidate, check });
            }
        }
    }
    Err(RcWallShearDesignError::NoValidLayout)
}

#[derive(Clone, Debug, PartialEq)]
pub struct RcWallVerticalDesignResult {
    pub initial_utilization: f64,
    pub required_area: f64,
    pub iterations: usize,
    pub diameter: f64,
    pub reinforcement: Vec<RebarLayerData>,
    pub check: RcWallShearCheck,
}

/// Vertical bars of the web that satisfy the check: pairs, one bar a face, in even rows between the two edges, whose bars stay.
/// Diameter and rows are within the limits of the code; the least steel wins.
pub fn redesign_rc_wall_vertical(
    input: &RcWallShearInput,
    materials: &RcMaterials,
    concrete_characteristic_strength: f64,
    concrete_safety_factor: f64,
    reinforcement: &[RebarLayerData],
    geometry: RcLongitudinalDesignInput,
    norm: &dyn NormPlugin,
) -> Result<RcWallVerticalDesignResult, RcWallShearDesignError> {
    if reinforcement.is_empty() {
        return Err(RcWallShearDesignError::InvalidInput);
    }
    let run = |input: &RcWallShearInput| check_rc_wall_shear(input, materials, concrete_characteristic_strength, concrete_safety_factor, norm);
    let initial = run(input)?;
    let initial_utilization = initial.horizontal_utilization.max(initial.vertical_utilization);
    let (thickness, length) = (input.wall_thickness, input.wall_length);
    let edge = norm.wall_edge_length(length, thickness).map_err(AnalysisError::from)?;
    let web = length - 2.0 * edge;
    if initial.satisfied {
        return Ok(RcWallVerticalDesignResult {
            initial_utilization,
            required_area: input.vertical_ratio * thickness * web,
            iterations: 0,
            diameter: reinforcement[0].diameter,
            reinforcement: reinforcement.to_vec(),
            check: initial,
        });
    }
    if initial.horizontal_utilization > 1.0 {
        return Err(RcWallShearDesignError::HorizontalGoverning);
    }
    let base = materials.steel_design_strength * thickness * norm.wall_lever_ratio().map_err(AnalysisError::from)? * length;
    let required_area = (input.horizontal_ratio - input.axial_compression / base) * thickness * web;
    if !required_area.is_finite() || required_area <= 0.0 || web <= 0.0 {
        return Err(RcWallShearDesignError::InvalidInput);
    }
    let limits = norm.wall_web_rows(thickness).map_err(AnalysisError::from)?;
    let rows = |spacing: f64| (web / spacing - 1.0e-9).ceil().max(1.0) as u32;
    let mut options: Vec<(f64, u32, f64)> = Vec::new();
    for diameter in BAR_DIAMETERS {
        let across = 2.0 * (geometry.cover + geometry.stirrup_diameter + diameter) + geometry.minimum_clear_spacing;
        if diameter <= limits.greatest_diameter + 1.0e-9 && across <= thickness {
            let area = std::f64::consts::PI * diameter.powi(2) / 2.0;
            options.extend(
                (rows(limits.greatest_spacing)..=rows(LEAST_ROW_SPACING.min(limits.greatest_spacing))).map(|count| (area * f64::from(count), count, diameter)),
            );
        }
    }
    options.retain(|option| option.0 >= required_area);
    options.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (index, (_, count, diameter)) in options.into_iter().enumerate() {
        let spacing = web / f64::from(count);
        let mut candidate: Vec<_> = reinforcement.iter().filter(|layer| layer.depth <= edge || layer.depth >= length - edge).copied().collect();
        candidate.extend((0..count).map(|row| RebarLayerData { position: 0.0, depth: edge + spacing * (f64::from(row) + 0.5), diameter, count: 2 }));
        candidate.sort_by(|a, b| a.depth.total_cmp(&b.depth));
        let bars = rc_wall_bars([thickness, length], edge, input.moment, &candidate).ok_or(RcWallShearDesignError::InvalidInput)?;
        let check = run(&RcWallShearInput { vertical_area: bars.tension_area, vertical_ratio: bars.web_ratio, ..*input })?;
        if check.satisfied {
            let iterations = index + 1;
            return Ok(RcWallVerticalDesignResult { initial_utilization, required_area, iterations, diameter, reinforcement: candidate, check });
        }
    }
    Err(RcWallShearDesignError::NoValidLayout)
}

#[cfg(test)]
mod tests {
    use bimopen_structure_norm_ntc2018::Ntc2018;

    use super::*;
    use crate::SampleMaterials;

    fn input(vertical_area: f64) -> RcWallShearInput {
        RcWallShearInput {
            wall_length: 2.0,
            wall_thickness: 0.20,
            vertical_area,
            horizontal_ratio: 0.000157 / (0.20 * 0.10),
            vertical_ratio: vertical_area / (0.20 * 2.0),
            moment: 4_000_000.0,
            axial_compression: 0.0,
            shear: 4_000_000.0,
            critical_region: false,
        }
    }

    #[test]
    fn wall_stirrup_redesign_finds_layout_and_preserves_vertical_area() {
        // lw = 2.0 m, bw = 0.20 m, VEd = 800 kN, MEd = 800 kN·m -> αs = 0.5 < 2, NEd = 0, outside dissipative zone.
        // VRd,c: d = 1.6 m, k = 1 + sqrt(200/1600) = 1.353553,
        //   ρl = 0.040 / (0.20 · 1.6) = 0.125 -> 0.02, (100 · 0.02 · 30)^(1/3) = 3.914868,
        //   vRd,c = 0.18 · 1.353553 · 3.914868 / 1.5 = 0.635905 MPa -> VRd,c = 0.635905 · 200 · 1600 = 203 489.6 N
        // 0.75 · ρh · 391.3e6 · 0.20 · 0.5 · 2.0 = ρh · 58.695e6 N
        //   initial ρh = 157 mm² / (200 · 100 mm²) = 0.00785 -> VRd = 203 489.6 + 460 755.8 = 664 245 N < 800 kN
        //   required ρh = (800 000 - 203 489.6) / 58.695e6 = 0.0101629
        // Default stirrups φ8, two legs along the wall length (one per face): Ash = 2 · 50.265 = 100.53 mm²
        //   s ≤ 100.53 / (200 · 0.0101629) = 49.46 mm -> 49 mm (ρh = 0.0102583, VRd = 805 600 N).
        // Counting the two legs across the thickness as well would have doubled ρh and given 98 mm.
        let input = RcWallShearInput { shear: 800_000.0, moment: 800_000.0, ..input(0.040) };
        let initial = check_rc_wall_shear(&input, &RcMaterials::sample(), 30.0e6, 1.5, &Ntc2018).expect("initial check");
        assert!(!initial.satisfied && initial.vertical_utilization <= 1.0);
        let result = redesign_rc_wall_stirrups(&input, &RcMaterials::sample(), 30.0e6, 1.5, &RcShearReinforcement::sample(), &Ntc2018).expect("wall redesign");
        assert!(result.check.satisfied);
        assert!(result.initial_utilization > 1.0);
        assert!(result.check.vertical_utilization <= 1.0);
        assert_eq!(result.reinforcement.stirrup_diameter, 0.008);
        assert!((result.reinforcement.spacing - 0.049).abs() < 1.0e-12, "{:?}", result.reinforcement);
        assert!((result.reinforcement.area - 2.0 * std::f64::consts::PI * 0.008_f64.powi(2) / 4.0).abs() < 1.0e-15);
    }

    #[test]
    fn wall_stirrup_redesign_stops_for_vertical_governing_and_keeps_satisfied_layout() {
        assert_eq!(
            redesign_rc_wall_stirrups(&input(0.002), &RcMaterials::sample(), 30.0e6, 1.5, &RcShearReinforcement::sample(), &Ntc2018),
            Err(RcWallShearDesignError::VerticalGoverning)
        );
        let mut satisfied = input(0.020);
        satisfied.shear = 100_000.0;
        let reinforcement = RcShearReinforcement::sample();
        let unchanged = redesign_rc_wall_stirrups(&satisfied, &RcMaterials::sample(), 30.0e6, 1.5, &reinforcement, &Ntc2018).expect("already satisfied");
        assert_eq!(unchanged.reinforcement, reinforcement);
        assert_eq!(unchanged.iterations, 0);
    }
}

#[cfg(test)]
mod vertical_tests {
    use bimopen_structure_norm_ntc2018::Ntc2018;

    use super::*;
    use crate::SampleMaterials;

    fn input(horizontal_ratio: f64, vertical_area: f64, shear: f64) -> RcWallShearInput {
        RcWallShearInput {
            wall_length: 2.0,
            wall_thickness: 0.20,
            vertical_area,
            horizontal_ratio,
            vertical_ratio: vertical_area / (0.20 * 2.0),
            // αs = 2 000 000 / (VEd · 2.0) stays below 2 for every VEd used here.
            moment: 2_000_000.0,
            axial_compression: 0.0,
            shear,
            critical_region: false,
        }
    }

    fn layers() -> Vec<RebarLayerData> {
        vec![RebarLayerData { position: 0.0, depth: 0.04, diameter: 0.008, count: 1 }, RebarLayerData { position: 0.0, depth: 1.96, diameter: 0.008, count: 1 }]
    }

    #[test]
    fn vertical_redesign_matches_required_area_with_discrete_bars() {
        let input = input(0.020, 0.002, 1_000_000.0);
        let initial = check_rc_wall_shear(&input, &RcMaterials::sample(), 30.0e6, 1.5, &Ntc2018).expect("initial check");
        assert!(initial.horizontal_utilization <= 1.0 && initial.vertical_utilization > 1.0, "{initial:?}");
        let geometry = RcLongitudinalDesignInput { cover: 0.04, stirrup_diameter: 0.008, minimum_clear_spacing: 0.0 };
        let result = redesign_rc_wall_vertical(&input, &RcMaterials::sample(), 30.0e6, 1.5, &layers(), geometry, &Ntc2018).expect("vertical redesign");
        // ρv ≥ ρh - NEd / (fyd · bw · z) = 0.020 - 0, "armatura verticale d'anima": edges max(0.2·2; 1.5·0.2) = 0.4 m,
        // web 1.2 m -> As,v = 0.020 · 0.20 · 1.2 = 4800 mm². Φ ≤ bw/10 = 20: pairs of Φ16 402.1 -> 12 rows, 4825 mm²;
        // pairs of Φ20 628.3 -> 8 rows, 5027 mm². The least steel is 12 rows of Φ16 every 100 mm.
        assert!((result.required_area - 0.0048).abs() < 1.0e-12);
        assert_eq!(result.diameter, 0.016);
        assert_eq!(result.reinforcement.iter().map(|layer| layer.count).collect::<Vec<_>>(), [vec![1], vec![2; 12], vec![1]].concat());
        assert_eq!((result.reinforcement[0], result.reinforcement[13]), (layers()[0], layers()[1]));
        assert!((result.reinforcement[1].depth - 0.45).abs() < 1.0e-12 && (result.reinforcement[2].depth - 0.55).abs() < 1.0e-12);
        assert!(result.check.satisfied);
        assert!(result.check.vertical_utilization <= 1.0);
    }

    #[test]
    fn vertical_redesign_stops_for_horizontal_governing_and_keeps_satisfied_layout() {
        let governing_input = input(0.00785, 0.002, 4_000_000.0);
        let geometry = RcLongitudinalDesignInput { cover: 0.04, stirrup_diameter: 0.008, minimum_clear_spacing: 0.0 };
        assert_eq!(
            redesign_rc_wall_vertical(&governing_input, &RcMaterials::sample(), 30.0e6, 1.5, &layers(), geometry, &Ntc2018),
            Err(RcWallShearDesignError::HorizontalGoverning)
        );
        let satisfied_input = input(0.00785, 0.040, 100_000.0);
        let unchanged =
            redesign_rc_wall_vertical(&satisfied_input, &RcMaterials::sample(), 30.0e6, 1.5, &layers(), geometry, &Ntc2018).expect("already satisfied");
        assert_eq!(unchanged.reinforcement, layers());
        assert_eq!(unchanged.iterations, 0);
    }
}
