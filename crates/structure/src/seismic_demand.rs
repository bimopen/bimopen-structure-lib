// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! From model, spectra and load categories to the seismic demand that the member checks read.
//!
//! Lateral forces give ordinary load combinations of signed cases. The response spectrum gives magnitudes without a sign
//! (the combination of the modes has none): each component of the force of a section is the greatest of the directional combinations, the
//! components are taken as simultaneous, and every combination of the signs of N, My and Mz is handed to the checks. That is
//! conservative, because the greatest values do not occur together. The two shears and the torque take the sign that adds to
//! the vertical loads and, in further states, the opposite one.

use crate::accidental_eccentricity::accidental_torques;
use crate::i18n::{tr, trf};
use crate::secondary::Lean;
use crate::seismic_pushover::{Hinges, Pushover, PushoverRun};
use crate::shell_walls::RowForce;
use crate::static_seismic::{main_mode, nodal_weights};
use crate::storey::{storey_theta, worst_drift};
use crate::{
    AnalysisError, AnalysisModel, CombinationAction, CombinationTerm, CombinedResults, DirectionResponse, DirectionalModes, DriftLimitKind, EntityKind,
    EnvelopeMember, EnvelopeResults, EnvelopeShell, Extrema, LoadCase, LoadCombination, MemberForces, ModalMode, NodeLoad, Results, SeismicAction,
    SeismicCases, SeismicDirection, SeismicLimitState, Settings, StaticSeismicInput, StaticSeismicResult, StoreyDrift, StoreyTheta, VerificationKind,
    VerificationLimitState, VerticalCause, combine_results, directional_sum, displacement_ductility, gravity_combinations, member_forces_at,
    member_forces_at_combined, modal_response, seismic_combinations, seismic_mass, solve, solve_modal, solve_static_seismic, storey_drift, storey_second_order,
    storeys, vertical_component_causes, with_load_masses,
};
use bimopen_structure_norm_api::NormPlugin;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SeismicMethod {
    /// Linear dynamic analysis.
    Spectrum,
    /// Linear static analysis.
    LateralForces,
    /// Nonlinear static analysis, of the plastic hinges of the project; the elastic spectra are read and not q.
    Pushover,
}

pub struct SeismicDemandInput<'a> {
    /// Permanent, prestress and variable actions with their ψ factors.
    pub actions: &'a [CombinationAction],
    /// The limit states to analyse, each with its spectra.
    pub limit_states: &'a [SeismicAction],
    pub method: SeismicMethod,
    /// Modes to compute; the lateral forces read from them the period of each direction.
    pub modes: usize,
    /// The vertical component is due for a reason that the model does not show (thrusting structures, suspended floors, spans of slabs).
    pub vertical_declared: bool,
    /// Accidental eccentricity over the dimension of the building, `SeismicRules::accidental_eccentricity`.
    pub eccentricity: f64,
    /// The infill that limits the drift.
    pub infill: DriftLimitKind,
    pub norm: &'a dyn NormPlugin,
    pub settings: Settings,
}

/// Something the seismic checks could not cover: the result is not verified on that account.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SeismicIssue {
    /// The modes computed carry less of the mass along `axis` than the code asks.
    ParticipatingMass { axis: usize, total: f64 },
    /// A mode of the missing mass along `axis` can be due, and the last ones computed still are.
    ModesLeftOut { axis: usize, missing: f64 },
    /// The code does not allow the lateral forces with this period, or in a building irregular in elevation.
    LateralForcesNotAllowed { axis: usize, period: f64 },
    /// The period of the main mode along `axis` is beyond the last one of the spectrum.
    PeriodBeyondSpectrum { axis: usize, period: f64, last: f64 },
    /// θ asks for a nonlinear analysis, or is not admitted.
    SecondOrder { axis: usize, lower: f64, theta: f64 },
    /// θ or the drift of a storey could not be computed.
    StoreyNotAssessed { lower: f64 },
    /// The model has no floors to read storeys from.
    NoStoreys,
    /// No spectrum of the limit state that the usage class wants for the drift.
    DriftNotAssessed(SeismicLimitState),
    /// The code of the project gives no limit to the drift.
    DriftLimitNotGiven,
    /// No spectrum of a limit state at which the code wants the strength.
    StrengthNotAssessed(SeismicLimitState),
    /// The code of the project does not say whether the strength is checked at the limit state.
    StrengthNotGiven(SeismicLimitState),
    /// No spectrum of the limit state of collapse for the ductility of a nonlinear analysis.
    DuctilityNotAssessed,
    /// No capacity curve along `axis`: the vertical loads alone cannot be carried, or nothing resists the forces.
    PushoverNotRun { axis: usize },
    /// The displacement reached a tenth of the height without a collapse.
    PushoverNoCollapse { axis: usize },
    /// The period or the mass of the fundamental mode ask for storey forces that could not be read.
    PushoverPrincipalForces { axis: usize },
    /// An extremity of the plan stops or goes back while the building advances: it gives no capacity curve.
    PushoverControlPoint { axis: usize },
    /// A level taken as a turret: its displacement is not followed.
    TurretLeftOut { level: f64 },
    /// The section of a member gives no law for its plastic hinges: it stays elastic.
    HingeNotDerived { member: usize, reason: crate::HingeRefusal },
    /// The hinges of a member have the law of the weaker sense of bending in both.
    HingeWeakerSense { member: usize },
    /// A steel jacket on the member gives nothing to the rotations of its hinges.
    HingeJacketLeftOut { member: usize, reason: crate::JacketRefusal },
    /// With the axial force of a pushover (N, compression positive) My or θu of a hinge of the member change by this share
    /// of those used, which are for the vertical loads; none when the section gives no law at that force.
    HingeAxialForce { member: usize, compression: f64, change: Option<f64> },
    /// θ is not negligible at the target: the curve has no second-order effects.
    PushoverSecondOrder { axis: usize, lower: f64, theta: f64 },
    /// The code of the project does not say when the vertical component is due, and nobody declared it: it is left out.
    VerticalNotAssessed,
    /// The vertical component is due and the pushover leaves it out.
    PushoverVertical,
    /// The interstorey drift bounds the displacement of a masonry at this limit state, and is not checked there.
    MasonryDrift(SeismicLimitState),
    /// A building of confined masonry: its panels are checked without what confines them.
    ConfinedMasonry,
    /// The code of the project does not give the forces of the pushover, its equivalent system or its demand: it is not run.
    PushoverRulesNotGiven,
    /// The code of the project does not say when the forces of the pushover have to follow the yielding.
    AdaptiveNotAssessed,
    /// By the periods of its torsional modes the adaptive distribution is due.
    TorsionallyFlexible,
    /// The case has loads and the choices of the project do not say what it is: neither its weight nor its mass is there.
    CaseNotListed { case: usize },
    /// The results of this analysis do not reach the checks.
    NotCarried(UncarriedAnalysis),
    /// The code of the project does not say how much of the mass the modes have to carry.
    ModalMassNotAssessed,
    /// The code of the project does not say when the lateral forces are allowed.
    LateralForcesNotAssessed,
    /// The secondary members are analysed with their stiffness, as the others.
    SecondaryCounted,
    /// The share of the secondary members in the stiffness of a storey could not be computed.
    SecondaryShareUnknown { lower: f64 },
    /// The code of the project does not say what θ asks for: no amplification is taken.
    SecondOrderNotAssessed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum UncarriedAnalysis {
    Isolators,
    Pushover,
    TimeHistory,
}

impl SeismicIssue {
    /// The check that is missing, with the limit state it belongs to.
    pub fn check(self) -> (VerificationKind, VerificationLimitState) {
        match self {
            Self::DriftNotAssessed(state) => (VerificationKind::GlobalDrift, state.into()),
            Self::DriftLimitNotGiven => (VerificationKind::GlobalDrift, VerificationLimitState::Damage),
            Self::StrengthNotAssessed(state) | Self::StrengthNotGiven(state) => (VerificationKind::SeismicAnalysis, state.into()),
            Self::MasonryDrift(state) => (VerificationKind::GlobalDrift, state.into()),
            Self::DuctilityNotAssessed => (VerificationKind::SeismicAnalysis, VerificationLimitState::Collapse),
            _ => (VerificationKind::SeismicAnalysis, VerificationLimitState::Seismic),
        }
    }

