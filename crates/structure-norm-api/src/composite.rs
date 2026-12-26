// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the core asks of a code for the strengthening of concrete and masonry with polymer sheets and with reinforced mortar, in SI
//! units. The core has checked that the sizes and the strengths are positive.

use crate::{Answer, Refusal};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FibreType {
    GlassE,
    GlassS,
    #[default]
    CarbonHighModulus,
    CarbonHighStrength,
    Aramid,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FibreSystem {
    #[default]
    InSitu,
    Preformed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FibreExposure {
    #[default]
    Internal,
    External,
    Aggressive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompositeKind {
    /// A sheet of fibres in resin.
    Polymer,
    /// A mesh of fibres in mortar.
    Mortar,
}

/// What a composite strengthens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrengthenedMaterial {
    Concrete,
    Masonry,
}

/// Limits of the data of a composite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompositeFactorLimits {
    pub environment: [f64; 2],
    pub least_partial: f64,
}

/// A sheet over the width that works; zero means not given and is refused.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrpSheet {
    /// Mean modulus along the fibres, not reduced by the environment.
    pub elastic_modulus: f64,
    /// Of all the layers.
    pub thickness: f64,
    pub width: f64,
    /// Characteristic strain at rupture εfk.
    pub ultimate_strain: f64,
    pub environment_factor: f64,
    /// γf.
    pub rupture_factor: f64,
    /// γf,d.
    pub debonding_factor: f64,
}

impl FrpSheet {
    pub fn area(&self) -> f64 {
        self.thickness * self.width
    }
}

/// What a sheet is glued to: mean strengths on site.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrpSupport {
    pub kind: FrpSupportKind,
    pub compression_strength: f64,
    pub tension_strength: f64,
    pub confidence_factor: f64,
    /// b: the element, the spacing of strips on a slab, or the strip and what it spreads over; not under the width of the sheet.
    pub width: f64,
    /// Distance along the sheet of the mortar joints of a masonry that cross it, when known.
    pub joint_spacing: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrpSupportKind {
    Concrete,
    /// Clay bricks.
    Brick,
    Tuff,
    /// Calcarenite and Lecce stone.
    Calcarenite,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrpBond {
    /// kb.
    pub shape_factor: f64,
    /// ΓFd.
    pub fracture_energy: f64,
    pub bond_strength: f64,
    /// led.
    pub optimal_length: f64,
    /// ffdd, debonding from the end of a sheet anchored over the optimal length.
    pub end_stress: f64,
    /// ffdd,2, debonding from a crack.
    pub intermediate_stress: f64,
    /// What the joints of the masonry leave of the stresses, already in them.
    pub joint_factor: f64,
    /// The spacing of the joints is not given, and the reduced stresses are taken.
    pub joints_assumed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FrpWrap {
    /// On the two sides and the soffit.
    U,
    /// All round, with the corners rounded to a radius.
    Closed { corner_radius: f64 },
}

/// Strips across a rectangular web, or a sheet when the spacing is the width of the strips.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrpShearStrips {
    pub wrap: FrpWrap,
    /// pf, at right angles to the fibres.
    pub spacing: f64,
    /// β, of the fibres to the axis.
    pub fibre_angle: f64,
    /// θ, of the struts to the axis.
    pub strut_angle: f64,
    pub web_width: f64,
    /// hw.
    pub web_height: f64,
    pub effective_depth: f64,
}

/// How a wrap holds the tie of the truss of a web.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WebWrap {
    pub kind: CompositeKind,
    /// All round; otherwise on the two sides and the soffit.
    pub closed: bool,
    /// Of a beam, not of a column.
    pub beam: bool,
    /// The compressed side is the soffit, as at the support of a beam.
    pub compressed_below: bool,
    /// The ends of a U are held by devices.
    pub anchored: bool,
}

/// The truss of a composite in a web of concrete.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompositeTruss {
    /// Over the effective depth.
    pub lever_arm: f64,
    /// γRd, which divides the resistance.
    pub model_factor: f64,
}

/// Strips along the shear of a masonry panel, or along its diagonals.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrpPanelShear {
    /// Of the truss, over the depth of the panel.
    pub lever_arm: f64,
    /// γRd, which divides the resistance.
    pub model_factor: f64,
    /// Greatest shear stress, over the strength along the joints.
    pub crushing_share: f64,
    /// Drift at which the masonry gives its whole resistance, never exceeded.
    pub greatest_drift: f64,
    /// Shift of the moment in the tie of the truss, over the depth of the panel.
    pub moment_shift: f64,
}

