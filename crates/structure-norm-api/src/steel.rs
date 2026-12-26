// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the rules on steel members take and give. Strengths in Pa; ε = √(235 MPa/fy).

/// A plate of a section, by how it is held and stressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SteelPlate {
    /// Held along one edge, all in compression.
    Outstand,
    /// Held along both edges. `compressed` is the part in compression at the plastic state, `stress_ratio` ψ the least over the
    /// greatest elastic stress.
    Internal { compressed: f64, stress_ratio: f64 },
    /// The wall of a round tube, whose ratio is d/t and whose limits go with ε².
    RoundTube,
}

/// Greatest slenderness over ε of an angle in class 3: the longer leg over the thickness, and the mean of the two.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelAngleLimits {
    pub leg: f64,
    pub mean: f64,
}

/// Lateral buckling of a member in bending.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelLateralBuckling {
    /// λLT.
    pub slenderness: f64,
    /// Rolled or welded I or H.
    pub i_or_h_profile: bool,
    /// kc, from the shape of the moment diagram.
    pub moment_shape: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelLateralReduction {
    /// f.
    pub moment_factor: f64,
    /// χLT.
    pub reduction: f64,
    /// False when the member is too stocky to buckle.
    pub due: bool,
}

/// Actions on a member in compression and bending, and its resistances to buckling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelBeamColumnRatios {
    /// Over the lesser of the two resistances to buckling in compression.
    pub axial: f64,
    /// Equivalent moments times the partial factor, not amplified.
    pub bending: [f64; 2],
    /// Characteristic resistances, with their lateral reduction.
    pub bending_resistances: [f64; 2],
    /// NEd over Ncr of each axis.
    pub critical: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelBeamColumnInteraction {
    pub axial_term: f64,
    pub moment_terms: [f64; 2],
    pub utilization: f64,
}

/// A web in shear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelWebBuckling {
    /// fy/τcr.
    pub strength_ratio: f64,
    /// η.
    pub hardening: f64,
    pub rigid_end_posts: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelWebReduction {
    /// λw.
    pub slenderness: f64,
    /// χw.
    pub reduction: f64,
}

/// The steel whose slenderness limits are those of the tables: another one takes them times ε, the root of the ratio of the strengths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelReference {
    pub yield_strength: f64,
    /// Width over thickness of a plate of this steel that buckles at its yield strength, for a buckling coefficient of 1.
    pub plate_slenderness: f64,
}

/// What the flanges add to a web in shear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelFlangeShear {
    /// c/a: distance of the plastic hinges over the length of the panel.
    pub hinge_distance: f64,
    /// Share left by the moment the flanges already carry.
    pub share: f64,
}

/// Shape of a section, for its shear areas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SteelShearShape {
    Solid,
    I,
    Channel,
    Tee,
    RectangularTube,
    RoundTube,
    Angle,
}

/// A section without its fillets. Height goes along z and width along y.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelShearSection {
    pub shape: SteelShearShape,
    pub area: f64,
    pub height: f64,
    pub width: f64,
    pub flange: f64,
    pub web: f64,
}

/// A web panel between transverse stiffeners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelWebPanel {
    pub height: f64,
    pub length: f64,
    pub longitudinal: Option<SteelLongitudinalStiffeners>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelLongitudinalStiffeners {
    pub count: u32,
    pub web_thickness: f64,
    /// Isl.
    pub inertia: f64,
}