    pub fn message(self) -> String {
        let name = |axis: usize| ["X", "Y", "Z"][axis];
        let percent = |share: f64| format!("{:.1}", 100.0 * share);
        match self {
            Self::ParticipatingMass { axis, total } => trf(
                "Analisi modale: massa partecipante {total}% in direzione {axis}, meno di quanto richiede la norma",
                &[("total", &percent(total)), ("axis", &name(axis))],
            ),
            Self::ModesLeftOut { axis, missing } => trf(
                "Analisi modale: manca il {missing}% della massa in direzione {axis}, tra i modi non calcolati possono essercene di dovuti",
                &[("missing", &percent(missing)), ("axis", &name(axis))],
            ),
            Self::LateralForcesNotAllowed { axis, period } => trf(
                "Analisi statica lineare non ammessa in direzione {axis}: T1 = {period} s o edificio irregolare in altezza",
                &[("axis", &name(axis)), ("period", &format!("{period:.2}"))],
            ),
            Self::PeriodBeyondSpectrum { axis, period, last } => trf(
                "Periodo proprio {period} s in direzione {axis}, oltre i {last} s dello spettro: l'azione sismica non è definita",
                &[("period", &format!("{period:.2}")), ("axis", &name(axis)), ("last", &format!("{last:.2}"))],
            ),
            Self::SecondOrder { axis, lower, theta } => trf(
                "Secondo ordine in direzione {axis}, piano a quota {lower} m: θ = {theta}, serve un'analisi non lineare",
                &[("axis", &name(axis)), ("lower", &format!("{lower:.2}")), ("theta", &format!("{theta:.3}"))],
            ),
            Self::StoreyNotAssessed { lower } => {
                trf("Piano a quota {lower} m: spostamento di interpiano o θ non calcolabili", &[("lower", &format!("{lower:.2}"))])
            }
            Self::SecondaryCounted => tr("Elementi secondari: in questa analisi hanno la loro rigidezza e resistono al sisma come gli altri").into(),
            Self::SecondaryShareUnknown { lower } => {
                trf("Elementi secondari: quota di rigidezza del piano a quota {lower} m non calcolabile", &[("lower", &format!("{lower:.2}"))])
            }
            Self::ModalMassNotAssessed => tr("La norma non dice quanta massa devono avere i modi: non verificata").into(),
            Self::LateralForcesNotAssessed => tr("La norma non dice quando è ammessa l'analisi statica lineare: non verificato").into(),
            Self::SecondOrderNotAssessed => tr("La norma non dà i limiti di θ: effetti del secondo ordine non verificati").into(),
            Self::NoStoreys => tr("Nessun piano riconosciuto: spostamenti di interpiano e θ non verificati").into(),
            Self::DriftNotAssessed(_) => tr("Manca lo spettro dello stato limite per gli spostamenti di interpiano").into(),
            Self::DriftLimitNotGiven => tr("La norma non dà i limiti di spostamento di interpiano: non verificati").into(),
            Self::StrengthNotAssessed(state) => trf("Manca lo spettro {state}: resistenza sismica non verificata", &[("state", &state.code())]),
            Self::StrengthNotGiven(state) => {
                trf("La norma non dice se allo stato limite {state} si verifica la resistenza: non verificata", &[("state", &state.code())])
            }
            Self::VerticalNotAssessed => tr("La norma non dice quando è dovuta la componente verticale del sisma: non considerata").into(),
            Self::DuctilityNotAssessed => tr("Manca lo spettro SLC: duttilità non verificata").into(),
            Self::PushoverNotRun { axis } => trf("Pushover in direzione {axis}: curva di capacità non determinabile", &[("axis", &name(axis))]),
            Self::PushoverNoCollapse { axis } => trf("Pushover in direzione {axis}: nessun collasso entro un decimo dell'altezza", &[("axis", &name(axis))]),
            Self::PushoverPrincipalForces { axis } => {
                trf("Pushover in direzione {axis}: servono le forze di piano dell'analisi dinamica, non determinabili", &[("axis", &name(axis))])
            }
            Self::PushoverControlPoint { axis } => trf(
                "Pushover in direzione {axis}: un'estremità della pianta non segue il moto dell'edificio, curva non determinabile",
                &[("axis", &name(axis))],
            ),
            Self::TurretLeftOut { level } => {
                trf("Pushover: livello a quota {level} m considerato torrino, non usato come punto di controllo", &[("level", &level)])
            }
            Self::HingeNotDerived { member, reason } => {
                let reason = match reason {
                    crate::HingeRefusal::Material => tr("il testo non dà una legge completa per questo elemento"),
                    crate::HingeRefusal::Shape => tr("Verifica non disponibile per questa forma di sezione"),
                    crate::HingeRefusal::MissingData => tr("Manca un dato necessario alla verifica"),
                    crate::HingeRefusal::OffAxes => tr("asse di flessione fuori dagli assi globali"),
                    crate::HingeRefusal::ShearSpan => tr("luce di taglio non determinabile"),
                    crate::HingeRefusal::Brittle => tr("la sezione non ha riserva plastica dopo lo snervamento"),
                    crate::HingeRefusal::Strains => tr("la norma non dà le deformazioni limite del calcestruzzo"),
                    crate::HingeRefusal::Rotations => tr("la norma non dà le rotazioni delle cerniere"),
                    crate::HingeRefusal::OutOfPlane => tr("fuori dal suo piano una parete in muratura non ha cerniere"),
                    crate::HingeRefusal::MasonryType => tr("manca la tipologia della muratura esistente"),
                    crate::HingeRefusal::MasonryCracking => {
                        tr("manca la resistenza τ0 della muratura, o l'ingranamento e la resistenza dei blocchi se è regolare")
                    }
                    crate::HingeRefusal::SpandrelHold => tr("mancano dati di ciò che regge la fascia"),
                    crate::HingeRefusal::MasonryMeanStrength => tr("mancano le resistenze medie della muratura nuova"),
                    crate::HingeRefusal::MasonryReinforcement => tr("mancano dati dell'armatura della muratura, o il testo non ne dà la legge"),
                    crate::HingeRefusal::MasonryComposite => tr("il testo non dà una legge per la muratura con un rinforzo composito"),
                    crate::HingeRefusal::AxialForce => tr("lo sforzo normale non lascia resistenza a flessione alla muratura"),
                };
                trf("Cerniere dell'asta {member} non ricavabili dalla sezione: {reason}", &[("member", &(member + 1)), ("reason", &reason)])
            }
            Self::HingeWeakerSense { member } => {
                trf("Cerniere dell'asta {member}: legge del verso più debole usata in entrambi i versi", &[("member", &(member + 1))])
            }
            Self::HingeJacketLeftOut { member, reason } => {
                let reason = match reason {
                    crate::JacketRefusal::Data => tr("dati mancanti o fuori dai limiti della norma"),
                    crate::JacketRefusal::Lap => tr("la sovrapposizione delle barre non è trattenuta come chiede la norma"),
                };
                trf("Cerniere dell'asta {member}: camicia in acciaio non contata nelle rotazioni: {reason}", &[("member", &(member + 1)), ("reason", &reason)])
            }
            Self::HingeAxialForce { member, compression, change } => {
                let (member, force) = (member + 1, format!("{:.0}", compression / 1.0e3));
                match change {
                    Some(change) => trf(
                        "Cerniere dell'asta {member}: con N = {force} kN nel pushover My o θu variano del {change}%, legge ricavata per i carichi verticali",
                        &[("member", &member), ("force", &force), ("change", &format!("{:+.0}", 100.0 * change))],
                    ),
                    None => trf(
                        "Cerniere dell'asta {member}: con N = {force} kN nel pushover la sezione non dà una legge, usata quella dei carichi verticali",
                        &[("member", &member), ("force", &force)],
                    ),
                }
            }
            Self::PushoverSecondOrder { axis, lower, theta } => trf(
                "Pushover in direzione {axis}, piano a quota {lower} m: θ = {theta}, effetti del secondo ordine non inclusi",
                &[("axis", &name(axis)), ("lower", &format!("{lower:.2}")), ("theta", &format!("{theta:.3}"))],
            ),
            Self::MasonryDrift(state) => {
                trf("Pushover: spostamenti di interpiano che limitano la capacità della muratura non verificati allo {state}", &[("state", &state.code())])
            }
            Self::ConfinedMasonry => {
                tr("Muratura confinata: le sue verifiche non ci sono, i pannelli sono verificati senza gli elementi che li confinano").into()
            }
            Self::PushoverRulesNotGiven => tr("La norma non dà le regole dell'analisi statica non lineare: non eseguita").into(),
            Self::AdaptiveNotAssessed => tr("Pushover: la norma non dice quando serve la distribuzione adattiva, non verificato").into(),
            Self::PushoverVertical => tr("Pushover: componente verticale non considerata").into(),
            Self::TorsionallyFlexible => tr("Pushover: struttura deformabile torsionalmente, manca la distribuzione adattiva").into(),
            Self::CaseNotListed { case } => {
                trf("Condizione di carico {case}: ha carichi e manca tra le azioni dell'analisi sismica, non considerata", &[("case", &(case + 1))])
            }
            Self::NotCarried(UncarriedAnalysis::Isolators) => tr("Isolatori: non considerati nelle verifiche").into(),
            Self::NotCarried(UncarriedAnalysis::Pushover) => tr("Pushover: risultati non riportati nelle verifiche").into(),
            Self::NotCarried(UncarriedAnalysis::TimeHistory) => tr("Analisi nel tempo: risultati non riportati nelle verifiche").into(),
        }
    }
}