/// A masonry wall with sheets on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrpWallRules {
    /// εmu of a masonry without tests.
    pub masonry_strain: f64,
    /// Depth of the stress block over that of the neutral axis.
    pub block_share: f64,
    /// γRd, which divides the moment.
    pub model_factor: f64,
    /// Compressive strength along the joints over that across them, without tests.
    pub strength_along_joints: f64,
    /// Tensile strength of a block over its compressive one, without tests.
    pub block_tension: f64,
    /// Height of the strip that a wall free at its top has between the walls across, over that of the wall.
    pub top_strip: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ConfinedShape {
    Round { diameter: f64 },
    Rectangular { sides: [f64; 2], corner_radius: f64 },
}

impl ConfinedShape {
    pub fn area(&self) -> f64 {
        match self {
            Self::Round { diameter } => std::f64::consts::PI * diameter * diameter / 4.0,
            Self::Rectangular { sides: [b, h], .. } => b * h,
        }
    }
}

/// Strips round a column, or a sheet when the spacing is the width of the strips.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrpConfinement {
    pub shape: ConfinedShape,
    /// pf, axis to axis.
    pub spacing: f64,
    /// Of the fibres to the plane of the section.
    pub fibre_angle: f64,
}

/// How a wrap presses on a column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConfiningPressure {
    /// keff, of the pressure that counts.
    pub efficiency: f64,
    /// Radius of the round section that is pressed as much.
    pub radius: f64,
}

/// The core of a wrapped column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConfinedCompression {
    pub kind: CompositeKind,
    pub material: StrengthenedMaterial,
    pub design_strength: f64,
    /// In kg/m³.
    pub density: f64,
    pub effective_pressure: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConfinedStrength {
    pub strength: f64,
    /// γRd, which divides the strength.
    pub model_factor: f64,
    /// The strength holds while the axial force stays within this share of the kernel of the section.
    pub kernel_share: f64,
}

/// Stresses on the dry fabric; zero means not given and is refused.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrcmSystem {
    /// Mean modulus of the dry fabric.
    pub elastic_modulus: f64,
    /// Equivalent thickness of one layer.
    pub thickness: f64,
    /// σlim,conv, which depends on the support.
    pub conventional_stress: f64,
    /// σu of the composite in tension.
    pub ultimate_stress: f64,
    /// εu,f of the dry fabric.
    pub fabric_strain: f64,
    pub environment_factor: f64,
    /// γm.
    pub partial_factor: f64,
}

/// A mesh in U on a web of concrete, under gravity loads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrcmShearJacket {
    pub effective_depth: f64,
    /// hw.
    pub web_height: f64,
    /// β, of the fibres to the axis.
    pub fibre_angle: f64,
    /// θ, of the crack to the axis.
    pub strut_angle: f64,
    /// bf/pf, 1 without gaps.
    pub covered: f64,
}

/// A masonry vault with a mesh along its curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrcmVaultRules {
    /// The tensile strength of the mesh in its mortar over the stress at which the mortar cracks, without tests.
    pub transition_divisor: f64,
    /// Of the tensile strength of what the mesh is bonded to.
    pub support_factor: f64,
}

/// A masonry wall with a mesh on its faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrcmWallRules {
    /// γRd on the shear of the mesh.
    pub shear_factor: f64,
    /// Strength of the fibres across the shear that counts.
    pub fibre_share: f64,
    /// Of a mesh on one face alone.
    pub one_face_share: f64,
    /// Shear stress that crushes the wall along its diagonal, over the design strength.
    pub crushing_share: f64,
    /// γRd on the moment that the mesh adds across the wall.
    pub out_of_plane_factor: f64,
    /// εmu of a masonry without tests.
    pub masonry_strain: f64,
    /// Depth of the stress block over that of the neutral axis.
    pub block_share: f64,
    /// Length of mesh past the last section that needs it, without tests.
    pub anchorage: f64,
}

/// A jacket of reinforced mortar, without gaps round a column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrcmConfinement {
    pub shape: ConfinedShape,
    pub layers: u32,
    /// tmat of the whole jacket.
    pub mortar_thickness: f64,
    /// fc,mat.
    pub mortar_strength: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FrcmCore {
    /// fmd.
    Masonry(f64),
    /// fcd.
    Concrete(f64),
}

/// A code gives no strengthening until it writes it. What is out of its limits is `OutOfRange` or `InvalidDatum`, never `NotCovered`.
pub trait CompositeRules {
    /// ηa. A mortar does not look at the fibre.
    fn composite_environment_factor(&self, kind: CompositeKind, fibre: FibreType, exposure: FibreExposure) -> Answer<f64> {
        let _ = (kind, fibre, exposure);
        Err(Refusal::not_covered("environment factor of composites"))
    }

