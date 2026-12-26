// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Capacity design of a moment-resisting steel frame, whose hinges form at the ends of its beams, in SI units.

use crate::i18n::{tr, trf};
use crate::member_stability_report::about;
use crate::rc_detailing_report::column_foot;
use crate::steel_bracing::{DissipativeFrame, EndHinge, Growth, Sections, SeismicShare, about_vertical, across, is_steel, length_of, on_plan};
use crate::verification::{SteelBending, confidence_factor, missing, steel_bending, value};
use crate::{AnalysisError, AnalysisModel, MemberForces, MemberKind, SectionShape, SteelMaterial, UnverifiedReason, V3, VerificationKind};
use bimopen_structure_norm_api::{CapacityProtected, DissipativeSteelMember, NormPlugin, SteelPanelPlates};
use std::collections::{BTreeMap, BTreeSet};

/// The end of a beam where a hinge is expected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Hinge {
    pub beam: usize,
    /// 0 or 1.
    pub end: usize,
}

const KINDS: [VerificationKind; 4] =
    [VerificationKind::SteelFrameBeam, VerificationKind::SteelFrameColumn, VerificationKind::SteelBeamJoint, VerificationKind::SteelNodePanel];

/// Every steel beam fixed to a steel column; in the plane of a bracing, which takes the earthquake, only the beams that the data call dissipative.
pub(crate) fn hinges(model: &AnalysisModel) -> Vec<Hinge> {
    let design = |member: usize| model.member_verification.get(&member);
    let linked = |member: usize| design(member).is_some_and(|design| design.steel_link.is_some());
    let bracing: Vec<V3> = (0..model.members.len())
        .filter(|index| is_steel(model, *index) && (model.members[*index].kind == MemberKind::Brace || linked(*index)))
        .filter_map(|index| on_plan(model, index))
        .collect();
    let mut hinges = Vec::new();
    for (beam, member) in model.members.iter().enumerate() {
        if member.kind != MemberKind::Beam || !is_steel(model, beam) || linked(beam) {
            continue;
        }
        let braced = on_plan(model, beam).is_some_and(|along| bracing.iter().any(|other| other.dot(along).abs() > 0.9));
        if braced && design(beam).is_none_or(|design| design.steel_ductility.is_none()) {
            continue;
        }
        let axis = about_vertical(model, beam);
        let fixed = [member.start, member.end].map(|node| column_at(model, node).is_some());
        hinges.extend([0, 1].into_iter().filter(|end| fixed[*end] && !member.releases[*end][1 + axis]).map(|end| Hinge { beam, end }));
    }
    hinges
}

/// The steel column under a node, or the one above it, that a beam can turn.
fn column_at(model: &AnalysisModel, node: usize) -> Option<usize> {
    let columns = model.members.iter().enumerate().filter(|(index, member)| {
        let end = usize::from(member.end == node);
        let turned = !(member.releases[end][1] && member.releases[end][2]);
        member.kind == MemberKind::Column && [member.start, member.end].contains(&node) && turned && is_steel(model, *index)
    });
    let height = |member: &crate::Member| model.nodes[member.start].position.z + model.nodes[member.end].position.z;
    columns.min_by(|(_, a), (_, b)| height(a).total_cmp(&height(b))).map(|(index, _)| index)
}

/// Mpl,Rd of a beam in the vertical plane, whatever its class.
fn beam_moment(model: &AnalysisModel, beam: usize, norm: &dyn NormPlugin) -> Result<f64, UnverifiedReason> {
    let bending = steel_bending(model, beam, MemberForces::default(), norm)?;
    Ok(bending.moduli[about_vertical(model, beam)].clone()? * bending.strength)
}