/// Analyses set up in the project whose results no check reads.
pub fn uncarried_analyses(model: &AnalysisModel) -> Vec<UncarriedAnalysis> {
    let project = &model.project;
    let blank = crate::ProjectData::default();
    let mut output = Vec::new();
    if project.isolated || model.links.iter().any(|link| link.isolator) {
        output.push(UncarriedAnalysis::Isolators);
    }
    if !project.member_plastic_hinges.is_empty() || !project.member_section_hinges.is_empty() || project.frame_pushover != blank.frame_pushover {
        output.push(UncarriedAnalysis::Pushover);
    }
    // The projects saved when a damping was written for all still have it.
    let time_history = crate::TimeHistoryInput { damping_ratio: None, ..project.time_history.clone() };
    if time_history != blank.time_history || project.nonlinear_time_history != blank.nonlinear_time_history {
        output.push(UncarriedAnalysis::TimeHistory);
    }
    output
}

/// The demand of one limit state.
#[derive(Clone, Debug)]
pub struct LimitStateDemand {
    pub limit_state: SeismicLimitState,
    /// Period (s) of the mode with the largest mass along x and y.
    pub periods: [f64; 2],
    /// 1/(1 − θ) applied to the effects of the two horizontal components.
    pub amplification: [f64; 2],
    /// The share of the other components beside the whole leading one; 0 where each run follows one axis alone, as in the pushover.
    pub directional_share: f64,
    /// q along x and y; 1 in the pushover.
    pub behaviour: [f64; 2],
    /// μd of each component: the displacements of the analysis are divided by q.
    pub ductility: [f64; 3],
    /// θ of every storey along x and y; at the limit state of life safety only, or at the targets of the pushover.
    pub second_order: [Vec<StoreyTheta>; 2],
    /// Drift of every storey, at the limit state that the usage class asks for.
    pub drifts: Vec<StoreyDrift>,
    /// The strength checks are due at this limit state; otherwise only the drift is.
    pub checks_strength: bool,
    /// Combinations of [`SeismicDemand::model`]: those of the lateral forces, or one for each state of the response spectrum.
    /// These, and the only one of a limit state without strength checks, name a case without results: they cannot be solved
    /// by superposition.
    pub combinations: std::ops::Range<usize>,
    /// The states of the response spectrum; empty for lateral forces.
    pub states: Vec<SignedState>,
    /// The components, with the signs of their modes.
    pub responses: [Option<DirectionResponse>; 3],
    /// The runs of the pushover, one for each of `combinations`, that give the structure at the target of the run.
    pub pushover: Vec<PushoverRun>,
}

impl LimitStateDemand {
    fn factor(&self, axis: usize) -> f64 {
        self.amplification.get(axis).copied().unwrap_or(1.0)
    }

    /// The seismic part of an effect with one component leading, or the greatest of the permutations.
    fn magnitude(&self, leading: Option<usize>, value: impl Fn(&Results) -> f64 + Copy) -> f64 {
        let parts = std::array::from_fn(|axis| self.responses[axis].as_ref().map_or(0.0, |response| self.factor(axis) * response.magnitude(value)));
        leading.map_or_else(|| directional_sum(parts, self.directional_share), |leading| led_sum(parts, leading, self.directional_share))
    }
}

/// The forces of one member under the response spectrum.
pub struct MemberDemand<'a> {
    demand: &'a SeismicDemand,
    limit: &'a LimitStateDemand,
    member: usize,
    length: f64,
    effects: Vec<MemberEffect>,
    lean: Option<Lean>,
}

struct MemberEffect {
    axis: usize,
    factor: f64,
    /// ΣΣρij·Ai·Bj of each force for start-start, start-end and end-end.
    squares: [[f64; 3]; 6],
    torsion: [[f64; 6]; 2],
}

impl MemberDemand<'_> {
    pub fn states(&self) -> &[SignedState] {
        &self.limit.states
    }

    /// The seismic part of N, Vy, Vz, T, My, Mz at a station, without signs.
    pub fn magnitudes(&self, leading: usize, station: f64) -> [f64; 6] {
        let t = station / self.length;
        std::array::from_fn(|component| {
            let mut parts = [0.0; 3];
            for effect in &self.effects {
                let [start, mixed, end] = effect.squares[component];
                let modes = ((1.0 - t).powi(2) * start + 2.0 * t * (1.0 - t) * mixed + t * t * end).max(0.0).sqrt();
                let torsion = (1.0 - t) * effect.torsion[0][component] + t * effect.torsion[1][component];
                parts[effect.axis] = effect.factor * (modes + torsion.abs());
            }
            led_sum(parts, leading, self.limit.directional_share)
        })
    }

    /// The part of [`Self::forces`] that is the earthquake; the shears follow the sign of N.
    pub(crate) fn seismic(&self, state: SignedState, station: f64) -> MemberForces {
        let magnitudes = self.magnitudes(state.leading, station);
        let part = |component: usize, positive: bool| if positive { magnitudes[component] } else { -magnitudes[component] };
        MemberForces {
            axial: part(0, state.axial),
            shear_y: part(1, state.axial),
            shear_z: part(2, state.axial),
            torsion: part(3, state.axial),
            moment_y: part(4, state.moment_y),
            moment_z: part(5, state.moment_z),
        }
    }

    /// The forces at a station in one state.
    pub fn forces(&self, state: SignedState, station: f64) -> Result<MemberForces, AnalysisError> {
        let mut gravity = Vec::with_capacity(self.demand.gravity.len());
        for combination in &self.demand.gravity {
            gravity.push(components(member_forces_at_combined(&self.demand.model, combination, &self.demand.solved, self.member, station)?));
        }
        let seismic = self.magnitudes(state.leading, station);
        let part = |component: usize| (bounds(gravity.iter().map(|forces| forces[component])), seismic[component]);
        let forces = MemberForces {
            axial: with_sign(part(0), state.axial),
            shear_y: with_shear_sign(part(1), state),
            shear_z: with_shear_sign(part(2), state),
            torsion: with_shear_sign(part(3), state),
            moment_y: with_sign(part(4), state.moment_y),
            moment_z: with_sign(part(5), state.moment_z),
        };
        Ok(self.lean.map_or(forces, |lean| lean.add(forces, station / self.length, [state.moment_y, state.moment_z])))
    }
}

