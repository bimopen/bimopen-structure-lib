// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::i18n::{tr, trf};
use crate::{
    AnalysisError, AnalysisModel, InfillArchCheck, InfillArchInput, InfillSeismicActionInput, InfillSeismicActionResult, check_infill_arch_mechanism,
    check_infill_seismic_action,
};
use bimopen_structure_norm_api::NormPlugin;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LocalMechanismData {
    pub shell: usize,
    pub infill: usize,
    pub angle_degrees: f64,
    /// Fundamental period Ta of the panel; zero means not given.
    pub element_period: f64,
    /// Behaviour factor qa of the infill as a non-structural element, not the q of the structure; zero is that of the code.
    pub element_behaviour_factor: f64,
}

impl LocalMechanismData {
    fn behaviour_factor(&self, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
        if self.element_behaviour_factor == 0.0 { Ok(norm.infill_behaviour_factor()?) } else { Ok(self.element_behaviour_factor) }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LocalMechanismResult {
    pub length: f64,
    pub height: f64,
    pub connected_thickness: f64,
    pub weight: f64,
    pub building_period: f64,
    pub action: InfillSeismicActionResult,
    pub arch: InfillArchCheck,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LocalMechanismError {
    InvalidShell { index: usize },
    InvalidInfill { index: usize },
    ShellGeometry { index: usize },
    InfillProperties { index: usize },
    MissingBuildingPeriod,
    Analysis(AnalysisError),
}

impl LocalMechanismError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidShell { index } => trf("Meccanismo locale: guscio {index} non valido", &[("index", &(index + 1))]),
            Self::InvalidInfill { index } => trf("Meccanismo locale: tamponatura {index} non valida", &[("index", &(index + 1))]),
            Self::ShellGeometry { index } => trf("Guscio {index}: servono quattro nodi di una parete rettangolare verticale", &[("index", &(index + 1))]),
            Self::InfillProperties { index } => trf("Tamponatura {index}: spessore connesso, peso o resistenza non validi", &[("index", &(index + 1))]),
            Self::MissingBuildingPeriod => tr("Meccanismo locale: calcolare il periodo fondamentale prima della verifica").into(),
            Self::Analysis(error) => error.message(),
        }
    }
}

impl Display for LocalMechanismError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for LocalMechanismError {}

impl From<AnalysisError> for LocalMechanismError {
    fn from(error: AnalysisError) -> Self {
        Self::Analysis(error)
    }
}

