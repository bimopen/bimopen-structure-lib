// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::AnalysisModel;
use crate::i18n::tr;
use bimopen_structure_norm_api::{NormPlugin, Refusal};
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GlobalStabilityData {
    pub friction_angle_degrees: f64,
    pub adhesion: f64,
    pub contact_area: f64,
    pub passive_force: f64,
    pub rotation_point: [f64; 3],
    pub rotation_axis_degrees: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlobalSlidingCheck {
    pub normal_force: f64,
    pub horizontal_force: f64,
    pub friction_resistance: f64,
    pub adhesion_resistance: f64,
    /// The share that counts, times the partial factor of the base over that of the lateral surfaces: `ratio` is then compared
    /// with the factor of the base alone.
    pub passive_resistance: f64,
    pub total_resistance: f64,
    pub ratio: f64,
    pub satisfied: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlobalOverturningCheck {
    pub vertical_moment: f64,
    pub demand_moment: f64,
    pub stabilizing_moment: f64,
    pub overturning_moment: f64,
    pub ratio: f64,
    pub satisfied: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GlobalStabilityError {
    MissingBaseReactions,
    MissingContactData,
    InvalidContactData,
    InvalidResults,
    MissingOverturningReactions,
    InvalidRotationData,
    InvalidOverturningResults,
    MissingStabilizingMoment,
    /// The code of practice gives no answer, and why.
    Norm {
        refusal: String,
    },
}

impl GlobalStabilityError {
    pub fn message(&self) -> String {
        match self {
            Self::MissingBaseReactions => tr("Scorrimento globale: nessuna reazione alla base disponibile").into(),
            Self::MissingContactData => tr("Scorrimento globale: definire attrito, aderenza o spinta passiva").into(),
            Self::InvalidContactData => tr("Scorrimento globale: parametri di contatto non validi").into(),
            Self::InvalidResults => tr("Scorrimento globale: reazioni non valide o non finite").into(),
            Self::MissingOverturningReactions => tr("Ribaltamento globale: nessuna reazione alla base disponibile").into(),
            Self::InvalidRotationData => tr("Ribaltamento globale: punto o asse di rotazione non validi").into(),
            Self::InvalidOverturningResults => tr("Ribaltamento globale: reazioni non valide o non finite").into(),
            Self::MissingStabilizingMoment => tr("Ribaltamento globale: momento stabilizzante nullo").into(),
            Self::Norm { refusal } => refusal.clone(),
        }
    }
}

impl Display for GlobalStabilityError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for GlobalStabilityError {}

impl From<Refusal> for GlobalStabilityError {
    fn from(refusal: Refusal) -> Self {
        Self::Norm { refusal: refusal.to_string() }
    }
}

pub fn evaluate_global_sliding(
    model: &AnalysisModel,
    reactions: &[[f64; 6]],
    data: &GlobalStabilityData,
    norm: &dyn NormPlugin,
) -> Result<GlobalSlidingCheck, GlobalStabilityError> {
    if !data.friction_angle_degrees.is_finite()
        || !(0.0..90.0).contains(&data.friction_angle_degrees)
        || !data.adhesion.is_finite()
        || data.adhesion < 0.0
        || !data.contact_area.is_finite()
        || data.contact_area < 0.0
        || !data.passive_force.is_finite()
        || data.passive_force < 0.0
        || (data.adhesion > 0.0 && data.contact_area <= 0.0)
    {
        return Err(GlobalStabilityError::InvalidContactData);
    }
    if data.friction_angle_degrees == 0.0 && data.adhesion == 0.0 && data.passive_force == 0.0 {
        return Err(GlobalStabilityError::MissingContactData);
    }
    let nodes = base_nodes(model);
    if nodes.is_empty() {
        return Err(GlobalStabilityError::MissingBaseReactions);
    }
    let mut total = [0.0; 6];
    for node in nodes {
        let reaction = reactions.get(node).ok_or(GlobalStabilityError::InvalidResults)?;
        if reaction.iter().any(|value| !value.is_finite()) {
            return Err(GlobalStabilityError::InvalidResults);
        }
        for axis in 0..6 {
            total[axis] += reaction[axis];
        }
    }
    let normal_force = total[2];
    let horizontal_force = total[0].hypot(total[1]);
    let friction_resistance = normal_force.max(0.0) * data.friction_angle_degrees.to_radians().tan();
    let adhesion_resistance = data.adhesion * data.contact_area;
    // Only a share of the passive resistance counts, with a partial factor of its own: rescaled to that of the base, so that the
    // single ratio stays exact.
    let factors = norm.foundation_resistance_factors()?;
    let passive_resistance = factors.passive_share * data.passive_force * factors.sliding / factors.lateral_surfaces;
    let total_resistance = friction_resistance + adhesion_resistance + passive_resistance;
    if !total_resistance.is_finite() || !horizontal_force.is_finite() {
        return Err(GlobalStabilityError::InvalidResults);
    }
    let ratio = if horizontal_force > 0.0 { total_resistance / horizontal_force } else { f64::INFINITY };
    Ok(GlobalSlidingCheck {
        normal_force,
        horizontal_force,
        friction_resistance,
        adhesion_resistance,
        passive_resistance,
        total_resistance,
        ratio,
        satisfied: ratio >= factors.sliding,
    })
}

pub fn evaluate_global_overturning(
    model: &AnalysisModel,
    reactions: &[[f64; 6]],
    data: &GlobalStabilityData,
    norm: &dyn NormPlugin,
) -> Result<GlobalOverturningCheck, GlobalStabilityError> {
    if data.rotation_point.iter().any(|value| !value.is_finite()) || !data.rotation_axis_degrees.is_finite() {
        return Err(GlobalStabilityError::InvalidRotationData);
    }
    let nodes = base_nodes(model);
    if nodes.is_empty() {
        return Err(GlobalStabilityError::MissingOverturningReactions);
    }
    let angle = data.rotation_axis_degrees.to_radians();
    let axis = [angle.cos(), angle.sin()];
    let perpendicular = [-axis[1], axis[0]];
    let mut vertical_moment = 0.0;
    let mut demand_moment = 0.0;
    for node in nodes {
        let reaction = reactions.get(node).ok_or(GlobalStabilityError::InvalidOverturningResults)?;
        if reaction.iter().any(|value| !value.is_finite()) {
            return Err(GlobalStabilityError::InvalidOverturningResults);
        }
        let position = model.nodes[node].position;
        let offset = [position.x - data.rotation_point[0], position.y - data.rotation_point[1], position.z - data.rotation_point[2]];
        vertical_moment += reaction[2] * (offset[0] * perpendicular[0] + offset[1] * perpendicular[1]);
        // Moment about the axis of the horizontal reaction acting at height oz: (o x R) . a = -oz (R . p).
        demand_moment -= offset[2] * (reaction[0] * perpendicular[0] + reaction[1] * perpendicular[1]);
        demand_moment += reaction[3] * axis[0] + reaction[4] * axis[1];
    }
    if !vertical_moment.is_finite() || !demand_moment.is_finite() {
        return Err(GlobalStabilityError::InvalidOverturningResults);
    }
    if vertical_moment.abs() <= 1.0e-12 {
        return Err(GlobalStabilityError::MissingStabilizingMoment);
    }
    // The vertical reactions carry the stabilising moment; the remaining reaction moment
    // overturns only when it has the opposite sign, i.e. when it moves the resultant towards the rotation edge.
    let overturning_moment = if vertical_moment > 0.0 { (-demand_moment).max(0.0) } else { demand_moment.max(0.0) };
    let stabilizing_moment = vertical_moment.abs();
    let ratio = if overturning_moment > 0.0 { stabilizing_moment / overturning_moment } else { f64::INFINITY };
    Ok(GlobalOverturningCheck {
        vertical_moment,
        demand_moment,
        stabilizing_moment,
        overturning_moment,
        ratio,
        satisfied: ratio >= norm.foundation_resistance_factors()?.overturning,
    })
}

fn base_nodes(model: &AnalysisModel) -> Vec<usize> {
    let candidates = model
        .nodes
        .iter()
        .enumerate()
        .filter(|(index, node)| {
            model.support_at(*index).count() > 0
                || node.springs.iter().any(|value| *value != 0.0)
                || model.node_foundations.contains_key(index)
                || model.members.iter().any(|member| member.foundation.is_some() && (member.start == *index || member.end == *index))
                || model.shells.iter().any(|shell| shell.foundation.is_some() && shell.nodes.contains(index))
        })
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    let Some(elevation) = candidates.iter().map(|index| model.nodes[*index].position.z).reduce(f64::min) else { return Vec::new() };
    candidates.into_iter().filter(|index| (model.nodes[*index].position.z - elevation).abs() <= 1.0e-9).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Results, solve};
    use bimopen_structure_norm_ntc2018::Ntc2018;

    #[test]
    fn sliding_matches_hand_calculated_resistance_and_threshold() {
        let model = AnalysisModel::demo();
        let mut reactions = vec![[0.0; 6]; model.nodes.len()];
        for reaction in &mut reactions[..4] {
            *reaction = [2000.0, 1000.0, 50_000.0, 0.0, 0.0, 0.0];
        }
        let data = GlobalStabilityData { friction_angle_degrees: 30.0, adhesion: 5000.0, contact_area: 4.0, passive_force: 10_000.0, ..Default::default() };
        let check = evaluate_global_sliding(&model, &reactions, &data, &Ntc2018).expect("sliding check");
        // Hand calculation: N = 4 x 50 kN = 200 kN, H = hypot(8, 4) kN = 8.944 kN,
        // friction = 200 kN x tan 30 deg = 115.470 kN, adhesion = 5 kPa x 4 m2 = 20 kN,
        // passive on the base gamma_R = 0.5 x 10 kN x 1.1 / 1.3 = 4.231 kN,
        // total = 139.701 kN, ratio = 15.62 >= 1.1.
        let horizontal = 8000.0_f64.hypot(4000.0);
        let friction = 200_000.0 * 30.0_f64.to_radians().tan();
        let passive = 0.5 * 10_000.0 * 1.1 / 1.3;
        let resistance = friction + 20_000.0 + passive;
        assert!((check.normal_force - 200_000.0).abs() < 1.0e-9);
        assert!((check.horizontal_force - horizontal).abs() < 1.0e-9);
        assert!((check.friction_resistance - friction).abs() < 1.0e-8);
        assert!((check.passive_resistance - 4_230.769_230_769_23).abs() < 1.0e-6);
        assert!((check.total_resistance - resistance).abs() < 1.0e-8);
        assert!((check.ratio - resistance / horizontal).abs() < 1.0e-12);
        assert!(check.satisfied);
        let weak = GlobalStabilityData { friction_angle_degrees: 1.0, adhesion: 0.0, contact_area: 0.0, passive_force: 0.0, ..Default::default() };
        assert!(!evaluate_global_sliding(&model, &reactions, &weak, &Ntc2018).expect("weak contact").satisfied);
    }

    #[test]
    fn sliding_counts_half_passive_resistance_with_lateral_gamma() {
        // Hand calculation:
        // N = 100 kN, tan 45 deg = 1, Sp = 50 kN, H = 120 kN.
        // Rd = 100 / 1.1 + 0.5 x 50 / 1.3 = 90.909 + 19.231 = 110.140 kN < 120 kN -> not satisfied.
        // On the single ratio: (100 + 0.5 x 50 x 1.1 / 1.3) / 120 = 121.154 / 120 = 1.00962 < 1.1.
        // Counting the whole passive force at gamma_R = 1.1 gave 150 / 120 = 1.25 (wrongly satisfied).
        let model = AnalysisModel::demo();
        let mut reactions = vec![[0.0; 6]; model.nodes.len()];
        for reaction in &mut reactions[..4] {
            *reaction = [30_000.0, 0.0, 25_000.0, 0.0, 0.0, 0.0];
        }
        let data = GlobalStabilityData { friction_angle_degrees: 45.0, passive_force: 50_000.0, ..Default::default() };
        let check = evaluate_global_sliding(&model, &reactions, &data, &Ntc2018).expect("sliding check");
        assert!((check.horizontal_force - 120_000.0).abs() < 1.0e-9);
        assert!((check.passive_resistance - 21_153.846_153_846_15).abs() < 1.0e-6);
        assert!((check.ratio - 121_153.846_153_846_15 / 120_000.0).abs() < 1.0e-9);
        assert!((check.ratio * 120_000.0 / 1.1 - 110_139.860_139_86).abs() < 1.0e-4);
        assert!(!check.satisfied);
    }

    #[test]
    fn sliding_uses_real_solver_reactions() {
        let model = AnalysisModel::demo();
        let Results { reactions, .. } = solve(&model, &crate::Settings::default()).expect("demo solution");
        let data = GlobalStabilityData { friction_angle_degrees: 30.0, adhesion: 0.0, contact_area: 0.0, passive_force: 0.0, ..Default::default() };
        let check = evaluate_global_sliding(&model, &reactions, &data, &Ntc2018).expect("solver sliding check");
        let expected = std::array::from_fn::<_, 6, _>(|axis| (0..4).map(|node| reactions[node][axis]).sum::<f64>());
        assert!((check.normal_force - expected[2]).abs() < 1.0e-8);
        assert!((check.horizontal_force - expected[0].hypot(expected[1])).abs() < 1.0e-8);
        assert!((check.friction_resistance - expected[2].max(0.0) * 30.0_f64.to_radians().tan()).abs() < 1.0e-8);
    }

    #[test]
    fn sliding_validates_data_and_zero_horizontal_demand() {
        let model = AnalysisModel::demo();
        assert_eq!(evaluate_global_sliding(&model, &[[0.0; 6]; 8], &GlobalStabilityData::default(), &Ntc2018), Err(GlobalStabilityError::MissingContactData));
        let data = GlobalStabilityData { friction_angle_degrees: 30.0, adhesion: 100.0, contact_area: 0.0, passive_force: 0.0, ..Default::default() };
        assert_eq!(evaluate_global_sliding(&model, &[[0.0; 6]; 8], &data, &Ntc2018), Err(GlobalStabilityError::InvalidContactData));
        let data = GlobalStabilityData { friction_angle_degrees: 30.0, adhesion: 0.0, contact_area: 0.0, passive_force: 0.0, ..Default::default() };
        let check = evaluate_global_sliding(&model, &[[0.0; 6]; 8], &data, &Ntc2018).expect("zero demand");
        assert!(check.ratio.is_infinite());
        assert!(check.satisfied);
        let empty = AnalysisModel::default();
        assert_eq!(evaluate_global_sliding(&empty, &[], &data, &Ntc2018), Err(GlobalStabilityError::MissingBaseReactions));
    }

    #[test]
    fn overturning_matches_hand_calculated_moments_and_threshold() {
        let model = AnalysisModel::demo();
        let mut reactions = vec![[0.0; 6]; model.nodes.len()];
        for reaction in &mut reactions[..4] {
            reaction[2] = 10_000.0;
        }
        // Axis along +y through the origin: p = (-1, 0). The base nodes 0..3 sit at x = 0, 5, 0, 5 m, so
        // V = -sum(Rz x) = -(10 kN x 10 m) = -100 kN m: the resultant lies on the +x side of the axis.
        // A reaction My = +20 kN m balances an applied My = -20 kN m (load towards -x), which tips the
        // structure about the x = 0 edge: overturning = 20 kN m, ratio = 100 / 20 = 5.
        reactions[1][4] = 20_000.0;
        let data = GlobalStabilityData { rotation_axis_degrees: 90.0, ..Default::default() };
        let check = evaluate_global_overturning(&model, &reactions, &data, &Ntc2018).expect("overturning check");
        assert!((check.vertical_moment + 100_000.0).abs() < 1.0e-8);
        assert!((check.demand_moment - 20_000.0).abs() < 1.0e-8);
        assert!((check.stabilizing_moment - 100_000.0).abs() < 1.0e-8);
        assert!((check.overturning_moment - 20_000.0).abs() < 1.0e-8);
        assert!((check.ratio - 5.0).abs() < 1.0e-12);
        assert!(check.satisfied);
        reactions[1][4] = 250_000.0;
        assert!(!evaluate_global_overturning(&model, &reactions, &data, &Ntc2018).expect("weak overturning check").satisfied);
        // A reaction moment of the same sign as V pushes the resultant away from the edge: no overturning.
        reactions[1][4] = -250_000.0;
        assert!(evaluate_global_overturning(&model, &reactions, &data, &Ntc2018).expect("stabilising moment").ratio.is_infinite());
        reactions[1][4] = 0.0;
        assert!(evaluate_global_overturning(&model, &reactions, &data, &Ntc2018).expect("zero overturning demand").ratio.is_infinite());
    }

    #[test]
    fn overturning_validates_rotation_reactions_and_stabilizing_moment() {
        let model = AnalysisModel::demo();
        let reactions = vec![[0.0; 6]; model.nodes.len()];
        assert_eq!(
            evaluate_global_overturning(&model, &reactions, &GlobalStabilityData::default(), &Ntc2018),
            Err(GlobalStabilityError::MissingStabilizingMoment)
        );
        let invalid = GlobalStabilityData { rotation_point: [f64::NAN, 0.0, 0.0], ..Default::default() };
        assert_eq!(evaluate_global_overturning(&model, &reactions, &invalid, &Ntc2018), Err(GlobalStabilityError::InvalidRotationData));
        assert_eq!(
            evaluate_global_overturning(&AnalysisModel::default(), &[], &GlobalStabilityData::default(), &Ntc2018),
            Err(GlobalStabilityError::MissingOverturningReactions)
        );
    }
}