fn components(forces: MemberForces) -> [f64; 6] {
    [forces.axial, forces.shear_y, forces.shear_z, forces.torsion, forces.moment_y, forces.moment_z]
}

fn led_sum(parts: [f64; 3], leading: usize, share: f64) -> f64 {
    parts.iter().enumerate().map(|(axis, part)| if axis == leading { *part } else { share * part }).sum()
}

fn with_sign(([least, greatest], seismic): ([f64; 2], f64), positive: bool) -> f64 {
    if positive { greatest + seismic } else { least - seismic }
}

fn with_shear_sign(part: ([f64; 2], f64), state: SignedState) -> f64 {
    let (up, down) = (with_sign(part, true), with_sign(part, false));
    if (up.abs() >= down.abs()) == state.shear_adds { up } else { down }
}

/// The signs given to the seismic part of the forces of a section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignedState {
    /// The component with factor 1.00.
    pub leading: usize,
    pub axial: bool,
    pub moment_y: bool,
    pub moment_z: bool,
    /// Shears and torque add to those of the vertical loads.
    pub shear_adds: bool,
}

impl SignedState {
    /// The leading component and the signs of N, My, Mz and of the shears against those of the vertical loads.
    pub fn label(self) -> String {
        let sign = |positive: bool| if positive { '+' } else { '-' };
        let axis = ["Ex", "Ey", "Ez"][self.leading];
        format!("{axis} {}N {}My {}Mz {}V", sign(self.axial), sign(self.moment_y), sign(self.moment_z), sign(self.shear_adds))
    }
}

/// The seismic demand of a building.
#[derive(Clone, Debug)]
pub struct SeismicDemand {
    /// The model with the seismic load cases, and with the combinations when the method is that of the lateral forces.
    pub model: AnalysisModel,
    /// The solved cases of `model` that the combinations need.
    pub solved: Vec<(usize, Results)>,
    /// The vertical loads of the seismic combination, complete and with the helping variable loads left out.
    pub gravity: Vec<LoadCombination>,
    /// Results of `gravity`, in the same order.
    pub vertical_loads: Vec<Results>,
    pub limit_states: Vec<LimitStateDemand>,
    /// Mass of each mode over the total, along x, y and z.
    pub participation: Vec<[f64; 3]>,
    /// Why the vertical component is due; empty when it is not, or when only declared.
    pub vertical_causes: Vec<VerticalCause>,
    pub vertical: bool,
    pub issues: Vec<SeismicIssue>,
    /// Of the members that carry weight alone, when the earthquake is analysed without their stiffness.
    pub secondary: Option<crate::secondary::SecondaryDemand>,
}

impl SeismicDemand {
    /// Of the vertical loads that are alternatives, those that gave the masses: the heaviest. The names of the combinations tell them.
    pub fn mass_cases(&self) -> Vec<usize> {
        mass_cases(&self.model, &self.gravity)
    }

    /// No reason to call the seismic analysis not verified.
    pub fn complete(&self) -> bool {
        self.issues.is_empty()
    }

    /// Sum of the participating masses along x, y and z.
    pub fn total_mass(&self) -> [f64; 3] {
        std::array::from_fn(|axis| self.participation.iter().map(|mode| mode[axis]).sum())
    }