pub fn evaluate_local_mechanism(
    model: &AnalysisModel,
    data: &LocalMechanismData,
    building_period: Option<f64>,
    norm: &dyn NormPlugin,
) -> Result<LocalMechanismResult, LocalMechanismError> {
    model.shells.get(data.shell).ok_or(LocalMechanismError::InvalidShell { index: data.shell })?;
    let infill = model.project.infill_types.get(data.infill).ok_or(LocalMechanismError::InvalidInfill { index: data.infill })?;
    let (length, height, centre_z) = panel_geometry(model, data.shell)?;
    let (minimum_z, maximum_z) =
        model.bounds().map(|(minimum, maximum)| (minimum.z, maximum.z)).ok_or(LocalMechanismError::ShellGeometry { index: data.shell })?;
    let building_height = maximum_z - minimum_z;
    let connected_thickness: f64 = infill.layers.iter().filter(|layer| layer.connected).map(|layer| layer.thickness).sum();
    let weight = infill.total_area_weight() * length * height;
    if !connected_thickness.is_finite()
        || connected_thickness <= 0.0
        || !weight.is_finite()
        || weight <= 0.0
        || !infill.masonry_strength.is_finite()
        || infill.masonry_strength <= 0.0
    {
        return Err(LocalMechanismError::InfillProperties { index: data.infill });
    }
    let building_period = building_period.filter(|period| period.is_finite() && *period > 0.0).ok_or(LocalMechanismError::MissingBuildingPeriod)?;
    let behaviour_factor = data.behaviour_factor(norm)?;
    if [behaviour_factor, data.element_period].into_iter().any(|value| !value.is_finite() || value <= 0.0) {
        return Err(LocalMechanismError::Analysis(AnalysisError::InvalidProperties { entity: crate::EntityKind::Shell, index: data.shell }));
    }
    // Fa = Sa·Wa/qa. Sa grows from the peak ground acceleration on site, i.e. the
    // spectrum at T = 0 (Se(0) = ag·S, for the design spectrum too), not the
    // ordinate at the building period. S is already inside Se(0), so the action is evaluated on
    // rigid and flat ground to avoid applying Ss·St twice.
    let ground_acceleration_ratio = peak_ground_acceleration(&model.project.spectrum)? / 9.81;
    let input = InfillSeismicActionInput {
        ground_acceleration_ratio,
        soil_factor: 1.0,
        topographic_factor: 1.0,
        element_period: data.element_period,
        building_period,
        centre_height: centre_z - minimum_z,
        building_height,
        weight,
        behaviour_factor,
        isolated_structure: model.project.isolated,
    };
    let action = check_infill_seismic_action(&input, norm)?;
    let arch = check_infill_arch_mechanism(
        &InfillArchInput { height, length, connected_thickness, weight, masonry_strength: infill.masonry_strength, seismic_force: action.force },
        norm,
    )?;
    Ok(LocalMechanismResult { length, height, connected_thickness, weight, building_period, action, arch })
}

/// The peak ground acceleration on site (m/s²): the spectrum at its shortest sampled period. The code
/// spectra are sampled from T = 1 ms, where Se differs from Se(0) = ag·S by well under 1 %.
fn peak_ground_acceleration(spectrum: &crate::ResponseSpectrum) -> Result<f64, AnalysisError> {
    let first = spectrum.points.first().ok_or(AnalysisError::InvalidProperties { entity: crate::EntityKind::Solver, index: 0 })?;
    let value = spectrum.evaluate(first.period)?;
    if value > 0.0 { Ok(value) } else { Err(AnalysisError::InvalidProperties { entity: crate::EntityKind::Solver, index: 0 }) }
}

