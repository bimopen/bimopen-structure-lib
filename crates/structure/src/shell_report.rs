// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Reinforced-concrete shells in the verification report: strips of one metre along the two directions of the base mesh, in
//! bending and shear at the ultimate limit states and in stress and cracking in service, and the punching of the zones that ask for it.
//! What a shell lacks is left open on that shell alone, and so is a shell of another material; those of masonry are read by wall.

use crate::i18n::{tr, trf};
use crate::shell_walls::RowReader;
use crate::shell_zone_bars::NotCounted;
use crate::verification::{
    confidence_factor, crack_modular_ratio, crack_ratio_remark, limit_state_for, missing_factor, rc_materials, reduced_service_materials, resistance_kind,
    stiffness_only, value,
};
use crate::{
    AnalysisError, AnalysisModel, MaterialData, MaterialKind, RcCrackCombination, RcCrackingInput, RcServiceCombination, RebarLayer, RectangularRcSection,
    ShellBaseFlexureInput, ShellBaseReinforcementData, ShellFace, ShellFaceReinforcementData, ShellResult, ShellWallBaseReinforcementData, UnverifiedCheck,
    UnverifiedReason, VerificationCase, VerificationEntry, VerificationKind, VerificationLimitState, VerificationNote, VerificationReport, VerificationValue,
};
use bimopen_structure_norm_api::NormPlugin;

/// One shell in one case.
struct ShellSection<'a> {
    model: &'a AnalysisModel,
    index: usize,
    case: VerificationCase,
    limit_state: VerificationLimitState,
    data: &'a MaterialData,
    /// The directions of the mesh the strips are checked along.
    directions: [bool; 2],
}

/// Checks every reinforced-concrete shell of the model under its resultants, `shells` in the order of the model.
pub(crate) fn verify_shells(model: &AnalysisModel, case: VerificationCase, shells: &[ShellResult], report: &mut VerificationReport, norm: &dyn NormPlugin) {
    verify_shells_with(model, case, shells, &|_, value| value(shells), report, norm);
}

/// The same with the resultants of whole rows read by `read`: those of a response spectrum are not the sums of the shells' ones.
pub(crate) fn verify_shells_with(
    model: &AnalysisModel,
    case: VerificationCase,
    shells: &[ShellResult],
    read: &RowReader,
    report: &mut VerificationReport,
    norm: &dyn NormPlugin,
) {
    let limit_state = limit_state_for(model, case);
    if stiffness_only(model, limit_state, norm) {
        return;
    }
    for (index, (shell, forces)) in model.shells.iter().zip(shells).enumerate() {
        let data = model.project.material_data.get(&shell.material);
        if data.is_some_and(|data| data.kind == MaterialKind::Masonry) {
            continue;
        }
        let Some(data) = data.filter(|data| data.kind == MaterialKind::ReinforcedConcrete) else {
            let message = trf("{element}: le verifiche dei gusci valgono solo per il cemento armato", &[("element", &shell.name)]);
            report.not_verified.push(UnverifiedCheck {
                member: None,
                node: None,
                case,
                limit_state,
                kind: resistance_kind(data.map(|data| data.kind), limit_state),
                reason: UnverifiedReason::Refused { message },
                shell: Some(index),
            });
            continue;
        };
        ShellSection { model, index, case, limit_state, data, directions: [true; 2] }.verify(forces, report, norm);
    }
    crate::shell_walls::verify_shell_walls(model, case, shells, read, report, norm);
    crate::shell_walls::verify_masonry_walls(model, case, shells, read, report, norm);
}

