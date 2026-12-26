// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Component checks of bolted end-plate joints, by the rules of the code of practice. Forces are in newtons and stresses in pascals.

use crate::i18n::{tr, trf};
use crate::{ConnectorData, ConnectorKind, ForceJointData, ForceJointPlateShape, ForceJointShearDirection};
use bimopen_structure_norm_api::{ChoiceId, NormPlugin, Refusal, SteelBearing, SteelBlockTearing, SteelBlockTearingResistance, SteelBoltShear, SteelTStub};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoltShearInput<'a> {
    pub connector: &'a ConnectorData,
    pub bolt_count: usize,
    pub total_shear: f64,
    pub threads_in_shear_plane: bool,
    pub gamma_m2: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoltShearCheck {
    pub alpha_v: f64,
    pub gamma_m2: f64,
    pub shear_per_bolt: f64,
    pub resistance: f64,
    pub utilization: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoltTensionInput<'a> {
    pub connector: &'a ConnectorData,
    pub bolt_count: usize,
    pub total_tension: f64,
    pub gamma_m2: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoltTensionCheck {
    pub alpha_t: f64,
    pub gamma_m2: f64,
    pub tension_per_bolt: f64,
    pub resistance: f64,
    pub utilization: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnchorBondInput<'a> {
    pub data: &'a ForceJointData,
    pub connector: &'a ConnectorData,
    pub total_tension: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnchorBondCheck {
    pub bond_strength: f64,
    pub anchorage_length: f64,
    pub resistance: f64,
    pub utilization: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SupportCompressionInput<'a> {
    pub data: &'a ForceJointData,
    pub total_compression: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SupportCompressionCheck {
    pub effective_area: f64,
    pub design_strength: f64,
    pub axial_compression: f64,
    pub resistance: f64,
    pub utilization: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BasePlateBendingInput<'a> {
    pub data: &'a ForceJointData,
    pub yield_strength: f64,
    pub gamma_m0: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BasePlateBendingCheck {
    pub cantilever: f64,
    pub design_strength: f64,
    pub required_thickness: f64,
    pub thickness: f64,
    pub utilization: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoltInteractionCheck {
    pub shear_ratio: f64,
    pub tension_ratio: f64,
    pub interaction: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateBearingInput<'a> {
    pub data: &'a ForceJointData,
    pub connector: &'a ConnectorData,
    pub ultimate_strength: f64,
    pub gamma_m2: f64,
    pub shear_per_bolt: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateBearingCheck {
    pub alpha_b: f64,
    pub k1: f64,
    pub diameter: f64,
    pub hole_diameter: f64,
    pub thickness: f64,
    pub gamma_m2: f64,
    pub resistance: f64,
    pub utilization: f64,
    pub governing_bolt: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockTearInput<'a> {
    pub data: &'a ForceJointData,
    pub connector: &'a ConnectorData,
    pub ultimate_strength: f64,
    pub yield_strength: f64,
    pub gamma_m0: f64,
    pub gamma_m2: f64,
    pub total_shear: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockTearCheck {
    pub tension_area: f64,
    pub shear_area: f64,
    pub gamma_m0: f64,
    pub gamma_m2: f64,
    pub resistance: f64,
    pub utilization: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeldGroupInput<'a> {
    pub data: &'a ForceJointData,
    pub ultimate_strength: f64,
    pub beta_w: f64,
    pub gamma_m2: f64,
    pub total_shear: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeldCheckMode {
    Fillet,
    FullPenetrationNetTension,
    FullPenetrationGrossTension,
    FullPenetrationNetShear,
    FullPenetrationGrossShear,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeldGroupCheck {
    pub mode: WeldCheckMode,
    /// At full penetration, the resistance of the weld over that of the weaker part.
    pub beta_w: f64,
    pub gamma_m2: f64,
    pub throat_area: f64,
    pub total_length: f64,
    pub opening_area: f64,
    pub opening_count: usize,
    pub resistance: f64,
    pub utilization: f64,
    pub governing_weld: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RibShearInput<'a> {
    pub data: &'a ForceJointData,
    pub yield_strength: f64,
    pub gamma_m0: f64,
    pub total_shear: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RibShearCheck {
    pub active_ribs: usize,
    pub shear_area: f64,
    pub gamma_m0: f64,
    pub resistance: f64,
    pub utilization: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FullPenetrationWeldInput {
    pub section: NetSectionCheck,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NetSectionInput<'a> {
    pub data: &'a ForceJointData,
    pub connector: &'a ConnectorData,
    pub ultimate_strength: f64,
    pub yield_strength: f64,
    pub gamma_m0: f64,
    pub gamma_m2: f64,
    pub total_tension: f64,
    pub total_shear: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NetSectionCheck {
    pub gross_area: f64,
    pub net_area: f64,
    pub gamma_m2: f64,
    pub resistance: f64,
    pub utilization: f64,
    pub yield_resistance: f64,
    pub yield_utilization: f64,
    pub net_shear_resistance: f64,
    pub net_shear_utilization: f64,
    pub gross_shear_resistance: f64,
    pub gross_shear_utilization: f64,
    pub governing_row: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlatePunchingInput<'a> {
    pub data: &'a ForceJointData,
    pub connector: &'a ConnectorData,
    pub ultimate_strength: f64,
    pub gamma_m2: f64,
    pub total_tension: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlatePunchingCheck {
    pub diameter: f64,
    pub thickness: f64,
    pub gamma_m2: f64,
    pub resistance: f64,
    pub utilization: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TStubInput<'a> {
    pub data: &'a ForceJointData,
    pub connector: &'a ConnectorData,
    pub yield_strength: f64,
    pub gamma_m0: f64,
    pub gamma_m2: f64,
    pub total_tension: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TStubFailureMode {
    Mode1,
    Mode2,
    Mode3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TStubCheck {
    pub mode: TStubFailureMode,
    pub governing_stub: usize,
    pub lever_arm: f64,
    pub edge_distance: f64,
    pub plastic_moment_1: f64,
    pub plastic_moment_2: f64,
    pub mode_1_resistance: f64,
    pub mode_2_resistance: f64,
    pub mode_3_resistance: f64,
    pub resistance: f64,
    pub demand: f64,
    pub utilization: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForceJointCheckSelection {
    pub plate_shear: bool,
    pub net_shear: bool,
    pub gross_tension: bool,
    pub bearing: bool,
    pub weld: bool,
    pub net_section: bool,
    pub tension: bool,
    pub shear: bool,
    pub punching: bool,
    pub t_stub: bool,
    pub bolt_t_stub: bool,
    pub block_tear: bool,
    pub support_compression: bool,
    pub base_plate_bending: bool,
    pub base_plate_tension: bool,
    pub anchor_bond: bool,
    pub anchor_shear: bool,
    pub rib_shear: bool,
    pub anchor: bool,
}

impl ForceJointCheckSelection {
    pub fn from_data(data: &ForceJointData) -> Self {
        Self {
            plate_shear: data.checks.gross_shear,
            net_shear: data.checks.net_shear,
            gross_tension: data.checks.gross_tension,
            bearing: data.checks.bearing,
            weld: data.checks.weld,
            net_section: data.checks.net_tension,
            tension: data.checks.bolt_tension,
            shear: data.checks.bolt_shear,
            punching: data.checks.punching,
            t_stub: (data.checks.t_stub || data.checks.base_plate_t_stub) && !data.t_stubs.is_empty(),
            bolt_t_stub: data.checks.t_stub && !data.t_stubs.is_empty(),
            block_tear: data.checks.block_tear,
            support_compression: data.checks.support_compression,
            base_plate_bending: data.checks.base_plate_bending,
            base_plate_tension: data.checks.base_plate_t_stub && !data.t_stubs.is_empty(),
            anchor_bond: data.checks.anchor_tension,
            anchor_shear: data.checks.anchor_shear,
            rib_shear: data.checks.rib_shear,
            anchor: false,
        }
    }

    pub fn for_connector(mut self, kind: ConnectorKind) -> Self {
        self.anchor = is_anchor_connector(kind);
        if kind == ConnectorKind::Bolt {
            self.t_stub = self.bolt_t_stub;
            self.base_plate_tension = false;
            self.anchor_bond = false;
            self.anchor_shear = false;
        } else if self.anchor {
            self.t_stub = self.bolt_t_stub || self.base_plate_tension;
            self.tension = self.anchor_bond;
            self.shear = self.anchor_shear;
        }
        self
    }

    pub fn has_checks(self) -> bool {
        self.plate_shear
            || self.net_shear
            || self.gross_tension
            || self.bearing
            || self.weld
            || self.net_section
            || self.tension
            || self.shear
            || self.punching
            || self.t_stub
            || self.block_tear
            || self.support_compression
            || self.base_plate_bending
            || self.base_plate_tension
            || self.anchor_bond
            || self.anchor_shear
            || self.rib_shear
    }

    pub fn has_checks_for(self, kind: ConnectorKind) -> bool {
        self.for_connector(kind).has_checks()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ForceJointVerificationError {
    UnsupportedConnector,
    UnknownBoltClass {
        class: String,
    },
    InvalidData,
    NoBolts,
    NoActiveWelds,
    NoActiveRibs,
    NoEnabledChecks {
        /// The text the checks would follow.
        code: String,
    },
    NoActiveTStubs,
    MissingBondStrength,
    MissingCompressionArea,
    MissingCompressionStrength,
    MissingCompressionCantilever,
    FullPenetrationWeld,
    /// The code of practice gives no answer, and why.
    Norm {
        refusal: String,
    },
}

impl From<Refusal> for ForceJointVerificationError {
    fn from(refusal: Refusal) -> Self {
        Self::Norm { refusal: refusal.to_string() }
    }
}

impl ForceJointVerificationError {
    pub fn message(&self) -> String {
        match self {
            Self::UnsupportedConnector => tr("Le verifiche a taglio e trazione sono disponibili solo per bulloni e tirafondi").into(),
            Self::UnknownBoltClass { class } => trf("Classe del bullone non riconosciuta: {class}", &[("class", class)]),
            Self::InvalidData => tr("Dati non validi per le verifiche dei bulloni").into(),
            Self::NoBolts => tr("Nessun mezzo di unione posizionato").into(),
            Self::NoActiveWelds => tr("Nessun cordone di saldatura attivo").into(),
            Self::NoActiveRibs => tr("Nessuna nervatura attiva per la verifica a taglio").into(),
            Self::NoEnabledChecks { code } => trf("Nessuna verifica {code} attiva per questa unione", &[("code", code)]),
            Self::NoActiveTStubs => tr("Nessun elemento T-STUB attivo").into(),
            Self::MissingBondStrength => tr("Tirafondi: resistenza di aderenza non definita").into(),
            Self::MissingCompressionArea => tr("Supporto: area efficace di compressione non definita").into(),
            Self::MissingCompressionStrength => tr("Supporto: resistenza di progetto non definita").into(),
            Self::MissingCompressionCantilever => tr("Supporto: sbalzo della piastra non definito").into(),
            Self::FullPenetrationWeld => tr("La verifica dei cordoni non è disponibile per saldature a piena penetrazione").into(),
            Self::Norm { refusal } => refusal.clone(),
        }
    }
}

/// The class of the bolt as an id of the module, refused when the module lists others.
fn bolt_class(connector: &ConnectorData, norm: &dyn NormPlugin) -> Result<ChoiceId, ForceJointVerificationError> {
    let (class, listed) = (ChoiceId::from(connector.class.as_str()), norm.steel_bolt_classes());
    if !listed.is_empty() && listed.iter().all(|choice| choice.id != class) {
        return Err(ForceJointVerificationError::UnknownBoltClass { class: connector.class.clone() });
    }
    Ok(class)
}

fn is_steel_connector(kind: ConnectorKind) -> bool {
    matches!(kind, ConnectorKind::Bolt | ConnectorKind::Anchor)
}

fn is_anchor_connector(kind: ConnectorKind) -> bool {
    matches!(kind, ConnectorKind::Anchor)
}

pub fn check_base_plate_bending(input: BasePlateBendingInput<'_>, norm: &dyn NormPlugin) -> Result<BasePlateBendingCheck, ForceJointVerificationError> {
    if input.data.compression_cantilever <= 0.0 || !input.data.compression_cantilever.is_finite() {
        return Err(ForceJointVerificationError::MissingCompressionCantilever);
    }
    if input.data.compression_strength <= 0.0 || !input.data.compression_strength.is_finite() {
        return Err(ForceJointVerificationError::MissingCompressionStrength);
    }
    if input.yield_strength <= 0.0
        || !input.yield_strength.is_finite()
        || input.gamma_m0 <= 0.0
        || !input.gamma_m0.is_finite()
        || input.data.thickness <= 0.0
        || !input.data.thickness.is_finite()
    {
        return Err(ForceJointVerificationError::InvalidData);
    }
    let required_thickness =
        norm.steel_base_plate_thickness(input.data.compression_cantilever, input.data.compression_strength, input.yield_strength, input.gamma_m0)?;
    if !required_thickness.is_finite() || required_thickness <= 0.0 {
        return Err(ForceJointVerificationError::InvalidData);
    }
    Ok(BasePlateBendingCheck {
        cantilever: input.data.compression_cantilever,
        design_strength: input.data.compression_strength,
        required_thickness,
        thickness: input.data.thickness,
        utilization: required_thickness / input.data.thickness,
    })
}

pub fn check_support_compression(input: SupportCompressionInput<'_>) -> Result<SupportCompressionCheck, ForceJointVerificationError> {
    if input.data.compression_area <= 0.0 || !input.data.compression_area.is_finite() {
        return Err(ForceJointVerificationError::MissingCompressionArea);
    }
    if input.data.compression_strength <= 0.0 || !input.data.compression_strength.is_finite() {
        return Err(ForceJointVerificationError::MissingCompressionStrength);
    }
    if input.total_compression < 0.0 || !input.total_compression.is_finite() {
        return Err(ForceJointVerificationError::InvalidData);
    }
    let resistance = input.data.compression_area * input.data.compression_strength;
    if !resistance.is_finite() || resistance <= 0.0 {
        return Err(ForceJointVerificationError::InvalidData);
    }
    Ok(SupportCompressionCheck {
        effective_area: input.data.compression_area,
        design_strength: input.data.compression_strength,
        axial_compression: input.total_compression,
        resistance,
        utilization: input.total_compression / resistance,
    })
}

pub fn check_anchor_bond(input: AnchorBondInput<'_>) -> Result<AnchorBondCheck, ForceJointVerificationError> {
    if !is_anchor_connector(input.connector.kind) {
        return Err(ForceJointVerificationError::UnsupportedConnector);
    }
    let count = input.data.bolt_positions().len();
    if count == 0 {
        return Err(ForceJointVerificationError::NoBolts);
    }
    if input.data.bond_strength <= 0.0 || !input.data.bond_strength.is_finite() {
        return Err(ForceJointVerificationError::MissingBondStrength);
    }
    if input.data.anchorage_length <= 0.0 || !input.data.anchorage_length.is_finite() || input.total_tension < 0.0 || !input.total_tension.is_finite() {
        return Err(ForceJointVerificationError::InvalidData);
    }
    let resistance = std::f64::consts::PI * input.connector.diameter * input.data.anchorage_length * input.data.bond_strength;
    if !resistance.is_finite() || resistance <= 0.0 {
        return Err(ForceJointVerificationError::InvalidData);
    }
    let tension_per_anchor = input.total_tension / count as f64;
    Ok(AnchorBondCheck {
        bond_strength: input.data.bond_strength,
        anchorage_length: input.data.anchorage_length,
        resistance,
        utilization: tension_per_anchor / resistance,
    })
}

pub fn check_bolt_shear(input: BoltShearInput<'_>, norm: &dyn NormPlugin) -> Result<BoltShearCheck, ForceJointVerificationError> {
    if !is_steel_connector(input.connector.kind) {
        return Err(ForceJointVerificationError::UnsupportedConnector);
    }
    if input.bolt_count == 0 {
        return Err(ForceJointVerificationError::NoBolts);
    }
    if !input.total_shear.is_finite() || !input.gamma_m2.is_finite() || input.gamma_m2 <= 0.0 || !input.connector.is_valid() {
        return Err(ForceJointVerificationError::InvalidData);
    }
    // A plane through the shank asks nothing of the class.
    let class = if input.threads_in_shear_plane { bolt_class(input.connector, norm)? } else { input.connector.class.as_str().into() };
    let shear_per_bolt = input.total_shear.abs() / input.bolt_count as f64;
    let bolt = SteelBoltShear {
        ultimate_strength: input.connector.ultimate_strength,
        stressed_area: input.connector.area,
        shank_area: std::f64::consts::PI * input.connector.diameter.powi(2) / 4.0,
        threads_in_plane: input.threads_in_shear_plane,
        partial_factor: input.gamma_m2,
    };
    let answer = norm.steel_bolt_shear(&class, bolt)?;
    let (alpha_v, resistance) = (answer.factor, answer.resistance);
    if !resistance.is_finite() || resistance <= 0.0 {
        return Err(ForceJointVerificationError::InvalidData);
    }
    Ok(BoltShearCheck { alpha_v, gamma_m2: input.gamma_m2, shear_per_bolt, resistance, utilization: shear_per_bolt / resistance })
}

pub fn check_bolt_tension(input: BoltTensionInput<'_>, norm: &dyn NormPlugin) -> Result<BoltTensionCheck, ForceJointVerificationError> {
    if !is_steel_connector(input.connector.kind) {
        return Err(ForceJointVerificationError::UnsupportedConnector);
    }
    if input.bolt_count == 0 {
        return Err(ForceJointVerificationError::NoBolts);
    }
    if !input.total_tension.is_finite() || input.total_tension < 0.0 || !input.gamma_m2.is_finite() || input.gamma_m2 <= 0.0 || !input.connector.is_valid() {
        return Err(ForceJointVerificationError::InvalidData);
    }
    let class = bolt_class(input.connector, norm)?;
    let tension_per_bolt = input.total_tension / input.bolt_count as f64;
    let answer = norm.steel_bolt_tension(&class, input.connector.ultimate_strength, input.connector.area, input.gamma_m2)?;
    let (alpha_t, resistance) = (answer.factor, answer.resistance);
    if !resistance.is_finite() || resistance <= 0.0 {
        return Err(ForceJointVerificationError::InvalidData);
    }
    Ok(BoltTensionCheck { alpha_t, gamma_m2: input.gamma_m2, tension_per_bolt, resistance, utilization: tension_per_bolt / resistance })
}

pub fn check_plate_bearing(input: PlateBearingInput<'_>, norm: &dyn NormPlugin) -> Result<PlateBearingCheck, ForceJointVerificationError> {
    let data = input.data;
    let positions = data.bolt_positions();
    if positions.is_empty() {
        return Err(ForceJointVerificationError::NoBolts);
    }
    if input.connector.kind != ConnectorKind::Bolt {
        return Err(ForceJointVerificationError::UnsupportedConnector);
    }
    let hole_diameter = data.hole_diameter(input.connector, norm)?;
    if input.ultimate_strength <= 0.0
        || !input.ultimate_strength.is_finite()
        || input.gamma_m2 <= 0.0
        || !input.gamma_m2.is_finite()
        || !input.shear_per_bolt.is_finite()
        || input.shear_per_bolt < 0.0
        || hole_diameter <= 0.0
        || !hole_diameter.is_finite()
        || data.thickness <= 0.0
        || !data.thickness.is_finite()
    {
        return Err(ForceJointVerificationError::InvalidData);
    }
    let mut governing: Option<PlateBearingCheck> = None;
    for (index, bolt) in positions.iter().enumerate() {
        let (e1, e2) = match (data.plate_shape, data.shear_direction) {
            (ForceJointPlateShape::Rectangular, ForceJointShearDirection::X) => {
                (data.dimensions[0] * 0.5 - bolt.x.abs(), data.dimensions[1] * 0.5 - bolt.y.abs())
            }
            (ForceJointPlateShape::Rectangular, ForceJointShearDirection::Y) => {
                (data.dimensions[1] * 0.5 - bolt.y.abs(), data.dimensions[0] * 0.5 - bolt.x.abs())
            }
            (ForceJointPlateShape::Circular, ForceJointShearDirection::X) => {
                let radius = data.dimensions[0] * 0.5;
                ((radius * radius - bolt.y * bolt.y).sqrt() - bolt.x.abs(), (radius * radius - bolt.x * bolt.x).sqrt() - bolt.y.abs())
            }
            (ForceJointPlateShape::Circular, ForceJointShearDirection::Y) => {
                let radius = data.dimensions[0] * 0.5;
                ((radius * radius - bolt.x * bolt.x).sqrt() - bolt.y.abs(), (radius * radius - bolt.y * bolt.y).sqrt() - bolt.x.abs())
            }
            (ForceJointPlateShape::Annular, direction) => annular_bearing_edges(data, bolt, direction),
        };
        let (p1, p2) = bolt_spacings(index, &positions, data.shear_direction);
        let plate = SteelBearing {
            edges: [e1, e2],
            spacings: [p1, p2],
            hole: hole_diameter,
            diameter: input.connector.diameter,
            thickness: data.thickness,
            bolt_strength: input.connector.ultimate_strength,
            plate_strength: input.ultimate_strength,
            partial_factor: input.gamma_m2,
        };
        let answer = norm.steel_bearing(plate)?;
        let (alpha_b, k1, resistance) = (answer.along, answer.across, answer.resistance);
        if !alpha_b.is_finite() || !k1.is_finite() || alpha_b <= 0.0 || k1 <= 0.0 {
            return Err(ForceJointVerificationError::InvalidData);
        }
        let candidate = PlateBearingCheck {
            alpha_b,
            k1,
            diameter: input.connector.diameter,
            hole_diameter,
            thickness: data.thickness,
            gamma_m2: input.gamma_m2,
            resistance,
            utilization: input.shear_per_bolt / resistance,
            governing_bolt: index,
        };
        if governing.as_ref().is_none_or(|current| resistance < current.resistance) {
            governing = Some(candidate);
        }
    }
    governing.ok_or(ForceJointVerificationError::NoBolts)
}

fn annular_bearing_edges(data: &ForceJointData, bolt: &crate::BoltPosition, direction: ForceJointShearDirection) -> (f64, f64) {
    let (along, transverse) = match direction {
        ForceJointShearDirection::X => (bolt.x.abs(), bolt.y.abs()),
        ForceJointShearDirection::Y => (bolt.y.abs(), bolt.x.abs()),
    };
    let outer_radius = data.dimensions[0] * 0.5;
    let inner_radius = data.dimensions[1] * 0.5;
    let edge = |along: f64, transverse: f64| {
        let outer = (outer_radius * outer_radius - transverse * transverse).sqrt() - along;
        if transverse < inner_radius {
            let inner = ((inner_radius * inner_radius - transverse * transverse).sqrt() - along).abs();
            outer.min(inner)
        } else {
            outer
        }
    };
    (edge(along, transverse), edge(transverse, along))
}

pub fn check_block_tear(input: BlockTearInput<'_>, norm: &dyn NormPlugin) -> Result<BlockTearCheck, ForceJointVerificationError> {
    let data = input.data;
    let positions = data.bolt_positions();
    if positions.is_empty() {
        return Err(ForceJointVerificationError::NoBolts);
    }
    let hole_diameter = data.hole_diameter(input.connector, norm)?;
    if !is_steel_connector(input.connector.kind)
        || input.ultimate_strength <= 0.0
        || !input.ultimate_strength.is_finite()
        || input.yield_strength <= 0.0
        || !input.yield_strength.is_finite()
        || input.gamma_m0 <= 0.0
        || !input.gamma_m0.is_finite()
        || input.gamma_m2 <= 0.0
        || !input.gamma_m2.is_finite()
        || !input.total_shear.is_finite()
        || hole_diameter <= 0.0
        || !hole_diameter.is_finite()
        || data.thickness <= 0.0
        || !data.thickness.is_finite()
    {
        return Err(ForceJointVerificationError::InvalidData);
    }
    let coordinate = |bolt: &crate::BoltPosition, along: bool| match (data.shear_direction, along) {
        (ForceJointShearDirection::X, true) => bolt.x,
        (ForceJointShearDirection::X, false) => bolt.y,
        (ForceJointShearDirection::Y, true) => bolt.y,
        (ForceJointShearDirection::Y, false) => bolt.x,
    };
    let count_unique = |along: bool| {
        positions
            .iter()
            .enumerate()
            .filter(|(index, bolt)| positions[..*index].iter().all(|other| (coordinate(other, along) - coordinate(bolt, along)).abs() > 1.0e-9))
            .map(|_| 1_u32)
            .sum()
    };
    let stations = [count_unique(true), count_unique(false)];
    let min_along = positions.iter().map(|bolt| coordinate(bolt, true)).fold(f64::INFINITY, f64::min);
    let max_along = positions.iter().map(|bolt| coordinate(bolt, true)).fold(f64::NEG_INFINITY, f64::max);
    let min_transverse = positions.iter().map(|bolt| coordinate(bolt, false)).fold(f64::INFINITY, f64::min);
    let max_transverse = positions.iter().map(|bolt| coordinate(bolt, false)).fold(f64::NEG_INFINITY, f64::max);
    let gauges = [max_along - min_along, max_transverse - min_transverse];
    let transverse_at_max = positions.iter().find(|bolt| coordinate(bolt, true) == max_along).map(|bolt| coordinate(bolt, false)).unwrap_or(0.0);
    let transverse_at_min = positions.iter().find(|bolt| coordinate(bolt, true) == min_along).map(|bolt| coordinate(bolt, false)).unwrap_or(0.0);
    let plate_dimension = match data.shear_direction {
        ForceJointShearDirection::X => data.dimensions[0],
        ForceJointShearDirection::Y => data.dimensions[1],
    };
    let annular_edge = |along, transverse| {
        let bolt = match data.shear_direction {
            ForceJointShearDirection::X => crate::BoltPosition { x: along, y: transverse },
            ForceJointShearDirection::Y => crate::BoltPosition { x: transverse, y: along },
        };
        annular_bearing_edges(data, &bolt, data.shear_direction).0
    };
    let positive_edge = match data.plate_shape {
        ForceJointPlateShape::Rectangular => plate_dimension * 0.5 - max_along,
        ForceJointPlateShape::Circular => {
            let radius = data.dimensions[0] * 0.5;
            (radius * radius - transverse_at_max * transverse_at_max).sqrt() - max_along
        }
        ForceJointPlateShape::Annular => annular_edge(max_along, transverse_at_max),
    };
    let negative_edge = match data.plate_shape {
        ForceJointPlateShape::Rectangular => plate_dimension * 0.5 + min_along,
        ForceJointPlateShape::Circular => {
            let radius = data.dimensions[0] * 0.5;
            (radius * radius - transverse_at_min * transverse_at_min).sqrt() + min_along
        }
        ForceJointPlateShape::Annular => annular_edge(min_along, transverse_at_min),
    };
    let SteelBlockTearingResistance { tension_area, shear_area, resistance } = norm.steel_block_tearing(SteelBlockTearing {
        gauges,
        stations,
        edge: positive_edge.min(negative_edge),
        hole: hole_diameter,
        thickness: data.thickness,
        ultimate_strength: input.ultimate_strength,
        yield_strength: input.yield_strength,
        partial_factors: [input.gamma_m0, input.gamma_m2],
    })?;
    if ![tension_area, shear_area, resistance].into_iter().all(|value| value.is_finite() && value > 0.0) {
        return Err(ForceJointVerificationError::InvalidData);
    }
    Ok(BlockTearCheck {
        tension_area,
        shear_area,
        gamma_m0: input.gamma_m0,
        gamma_m2: input.gamma_m2,
        resistance,
        utilization: input.total_shear.abs() / resistance,
    })
}

fn bolt_spacings(index: usize, positions: &[crate::BoltPosition], direction: ForceJointShearDirection) -> (f64, f64) {
    let bolt = &positions[index];
    let mut p1 = f64::INFINITY;
    let mut p2 = f64::INFINITY;
    for (other_index, other) in positions.iter().enumerate() {
        if other_index == index {
            continue;
        }
        let along = match direction {
            ForceJointShearDirection::X => (other.x - bolt.x).abs(),
            ForceJointShearDirection::Y => (other.y - bolt.y).abs(),
        };
        let perpendicular = match direction {
            ForceJointShearDirection::X => (other.y - bolt.y).abs(),
            ForceJointShearDirection::Y => (other.x - bolt.x).abs(),
        };
        if along > f64::EPSILON {
            p1 = p1.min(along);
        }
        if perpendicular > f64::EPSILON {
            p2 = p2.min(perpendicular);
        }
    }
    (p1, p2)
}

pub fn check_weld_group(input: WeldGroupInput<'_>, norm: &dyn NormPlugin) -> Result<WeldGroupCheck, ForceJointVerificationError> {
    if input.data.full_penetration {
        return Err(ForceJointVerificationError::FullPenetrationWeld);
    }
    if input.data.plate_shape != ForceJointPlateShape::Rectangular
        || input.ultimate_strength <= 0.0
        || !input.ultimate_strength.is_finite()
        || input.beta_w <= 0.0
        || !input.beta_w.is_finite()
        || input.gamma_m2 <= 0.0
        || !input.gamma_m2.is_finite()
        || !input.total_shear.is_finite()
    {
        return Err(ForceJointVerificationError::InvalidData);
    }
    let mut throat_area = 0.0;
    let mut total_length = 0.0;
    let mut opening_area = 0.0;
    let mut opening_count = 0;
    let mut governing: Option<(usize, f64)> = None;
    for (index, weld) in input.data.welds.iter().enumerate() {
        if weld.side >= 4
            || weld.thickness <= 0.0
            || !weld.thickness.is_finite()
            || weld.penetration < 0.0
            || !weld.penetration.is_finite()
            || !weld.start.is_finite()
            || !weld.end.is_finite()
            || weld.start < 0.0
            || weld.start >= weld.end
            || weld.end > 1.0
        {
            return Err(ForceJointVerificationError::InvalidData);
        }
        let length = input.data.dimensions[weld.side % 2] * (weld.end - weld.start);
        let area = weld.thickness * length;
        throat_area += area;
        total_length += length;
        if governing.is_none_or(|(_, current)| area < current) {
            governing = Some((index, area));
        }
    }
    let active_welds = input.data.welds.len();
    for (index, opening) in input.data.weld_openings.iter().enumerate() {
        if !input.data.opening_is_valid(opening) {
            return Err(ForceJointVerificationError::InvalidData);
        }
        let area = opening.area();
        let perimeter = opening.perimeter();
        if !area.is_finite() || area <= 0.0 || !perimeter.is_finite() || perimeter <= 0.0 {
            return Err(ForceJointVerificationError::InvalidData);
        }
        opening_area += area;
        opening_count += 1;
        throat_area += area;
        total_length += perimeter;
        if governing.is_none_or(|(_, current)| area < current) {
            governing = Some((active_welds + index, area));
        }
    }
    let Some((governing_weld, _)) = governing else {
        return Err(ForceJointVerificationError::NoActiveWelds);
    };
    let resistance = norm.steel_fillet_weld(throat_area, input.ultimate_strength, input.beta_w, input.gamma_m2)?;
    if !resistance.is_finite() || resistance <= 0.0 {
        return Err(ForceJointVerificationError::InvalidData);
    }
    Ok(WeldGroupCheck {
        mode: WeldCheckMode::Fillet,
        beta_w: input.beta_w,
        gamma_m2: input.gamma_m2,
        throat_area,
        total_length,
        opening_area,
        opening_count,
        resistance,
        utilization: input.total_shear.abs() / resistance,
        governing_weld,
    })
}

pub fn check_rib_shear(input: RibShearInput<'_>, norm: &dyn NormPlugin) -> Result<RibShearCheck, ForceJointVerificationError> {
    if input.yield_strength <= 0.0
        || !input.yield_strength.is_finite()
        || input.gamma_m0 <= 0.0
        || !input.gamma_m0.is_finite()
        || input.total_shear < 0.0
        || !input.total_shear.is_finite()
    {
        return Err(ForceJointVerificationError::InvalidData);
    }
    let mut active_ribs = 0;
    let mut shear_area = 0.0;
    for rib in &input.data.ribs {
        if rib.thickness <= 0.0 || !rib.thickness.is_finite() || rib.height <= 0.0 || !rib.height.is_finite() {
            return Err(ForceJointVerificationError::InvalidData);
        }
        active_ribs += 1;
        shear_area += rib.thickness * rib.height;
    }
    if active_ribs == 0 {
        return Err(ForceJointVerificationError::NoActiveRibs);
    }
    let resistance = norm.steel_plate_shear(shear_area, input.yield_strength, input.gamma_m0)?;
    if !resistance.is_finite() || resistance <= 0.0 {
        return Err(ForceJointVerificationError::InvalidData);
    }
    Ok(RibShearCheck { active_ribs, shear_area, gamma_m0: input.gamma_m0, resistance, utilization: input.total_shear / resistance })
}

pub fn check_full_penetration_weld(input: FullPenetrationWeldInput, norm: &dyn NormPlugin) -> Result<WeldGroupCheck, ForceJointVerificationError> {
    let section = input.section;
    let candidates = [
        (WeldCheckMode::FullPenetrationNetTension, section.resistance, section.utilization),
        (WeldCheckMode::FullPenetrationGrossTension, section.yield_resistance, section.yield_utilization),
        (WeldCheckMode::FullPenetrationNetShear, section.net_shear_resistance, section.net_shear_utilization),
        (WeldCheckMode::FullPenetrationGrossShear, section.gross_shear_resistance, section.gross_shear_utilization),
    ];
    if candidates.iter().any(|(_, resistance, utilization)| !resistance.is_finite() || *resistance <= 0.0 || !utilization.is_finite() || *utilization < 0.0) {
        return Err(ForceJointVerificationError::InvalidData);
    }
    let beta_w = norm.steel_full_penetration_factor()?;
    if !beta_w.is_finite() || beta_w <= 0.0 {
        return Err(ForceJointVerificationError::InvalidData);
    }
    let (mode, resistance, utilization) =
        candidates.into_iter().max_by(|first, second| first.2.total_cmp(&second.2)).ok_or(ForceJointVerificationError::InvalidData)?;
    Ok(WeldGroupCheck {
        mode,
        beta_w,
        gamma_m2: section.gamma_m2,
        throat_area: section.gross_area,
        total_length: 0.0,
        opening_area: 0.0,
        opening_count: 0,
        resistance: beta_w * resistance,
        utilization: utilization / beta_w,
        governing_weld: 0,
    })
}

pub fn check_net_section(input: NetSectionInput<'_>, norm: &dyn NormPlugin) -> Result<NetSectionCheck, ForceJointVerificationError> {
    let data = input.data;
    let positions = data.bolt_positions();
    if positions.is_empty() {
        return Err(ForceJointVerificationError::NoBolts);
    }
    let hole_diameter = data.hole_diameter(input.connector, norm)?;
    if !is_steel_connector(input.connector.kind)
        || input.ultimate_strength <= 0.0
        || !input.ultimate_strength.is_finite()
        || input.yield_strength <= 0.0
        || !input.yield_strength.is_finite()
        || input.gamma_m0 <= 0.0
        || !input.gamma_m0.is_finite()
        || input.gamma_m2 <= 0.0
        || !input.gamma_m2.is_finite()
        || input.total_tension < 0.0
        || !input.total_tension.is_finite()
        || !input.total_shear.is_finite()
        || hole_diameter <= 0.0
        || !hole_diameter.is_finite()
        || data.thickness <= 0.0
        || !data.thickness.is_finite()
    {
        return Err(ForceJointVerificationError::InvalidData);
    }
    let mut rows: Vec<(f64, f64, usize)> = Vec::new();
    for bolt in positions {
        let coordinate = match data.shear_direction {
            ForceJointShearDirection::X => bolt.y,
            ForceJointShearDirection::Y => bolt.x,
        };
        if let Some(row) = rows.iter_mut().find(|(stored, _, _)| (stored - coordinate).abs() < 1.0e-9) {
            row.2 += 1;
            continue;
        }
        let width = match (data.plate_shape, data.shear_direction) {
            (ForceJointPlateShape::Rectangular, ForceJointShearDirection::X) => data.dimensions[1],
            (ForceJointPlateShape::Rectangular, ForceJointShearDirection::Y) => data.dimensions[0],
            (ForceJointPlateShape::Circular, _) => {
                let radius = data.dimensions[0] * 0.5;
                if coordinate.abs() > radius {
                    return Err(ForceJointVerificationError::InvalidData);
                }
                2.0 * (radius * radius - coordinate * coordinate).sqrt()
            }
            (ForceJointPlateShape::Annular, _) => {
                let outer_radius = data.dimensions[0] * 0.5;
                let inner_radius = data.dimensions[1] * 0.5;
                if coordinate.abs() > outer_radius {
                    return Err(ForceJointVerificationError::InvalidData);
                }
                let outer = 2.0 * (outer_radius * outer_radius - coordinate * coordinate).sqrt();
                if coordinate.abs() < inner_radius { outer - 2.0 * (inner_radius * inner_radius - coordinate * coordinate).sqrt() } else { outer }
            }
        };
        rows.push((coordinate, width, 1));
    }
    for (_, width, hole_count) in &rows {
        if *width - *hole_count as f64 * hole_diameter <= 0.0 {
            return Err(ForceJointVerificationError::InvalidData);
        }
    }
    let (governing_row, (_, width, hole_count)) = rows
        .iter()
        .enumerate()
        .min_by(|(_, first), (_, second)| {
            let first_net = first.1 - first.2 as f64 * hole_diameter;
            let second_net = second.1 - second.2 as f64 * hole_diameter;
            first_net.total_cmp(&second_net)
        })
        .ok_or(ForceJointVerificationError::NoBolts)?;
    let gross_area = width * data.thickness;
    let net_area = (width - *hole_count as f64 * hole_diameter) * data.thickness;
    let resistance = norm.steel_net_tension(net_area, input.ultimate_strength, input.gamma_m2)?;
    let yield_resistance = norm.steel_plate_tension(gross_area, input.yield_strength, input.gamma_m0)?;
    let net_shear_resistance = norm.steel_net_shear(net_area, input.ultimate_strength, input.gamma_m2)?;
    let gross_shear_resistance = norm.steel_plate_shear(gross_area, input.yield_strength, input.gamma_m0)?;
    if [resistance, yield_resistance, net_shear_resistance, gross_shear_resistance].into_iter().any(|value| !value.is_finite() || value <= 0.0) {
        return Err(ForceJointVerificationError::InvalidData);
    }
    Ok(NetSectionCheck {
        gross_area,
        net_area,
        gamma_m2: input.gamma_m2,
        resistance,
        utilization: input.total_tension / resistance,
        yield_resistance,
        yield_utilization: input.total_tension / yield_resistance,
        net_shear_resistance,
        net_shear_utilization: input.total_shear.abs() / net_shear_resistance,
        gross_shear_resistance,
        gross_shear_utilization: input.total_shear.abs() / gross_shear_resistance,
        governing_row,
    })
}

pub fn check_plate_punching(input: PlatePunchingInput<'_>, norm: &dyn NormPlugin) -> Result<PlatePunchingCheck, ForceJointVerificationError> {
    let bolt_count = input.data.bolt_positions().len();
    if bolt_count == 0 {
        return Err(ForceJointVerificationError::NoBolts);
    }
    if !is_steel_connector(input.connector.kind) {
        return Err(ForceJointVerificationError::UnsupportedConnector);
    }
    if !input.connector.is_valid()
        || input.connector.nut_width <= 0.0
        || input.data.thickness <= 0.0
        || !input.data.thickness.is_finite()
        || input.ultimate_strength <= 0.0
        || !input.ultimate_strength.is_finite()
        || input.gamma_m2 <= 0.0
        || !input.gamma_m2.is_finite()
        || input.total_tension < 0.0
        || !input.total_tension.is_finite()
    {
        return Err(ForceJointVerificationError::InvalidData);
    }
    let diameter = norm.steel_punching_diameter(input.connector.nut_width)?;
    let resistance = norm.steel_plate_punching(diameter, input.data.thickness, input.ultimate_strength, input.gamma_m2)?;
    if !resistance.is_finite() || resistance <= 0.0 {
        return Err(ForceJointVerificationError::InvalidData);
    }
    let tension_per_bolt = input.total_tension / bolt_count as f64;
    Ok(PlatePunchingCheck { diameter, thickness: input.data.thickness, gamma_m2: input.gamma_m2, resistance, utilization: tension_per_bolt / resistance })
}

pub fn check_t_stub(input: TStubInput<'_>, norm: &dyn NormPlugin) -> Result<TStubCheck, ForceJointVerificationError> {
    let stubs = &input.data.t_stubs;
    if stubs.is_empty() {
        return Err(ForceJointVerificationError::NoActiveTStubs);
    }
    if input.yield_strength <= 0.0
        || !input.yield_strength.is_finite()
        || input.gamma_m0 <= 0.0
        || !input.gamma_m0.is_finite()
        || input.gamma_m2 <= 0.0
        || !input.gamma_m2.is_finite()
        || input.total_tension < 0.0
        || !input.total_tension.is_finite()
    {
        return Err(ForceJointVerificationError::InvalidData);
    }
    let bolt = check_bolt_tension(BoltTensionInput { connector: input.connector, bolt_count: 2, total_tension: 0.0, gamma_m2: input.gamma_m2 }, norm)?;
    let demand = input.total_tension / stubs.len() as f64;
    let mut governing: Option<TStubCheck> = None;
    for (index, stub) in stubs.iter().enumerate() {
        if !stub.is_valid() {
            return Err(ForceJointVerificationError::InvalidData);
        }
        let answer = norm.steel_t_stub(SteelTStub {
            gauge: stub.bolt_gauge,
            web_thickness: stub.web_thickness,
            edge_distance: stub.edge_distance,
            flange_thickness: stub.flange_thickness,
            effective_lengths: [stub.effective_length, stub.effective_length_mode_2],
            yield_strength: input.yield_strength,
            partial_factor: input.gamma_m0,
            bolts: 2.0 * bolt.resistance,
        })?;
        let (lever_arm, edge_distance, [plastic_moment_1, plastic_moment_2]) = (answer.lever_arm, answer.edge_distance, answer.plastic_moments);
        if lever_arm <= 0.0 {
            return Err(ForceJointVerificationError::InvalidData);
        }
        let [mode_1_resistance, mode_2_resistance, mode_3_resistance] = answer.modes;
        let (mode, resistance) = if mode_1_resistance <= mode_2_resistance && mode_1_resistance <= mode_3_resistance {
            (TStubFailureMode::Mode1, mode_1_resistance)
        } else if mode_2_resistance <= mode_3_resistance {
            (TStubFailureMode::Mode2, mode_2_resistance)
        } else {
            (TStubFailureMode::Mode3, mode_3_resistance)
        };
        if !resistance.is_finite() || resistance <= 0.0 {
            return Err(ForceJointVerificationError::InvalidData);
        }
        let candidate = TStubCheck {
            mode,
            governing_stub: index,
            lever_arm,
            edge_distance,
            plastic_moment_1,
            plastic_moment_2,
            mode_1_resistance,
            mode_2_resistance,
            mode_3_resistance,
            resistance,
            demand,
            utilization: demand / resistance,
        };
        if governing.as_ref().is_none_or(|current| candidate.resistance < current.resistance) {
            governing = Some(candidate);
        }
    }
    governing.ok_or(ForceJointVerificationError::NoActiveTStubs)
}

pub fn check_bolt_interaction(
    shear: BoltShearCheck,
    tension: BoltTensionCheck,
    norm: &dyn NormPlugin,
) -> Result<BoltInteractionCheck, ForceJointVerificationError> {
    if !shear.utilization.is_finite() || !tension.utilization.is_finite() || shear.utilization < 0.0 || tension.utilization < 0.0 {
        return Err(ForceJointVerificationError::InvalidData);
    }
    let answer = norm.steel_bolt_interaction(shear.utilization, tension.utilization)?;
    Ok(BoltInteractionCheck { shear_ratio: shear.utilization, tension_ratio: answer.tension_ratio, interaction: answer.utilization })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bimopen_structure_norm_ntc2018::Ntc2018;

    #[test]
    fn each_check_is_left_out_alone() {
        let mut data = ForceJointData::sample();
        assert!(ForceJointCheckSelection::from_data(&data).has_checks());
        data.checks = crate::ForceJointChecks::NONE;
        let selection = ForceJointCheckSelection::from_data(&data);
        assert!(!selection.has_checks());
        data.checks.gross_shear = true;
        let selection = ForceJointCheckSelection::from_data(&data);
        assert!(selection.has_checks());
        assert!(selection.plate_shear);
        assert!(!selection.net_section);
        data.checks.gross_shear = false;
        data.checks.net_shear = true;
        let selection = ForceJointCheckSelection::from_data(&data);
        assert!(selection.has_checks());
        assert!(selection.net_shear);
        assert!(!selection.plate_shear);
        data.checks.net_shear = false;
        data.checks.gross_tension = true;
        let selection = ForceJointCheckSelection::from_data(&data);
        assert!(selection.has_checks());
        assert!(selection.gross_tension);
        assert!(!selection.net_section);
        data.checks.gross_tension = false;
        data.checks.support_compression = true;
        let selection = ForceJointCheckSelection::from_data(&data);
        assert!(selection.has_checks());
        assert!(selection.support_compression);
        assert!(!selection.tension);
        data.checks.support_compression = false;
        data.checks.base_plate_bending = true;
        let selection = ForceJointCheckSelection::from_data(&data);
        assert!(selection.has_checks());
        assert!(selection.base_plate_bending);
        assert!(!selection.support_compression);
        data.checks.base_plate_bending = false;
        data.checks.t_stub = false;
        data.checks.base_plate_t_stub = true;
        data.t_stubs = vec![crate::TStubData::sample()];
        let selection = ForceJointCheckSelection::from_data(&data);
        assert!(selection.base_plate_tension);
        assert!(selection.t_stub);
        let anchor = selection.for_connector(ConnectorKind::Anchor);
        assert!(anchor.t_stub);
        let bolt = selection.for_connector(ConnectorKind::Bolt);
        assert!(!bolt.base_plate_tension);
        assert!(!bolt.t_stub);
        data.t_stubs.clear();
        let selection = ForceJointCheckSelection::from_data(&data);
        assert!(!selection.base_plate_tension);
        assert!(!selection.t_stub);
        data.checks.base_plate_t_stub = false;
        data.checks.rib_shear = true;
        let selection = ForceJointCheckSelection::from_data(&data);
        assert!(selection.has_checks());
        assert!(selection.rib_shear);
        assert!(!selection.support_compression);
        data.checks.rib_shear = false;
        data.checks.bolt_tension = true;
        let selection = ForceJointCheckSelection::from_data(&data);
        assert!(selection.has_checks());
        assert!(selection.tension);
        assert!(!selection.shear);
        assert!(!selection.bearing);
        assert!(selection.has_checks_for(ConnectorKind::Bolt));
        assert!(!selection.has_checks_for(ConnectorKind::Anchor));
        data.checks.bolt_tension = false;
        data.checks.anchor_tension = true;
        let selection = ForceJointCheckSelection::from_data(&data);
        assert!(selection.has_checks());
        assert!(selection.anchor_bond);
        assert!(!selection.tension);
        assert!(!selection.has_checks_for(ConnectorKind::Bolt));
        assert!(selection.has_checks_for(ConnectorKind::Anchor));
        let anchor = selection.for_connector(ConnectorKind::Anchor);
        assert!(anchor.anchor);
        assert!(anchor.tension);
        assert!(!anchor.shear);
        data.checks.anchor_tension = false;
        data.checks.anchor_shear = true;
        let selection = ForceJointCheckSelection::from_data(&data);
        assert!(selection.anchor_shear);
        assert!(!selection.shear);
        assert!(!selection.has_checks_for(ConnectorKind::Bolt));
        let anchor = selection.for_connector(ConnectorKind::Anchor);
        assert!(anchor.shear);
        assert!(anchor.has_checks());
    }

    #[test]
    fn class_88_matches_hand_calculated_resistance() {
        let connector = ConnectorData { kind: ConnectorKind::Bolt, class: "8.8".into(), ..ConnectorData::sample() };
        let check = check_bolt_shear(
            BoltShearInput { connector: &connector, bolt_count: 4, total_shear: 100_000.0, threads_in_shear_plane: true, gamma_m2: 1.25 },
            &Ntc2018,
        )
        .expect("class 8.8 check");
        // αv=0.6: Fv,Rd=0.6·800e6·245e-6/1.25=94080 N; Fv,Ed=25000 N.
        assert_eq!(check.alpha_v, 0.6);
        assert!((check.resistance - 94_080.0).abs() < 1.0e-6);
        assert_eq!(check.shear_per_bolt, 25_000.0);
        assert!((check.utilization - 25_000.0 / 94_080.0).abs() < 1.0e-12);
    }

    #[test]
    fn class_109_distinguishes_threads_inside_and_outside_the_shear_plane() {
        let connector =
            ConnectorData { kind: ConnectorKind::Bolt, class: "10.9".into(), ultimate_strength: 1000.0e6, area: 245.0e-6, ..ConnectorData::sample() };
        let threaded = check_bolt_shear(
            BoltShearInput { connector: &connector, bolt_count: 6, total_shear: 300_000.0, threads_in_shear_plane: true, gamma_m2: 1.25 },
            &Ntc2018,
        )
        .expect("threaded class 10.9 check");
        // αv=0.5: Fv,Rd=0.5·1000e6·245e-6/1.25=98000 N; Fv,Ed=50000 N.
        assert!((threaded.resistance - 98_000.0).abs() < 1.0e-6);
        assert!((threaded.utilization - 50_000.0 / 98_000.0).abs() < 1.0e-12);
        let unthreaded = check_bolt_shear(
            BoltShearInput { connector: &connector, bolt_count: 6, total_shear: 300_000.0, threads_in_shear_plane: false, gamma_m2: 1.25 },
            &Ntc2018,
        )
        .expect("unthreaded class 10.9 check");
        // Threads outside the shear plane: nominal shank area A=π·20²/4=314.159 mm²
        // (not Ares=245 mm²); Fv,Rd=0.6·1000e6·314.159e-6/1.25=150796.447 N.
        assert_eq!(unthreaded.alpha_v, 0.6);
        assert!((unthreaded.resistance - 150_796.447_372_310_07).abs() < 1.0e-6);
    }

    #[test]
    fn net_section_matches_two_hand_calculated_cases() {
        let connector = ConnectorData { kind: ConnectorKind::Bolt, ..ConnectorData::sample() };
        let data = ForceJointData::sample();
        let full = check_net_section(
            NetSectionInput {
                data: &data,
                connector: &connector,
                ultimate_strength: 360.0e6,
                yield_strength: 235.0e6,
                gamma_m0: 1.05,
                gamma_m2: 1.25,
                total_tension: 80_000.0,
                total_shear: 100_000.0,
            },
            &Ntc2018,
        )
        .expect("net section case");
        // Each of the two sections has two holes: Anet=(400−2·22)·18=6408 mm²; Nnet,Rd=0.9·0.006408·360e6/1.25=1660953.6 N.
        assert!((full.gross_area - 0.0072).abs() < 1.0e-12);
        assert!((full.net_area - 0.006408).abs() < 1.0e-12, "net area: {}", full.net_area);
        assert!((full.resistance - 1_660_953.6).abs() < 1.0e-6);
        // Gross section: Npl,Rd=0.0072·235e6/1.05=1611428.571429 N and governs over the larger net resistance.
        assert!((full.yield_resistance - 1_611_428.5714285714).abs() < 1.0e-6);
        assert!(full.yield_utilization > full.utilization);
        let thin = ForceJointData { thickness: 0.012, ..ForceJointData::sample() };
        let other = check_net_section(
            NetSectionInput {
                data: &thin,
                connector: &connector,
                ultimate_strength: 300.0e6,
                yield_strength: 235.0e6,
                gamma_m0: 1.05,
                gamma_m2: 1.25,
                total_tension: 80_000.0,
                total_shear: 100_000.0,
            },
            &Ntc2018,
        )
        .expect("thin net section case");
        // Second case: Anet=(400−2·22)·12=4272 mm², fu=300 MPa; Nnet,Rd=922752 N.
        assert!((other.net_area - 0.004272).abs() < 1.0e-12);
        assert!((other.resistance - 922_752.0).abs() < 1.0e-6);
        assert!((other.yield_resistance - 1_074_285.7142857143).abs() < 1.0e-6);
        assert!(other.yield_utilization < other.utilization);
        let mut third = data;
        third.bolts.push(crate::BoltPosition { x: 0.0, y: 0.0 });
        let three_rows = check_net_section(
            NetSectionInput {
                data: &third,
                connector: &connector,
                ultimate_strength: 360.0e6,
                yield_strength: 235.0e6,
                gamma_m0: 1.05,
                gamma_m2: 1.25,
                total_tension: 80_000.0,
                total_shear: 100_000.0,
            },
            &Ntc2018,
        )
        .expect("three net rows");
        assert!((three_rows.net_area - 0.006408).abs() < 1.0e-12);
        assert!((three_rows.resistance - 1_660_953.6).abs() < 1.0e-6);
        third.bolts.push(crate::BoltPosition { x: 0.0, y: -0.10 });
        let three_holes = check_net_section(
            NetSectionInput {
                data: &third,
                connector: &connector,
                ultimate_strength: 360.0e6,
                yield_strength: 235.0e6,
                gamma_m0: 1.05,
                gamma_m2: 1.25,
                total_tension: 80_000.0,
                total_shear: 100_000.0,
            },
            &Ntc2018,
        )
        .expect("three holes on one section");
        // Governing section with three holes: Anet=(400−3·22)·18=6012 mm²; Nnet,Rd=1558310.4 N.
        assert_eq!(three_holes.governing_row, 0);
        assert!((three_holes.net_area - 0.006012).abs() < 1.0e-12);
        assert!((three_holes.resistance - 1_558_310.4).abs() < 1.0e-6);
    }

    #[test]
    fn annular_net_section_and_bearing_include_the_central_hole() {
        let connector = ConnectorData { kind: ConnectorKind::Bolt, ..ConnectorData::sample() };
        let data = ForceJointData {
            plate_shape: ForceJointPlateShape::Annular,
            dimensions: [0.40, 0.20],
            radial_count: 4,
            radial_distance: 0.14,
            ..ForceJointData::sample()
        };
        let section = check_net_section(
            NetSectionInput {
                data: &data,
                connector: &connector,
                ultimate_strength: 360.0e6,
                yield_strength: 235.0e6,
                gamma_m0: 1.05,
                gamma_m2: 1.25,
                total_tension: 80_000.0,
                total_shear: 100_000.0,
            },
            &Ntc2018,
        )
        .expect("annular net section");
        // At y=0 the material width is Dp−Di=200 mm and two holes are present.
        assert_eq!(section.governing_row, 0);
        assert!((section.gross_area - 0.20 * 0.018).abs() < 1.0e-12);
        assert!((section.net_area - (0.20 - 2.0 * 0.022) * 0.018).abs() < 1.0e-12);
        assert!((section.resistance - 727_833.6).abs() < 1.0e-6);
        let bearing = check_plate_bearing(
            PlateBearingInput { data: &data, connector: &connector, ultimate_strength: 360.0e6, gamma_m2: 1.25, shear_per_bolt: 25_000.0 },
            &Ntc2018,
        )
        .expect("annular bearing");
        // The inner edge at x=100 mm governs: e1=140−100=40 mm and k1=2.5.
        assert!((bearing.alpha_b - 0.04 / (3.0 * 0.022)).abs() < 1.0e-12);
        assert!((bearing.resistance - 259_200.0 * 0.04 / (3.0 * 0.022)).abs() < 1.0e-6);
    }

    #[test]
    fn plate_bearing_matches_two_hand_calculated_cases() {
        let connector = ConnectorData { kind: ConnectorKind::Bolt, ..ConnectorData::sample() };
        let data = ForceJointData::sample();
        let full = check_plate_bearing(
            PlateBearingInput { data: &data, connector: &connector, ultimate_strength: 360.0e6, gamma_m2: 1.25, shear_per_bolt: 25_000.0 },
            &Ntc2018,
        )
        .expect("full bearing case");
        // e1=e2=100 mm, p1=p2=200 mm: αb=1, k1=2.5; Fb,Rd=2.5·360e6·0.02·0.018/1.25=259200 N.
        assert_eq!(full.alpha_b, 1.0);
        assert_eq!(full.k1, 2.5);
        assert!((full.resistance - 259_200.0).abs() < 1.0e-6);
        let mut reduced = data.clone();
        reduced.bolts[2].x = 0.18;
        let edge = check_plate_bearing(
            PlateBearingInput { data: &reduced, connector: &connector, ultimate_strength: 360.0e6, gamma_m2: 1.25, shear_per_bolt: 25_000.0 },
            &Ntc2018,
        )
        .expect("edge bearing case");
        // e1=20 mm: αb=20/(3·22)=0.3030303, k1=2.5; Fb,Rd=259200·αb=78545.4545 N.
        assert!((edge.alpha_b - 0.02 / (3.0 * 0.022)).abs() < 1.0e-12);
        assert!((edge.resistance - 259_200.0 * 0.02 / (3.0 * 0.022)).abs() < 1.0e-6);
        assert_eq!(edge.governing_bolt, 2);
        let thin = ForceJointData { thickness: 0.012, ..ForceJointData::sample() };
        let other = check_plate_bearing(
            PlateBearingInput { data: &thin, connector: &connector, ultimate_strength: 300.0e6, gamma_m2: 1.25, shear_per_bolt: 25_000.0 },
            &Ntc2018,
        )
        .expect("thin plate case");
        // Second independent case: Fb,Rd=2.5·300e6·0.02·0.012/1.25=144000 N.
        assert!((other.resistance - 144_000.0).abs() < 1.0e-6);
    }

    #[test]
    fn block_tear_matches_hand_calculated_areas_and_resistance() {
        let connector = ConnectorData { kind: ConnectorKind::Bolt, ..ConnectorData::sample() };
        let data = ForceJointData::sample();
        let full = check_block_tear(
            BlockTearInput {
                data: &data,
                connector: &connector,
                ultimate_strength: 360.0e6,
                yield_strength: 235.0e6,
                gamma_m0: 1.05,
                gamma_m2: 1.25,
                total_shear: 100_000.0,
            },
            &Ntc2018,
        )
        .expect("block tear case");
        // Ant=(200−22)·18=3204 mm²; Anv=2·(100+200−1,5·22)·18=9612 mm².
        // Veff,2=0.5·360e6·Ant/1.25+235e6·Anv/(√3·1.05)=1703404.890525 N.
        assert!((full.tension_area - 0.003204).abs() < 1.0e-12);
        assert!((full.shear_area - 0.009612).abs() < 1.0e-12);
        assert!((full.resistance - 1_703_404.8905246768).abs() < 1.0e-6);
        assert!((full.utilization - 100_000.0 / 1_703_404.8905246768).abs() < 1.0e-12);
        let thin = ForceJointData { thickness: 0.012, ..ForceJointData::sample() };
        let other = check_block_tear(
            BlockTearInput {
                data: &thin,
                connector: &connector,
                ultimate_strength: 300.0e6,
                yield_strength: 235.0e6,
                gamma_m0: 1.05,
                gamma_m2: 1.25,
                total_shear: 100_000.0,
            },
            &Ntc2018,
        )
        .expect("thin block tear case");
        assert!((other.resistance - 1_084_339.2603497845).abs() < 1.0e-6);
        let mut rotated = data.clone();
        rotated.shear_direction = ForceJointShearDirection::Y;
        rotated.dimensions = [0.50, 0.40];
        let y_direction = check_block_tear(
            BlockTearInput {
                data: &rotated,
                connector: &connector,
                ultimate_strength: 360.0e6,
                yield_strength: 235.0e6,
                gamma_m0: 1.05,
                gamma_m2: 1.25,
                total_shear: 100_000.0,
            },
            &Ntc2018,
        )
        .expect("Y block tear case");
        assert!((y_direction.resistance - full.resistance).abs() < 1.0e-6);
        let circular = ForceJointData { plate_shape: ForceJointPlateShape::Circular, radial_count: 4, radial_distance: 0.14, ..ForceJointData::sample() };
        let round = check_block_tear(
            BlockTearInput {
                data: &circular,
                connector: &connector,
                ultimate_strength: 360.0e6,
                yield_strength: 235.0e6,
                gamma_m0: 1.05,
                gamma_m2: 1.25,
                total_shear: 100_000.0,
            },
            &Ntc2018,
        )
        .expect("circular block tear case");
        // Three stations in each direction: Ant=(280−2·22)·18=4248 mm²; Anv=2·(60+280−2,5·22)·18=10260 mm².
        assert!((round.tension_area - 0.004248).abs() < 1.0e-12);
        assert!((round.shear_area - 0.01026).abs() < 1.0e-12);
    }

    #[test]
    fn bearing_k_has_no_extra_factor_on_the_edge_distance() {
        let connector = ConnectorData { kind: ConnectorKind::Bolt, ..ConnectorData::sample() };
        // Single bolt at the centre of a 400×80 mm plate, load along X:
        // e1=200 mm, e2=40 mm, d=20 mm, d0=22 mm, t=18 mm, fu=360 MPa, γM2=1.25.
        // αb=min(200/66; 800/360; 1)=1; k=min(2.8·40/22−1.7; 2.5)=min(3.391; 2.5)=2.5.
        // Fb,Rd=2.5·1·360e6·0.020·0.018/1.25=259200 N (the old 2.8·e2/(1.5·d0)−1.7 gave k=1.694).
        let data = ForceJointData { dimensions: [0.40, 0.08], bolts: vec![crate::BoltPosition { x: 0.0, y: 0.0 }], ..ForceJointData::sample() };
        let check = check_plate_bearing(
            PlateBearingInput { data: &data, connector: &connector, ultimate_strength: 360.0e6, gamma_m2: 1.25, shear_per_bolt: 25_000.0 },
            &Ntc2018,
        )
        .expect("narrow plate bearing");
        assert_eq!(check.k1, 2.5);
        assert!((check.resistance - 259_200.0).abs() < 1.0e-6);
        // e2=30 mm (plate 400×60): k=2.8·30/22−1.7=2.118182; Fb,Rd=259200·k/2.5=219613.09 N.
        let narrower = ForceJointData { dimensions: [0.40, 0.06], ..data };
        let check = check_plate_bearing(
            PlateBearingInput { data: &narrower, connector: &connector, ultimate_strength: 360.0e6, gamma_m2: 1.25, shear_per_bolt: 25_000.0 },
            &Ntc2018,
        )
        .expect("narrower plate bearing");
        assert!((check.k1 - (2.8 * 30.0 / 22.0 - 1.7)).abs() < 1.0e-12);
        assert!((check.resistance - 219613.0909090909).abs() < 1.0e-6);
    }

    #[test]
    fn block_tear_counts_holes_on_the_right_lines_for_an_unsymmetric_grid() {
        let connector = ConnectorData { kind: ConnectorKind::Bolt, ..ConnectorData::sample() };
        // 3 bolt lines along the load (x=−100, 0, 100 mm) × 2 transverse lines (y=±100 mm),
        // plate 400×400×18, d0=22 mm, fu=360 MPa, fy=235 MPa, γM0=1.05, γM2=1.25.
        // Ant=(200 − (2−1)·22)·18=3204 mm²; Anv=2·(100 + 200 − (3−0.5)·22)·18=8820 mm².
        // Veff=0.5·360e6·3204e-6/1.25 + 235e6·8820e-6/(√3·1.05)=461376 + 1139689.43=1601065.43 N.
        // With the swapped counts the result was 1646380.89 N (+2.8 %).
        let mut data = ForceJointData::sample();
        data.bolts = [-0.10, 0.0, 0.10].into_iter().flat_map(|x| [-0.10, 0.10].into_iter().map(move |y| crate::BoltPosition { x, y })).collect();
        let check = check_block_tear(
            BlockTearInput {
                data: &data,
                connector: &connector,
                ultimate_strength: 360.0e6,
                yield_strength: 235.0e6,
                gamma_m0: 1.05,
                gamma_m2: 1.25,
                total_shear: 100_000.0,
            },
            &Ntc2018,
        )
        .expect("3×2 block tear");
        assert!((check.tension_area - 0.003204).abs() < 1.0e-12);
        assert!((check.shear_area - 0.00882).abs() < 1.0e-12);
        assert!((check.resistance - 1_601_065.431_380_321_3).abs() < 1.0e-6);
    }

    #[test]
    fn weld_group_matches_two_hand_calculated_cases() {
        let data = ForceJointData::sample();
        let full = check_weld_group(WeldGroupInput { data: &data, ultimate_strength: 360.0e6, beta_w: 0.85, gamma_m2: 1.25, total_shear: 100_000.0 }, &Ntc2018)
            .expect("four weld sides");
        // a=8 mm, L=4·400 mm: Fw,Rd=0.008·1.6·360e6/(sqrt(3)·0.85·1.25)=2503934.155695 N.
        assert!((full.resistance - 2_503_934.155695).abs() < 1.0e-6);
        assert!((full.throat_area - 0.0128).abs() < 1.0e-12);
        let mut reduced = data;
        reduced.welds.drain(..2);
        for weld in &mut reduced.welds {
            weld.thickness = 0.006;
        }
        let partial =
            check_weld_group(WeldGroupInput { data: &reduced, ultimate_strength: 300.0e6, beta_w: 0.90, gamma_m2: 1.25, total_shear: 100_000.0 }, &Ntc2018)
                .expect("two weld sides");
        // a=6 mm, L=2·400 mm, fu=300 MPa, βw=0.90: Fw,Rd=0.006·0.8·300e6/(sqrt(3)·0.90·1.25)=739008.344563 N.
        assert!((partial.resistance - 739_008.344563).abs() < 1.0e-6);
        assert_eq!(partial.governing_weld, 0);
        reduced.full_penetration = true;
        assert_eq!(
            check_weld_group(WeldGroupInput { data: &reduced, ultimate_strength: 300.0e6, beta_w: 0.90, gamma_m2: 1.25, total_shear: 100_000.0 }, &Ntc2018),
            Err(ForceJointVerificationError::FullPenetrationWeld)
        );
    }

    #[test]
    fn split_welds_use_the_sum_of_their_real_lengths() {
        let mut data = ForceJointData::sample();
        let part = |start, end| crate::WeldData { thickness: 0.008, start, end, ..Default::default() };
        data.welds = vec![part(0.0, 0.25), part(0.25, 1.0)];
        data.welds[1].thickness = 0.004;
        let check =
            check_weld_group(WeldGroupInput { data: &data, ultimate_strength: 360.0e6, beta_w: 0.85, gamma_m2: 1.25, total_shear: 100_000.0 }, &Ntc2018)
                .expect("split weld lengths");
        // 8 mm on 100 mm plus 4 mm on 300 mm: A=0.002 m² and total length=0.4 m.
        assert!((check.throat_area - 0.002).abs() < 1.0e-12);
        assert!((check.total_length - 0.4).abs() < 1.0e-12);
        assert!((check.resistance - 0.002 * 360.0e6 / (3.0_f64.sqrt() * 0.85 * 1.25)).abs() < 1.0e-6);
        data.welds[0].start = 0.8;
        assert_eq!(
            check_weld_group(WeldGroupInput { data: &data, ultimate_strength: 360.0e6, beta_w: 0.85, gamma_m2: 1.25, total_shear: 100_000.0 }, &Ntc2018),
            Err(ForceJointVerificationError::InvalidData)
        );
    }

    #[test]
    fn plug_and_slot_areas_govern_without_fillet_segments() {
        let mut data = ForceJointData::sample();
        data.welds.clear();
        data.weld_openings.push(crate::WeldOpeningData::sample());
        data.weld_openings.push(crate::WeldOpeningData { kind: crate::WeldOpeningKind::Slot, length: 0.06, ..crate::WeldOpeningData::sample() });
        let check =
            check_weld_group(WeldGroupInput { data: &data, ultimate_strength: 360.0e6, beta_w: 0.85, gamma_m2: 1.25, total_shear: 100_000.0 }, &Ntc2018)
                .expect("plug and slot areas");
        let expected_area = 2.0 * std::f64::consts::PI * 0.02 * 0.02 * 0.25 + 0.02 * (0.06 - 0.02);
        let expected_perimeter = 2.0 * std::f64::consts::PI * 0.02 + 2.0 * (0.06 - 0.02);
        assert_eq!(check.opening_count, 2);
        assert!((check.opening_area - expected_area).abs() < 1.0e-12);
        assert!((check.throat_area - expected_area).abs() < 1.0e-12);
        assert!((check.total_length - expected_perimeter).abs() < 1.0e-12);
        assert!((check.resistance - expected_area * 360.0e6 / (3.0_f64.sqrt() * 0.85 * 1.25)).abs() < 1.0e-6);
        data.weld_openings[0].position[0] = 0.195;
        assert_eq!(
            check_weld_group(WeldGroupInput { data: &data, ultimate_strength: 360.0e6, beta_w: 0.85, gamma_m2: 1.25, total_shear: 100_000.0 }, &Ntc2018),
            Err(ForceJointVerificationError::InvalidData)
        );
    }

    #[test]
    fn t_stub_three_modes_match_hand_calculated_values() {
        let connector = ConnectorData { kind: ConnectorKind::Bolt, ..ConnectorData::sample() };
        let data = ForceJointData { t_stubs: vec![crate::TStubData::sample()], ..ForceJointData::sample() };
        let input = |yield_strength| TStubInput { data: &data, connector: &connector, yield_strength, gamma_m0: 1.0, gamma_m2: 1.25, total_tension: 80_000.0 };
        let mode_2 = check_t_stub(input(235.0e6), &Ntc2018).expect("mode 2 case");
        // m=(w − tw)/2=(100 − 8)/2=46 mm (no weld term), n=min(e; 1.25·m)=min(50; 57.5)=50 mm.
        // Mpl1=Mpl2=0.25·0.2·0.015²·235e6=2643.75 N·m; Ft,3=2·Ft,Rd=2·141120=282240 N.
        // Ft,1=4·2643.75/0.046=229891.304 N; Ft,2=(2·2643.75+0.05·282240)/(0.046+0.05)=202078.125 N.
        assert_eq!(mode_2.mode, TStubFailureMode::Mode2);
        assert!((mode_2.lever_arm - 0.046).abs() < 1.0e-15);
        assert!((mode_2.mode_1_resistance - 229_891.304_347_826_08).abs() < 1.0e-6);
        assert!((mode_2.mode_2_resistance - 202_078.125).abs() < 1.0e-6);
        assert!((mode_2.mode_3_resistance - 282_240.0).abs() < 1.0e-6);
        assert!((mode_2.resistance - 202_078.125).abs() < 1.0e-6);
        assert!((mode_2.utilization - 80_000.0 / 202_078.125).abs() < 1.0e-12);
        let mode_1 = check_t_stub(input(50.0e6), &Ntc2018).expect("mode 1 case");
        // Mpl=562.5 N·m: Ft,1=2250/0.046=48913.043 N < Ft,2=(1125+14112)/0.096=158718.75 N < Ft,3.
        assert_eq!(mode_1.mode, TStubFailureMode::Mode1);
        assert!((mode_1.resistance - 48_913.043_478_260_87).abs() < 1.0e-6);
        let mode_3 = check_t_stub(input(1000.0e6), &Ntc2018).expect("mode 3 case");
        // Mpl=11250 N·m: Ft,3=282240 N < Ft,2=(22500+14112)/0.096=381375 N < Ft,1=978260.87 N.
        assert_eq!(mode_3.mode, TStubFailureMode::Mode3);
        assert!((mode_3.resistance - 282_240.0).abs() < 1.0e-6);
        assert!((mode_3.mode_2_resistance - 381_375.0).abs() < 1.0e-6);
        let mut other = data.clone();
        other.t_stubs[0].effective_length_mode_2 = 0.10;
        let distinct = check_t_stub(TStubInput { data: &other, ..input(235.0e6) }, &Ntc2018).expect("distinct effective lengths");
        // Mpl2=0.25·0.1·0.015²·235e6=1321.875 N·m: Ft,2=(2643.75+14112)/0.096=174539.0625 N.
        assert!((distinct.mode_2_resistance - 174_539.062_5).abs() < 1.0e-6);
        other.t_stubs.clear();
        assert_eq!(check_t_stub(TStubInput { data: &other, ..input(235.0e6) }, &Ntc2018), Err(ForceJointVerificationError::NoActiveTStubs));
    }

    #[test]
    fn full_penetration_weld_uses_governing_connected_part_mode() {
        let connector = ConnectorData { kind: ConnectorKind::Bolt, ..ConnectorData::sample() };
        let data = ForceJointData::sample();
        let evaluate = |data: &ForceJointData, total_tension, total_shear| {
            let section = check_net_section(
                NetSectionInput {
                    data,
                    connector: &connector,
                    ultimate_strength: 360.0e6,
                    yield_strength: 235.0e6,
                    gamma_m0: 1.05,
                    gamma_m2: 1.25,
                    total_tension,
                    total_shear,
                },
                &Ntc2018,
            )
            .expect("connected section");
            check_full_penetration_weld(FullPenetrationWeldInput { section }, &Ntc2018).expect("full penetration")
        };
        let gross_shear = evaluate(&data, 0.0, 100_000.0);
        assert_eq!(gross_shear.mode, WeldCheckMode::FullPenetrationGrossShear);
        assert!((gross_shear.resistance - 930_358.7194941398).abs() < 1.0e-6);
        assert!((gross_shear.utilization - 100_000.0 / 930_358.7194941398).abs() < 1.0e-12);
        let gross_tension = evaluate(&data, 80_000.0, 0.0);
        assert_eq!(gross_tension.mode, WeldCheckMode::FullPenetrationGrossTension);
        assert!((gross_tension.resistance - 1_611_428.5714285714).abs() < 1.0e-6);
        let mut third = data;
        third.bolts.push(crate::BoltPosition { x: 0.0, y: -0.10 });
        let net_tension = evaluate(&third, 80_000.0, 0.0);
        assert_eq!(net_tension.mode, WeldCheckMode::FullPenetrationNetTension);
        assert!((net_tension.resistance - 1_558_310.4).abs() < 1.0e-6);
        let net_shear = evaluate(&third, 0.0, 100_000.0);
        assert_eq!(net_shear.mode, WeldCheckMode::FullPenetrationNetShear);
        assert!((net_shear.resistance - 899_690.9289209933).abs() < 1.0e-6);
        assert!((net_shear.utilization - 100_000.0 / 899_690.9289209933).abs() < 1.0e-12);
    }

    #[test]
    fn tension_and_interaction_match_hand_calculated_values() {
        let connector = ConnectorData { kind: ConnectorKind::Bolt, class: "8.8".into(), ..ConnectorData::sample() };
        let tension = check_bolt_tension(BoltTensionInput { connector: &connector, bolt_count: 4, total_tension: 80_000.0, gamma_m2: 1.25 }, &Ntc2018)
            .expect("class 8.8 tension");
        // αt=0.9: Ft,Rd=0.9·800e6·245e-6/1.25=141120 N; Ft,Ed=20000 N.
        assert!((tension.resistance - 141_120.0).abs() < 1.0e-6);
        assert_eq!(tension.tension_per_bolt, 20_000.0);
        let shear = check_bolt_shear(
            BoltShearInput { connector: &connector, bolt_count: 4, total_shear: 100_000.0, threads_in_shear_plane: true, gamma_m2: 1.25 },
            &Ntc2018,
        )
        .expect("class 8.8 shear");
        let interaction = check_bolt_interaction(shear, tension, &Ntc2018).expect("interaction");
        let expected = 25_000.0 / 94_080.0 + 20_000.0 / (1.4 * 141_120.0);
        assert!((interaction.interaction - expected).abs() < 1.0e-12);
    }

    #[test]
    fn class_109_tension_matches_hand_calculated_resistance() {
        let connector =
            ConnectorData { kind: ConnectorKind::Bolt, class: "10.9".into(), ultimate_strength: 1000.0e6, area: 245.0e-6, ..ConnectorData::sample() };
        let tension = check_bolt_tension(BoltTensionInput { connector: &connector, bolt_count: 6, total_tension: 240_000.0, gamma_m2: 1.25 }, &Ntc2018)
            .expect("class 10.9 tension");
        // αt=0.9: Ft,Rd=0.9·1000e6·245e-6/1.25=176400 N; Ft,Ed=40000 N.
        assert!((tension.resistance - 176_400.0).abs() < 1.0e-6);
        assert_eq!(tension.tension_per_bolt, 40_000.0);
        assert!((tension.utilization - 40_000.0 / 176_400.0).abs() < 1.0e-12);
    }

    #[test]
    fn punching_matches_two_hand_calculated_cases() {
        let connector = ConnectorData { kind: ConnectorKind::Bolt, ..ConnectorData::sample() };
        let data = ForceJointData::sample();
        let full = check_plate_punching(
            PlatePunchingInput { data: &data, connector: &connector, ultimate_strength: 360.0e6, gamma_m2: 1.25, total_tension: 80_000.0 },
            &Ntc2018,
        )
        .expect("full punching case");
        // Regular hex nut, s1=30 mm: dm=(30+2·30/√3)/2=32.320508 mm.
        // Bp,Rd=0.6·π·0.032320508·0.018·360e6/1.25=315823.393121 N; Ft,Ed=20000 N.
        assert!((full.diameter - 0.03232050807568877).abs() < 1.0e-15);
        assert!((full.resistance - 315_823.3931213087).abs() < 1.0e-6);
        assert!((full.utilization - 20_000.0 / 315_823.3931213087).abs() < 1.0e-12);
        let thin = ForceJointData { thickness: 0.012, ..ForceJointData::sample() };
        let other = check_plate_punching(
            PlatePunchingInput { data: &thin, connector: &connector, ultimate_strength: 300.0e6, gamma_m2: 1.25, total_tension: 80_000.0 },
            &Ntc2018,
        )
        .expect("thin punching case");
        // Second case: tp=12 mm, fu=300 MPa: Bp,Rd=175457.440623 N.
        assert!((other.resistance - 175_457.44062294927).abs() < 1.0e-6);
        let invalid = ConnectorData { nut_width: 0.0, ..connector };
        assert_eq!(
            check_plate_punching(
                PlatePunchingInput { data: &data, connector: &invalid, ultimate_strength: 360.0e6, gamma_m2: 1.25, total_tension: 80_000.0 },
                &Ntc2018
            ),
            Err(ForceJointVerificationError::InvalidData)
        );
    }

    #[test]
    fn base_plate_bending_matches_two_hand_thickness_cases() {
        let data = ForceJointData { compression_cantilever: 0.04, compression_strength: 14.17e6, ..ForceJointData::sample() };
        let check = check_base_plate_bending(BasePlateBendingInput { data: &data, yield_strength: 235.0e6, gamma_m0: 1.05 }, &Ntc2018)
            .expect("base plate bending case");
        assert!((check.required_thickness - 0.017432764456498134).abs() < 1.0e-15);
        assert!((check.utilization - 0.9684869142498964).abs() < 1.0e-12);
        let larger = ForceJointData { compression_cantilever: 0.05, ..data };
        let other = check_base_plate_bending(BasePlateBendingInput { data: &larger, yield_strength: 235.0e6, gamma_m0: 1.05 }, &Ntc2018)
            .expect("larger cantilever case");
        assert!((other.required_thickness - 0.021790955570622668).abs() < 1.0e-15);
        assert!((other.utilization - 1.2106086428123706).abs() < 1.0e-12);
        assert_eq!(
            check_base_plate_bending(BasePlateBendingInput { data: &ForceJointData::sample(), yield_strength: 235.0e6, gamma_m0: 1.05 }, &Ntc2018),
            Err(ForceJointVerificationError::MissingCompressionCantilever)
        );
        let missing_strength = ForceJointData { compression_cantilever: 0.04, ..ForceJointData::sample() };
        assert_eq!(
            check_base_plate_bending(BasePlateBendingInput { data: &missing_strength, yield_strength: 235.0e6, gamma_m0: 1.05 }, &Ntc2018),
            Err(ForceJointVerificationError::MissingCompressionStrength)
        );
    }

    #[test]
    fn rib_shear_uses_active_areas_and_matches_hand_values() {
        let rib = crate::JointRibData { position: 0.0, thickness: 0.010, height: 0.100, angle: 0.0 };
        let data = ForceJointData { ribs: vec![rib.clone(), rib], ..ForceJointData::sample() };
        let check =
            check_rib_shear(RibShearInput { data: &data, yield_strength: 235.0e6, gamma_m0: 1.05, total_shear: 100_000.0 }, &Ntc2018).expect("rib shear case");
        assert_eq!(check.active_ribs, 2);
        assert!((check.shear_area - 0.002).abs() < 1.0e-12);
        assert!((check.resistance - 258_432.97763726106).abs() < 1.0e-6);
        assert!((check.utilization - 100_000.0 / 258_432.97763726106).abs() < 1.0e-12);
        let second =
            ForceJointData { ribs: vec![crate::JointRibData { position: 0.0, thickness: 0.005, height: 0.200, angle: 0.0 }], ..ForceJointData::sample() };
        let other = check_rib_shear(RibShearInput { data: &second, yield_strength: 355.0e6, gamma_m0: 1.05, total_shear: 50_000.0 }, &Ntc2018)
            .expect("second rib shear case");
        assert!((other.resistance - 195_199.37672601634).abs() < 1.0e-6);
        let empty = ForceJointData::sample();
        assert_eq!(
            check_rib_shear(RibShearInput { data: &empty, yield_strength: 235.0e6, gamma_m0: 1.05, total_shear: 100_000.0 }, &Ntc2018),
            Err(ForceJointVerificationError::NoActiveRibs)
        );
    }

    #[test]
    fn support_compression_requires_explicit_data_and_matches_hand_values() {
        let data = ForceJointData { compression_area: 0.14, compression_strength: 14.17e6, ..ForceJointData::sample() };
        let check = check_support_compression(SupportCompressionInput { data: &data, total_compression: 100_000.0 }).expect("compression case");
        // Nc,Rd=0.14·14.17e6=1983800 N; Nc,Ed/Nc,Rd=100000/1983800.
        assert!((check.resistance - 1_983_800.0).abs() < 1.0e-6);
        assert!((check.utilization - 100_000.0 / 1_983_800.0).abs() < 1.0e-12);
        let other = ForceJointData { compression_area: 0.10, compression_strength: 10.0e6, ..data };
        let other = check_support_compression(SupportCompressionInput { data: &other, total_compression: 500_000.0 }).expect("second compression case");
        assert!((other.resistance - 1_000_000.0).abs() < 1.0e-6);
        assert!((other.utilization - 0.5).abs() < 1.0e-12);
        assert_eq!(
            check_support_compression(SupportCompressionInput { data: &ForceJointData::sample(), total_compression: 100_000.0 }),
            Err(ForceJointVerificationError::MissingCompressionArea)
        );
        let missing_strength = ForceJointData { compression_area: 0.14, ..ForceJointData::sample() };
        assert_eq!(
            check_support_compression(SupportCompressionInput { data: &missing_strength, total_compression: 100_000.0 }),
            Err(ForceJointVerificationError::MissingCompressionStrength)
        );
    }

    #[test]
    fn anchor_bond_requires_defined_strength_and_matches_hand_values() {
        let connector = ConnectorData::sample();
        let data = ForceJointData { bond_strength: 2.0e6, ..ForceJointData::sample() };
        let check = check_anchor_bond(AnchorBondInput { data: &data, connector: &connector, total_tension: 80_000.0 }).expect("bond case");
        // Nb,Rd=π·0.02·0.5·2e6=62831.853072 N; Nt,Ed=80000/4=20000 N.
        assert!((check.resistance - 62_831.85307179586).abs() < 1.0e-6);
        assert!((check.utilization - 20_000.0 / 62_831.85307179586).abs() < 1.0e-12);
        let weak = ForceJointData { bond_strength: 1.0e6, ..data.clone() };
        let other = check_anchor_bond(AnchorBondInput { data: &weak, connector: &connector, total_tension: 80_000.0 }).expect("reduced bond case");
        assert!((other.resistance - 31_415.92653589793).abs() < 1.0e-6);
        let missing = ForceJointData::sample();
        assert_eq!(
            check_anchor_bond(AnchorBondInput { data: &missing, connector: &connector, total_tension: 80_000.0 }),
            Err(ForceJointVerificationError::MissingBondStrength)
        );
        let bolt = ConnectorData { kind: ConnectorKind::Bolt, ..connector };
        assert_eq!(
            check_anchor_bond(AnchorBondInput { data: &data, connector: &bolt, total_tension: 80_000.0 }),
            Err(ForceJointVerificationError::UnsupportedConnector)
        );
    }

    #[test]
    fn anchor_steel_resistance_and_invalid_classes_are_checked() {
        let connector = ConnectorData::sample();
        let shear = check_bolt_shear(
            BoltShearInput { connector: &connector, bolt_count: 4, total_shear: 100_000.0, threads_in_shear_plane: true, gamma_m2: 1.25 },
            &Ntc2018,
        )
        .expect("anchor steel shear");
        assert!((shear.resistance - 94_080.0).abs() < 1.0e-6);
        assert!((shear.shear_per_bolt - 25_000.0).abs() < 1.0e-6);
        let tension = check_bolt_tension(BoltTensionInput { connector: &connector, bolt_count: 4, total_tension: 80_000.0, gamma_m2: 1.25 }, &Ntc2018)
            .expect("anchor steel tension");
        assert!((tension.resistance - 141_120.0).abs() < 1.0e-6);
        assert!((tension.tension_per_bolt - 20_000.0).abs() < 1.0e-6);
        let connector = ConnectorData { kind: ConnectorKind::Screw, ..ConnectorData::sample() };
        assert_eq!(
            check_bolt_shear(
                BoltShearInput { connector: &connector, bolt_count: 4, total_shear: 1000.0, threads_in_shear_plane: true, gamma_m2: 1.25 },
                &Ntc2018
            ),
            Err(ForceJointVerificationError::UnsupportedConnector)
        );
        let connector = ConnectorData { kind: ConnectorKind::Bolt, class: "12.9".into(), ..ConnectorData::sample() };
        assert_eq!(
            check_bolt_shear(
                BoltShearInput { connector: &connector, bolt_count: 4, total_shear: 1000.0, threads_in_shear_plane: true, gamma_m2: 1.25 },
                &Ntc2018
            ),
            Err(ForceJointVerificationError::UnknownBoltClass { class: "12.9".into() })
        );
    }
}