    fn composite_factor_limits(&self) -> Answer<CompositeFactorLimits> {
        Err(Refusal::not_covered("factors of composites"))
    }

    /// Of a strength or of a strain of the fibres, from the characteristic one.
    fn composite_design_value(&self, characteristic: f64, environment_factor: f64, partial_factor: f64) -> Answer<f64> {
        let _ = (characteristic, environment_factor, partial_factor);
        Err(Refusal::not_covered("design strength of composites"))
    }

    /// Least radius of the corners a composite is turned round.
    fn composite_corner_radius(&self, kind: CompositeKind) -> Answer<f64> {
        let _ = kind;
        Err(Refusal::not_covered("corners under a composite"))
    }

    /// Greatest resistance of a strengthened element over the bare one; `None` where the code sets none.
    fn composite_resistance_limit(&self, kind: CompositeKind, material: StrengthenedMaterial, seismic: bool) -> Answer<Option<f64>> {
        let _ = (kind, material, seismic);
        Err(Refusal::not_covered("strengthening with composites"))
    }

    /// Whether a composite can carry the seismic action on this material.
    fn composite_under_earthquake(&self, kind: CompositeKind, material: StrengthenedMaterial) -> Answer<bool> {
        let _ = (kind, material);
        Err(Refusal::not_covered("strengthening with composites"))
    }

    /// Whether the wrap works as one all round, or as a U; `NotAdmitted` where it does not work.
    fn composite_web_closed(&self, wrap: &WebWrap) -> Answer<bool> {
        let _ = wrap;
        Err(Refusal::not_covered("shear of concrete strengthened with composites"))
    }

    fn composite_truss(&self, kind: CompositeKind) -> Answer<CompositeTruss> {
        let _ = kind;
        Err(Refusal::not_covered("shear of concrete strengthened with composites"))
    }

    /// Strength of a column under a wrap.
    fn confined_strength(&self, core: &ConfinedCompression) -> Answer<ConfinedStrength> {
        let _ = core;
        Err(Refusal::not_covered("columns confined by composites"))
    }

    /// ηl, on the stress in service: under a lasting load, or a cyclic one.
    fn polymer_long_term_factor(&self, fibre: FibreType, cyclic: bool) -> Answer<f64> {
        let _ = (fibre, cyclic);
        Err(Refusal::not_covered("polymer sheets under lasting loads"))
    }

    /// `load_factor` raises the debonding from a crack.
    fn polymer_bond(&self, sheet: &FrpSheet, support: &FrpSupport, system: FibreSystem, load_factor: f64) -> Answer<FrpBond> {
        let _ = (sheet, support, system, load_factor);
        Err(Refusal::not_covered("debonding of polymer sheets"))
    }

    /// Debonding from the end of a sheet anchored over less than the optimal length.
    fn polymer_end_stress(&self, bond: &FrpBond, anchorage: f64) -> Answer<f64> {
        let _ = (bond, anchorage);
        Err(Refusal::not_covered("anchorage of polymer sheets"))
    }

    /// In bending. `yield_strain` is of the bars and `initial_strain` of the edge when the sheet was glued; zero on masonry.
    fn polymer_design_strain(&self, sheet: &FrpSheet, bond: &FrpBond, yield_strain: f64, initial_strain: f64) -> Answer<f64> {
        let _ = (sheet, bond, yield_strain, initial_strain);
        Err(Refusal::not_covered("bending with polymer sheets"))
    }

    /// ffed of the strips that a crack crosses.
    fn polymer_web_stress(&self, strips: &FrpShearStrips, sheet: &FrpSheet, bond: &FrpBond) -> Answer<f64> {
        let _ = (strips, sheet, bond);
        Err(Refusal::not_covered("shear of concrete strengthened with composites"))
    }

    /// Strain of a sheet round a circular section in shear.
    fn polymer_round_strain(&self, sheet: &FrpSheet) -> Answer<f64> {
        let _ = sheet;
        Err(Refusal::not_covered("shear of round columns wrapped with polymer sheets"))
    }

    /// The inclinations of the struts of a wrapped section in torsion.
    fn polymer_torsion_struts(&self) -> Answer<[f64; 2]> {
        Err(Refusal::not_covered("torsion of concrete strengthened with composites"))
    }

    fn polymer_panel_shear(&self) -> Answer<FrpPanelShear> {
        Err(Refusal::not_covered("shear of masonry strengthened with polymer sheets"))
    }

    fn polymer_wall(&self) -> Answer<FrpWallRules> {
        Err(Refusal::not_covered("masonry walls strengthened with polymer sheets"))
    }

