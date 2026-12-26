// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Effective area and bending properties of class-4 I/H steel sections in SI units.

use crate::{AnalysisError, EntityKind, IPlateSection, PlateStress, SteelClassification, classify_i_section};
use bimopen_structure_norm_api::{NormPlugin, SteelPlate};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelEffectiveArea {
    pub classification: SteelClassification,
    pub gross_area: f64,
    pub effective_area: f64,
    pub flange_slenderness: f64,
    pub web_slenderness: f64,
    pub flange_reduction: f64,
    pub web_reduction: f64,
}

pub fn effective_i_section_compression(section: &IPlateSection, yield_strength: f64, norm: &dyn NormPlugin) -> Result<SteelEffectiveArea, AnalysisError> {
    let classification = classify_i_section(section, yield_strength, PlateStress::Compression, norm)?;
    let epsilon = classification.epsilon;
    let web = SteelPlate::Internal { compressed: 1.0, stress_ratio: 1.0 };
    let flange_slenderness = plate_slenderness(section.flange_outstand / section.flange_thickness, epsilon, SteelPlate::Outstand, norm)?;
    let web_slenderness = plate_slenderness(section.web_clear_depth / section.web_thickness, epsilon, web, norm)?;
    let flange_reduction = if classification.flange_class == 4 { norm.steel_plate_reduction(SteelPlate::Outstand, flange_slenderness)? } else { 1.0 };
    let web_reduction = if classification.web_class == 4 { norm.steel_plate_reduction(web, web_slenderness)? } else { 1.0 };
    let gross_area = section.web_clear_depth * section.web_thickness + 2.0 * section.flange_thickness * (section.web_thickness + 2.0 * section.flange_outstand);
    let effective_area = section.web_clear_depth * section.web_thickness * web_reduction
        + 2.0 * section.flange_thickness * (section.web_thickness + 2.0 * section.flange_outstand * flange_reduction);
    Ok(SteelEffectiveArea { classification, gross_area, effective_area, flange_slenderness, web_slenderness, flange_reduction, web_reduction })
}

