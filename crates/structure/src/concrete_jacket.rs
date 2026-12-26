// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Existing columns with a jacket of reinforced concrete all round. The member has the section, the material, the cover and the bars of
//! the jacketed column: the analysis reads its stiffness and its weight from them. What was there before is told here.

use crate::deflection::NoLine;
use crate::i18n::{tr, trf};
use crate::rc_bending_report::BendingSection;
use crate::verification::{confidence_factor, factored_material, missing, push_entry, rc_bars, rc_layers, rc_materials, value};
use crate::{
    AnalysisError, AnalysisModel, MaterialData, Member, MemberForces, MemberKind, PolygonBar, PolygonRcSection, ProfileKind, RcMaterials, RcShearReinforcement,
    RebarLayerData, SectionShape, UnverifiedReason, VerificationCase, VerificationKind, VerificationLimitState, VerificationReport, check_rc_shear,
};
use bimopen_structure_norm_api::{ConcreteJacketRule, NormPlugin};
use serde::{Deserialize, Serialize};

/// The column inside a jacket. Zero means not given.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ConcreteJacketData {
    /// Of the jacket, the same on the four sides.
    pub thickness: f64,
    /// Mean strengths of the old concrete and of its bars.
    pub concrete_strength: f64,
    pub yield_strength: f64,
    /// Bars, cover and stirrups of the old column, in its own section.
    pub longitudinal: Vec<RebarLayerData>,
    pub cover: f64,
    pub shear: RcShearReinforcement,
    /// Compression of the permanent loads there when the jacket was made, N.
    pub permanent_compression: Option<f64>,
    /// The two concretes differ little: the strength of the new one counts all over the section, and not the lesser of the two.
    pub alike_concretes: bool,
}

pub(crate) fn has_jacket(model: &AnalysisModel, member: usize) -> bool {
    model.member_verification.get(&member).is_some_and(|design| design.concrete_jacket.is_some())
}

/// For the checks that say nothing of a jacketed column.
pub(crate) fn no_rule(member: &Member) -> UnverifiedReason {
    let message = trf("{element}: verifica non prevista per un pilastro con camicia in cemento armato", &[("element", &member.name)]);
    UnverifiedReason::Refused { message }
}

pub(crate) struct JacketedColumn<'a> {
    model: &'a AnalysisModel,
    member: usize,
    data: &'a ConcreteJacketData,
    /// Of the jacket.
    material: &'a MaterialData,
    permanent: f64,
    whole: SectionShape,
    old: SectionShape,
    old_materials: RcMaterials,
    pub(crate) rule: ConcreteJacketRule,
}

impl<'a> JacketedColumn<'a> {
    pub(crate) fn of(model: &'a AnalysisModel, member_index: usize, norm: &dyn NormPlugin) -> Result<Option<Self>, NoLine> {
        let Some(data) = model.member_verification.get(&member_index).and_then(|design| design.concrete_jacket.as_ref()) else { return Ok(None) };
        let member = &model.members[member_index];
        if member.kind != MemberKind::Column {
            let message = trf("{element}: la camicia in cemento armato è verificata solo sui pilastri", &[("element", &member.name)]);
            return Err(UnverifiedReason::Refused { message }.into());
        }
        let material = factored_material(model, member)?;
        let whole = SectionShape::of(model, member.section).ok_or(UnverifiedReason::UnknownShape)?;
        if whole.kind != ProfileKind::Rectangle {
            return Err(UnverifiedReason::ShapeNotCovered.into());
        }
        let [width, height] = [whole.width, whole.height].map(|side| side - 2.0 * data.thickness);
        if !(data.thickness > 0.0 && width > 0.0 && height > 0.0) {
            return Err(missing(member, "spessore della camicia in cemento armato").into());
        }
        if !(data.concrete_strength > 0.0 && data.yield_strength > 0.0 && data.cover > 0.0) || data.longitudinal.is_empty() {
            return Err(missing(member, "resistenze, copriferro e barre del pilastro dentro la camicia").into());
        }
        if !model.project.existing_building.enabled {
            return Err(missing(member, "edificio esistente, per la camicia in cemento armato").into());
        }
        let permanent = data.permanent_compression.filter(|force| force.is_finite() && *force >= 0.0);
        let permanent = permanent.ok_or_else(|| missing(member, "compressione permanente presente alla posa della camicia"))?;
        let outline = crate::section_shape::outline(ProfileKind::Rectangle, height, width, 0.0, 0.0);
        let old = SectionShape { height, width, outline, area: width * height, ..whole.clone() };
        let mut found = Self {
            model,
            member: member_index,
            data,
            material,
            permanent,
            whole,
            old,
            old_materials: RcMaterials::default(),
            rule: norm.concrete_jacket().map_err(AnalysisError::from)?,
        };
        found.old_materials = rc_materials(model, &found.old_material(), norm).map_err(AnalysisError::from)?;
        Ok(Some(found))
    }