    /// The forces of a member in the states of the response spectrum of a limit state.
    pub fn member(&self, limit_state: usize, member: usize) -> Result<MemberDemand<'_>, AnalysisError> {
        let invalid = AnalysisError::InvalidReference { entity: EntityKind::Member, index: member };
        let (Some(limit), Some(data)) = (self.limit_states.get(limit_state), self.model.members.get(member)) else { return Err(invalid) };
        let length = (self.model.nodes[data.end].position - self.model.nodes[data.start].position).len();
        let mut effects = Vec::new();
        for (axis, response) in limit.responses.iter().enumerate() {
            let Some(response) = response else { continue };
            // Without loads on the member its forces are linear between the ends, for every mode.
            let ends = |results: &Results| -> Result<[[f64; 6]; 2], AnalysisError> {
                Ok([components(member_forces_at(&self.model, results, member, 0.0)?), components(member_forces_at(&self.model, results, member, length)?)])
            };
            let modes = response.modes.modes.iter().map(ends).collect::<Result<Vec<_>, _>>()?;
            let squares = std::array::from_fn(|component| {
                let [start, end] = [0, 1].map(|end: usize| modes.iter().map(|mode| mode[end][component]).collect::<Vec<_>>());
                [response.modes.product_of(&start, &start), response.modes.product_of(&start, &end), response.modes.product_of(&end, &end)]
            });
            let torsion = response.torsion.as_ref().map(ends).transpose()?.unwrap_or_default();
            effects.push(MemberEffect { axis, factor: limit.factor(axis), squares, torsion });
        }
        Ok(MemberDemand { demand: self, limit, member, length, effects, lean: Lean::of(self, member) })
    }

    /// The reactions of every node in a state of the response spectrum: the vertical force follows the sign of N, the moments
    /// about x and y those of My and Mz, the horizontal forces and the torque that of the shears.
    pub fn reactions(&self, limit_state: usize, state: SignedState) -> Vec<[f64; 6]> {
        let limit = &self.limit_states[limit_state];
        (0..self.model.nodes.len())
            .map(|node| {
                let part = |dof: usize| {
                    let value = |results: &Results| results.reactions[node][dof];
                    let seismic = limit.magnitude(Some(state.leading), value);
                    let range = bounds(self.vertical_loads.iter().map(value));
                    (range, seismic)
                };
                [
                    with_shear_sign(part(0), state),
                    with_shear_sign(part(1), state),
                    with_sign(part(2), state.axial),
                    with_sign(part(3), state.moment_y),
                    with_sign(part(4), state.moment_z),
                    with_shear_sign(part(5), state),
                ]
            })
            .collect()
    }

    /// The resultants of every shell in a state of the response spectrum: the membrane forces along the axes follow the sign of
    /// N, the moments mx and my those of My and Mz, the shears and the twisting moment that of the shears.
    pub fn shells(&self, limit_state: usize, state: SignedState) -> Vec<crate::ShellResult> {
        let limit = &self.limit_states[limit_state];
        (0..self.model.shells.len())
            .map(|shell| {
                let part = |value: &dyn Fn(&crate::ShellResult) -> f64| {
                    let of = |results: &Results| value(&results.shells[shell]);
                    (bounds(self.vertical_loads.iter().map(of)), limit.magnitude(Some(state.leading), of))
                };
                let axial = |index: usize| with_sign(part(&|shell| shell.membrane_forces[index]), state.axial);
                crate::ShellResult {
                    membrane_forces: [axial(0), axial(1), with_shear_sign(part(&|shell| shell.membrane_forces[2]), state)],
                    // In the plane of the shell, as a wall is bent about its strong axis.
                    membrane_moments: std::array::from_fn(|axis| {
                        std::array::from_fn(|index| with_sign(part(&|shell| shell.membrane_moments[axis][index]), state.moment_y))
                    }),
                    plate_moments: [
                        with_sign(part(&|shell| shell.plate_moments[0]), state.moment_y),
                        with_sign(part(&|shell| shell.plate_moments[1]), state.moment_z),
                        with_shear_sign(part(&|shell| shell.plate_moments[2]), state),
                    ],
                    transverse_shear: std::array::from_fn(|index| with_shear_sign(part(&|shell| shell.transverse_shear[index]), state)),
                    soil_pressure: std::array::from_fn(|index| with_sign(part(&|shell| shell.soil_pressure[index]), state.axial)),
                }
            })
            .collect()
    }

    /// A resultant of several shells in a state of the response spectrum, with the sign the state gives to that of a member.
    pub(crate) fn shell_row(&self, limit_state: usize, state: SignedState, force: RowForce, value: &dyn Fn(&[crate::ShellResult]) -> f64) -> f64 {
        let of = |results: &Results| value(&results.shells);
        let part = (bounds(self.vertical_loads.iter().map(of)), self.limit_states[limit_state].magnitude(Some(state.leading), of));
        match force {
            RowForce::Axial => with_sign(part, state.axial),
            RowForce::Moment => with_sign(part, state.moment_y),
            RowForce::Shear => with_shear_sign(part, state),
        }
    }

    /// The greatest magnitude of a displacement: μd times that of the seismic action, and that of the vertical loads.
    pub fn displacement(&self, limit_state: usize, value: impl Fn(&Results) -> f64 + Copy) -> f64 {
        let limit = &self.limit_states[limit_state];
        if !limit.pushover.is_empty() {
            return self.targets(limit).iter().map(|results| value(results).abs()).fold(0.0, f64::max);
        }
        let [least, greatest] = bounds(self.vertical_loads.iter().map(value));
        let parts = std::array::from_fn(|axis| {
            limit.responses[axis].as_ref().map_or(0.0, |response| limit.ductility[axis] * limit.factor(axis) * response.magnitude(value))
        });
        least.abs().max(greatest.abs()) + directional_sum(parts, limit.directional_share)
    }

    /// The structure at the target of every run of the pushover.
    fn targets(&self, limit: &LimitStateDemand) -> Vec<Results> {
        let solved = |index| combined(&self.model.combinations[index], &self.solved).expect("the cases of a run are solved");
        limit.combinations.clone().filter(|_| !limit.pushover.is_empty()).map(solved).collect()
    }

    /// The forces of a member in a combination that is solved by superposition; a secondary one leans to the side that the combination pushes it.
    pub(crate) fn combination_forces(&self, combination: usize, member: usize, station: f64, lean: Option<&Lean>) -> Result<MemberForces, AnalysisError> {
        let model = &self.model;
        let forces = member_forces_at_combined(model, &model.combinations[combination], &self.solved, member, station)?;
        let Some(lean) = lean else { return Ok(forces) };
        let data = &model.members[member];
        let pushed = combine_results(&crate::seismic_verification::shaking(self, combination), &self.solved)?.displacements;
        let moved = crate::V3::new(pushed[data.end][0] - pushed[data.start][0], pushed[data.end][1] - pushed[data.start][1], 0.0);
        let [_, y, z] = crate::solver::member_axes(model, data);
        let length = (model.nodes[data.end].position - model.nodes[data.start].position).len();
        Ok(lean.add(forces, station / length, [moved.dot(z) >= 0.0, moved.dot(y) >= 0.0]))
    }

    /// The forces of a member at each station in every combination or state that asks for strength.
    pub fn strength_forces(&self, member: usize, stations: &[f64]) -> Result<Vec<Vec<MemberForces>>, AnalysisError> {
        let mut output = vec![Vec::new(); stations.len()];
        for (index, limit) in self.limit_states.iter().enumerate().filter(|(_, limit)| limit.checks_strength) {
            let demand = self.member(index, member)?;
            for (forces, station) in output.iter_mut().zip(stations) {
                for state in &limit.states {
                    forces.push(demand.forces(*state, *station)?);
                }
                for combination in limit.combinations.clone().filter(|_| limit.states.is_empty()) {
                    forces.push(self.combination_forces(combination, member, *station, demand.lean.as_ref())?);
                }
            }
        }
        Ok(output)
    }

    /// Least and greatest value of every result in the seismic combinations of a limit state; not simultaneous.
    pub fn envelope(&self, limit_state: usize) -> EnvelopeResults {
        let limit = &self.limit_states[limit_state];
        let targets = self.targets(limit);
        let of = |value: &dyn Fn(&Results) -> f64| {
            if !targets.is_empty() {
                let [minimum, maximum] = bounds(targets.iter().map(value));
                return Extrema { minimum, maximum };
            }
            let seismic = limit.magnitude(None, value);
            let [least, greatest] = bounds(self.vertical_loads.iter().map(value));
            Extrema { minimum: least - seismic, maximum: greatest + seismic }
        };
        let nodes = 0..self.model.nodes.len();
        EnvelopeResults {
            displacements: nodes.clone().map(|node| std::array::from_fn(|dof| of(&|results| results.displacements[node][dof]))).collect(),
            reactions: nodes.map(|node| std::array::from_fn(|dof| of(&|results| results.reactions[node][dof]))).collect(),
            members: (0..self.model.members.len())
                .map(|member| EnvelopeMember {
                    local_end_forces: std::array::from_fn(|index| of(&|results| results.members[member].local_end_forces[index])),
                    soil_pressure: std::array::from_fn(|end| std::array::from_fn(|axis| of(&|results| results.members[member].soil_pressure[end][axis]))),
                })
                .collect(),
            shells: (0..self.model.shells.len())
                .map(|shell| EnvelopeShell {
                    membrane_forces: std::array::from_fn(|index| of(&|results| results.shells[shell].membrane_forces[index])),
                    membrane_moments: std::array::from_fn(|axis| {
                        std::array::from_fn(|index| of(&|results| results.shells[shell].membrane_moments[axis][index]))
                    }),
                    plate_moments: std::array::from_fn(|index| of(&|results| results.shells[shell].plate_moments[index])),
                    transverse_shear: std::array::from_fn(|index| of(&|results| results.shells[shell].transverse_shear[index])),
                    soil_pressure: std::array::from_fn(|index| of(&|results| results.shells[shell].soil_pressure[index])),
                })
                .collect(),
        }
    }
}