/// Normalised slenderness of a plate, from its width over its thickness.
fn plate_slenderness(ratio: f64, epsilon: f64, plate: SteelPlate, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    Ok(ratio / (norm.steel_reference()?.plate_slenderness * epsilon * norm.steel_plate_buckling_coefficient(plate)?.sqrt()))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelEffectiveBending {
    pub classification: SteelClassification,
    pub gross_inertia: f64,
    pub gross_section_modulus: f64,
    pub effective_area: f64,
    pub effective_inertia: f64,
    pub effective_section_modulus: f64,
    pub neutral_axis: f64,
    pub centroid_shift: f64,
    pub web_stress_ratio: f64,
    pub web_slenderness: f64,
    pub flange_reduction: f64,
    pub web_reduction: f64,
}

#[derive(Clone, Copy)]
struct Rectangle {
    width: f64,
    bottom: f64,
    top: f64,
}

struct EffectiveLayout {
    rectangles: Vec<Rectangle>,
    axial_resultant: f64,
    stress_ratio: f64,
    slenderness: f64,
    reduction: f64,
}

pub fn effective_i_section_bending(section: &IPlateSection, yield_strength: f64, norm: &dyn NormPlugin) -> Result<SteelEffectiveBending, AnalysisError> {
    let classification = classify_i_section(section, yield_strength, PlateStress::Bending, norm)?;
    let epsilon = classification.epsilon;
    let height = section.web_clear_depth + 2.0 * section.flange_thickness;
    let mid_height = height / 2.0;
    let gross_rectangles = bending_rectangles(section, mid_height, 1.0, 1.0, norm.steel_effective_edge_share()?);
    let gross_inertia = inertia(&gross_rectangles, mid_height);
    let gross_section_modulus = gross_inertia / mid_height;
    let flange_slenderness = plate_slenderness(section.flange_outstand / section.flange_thickness, epsilon, SteelPlate::Outstand, norm)?;
    let flange_reduction = if classification.flange_class == 4 { norm.steel_plate_reduction(SteelPlate::Outstand, flange_slenderness)? } else { 1.0 };

    let mut neutral_axis = mid_height;
    let mut layout = effective_layout(section, neutral_axis, flange_reduction, classification.web_class == 4, epsilon, norm)?;
    if classification.flange_class == 4 || classification.web_class == 4 {
        let mut low = section.flange_thickness;
        let mut high = mid_height;
        let mut low_resultant = effective_layout(section, low, flange_reduction, classification.web_class == 4, epsilon, norm)?.axial_resultant;
        for _ in 0..100 {
            if (high - low) < 1.0e-10 || layout.axial_resultant.abs() < 1.0e-14 {
                break;
            }
            neutral_axis = (low + high) / 2.0;
            layout = effective_layout(section, neutral_axis, flange_reduction, classification.web_class == 4, epsilon, norm)?;
            if (layout.axial_resultant > 0.0) == (low_resultant > 0.0) {
                low = neutral_axis;
                low_resultant = layout.axial_resultant;
            } else {
                high = neutral_axis;
            }
        }
        neutral_axis = (low + high) / 2.0;
        layout = effective_layout(section, neutral_axis, flange_reduction, classification.web_class == 4, epsilon, norm)?;
    }
    if !layout.axial_resultant.is_finite() {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let effective_inertia = inertia(&layout.rectangles, neutral_axis);
    let effective_section_modulus = effective_inertia / neutral_axis.max(height - neutral_axis);
    let effective_area = area(&layout.rectangles);
    if !effective_inertia.is_finite() || !effective_section_modulus.is_finite() || effective_section_modulus <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    Ok(SteelEffectiveBending {
        classification,
        gross_inertia,
        gross_section_modulus,
        effective_area,
        effective_inertia,
        effective_section_modulus,
        neutral_axis,
        centroid_shift: neutral_axis - mid_height,
        web_stress_ratio: layout.stress_ratio,
        web_slenderness: layout.slenderness,
        flange_reduction,
        web_reduction: layout.reduction,
    })
}

fn effective_layout(
    section: &IPlateSection,
    neutral_axis: f64,
    flange_reduction: f64,
    reduce_web: bool,
    epsilon: f64,
    norm: &dyn NormPlugin,
) -> Result<EffectiveLayout, AnalysisError> {
    let compressed_depth = (section.flange_thickness + section.web_clear_depth - neutral_axis).clamp(0.0, section.web_clear_depth);
    if compressed_depth <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let stress_ratio = 1.0 - section.web_clear_depth / compressed_depth;
    let web = SteelPlate::Internal { compressed: compressed_depth / section.web_clear_depth, stress_ratio };
    let slenderness = plate_slenderness(section.web_clear_depth / section.web_thickness, epsilon, web, norm)?;
    let reduction = if reduce_web { norm.steel_plate_reduction(web, slenderness)? } else { 1.0 };
    let rectangles = bending_rectangles(section, neutral_axis, flange_reduction, reduction, norm.steel_effective_edge_share()?);
    let axial_resultant = rectangles
        .iter()
        .map(|rectangle| rectangle.width * ((rectangle.top.powi(2) - rectangle.bottom.powi(2)) / 2.0 - neutral_axis * (rectangle.top - rectangle.bottom)))
        .sum();
    Ok(EffectiveLayout { rectangles, axial_resultant, stress_ratio, slenderness, reduction })
}

fn bending_rectangles(section: &IPlateSection, neutral_axis: f64, flange_reduction: f64, web_reduction: f64, edge_share: f64) -> Vec<Rectangle> {
    let tf = section.flange_thickness;
    let hw = section.web_clear_depth;
    let tw = section.web_thickness;
    let gross_flange_width = tw + 2.0 * section.flange_outstand;
    let compressed_depth = (tf + hw - neutral_axis).clamp(0.0, hw);
    let effective_compressed_depth = compressed_depth * web_reduction;
    let edge_zone = edge_share * effective_compressed_depth;
    let neutral_zone = (1.0 - edge_share) * effective_compressed_depth;
    vec![
        Rectangle { width: gross_flange_width, bottom: 0.0, top: tf },
        Rectangle { width: tw, bottom: tf, top: neutral_axis },
        Rectangle { width: tw, bottom: neutral_axis, top: neutral_axis + neutral_zone },
        Rectangle { width: tw, bottom: tf + hw - edge_zone, top: tf + hw },
        Rectangle { width: gross_flange_width - 2.0 * section.flange_outstand * (1.0 - flange_reduction), bottom: tf + hw, top: tf + hw + tf },
    ]
}

fn area(rectangles: &[Rectangle]) -> f64 {
    rectangles.iter().map(|rectangle| rectangle.width * (rectangle.top - rectangle.bottom)).sum()
}

fn inertia(rectangles: &[Rectangle], neutral_axis: f64) -> f64 {
    rectangles.iter().map(|rectangle| rectangle.width * ((rectangle.top - neutral_axis).powi(3) - (rectangle.bottom - neutral_axis).powi(3)) / 3.0).sum()
}
