// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Which checks a section of a member is due, from its data alone: one that leaves neither a result nor a reason is named here.

use crate::deflection::NoLine;
use crate::i18n::trf;
use crate::rc_wall_report::WallDemand;
use crate::verification::{confidence_factor, rc_materials, resistance_kind};
use crate::{
    AnalysisModel, MaterialData, MaterialKind, MemberForces, MemberKind, MemberVerificationData, RcBeamDiagonalInput, RcElementImportance, SectionShape,
    UnverifiedReason, VerificationCase, VerificationKind as Kind, VerificationLimitState, VerificationNote, VerificationReport,
};
use bimopen_structure_norm_api::{CapacityChecks, CapacityProtected, NormPlugin, RcSlenderColumn};

/// A section of a member whose strength, or whose service, is checked.
pub(crate) struct DueSection<'a> {
    pub model: &'a AnalysisModel,
    pub member: usize,
    pub case: VerificationCase,
    pub limit_state: VerificationLimitState,
    pub station: f64,
    /// At the start and at the end of the member.
    pub ends: [bool; 2],
    pub forces: MemberForces,
    /// Of all the members, at their two ends.
    pub end_forces: &'a [[MemberForces; 2]],
    /// Along the member.
    pub shears: &'a [f64],
    /// Of a wall of a dissipative structure at the SLV: its shear is that of the whole wall.
    pub wall: Option<&'a Result<WallDemand, UnverifiedReason>>,
    /// The homogeneity of the links is that of the analysis.
    pub links_computed: bool,
}

/// `always` leave a result or a reason at every section; the others are due under conditions that only the check knows.
struct Due {
    always: Vec<Kind>,
    perhaps: Vec<Kind>,
}