    /// The old concrete and its bars, with the partial factors of the jacket.
    fn old_material(&self) -> MaterialData {
        let (concrete_strength, yield_strength) = (self.data.concrete_strength, self.data.yield_strength);
        MaterialData { concrete_strength, yield_strength, existing_material: true, confidence_factor_override: None, ..*self.material }
    }

    /// A mean strength of the old column over its confidence factor.
    fn old_strength(&self, mean: f64) -> f64 {
        mean / confidence_factor(self.model, &self.old_material())
    }

    pub(crate) fn old_bars(&self) -> Vec<PolygonBar> {
        rc_bars(&self.old, &self.data.longitudinal, self.data.cover + self.data.shear.stirrup_bar_diameter())
    }

    /// The compressions under which the whole section is checked: the one of the analysis, and without what the old part had already. A
    /// domain is convex, and has in it what lies between.
    pub(crate) fn compressions(&self, compression: f64) -> Vec<f64> {
        let mut found = vec![compression];
        if self.rule.permanent_on_existing && self.permanent > 0.0 {
            found.push(compression - self.permanent);
        }
        found
    }

    /// For the rotations of the chord: the old strengths without partial factors, the new ones of design. Bars keep their area, all as
    /// strong as the weaker: neither the yield moment nor its curvature is over the true one.
    pub(crate) fn chord_materials(&self, norm: &dyn NormPlugin) -> Result<RcMaterials, AnalysisError> {
        let new = rc_materials(self.model, self.material, norm)?;
        let concrete = self.old_strength(self.data.concrete_strength);
        let weaker = !self.data.alike_concretes && concrete < new.concrete_design_strength;
        let concrete = if weaker { RcMaterials { concrete_design_strength: concrete, ..self.old_materials } } else { new };
        Ok(RcMaterials { steel_design_strength: new.steel_design_strength.min(self.old_strength(self.data.yield_strength)), ..concrete })
    }

    /// The layers of the old bars, for their diameters.
    pub(crate) fn old_layers(&self) -> &[RebarLayerData] {
        &self.data.longitudinal
    }

    /// The whole section with one strength of the bars, the greater: the area of the others is less by as much as they are weaker, and
    /// their force is never over the true one.
    pub(crate) fn section(&self, station: f64, norm: &dyn NormPlugin) -> Result<(PolygonRcSection, RcMaterials), NoLine> {
        let model = self.model;
        let reinforcement = model.member_reinforcement(self.member);
        let layers = reinforcement.layers_at(station / self.length());
        let member = &model.members[self.member];
        if layers.is_empty() {
            return Err(missing(member, "armatura longitudinale della camicia").into());
        }
        let new = rc_materials(model, self.material, norm).map_err(AnalysisError::from)?;
        let concrete =
            if self.data.alike_concretes || new.concrete_design_strength <= self.old_materials.concrete_design_strength { new } else { self.old_materials };
        let old_bars =
            if self.rule.old_bars_factored_in_bending { self.old_materials.steel_design_strength } else { self.old_strength(self.data.yield_strength) };
        let strengths = [new.steel_design_strength, old_bars];
        let steel_design_strength = strengths[0].max(strengths[1]);
        let cover = model.member_cover(self.member, norm).map_err(AnalysisError::from)?;
        let bars = rc_bars(&self.whole, &layers, cover + reinforcement.shear.stirrup_bar_diameter());
        let scaled =
            |bars: Vec<PolygonBar>, strength: f64| bars.into_iter().map(move |bar| PolygonBar { area: bar.area * strength / steel_design_strength, ..bar });
        let bars = scaled(bars, strengths[0]).chain(scaled(self.old_bars(), strengths[1])).collect();
        Ok((PolygonRcSection { outline: self.whole.outline.clone(), bars }, RcMaterials { steel_design_strength, ..concrete }))
    }