fn panel_geometry(model: &AnalysisModel, index: usize) -> Result<(f64, f64, f64), LocalMechanismError> {
    let shell = &model.shells[index];
    if shell.nodes.len() != 4 {
        return Err(LocalMechanismError::ShellGeometry { index });
    }
    let mut points = [crate::V3::ZERO; 4];
    for (point, node) in points.iter_mut().zip(&shell.nodes) {
        *point = model.nodes.get(*node).map(|node| node.position).ok_or(LocalMechanismError::ShellGeometry { index })?;
    }
    let base = points[1] - points[0];
    let vertical = points[2] - points[1];
    let length = base.len();
    let height = vertical.len();
    let tolerance = 1.0e-6 * length.max(height).max(1.0);
    let valid = length > tolerance
        && height > tolerance
        && base.z.abs() <= tolerance
        && vertical.x.abs() <= tolerance
        && vertical.y.abs() <= tolerance
        && (points[3] - (points[0] + vertical)).len() <= tolerance
        && (points[3] - (points[2] - base)).len() <= tolerance;
    if !valid {
        return Err(LocalMechanismError::ShellGeometry { index });
    }
    let centre_z = points.iter().map(|point| point.z).sum::<f64>() / 4.0;
    Ok((length, height, centre_z))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Shell;
    use bimopen_structure_norm_eurocode::Eurocode;
    use bimopen_structure_norm_ntc2018::Ntc2018;
    use bimopen_structure_norm_sample::SampleCode;

    fn model_with_panel() -> AnalysisModel {
        let mut model = AnalysisModel::demo();
        model.project.infill_types = vec![crate::InfillData::sample()];
        model.shells.push(Shell { name: "Parete".into(), nodes: vec![0, 1, 5, 4], material: 0, thickness: 0.08, foundation: None });
        model.project.spectrum.damping_ratio = 0.05;
        model.project.spectrum.points =
            [(1.0, 100.0), (2.0, 300.0)].map(|(period, pseudo_acceleration)| crate::SpectrumPoint { period, pseudo_acceleration }).to_vec();
        model
    }

    fn panel_data() -> LocalMechanismData {
        LocalMechanismData { element_period: 0.1, ..LocalMechanismData::default() }
    }

    #[test]
    fn panel_period_and_masonry_strength_must_be_given() {
        let mut model = model_with_panel();
        let missing = evaluate_local_mechanism(&model, &LocalMechanismData::default(), Some(0.5), &Ntc2018);
        assert!(matches!(missing, Err(LocalMechanismError::Analysis(AnalysisError::InvalidProperties { .. }))));
        model.project.infill_types[0].masonry_strength = 0.0;
        assert_eq!(evaluate_local_mechanism(&model, &panel_data(), Some(0.5), &Ntc2018), Err(LocalMechanismError::InfillProperties { index: 0 }));
    }

    #[test]
    fn arch_mechanism_uses_real_panel_geometry_weight_and_seismic_data() {
        let model = model_with_panel();
        let data = panel_data();
        let result = evaluate_local_mechanism(&model, &data, Some(0.5), &Ntc2018).expect("valid local mechanism");
        assert!((result.length - 5.0).abs() < 1.0e-12);
        assert!((result.height - 3.0).abs() < 1.0e-12);
        assert!((result.connected_thickness - 0.08).abs() < 1.0e-12);
        assert!((result.weight - 12_000.0).abs() < 1.0e-9);
        assert!((result.building_period - 0.5).abs() < 1.0e-12);

        // Sa = α·S·[3(1 + Z/H)/(1 + (1 − Ta/T1)²) − 0.5], Fa = Sa·Wa/qa.
        // α·S = spectrum at its shortest period (1 s here, 100 m/s²) / g = 10.19368, not the ordinate at T1;
        // Z/H = 1.5/3.0, Ta/T1 = 0.1/0.5 → bracket = 3·1.5/(1 + 0.64) − 0.5 = 2.243902;
        // Sa = 10.19368·2.243902 = 22.87362, qa = 2 (element, not the structure) → Fa = 22.87362·12 000/2 = 137 241.74 N.
        let ground_ratio = 100.0 / 9.81;
        let amplification = 3.0 * (1.0 + 1.5 / 3.0) / (1.0 + (1.0_f64 - 0.1 / 0.5).powi(2)) - 0.5;
        assert!((amplification - 2.243_902_439).abs() < 1.0e-9);
        let expected_force = ground_ratio * amplification * 12_000.0 / 2.0;
        assert!((result.action.force - 137_241.74).abs() < 0.01, "{}", result.action.force);
        assert!((result.action.force - expected_force).abs() < 1.0e-8);
        let base_stress = 12_000.0 / (5.0 * 0.08);
        let middle_stress = base_stress / 2.0;
        let base_moment = 0.08 * 0.08 * 5.0 * base_stress / 2.0 * (1.0 - base_stress / (0.85 * 2.0e6));
        let middle_moment = 0.08 * 0.08 * 5.0 * middle_stress / 2.0 * (1.0 - middle_stress / (0.85 * 2.0e6));
        let expected_distributed = 4.0 * (base_moment + 2.0 * middle_moment) / 9.0;
        assert!((result.arch.distributed_capacity - expected_distributed).abs() < 1.0e-9);
        assert!((result.arch.force_capacity - expected_distributed * 3.0).abs() < 1.0e-9);
        assert!((result.arch.utilization - expected_force / (expected_distributed * 3.0)).abs() < 1.0e-9);
        assert!(!result.arch.satisfied);
    }

    #[test]
    fn infill_action_uses_ground_acceleration_and_element_behaviour_factor() {
        // Spectrum of a site with ag·S = 0.30 g rising to the plateau 0.75 g at TB = 0.15 s.
        let mut model = model_with_panel();
        model.project.spectrum = crate::ResponseSpectrum {
            points: vec![
                crate::SpectrumPoint { period: 0.001, pseudo_acceleration: 0.30 * 9.81 },
                crate::SpectrumPoint { period: 0.15, pseudo_acceleration: 0.75 * 9.81 },
                crate::SpectrumPoint { period: 2.0, pseudo_acceleration: 0.75 * 9.81 * 0.15 / 2.0 },
            ],
            damping_ratio: 0.05,
        };
        model.project.qx = 5.85;
        model.project.qy = 5.85;
        let result = evaluate_local_mechanism(&model, &panel_data(), Some(0.5), &Ntc2018).expect("valid local mechanism");
        // α·S = 0.30 (not Se(T1 = 0.5 s)/g = 0.75 + (0.35/1.85)·(0.05625 − 0.75) = 0.61875); Sa = 0.30·2.243902 = 0.673171;
        // Fa = 0.673171·12 000 N / qa = 2 → 4 039.02 N (independent of the structure's q = 5.85).
        assert!((result.action.acceleration_ratio - 0.673_170_732).abs() < 1.0e-8);
        assert!((result.action.force - 4_039.024_39).abs() < 1.0e-4);
    }

    #[test]
    fn a_behaviour_factor_not_given_is_that_of_the_code() {
        let given = LocalMechanismData { element_behaviour_factor: 3.0, ..panel_data() };
        for (code, expected) in [(&Ntc2018 as &dyn NormPlugin, 2.0), (&SampleCode, 1.25)] {
            assert_eq!(panel_data().behaviour_factor(code), Ok(expected));
            assert_eq!(given.behaviour_factor(code), Ok(3.0));
        }
        let silent = evaluate_local_mechanism(&model_with_panel(), &panel_data(), Some(0.5), &Eurocode::default());
        assert!(matches!(&silent, Err(LocalMechanismError::Analysis(AnalysisError::Norm { refusal })) if refusal.ends_with("behaviour factor of the infills")));
        let model = model_with_panel();
        let force = |data: &LocalMechanismData| evaluate_local_mechanism(&model, data, Some(0.5), &Ntc2018).expect("valid").action.force;
        assert!((force(&panel_data()) / force(&given) - 1.5).abs() < 1.0e-12);
    }

    #[test]
    fn unconnected_plaster_adds_weight_but_not_arch_thickness() {
        let mut model = model_with_panel();
        model.project.infill_types[0].layers.push(crate::InfillLayer { thickness: 0.02, unit_weight: 16_000.0, connected: false });
        let result = evaluate_local_mechanism(&model, &panel_data(), Some(0.5), &Ntc2018).expect("valid local mechanism");
        assert!((result.connected_thickness - 0.08).abs() < 1.0e-12);
        assert!((result.weight - 16_800.0).abs() < 1.0e-9);
    }

    #[test]
    fn missing_period_and_non_vertical_panels_are_typed_errors() {
        let mut model = model_with_panel();
        assert_eq!(evaluate_local_mechanism(&model, &panel_data(), None, &Ntc2018), Err(LocalMechanismError::MissingBuildingPeriod));
        model.nodes[5].position.y = 4.0;
        assert_eq!(evaluate_local_mechanism(&model, &panel_data(), Some(0.5), &Ntc2018), Err(LocalMechanismError::ShellGeometry { index: 0 }));
        model = model_with_panel();
        model.project.infill_types[0].layers[0].connected = false;
        assert_eq!(evaluate_local_mechanism(&model, &panel_data(), Some(0.5), &Ntc2018), Err(LocalMechanismError::InfillProperties { index: 0 }));
    }
}