/// For each beam that the earthquake bends, its least overstrength by the code and the least growth of the earthquake that makes a hinge of
/// one of its ends; `whole` and `part` are its forces with the vertical loads and those of the earthquake alone in each of the states.
pub(crate) fn beam_overstrengths<S: Copy>(
    model: &AnalysisModel,
    states: impl Iterator<Item = S> + Clone,
    whole: impl Fn(S, usize, f64) -> Result<MemberForces, AnalysisError>,
    part: impl Fn(S, usize, f64) -> Result<MemberForces, AnalysisError>,
    norm: &dyn NormPlugin,
) -> Result<[BTreeMap<usize, Result<f64, UnverifiedReason>>; 2], AnalysisError> {
    let mut least: [BTreeMap<usize, Result<f64, UnverifiedReason>>; 2] = Default::default();
    for Hinge { beam, end } in hinges(model) {
        let station = if end == 0 { 0.0 } else { length_of(model, beam) };
        let axis = about_vertical(model, beam);
        let rounding = crate::steel_bracing::moment_rounding(model, beam);
        for state in states.clone() {
            let shaken = about(&part(state, beam, station)?, axis);
            if shaken.abs() <= rounding {
                continue;
            }
            let still = about(&whole(state, beam, station)?, axis) - shaken;
            let capacity = beam_moment(model, beam, norm);
            let refused = |refusal: bimopen_structure_norm_api::Refusal| UnverifiedReason::refused(&model.members[beam].name, &refusal.into());
            let own = |capacity: f64| norm.steel_beam_overstrength(capacity, still, shaken).map_err(refused);
            let growth = |capacity: f64| Ok((capacity - still.abs()) / shaken.abs());
            let factors = [capacity.clone().and_then(own), capacity.and_then(growth)];
            for (least, factor) in least.iter_mut().zip(factors) {
                let message = || trf("{element}: i carichi verticali superano la capacità della cerniera", &[("element", &model.members[beam].name)]);
                let factor = factor.and_then(|factor| if factor > 0.0 { Ok(factor) } else { Err(UnverifiedReason::Refused { message: message() }) });
                let kept = match (least.remove(&beam), factor) {
                    (Some(Ok(one)), Ok(other)) => Ok(one.min(other)),
                    (Some(Err(reason)), _) | (_, Err(reason)) => Err(reason),
                    (None, own) => own,
                };
                least.insert(beam, kept);
            }
        }
    }
    Ok(least)
}

/// Shear at a hinge.
struct HingeShear {
    /// Of the vertical loads.
    still: f64,
    /// Of the plastic moments at both ends.
    plastic: f64,
}