    /// Bending and shear of the whole section, and the old one under what it carries alone; the other checks have no rule for a jacket.
    pub(crate) fn verify(
        &self,
        (case, limit_state, station): (VerificationCase, VerificationLimitState, f64),
        length: f64,
        forces: MemberForces,
        report: &mut VerificationReport,
        norm: &dyn NormPlugin,
    ) -> Result<(), NoLine> {
        let member = &self.model.members[self.member];
        if limit_state.is_service() {
            return Err(no_rule(member).into());
        }
        let place = (Some(self.member), None, member.name.as_str());
        if self.model.project.member_wrappings.contains_key(&self.member) {
            let message = trf("{element}: fasciatura sopra una camicia in cemento armato non considerata", &[("element", &member.name)]);
            report.cannot_verify(self.member, case, limit_state, VerificationKind::RcFlexure, UnverifiedReason::Refused { message });
        }
        let (section, materials) = self.section(station, norm)?;
        let bending = BendingSection {
            member: self.member,
            case,
            limit_state,
            station,
            section: &section,
            materials: &materials,
            confined: None,
            share: self.rule.bending,
        };
        let moments = [forces.moment_y, forces.moment_z];
        let given = self.model.member_verification.get(&self.member).and_then(|design| design.rc_stability).map(|stability| stability.effective_length);
        for (compression, formula) in self
            .compressions(-forces.axial)
            .into_iter()
            .zip([tr("Sezione con la camicia: N–M"), tr("Sezione con la camicia: N–M senza il permanente del nucleo")])
        {
            let answer = bending.check(report, compression, moments, formula);
            report.answered(place, case, limit_state, VerificationKind::RcFlexure, answer)?;
            if compression > 0.0 {
                let answer = bending.least_eccentricity(report, compression, moments, given.unwrap_or(length), norm);
                report.answered(place, case, limit_state, VerificationKind::RcFlexure, answer)?;
            }
        }
        if self.rule.permanent_on_existing && station == 0.0 {
            let section = PolygonRcSection { outline: self.old.outline.clone(), bars: self.old_bars() };
            let old = BendingSection { section: &section, materials: &self.old_materials, share: 1.0, ..bending };
            let answer = old.check(report, self.permanent, [0.0; 2], tr("Nucleo dentro la camicia: permanente presente alla posa"));
            report.answered(place, case, limit_state, VerificationKind::RcFlexure, answer)?;
        }
        let answer = self.shear((case, limit_state, station), &section, &materials, forces, report, norm);
        report.answered(place, case, limit_state, VerificationKind::RcShear, answer)?;
        let answer = norm.concrete_jacket_thickness(self.data.thickness, self.reach(station, norm)?).map_err(AnalysisError::from);
        if let Some(check) = report.answered(place, case, limit_state, VerificationKind::RcDetailing, answer)? {
            let place = crate::rc_detailing_report::Place { model: self.model, member: self.member, case, limit_state, station };
            place.push_one(report, VerificationKind::RcDetailing, &check);
        }
        // The limits of the bars are of a column of one casting.
        report.cannot_verify(self.member, case, limit_state, VerificationKind::RcDetailing, no_rule(member));
        Err(no_rule(member).into())
    }

