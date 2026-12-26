// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Buckling of steel members in compression and biaxial bending, their slenderness and the shear buckling of their web.

use crate::{
    AnalysisError, EntityKind, IPlateSection, SteelBucklingCurve, SteelMaterial, SteelShearPanel, SteelStabilityCheck, SteelStabilitySection,
    check_steel_stability, steel::steel_epsilon, transverse_shear_buckling_coefficient,
};
use bimopen_structure_norm_api::{NormPlugin, SteelBeamColumnRatios};
use serde::{Deserialize, Serialize};

/// Pairs are about the strong axis y, then the weak axis z, both principal.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SteelBeamColumnInput {
    pub area: f64,
    pub radii_of_gyration: [f64; 2],
    /// Plastic moduli in classes 1 and 2, elastic ones in class 3.
    pub section_moduli: [f64; 2],
    pub section_class: u8,
    pub elastic_modulus: f64,
    pub effective_lengths: [f64; 2],
    pub curves: [SteelBucklingCurve; 2],
    /// χLT on the moment about the strong axis; 1 on the other and when torsional displacements are prevented.
    pub lateral_reductions: [f64; 2],
    /// Positive in compression.
    pub axial_compression: f64,
    /// See [`steel_equivalent_moment`] and [`steel_equivalent_moment_linear`].
    pub equivalent_moments: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelBeamColumnCheck {
    pub axes: [SteelStabilityCheck; 2],
    pub minimum_reduction: f64,
    pub axial_term: f64,
    pub moment_terms: [f64; 2],
    pub utilization: f64,
    pub satisfied: bool,
}

/// Buckling in compression and biaxial bending. The safety factor of the material is γM1.
/// Class 4 is refused: it has no moduli here.
pub fn check_steel_beam_column(input: &SteelBeamColumnInput, material: &SteelMaterial, norm: &dyn NormPlugin) -> Result<SteelBeamColumnCheck, AnalysisError> {
    let valid = input.section_moduli.iter().all(|value| value.is_finite() && *value > 0.0)
        && (1..=3).contains(&input.section_class)
        && input.lateral_reductions.iter().all(|reduction| *reduction > 0.0 && *reduction <= 1.0)
        && input.axial_compression.is_finite()
        && input.axial_compression >= 0.0
        && input.equivalent_moments.iter().all(|moment| moment.is_finite());
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let axis = |index: usize| {
        let section = SteelStabilitySection { area: input.area, radius_of_gyration: input.radii_of_gyration[index], elastic_modulus: input.elastic_modulus };
        check_steel_stability(&section, material, input.curves[index], input.effective_lengths[index], input.axial_compression, norm)
    };
    let axes = [axis(0)?, axis(1)?];
    let minimum_reduction = axes[0].reduction_factor.min(axes[1].reduction_factor);
    let resistance = |index: usize| input.lateral_reductions[index] * material.yield_strength * input.section_moduli[index];
    let interaction = norm.steel_beam_column(SteelBeamColumnRatios {
        axial: input.axial_compression / axes[0].capacity.min(axes[1].capacity),
        bending: input.equivalent_moments.map(|moment| moment.abs() * material.safety_factor),
        bending_resistances: [resistance(0), resistance(1)],
        critical: axes.map(|axis| input.axial_compression / axis.critical_load),
    })?;
    let utilization = interaction.utilization;
    Ok(SteelBeamColumnCheck {
        axes,
        minimum_reduction,
        axial_term: interaction.axial_term,
        moment_terms: interaction.moment_terms,
        utilization,
        satisfied: utilization <= 1.0,
    })
}

/// Equivalent moment of a diagram given as (station, moment) in order along the member.
pub fn steel_equivalent_moment(diagram: &[(f64, f64)], norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    let length = diagram.last().zip(diagram.first()).map_or(0.0, |(last, first)| last.0 - first.0);
    let ordered = diagram.windows(2).all(|pair| pair[1].0 >= pair[0].0);
    if !length.is_finite() || length <= 0.0 || !ordered || !diagram.iter().all(|point| point.1.is_finite()) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let mean = diagram.windows(2).map(|pair| (pair[1].0 - pair[0].0) * (pair[0].1 + pair[1].1) / 2.0).sum::<f64>() / length;
    let greatest = diagram.iter().map(|point| point.1.abs()).fold(0.0, f64::max);
    Ok(norm.steel_equivalent_moment(mean, greatest)?)
}

/// Equivalent moment of a member held at its ends under end moments alone. The ordinates are those of the
/// diagram, of one sign when the same side is in tension.
pub fn steel_equivalent_moment_linear(start: f64, end: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    let (greater, lesser) = if start.abs() >= end.abs() { (start, end) } else { (end, start) };
    Ok(norm.steel_equivalent_end_moment(greater, lesser)?)
}

