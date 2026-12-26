// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::V3;
use bimopen_structure_norm_api::{FrpSupportKind, MasonryWork};
use serde::{Deserialize, Serialize};

/// Strips of a sheet on a masonry wall, set out about its middle. Zero means not given, and no layers no strips.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WallStrips {
    /// On each face.
    pub layers: u32,
    pub width: f64,
    /// Axis to axis; the width itself for a sheet without gaps.
    pub spacing: f64,
    /// Size of a block across the strip, or mean diameter of the stones.
    pub block_across: f64,
    /// Of the joints that cross the strip.
    pub joint_spacing: Option<f64>,
    /// Design force in a strip, from tests, that devices hold at its ends.
    pub end_force: f64,
    /// Glued on past the ends of the member, as on the piers beside a spandrel.
    pub beyond: f64,
}

/// What a wall with sheets meets across its thickness in an earthquake. Zero means not given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WallAcross {
    /// αs, the level loads over the vertical ones.
    pub ratio: f64,
    /// A floor, a tie or an edge beam holds the top.
    pub held_at_top: bool,
    /// Clear, between the walls across.
    pub between_walls: f64,
    /// Of the walls across.
    pub walls_thickness: f64,
    /// The sheet round the outside of a top that nothing holds; its spacing is not read.
    pub band: WallStrips,
    /// Of the band above the foot.
    pub band_height: f64,
    /// Glued on each wall across.
    pub band_beyond: f64,
    /// The band goes round the building, with its lap.
    pub ring: bool,
    /// To which the corners under the band are rounded.
    pub band_radius: f64,
    /// Horizontal, of a vault or of a floor on the whole wall between two floors, the way of the earthquake.
    pub thrust: f64,
    /// Above the foot.
    pub thrust_height: f64,
    /// Design resistance of each wall across, with what strengthens it, to the pull of the strip at a free top.
    pub junction_resistance: f64,
}

/// What a spandrel bears over its opening. Zero means not given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WallLintel {
    /// Design one of the building above, for each metre.
    pub load: f64,
    /// Inner lever, within the span and the height of the spandrel.
    pub arm: f64,
}

/// Polymer sheets on a masonry wall. Zero means not given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WallPolymer {
    // On a spandrel the upright strips are those along its axis, and the level ones those across it.
    /// Fibre.
    pub material: usize,
    /// Alike on both.
    pub both_faces: bool,
    pub upright: WallStrips,
    pub level: WallStrips,
    /// A pair from corner to corner, instead of the level ones; its spacing is not read.
    pub diagonal: WallStrips,
    /// Of the debonding from a crack, within the limits of the code.
    pub load_factor: f64,
    pub block: Option<FrpSupportKind>,
    /// Mean strengths of the blocks; the code has the second when it is not given.
    pub block_compression: f64,
    pub block_tension: f64,
    /// Of the masonry along its joints, characteristic; the code has it when it is not given.
    pub compression_along_joints: f64,
    pub joint_friction_angle: f64,
    /// Of the epoxy mortar that levels the masonry under the sheets and sets with their resin; 0 without it.
    pub levelling_thickness: f64,
    pub levelling_modulus: f64,
    /// Ties or edge beams at the floors above and below.
    pub floor_ties: bool,
    pub across: WallAcross,
    /// Of a spandrel, over its opening.
    pub lintel: WallLintel,
}

/// A beam at the top of a wall, of its masonry with a mesh in the bed joints, as wide as the wall. Zero means not given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WallEdgeBeam {
    /// In all its joints together.
    pub layers: u32,
    pub height: f64,
    /// Of the mesh with that of the walls across.
    pub overlap: f64,
    /// Upright pins give its pull to the masonry below.
    pub pinned: bool,
}

/// The design actions of what hangs over an opening on the masonry of a lintel. Zero means not given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WallHanging {
    pub moment: f64,
    pub pull: f64,
}

/// The face of a vault towards the centre of its curve, and the other one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VaultFace {
    Intrados,
    Extrados,
}

/// The members with this reinforcement are the parts of an arch or of a barrel vault, one after the other, with the mesh along them. Zero means
/// not given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WallVault {
    /// A point of the axis of the curve, in the model.
    pub centre: Option<V3>,
    /// Asked for when the mesh is on one face alone.
    pub face: Option<VaultFace>,
    /// Characteristic, the least of the mortar of the mesh and of the masonry.
    pub support_tension: f64,
    /// Characteristic stress of the fabric at which the mortar cracks; from the strength of the mesh when not given.
    pub transition_stress: f64,
    /// Of the strips of mesh; not given, it covers the whole face.
    pub strip_width: f64,
    pub strip_spacing: f64,
}

/// A mesh in mortar on a wall, a spandrel or a vault. Zero means not given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WallMesh {
    /// Fabric and mortar.
    pub material: usize,
    /// On all the faces together.
    pub layers: u32,
    /// 1 or 2.
    pub faces: u32,
    /// α of the debonding along the wall, within the limits of the code.
    pub amplification: f64,
    /// The upright fibres go past the ends of the wall by the anchorage of the code, or are held there by devices.
    pub anchored: bool,
    /// Of the masonry along its joints, characteristic.
    pub compression_along_joints: f64,
    /// Its band is of the same mesh, of which the blocks and the joints are not read.
    pub across: WallAcross,
    pub edge_beam: WallEdgeBeam,
    pub hanging: WallHanging,
    pub vault: Option<WallVault>,
}

/// The composite glued on a masonry.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum WallComposite {
    Mesh(WallMesh),
    Sheets(WallPolymer),
}

impl WallComposite {
    pub(crate) fn material(&mut self) -> &mut usize {
        match self {
            Self::Mesh(mesh) => &mut mesh.material,
            Self::Sheets(sheets) => &mut sheets.material,
        }
    }
}

/// What strengthens a masonry: the works that the code counts by coefficients, for a masonry whose type is known, or a composite.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WallReinforcementData {
    pub name: String,
    pub works: Vec<MasonryWork>,
    /// The works bring their own ties between the faces.
    pub tied: bool,
    pub composite: Option<WallComposite>,
}

impl WallReinforcementData {
    pub fn mesh(&self) -> Option<&WallMesh> {
        if let Some(WallComposite::Mesh(mesh)) = &self.composite { Some(mesh) } else { None }
    }

    pub fn sheets(&self) -> Option<&WallPolymer> {
        if let Some(WallComposite::Sheets(sheets)) = &self.composite { Some(sheets) } else { None }
    }

    pub(crate) fn vault(&mut self) -> Option<&mut WallVault> {
        if let Some(WallComposite::Mesh(mesh)) = &mut self.composite { mesh.vault.as_mut() } else { None }
    }
}