    /// The spacing of the upright strips of a width on a wall of a thickness, refused beyond the greatest one.
    /// The sheet and the levelling mortar under it, set together, as one sheet that comes off the masonry.
    fn polymer_levelled(&self, sheet: &FrpSheet, thickness: f64, elastic_modulus: f64) -> Answer<FrpSheet> {
        let _ = (sheet, thickness, elastic_modulus);
        Err(Refusal::not_covered("levelling mortar under polymer sheets"))
    }

    fn polymer_upright_spacing(&self, thickness: f64, width: f64, spacing: f64) -> Answer<f64> {
        let _ = (thickness, width, spacing);
        Err(Refusal::not_covered("spacing of the polymer strips on a masonry wall"))
    }

    /// Over an opening the masonry that hangs, `weight` for each square metre of wall, and the design load of the floors above for each metre: the
    /// moment, and the pull with an inner lever `arm`.
    fn polymer_lintel(&self, weight: f64, load: f64, span: f64, arm: f64) -> Answer<[f64; 2]> {
        let _ = (weight, load, span, arm);
        Err(Refusal::not_covered("lintels strengthened with polymer sheets"))
    }

    /// What the friction angle of the joints leaves of the strips along the shear.
    fn polymer_joint_friction(&self, angle: f64) -> Answer<f64> {
        let _ = angle;
        Err(Refusal::not_covered("shear of masonry strengthened with polymer sheets"))
    }

    fn polymer_confinement(&self, wrap: &FrpConfinement, sheet: &FrpSheet, material: StrengthenedMaterial) -> Answer<ConfiningPressure> {
        let _ = (wrap, sheet, material);
        Err(Refusal::not_covered("columns confined by composites"))
    }

    /// Strain of the sheet round a compressed column.
    fn polymer_confinement_strain(&self, sheet: &FrpSheet) -> Answer<f64> {
        let _ = sheet;
        Err(Refusal::not_covered("columns confined by composites"))
    }

    /// Strain of the sheet that sets the ductility in bending.
    fn polymer_ductility_strain(&self, sheet: &FrpSheet) -> Answer<f64> {
        let _ = sheet;
        Err(Refusal::not_covered("ductility of confined columns"))
    }

    /// Ultimate strain of a concrete confined at `polymer_ductility_strain`.
    fn confined_ultimate_strain(&self, design_strength: f64, effective_pressure: f64) -> Answer<f64> {
        let _ = (design_strength, effective_pressure);
        Err(Refusal::not_covered("ductility of confined columns"))
    }

    /// εfd for debonding: from the end with an `amplification` of 1, along the member with that of the system.
    fn mortar_debonding_strain(&self, system: &FrcmSystem, amplification: f64) -> Answer<f64> {
        let _ = (system, amplification);
        Err(Refusal::not_covered("debonding of reinforced mortar"))
    }

    fn mortar_wall(&self) -> Answer<FrcmWallRules> {
        Err(Refusal::not_covered("masonry walls strengthened with reinforced mortar"))
    }

    fn mortar_vault(&self) -> Answer<FrcmVaultRules> {
        Err(Refusal::not_covered("masonry vaults strengthened with reinforced mortar"))
    }

    /// The spacing of the strips of mesh along a vault, when it is near enough.
    fn mortar_vault_spacing(&self, thickness: f64, width: f64, spacing: f64) -> Answer<f64> {
        let _ = (thickness, width, spacing);
        Err(Refusal::not_covered("masonry vaults strengthened with reinforced mortar"))
    }

    /// Least lap of the mesh at the corners of an edge beam as wide as the wall.
    fn mortar_beam_overlap(&self, thickness: f64) -> Answer<f64> {
        let _ = thickness;
        Err(Refusal::not_covered("edge beams of masonry with reinforced mortar in its joints"))
    }

    /// Mean strength of the concrete a reinforced mortar can be bonded to.
    fn mortar_least_concrete(&self) -> Answer<f64> {
        Err(Refusal::not_covered("reinforced mortar on concrete"))
    }

    /// Share of the design stress that a U of mesh has on the whole web.
    fn mortar_web_share(&self, jacket: &FrcmShearJacket) -> Answer<f64> {
        let _ = jacket;
        Err(Refusal::not_covered("shear of concrete strengthened with composites"))
    }

    fn mortar_confinement(&self, jacket: &FrcmConfinement) -> Answer<ConfiningPressure> {
        let _ = jacket;
        Err(Refusal::not_covered("columns confined by composites"))
    }

    /// Strain of the mesh round a compressed column.
    fn mortar_confinement_strain(&self, jacket: &FrcmConfinement, system: &FrcmSystem, core: FrcmCore) -> Answer<f64> {
        let _ = (jacket, system, core);
        Err(Refusal::not_covered("columns confined by composites"))
    }
}