impl DueSection<'_> {
    fn material(&self) -> Option<MaterialKind> {
        self.model.project.material_data.get(&self.model.members[self.member].material).map(|data| data.kind)
    }

    /// Names once for the member the checks that its forces and the kind of the structure make due and its data do not ask for.
    pub(crate) fn name_unasked(&self, report: &mut VerificationReport, norm: &dyn NormPlugin) {
        let element = &self.model.members[self.member];
        let Some(data) = self.model.project.material_data.get(&element.material) else { return };
        let design = self.model.member_verification.get(&self.member).cloned().unwrap_or_default();
        let forces = self.forces;
        let section = &self.model.sections[element.section];
        let service = self.limit_state.is_service();
        let beam = element.kind == MemberKind::Beam;
        // Forces under a millionth of the strength of the section are the rounding of the solver.
        let force = 1.0e-6 * strength(data) * section.area;
        let moment = force * section.area.sqrt();
        let bent = forces.moment_y.hypot(forces.moment_z) > moment;
        let compressed = -forces.axial > force;
        let in_ground = matches!(element.kind, MemberKind::Foundation | MemberKind::Pile);
        let mut missing = match data.kind {
            MaterialKind::ReinforcedConcrete if service => {
                vec![
                    (bent && self.pulled() && design.rc_cracking.is_none(), Kind::RcCracking),
                    (bent && beam && design.rc_deformation.is_none(), Kind::RcDeformation),
                ]
            }
            MaterialKind::ReinforcedConcrete => vec![
                (forces.torsion.abs() > moment && design.rc_torsion.is_none(), Kind::RcTorsion),
                (compressed && !in_ground && design.rc_stability.is_none(), Kind::RcStability),
            ],
            MaterialKind::Steel if service => vec![(bent && beam && design.steel_deflection.is_none(), Kind::SteelDeflection)],
            MaterialKind::Steel => vec![(compressed && design.steel_effective_length.is_none(), Kind::SteelSlenderness)],
            MaterialKind::Timber if service => vec![(bent && beam && design.timber_serviceability.is_none(), Kind::TimberServiceability)],
            MaterialKind::Masonry if !service => {
                let sheared = forces.shear_y.hypot(forces.shear_z) > force;
                vec![(beam && (bent || sheared) && !design.masonry_coupling, Kind::MasonryCoupling)]
            }
            _ => Vec::new(),
        };
        if self.limit_state == VerificationLimitState::Seismic {
            missing.extend(self.of_the_structure(data, &design, moment, norm));
        }
        for (_, kind) in missing.into_iter().filter(|(due, _)| *due) {
            let named = report.notes.iter().any(|note| note.member == Some(self.member) && note.not_asked.contains(&kind));
            if named || said(report, self.member, kind) || kind == Kind::RcStability && !self.may_buckle(data, norm) {
                continue;
            }
            let message = unasked(&element.name, &[kind]);
            let (member, case, limit_state) = (Some(self.member), self.case, self.limit_state);
            report.note(VerificationNote { member, shell: None, case, limit_state, kind, utilization: None, message, not_asked: vec![kind] });
        }
    }

    /// The checks of the capacity design: which ones a structure owes is for the code to say, and where it is silent one that dissipates
    /// owes them all. `moment` is the rounding of the solver.
    fn of_the_structure(&self, data: &MaterialData, design: &MemberVerificationData, moment: f64, norm: &dyn NormPlugin) -> Vec<(bool, Kind)> {
        if design.secondary {
            return Vec::new();
        }
        let project = &self.model.project;
        let class = (!project.non_dissipative).then(|| project.ductility.id());
        let silent = if class.is_some() { CapacityChecks::ALL } else { CapacityChecks::NONE };
        let due = norm.capacity_checks(class.as_ref()).unwrap_or(silent);
        let element = &self.model.members[self.member];
        let column = element.kind == MemberKind::Column;
        let nodes = [element.start, element.end].into_iter().zip(self.ends).filter(|(_, at_end)| *at_end).map(|(node, _)| node);
        let bent = self.forces.moment_y.hypot(self.forces.moment_z) > moment;
        match data.kind {
            MaterialKind::ReinforcedConcrete if element.kind == MemberKind::Wall => {
                let zone = || {
                    self.wall
                        .is_some_and(|wall| wall.as_ref().map_or(true, |wall| wall.dissipates(self.model, self.member, self.station, norm).unwrap_or(true)))
                };
                let confined = design.rc_wall_curvature.is_some() || design.rc_wall_confinement.is_some();
                let primary = design.importance() == RcElementImportance::Primary;
                vec![
                    (due.wall_struts && design.rc_wall_compression.is_none(), Kind::RcWallCompression),
                    (due.wall_sliding && design.rc_sliding.is_none() && zone(), Kind::RcSliding),
                    (due.wall_ductility && primary && !confined && zone(), Kind::RcWallConfinement),
                ]
            }
            MaterialKind::ReinforcedConcrete if column => nodes
                .flat_map(|node| {
                    let joint = due.concrete_joints && self.framed(node) && !self.asked_at(node, |design| design.rc_joint_existing.is_some());
                    let ties = |design: &MemberVerificationData| design.rc_joint_tension.is_some() || design.rc_joint_cracked.is_some();
                    let hierarchy = due.concrete_hierarchy && !self.asked_at(node, |design| design.rc_hierarchy);
                    [
                        (hierarchy && self.compared(node, CapacityProtected::ConcreteColumnBending, norm), Kind::RcHierarchy),
                        (joint && !self.asked_at(node, |design| design.rc_joint_compression.is_some()), Kind::RcJointCompression),
                        (joint && !self.asked_at(node, ties), Kind::RcJointTension),
                    ]
                })
                .collect(),
            MaterialKind::ReinforcedConcrete if element.kind == MemberKind::Beam && class.is_some() && design.rc_diagonal.is_none() => {
                vec![(self.owes_diagonals(data, norm), Kind::RcBeamDiagonal)]
            }
            MaterialKind::Steel => {
                let hierarchy = nodes
                    .filter(|_| column && due.steel_hierarchy)
                    .any(|node| !self.asked_at(node, |design| design.steel_hierarchy) && self.compared(node, CapacityProtected::SteelColumnBending, norm));
                // Where hinges form: the ends of the beams and the feet of the columns that hold a moment, the whole of the braces.
                let hinge = match element.kind {
                    MemberKind::Beam => bent && self.ends.contains(&true),
                    MemberKind::Column => bent && crate::rc_detailing_report::column_foot(self.model, self.member).is_some_and(|foot| self.ends[foot]),
                    MemberKind::Brace => !crate::steel_eccentric::is_eccentric(self.model, self.member),
                    _ => false,
                };
                vec![(hierarchy, Kind::SteelHierarchy), (due.steel_ductility && hinge && design.steel_ductility.is_none(), Kind::SteelDuctility)]
            }
            _ => Vec::new(),
        }
    }

    fn meeting(&self, node: usize) -> impl Iterator<Item = usize> {
        let members = self.model.members.iter().enumerate();
        members.filter(move |(_, member)| [member.start, member.end].contains(&node)).map(|(index, _)| index)
    }

    /// Whether a member at the node asks for a check of the node, that is one for all of them.
    fn asked_at(&self, node: usize, asks: impl Fn(&MemberVerificationData) -> bool) -> bool {
        self.meeting(node).any(|member| self.model.member_verification.get(&member).is_some_and(&asks))
    }

    /// Whether a beam of concrete makes a joint of the node.
    fn framed(&self, node: usize) -> bool {
        let concrete = |material: usize| self.model.project.material_data.get(&material).is_some_and(|data| data.kind == MaterialKind::ReinforcedConcrete);
        self.meeting(node).map(|member| &self.model.members[member]).any(|member| member.kind == MemberKind::Beam && concrete(member.material))
    }

    /// Whether columns and beams are compared at the node, whatever their strength.
    fn compared(&self, node: usize, protected: CapacityProtected, norm: &dyn NormPlugin) -> bool {
        let top = |single_storey: bool| norm.hierarchy_at_last_storey(protected, single_storey);
        let compared = crate::column_hierarchy::node_capacities(self.model, node, self.member, self.end_forces, top, |_, _| Ok(()), |(), _, _| Ok(1.0), norm);
        !matches!(compared, Ok(None))
    }

    /// Whether the shears along a beam of concrete want diagonal bars.
    fn owes_diagonals(&self, data: &MaterialData, norm: &dyn NormPlugin) -> bool {
        let shape = SectionShape::of(self.model, self.model.members[self.member].section);
        let (Some(shape), Ok(materials)) = (shape, rc_materials(self.model, data, norm)) else { return false };
        let Ok(tensile_strength) = data.concrete_design_tensile_strength(norm) else { return false };
        let layers = self.model.member_reinforcement(self.member).layers_at(0.0);
        let input = RcBeamDiagonalInput {
            minimum_shear: self.shears.iter().copied().fold(f64::INFINITY, f64::min),
            maximum_shear: self.shears.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            concrete_tensile_strength: tensile_strength / confidence_factor(self.model, data),
            web_width: shape.width,
            effective_depth: layers.iter().map(|layer| layer.depth).fold(0.0, f64::max),
            diagonal_area: 0.0,
            longitudinal_strength: materials.steel_design_strength,
            ductility_class: self.model.project.ductility,
        };
        crate::check_rc_beam_diagonal(&input, norm).is_ok_and(|check| check.diagonal_required)
    }

    /// Whether some fibre of the section, taken as whole, is in tension; so it is held where the shape is not known.
    fn pulled(&self) -> bool {
        let Some(shape) = SectionShape::of(self.model, self.model.members[self.member].section) else { return true };
        let bending = shape.maximum_bending_stress(self.forces.moment_y, self.forces.moment_z);
        bending + self.forces.axial / shape.area > 0.0
    }

    /// Whether the code asks for the second order of a concrete member. Its free length is not given, so it is taken as twice
    /// the member, that of a cantilever; where the code or the data do not answer, the check is due.
    fn may_buckle(&self, data: &MaterialData, norm: &dyn NormPlugin) -> bool {
        let element = &self.model.members[self.member];
        let (Some(shape), Ok(materials)) = (SectionShape::of(self.model, element.section), rc_materials(self.model, data, norm)) else { return true };
        let height = (self.model.nodes[element.end].position - self.model.nodes[element.start].position).len();
        let radius = (shape.minimum_inertia() / shape.area).sqrt();
        let axial_compression = -self.forces.axial;
        let column = RcSlenderColumn {
            effective_length: 2.0 * height,
            slenderness: 2.0 * height / radius,
            height,
            effective_depth: shape.width.min(shape.height),
            axial_compression,
            normalized_axial: axial_compression / (shape.area * materials.concrete_design_strength),
            // Neither the bars nor the creep help it here.
            mechanical_ratio: 0.0,
            steel_yield_strain: materials.steel_design_strength / materials.steel_elastic_modulus,
            concrete_characteristic_strength: data.concrete_strength,
            effective_creep_ratio: 0.0,
            end_moments: [0.0; 2],
        };
        norm.concrete_second_order(&column).map_or(true, |second| second.required)
    }

    fn due(&self) -> Due {
        let asked = |kinds: &[(bool, Kind)]| kinds.iter().filter(|(due, _)| *due).map(|(_, kind)| *kind).collect::<Vec<_>>();
        let design = self.model.member_verification.get(&self.member).cloned().unwrap_or_default();
        let kind = self.model.members[self.member].kind;
        let column = kind == MemberKind::Column;
        let compressed = self.forces.axial < 0.0;
        let at_end = self.ends.contains(&true);
        let [at_start, _] = self.ends;
        let (always, perhaps) = match self.material() {
            Some(MaterialKind::ReinforcedConcrete) if self.limit_state.is_service() => {
                (asked(&[(true, Kind::RcService), (design.rc_cracking.is_some(), Kind::RcCracking)]), Vec::new())
            }
            _ if self.limit_state.is_service() => (Vec::new(), Vec::new()),
            Some(MaterialKind::ReinforcedConcrete) => {
                let seismic = self.limit_state == VerificationLimitState::Seismic;
                let dissipative = !self.model.project.non_dissipative;
                let foot = || crate::rc_detailing_report::column_foot(self.model, self.member).is_some_and(|foot| self.ends[foot]);
                let detailed = matches!(kind, MemberKind::Beam | MemberKind::Column) || kind == MemberKind::Wall && dissipative;
                let ductile = column && dissipative && at_end && (design.importance() != RcElementImportance::Primary || foot());
                let mut always = asked(&[
                    (true, Kind::RcFlexure),
                    (self.wall.is_none(), Kind::RcShear),
                    (seismic && matches!(kind, MemberKind::Column | MemberKind::Wall), Kind::RcSeismicAxial),
                    (detailed, Kind::RcDetailing),
                    (ductile, Kind::RcConfinementDuctility),
                    (design.rc_torsion.is_some(), Kind::RcTorsion),
                    (design.rc_torsion.is_some(), Kind::RcShearTorsion),
                    (design.rc_stability.is_some() && compressed, Kind::RcStability),
                    (design.rc_diagonal.is_some(), Kind::RcBeamDiagonal),
                    (design.rc_cyclic_section.is_some(), Kind::RcCyclicShear),
                    (design.rc_coupling_redistribution.is_some() && at_start, Kind::RcCouplingRedistribution),
                    (design.rc_joint_compression.is_some(), Kind::RcJointCompression),
                    (design.rc_joint_tension.is_some(), Kind::RcJointTension),
                    (design.rc_joint_cracked.is_some(), Kind::RcJointCracked),
                    (design.rc_joint_existing.is_some(), Kind::RcJointExisting),
                    (design.rc_punching.is_some(), Kind::RcPunching),
                    (design.rc_punching.is_some(), Kind::RcPunchingFace),
                    (design.rc_punching_reinforcement.is_some(), Kind::RcPunchingReinforced),
                ]);
                // The redistribution is read at the start of the member, the sliding in the dissipative zone.
                let of_wall = crate::rc_wall_report::wall_checks(&design).filter(|_| self.wall.is_some());
                let (sometimes, rest): (Vec<_>, Vec<_>) = of_wall.partition(|kind| matches!(kind, Kind::RcSliding | Kind::RcWallRedistribution));
                always.extend(rest);
                let mut perhaps = asked(&[(design.rc_hierarchy && column && at_end, Kind::RcHierarchy)]);
                perhaps.extend(sometimes);
                (always, perhaps)
            }
            Some(MaterialKind::Steel) => (
                asked(&[
                    (true, Kind::SteelElastic),
                    (design.steel_effective_length.is_some(), Kind::SteelStability),
                    (design.steel_panel.is_some(), Kind::SteelShearPanel),
                    (design.steel_ductility.is_some(), Kind::SteelDuctility),
                    (design.steel_link.is_some() && at_start, Kind::SteelLinkRotation),
                    (design.steel_overstrength.is_some() && at_start && !self.links_computed, Kind::SteelLinkHomogeneity),
                ]),
                asked(&[(design.steel_hierarchy && column && at_end, Kind::SteelHierarchy)]),
            ),
            Some(MaterialKind::Timber) => {
                let lengths = design.timber_effective_lengths.is_some();
                let held = design.laterally_restrained;
                let bent = self.forces.moment_y != 0.0 || self.forces.moment_z != 0.0;
                (
                    asked(&[
                        (true, Kind::TimberCombined),
                        (true, Kind::TimberShearTorsion),
                        (lengths, Kind::TimberColumnStability),
                        (design.timber_beam_effective_length.is_some() && !held, Kind::TimberBeamStability),
                    ]),
                    asked(&[
                        (compressed, Kind::TimberColumnStability),
                        (lengths || compressed, Kind::TimberStability),
                        (bent && !held, Kind::TimberBeamStability),
                    ]),
                )
            }
            Some(MaterialKind::Masonry) => (
                asked(&[
                    (true, Kind::MasonryResistance),
                    (true, Kind::MasonryInPlane),
                    (compressed && !crate::frcm_wall::on_a_vault(self.model, self.member), Kind::MasonryFlexural),
                    (design.masonry_concentrated.is_some(), Kind::MasonryConcentrated),
                    (design.masonry_coupling, Kind::MasonryCoupling),
                ]),
                Vec::new(),
            ),
            Some(MaterialKind::Generic | MaterialKind::Fibre | MaterialKind::Frcm | MaterialKind::Frc) | None => (Vec::new(), Vec::new()),
        };
        Due { always, perhaps }
    }

    /// Names the checks that left neither a result among the entries after `first` nor a reason: with why the section stopped,
    /// or with the last reason said of the member.
    pub(crate) fn close(&self, first: usize, outcome: Result<(), NoLine>, report: &mut VerificationReport) {
        let resistance = resistance_kind(self.material(), self.limit_state);
        let stopped = match outcome {
            Ok(()) => None,
            Err(NoLine::Unverified(reason)) => Some(reason),
            Err(NoLine::Error(error)) => {
                let reason = UnverifiedReason::refused(&self.model.members[self.member].name, &error);
                report.cannot_verify(self.member, self.case, self.limit_state, resistance, reason.clone());
                Some(reason)
            }
        };
        let checked = |report: &VerificationReport, kind: Kind| report.entries[first..].iter().any(|entry| entry.kind == kind);
        let Due { mut always, perhaps } = self.due();
        // The plastic check of a steel section takes the place of the elastic one.
        if checked(report, Kind::SteelPlastic) {
            always.retain(|kind| *kind != Kind::SteelElastic);
        }
        // Stopped before its first check, a section has not got to those either.
        if stopped.is_some() && !checked(report, resistance) {
            always.extend(perhaps);
        }
        always.retain(|kind| !checked(report, *kind) && !said(report, self.member, *kind));
        if always.is_empty() {
            return;
        }
        let last = || report.not_verified.iter().rev().find(|check| check.member == Some(self.member)).map(|check| check.reason.clone());
        let reason = stopped.or_else(last).unwrap_or(UnverifiedReason::MissingData);
        for kind in always {
            report.cannot_verify(self.member, self.case, self.limit_state, kind, reason.clone());
        }
    }
}

/// The line that names checks not asked for.
pub(crate) fn unasked(element: &str, kinds: &[Kind]) -> String {
    let checks = kinds.iter().map(|kind| kind.label()).collect::<Vec<_>>().join(", ");
    trf("{element}: non richiesta: {check}", &[("element", &element), ("check", &checks)])
}

/// That a force of a section is measured against.
fn strength(data: &MaterialData) -> f64 {
    match data.kind {
        MaterialKind::ReinforcedConcrete => data.concrete_strength,
        MaterialKind::Timber => data.timber_compression_strength,
        MaterialKind::Masonry => data.masonry_compression_strength,
        _ => data.yield_strength,
    }
}

fn said(report: &VerificationReport, member: usize, kind: Kind) -> bool {
    report.not_verified.iter().any(|check| check.member == Some(member) && check.kind == kind)
}
