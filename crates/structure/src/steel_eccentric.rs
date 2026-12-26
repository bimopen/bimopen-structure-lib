// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Capacity design around the links of an eccentric bracing, in SI units.

use crate::i18n::tr;
use crate::steel_bracing::{DissipativeFrame, Growth, Sections, SeismicShare, axial_rounding, is_steel, length_of};
use crate::steel_link::end_moment_ratio;
use crate::verification::{confidence_factor, factored_material, missing, value};
use crate::{AnalysisError, AnalysisModel, MemberForces, MemberKind, SectionShape, UnverifiedReason, VerificationKind};
use bimopen_structure_norm_api::{NormPlugin, Refusal, SteelLinkResistance, SteelLinkSection};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The web stiffeners of a link at its ends, one of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SteelLinkStiffeners {
    pub thickness: f64,
    /// From the web outwards, m.
    pub width: f64,
    /// Along the web, m.
    pub height: f64,
    pub both_sides: bool,
    /// From the end of the link to the farther ones that hold its flange, m.
    pub distance: Option<f64>,
    /// Of the welds to the web and to the flanges, N.
    pub weld_resistances: Option<[f64; 2]>,
    /// Those between the ends.
    pub middle: Option<SteelLinkMiddleStiffeners>,
}

/// The web stiffeners along a link between those at its ends, one of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SteelLinkMiddleStiffeners {
    pub thickness: f64,
    /// From the web outwards, m.
    pub width: f64,
    /// Along the web, m.
    pub height: f64,
    pub both_sides: bool,
    /// Greatest interval along the link, those at the ends counted, m.
    pub spacing: Option<f64>,
    /// Of the welds to the web and to the flanges, N.
    pub weld_resistances: Option<[f64; 2]>,
}

/// Thickness, width, height, whether on both sides, and the resistance of the welds to the web and to the flanges.
type Plates = (f64, f64, f64, bool, [f64; 2]);

/// Asked, and present.
fn plate_rows(asked: Plates, given: Plates) -> Vec<(&'static str, f64, f64)> {
    let sides = |both: bool| f64::from(1 + u8::from(both));
    vec![
        ("Spessore richiesto/presente [-]", asked.0, given.0),
        ("Larghezza richiesta/presente [-]", asked.1, given.1),
        ("Altezza richiesta/presente [-]", asked.2, given.2),
        ("Lati richiesti/presenti [-]", sides(asked.3), sides(given.3)),
        ("Saldature all'anima, domanda/capacità [-]", asked.4[0], given.4[0]),
        ("Saldature alle piattabande, domanda/capacità [-]", asked.4[1], given.4[1]),
    ]
}

/// The checks of the links that need the earthquake apart from the vertical loads.
const KINDS: [VerificationKind; 3] = [VerificationKind::SteelLinkHomogeneity, VerificationKind::SteelLinkFrame, VerificationKind::SteelLinkJoint];

/// The members of steel whose data say that they are links.
pub(crate) fn links(model: &AnalysisModel) -> Vec<usize> {
    let linked = |index: &usize| model.member_verification.get(index).is_some_and(|design| design.steel_link.is_some());
    (0..model.members.len()).filter(linked).filter(|index| is_steel(model, *index)).collect()
}

/// Whether a diagonal ends on a link and has no layout of a concentric bracing.
pub(crate) fn is_eccentric(model: &AnalysisModel, brace: usize) -> bool {
    let ends = |member: usize| [model.members[member].start, model.members[member].end];
    let concentric = model.member_verification.get(&brace).and_then(|design| design.steel_ductility).is_some_and(|ductility| ductility.bracing.is_some());
    !concentric && links(model).into_iter().any(|link| ends(link).iter().any(|node| ends(brace).contains(node)))
}

/// Whether the overstrength of every link that the earthquake loads is known, and the code wants them compared.
pub(crate) fn links_yield(model: &AnalysisModel, seismic: &SeismicShare, norm: &dyn NormPlugin) -> bool {
    let due = norm.capacity_checks(Some(&model.project.ductility.id())).map_or(true, |due| due.steel_links);
    let own = &seismic.demands.links;
    due && !own.is_empty() && own.values().all(Result::is_ok)
}

