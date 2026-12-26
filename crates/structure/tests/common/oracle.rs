// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The reports and the designs of whole buildings, to the last bit: moving a rule elsewhere must leave them as they are.
//!
//! `report_oracle.tsv` holds, for each output and each kind of check, how many entries there are and a digest of their text,
//! in order. The text of a number is the shortest that reads back to the same bits, so an equal digest means equal bits.
//! After a change of values that is wanted, write the file again with `REPORT_ORACLE=write`; `REPORT_ORACLE=<folder>` leaves
//! the full texts there, to compare two versions line by line.
use crate::braced::{chevron, crossed, eccentric, other_diagonal, portal, shaken};
use crate::buildings::{all, concrete, concrete_frame, house, shed, steel_frame};
use bimopen_structure::{
    ActionKind, AnalysisModel, BeamDesign, BoltPosition, CombinationAction, ConnectorData, ConnectorKind, DriftLimitKind, EnvelopeDesign, ForceJointData,
    ForceJointShearDirection, JointExposure, PsiFactors, ResponseSpectrum, SeismicAction, SeismicDemandInput, SeismicLimitState, SeismicMethod, Settings,
    SpectrumPoint, VerificationReport, design_beams_from_envelope, design_beams_with_seismic, detail_model, redesign, seed_minimum_reinforcement,
    seismic_demand, verify_all, verify_seismic,
};
use bimopen_structure_norm_api::{NormPlugin, WindDirection, WindFace, WindInput, WindOpenings, WindPitch, WindPitchRow, WindPitchZone, WindSide};
use std::collections::BTreeMap;
use std::fmt::Debug;

