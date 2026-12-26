// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Structures of steel that stand on the feet of their columns, or with most of their mass on top, in SI units.

use crate::i18n::{tr, trf};
use crate::static_seismic::SeismicDirection;
use crate::steel_bracing::{DissipativeFrame, Growth, Sections, SeismicShare, is_steel, length_of, on_plan};
use crate::steel_moment_frame::column_moment;
use crate::verification::{factored_material, missing, value};
use crate::{AnalysisError, AnalysisModel, CombinationTerm, MemberForces, MemberKind, SectionShape, UnverifiedReason, V3, VerificationKind, VerificationNote};
use bimopen_structure_norm_api::{NormPlugin, PendulumShape, Refusal};

/// What the analysis says of the building as a whole.
#[derive(Clone, Debug)]
pub(crate) struct Building {
    /// Share of the mass in the upper third of the height.
    pub top_mass: Option<f64>,
    /// Greatest θ of the storeys.
    pub theta: Option<f64>,
    /// q along x and y; `None` when the analysis does not divide the earthquake by it.
    pub behaviour: Result<Option<[f64; 2]>, Refusal>,
}

impl Building {
    /// `still` are the vertical loads of the combination.
    pub(crate) fn of_project(model: &AnalysisModel, still: &[CombinationTerm], norm: &dyn NormPlugin) -> Self {
        let q = |axis| model.behaviour_factor(axis, norm);
        Self { top_mass: upper_mass(model, still), theta: None, behaviour: q(0).and_then(|along| Ok(Some([along, q(1)?]))) }
    }
}

/// The columns, when all of them are of steel and no wall stands beside them.
fn steel_columns(model: &AnalysisModel) -> Vec<usize> {
    let columns: Vec<usize> = (0..model.members.len()).filter(|index| model.members[*index].kind == MemberKind::Column).collect();
    let wall = model.shells.iter().any(|shell| crate::static_seismic::shell_normal(model, shell).z.abs() < 0.5);
    if wall || !columns.iter().all(|column| is_steel(model, *column)) { Vec::new() } else { columns }
}

/// Share of the mass that the vertical loads and the structure have in the upper third of the height; none without loads or without columns of steel.
pub(crate) fn upper_mass(model: &AnalysisModel, still: &[CombinationTerm]) -> Option<f64> {
    if still.is_empty() || steel_columns(model).is_empty() {
        return None;
    }
    let terms: Vec<_> = still.iter().map(|term| (term.case, term.factor)).collect();
    let (heavy, case) = crate::seismic_demand::with_masses(model, &terms);
    let (masses, _) = crate::static_seismic::nodal_weights(&heavy, case, SeismicDirection::Z);
    let heights = || model.members.iter().flat_map(|member| [member.start, member.end]).map(|node| model.nodes[node].position.z);
    let (low, high) = (heights().fold(f64::INFINITY, f64::min), heights().fold(f64::NEG_INFINITY, f64::max));
    let third = low + 2.0 / 3.0 * (high - low) - 1.0e-6;
    let whole: f64 = masses.iter().sum();
    let above: f64 = masses.iter().zip(&model.nodes).filter(|(_, node)| node.position.z >= third).map(|(mass, _)| mass).sum();
    (whole > 0.0).then(|| above / whole)
}