/// The least and the greatest rotation asked of a member taken as a link, or why it is not known.
pub(crate) type RotationOf<'a> = &'a dyn Fn(usize) -> Result<[f64; 2], UnverifiedReason>;

fn over(&(_, asked, given): &(&'static str, f64, f64)) -> f64 {
    if given > 0.0 { asked / given } else { f64::INFINITY }
}

fn worst(rows: &[(&'static str, f64, f64)]) -> f64 {
    rows.iter().map(over).fold(0.0, f64::max)
}

/// A size is read to the micrometre.
fn enough(utilization: f64) -> bool {
    utilization <= 1.0 + 1.0e-6
}

/// A link under the forces at its two ends.
struct LinkState {
    capacity: SteelLinkResistance,
    /// Of the greater of the two ends.
    shear: f64,
    moment: f64,
    short: bool,
    long: bool,
}

fn section_of(model: &AnalysisModel, link: usize, ends: &[MemberForces; 2]) -> Result<SteelLinkSection, UnverifiedReason> {
    let member = &model.members[link];
    let data = factored_material(model, member).map_err(|error| UnverifiedReason::refused(&member.name, &error))?;
    let shape = SectionShape::of(model, member.section).ok_or(UnverifiedReason::UnknownShape)?;
    let in_the_web = ends.iter().all(|forces| forces.moment_z.abs() <= forces.moment_y.abs() && forces.shear_y.abs() <= forces.shear_z.abs());
    if shape.i_plates().is_none() || !in_the_web {
        return Err(UnverifiedReason::ShapeNotCovered);
    }
    let strength = data.yield_strength / confidence_factor(model, data) / data.gamma_m0;
    Ok(SteelLinkSection { height: shape.height, width: shape.width, flange: shape.flange, web: shape.web, strength })
}

impl LinkState {
    fn of(model: &AnalysisModel, link: usize, ends: &[MemberForces; 2], norm: &dyn NormPlugin) -> Result<Self, UnverifiedReason> {
        let refused = |refusal: Refusal| UnverifiedReason::refused(&model.members[link].name, &refusal.into());
        let capacity = norm.steel_link_resistance(&section_of(model, link, ends)?).map_err(refused)?;
        let moments = ends.map(|forces| forces.moment_y);
        let length = length_of(model, link);
        let limits = norm.steel_link_limits(length, capacity.moment / capacity.shear, end_moment_ratio(moments)).map_err(refused)?;
        Ok(Self {
            capacity,
            shear: ends[0].shear_z.abs().max(ends[1].shear_z.abs()),
            moment: moments[0].abs().max(moments[1].abs()),
            short: length <= limits.short_length,
            long: length >= limits.long_length,
        })
    }

    /// Of the shear for a short link and of the bending for the others; none without a demand.
    fn overstrength(&self, hardening: f64) -> Option<f64> {
        let (capacity, demand) = if self.short { (self.capacity.shear, self.shear) } else { (self.capacity.moment, self.moment) };
        (demand > 1.0e-6 * capacity).then(|| hardening * capacity / demand)
    }
}

/// Least overstrength of each link that the earthquake loads, its forces being `whole(state, member, station)`.
pub(crate) fn link_overstrengths<S: Copy>(
    model: &AnalysisModel,
    states: impl Iterator<Item = S> + Clone,
    whole: impl Fn(S, usize, f64) -> Result<MemberForces, AnalysisError>,
    norm: &dyn NormPlugin,
) -> Result<BTreeMap<usize, Result<f64, UnverifiedReason>>, AnalysisError> {
    let mut overstrengths = BTreeMap::new();
    for link in links(model) {
        let mut least = Ok(f64::INFINITY);
        for state in states.clone() {
            let ends = [whole(state, link, 0.0)?, whole(state, link, length_of(model, link))?];
            let own = LinkState::of(model, link, &ends, norm).and_then(|own| {
                let hardening = norm.steel_link_hardening();
                Ok(own.overstrength(hardening.map_err(|refusal| UnverifiedReason::refused(&model.members[link].name, &refusal.into()))?))
            });
            least = least.and_then(|least: f64| Ok(own?.map_or(least, |own| least.min(own))));
        }
        if least != Ok(f64::INFINITY) {
            overstrengths.insert(link, least);
        }
    }
    Ok(overstrengths)
}

impl DissipativeFrame<'_> {
    /// The links with their stiffeners and joints, and the members around them; a reason for each check that the analysis does not allow.
    pub(crate) fn eccentric_bracings(
        &mut self,
        seismic: Option<&SeismicShare>,
        rotation_of: RotationOf,
        forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    ) -> Result<(), AnalysisError> {
        let links = links(self.model);
        let Some(first) = links.first().copied() else { return Ok(()) };
        let mut ends = Vec::new();
        for link in &links {
            let own = [forces_at(*link, 0.0)?, forces_at(*link, length_of(self.model, *link))?];
            let state = LinkState::of(self.model, *link, &own, self.norm);
            self.link_resistance(*link, &own, &state);
            self.link_buckling(*link, &own, &state);
            self.link_stiffeners(*link, &own, &state);
            self.link_middle_stiffeners(*link, &own, &state, rotation_of);
            ends.push(own);
        }
        let Some(seismic) = seismic else {
            self.not_told(first, &KINDS);
            return Ok(());
        };
        for (link, ends) in links.iter().zip(&ends) {
            if let Some(own) = seismic.demands.links.get(link) {
                self.link_joints(*link, own, ends, seismic)?;
            }
        }
        let kind = VerificationKind::SteelLinkHomogeneity;
        let overstrengths = &seismic.demands.links;
        if overstrengths.is_empty() {
            return Ok(());
        }
        match overstrengths.iter().map(|(link, own)| Ok((*link, own.clone()?))).collect::<Result<Vec<_>, _>>() {
            Err(reason) => self.open(*overstrengths.keys().next().unwrap_or(&first), kind, reason),
            Ok(factors) => {
                let formula = tr("Link: Ω massimo/minimo su limite");
                self.homogeneity(&factors, kind, formula, crate::check_steel_link_homogeneity);
                self.ways_apart(&factors, VerificationKind::SteelLinkFrame);
            }
        }
        let overstrength = self.least_of(overstrengths);
        for member in 0..self.model.members.len() {
            self.beside_the_links(member, &links, &overstrength, seismic, forces_at)?;
        }
        Ok(())
    }

    /// Shear and bending at both ends, and the length where an axial force bounds it.
    fn link_resistance(&mut self, link: usize, ends: &[MemberForces; 2], state: &Result<LinkState, UnverifiedReason>) {
        let kind = VerificationKind::SteelLinkResistance;
        let section = &self.model.sections[self.member(link).section];
        let answer = || {
            let state = state.as_ref().map_err(Clone::clone)?;
            let refused = |refusal: Refusal| self.refused(link, &refusal.into());
            let plastic = self.plastic_axial(link).map_err(|error| self.refused(link, &error))?;
            let shape = SectionShape::of(self.model, self.member(link).section).ok_or(UnverifiedReason::UnknownShape)?;
            let web_share = shape.web * (shape.height - 2.0 * shape.flange) / section.area;
            let mut rows = Vec::new();
            for forces in ends {
                let axial = forces.axial.abs() / plastic;
                let [moment_left, shear_left] = self.norm.steel_link_left_by_axial(axial).map_err(refused)?;
                let moment = forces.moment_y.abs() / (state.capacity.moment * moment_left);
                let shear = forces.shear_z.abs() / (state.capacity.shear * shear_left);
                let ratio = state.capacity.moment / state.capacity.shear;
                let pull = if forces.axial == 0.0 { 0.0 } else { (forces.axial / forces.shear_z).abs() };
                rows.push(([axial, shear, moment], self.norm.steel_link_greatest_length(axial, pull, web_share, ratio).map_err(refused)?));
            }
            Ok(rows)
        };
        match answer() {
            Err(reason) => self.open(link, kind, reason),
            Ok(rows) => {
                let length = length_of(self.model, link);
                for (station, ([axial, shear, moment], greatest)) in [0.0, length].into_iter().zip(rows) {
                    let values =
                        vec![value("Rapporto assiale [-]", axial), value("Taglio/capacità [-]", shear), value("Momento/capacità plastica [-]", moment)];
                    let utilization = shear.max(moment);
                    self.push(link, station, kind, utilization, utilization <= 1.0, tr("Link: taglio e momento all'estremità"), values);
                    if let Some(greatest) = greatest {
                        let values = vec![value("Lunghezza [m]", length), value("Lunghezza massima [m]", greatest)];
                        let utilization = if greatest > 0.0 { length / greatest } else { f64::INFINITY };
                        self.push(link, station, kind, utilization, length <= greatest, tr("Link: lunghezza con sforzo normale"), values);
                    }
                }
            }
        }
    }

    /// The plates of the section with the axial force of each end and its plastic moment, and the web in shear.
    fn link_buckling(&mut self, link: usize, ends: &[MemberForces; 2], state: &Result<LinkState, UnverifiedReason>) {
        let kind = VerificationKind::SteelLinkBuckling;
        let ductility = self.model.member_verification.get(&link).and_then(|design| design.steel_ductility);
        let answer = || {
            let state = state.as_ref().map_err(Clone::clone)?;
            let refused = |error: AnalysisError| self.refused(link, &error);
            let asked = self.norm.steel_link_plates(state.short, state.long).map_err(|refusal| refused(refusal.into()))?;
            let Some(greatest) = asked.class else { return Ok((None, asked.dissipative_class)) };
            let shape = SectionShape::of(self.model, self.member(link).section).ok_or(UnverifiedReason::UnknownShape)?;
            let strength = self.model.project.material_data[&self.member(link).material].yield_strength;
            let mut class = 1;
            for forces in ends {
                let own = shape.steel_class(-forces.axial, state.capacity.moment, 0.0, strength, self.norm).map_err(refused)?;
                class = class.max(own.ok_or(UnverifiedReason::ShapeNotCovered)?);
            }
            let web = (shape.height - 2.0 * shape.flange) / shape.web;
            let limit = crate::steel_beam_column::unstiffened_web_limit(strength, self.norm).map_err(refused)?;
            Ok((Some((class, greatest, web, limit)), asked.dissipative_class))
        };
        match answer() {
            Err(reason) => self.open(link, kind, reason),
            Ok((plates, dissipative)) => {
                if let Some((class, greatest, web, limit)) = plates {
                    let over = if class > greatest { f64::from(class) / f64::from(greatest) } else { 0.0 };
                    let utilization = over.max(web / limit);
                    let values = vec![
                        value("Classe della sezione [-]", f64::from(class)),
                        value("Classe massima [-]", f64::from(greatest)),
                        value("Snellezza dell'anima [-]", web),
                        value("Snellezza massima dell'anima [-]", limit),
                    ];
                    self.push(link, 0.0, kind, utilization, utilization <= 1.0, tr("Link: instabilità locale prima della plasticizzazione"), values);
                }
                // With its data the class is in the check of the ductility.
                if dissipative && ductility.is_none() {
                    self.open(link, kind, self.refused(link, &missing(self.member(link), "classe di duttilità e q0 del link")));
                }
            }
        }
    }

    fn link_stiffeners(&mut self, link: usize, ends: &[MemberForces; 2], state: &Result<LinkState, UnverifiedReason>) {
        let kind = VerificationKind::SteelLinkStiffeners;
        let given = self.model.member_verification.get(&link).and_then(|design| design.steel_link_stiffeners);
        let answer = || {
            let state = state.as_ref().map_err(Clone::clone)?;
            let section = section_of(self.model, link, ends)?;
            let length_ratio = length_of(self.model, link) * state.capacity.shear / state.capacity.moment;
            let asked = self.norm.steel_link_stiffening(&section, state.short, state.long, length_ratio);
            let asked = asked.map_err(|refusal| self.refused(link, &refusal.into()))?;
            let absent = |datum: &'static str| self.refused(link, &missing(self.member(link), datum));
            let given = given.ok_or_else(|| absent("irrigidimenti del link"))?;
            let [web, flanges] = given.weld_resistances.ok_or_else(|| absent("capacità delle saldature degli irrigidimenti"))?;
            let data = &self.model.project.material_data[&self.member(link).material];
            let yielding = given.thickness * given.width * data.yield_strength;
            let height = asked.height_share * (section.height - 2.0 * section.flange);
            let mut rows = plate_rows(
                (asked.thickness, asked.width, height, asked.both_sides, asked.weld_shares.map(|share| share * yielding)),
                (given.thickness, given.width, given.height, given.both_sides, [web, flanges]),
            );
            if let Some(greatest) = asked.greatest_distance {
                let distance = given.distance.ok_or_else(|| absent("distanza degli irrigidimenti dall'estremità"))?;
                rows.push(("Distanza presente/massima [-]", distance, greatest));
            }
            Ok(rows)
        };
        match answer() {
            Err(reason) => self.open(link, kind, reason),
            Ok(rows) => self.stiffener_line(link, &rows, tr("Link: irrigidimenti")),
        }
    }

    fn stiffener_line(&mut self, link: usize, rows: &[(&'static str, f64, f64)], formula: &str) {
        let utilization = worst(rows);
        let values = rows.iter().map(|row| value(row.0, over(row))).collect();
        self.push(link, 0.0, VerificationKind::SteelLinkStiffeners, utilization, enough(utilization), formula, values);
    }

    /// Those between the ends, with the least and the greatest rotation that the analysis gives.
    fn link_middle_stiffeners(&mut self, link: usize, ends: &[MemberForces; 2], state: &Result<LinkState, UnverifiedReason>, rotation_of: RotationOf) {
        let kind = VerificationKind::SteelLinkStiffeners;
        // Without its state or its stiffeners the check of those at the ends is open already.
        let (Ok(state), Ok(section)) = (state, section_of(self.model, link, ends)) else { return };
        let given = self.model.member_verification.get(&link).and_then(|design| design.steel_link_stiffeners);
        let rotations = rotation_of(link);
        let answer = |rotation: Option<f64>| {
            let length_ratio = length_of(self.model, link) * state.capacity.shear / state.capacity.moment;
            let asked = self.norm.steel_link_middle_stiffening(&section, state.short, state.long, length_ratio, rotation);
            let asked = match (asked, &rotations) {
                (Err(Refusal::MissingDatum { .. }), Err(reason)) => return Err(reason.clone()),
                (asked, _) => asked.map_err(|refusal| self.refused(link, &refusal.into()))?,
            };
            let Some(asked) = asked else { return Ok(None) };
            let shares = self.norm.steel_link_stiffening(&section, state.short, state.long, length_ratio);
            let shares = shares.map_err(|refusal| self.refused(link, &refusal.into()))?.weld_shares;
            let absent = |datum: &'static str| self.refused(link, &missing(self.member(link), datum));
            let given = given.and_then(|given| given.middle).ok_or_else(|| absent("irrigidimenti intermedi del link"))?;
            let welds = given.weld_resistances.ok_or_else(|| absent("capacità delle saldature degli irrigidimenti"))?;
            let yielding = given.thickness * given.width * self.model.project.material_data[&self.member(link).material].yield_strength;
            let height = asked.height_share * (section.height - 2.0 * section.flange);
            let mut rows = plate_rows(
                (asked.thickness, asked.width, height, asked.both_sides, shares.map(|share| share * yielding)),
                (given.thickness, given.width, given.height, given.both_sides, welds),
            );
            if let Some(greatest) = asked.greatest_spacing {
                rows.push(("Passo presente/massimo [-]", given.spacing.ok_or_else(|| absent("passo degli irrigidimenti intermedi"))?, greatest));
            }
            Ok(Some(rows))
        };
        let bounds = match &rotations {
            Ok(bounds) => bounds.map(Some),
            Err(_) => [None; 2],
        };
        let rows = match (answer(bounds[0]), answer(bounds[1])) {
            (Err(reason), _) | (_, Err(reason)) => Err(reason),
            (Ok(Some(least)), Ok(Some(greatest))) if enough(worst(&least)) != enough(worst(&greatest)) => Err(UnverifiedReason::MissingData),
            (_, Ok(rows)) => Ok(rows),
        };
        match rows {
            Err(reason) => self.open(link, kind, reason),
            Ok(Some(rows)) => self.stiffener_line(link, &rows, tr("Link: irrigidimenti intermedi")),
            Ok(None) => {}
        }
    }

    /// The joints at the ends of a link: with a column, or where nothing goes on beyond it.
    fn link_joints(&mut self, link: usize, own: &Result<f64, UnverifiedReason>, ends: &[MemberForces; 2], seismic: &SeismicShare) -> Result<(), AnalysisError> {
        let kind = VerificationKind::SteelLinkJoint;
        let member = self.member(link);
        let nodes = [member.start, member.end];
        let along = (self.model.nodes[member.end].position - self.model.nodes[member.start].position).normalized();
        for (end, outwards) in [(0, along * -1.0), (1, along)] {
            if !self.meets_column(nodes[end]) && self.beam_along(nodes[end], outwards).is_some() {
                continue;
            }
            let station = if end == 0 { 0.0 } else { length_of(self.model, link) };
            let part = (seismic.part)(link, station)?;
            let growth = own.clone().and_then(|own| Ok((own * self.material_growth(link)?).max(1.0)));
            let growth = match growth {
                Ok(growth) => growth,
                Err(reason) => {
                    self.open(link, kind, reason);
                    continue;
                }
            };
            let grown = Growth::whole(growth).of(station, ends[end], part);
            let joint = self.model.member_verification.get(&link).and_then(|design| design.steel_joints[end]).unwrap_or_default();
            let (newton, moment) = (["Capacità richiesta [N]", "Capacità [N]"], ["Capacità richiesta [N·m]", "Capacità [N·m]"]);
            let force = axial_rounding(self.model, link);
            let rows = [
                (grown.shear_z, force, joint.shear, "capacità a taglio del collegamento del link", newton, tr("Collegamenti del link: taglio")),
                (
                    grown.moment_y,
                    crate::steel_bracing::moment_rounding(self.model, link),
                    joint.moment,
                    "capacità a flessione del collegamento del link",
                    moment,
                    tr("Collegamenti del link: momento"),
                ),
                (grown.axial, force, joint.axial, "capacità a sforzo normale del collegamento del link", newton, tr("Collegamenti del link: sforzo normale")),
            ];
            for (demand, rounding, capacity, datum, labels, formula) in rows {
                if demand.abs() > rounding {
                    self.joint((link, station), kind, Ok(demand.abs()), (capacity, datum), labels, formula);
                }
            }
        }
        Ok(())
    }

    /// A member that is not a link, with the axial force of the earthquake grown until the first link yields and the bending of the analysis.
    fn beside_the_links(
        &mut self,
        index: usize,
        links: &[usize],
        overstrength: &Result<[f64; 2], UnverifiedReason>,
        seismic: &SeismicShare,
        forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    ) -> Result<(), AnalysisError> {
        let kind = VerificationKind::SteelLinkFrame;
        let concerned = match self.member(index).kind {
            MemberKind::Beam | MemberKind::Column => true,
            MemberKind::Brace => is_eccentric(self.model, index),
            _ => false,
        };
        if !concerned || links.contains(&index) || !is_steel(self.model, index) {
            return Ok(());
        }
        let axial = (seismic.part)(index, 0.0)?.axial.abs().max((seismic.part)(index, length_of(self.model, index))?.axial.abs());
        if axial <= axial_rounding(self.model, index) {
            return Ok(());
        }
        match overstrength {
            Err(reason) => self.open(index, kind, reason.clone()),
            Ok([least, material]) => {
                let growth = (least * material).max(1.0);
                let said = vec![value("Ω minimo [-]", *least), value("Amplificazione del sisma [-]", growth)];
                let formula = tr("Controventi eccentrici: sforzo normale quando i link si plasticizzano");
                let growth = Growth { axial: growth, bending: [1.0; 2], hinges: [None; 2] };
                self.when_grown(index, growth, Sections::All, (kind, formula, said), seismic, forces_at)?;
            }
        }
        Ok(())
    }
}