impl DissipativeFrame<'_> {
    /// Beams, columns, joints, panels and bases of the frames; a reason for each check when the earthquake is not told from the vertical loads.
    pub(crate) fn moment_frames(
        &mut self,
        seismic: Option<&SeismicShare>,
        forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    ) -> Result<(), AnalysisError> {
        let mut hinges = hinges(self.model);
        let Some(seismic) = seismic else {
            if let Some(first) = hinges.first() {
                self.not_told(first.beam, &KINDS);
            }
            return Ok(());
        };
        hinges.retain(|hinge| seismic.demands.beams.contains_key(&hinge.beam));
        if hinges.is_empty() {
            return Ok(());
        }
        let mut capacities = BTreeMap::new();
        for Hinge { beam, .. } in &hinges {
            capacities.entry(*beam).or_insert_with(|| beam_moment(self.model, *beam, self.norm));
        }
        for hinge in &hinges {
            let shear = self.hinge_shear(*hinge, &hinges, &capacities, seismic, forces_at)?;
            self.beam_end(*hinge, &capacities[&hinge.beam], &shear, seismic, forces_at)?;
            self.beam_joint(*hinge, &capacities[&hinge.beam], &shear);
        }
        for beam in capacities.keys() {
            self.beam_with_a_hinge(*beam, seismic, forces_at)?;
        }
        self.node_panels(&hinges, &capacities);
        let known: Vec<_> = seismic.demands.beams.iter().filter_map(|(beam, own)| Some((*beam, *own.as_ref().ok()?))).collect();
        if known.len() == seismic.demands.beams.len() {
            self.ways_apart(&known, VerificationKind::SteelFrameColumn);
        }
        let overstrength = self.least_of(&seismic.demands.beams);
        for column in self.frame_columns(&hinges) {
            self.frame_column(column, &overstrength, seismic, forces_at)?;
        }
        Ok(())
    }

    /// The columns that go up and down from the nodes of the hinges.
    fn frame_columns(&self, hinges: &[Hinge]) -> BTreeSet<usize> {
        let ends = |member: usize| [self.member(member).start, self.member(member).end];
        let mut nodes: BTreeSet<usize> = hinges.iter().map(|hinge| ends(hinge.beam)[hinge.end]).collect();
        let mut columns = BTreeSet::new();
        loop {
            let next = (0..self.model.members.len()).find(|index| {
                let column = self.member(*index).kind == MemberKind::Column && is_steel(self.model, *index);
                column && !columns.contains(index) && ends(*index).iter().any(|node| nodes.contains(node))
            });
            let Some(next) = next else { return columns };
            columns.insert(next);
            nodes.extend(ends(next));
        }
    }

    /// Between the faces of the columns, with the moment of the hinge at the other support if there is one.
    fn hinge_shear(
        &self,
        hinge: Hinge,
        hinges: &[Hinge],
        capacities: &BTreeMap<usize, Result<f64, UnverifiedReason>>,
        seismic: &SeismicShare,
        forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    ) -> Result<Result<HingeShear, UnverifiedReason>, AnalysisError> {
        let model = self.model;
        let ends = |member: usize| [self.member(member).start, self.member(member).end];
        let position = |node: usize| model.nodes[node].position;
        let first = ends(hinge.beam)[hinge.end];
        let direction = (position(ends(hinge.beam)[1 - hinge.end]) - position(first)).normalized();
        let (mut beam, mut node) = (hinge.beam, ends(hinge.beam)[1 - hinge.end]);
        while !self.meets_column(node) {
            let Some((next, other)) = self.beam_along(node, direction) else { break };
            (beam, node) = (next, other);
        }
        let far = Hinge { beam, end: usize::from(ends(beam)[1] == node) };
        let far = hinges.contains(&far).then_some(far);
        let station = if hinge.end == 0 { 0.0 } else { length_of(model, hinge.beam) };
        let axis = about_vertical(model, hinge.beam);
        let still = across(&forces_at(hinge.beam, station)?, axis) - across(&(seismic.part)(hinge.beam, station)?, axis);
        let plastic = || {
            let mut length = (position(node) - position(first)).len() - self.half_depth(first, direction)?;
            let mut moments = capacities[&hinge.beam].clone()?;
            if let Some(far) = far {
                length -= self.half_depth(node, direction)?;
                moments += capacities[&far.beam].clone()?;
            }
            Ok(moments / length)
        };
        Ok(plastic().map(|plastic| HingeShear { still: still.abs(), plastic }))
    }

    /// From the axis of the column to its face towards a beam.
    fn half_depth(&self, node: usize, direction: V3) -> Result<f64, UnverifiedReason> {
        let Some(column) = column_at(self.model, node) else { return Ok(0.0) };
        let shape = SectionShape::of(self.model, self.member(column).section).ok_or(UnverifiedReason::UnknownShape)?;
        let [_, y, z] = crate::solver::member_axes(self.model, self.member(column));
        Ok(if direction.dot(z).abs() >= direction.dot(y).abs() { shape.height } else { shape.width } / 2.0)
    }

    /// Moment, axial force and shear where the hinge forms.
    fn beam_end(
        &mut self,
        Hinge { beam, end }: Hinge,
        capacity: &Result<f64, UnverifiedReason>,
        shear: &Result<HingeShear, UnverifiedReason>,
        seismic: &SeismicShare,
        forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    ) -> Result<(), AnalysisError> {
        let kind = VerificationKind::SteelFrameBeam;
        let station = if end == 0 { 0.0 } else { length_of(self.model, beam) };
        let axis = about_vertical(self.model, beam);
        let forces = forces_at(beam, station)?;
        let turns = (seismic.hinged)(beam, station)?;
        let ratios = || {
            let limits =
                self.norm.dissipative_steel_shear_ratio().and_then(|shear| Ok((shear, self.norm.dissipative_steel_axial_ratio(DissipativeSteelMember::Beam)?)));
            let (greatest_shear, greatest_axial) = limits.map_err(|refusal| self.refused(beam, &refusal.into()))?;
            let shear = shear.as_ref().map_err(Clone::clone)?;
            let axial = self.plastic_axial(beam).map_err(|error| self.refused(beam, &error))?;
            let across = self.plastic_shear(beam)?[axis];
            let moment = about(&forces, axis).abs() / capacity.clone()?;
            Ok((moment, forces.axial.abs() / axial, greatest_axial, (shear.still + shear.plastic) / across, greatest_shear))
        };
        match ratios() {
            Err(reason) => self.open(beam, kind, reason),
            Ok((moment, axial, greatest_axial, shear, greatest_shear)) => {
                let mut values = vec![value("Momento/capacità plastica [-]", moment), value("Rapporto assiale [-]", axial)];
                values.extend(greatest_axial.map(|greatest| value("Rapporto assiale massimo [-]", greatest)));
                values.extend([value("Rapporto di taglio [-]", shear), value("Rapporto di taglio massimo [-]", greatest_shear)]);
                let utilization = if turns { 0.0 } else { moment }.max(greatest_axial.map_or(0.0, |greatest| axial / greatest)).max(shear / greatest_shear);
                let formula = tr("Telai: momento, sforzo normale e taglio alla cerniera della trave");
                self.push(beam, station, kind, utilization, utilization <= 1.0, formula, values);
            }
        }
        Ok(())
    }

    /// Buckling of the beam when its most stressed hinge forms.
    fn beam_with_a_hinge(
        &mut self,
        beam: usize,
        seismic: &SeismicShare,
        forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    ) -> Result<(), AnalysisError> {
        let kind = VerificationKind::SteelFrameBeam;
        match &seismic.demands.hinges[&beam] {
            Err(reason) => self.open(beam, kind, reason.clone()),
            Ok(own) => {
                let formula = tr("Telai: stabilità della trave con la cerniera plastica");
                let said = vec![value("Amplificazione del sisma [-]", *own)];
                // A hair under the hinge, that rounding would put beyond its capacity.
                self.when_grown(beam, Growth::whole(*own * (1.0 - 1.0e-9)), Sections::None, (kind, formula, said), seismic, forces_at)?;
            }
        }
        Ok(())
    }

    /// The joint of a beam with the column that bears the hinge beside it.
    fn beam_joint(&mut self, Hinge { beam, end }: Hinge, capacity: &Result<f64, UnverifiedReason>, shear: &Result<HingeShear, UnverifiedReason>) {
        let kind = VerificationKind::SteelBeamJoint;
        let station = if end == 0 { 0.0 } else { length_of(self.model, beam) };
        let growth = self.material_growth(beam);
        let joint = self.model.member_verification.get(&beam).and_then(|design| design.steel_joints[end]).unwrap_or_default();
        let moment = growth.clone().and_then(|growth| Ok(growth * capacity.clone()?));
        let shear = growth.and_then(|growth| shear.as_ref().map(|shear| shear.still + growth * shear.plastic).map_err(Clone::clone));
        let units = ["Capacità richiesta [N·m]", "Capacità [N·m]"];
        let formula = tr("Collegamenti trave-colonna: cerniera della trave/capacità a flessione");
        self.joint((beam, station), kind, moment, (joint.moment, "capacità a flessione del collegamento trave-colonna"), units, formula);
        let units = ["Capacità richiesta [N]", "Capacità [N]"];
        let formula = tr("Collegamenti trave-colonna: cerniera della trave/capacità a taglio");
        self.joint((beam, station), kind, shear, (joint.shear, "capacità a taglio del collegamento trave-colonna"), units, formula);
    }

    /// The web of the columns at each node, sheared by the hinges of the beams on both sides.
    fn node_panels(&mut self, hinges: &[Hinge], capacities: &BTreeMap<usize, Result<f64, UnverifiedReason>>) {
        let kind = VerificationKind::SteelNodePanel;
        let ends = |member: usize| [self.model.members[member].start, self.model.members[member].end];
        let mut nodes: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for hinge in hinges {
            nodes.entry(ends(hinge.beam)[hinge.end]).or_default().push(hinge.beam);
        }
        for (node, beams) in nodes {
            let Some(column) = column_at(self.model, node) else { continue };
            let member = self.member(column);
            let station = if member.start == node { 0.0 } else { length_of(self.model, column) };
            let answer = || {
                let shape = SectionShape::of(self.model, member.section).ok_or(UnverifiedReason::UnknownShape)?;
                let plates = shape.i_plates().ok_or(UnverifiedReason::ShapeNotCovered)?;
                let [_, y, z] = crate::solver::member_axes(self.model, member);
                let (mut demand, mut added) = (0.0, None);
                for beam in beams {
                    let end = usize::from(ends(beam)[1] == node);
                    let joint = self.model.member_verification.get(&beam).and_then(|design| design.steel_joints[end]);
                    added = added.or(joint.and_then(|joint| joint.panel_plates));
                    let [start, end] = ends(beam).map(|node| self.model.nodes[node].position);
                    let along = (end - start).normalized();
                    if along.dot(z).abs() < along.dot(y).abs() {
                        let message = trf(
                            "{element}: {other} arriva sull'anima della colonna e il nodo non ha un pannello d'anima da verificare",
                            &[("element", &member.name), ("other", &self.member(beam).name)],
                        );
                        return Err(UnverifiedReason::Refused { message });
                    }
                    let own = SectionShape::of(self.model, self.member(beam).section).ok_or(UnverifiedReason::UnknownShape)?;
                    demand += capacities[&beam].clone()? / (own.height - own.flange);
                }
                let refused = |error: AnalysisError| self.refused(column, &error);
                let yielding = self.plastic_shear(column)?[0];
                let added = added.map(|plates| self.panel_plates(column, &shape, &plates));
                let data = &self.model.project.material_data[&member.material];
                let material = SteelMaterial { yield_strength: data.yield_strength / confidence_factor(self.model, data), safety_factor: data.gamma_m1 };
                let elastic = &self.model.materials[member.material];
                let length = length_of(self.model, column);
                let panel = crate::steel_unstiffened_web_panel(&plates, length, elastic.elastic_modulus, elastic.poisson, &material, self.norm);
                let buckling = panel.map_err(refused)?.map(|panel| crate::check_steel_shear_panel(&panel, &material, Default::default(), self.norm));
                Ok((demand, yielding, added, buckling.transpose().map_err(refused)?.map(|check| check.web_capacity)))
            };
            match answer() {
                Err(reason) => self.open(column, kind, reason),
                Ok((demand, web, added, buckling)) => {
                    let (added, refused) = match added.transpose() {
                        Ok(added) => (added, None),
                        Err(reason) => (None, Some(reason)),
                    };
                    let yielding = web + added.unwrap_or_default();
                    let mut values = vec![value("Taglio nel pannello [N]", demand), value("Capacità plastica [N]", yielding)];
                    values.extend(added.map(|added| value("Capacità dei piatti di rinforzo [N]", added)));
                    values.extend(buckling.map(|buckling| value("Capacità per instabilità [N]", buckling)));
                    let utilization = demand / buckling.map_or(yielding, |buckling| buckling.min(yielding));
                    // Strictly under the capacity.
                    self.push(column, station, kind, utilization, utilization < 1.0, tr("Pannello d'anima del nodo: cerniere delle travi/capacità"), values);
                    // The line above is that of the web alone.
                    if let Some(reason) = refused {
                        self.open(column, kind, reason);
                    }
                }
            }
        }
    }

    /// What the plates on the web of a column add to its plastic shear.
    fn panel_plates(&self, column: usize, shape: &SectionShape, plates: &crate::SteelJointPlates) -> Result<f64, UnverifiedReason> {
        let member = self.member(column);
        let refused = |error: AnalysisError| self.refused(column, &error);
        let inside = plates.width <= shape.height - 2.0 * shape.flange + 1.0e-6;
        if !(plates.thickness.is_finite() && plates.thickness > 0.0 && plates.width > 0.0 && inside) {
            return Err(refused(AnalysisError::InvalidProperties { entity: crate::EntityKind::Member, index: column }));
        }
        let given = SteelPanelPlates { web: shape.web, thickness: plates.thickness, width: plates.width, both_sides: plates.both_sides };
        let area = self.norm.steel_panel_plates(&given).map_err(|refusal| refused(refusal.into()))?;
        let data = crate::verification::factored_material(self.model, member).map_err(refused)?;
        let strength = data.yield_strength / confidence_factor(self.model, data);
        self.norm.steel_plate_shear(area, strength, data.gamma_m0).map_err(|refusal| refused(refusal.into()))
    }

    /// Resistance, buckling and shear of a column when the first beam yields; where its foot is held a hinge is taken to form there, and one at
    /// the top of the last storey where the column yields before the beams and the code lets it.
    fn frame_column(
        &mut self,
        column: usize,
        overstrength: &Result<[f64; 2], UnverifiedReason>,
        seismic: &SeismicShare,
        forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    ) -> Result<(), AnalysisError> {
        let kind = VerificationKind::SteelFrameColumn;
        let foot = self.held_foot(column, seismic)?;
        let [least, material] = match overstrength {
            Ok(factors) => *factors,
            Err(reason) => {
                self.open(column, kind, reason.clone());
                if foot.is_some() {
                    self.open(column, VerificationKind::SteelColumnBase, reason.clone());
                }
                return Ok(());
            }
        };
        let whole = (least * material).max(1.0);
        let mut growth = Growth::whole(whole);
        let mut said = vec![value("Ω minimo [-]", least), value("Amplificazione del sisma [-]", whole)];
        if let Some((station, axis)) = foot {
            let (total, shaken) = (forces_at(column, station)?, (seismic.part)(column, station)?);
            let still = crate::steel_bracing::plus(total, shaken, -1.0);
            let grown = still.axial + whole * shaken.axial;
            let capacity = |axial: f64| column_moment(self.model, column, axis, MemberForces { axial, ..total }, self.norm);
            match capacity(grown).and_then(|hinge| Ok((hinge, hinge.max(capacity(total.axial)?)))) {
                Err(reason) => {
                    self.open(column, VerificationKind::SteelColumnBase, reason.clone());
                    self.open(column, kind, reason);
                    return Ok(());
                }
                Ok((hinge, greatest)) => {
                    // The other end stays at the yielding of the beams.
                    let sense = about(&shaken, axis).signum();
                    let short = hinge - sense * (about(&still, axis) + whole * about(&shaken, axis));
                    let length = length_of(self.model, column);
                    growth.hinges[0] = Some(EndHinge { station, length, axis, added: sense * short, shear: short / length });
                    said.push(value("Momento alla cerniera del piede [N·m]", hinge));
                    self.column_base(column, station, greatest);
                }
            }
        }
        match self.hinge_at_the_top(column, growth, seismic, forces_at)? {
            Err(reason) => {
                self.open(column, kind, reason);
                return Ok(());
            }
            Ok(None) => {}
            Ok(Some((top, hinge))) => {
                growth.hinges[1] = Some(top);
                said.push(value("Momento alla cerniera della sommità [N·m]", hinge));
            }
        }
        let formula = tr("Telai: colonna quando le travi si plasticizzano");
        let sections = Sections::But(growth.hinges.map(|hinge| hinge.map(|hinge| hinge.station)));
        self.when_grown(column, growth, sections, (kind, formula, said), seismic, forces_at)?;
        let limits = self.norm.dissipative_steel_shear_ratio().map_err(|refusal| self.refused(column, &refusal.into()));
        match limits.and_then(|greatest| Ok((greatest, self.plastic_shear(column)?))) {
            Err(reason) => self.open(column, kind, reason),
            Ok((greatest, capacity)) => {
                for station in [0.0, length_of(self.model, column)] {
                    let forces = growth.of(station, forces_at(column, station)?, (seismic.part)(column, station)?);
                    let ratio = (across(&forces, 0) / capacity[0]).hypot(across(&forces, 1) / capacity[1]);
                    let values = vec![value("Rapporto di taglio [-]", ratio), value("Rapporto di taglio massimo [-]", greatest)];
                    let formula = tr("Telai: taglio della colonna quando le travi si plasticizzano");
                    self.push(column, station, kind, ratio / greatest, ratio <= greatest, formula, values);
                }
            }
        }
        Ok(())
    }

    /// The hinge at the top of a column of the last storey, with its moment, where the beams would ask more of the section than it has and the
    /// code does not want the hinge in the beams.
    fn hinge_at_the_top(
        &self,
        column: usize,
        growth: Growth,
        seismic: &SeismicShare,
        forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    ) -> Result<Result<Option<(EndHinge, f64)>, UnverifiedReason>, AnalysisError> {
        let (member, length) = (self.member(column), length_of(self.model, column));
        let height = |node: usize| self.model.nodes[node].position.z;
        let (node, station) = if height(member.end) > height(member.start) { (member.end, length) } else { (member.start, 0.0) };
        let wanted = |single_storey: bool| self.norm.hierarchy_at_last_storey(CapacityProtected::SteelColumnBending, single_storey);
        if !crate::column_hierarchy::left_out(self.model, node, wanted) {
            return Ok(Ok(None));
        }
        let shaken = (seismic.part)(column, station)?;
        let forces = growth.of(station, forces_at(column, station)?, shaken);
        let axis = self.bent_axis(column, &shaken);
        let moment = about(&forces, axis);
        let [here, foot] = [about(&shaken, axis), about(&(seismic.part)(column, length - station)?, axis)];
        let eased = here * foot < 0.0 || here.abs() >= foot.abs();
        let hinge = |capacity: f64| {
            let short = capacity - moment.abs();
            // With a greater moment of the same side at the foot the shear does not fall.
            let shear = if eased { short / length } else { 0.0 };
            (short < 0.0).then(|| (EndHinge { station, length, axis, added: moment.signum() * short, shear }, capacity))
        };
        Ok(column_moment(self.model, column, axis, forces, self.norm).map(hinge))
    }

    /// The axis about which the earthquake bends a column more for its stiffness; the capacities go about as the inertias to three quarters.
    fn bent_axis(&self, column: usize, shaken: &MemberForces) -> usize {
        let section = &self.model.sections[self.member(column).section];
        let used = [shaken.moment_y.abs() / section.iy.powf(0.75), shaken.moment_z.abs() / section.iz.powf(0.75)];
        usize::from(used[1] > used[0])
    }

    /// Station of the foot of a column that the earthquake bends there, and the axis about which it bends more for its stiffness.
    pub(crate) fn held_foot(&self, column: usize, seismic: &SeismicShare) -> Result<Option<(f64, usize)>, AnalysisError> {
        let Some(end) = column_foot(self.model, column) else { return Ok(None) };
        let station = if end == 0 { 0.0 } else { length_of(self.model, column) };
        let shaken = (seismic.part)(column, station)?;
        let top = (seismic.part)(column, length_of(self.model, column) - station)?;
        let axis = self.bent_axis(column, &shaken);
        // A pinned foot has the rounding of the modes, far under the moment of the other end.
        let least = crate::steel_bracing::moment_rounding(self.model, column).max(0.01 * about(&top, axis).abs());
        Ok((about(&shaken, axis).abs() > least).then_some((station, axis)))
    }

    /// The joint of a column with its foundation, against the hinge at the foot.
    pub(crate) fn column_base(&mut self, column: usize, station: f64, hinge: f64) {
        let kind = VerificationKind::SteelColumnBase;
        let required = self.material_growth(column).map(|growth| growth * hinge);
        let joint = self.model.member_verification.get(&column).and_then(|design| design.steel_joints[usize::from(station > 0.0)]).unwrap_or_default();
        let units = ["Capacità richiesta [N·m]", "Capacità [N·m]"];
        let formula = tr("Collegamento colonna-fondazione: cerniera della colonna/capacità");
        self.joint((column, station), kind, required, (joint.moment, "capacità a flessione del collegamento colonna-fondazione"), units, formula);
    }

    /// 1.1·γov of the steel of a member, as the code has it.
    pub(crate) fn material_growth(&self, member: usize) -> Result<f64, UnverifiedReason> {
        let strength = self.model.project.material_data[&self.member(member).material].yield_strength;
        self.norm.dissipative_steel_overstrength(strength).map_err(|refusal| self.refused(member, &refusal.into()))
    }

    /// The least overstrength, with the greatest factor of the steels; or the first reason why there is none.
    pub(crate) fn least_of(&self, overstrengths: &BTreeMap<usize, Result<f64, UnverifiedReason>>) -> Result<[f64; 2], UnverifiedReason> {
        let (mut least, mut material) = (f64::INFINITY, 0.0_f64);
        for (member, own) in overstrengths {
            least = least.min(own.clone()?);
            material = material.max(self.material_growth(*member)?);
        }
        Ok([least, material])
    }

    /// A resistance of a joint against what is required of it; `datum` is what the report asks for when the resistance is not given.
    pub(crate) fn joint(
        &mut self,
        (member, station): (usize, f64),
        kind: VerificationKind,
        required: Result<f64, UnverifiedReason>,
        (capacity, datum): (Option<f64>, &'static str),
        labels: [&str; 2],
        formula: &str,
    ) {
        let given = |required| match capacity {
            None => Err(self.refused(member, &missing(self.member(member), datum))),
            Some(capacity) if !(capacity.is_finite() && capacity > 0.0) => {
                Err(self.refused(member, &AnalysisError::InvalidProperties { entity: crate::EntityKind::Member, index: member }))
            }
            Some(capacity) => Ok((required, capacity)),
        };
        match required.and_then(given) {
            Err(reason) => self.open(member, kind, reason),
            Ok((required, capacity)) => {
                let values = vec![value(labels[0], required), value(labels[1], capacity)];
                self.push(member, station, kind, required / capacity, required <= capacity, formula, values);
            }
        }
    }
}

/// Mpl,Rd of a column beside its axial force.
pub(crate) fn column_moment(model: &AnalysisModel, column: usize, axis: usize, forces: MemberForces, norm: &dyn NormPlugin) -> Result<f64, UnverifiedReason> {
    let SteelBending { strength, moduli, web_share, .. } = steel_bending(model, column, forces, norm)?;
    let ratio = forces.axial.abs() / (model.sections[model.members[column].section].area * strength);
    let left = norm.steel_moment_left_by_axial(ratio, axis == 1, web_share);
    Ok(moduli[axis].clone()? * strength * left.map_err(|refusal| UnverifiedReason::refused(&model.members[column].name, &refusal.into()))?)
}