impl DissipativeFrame<'_> {
    /// The checks of an inverted pendulum; a note where the code calls so a frame or a bracing, that keeps its own.
    pub(crate) fn pendulum(
        &mut self,
        seismic: Option<&SeismicShare>,
        forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    ) -> Result<(), AnalysisError> {
        let kind = VerificationKind::SteelPendulum;
        let columns = steel_columns(self.model);
        let Some(first) = columns.first().copied() else { return Ok(()) };
        let braced = self.model.members.iter().any(|member| member.kind == MemberKind::Brace) || !crate::steel_eccentric::links(self.model).is_empty();
        let Some(seismic) = seismic else {
            if !braced && crate::steel_moment_frame::hinges(self.model).is_empty() {
                self.not_told(first, &[kind]);
            }
            return Ok(());
        };
        let mut feet = Vec::new();
        for column in &columns {
            if let Some((station, axis)) = self.held_foot(*column, seismic)? {
                feet.push((*column, station, axis));
            }
        }
        let demands = seismic.demands;
        let feet_alone = !feet.is_empty() && demands.beams.is_empty() && !braced;
        let shape = match self.pendulum_shape(&columns, feet_alone.then_some(feet.as_slice()), seismic, forces_at)? {
            Ok(shape) => shape,
            Err(reason) => {
                if feet_alone {
                    self.open(first, kind, reason);
                }
                return Ok(());
            }
        };
        match self.norm.steel_pendulum(&shape) {
            Ok(false) => {
                // A frame that yields at its feet alone has the joints of those hinges.
                if feet_alone {
                    self.bases(&feet, forces_at)?;
                }
                return Ok(());
            }
            Ok(true) if feet_alone => {}
            Ok(true) => {
                let share = shape.top_mass.map_or(String::new(), |share| format!("{:.0}", 100.0 * share));
                let message = trf(
                    "La norma chiama pendolo inverso una struttura con il {share}% della massa nel terzo superiore: qui sono verificati i telai e i controventi, non il fattore di comportamento di un pendolo",
                    &[("share", &share)],
                );
                let (case, limit_state) = (self.case, self.limit_state);
                self.report.note(VerificationNote {
                    member: Some(first),
                    shell: None,
                    case,
                    limit_state,
                    kind,
                    utilization: None,
                    message,
                    not_asked: Vec::new(),
                });
                return Ok(());
            }
            Err(refusal) => {
                if feet_alone {
                    self.open(first, kind, self.refused(first, &refusal.into()));
                }
                return Ok(());
            }
        }
        self.pendulum_behaviour(first, &seismic.building);
        self.bases(&feet, forces_at)?;
        for (column, station, _) in feet {
            match self.norm.steel_pendulum_growth() {
                Err(refusal) => self.open(column, kind, self.refused(column, &refusal.into())),
                Ok(growth) => {
                    let said = vec![value("Amplificazione del sisma [-]", growth)];
                    let formula = tr("Pendolo inverso: colonna quando il piede si plasticizza");
                    self.when_grown(column, Growth::whole(growth), Sections::But([Some(station), None]), (kind, formula, said), seismic, forces_at)?;
                }
            }
        }
        self.pendulum_limits(first, &columns, &seismic.building);
        Ok(())
    }

    /// The joints with the foundation of the columns that yield at a station about an axis.
    fn bases(
        &mut self,
        feet: &[(usize, f64, usize)],
        forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    ) -> Result<(), AnalysisError> {
        for (column, station, axis) in feet.iter().copied() {
            match column_moment(self.model, column, axis, forces_at(column, station)?, self.norm) {
                Ok(hinge) => self.column_base(column, station, hinge),
                Err(reason) => self.open(column, VerificationKind::SteelColumnBase, reason),
            }
        }
        Ok(())
    }

    /// The directions X and Y in which the top of a column can move.
    fn free_axes(&self, tops: &[usize]) -> Vec<usize> {
        (0..2).filter(|axis| tops.iter().any(|node| !self.model.support_at(*node).get(*axis))).collect()
    }

    fn pendulum_shape(
        &self,
        columns: &[usize],
        held: Option<&[(usize, f64, usize)]>,
        seismic: &SeismicShare,
        forces_at: &mut dyn FnMut(usize, f64) -> Result<MemberForces, AnalysisError>,
    ) -> Result<Result<PendulumShape, UnverifiedReason>, AnalysisError> {
        let model = self.model;
        let position = |node: usize| model.nodes[node].position;
        let ends = |member: usize| [model.members[member].start, model.members[member].end];
        let top = |column: usize| ends(column).into_iter().max_by(|a, b| position(*a).z.total_cmp(&position(*b).z)).unwrap_or_default();
        let tops: Vec<usize> = columns.iter().map(|column| top(*column)).collect();
        let axes = self.free_axes(&tops);
        let along = |axis: usize| if axis == 0 { V3::new(1.0, 0.0, 0.0) } else { V3::new(0.0, 1.0, 0.0) };
        let joined = |node: usize, axis: usize| {
            let beam = |index: usize| {
                model.members[index].kind == MemberKind::Beam
                    && on_plan(model, index).is_some_and(|way| way.dot(along(axis)).abs() > std::f64::consts::FRAC_1_SQRT_2)
            };
            (0..model.members.len()).any(|index| ends(index).contains(&node) && beam(index)) || model.shells.iter().any(|shell| shell.nodes.contains(&node))
        };
        let tied = axes.iter().all(|axis| tops.iter().all(|node| joined(*node, *axis)));
        // Columns that stand one on the other are one.
        let standing: Vec<usize> = columns.iter().copied().filter(|column| crate::rc_detailing_report::column_foot(model, *column).is_some()).collect();
        // Of those that resist: a pinned column beside a held one only leans on it.
        let resisting = held.map_or_else(|| standing.clone(), |held| held.iter().map(|(column, ..)| *column).collect());
        let feet: Vec<V3> = resisting.into_iter().map(|column| position(top(column))).collect();
        let level = |place: &V3, axis: usize| if axis == 0 { place.y } else { place.x };
        let in_plane = |axis: usize| feet.iter().map(|one| feet.iter().filter(|other| (level(one, axis) - level(other, axis)).abs() < 0.01).count()).min();
        let columns_in_plane = axes.iter().filter_map(|axis| in_plane(*axis)).min().unwrap_or(0) as u32;
        let mut axial_ratio = 0.0_f64;
        for column in columns {
            let plastic = match self.plastic_axial(*column) {
                Ok(plastic) => plastic,
                Err(error) => return Ok(Err(self.refused(*column, &error))),
            };
            for station in [0.0, length_of(model, *column)] {
                axial_ratio = axial_ratio.max(-forces_at(*column, station)?.axial / plastic);
            }
        }
        let storeys = crate::static_seismic::storey_elevations(model).len() as u32;
        let top_mass = seismic.building.top_mass;
        Ok(Ok(PendulumShape { top_mass, feet_alone: held.is_some(), storeys, columns: standing.len() as u32, columns_in_plane, tied, axial_ratio }))
    }

    /// q along each direction against the greatest of the code.
    fn pendulum_behaviour(&mut self, first: usize, building: &Building) {
        let kind = VerificationKind::SteelPendulum;
        let project = &self.model.project;
        if matches!(building.behaviour, Ok(None)) {
            return;
        }
        let greatest = self
            .norm
            .steel_pendulum_behaviour(&project.ductility.id())
            .and_then(|greatest| Ok(greatest * self.norm.elevation_regularity_factor(project.regular_elevation, false)?));
        let answer = greatest.and_then(|greatest| Ok((greatest, building.behaviour.clone()?.unwrap_or_default())));
        let (greatest, behaviour) = match answer {
            Ok(answer) => answer,
            Err(refusal) => return self.open(first, kind, self.refused(first, &refusal.into())),
        };
        let nodes: Vec<usize> = (0..self.model.nodes.len()).collect();
        for axis in self.free_axes(&nodes) {
            let q = behaviour[axis];
            // The structure dissipates: a q of 1 has not been given.
            if q <= 1.0 {
                self.open(first, kind, self.refused(first, &missing(self.member(first), "fattore di comportamento")));
                continue;
            }
            let values = vec![value("Fattore di comportamento [-]", q), value("Fattore di comportamento massimo [-]", greatest)];
            let formula = trf("Pendolo inverso: fattore di comportamento in direzione {way}", &[("way", &["X", "Y"][axis])]);
            self.push(first, 0.0, kind, q / greatest, q <= greatest, &formula, values);
        }
    }

    fn pendulum_limits(&mut self, first: usize, columns: &[usize], building: &Building) {
        let kind = VerificationKind::SteelPendulum;
        let limits = match self.norm.steel_pendulum_limits() {
            Ok(limits) => limits,
            Err(refusal) => return self.open(first, kind, self.refused(first, &refusal.into())),
        };
        if let Some(greatest) = limits.slenderness {
            for column in columns {
                match self.column_slenderness(*column) {
                    Err(reason) => self.open(*column, kind, reason),
                    Ok(slenderness) => {
                        let values = vec![value("Snellezza adimensionale [-]", slenderness), value("Snellezza adimensionale massima [-]", greatest)];
                        let formula = tr("Pendolo inverso: snellezza della colonna");
                        self.push(*column, 0.0, kind, slenderness / greatest, slenderness <= greatest, formula, values);
                    }
                }
            }
        }
        if let Some(greatest) = limits.second_order {
            match building.theta {
                None => {
                    let message = tr("Pendolo inverso: θ dei piani non calcolato in questa analisi");
                    self.open(first, kind, UnverifiedReason::Refused { message: message.into() });
                }
                Some(theta) => {
                    let values = vec![value("θ [-]", theta), value("θ massimo [-]", greatest)];
                    self.push(first, 0.0, kind, theta / greatest, theta <= greatest, tr("Pendolo inverso: effetti del secondo ordine"), values);
                }
            }
        }
    }

    fn column_slenderness(&self, column: usize) -> Result<f64, UnverifiedReason> {
        let member = self.member(column);
        let refused = |error: AnalysisError| self.refused(column, &error);
        let shape = SectionShape::of(self.model, member.section).ok_or(UnverifiedReason::UnknownShape)?;
        let data = factored_material(self.model, member).map_err(refused)?;
        let design = self.model.member_verification.get(&column).ok_or_else(|| refused(missing(member, "lunghezza libera di inflessione")))?;
        let strength = data.yield_strength / crate::verification::confidence_factor(self.model, data);
        crate::steel_ductility::relative_slenderness(self.model, member, &shape, strength, design).map_err(refused)
    }
}