/// FNV-1a, 64 bits.
fn digest<'a>(lines: impl Iterator<Item = &'a String>) -> u64 {
    lines.flat_map(|line| line.bytes().chain(*b"\n")).fold(0xcbf2_9ce4_8422_2325, |sum, byte| (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

#[derive(Default)]
struct Oracle {
    /// Name of the output, group, count and digest.
    lines: Vec<String>,
    texts: Vec<(String, String)>,
}

impl Oracle {
    fn add(&mut self, name: &str, entries: Vec<(String, String)>) {
        let mut groups = BTreeMap::<&str, Vec<&String>>::new();
        for (group, text) in &entries {
            groups.entry(group).or_default().push(text);
        }
        self.lines.push(format!("{name}\tall\t{}\t{:016x}", entries.len(), digest(entries.iter().map(|(_, text)| text))));
        for (group, texts) in groups {
            self.lines.push(format!("{name}\t{group}\t{}\t{:016x}", texts.len(), digest(texts.into_iter())));
        }
        self.texts.push((name.to_owned(), entries.into_iter().map(|(_, text)| text + "\n").collect()));
    }

    fn items<T: Debug>(&mut self, name: &str, group: &str, items: impl IntoIterator<Item = T>) {
        self.add(name, items.into_iter().map(|item| (group.to_owned(), format!("{item:?}"))).collect());
    }

    fn report(&mut self, name: &str, report: &VerificationReport) {
        // A check of no shell does not say so.
        let text = |text: String| text.replace(", shell: None", "");
        let entries = report.entries.iter().map(|entry| (format!("{:?}", entry.kind), text(format!("{entry:?}"))));
        let open = report.not_verified.iter().map(|check| ("not verified".to_owned(), text(format!("{check:?}"))));
        self.add(name, entries.chain(open).collect());
    }
}

fn seismic(oracle: &mut Oracle, name: &str, model: &AnalysisModel, norm: &dyn NormPlugin) {
    let psi = PsiFactors { psi0: 0.7, psi1: 0.5, psi2: 0.3 };
    let actions =
        [CombinationAction::explicit(0, ActionKind::PermanentStructural, psi, 1.3, 1.0), CombinationAction::explicit(1, ActionKind::Variable, psi, 1.5, 0.0)];
    let state = |limit_state, scale: f64, q| {
        let points = [(0.01, 1.0), (0.15, 2.5), (0.5, 2.5), (2.0, 0.6), (4.0, 0.2)];
        let points = points.map(|(period, value)| SpectrumPoint { period, pseudo_acceleration: scale * value }).to_vec();
        let spectrum = ResponseSpectrum { points, damping_ratio: 0.05 };
        SeismicAction {
            limit_state,
            spectra: [spectrum.clone(), spectrum.clone(), spectrum.clone()],
            elastic: [spectrum.clone(), spectrum],
            behaviour: [q, q, 1.5],
            ag: 2.0,
            corner_periods: [0.5, 2.4],
        }
    };
    let limit_states =
        [state(SeismicLimitState::Operational, 0.3, 1.0), state(SeismicLimitState::Damage, 0.4, 1.0), state(SeismicLimitState::LifeSafety, 0.5, 2.0)];
    for method in [SeismicMethod::Spectrum, SeismicMethod::LateralForces] {
        let input = SeismicDemandInput {
            actions: &actions,
            limit_states: &limit_states,
            method,
            modes: 12,
            vertical_declared: false,
            eccentricity: 0.05,
            infill: DriftLimitKind::FragileRigid,
            norm,
            settings: Settings::default(),
        };
        let name = format!("{name} {method:?}");
        match seismic_demand(model, &input) {
            Ok(mut demand) => {
                match verify_seismic(&demand, norm) {
                    Ok(report) => oracle.report(&name, &report),
                    Err(error) => oracle.items(&name, "refused", [error]),
                }
                let mut designed = model.clone();
                oracle.items(&format!("{name} beams"), "design", [design_beams_with_seismic(&mut designed, &all(model), &mut demand, norm).map(drawn)]);
                oracle.items(&format!("{name} beams set"), "reinforcement", &designed.member_reinforcement);
            }
            Err(error) => oracle.items(&name, "refused", [error]),
        }
    }
}

/// The beams of a design that draws them all.
fn drawn(design: EnvelopeDesign) -> Vec<BeamDesign> {
    assert_eq!(design.left, []);
    design.beams
}

fn building(oracle: &mut Oracle, name: &str, mut model: AnalysisModel, norm: &dyn NormPlugin) {
    let solved = all(&model);
    oracle.report(&format!("{name} as drawn"), &verify_all(&model, &solved, norm).expect("report"));
    seed_minimum_reinforcement(&mut model, norm).expect("covered");
    oracle.items(&format!("{name} minimum"), "reinforcement", &model.member_reinforcement);
    let report = verify_all(&model, &solved, norm).expect("report");
    oracle.report(&format!("{name} static"), &report);
    seismic(oracle, name, &model, norm);
    let mut designed = model.clone();
    oracle.items(&format!("{name} envelope"), "design", [design_beams_from_envelope(&mut designed, &solved, norm).map(drawn)]);
    oracle.items(&format!("{name} envelope set"), "reinforcement", &designed.member_reinforcement);
    let mut designed = model.clone();
    oracle.items(&format!("{name} redesign"), "design", [redesign(&mut designed, &report, norm)]);
    oracle.items(&format!("{name} redesign set"), "reinforcement", &designed.member_reinforcement);
    oracle.items(&format!("{name} bars"), "detail", [detail_model(&designed, norm)]);
}

/// A cross with the diagonal in tension alone and with both, a V, a portal and an eccentric bracing, under the forces given and under those of the spectrum.
fn bracings(oracle: &mut Oracle, norm: &dyn NormPlugin) {
    let (crossed, chevron) = (crossed().model, chevron().model);
    let mut both = crossed.clone();
    other_diagonal(&mut both);
    let (portal, eccentric) = (portal(true).model, eccentric(1.0).model);
    for (name, model) in [("X frame", crossed), ("X frame both", both), ("V frame", chevron), ("portal", portal), ("eccentric frame", eccentric)] {
        oracle.report(&format!("{name} static"), &verify_all(&model, &all(&model), norm).expect("report"));
        for method in [SeismicMethod::Spectrum, SeismicMethod::LateralForces] {
            oracle.report(&format!("{name} {method:?}"), &shaken(&model, method, norm));
        }
    }
}

/// Every state of the wind on every face and slope, for a closed building and for one with openings.
/// A refusal is written as none: its words are in the tests of the module.
fn wind(oracle: &mut Oracle, norm: &dyn NormPlugin) {
    use WindPitchZone::{DoubleRest, DoubleStrip, HipSide, Leeward, SingleRest, SingleStrip, Windward};
    let flat = [WindSide::Windward, WindSide::Leeward, WindSide::Parallel, WindSide::RoofWindward, WindSide::Roof];
    let sloping = [Windward, Leeward, SingleStrip, SingleRest, DoubleStrip, DoubleRest, HipSide].into_iter().flat_map(|zone| {
        [-75.0, -45.0, -20.0, -3.0, 0.0, 8.0, 15.0, 27.0, 37.0, 52.0, 70.0]
            .map(|degrees| WindSide::Pitch(WindPitch { zone, degrees, row: WindPitchRow::Alone }))
    });
    let sides = flat.into_iter().chain(sloping).collect::<Vec<_>>();
    let face = |openings| WindFace { area: 60.0, openings };
    let open = WindOpenings { negative_x: face(24.0), positive_x: face(1.0), negative_y: face(6.0), positive_y: face(6.0), roof: face(0.0) };
    let mut entries = Vec::new();
    for openings in [None, Some(open), Some(WindOpenings { negative_x: face(1.0), ..open })] {
        for direction in [WindDirection::PositiveX, WindDirection::NegativeX, WindDirection::PositiveY, WindDirection::NegativeY] {
            let input =
                WindInput { altitude: 650.0, height: 9.0, width: 20.0, depth: 12.0, friction_coefficient: 0.02, openings, direction, ..Default::default() };
            let states = norm.wind_states(&input);
            entries.push(("states".to_owned(), format!("{:?}", states.as_ref().ok())));
            for state in states.into_iter().flatten() {
                entries.push(("tangential".to_owned(), format!("{:?}", norm.wind_tangential_pressure(&state).ok())));
                entries.extend(sides.iter().map(|side| ("normal".to_owned(), format!("{side:?} {:?}", norm.wind_normal_pressure(&state, *side).ok()))));
            }
        }
    }
    oracle.add("wind", entries);
}

/// Bolted plates about the distances of Tab. 4.2.XVIII.
fn bolts(oracle: &mut Oracle, norm: &dyn NormPlugin) {
    let connector = ConnectorData {
        kind: ConnectorKind::Bolt,
        class: "8.8".into(),
        length: 0.1,
        diameter: 0.02,
        area: 245.0e-6,
        yield_strength: 640.0e6,
        ultimate_strength: 800.0e6,
        ..Default::default()
    };
    let mut entries = Vec::new();
    for exposure in [JointExposure::Exposed, JointExposure::NotExposed, JointExposure::WeatheringSteel] {
        for shear_direction in [ForceJointShearDirection::X, ForceJointShearDirection::Y] {
            for step in 0..24 {
                let (dx, dy) = (0.020 + 0.006 * f64::from(step), 0.030 + 0.005 * f64::from(step));
                let bolts = [[-dx, -dy], [dx, -dy], [0.0, 0.0], [-dx, dy], [dx, dy]].map(|[x, y]| BoltPosition { x, y }).to_vec();
                let data = ForceJointData { dimensions: [0.40, 0.40], thickness: 0.012, exposure, shear_direction, bolts, ..Default::default() };
                entries.push((format!("{exposure:?}"), format!("{shear_direction:?} {step} {:?}", data.validate_bolts(&connector, norm).expect("covered"))));
            }
        }
    }
    oracle.add("bolts", entries);
}

/// The outputs of NTC 2018, whichever way its module comes.
pub fn compare(norm: &dyn NormPlugin) {
    let mut oracle = Oracle::default();
    building(&mut oracle, "concrete", concrete().model, norm);
    building(&mut oracle, "shed", shed().model, norm);
    building(&mut oracle, "house", house().model, norm);
    building(&mut oracle, "steel frame", steel_frame().model, norm);
    building(&mut oracle, "concrete frame", concrete_frame().model, norm);
    wind(&mut oracle, norm);
    bolts(&mut oracle, norm);
    bracings(&mut oracle, norm);
    let written = oracle.lines.join("\n") + "\n";
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../structure/tests/report_oracle.tsv");
    match std::env::var("REPORT_ORACLE").as_deref() {
        Ok("write") => std::fs::write(file, &written).expect("oracle written"),
        Ok(folder) => {
            std::fs::create_dir_all(folder).expect("folder");
            for (name, text) in &oracle.texts {
                std::fs::write(format!("{folder}/{}.txt", name.replace(' ', "-")), text).expect("text written");
            }
        }
        Err(_) => {}
    }
    let known = std::fs::read_to_string(file).expect("report_oracle.tsv");
    let changed = written.lines().filter(|line| !known.lines().any(|known| known == *line)).collect::<Vec<_>>();
    assert!(changed.is_empty(), "changed:\n{}", changed.join("\n"));
    assert_eq!(written, known, "an output is gone or moved");
}