impl ShellSection<'_> {
    fn verify(&self, forces: &ShellResult, report: &mut VerificationReport, norm: &dyn NormPlugin) {
        let project = &self.model.project;
        let service = self.limit_state.is_service();
        let kind = if service { VerificationKind::RcService } else { VerificationKind::RcFlexure };
        if let Some(datum) = missing_factor(self.model, self.data) {
            self.open(kind, self.reason(&self.missing(datum)), report);
            return;
        }
        let Some(reinforcement) = project.shell_base_reinforcement.get(&self.index) else {
            match project.shell_wall_base_reinforcement.get(&self.index) {
                Some(bars) => self.wall(bars, forces, report, norm),
                None => self.open(kind, self.reason(&self.missing("armatura longitudinale")), report),
            }
            return;
        };
        let (additional, left_out) = crate::shell_zone_bars::additional_bars(self.model, self.index, reinforcement, self.data, norm);
        for (zone, why) in left_out {
            self.left_out(kind, zone, why, report);
        }
        let materials = match rc_materials(self.model, self.data, norm) {
            Ok(materials) => materials,
            Err(refusal) => return self.open(kind, self.reason(&refusal.into()), report),
        };
        let cover = match self.model.shell_cover(self.index, norm) {
            Ok(cover) => cover,
            Err(refusal) => return self.open(kind, self.reason(&refusal.into()), report),
        };
        let input = ShellBaseFlexureInput {
            thickness: self.model.shells[self.index].thickness,
            cover,
            diameter: reinforcement.diameter,
            spacing: reinforcement.spacing,
            top: reinforcement.top,
            moments: forces.plate_moments,
            membrane_forces: forces.membrane_forces,
            angle: reinforcement.angle,
            materials,
            additional,
        };
        if service {
            if let Err(error) = self.service(input, report, norm) {
                self.open(kind, self.reason(&error), report);
            }
            return;
        }
        if let Err(error) = self.flexure(&input, report, norm) {
            self.open(kind, self.reason(&error), report);
        }
        if let Err(error) = self.shear(&input, forces.transverse_shear, reinforcement, report, norm) {
            self.open(VerificationKind::RcShear, self.reason(&error), report);
        }
        self.punching(reinforcement, &input, report, norm);
    }

    /// What the checks of the wall this shell is part of leave out: the level strips across the thickness, and those upright in service.
    /// Bars out of shape and shells that are not upright are refused with their wall.
    fn wall(&self, bars: &ShellWallBaseReinforcementData, forces: &ShellResult, report: &mut VerificationReport, norm: &dyn NormPlugin) {
        let turn = crate::shell_walls::wall_direction(self.model, self.index).and_then(|level| crate::shell_walls::turn_to(self.model, self.index, level));
        let Some(angle) = turn.filter(|_| bars.is_valid()) else { return };
        let given = rc_materials(self.model, self.data, norm).and_then(|materials| Ok((materials, self.model.shell_cover(self.index, norm)?)));
        let (materials, cover) = match given {
            Ok(given) => given,
            Err(refusal) => {
                let kind = if self.limit_state.is_service() { VerificationKind::RcService } else { VerificationKind::RcFlexure };
                return self.open(kind, self.reason(&refusal.into()), report);
            }
        };
        let strip = |diameter: f64, spacing: f64, cover: f64| ShellBaseFlexureInput {
            thickness: self.model.shells[self.index].thickness,
            cover,
            diameter,
            spacing: [spacing; 2],
            top: Some(ShellFaceReinforcementData { diameter, spacing: [spacing; 2] }),
            moments: forces.plate_moments,
            membrane_forces: forces.membrane_forces,
            angle,
            materials,
            additional: Default::default(),
        };
        // The level bars are the outer ones.
        let level = strip(bars.horizontal_diameter, bars.horizontal_spacing, cover);
        let along = |directions: [bool; 2]| ShellSection { directions, ..*self };
        if self.limit_state.is_service() {
            let upright = strip(bars.vertical_diameter, bars.vertical_spacing, cover + bars.horizontal_diameter);
            let checked = along([true, false]).service(level, report, norm).and_then(|()| along([false, true]).service(upright, report, norm));
            if let Err(error) = checked {
                self.open(VerificationKind::RcService, self.reason(&error), report);
            }
            return;
        }
        let (sin, cos) = angle.sin_cos();
        // The shear in the plane is of the wall.
        let [pull, press, _] = crate::shell_reinforcement::rotate_shell_tensor(forces.membrane_forces, sin, cos);
        let level = ShellBaseFlexureInput { membrane_forces: crate::shell_reinforcement::rotate_shell_tensor([pull, press, 0.0], -sin, cos), ..level };
        let section = along([true, false]);
        if let Err(error) = section.flexure(&level, report, norm) {
            self.open(VerificationKind::RcFlexure, self.reason(&error), report);
        }
        let across = forces.transverse_shear[0] * cos + forces.transverse_shear[1] * sin;
        if let Err(error) = section.shear(&level, [across * cos, across * sin], &Default::default(), report, norm) {
            self.open(VerificationKind::RcShear, self.reason(&error), report);
        }
    }

    fn flexure(&self, input: &ShellBaseFlexureInput, report: &mut VerificationReport, norm: &dyn NormPlugin) -> Result<(), AnalysisError> {
        let check = crate::check_shell_base_flexure(input, norm)?;
        let moments = [check.design_moments.bottom, check.design_moments.top];
        for (face, directions) in [check.bottom_directions, check.top_directions].into_iter().enumerate() {
            for (axis, strip) in directions.into_iter().enumerate().filter(|(axis, _)| self.directions[*axis]) {
                let Some(strip) = strip else { continue };
                let values = vec![
                    value("N [N]", check.axial_compression[axis]),
                    value("M [N·m]", moments[face][axis]),
                    value("N capacità [N]", strip.capacity_axial_compression),
                    value("M capacità [N·m]", strip.capacity_moment),
                ];
                let formula = place(face, axis, tr("N–M: domanda/capacità"));
                self.push(VerificationKind::RcFlexure, strip.utilization, strip.satisfied, formula, values, report);
            }
        }
        Ok(())
    }

    /// Shear across the thickness along the two directions of the mesh, each with the bars of the face its moment pulls: without bars
    /// for it, and where that is not enough with those of the shell. The two ratios are added
    /// as the sides of a right triangle.
    fn shear(
        &self,
        input: &ShellBaseFlexureInput,
        shear: [f64; 2],
        reinforcement: &ShellBaseReinforcementData,
        report: &mut VerificationReport,
        norm: &dyn NormPlugin,
    ) -> Result<(), AnalysisError> {
        let check = crate::check_shell_base_flexure(input, norm)?;
        let (sin, cos) = input.angle.sin_cos();
        let demands = [shear[0] * cos + shear[1] * sin, shear[1] * cos - shear[0] * sin];
        let characteristic = self.data.concrete_strength / confidence_factor(self.model, self.data);
        let mut capacities = [f64::INFINITY; 2];
        let mut reinforced = [f64::INFINITY; 2];
        let stirrups = reinforcement.shear_bars_per_metre();
        let largest = input.moments.iter().fold(0.0_f64, |largest, moment| largest.max(moment.abs()));
        for axis in 0..2 {
            let pulls = |moment: f64| moment > 1.0e-9 * largest;
            let pulled = [pulls(check.design_moments.bottom[axis]), pulls(-check.design_moments.top[axis])];
            // Where neither face is pulled, or both are, the one that gives less.
            let faces = [ShellFace::Bottom, ShellFace::Top].into_iter().filter(|face| pulled[*face as usize] || pulled[0] == pulled[1]);
            for face in faces {
                // Without bars the least resistance is left, on the depth of the bars there are.
                let bars = input.face_bars(face, axis);
                let (area, depth) = bars.map_or((f64::MIN_POSITIVE, check.effective_depth), |bars| (bars.area, bars.effective_depth));
                let section = RectangularRcSection { width: 1.0, height: input.thickness, reinforcement: vec![RebarLayer { area, depth }] };
                let (materials, compression) = (&input.materials, check.axial_compression[axis]);
                let strip =
                    crate::check_rc_shear_no_reinforcement(&section, materials, characteristic, self.data.gamma_concrete, compression, demands[axis], norm)?;
                capacities[axis] = strip.capacity.min(capacities[axis]);
                if let Some(stirrups) = &stirrups {
                    let carried = crate::check_rc_shear(&section, materials, stirrups, compression, demands[axis], norm)?.capacity;
                    reinforced[axis] = carried.max(strip.capacity).min(reinforced[axis]);
                }
            }
        }
        let along = |axis: usize, capacities: [f64; 2]| if demands[axis] == 0.0 { 0.0 } else { demands[axis].abs() / capacities[axis] };
        let ratio = |capacities: [f64; 2]| along(0, capacities).hypot(along(1, capacities));
        let mut utilization = ratio(capacities);
        let mut formula = tr("Taglio senza staffe: domanda/capacità");
        if reinforcement.shear.is_some() && utilization > 1.0 {
            if stirrups.is_none() {
                return Err(self.missing("armatura a taglio"));
            }
            (capacities, utilization, formula) = (reinforced, ratio(reinforced), tr("Taglio: domanda/capacità"));
        }
        let values = vec![value("V [N]", demands[0].hypot(demands[1])), value("V capacità [N]", capacities[0]), value("Vy capacità [N]", capacities[1])];
        self.push(VerificationKind::RcShear, utilization, utilization <= 1.0, formula.to_owned(), values, report);
        Ok(())
    }

    /// Cracks and stresses in service, with the combinations the members take for the same limit states.
    fn service(&self, input: ShellBaseFlexureInput, report: &mut VerificationReport, norm: &dyn NormPlugin) -> Result<(), AnalysisError> {
        let given = &self.model.project.shell_service;
        if given.materials.concrete_characteristic_strength == 0.0 || given.materials.steel_characteristic_strength == 0.0 {
            return Err(self.missing("materiali in esercizio"));
        }
        let or = |given: f64, material: f64| if given == 0.0 { material } else { given };
        let tensile_strength = match given.cracking.concrete_mean_tensile_strength {
            0.0 => self.data.concrete_mean_tensile_strength(norm)?,
            strength => strength,
        };
        let quasi_permanent = self.limit_state == VerificationLimitState::ServiceQuasiPermanent;
        let steel_modulus = or(given.cracking.steel_elastic_modulus, self.data.rebar_elastic_modulus);
        let material = self.model.shells[self.index].material;
        let input = crate::ShellBaseServiceInput {
            materials: reduced_service_materials(self.model, material, given.materials),
            combination: if quasi_permanent { RcServiceCombination::QuasiPermanent } else { RcServiceCombination::Characteristic },
            crack_combination: if quasi_permanent { RcCrackCombination::QuasiPermanent } else { RcCrackCombination::Frequent },
            cracking: RcCrackingInput {
                steel_elastic_modulus: steel_modulus,
                modular_ratio: crack_modular_ratio(&given.cracking, steel_modulus, self.model.materials[material].elastic_modulus, norm)?,
                concrete_mean_tensile_strength: tensile_strength,
                ..given.cracking
            },
            ..given.input(input)
        };
        let check = crate::check_shell_base_service(&input, norm)?;
        let cracked = [check.bottom_directions, check.top_directions].into_iter().flatten().flatten().any(|strip| strip.cracking.is_some());
        let concrete_modulus = self.model.materials[material].elastic_modulus;
        let element = &self.model.shells[self.index].name;
        if let Some(message) = crack_ratio_remark(element, &given.cracking, steel_modulus, concrete_modulus, norm).filter(|_| cracked) {
            let (shell, kind) = (Some(self.index), VerificationKind::RcCracking);
            report.note(VerificationNote {
                member: None,
                shell,
                case: self.case,
                limit_state: self.limit_state,
                kind,
                utilization: None,
                message,
                not_asked: Vec::new(),
            });
        }
        for (face, directions) in [check.bottom_directions, check.top_directions].into_iter().enumerate() {
            for (axis, strip) in directions.into_iter().enumerate().filter(|(axis, _)| self.directions[*axis]) {
                let Some(strip) = strip else { continue };
                let stresses = strip.service;
                let values = vec![
                    value("Asse neutro [m]", stresses.neutral_axis),
                    value("Sigma calcestruzzo [Pa]", stresses.concrete_stress),
                    value("Sigma acciaio [Pa]", stresses.maximum_steel_stress),
                ];
                let formula = place(face, axis, tr("Esercizio: tensioni di calcestruzzo e acciaio"));
                self.push(VerificationKind::RcService, stresses.utilization, stresses.satisfied, formula, values, report);
                if let Some(cracks) = strip.cracking {
                    let values = vec![value("Fessura [m]", cracks.crack_width), value("Spaziatura [m]", cracks.maximum_crack_spacing)];
                    let formula = place(face, axis, tr("Esercizio: ampiezza delle fessure"));
                    self.push(VerificationKind::RcCracking, cracks.utilization, cracks.satisfied, formula, values, report);
                }
            }
        }
        Ok(())
    }

    /// The columns a zone of the shell is declared to carry.
    fn punching(&self, base: &ShellBaseReinforcementData, input: &ShellBaseFlexureInput, report: &mut VerificationReport, norm: &dyn NormPlugin) {
        let zones = self.model.project.shell_reinforcement.get(&self.index).into_iter().flatten();
        for (zone, data, column) in zones.enumerate().filter_map(|(zone, data)| Some((zone, data, data.column?))) {
            let additional = crate::shell_zone_bars::punched_bars(self.model, self.index, base, self.data, data, &column, norm);
            let additional = additional.unwrap_or_else(|why| {
                self.left_out(VerificationKind::RcPunching, zone, why, report);
                Default::default()
            });
            let checked = crate::check_shell_punching(
                &crate::ShellPunchingCheckInput {
                    column,
                    shell_thickness: self.model.shells[self.index].thickness,
                    cover: input.cover,
                    base: base.clone(),
                    additional,
                    materials: input.materials,
                    concrete_characteristic_strength: self.data.concrete_strength / confidence_factor(self.model, self.data),
                    concrete_safety_factor: self.data.gamma_concrete,
                },
                norm,
            );
            let check = match checked {
                Ok(check) => check,
                Err(error) => {
                    self.open(VerificationKind::RcPunching, self.reason(&error), report);
                    continue;
                }
            };
            let named = |formula: &str| format!("{} · {formula}", trf("Zona {n}", &[("n", &(zone + 1))]));
            let face = check.column_face;
            let values = vec![value("Perimetro [m]", face.column_perimeter), value("Capacità [Pa]", face.capacity)];
            self.push(VerificationKind::RcPunchingFace, face.utilization, face.satisfied, named(tr("Punzonamento: faccia colonna")), values, report);
            // With stirrups the resistance is theirs and that of the concrete, not of the concrete alone.
            if let Some(reinforced) = check.reinforced {
                let values = vec![value("Capacità staffe [Pa]", reinforced.steel_capacity), value("Capacità totale [Pa]", reinforced.capacity)];
                let formula = named(tr("Punzonamento: staffe e calcestruzzo"));
                self.push(VerificationKind::RcPunchingReinforced, reinforced.utilization, reinforced.satisfied, formula, values, report);
            } else {
                let interior = check.interior;
                let values = vec![value("Perimetro [m]", interior.critical_perimeter), value("Capacità [Pa]", interior.capacity)];
                let formula = named(tr("Punzonamento: perimetro 2d"));
                self.push(VerificationKind::RcPunching, interior.utilization, interior.satisfied, formula, values, report);
            }
        }
    }

    /// The additional bars of a zone that the checks do not count.
    fn left_out(&self, kind: VerificationKind, zone: usize, why: NotCounted, report: &mut VerificationReport) {
        let message =
            trf("{element}: zona {n}: barre aggiuntive non contate: {reason}", &[("element", &self.name()), ("n", &(zone + 1)), ("reason", &why.message())]);
        self.open(kind, UnverifiedReason::Refused { message }, report);
    }

    fn name(&self) -> &str {
        &self.model.shells[self.index].name
    }

    fn missing(&self, data: &'static str) -> AnalysisError {
        AnalysisError::MissingVerificationData { element: self.name().to_owned(), data }
    }

    fn reason(&self, error: &AnalysisError) -> UnverifiedReason {
        UnverifiedReason::refused(self.name(), error)
    }

    fn open(&self, kind: VerificationKind, reason: UnverifiedReason, report: &mut VerificationReport) {
        let (case, limit_state) = (self.case, self.limit_state);
        report.not_verified.push(UnverifiedCheck { member: None, node: None, case, limit_state, kind, reason, shell: Some(self.index) });
    }

    fn push(
        &self,
        kind: VerificationKind,
        utilization: f64,
        satisfied: bool,
        formula: String,
        values: Vec<VerificationValue>,
        report: &mut VerificationReport,
    ) {
        report.entries.push(VerificationEntry {
            member: usize::MAX,
            node: None,
            shell: Some(self.index),
            case: self.case,
            limit_state: self.limit_state,
            station: 0.0,
            kind,
            utilization,
            satisfied,
            formula,
            values,
        });
    }
}

/// The check of one face along one direction of the base mesh.
fn place(face: usize, axis: usize, formula: &str) -> String {
    let face = [tr("Faccia inferiore"), tr("Faccia superiore")][face];
    let strip = trf("{face}, direzione {direction} dell'armatura", &[("face", &face), ("direction", &(axis + 1))]);
    format!("{strip} · {formula}")
}