    /// How far from the face of the jacket its bars go, inside their cover and stirrups.
    fn reach(&self, station: f64, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
        let reinforcement = self.model.member_reinforcement(self.member);
        let layers = reinforcement.layers_at(station / self.length());
        let inset = self.model.member_cover(self.member, norm)? + reinforcement.shear.stirrup_bar_diameter();
        let bars = rc_bars(&self.whole, &layers, inset);
        let diameters = layers.iter().flat_map(|layer| std::iter::repeat_n(layer.diameter, layer.count as usize));
        let from_face = |bar: &PolygonBar| (self.whole.width / 2.0 - bar.x.abs()).min(self.whole.height / 2.0 - bar.y.abs());
        Ok(bars.iter().zip(diameters).map(|(bar, diameter)| (from_face(bar) + diameter / 2.0).max(inset + diameter)).fold(0.0, f64::max))
    }

    /// The stirrups of both, those of the old column over its own depth.
    fn shear(
        &self,
        (case, limit_state, station): (VerificationCase, VerificationLimitState, f64),
        section: &PolygonRcSection,
        materials: &RcMaterials,
        forces: MemberForces,
        report: &mut VerificationReport,
        norm: &dyn NormPlugin,
    ) -> Result<(), AnalysisError> {
        let new = self.model.member_reinforcement(self.member).shear_at(station / self.length());
        if !(new.area > 0.0 && new.spacing > 0.0) {
            return Err(missing(&self.model.members[self.member], "staffe della camicia"));
        }
        let old = self.data.shear;
        // Strength of the bars of a metre of column.
        let steel = rc_materials(self.model, self.material, norm)?.steel_design_strength;
        let strengths = [steel, self.old_materials.steel_design_strength];
        let upright = |stirrups: &RcShearReinforcement| stirrups.angle_degrees == 90.0 && stirrups.area > 0.0 && stirrups.spacing > 0.0;
        let old_ties = if upright(&new) && upright(&old) { old.area / old.spacing * strengths[1] } else { 0.0 };
        let depth = |bars: &[PolygonBar], [width, height]: [f64; 2], axis: usize| {
            rc_layers(width, height, bars, axis).reinforcement.iter().map(|layer| layer.depth.max(height - layer.depth)).fold(0.0, f64::max)
        };
        let check = |axis: usize, demand: f64, compression: f64| {
            let sides = |shape: &SectionShape| if axis == 1 { [shape.width, shape.height] } else { [shape.height, shape.width] };
            let [width, height] = sides(&self.whole);
            let whole = depth(&section.bars, sides(&self.whole), axis);
            let share = depth(&self.old_bars(), sides(&self.old), axis) / whole;
            let area = (new.area / new.spacing * strengths[0] + old_ties * share) / materials.steel_design_strength;
            let layered = crate::RectangularRcSection { width, height, reinforcement: vec![crate::RebarLayer { area: 1.0e-4, depth: whole }] };
            let ties = RcShearReinforcement { area, spacing: 1.0, bent_bars: None, ..new };
            check_rc_shear(&layered, materials, &ties, compression, demand, norm).map(|check| self.rule.shear * check.capacity)
        };
        let mut worst: Option<(f64, [f64; 2])> = None;
        for compression in self.compressions(-forces.axial) {
            let capacities = [check(1, forces.shear_z, compression)?, check(0, forces.shear_y, compression)?];
            let utilization = (forces.shear_z / capacities[0]).hypot(forces.shear_y / capacities[1]);
            if worst.is_none_or(|(least, held)| utilization > least || utilization == least && capacities[0] < held[0]) {
                worst = Some((utilization, capacities));
            }
        }
        let Some((utilization, [along_z, along_y])) = worst else { return Ok(()) };
        let mut values = vec![value("V [N]", forces.shear_y.hypot(forces.shear_z)), value("V capacità [N]", along_z)];
        if forces.shear_y != 0.0 {
            values.push(value("Vy capacità [N]", along_y));
        }
        let kind = VerificationKind::RcShear;
        push_entry(report, self.member, case, limit_state, station, kind, utilization, utilization <= 1.0, tr("Sezione con la camicia: taglio"), values);
        Ok(())
    }

    fn length(&self) -> f64 {
        crate::steel_bracing::length_of(self.model, self.member)
    }
}