/// The seismic demand of a model, for each limit state given.
pub fn seismic_demand(model: &AnalysisModel, input: &SeismicDemandInput) -> Result<SeismicDemand, AnalysisError> {
    if !(input.eccentricity.is_finite() && input.eccentricity >= 0.0) || input.limit_states.is_empty() {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Solver, index: 0 });
    }
    if let Some(case) = input.actions.iter().map(|action| action.case).find(|case| *case >= model.load_cases.len()) {
        return Err(AnalysisError::InvalidLoadCase { case });
    }
    let mut gravity = gravity_combinations(input.actions, &model.exclusive_cases, input.norm)?;
    let pushed = input.method == SeismicMethod::Pushover;
    let has_secondary = crate::secondary::any(model);
    let counted;
    let model = if pushed && has_secondary {
        counted = crate::secondary::all_primary(model);
        &counted
    } else {
        model
    };
    let mut issues: Vec<SeismicIssue> =
        uncarried_analyses(model).into_iter().filter(|analysis| !(pushed && *analysis == UncarriedAnalysis::Pushover)).map(SeismicIssue::NotCarried).collect();
    issues.extend((pushed && has_secondary).then_some(SeismicIssue::SecondaryCounted));
    let greatest_ag = input.limit_states.iter().map(|action| action.ag).fold(0.0, f64::max);
    let (vertical_causes, vertical) = match input.norm.vertical_component_limits() {
        Ok(limits) => {
            let causes = vertical_component_causes(model, &limits);
            let due = (input.vertical_declared || !causes.is_empty()) && greatest_ag >= limits.ground_acceleration;
            (causes, due)
        }
        Err(_) => {
            issues.extend((!input.vertical_declared).then_some(SeismicIssue::VerticalNotAssessed));
            (Vec::new(), input.vertical_declared)
        }
    };

    // The masses of the actions, of the exclusive ones those of the combination.
    let factors = input.actions.iter().map(|action| Ok((action.case, input.norm.seismic_mass_factor(action)?))).collect::<Result<Vec<_>, AnalysisError>>()?;
    let mass_terms = |combination: &LoadCombination| -> Vec<(usize, f64)> {
        let present = |case: usize| !model.exclusive_cases.contains_key(&case) || combination.terms.iter().any(|term| term.case == case);
        factors.iter().copied().filter(|(case, _)| present(*case)).collect()
    };
    // Of the exclusive vertical loads the heaviest gives the masses, and the axial forces of the laws of the hinges.
    if input.actions.iter().any(|action| model.exclusive_cases.contains_key(&action.case)) {
        let mass = |combination: &LoadCombination| {
            let (heavy, case) = with_masses(model, &mass_terms(combination));
            seismic_mass(&heavy, case, SeismicDirection::Z)
        };
        let mut heaviest = (0, mass(&gravity[0]));
        for (index, combination) in gravity.iter().enumerate().skip(1) {
            let other = mass(combination);
            if other > heaviest.1 {
                heaviest = (index, other);
            }
        }
        gravity[..=heaviest.0].rotate_right(1);
    }
    let mass_terms = mass_terms(&gravity[0]);
    let with_laws;
    let model = if pushed {
        with_laws = crate::rc_hinge::with_section_hinges(model, &gravity[0], &mass_terms, input.settings, &mut issues, input.norm)?;
        &with_laws
    } else {
        model
    };
    let (analysed, hinges) = if pushed { Hinges::insert(model).map(|(hinged, hinges)| (hinged, Some(hinges)))? } else { (model.clone(), None) };
    let earthquake = (!pushed && has_secondary).then(|| crate::secondary::without_stiffness(model));
    let (heavy, weight_case) = with_masses(earthquake.as_ref().unwrap_or(&analysed), &mass_terms);
    let modal = solve_modal(&heavy, input.modes, &Settings { load_case: weight_case, ..input.settings })?;
    modal.modes.iter().try_for_each(ModalMode::held)?;
    let participation: Vec<[f64; 3]> = modal.modes.iter().map(|mode| mode.participation).collect();
    // A direction in which nothing can move, as y in a plane frame, has no seismic action.
    let directions = [SeismicDirection::X, SeismicDirection::Y, SeismicDirection::Z];
    let axes: Vec<usize> = (0..if vertical { 3 } else { 2 }).filter(|axis| seismic_mass(&heavy, weight_case, directions[*axis]) > 0.0).collect();
    if input.method == SeismicMethod::Spectrum {
        let due = input.norm.modal_mass().ok();
        if due.is_none() {
            issues.push(SeismicIssue::ModalMassNotAssessed);
        }
        for (&axis, due) in axes.iter().flat_map(|axis| due.map(|due| (axis, due))) {
            let total: f64 = participation.iter().map(|mode| mode[axis]).sum();
            if total < due.total {
                issues.push(SeismicIssue::ParticipatingMass { axis, total });
            } else if let Some(significant) = due.mode.filter(|share| 1.0 - total > *share) {
                // The last three modes: one for each direction and the torsion of a floor.
                let last = participation.iter().rev().take(3).map(|mode| mode[axis]).fold(0.0, f64::max);
                if last >= significant {
                    issues.push(SeismicIssue::ModesLeftOut { axis, missing: 1.0 - total });
                }
            }
        }
    }

    let mut working = Working::new(analysed, input.settings);
    working.earthquake = earthquake;
    for case in input.actions.iter().map(|action| action.case) {
        working.solve(case)?;
    }
    let mut vertical_loads = gravity.iter().map(|combination| combined(combination, &working.solved)).collect::<Result<Vec<_>, _>>()?;
    // The nodes of the hinges come after those of the model.
    vertical_loads.iter_mut().for_each(|results| keep_nodes(results, model.nodes.len()));
    let storeys = storeys(model);
    if storeys.is_empty() {
        issues.push(SeismicIssue::NoStoreys);
    }
    let masonry = |material: usize| model.project.material_data.get(&material).is_some_and(|data| data.kind == crate::MaterialKind::Masonry);
    let mut materials = model.members.iter().map(|member| member.material).chain(model.shells.iter().map(|shell| shell.material));
    if input.infill == DriftLimitKind::ConfinedMasonry && materials.any(masonry) {
        issues.push(SeismicIssue::ConfinedMasonry);
    }
    let usage = model.project.usage;
    let drift_limit = input.norm.drift_limit(input.infill, usage).ok();
    match drift_limit {
        Some(limit) if input.limit_states.iter().any(|action| action.limit_state == limit.limit_state) => {}
        Some(limit) => issues.push(SeismicIssue::DriftNotAssessed(limit.limit_state)),
        None => issues.push(SeismicIssue::DriftLimitNotGiven),
    }
    for state in [SeismicLimitState::LifeSafety, SeismicLimitState::Damage, SeismicLimitState::Operational, SeismicLimitState::Collapse] {
        match (input.norm.strength_due(usage, state), input.limit_states.iter().any(|action| action.limit_state == state)) {
            (Ok(true), false) => issues.push(SeismicIssue::StrengthNotAssessed(state)),
            (Err(_), true) => issues.push(SeismicIssue::StrengthNotGiven(state)),
            _ => {}
        }
    }

    if let Some(mut hinges) = hinges {
        hinges.solve_units(&mut working)?;
        let (bare, weight_case) = with_masses(model, &mass_terms);
        let masses = [SeismicDirection::X, SeismicDirection::Y].map(|direction| nodal_weights(&bare, weight_case, direction).0);
        let pushover =
            Pushover { model, modal: &modal, masses, storeys: &storeys, gravity: &gravity, eccentricity: input.eccentricity, infill: input.infill, hinges };
        let limit_states = pushover_states(&mut working, &pushover, input, &axes, &vertical_loads, &mut issues)?;
        if vertical {
            issues.push(SeismicIssue::PushoverVertical);
        }
        let mut output = model.clone();
        output.load_cases = working.model.load_cases;
        output.combinations = working.model.combinations;
        output.project.combination_limit_states = working.model.project.combination_limit_states;
        // The loads on the hinges have no node here: their cases keep the results alone.
        output.node_loads = working.model.node_loads;
        let of_hinge = |load: &NodeLoad| load.node >= model.nodes.len();
        let units: std::collections::BTreeSet<usize> = output.node_loads.iter().filter(|load| of_hinge(load)).map(|load| load.case).collect();
        output.node_loads.retain(|load| !units.contains(&load.case));
        let mut solved = working.solved;
        solved.iter_mut().for_each(|(_, results)| keep_nodes(results, model.nodes.len()));
        return Ok(SeismicDemand {
            model: output,
            solved,
            gravity,
            vertical_loads,
            limit_states,
            participation,
            vertical_causes,
            vertical,
            issues,
            secondary: None,
        });
    }

    let secondary = if has_secondary {
        let (bare, weight_case) = with_masses(model, &mass_terms);
        let masses = nodal_weights(&bare, weight_case, SeismicDirection::X).0;
        let shares = crate::secondary::shares(model, &storeys, &masses, input.settings, &mut issues)?;
        Some(crate::secondary::SecondaryDemand { shares, rules: input.norm.secondary_members() })
    } else {
        None
    };
    // The members alone, without the posts under what the secondary walls hold up.
    let shaken = working.earthquake.as_ref().map(|earthquake| {
        let mut shaken = earthquake.clone();
        shaken.members.truncate(model.members.len());
        shaken
    });
    let shaken_storeys = shaken.as_ref().map_or_else(Vec::new, crate::storeys);
    let directional_share = input.norm.directional_share()?;
    let mut limit_states = Vec::with_capacity(input.limit_states.len());
    for action in input.limit_states {
        let main = |axis: usize| main_mode(&modal.modes, axis).map_or(0.0, |mode| mode.period);
        let periods = [main(0), main(1)];
        let mut cases = SeismicCases { components: [None; 3], torsion: [None; 2] };
        let mut responses: [Option<DirectionResponse>; 3] = [None, None, None];
        let mut ductility = [1.0; 3];
        let effect = working.push_case(format!("{} E", action.limit_state.code()), Vec::new());
        for &axis in &axes {
            if let Some(last) = action.spectra[axis].points.last().map(|point| point.period).filter(|last| axis < 2 && main(axis) > *last) {
                add(&mut issues, SeismicIssue::PeriodBeyondSpectrum { axis, period: main(axis), last });
            }
            ductility[axis] = displacement_ductility(action.behaviour[axis], main(axis), action.corner_periods[0], input.norm)?;
            // The modes alone need no lateral forces, nor their λ.
            let twisted = axis < 2 && input.eccentricity > 0.0;
            let lateral = if input.method != SeismicMethod::Spectrum || twisted {
                lateral_forces(&heavy, weight_case, action, axis, main(axis), input.norm)?.nodal_loads
            } else {
                Vec::new()
            };
            let modes = match input.method {
                SeismicMethod::Spectrum => {
                    let mut modes = modal_response(working.earthquake.as_ref().unwrap_or(&working.model), &modal, &action.spectra[axis], axis, effect)?;
                    modes.modes.iter_mut().for_each(|mode| mode.members.truncate(model.members.len()));
                    modes
                }
                SeismicMethod::LateralForces | SeismicMethod::Pushover => {
                    if axis < 2 {
                        match input.norm.admits_lateral_forces(periods[axis], action.corner_periods, model.project.regular_elevation) {
                            Ok(true) => {}
                            Ok(false) => add(&mut issues, SeismicIssue::LateralForcesNotAllowed { axis, period: periods[axis] }),
                            Err(_) => add(&mut issues, SeismicIssue::LateralForcesNotAssessed),
                        }
                    }
                    let case = working.push_case(format!("{} E{}", action.limit_state.code(), ["x", "y", "z"][axis]), lateral.clone());
                    cases.components[axis] = Some(case);
                    DirectionalModes { modes: vec![working.solve(case)?.clone()], correlation: vec![1.0] }
                }
            };
            let torsion = if twisted {
                let torques = accidental_torques(model, &lateral, axis, input.eccentricity, 0);
                let case = working.push_case(format!("{} T{}", action.limit_state.code(), ["x", "y"][axis]), torques);
                cases.torsion[axis] = Some(case);
                Some(working.solve(case)?.clone())
            } else {
                None
            };
            responses[axis] = Some(DirectionResponse { modes, torsion });
        }

        let mut second_order: [Vec<StoreyTheta>; 2] = Default::default();
        let mut amplification = [1.0_f64; 2];
        if action.limit_state == SeismicLimitState::LifeSafety {
            for (index, storey) in storeys.iter().enumerate() {
                if storey.crossed_by_links || !storey.has_verticals() {
                    issues.push(SeismicIssue::StoreyNotAssessed { lower: storey.lower });
                    continue;
                }
                let vertical_load = -storey.force(model, &vertical_loads[0].displacements, &vertical_loads[0].members)?.z;
                for axis in 0..2 {
                    let Some(response) = &responses[axis] else { continue };
                    let check = match storey_second_order(
                        shaken.as_ref().unwrap_or(model),
                        shaken_storeys.get(index).unwrap_or(storey),
                        response,
                        axis,
                        vertical_load,
                        ductility[axis],
                        input.norm,
                    ) {
                        Ok(check) => check,
                        Err(AnalysisError::Norm { .. }) => {
                            add(&mut issues, SeismicIssue::SecondOrderNotAssessed);
                            continue;
                        }
                        Err(_) => {
                            issues.push(SeismicIssue::StoreyNotAssessed { lower: storey.lower });
                            continue;
                        }
                    };
                    let effects = input.norm.second_order(check.theta)?;
                    if matches!(check.level, crate::GeometricThetaLevel::NonlinearRequired | crate::GeometricThetaLevel::ReviewDesign) {
                        issues.push(SeismicIssue::SecondOrder { axis, lower: storey.lower, theta: check.theta });
                    }
                    amplification[axis] = amplification[axis].max(effects.amplification);
                    second_order[axis].push(check);
                }
            }
        }

        let mut drifts = Vec::new();
        if let Some(limit) = drift_limit.filter(|limit| limit.limit_state == action.limit_state) {
            for storey in &storeys {
                let least_greatest = |pair: [usize; 2], axis: usize| {
                    let relative = |results: &Results| results.displacements[pair[1]][axis] - results.displacements[pair[0]][axis];
                    bounds(vertical_loads.iter().map(relative))
                };
                match storey_drift(storey, &responses, action.behaviour, directional_share, least_greatest, limit.ratio)? {
                    Some(drift) => drifts.push(drift),
                    None => issues.push(SeismicIssue::StoreyNotAssessed { lower: storey.lower }),
                }
            }
        }

        let first = working.model.combinations.len();
        let checks_strength = input.norm.strength_due(usage, action.limit_state).unwrap_or(false);
        let mut states = Vec::new();
        let unsolved = |name: String| {
            let terms = gravity[0].terms.iter().copied().chain([CombinationTerm { case: effect, factor: 1.0 }]).collect();
            LoadCombination { name, terms }
        };
        let code = limit_state_name(model, &gravity, action.limit_state);
        let combinations = if !checks_strength {
            vec![unsolved(code)]
        } else if input.method == SeismicMethod::LateralForces {
            seismic_combinations(&code, &gravity, &cases, amplification, directional_share)
        } else {
            states = signed_states(&axes);
            states.iter().map(|state| unsolved(format!("{code} {}", state.label()))).collect()
        };
        for combination in combinations {
            working.model.project.combination_limit_states.insert(working.model.combinations.len(), action.limit_state.into());
            working.model.combinations.push(combination);
        }
        limit_states.push(LimitStateDemand {
            limit_state: action.limit_state,
            periods,
            amplification,
            directional_share,
            behaviour: [action.behaviour[0], action.behaviour[1]],
            ductility,
            second_order,
            drifts,
            checks_strength,
            combinations: first..working.model.combinations.len(),
            states,
            responses,
            pushover: Vec::new(),
        });
    }
    Ok(SeismicDemand {
        model: working.model,
        solved: working.solved,
        gravity,
        vertical_loads,
        limit_states,
        participation,
        vertical_causes,
        vertical,
        issues,
        secondary,
    })
}