/// Critical moment of a doubly symmetric I or H: the elastic one under uniform moment, times the factor of the code.
pub fn steel_critical_moment(
    elastic_modulus: f64,
    shear_modulus: f64,
    weak_inertia: f64,
    torsion_constant: f64,
    warping_constant: f64,
    restraint_distance: f64,
    norm: &dyn NormPlugin,
) -> Result<f64, AnalysisError> {
    let positive =
        [elastic_modulus, shear_modulus, weak_inertia, torsion_constant, restraint_distance].into_iter().all(|value| value.is_finite() && value > 0.0);
    if !positive || !warping_constant.is_finite() || warping_constant < 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    let (lateral, torsion, wave) = (elastic_modulus * weak_inertia, shear_modulus * torsion_constant, std::f64::consts::PI / restraint_distance);
    let factor = norm.steel_critical_moment_factor()?;
    Ok(factor * wave * (lateral * torsion).sqrt() * (1.0 + wave.powi(2) * elastic_modulus * warping_constant / torsion).sqrt())
}

/// Warping constant of an I or H with equal flanges: each flange bends in its plane, Iω = Iz·(h − tf)²/4.
pub fn steel_i_warping_constant(weak_inertia: f64, height: f64, flange_thickness: f64) -> f64 {
    weak_inertia * (height - flange_thickness).powi(2) / 4.0
}

/// Buckling of a member about one axis.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SteelAxisBuckling {
    pub effective_length: f64,
    pub curve: SteelBucklingCurve,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SteelMemberRole {
    #[default]
    Primary,
    Secondary,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelSlendernessCheck {
    pub slenderness: [f64; 2],
    pub limit: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

/// λ = l0/i of a compressed member within the limit of its role.
pub fn check_steel_slenderness(
    effective_lengths: [f64; 2],
    radii_of_gyration: [f64; 2],
    role: SteelMemberRole,
    norm: &dyn NormPlugin,
) -> Result<SteelSlendernessCheck, AnalysisError> {
    if !effective_lengths.iter().chain(&radii_of_gyration).all(|value| value.is_finite() && *value > 0.0) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Member, index: 0 });
    }
    let slenderness = [effective_lengths[0] / radii_of_gyration[0], effective_lengths[1] / radii_of_gyration[1]];
    let limit = norm.steel_slenderness_limit(role == SteelMemberRole::Secondary)?;
    let utilization = slenderness[0].max(slenderness[1]) / limit;
    Ok(SteelSlendernessCheck { slenderness, limit, utilization, satisfied: utilization <= 1.0 })
}

/// With η = 1: an unstiffened web more slender than this needs the shear-buckling check.
pub fn steel_web_shear_buckling_due(web_height: f64, web_thickness: f64, yield_strength: f64, norm: &dyn NormPlugin) -> Result<bool, AnalysisError> {
    Ok(web_height / web_thickness > unstiffened_web_limit(yield_strength, norm)?)
}

/// Height over thickness, with η = 1, above which an unstiffened web buckles by shear.
pub(crate) fn unstiffened_web_limit(yield_strength: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
    Ok(norm.steel_web_slenderness_limit(1.0, None)? * steel_epsilon(yield_strength, norm)?)
}

/// The panel for `check_steel_shear_panel` of an I web without intermediate stiffeners, as long as the beam:
/// η = 1, end posts not rigid. ν zero is not given: the check asks it to the code. None when the web is too stocky to buckle.
pub fn steel_unstiffened_web_panel(
    plates: &IPlateSection,
    length: f64,
    elastic_modulus: f64,
    poisson: f64,
    material: &SteelMaterial,
    norm: &dyn NormPlugin,
) -> Result<Option<SteelShearPanel>, AnalysisError> {
    let (tf, hw, tw) = (plates.flange_thickness, plates.web_clear_depth, plates.web_thickness);
    let positive = [plates.flange_outstand, tf, hw, tw, length, elastic_modulus, material.yield_strength];
    if !positive.into_iter().all(|value| value.is_finite() && value > 0.0) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 });
    }
    if !steel_web_shear_buckling_due(hw, tw, material.yield_strength, norm)? {
        return Ok(None);
    }
    let epsilon = steel_epsilon(material.yield_strength, norm)?;
    let flange_width = tw + 2.0 * plates.flange_outstand.min(norm.steel_web_flange_outstand()? * epsilon * tf);
    let flange_area = flange_width * tf;
    Ok(Some(SteelShearPanel {
        web_height: hw,
        web_thickness: tw,
        panel_width: length,
        flange_width,
        flange_thickness: tf,
        flange_area_top: flange_area,
        flange_area_bottom: flange_area,
        elastic_modulus,
        poisson,
        buckling_coefficient: transverse_shear_buckling_coefficient(hw, length, norm)?,
        eta: 1.0,
        rigid_support: false,
        stiffened: false,
        longitudinal_stiffener_count: 0,
        longitudinal_inertia: 0.0,
        flange_moment_characteristic: flange_area * material.yield_strength * (hw + tf),
    }))
}