/// Runs the pushover at every limit state, with the drifts and θ at the targets.
fn pushover_states(
    working: &mut Working,
    pushover: &Pushover,
    input: &SeismicDemandInput,
    axes: &[usize],
    vertical_loads: &[Results],
    issues: &mut Vec<SeismicIssue>,
) -> Result<Vec<LimitStateDemand>, AnalysisError> {
    let usage = pushover.model.project.usage;
    let drift_limit = input.norm.drift_limit(input.infill, usage).ok();
    let nodes = pushover.model.nodes.len();
    if !input.limit_states.iter().any(|action| action.limit_state == SeismicLimitState::Collapse) {
        issues.push(SeismicIssue::DuctilityNotAssessed);
    }
    if let Some((torsional, main)) = pushover.torsional_period() {
        match input.norm.adaptive_distribution_due(torsional, main) {
            Ok(true) => issues.push(SeismicIssue::TorsionallyFlexible),
            Ok(false) => {}
            Err(_) => issues.push(SeismicIssue::AdaptiveNotAssessed),
        }
    }
    let mut limit_states = Vec::with_capacity(input.limit_states.len());
    let mut axial = crate::rc_hinge::AxialForces::new(pushover.model);
    for action in input.limit_states {
        let first = working.model.combinations.len();
        let mut runs = Vec::new();
        let mut drifts: Vec<Option<StoreyDrift>> = vec![None; pushover.storeys.len()];
        let mut second_order: [Vec<StoreyTheta>; 2] = Default::default();
        for &axis in axes.iter().filter(|axis| **axis < 2) {
            let mut worst: Vec<Option<StoreyTheta>> = vec![None; pushover.storeys.len()];
            for (run, combination) in pushover.runs(working, action, axis, input.norm, issues)? {
                let mut target = combined(&combination, &working.solved)?;
                keep_nodes(&mut target, nodes);
                axial.read(&target);
                for (index, storey) in pushover.storeys.iter().enumerate() {
                    if storey.crossed_by_links || !storey.has_verticals() {
                        add(issues, SeismicIssue::StoreyNotAssessed { lower: storey.lower });
                        continue;
                    }
                    if let Some(limit) = drift_limit.filter(|limit| limit.limit_state == action.limit_state) {
                        let moved = |pair: [usize; 2], axis: usize| target.displacements[pair[1]][axis] - target.displacements[pair[0]][axis];
                        let drift = worst_drift(storey, moved, limit.ratio)?;
                        if drift.is_some_and(|drift| drifts[index].is_none_or(|kept| drift.check.utilization > kept.check.utilization)) {
                            drifts[index] = drift;
                        }
                    }
                    let gravity = &vertical_loads[run.gravity];
                    let still = storey.force(pushover.model, &gravity.displacements, &gravity.members)?;
                    let force = storey.force(pushover.model, &target.displacements, &target.members)? - still;
                    let shear = if axis == 0 { force.x } else { force.y };
                    let drift = storey.mean_drift(&target.displacements)[axis] - storey.mean_drift(&gravity.displacements)[axis];
                    match storey_theta(storey, (-still.z).max(0.0), shear.abs(), drift.abs(), input.norm) {
                        Ok(theta) if worst[index].as_ref().is_none_or(|kept| theta.theta > kept.theta) => worst[index] = Some(theta),
                        Ok(_) => {}
                        Err(AnalysisError::Norm { .. }) => add(issues, SeismicIssue::SecondOrderNotAssessed),
                        Err(_) => add(issues, SeismicIssue::StoreyNotAssessed { lower: storey.lower }),
                    }
                }
                working.model.project.combination_limit_states.insert(working.model.combinations.len(), action.limit_state.into());
                working.model.combinations.push(combination);
                runs.push(run);
            }
            for check in worst.into_iter().flatten() {
                if check.level != crate::GeometricThetaLevel::None {
                    add(issues, SeismicIssue::PushoverSecondOrder { axis, lower: check.lower, theta: check.theta });
                }
                second_order[axis].push(check);
            }
        }
        limit_states.push(LimitStateDemand {
            limit_state: action.limit_state,
            periods: [0, 1].map(|axis| main_mode(&pushover.modal.modes, axis).map_or(0.0, |mode| mode.period)),
            amplification: [1.0; 2],
            directional_share: 0.0,
            behaviour: [1.0; 2],
            ductility: [1.0; 3],
            second_order,
            drifts: drifts.into_iter().flatten().collect(),
            checks_strength: input.norm.strength_due(usage, action.limit_state).unwrap_or(false),
            combinations: first..working.model.combinations.len(),
            states: Vec::new(),
            responses: [None, None, None],
            pushover: runs,
        });
    }
    axial.report(pushover.model, issues, input.norm);
    Ok(limit_states)
}

fn keep_nodes(results: &mut Results, count: usize) {
    results.displacements.truncate(count);
    results.reactions.truncate(count);
}

pub(crate) fn add(issues: &mut Vec<SeismicIssue>, issue: SeismicIssue) {
    if !issues.contains(&issue) {
        issues.push(issue);
    }
}

fn mass_cases(model: &AnalysisModel, gravity: &[LoadCombination]) -> Vec<usize> {
    let group = |case: usize| model.exclusive_cases.get(&case);
    let has_alternative = |case: usize| {
        let others = gravity.iter().flat_map(|combination| &combination.terms).filter(|term| term.case != case);
        group(case).is_some() && others.into_iter().any(|term| group(term.case) == group(case))
    };
    gravity[0].terms.iter().map(|term| term.case).filter(|case| has_alternative(*case)).collect()
}

/// The limit state, with the alternative that gave the masses when there is one: the start of the names of its combinations.
pub(crate) fn limit_state_name(model: &AnalysisModel, gravity: &[LoadCombination], limit_state: SeismicLimitState) -> String {
    let names: Vec<&str> = mass_cases(model, gravity).into_iter().map(|case| model.load_cases[case].name.as_str()).collect();
    if names.is_empty() {
        return limit_state.code().to_string();
    }
    trf("{name} [masse: {cases}]", &[("name", &limit_state.code()), ("cases", &names.join(", "))])
}

pub(crate) struct Working {
    pub model: AnalysisModel,
    pub solved: Vec<(usize, Results)>,
    settings: Settings,
    /// The structure of the cases that are added, when it is not that of the vertical loads.
    pub earthquake: Option<AnalysisModel>,
    own_cases: usize,
}

impl Working {
    pub fn new(model: AnalysisModel, settings: Settings) -> Self {
        Self { own_cases: model.load_cases.len(), model, solved: Vec::new(), settings, earthquake: None }
    }

    /// A weightless load case with these nodal loads.
    pub fn push_case(&mut self, name: String, loads: Vec<NodeLoad>) -> usize {
        let case = self.model.load_cases.len();
        self.model.load_cases.push(LoadCase { name, self_weight_factor: 0.0 });
        self.model.node_loads.extend(loads.into_iter().map(|load| NodeLoad { case, ..load }));
        case
    }

    pub fn results(&self, case: usize) -> Result<&Results, AnalysisError> {
        self.solved.iter().find(|(solved, _)| *solved == case).map(|(_, results)| results).ok_or(AnalysisError::InvalidLoadCase { case })
    }

    pub fn solve(&mut self, case: usize) -> Result<&Results, AnalysisError> {
        let index = match self.solved.iter().position(|(solved, _)| *solved == case) {
            Some(index) => index,
            None => {
                let settings = Settings { load_case: case, ..self.settings };
                let results = match self.earthquake.as_mut().filter(|_| case >= self.own_cases) {
                    Some(earthquake) => {
                        earthquake.load_cases.clone_from(&self.model.load_cases);
                        earthquake.node_loads.clone_from(&self.model.node_loads);
                        let mut results = solve(earthquake, &settings)?;
                        results.members.truncate(self.model.members.len());
                        results
                    }
                    None => solve(&self.model, &settings)?,
                };
                self.solved.push((case, results));
                self.solved.len() - 1
            }
        };
        Ok(&self.solved[index].1)
    }
}

/// The model with the masses of the vertical loads, each case with its factor, and a case with the self weight alone. The masses on
/// the restrained translations are left out: they do not move with respect to the ground.
pub(crate) fn with_masses(model: &AnalysisModel, terms: &[(usize, f64)]) -> (AnalysisModel, usize) {
    let mut heavy = with_load_masses(model, terms);
    for node in 0..heavy.nodes.len() {
        let support = model.support_at(node);
        for axis in (0..3).filter(|axis| support.get(*axis)) {
            heavy.nodes[node].mass[axis] = 0.0;
        }
    }
    heavy.load_cases.push(LoadCase { name: "Mass".into(), self_weight_factor: 1.0 });
    let case = heavy.load_cases.len() - 1;
    (heavy, case)
}

fn lateral_forces(
    heavy: &AnalysisModel,
    weight_case: usize,
    action: &SeismicAction,
    axis: usize,
    period: f64,
    norm: &dyn NormPlugin,
) -> Result<StaticSeismicResult, AnalysisError> {
    let input = StaticSeismicInput {
        case: weight_case,
        weight_case,
        direction: [SeismicDirection::X, SeismicDirection::Y, SeismicDirection::Z][axis],
        period: Some(period),
        characteristic_period: Some(action.corner_periods[0]),
        lambda: None,
        spectrum: action.spectra[axis].clone(),
    };
    solve_static_seismic(heavy, &input, norm)
}

fn signed_states(axes: &[usize]) -> Vec<SignedState> {
    axes.iter()
        .flat_map(|&leading| {
            (0..16_u8).map(move |bits| SignedState {
                leading,
                axial: bits & 1 == 0,
                moment_y: bits & 2 == 0,
                moment_z: bits & 4 == 0,
                shear_adds: bits & 8 == 0,
            })
        })
        .collect()
}

fn bounds(values: impl Iterator<Item = f64>) -> [f64; 2] {
    values.fold([f64::INFINITY, f64::NEG_INFINITY], |[least, greatest], value| [least.min(value), greatest.max(value)])
}

fn combined(combination: &LoadCombination, solved: &[(usize, Results)]) -> Result<Results, AnalysisError> {
    let CombinedResults { displacements, reactions, members, shells } = combine_results(combination, solved)?;
    Ok(Results { case: 0, displacements, reactions, members, shells, relative_residual: 0.0 })
}
