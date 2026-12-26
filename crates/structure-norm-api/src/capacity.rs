// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Capacity design and the dissipative parts of a structure, in SI units.

use crate::{Answer, CapacityProtected, ChoiceId, Clause, Refusal};
use serde::{Deserialize, Serialize};

/// A dissipative zone of a concrete beam under shears that change sign.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CyclicBeamShear {
    /// Least over greatest shear.
    pub shear_ratio: f64,
    /// The greater of the two in absolute value.
    pub shear: f64,
    pub tensile_strength: f64,
    pub web_width: f64,
    pub effective_depth: f64,
    /// Of one of the two orders of diagonal bars.
    pub diagonal_area: f64,
    pub bar_strength: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeamDiagonals {
    /// The shear above which the diagonals can be due.
    pub threshold: f64,
    pub due: bool,
    pub capacity: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointStrut {
    /// Beams on both sides.
    pub interior: bool,
    pub characteristic_strength: f64,
    pub design_strength: f64,
    pub column_width: f64,
    pub beam_width: f64,
    pub column_depth: f64,
    /// Between the outer layers of the bars of the column.
    pub reinforcement_depth: f64,
    /// Axial force of the column over the resistance of its concrete.
    pub axial_ratio: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointStrutResistance {
    /// Greatest axial ratio, at which no shear is left.
    pub greatest_axial_ratio: f64,
    pub effective_width: f64,
    pub capacity: f64,
}

/// What raises the shear of the analysis of a dissipative wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallShearGrowth {
    pub slender: bool,
    pub behaviour_factor: f64,
    pub overstrength: f64,
    /// Resistance over demand of the moment at the base.
    pub moment_ratio: f64,
    /// Ordinate of the spectrum at TC over that at T1.
    pub spectrum_ratio: f64,
}

/// The web of a wall in shear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallWeb {
    /// M/(V·l)
    pub shear_ratio: f64,
    pub length: f64,
    pub thickness: f64,
    pub horizontal_ratio: f64,
    pub vertical_ratio: f64,
    pub bar_strength: f64,
    pub axial_compression: f64,
    pub dissipative: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallWebResistance {
    /// The horizontal bars alone, as the ties of a truss.
    pub truss: bool,
    /// The resistance without bars adds to that of the bars.
    pub concrete_counts: bool,
    pub horizontal_bars: f64,
    /// Force of the horizontal bars that the vertical ones have to balance.
    pub vertical_demand: f64,
    pub vertical_capacity: f64,
}

/// A plane of a wall on which it can slide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallSliding {
    /// Of the whole wall, from its base; `None` when it is not known.
    pub height: Option<f64>,
    pub vertical_area: f64,
    pub inclined_area: f64,
    /// Of the inclined bars to the plane, radians.
    pub inclined_angle: f64,
    pub length: f64,
    pub thickness: f64,
    /// Compressed zone over the length.
    pub neutral_axis_ratio: f64,
    pub axial_compression: f64,
    pub moment: f64,
    pub characteristic_strength: f64,
    pub design_strength: f64,
    pub bar_strength: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallSlidingResistance {
    pub dowels: f64,
    pub inclined: f64,
    pub friction: f64,
    /// Share of the shear that the inclined bars alone have to exceed.
    pub inclined_share: f64,
    /// Whether the code asks for that share; `None` when it takes the height of the wall to say it and that is not known.
    pub inclined_due: Option<bool>,
}

/// The seismic link of an eccentric bracing, by its length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelLinkLimits {
    pub short_length: f64,
    pub long_length: f64,
    pub rotation: f64,
}

/// Section of a seismic link of double-T shape, bent in the plane of its web.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelLinkSection {
    pub height: f64,
    pub width: f64,
    pub flange: f64,
    pub web: f64,
    /// Design strength of the steel.
    pub strength: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelLinkResistance {
    pub moment: f64,
    pub shear: f64,
}

/// The web stiffeners that a seismic link has to have at its ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelLinkStiffening {
    pub thickness: f64,
    pub width: f64,
    /// Height over that of the web.
    pub height_share: f64,
    pub both_sides: bool,
    /// Farthest from the end of the link, where the code wants others.
    pub greatest_distance: Option<f64>,
    /// Resistance of the welds to the web and to the flanges over the area of a stiffener by its yield strength.
    pub weld_shares: [f64; 2],
}

/// The web stiffeners of a link between those at its ends; the welds are asked as for those.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelLinkMiddleStiffening {
    pub thickness: f64,
    pub width: f64,
    /// Height over that of the web.
    pub height_share: f64,
    pub both_sides: bool,
    /// Greatest interval along the link, where the code sets one.
    pub greatest_spacing: Option<f64>,
}

/// What keeps the plates of a link from buckling before its section is plastic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SteelLinkPlates {
    /// Their highest class, with a web that does not buckle by shear; None where the length of the link asks for neither.
    pub class: Option<u8>,
    /// The section is also within the class of the dissipative members.
    pub dissipative_class: bool,
}

/// Plates welded on the web of a column, within its flanges, where the beams of a frame reach it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelPanelPlates {
    /// Of the column.
    pub web: f64,
    /// Of each plate.
    pub thickness: f64,
    /// Along the web, across the column.
    pub width: f64,
    pub both_sides: bool,
}

/// What tells an inverted pendulum among the structures of steel. The directions on plan are those in which the tops can move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PendulumShape {
    /// Share of the mass in the upper third of the height, where the analysis tells it.
    pub top_mass: Option<f64>,
    /// Nothing but the feet of the columns can yield in the earthquake.
    pub feet_alone: bool,
    pub storeys: u32,
    pub columns: u32,
    /// Least number of columns that resist in one vertical plane of a direction.
    pub columns_in_plane: u32,
    /// Something joins the top of every column to the others in each direction.
    pub tied: bool,
    /// Greatest axial force of a column over its plastic resistance.
    pub axial_ratio: f64,
}

/// What a code bounds in the columns of an inverted pendulum of steel; None where it sets no bound.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PendulumLimits {
    /// Greatest √(A·fy/Ncr).
    pub slenderness: Option<f64>,
    /// Greatest ratio between the second-order and the first-order moments of a storey.
    pub second_order: Option<f64>,
}

/// Which modulus of a steel section makes its resisting moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SteelHingeModulus {
    Plastic,
    Elastic,
}

/// What a dissipative steel member is in its frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DissipativeSteelMember {
    Beam,
    Column,
    /// Diagonal of a concentric bracing.
    Brace,
}

/// How the diagonals of a concentric bracing are laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SteelBracing {
    /// Two that cross, as an X.
    Crossed,
    /// Two that meet on a beam, as a V upright or upside down.
    Chevron,
    /// One for each bay.
    Single,
}

/// Bounds of the slenderness √(A·fy/Ncr) of a brace; none where the code sets none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BraceSlenderness {
    pub least: Option<f64>,
    pub greatest: Option<f64>,
}

/// Greatest width over thickness of the walls of a tube used as a brace; none where the code sets none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BraceTubes {
    /// Outer diameter over thickness.
    pub round: Option<f64>,
    /// Of each wall without stiffeners.
    pub rectangular: Option<f64>,
}

/// The checks that a structure owes under the earthquake for what it is, besides those of its forces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapacityChecks {
    pub concrete_hierarchy: bool,
    /// Struts and stirrups of the beam-column joints of concrete.
    pub concrete_joints: bool,
    /// Compressed struts in the web of a concrete wall.
    pub wall_struts: bool,
    /// In the dissipative zone of a concrete wall.
    pub wall_sliding: bool,
    /// Curvature or confinement, in the dissipative zone of a concrete wall.
    pub wall_ductility: bool,
    pub steel_hierarchy: bool,
    pub steel_ductility: bool,
    /// The frame around the diagonals of a concentric bracing, with their joints.
    pub steel_bracing: bool,
    /// Beams, columns, joints, panels and bases of a moment-resisting frame.
    pub steel_frames: bool,
    /// The links of an eccentric bracing and what stands around them.
    pub steel_links: bool,
}

impl CapacityChecks {
    pub const ALL: Self = Self {
        concrete_hierarchy: true,
        concrete_joints: true,
        wall_struts: true,
        wall_sliding: true,
        wall_ductility: true,
        steel_hierarchy: true,
        steel_ductility: true,
        steel_bracing: true,
        steel_frames: true,
        steel_links: true,
    };
    pub const NONE: Self = Self {
        concrete_hierarchy: false,
        concrete_joints: false,
        wall_struts: false,
        wall_sliding: false,
        wall_ductility: false,
        steel_hierarchy: false,
        steel_ductility: false,
        steel_bracing: false,
        steel_frames: false,
        steel_links: false,
    };
}

/// A γRd that the module chose where its text writes none.
#[derive(Clone, Debug, PartialEq)]
pub struct OverstrengthChoice {
    /// The one that writes no value.
    pub clause: Clause,
    /// The class of ductility, as the code calls it.
    pub class: String,
}

/// Classes of ductility go by the ids "High" and "Medium".
pub trait CapacityDesignRules {
    /// Without a class of ductility, of a structure that does not dissipate.
    fn capacity_checks(&self, ductility: Option<&ChoiceId>) -> Answer<CapacityChecks> {
        let _ = ductility;
        Err(Refusal::not_covered("checks of the capacity design"))
    }

    /// Whether the answer of `overstrength_factor` is a choice of the module: the report says so.
    fn overstrength_choice(&self, protected: CapacityProtected, ductility: &ChoiceId) -> Answer<Option<OverstrengthChoice>> {
        let _ = (protected, ductility);
        Ok(None)
    }

    /// Greatest compression of a concrete column or wall over the resistance of its concrete, under the earthquake.
    fn seismic_axial_ratio(&self, wall: bool, ductility: &ChoiceId) -> Answer<f64> {
        let _ = (wall, ductility);
        Err(Refusal::not_covered("seismic axial force of concrete columns and walls"))
    }

    /// Whether the foot of a column at the base of the building is bent by no less than the resistance of its top.
    fn column_foot_as_top(&self) -> Answer<bool> {
        Err(Refusal::not_covered("bending at the foot of the concrete columns"))
    }

    /// Sum of the moments that the columns of a node have to resist beside beams that resist `beams` in all.
    fn required_column_moment(&self, beams: f64, overstrength: f64) -> Answer<f64> {
        let _ = (beams, overstrength);
        Err(Refusal::not_covered("columns and beams at a node"))
    }

    /// Where the columns bend a node in opposite senses, whether the lesser of them goes with the beams; otherwise they resist together.
    fn lesser_column_with_beams(&self) -> Answer<bool> {
        Err(Refusal::not_covered("columns that bend a node in opposite senses"))
    }

    /// The clause that wants columns and beams compared at the top of the last column too; none where the code leaves that node out.
    /// `single_storey` is of a column without another below it.
    fn hierarchy_at_last_storey(&self, protected: CapacityProtected, single_storey: bool) -> Answer<Option<Clause>> {
        let _ = (protected, single_storey);
        Err(Refusal::not_covered("columns and beams at the last storey"))
    }

    fn beam_diagonals(&self, zone: &CyclicBeamShear, ductility: &ChoiceId) -> Answer<BeamDiagonals> {
        let _ = (zone, ductility);
        Err(Refusal::not_covered("diagonal bars of concrete beams"))
    }

    fn joint_strut(&self, joint: &JointStrut) -> Answer<JointStrutResistance> {
        let _ = joint;
        Err(Refusal::not_covered("compression of concrete beam-column joints"))
    }

    /// Stress that the stirrups of a joint have to give so that its concrete does not crack; `axial_stress` is of the column.
    fn joint_confinement_stress(&self, shear_stress: f64, tensile_strength: f64, axial_stress: f64) -> Answer<f64> {
        let _ = (shear_stress, tensile_strength, axial_stress);
        Err(Refusal::not_covered("stirrups of concrete beam-column joints"))
    }

    /// Share of the force of the beam bars that the stirrups of a cracked joint have to carry.
    fn joint_tie_share(&self, axial_ratio: f64) -> Answer<f64> {
        let _ = axial_ratio;
        Err(Refusal::not_covered("stirrups of concrete beam-column joints"))
    }

    fn diaphragm_amplification(&self) -> Answer<f64> {
        Err(Refusal::not_covered("seismic forces of the floor diaphragms"))
    }

    fn wall_is_slender(&self, height: f64, length: f64) -> Answer<bool> {
        let _ = (height, length);
        Err(Refusal::not_covered("slenderness of dissipative concrete walls"))
    }

    /// Height of the dissipative zone at the base of a wall; `storeys` is their number and `storey_height` that of the lowest.
    fn wall_dissipative_height(&self, height: f64, length: f64, storeys: u32, storey_height: f64) -> Answer<f64> {
        let _ = (height, length, storeys, storey_height);
        Err(Refusal::not_covered("dissipative zone of concrete walls"))
    }

    fn wall_flange_width(&self, width: f64, height_above: f64, web_distance: f64) -> Answer<f64> {
        let _ = (width, height_above, web_distance);
        Err(Refusal::not_covered("flanges of concrete walls"))
    }

    /// Of the shear of the analysis.
    fn wall_shear_amplification(&self, wall: &WallShearGrowth) -> Answer<f64> {
        let _ = wall;
        Err(Refusal::not_covered("design shear of dissipative concrete walls"))
    }

    /// The shear at a point of the wall from the amplified ones at the base and at the third of the height.
    fn wall_shear_envelope(&self, wall_height: f64, base: f64, third: f64, height: f64) -> Answer<f64> {
        let _ = (wall_height, base, third, height);
        Err(Refusal::not_covered("design shear of dissipative concrete walls"))
    }

    fn weak_wall_shear_amplification(&self, behaviour_factor: f64) -> Answer<f64> {
        let _ = behaviour_factor;
        Err(Refusal::not_covered("weakly reinforced concrete walls"))
    }

    /// Dynamic axial force of a weakly reinforced wall, of either sign, over that of gravity.
    fn weak_wall_axial_share(&self, behaviour_factor: f64) -> Answer<f64> {
        let _ = behaviour_factor;
        Err(Refusal::not_covered("weakly reinforced concrete walls"))
    }

    /// Lever arm of the internal forces over the length of a wall.
    fn wall_lever_ratio(&self) -> Answer<f64> {
        Err(Refusal::not_covered("shear of concrete walls"))
    }

    /// Of the resistance of the compressed struts of a web, in the dissipative zone.
    fn wall_strut_factor(&self) -> Answer<f64> {
        Err(Refusal::not_covered("shear of concrete walls"))
    }

    fn wall_web(&self, web: &WallWeb) -> Answer<WallWebResistance> {
        let _ = web;
        Err(Refusal::not_covered("shear of concrete walls"))
    }

    fn wall_sliding(&self, plane: &WallSliding) -> Answer<WallSlidingResistance> {
        let _ = plane;
        Err(Refusal::not_covered("sliding of concrete walls"))
    }

    /// Demand, from the factor q0 that the bending resistance leaves.
    fn curvature_ductility(&self, behaviour_factor: f64, period: f64, corner_period: f64) -> Answer<f64> {
        let _ = (behaviour_factor, period, corner_period);
        Err(Refusal::not_covered("curvature ductility of concrete members"))
    }

    /// Greatest axial force of a dissipative steel member over its plastic resistance; none where the code sets none.
    fn dissipative_steel_axial_ratio(&self, member: DissipativeSteelMember) -> Answer<Option<f64>> {
        let _ = member;
        Err(Refusal::not_covered("axial force of dissipative steel members"))
    }

    fn dissipative_brace_slenderness(&self, bracing: SteelBracing, storeys: u32) -> Answer<BraceSlenderness> {
        let _ = (bracing, storeys);
        Err(Refusal::not_covered("slenderness of dissipative steel braces"))
    }

    fn dissipative_brace_tubes(&self) -> Answer<BraceTubes> {
        Err(Refusal::not_covered("tubes of dissipative steel braces"))
    }

    /// The highest class of the sections of dissipative steel members.
    fn dissipative_steel_class(&self, ductility: &ChoiceId, behaviour_factor: f64) -> Answer<u8> {
        let _ = (ductility, behaviour_factor);
        Err(Refusal::not_covered("sections of dissipative steel members"))
    }

    /// `capacity_ratio` is the plastic moment over the plastic shear, `end_moment_ratio` the smaller end moment over the greater.
    fn steel_link_limits(&self, length: f64, capacity_ratio: f64, end_moment_ratio: f64) -> Answer<SteelLinkLimits> {
        let _ = (length, capacity_ratio, end_moment_ratio);
        Err(Refusal::not_covered("links of eccentric bracings"))
    }

    /// Rotation asked of a link where the analysis gives `analysed` and the building reaches `ductility` times its displacements.
    fn steel_link_rotation_demand(&self, analysed: f64, ductility: f64) -> Answer<f64> {
        let _ = (analysed, ductility);
        Err(Refusal::not_covered("rotation of the links of eccentric bracings"))
    }

    /// How much more than its plastic resistance the frame and the joints around a dissipative steel part have to bear.
    fn dissipative_steel_overstrength(&self, yield_strength: f64) -> Answer<f64> {
        let _ = yield_strength;
        Err(Refusal::not_covered("overstrength of dissipative steel"))
    }

    /// Whether the analysis takes only the diagonals in tension.
    fn bracing_in_tension_alone(&self, bracing: SteelBracing) -> Answer<bool> {
        let _ = bracing;
        Err(Refusal::not_covered("diagonals that work in a bracing"))
    }

    /// The clause that keeps diagonals meeting on a column between its ends out of a structure that dissipates, if there is one.
    fn k_bracing_refused(&self) -> Answer<Option<Clause>> {
        Err(Refusal::not_covered("diagonals that meet on a column"))
    }

    /// Greatest difference, over their sum, between the areas on plan of the diagonals that a storey pulls in the two senses of a direction,
    /// where the code gives a number.
    fn brace_area_difference(&self) -> Answer<Option<f64>> {
        Err(Refusal::not_covered("diagonals of a storey in the two senses"))
    }

    /// Greatest over least overstrength of the diagonals of a building.
    fn dissipative_brace_spread(&self) -> Answer<f64> {
        Err(Refusal::not_covered("overstrength of the diagonals of a bracing"))
    }

    /// What a diagonal of a V keeps after buckling, over its plastic resistance, beside one that yields in tension. The code that gives
    /// it wants the beam checked so, and without its diagonals out of an earthquake.
    fn buckled_brace_share(&self) -> Answer<f64> {
        Err(Refusal::not_covered("beams of V bracings"))
    }

    /// Least net over gross area of a dissipative member in tension with bolted joints; `partial_factors` are those of yielding and of rupture.
    fn bolted_brace_net_area(&self, yield_strength: f64, ultimate_strength: f64, partial_factors: [f64; 2]) -> Answer<f64> {
        let _ = (yield_strength, ultimate_strength, partial_factors);
        Err(Refusal::not_covered("net area of dissipative steel members"))
    }

    /// What the plastic hinge of a beam or of a column is counted with; none where its section buckles first. `class` is that of the section,
    /// of a beam under its bending alone, when it is known.
    fn steel_hinge_modulus(&self, beam: bool, class: Option<u8>) -> Answer<Option<SteelHingeModulus>> {
        let _ = (beam, class);
        Err(Refusal::not_covered("moment of the hinges of steel members"))
    }

    /// Overstrength of a beam whose hinge has the moment `capacity`, between `still`, the moment of the vertical loads, and `shaken`, that
    /// of the earthquake; nothing or less where the vertical loads use the hinge up.
    fn steel_beam_overstrength(&self, capacity: f64, still: f64, shaken: f64) -> Answer<f64> {
        let _ = (capacity, still, shaken);
        Err(Refusal::not_covered("overstrength of the beams of steel frames"))
    }

    /// Greatest shear over the plastic resistance where the hinges of a steel frame form, and in its columns.
    fn dissipative_steel_shear_ratio(&self) -> Answer<f64> {
        Err(Refusal::not_covered("shear of dissipative steel frames"))
    }

    /// Without axial force.
    fn steel_link_resistance(&self, section: &SteelLinkSection) -> Answer<SteelLinkResistance> {
        let _ = section;
        Err(Refusal::not_covered("resistance of the links of eccentric bracings"))
    }

    /// Shares of the moment and of the shear of `steel_link_resistance` beside an axial force, given over its plastic resistance.
    fn steel_link_left_by_axial(&self, axial_ratio: f64) -> Answer<[f64; 2]> {
        let _ = axial_ratio;
        Err(Refusal::not_covered("resistance of the links of eccentric bracings"))
    }

    /// Greatest length of a link, if the code bounds it with this axial force; `axial_over_shear` is of the demands, `web_share` the area
    /// of the web over that of the section.
    fn steel_link_greatest_length(&self, axial_ratio: f64, axial_over_shear: f64, web_share: f64, capacity_ratio: f64) -> Answer<Option<f64>> {
        let _ = (axial_ratio, axial_over_shear, web_share, capacity_ratio);
        Err(Refusal::not_covered("length of the links of eccentric bracings"))
    }

    /// Of the resistance of a link over its demand, in its overstrength.
    fn steel_link_hardening(&self) -> Answer<f64> {
        Err(Refusal::not_covered("overstrength of the links of eccentric bracings"))
    }

    /// `short` and `long` say what the length makes of the link; neither is an intermediate one. `length_ratio` is the length over that of
    /// the plastic moment by the plastic shear.
    fn steel_link_stiffening(&self, section: &SteelLinkSection, short: bool, long: bool, length_ratio: f64) -> Answer<SteelLinkStiffening> {
        let _ = (section, short, long, length_ratio);
        Err(Refusal::not_covered("stiffeners of the links of eccentric bracings"))
    }

    /// The stiffeners between the ends of a link, where the code wants them; `rotation` is that asked of it, rad, where the analysis gives it.
    fn steel_link_middle_stiffening(
        &self,
        section: &SteelLinkSection,
        short: bool,
        long: bool,
        length_ratio: f64,
        rotation: Option<f64>,
    ) -> Answer<Option<SteelLinkMiddleStiffening>> {
        let _ = (section, short, long, length_ratio, rotation);
        Err(Refusal::not_covered("stiffeners of the links of eccentric bracings"))
    }

    fn steel_link_plates(&self, short: bool, long: bool) -> Answer<SteelLinkPlates> {
        let _ = (short, long);
        Err(Refusal::not_covered("local buckling of the links of eccentric bracings"))
    }

    /// The area that the plates on the web of a column add to the one in shear between the flanges of the beams.
    fn steel_panel_plates(&self, plates: &SteelPanelPlates) -> Answer<f64> {
        let _ = plates;
        Err(Refusal::not_covered("plates on the web panel of a steel joint"))
    }

    /// Whether a structure of steel is an inverted pendulum.
    fn steel_pendulum(&self, shape: &PendulumShape) -> Answer<bool> {
        let _ = shape;
        Err(Refusal::not_covered("inverted pendulums of steel"))
    }

    /// Greatest behaviour factor of an inverted pendulum of steel that is regular in elevation.
    fn steel_pendulum_behaviour(&self, ductility: &ChoiceId) -> Answer<f64> {
        let _ = ductility;
        Err(Refusal::not_covered("inverted pendulums of steel"))
    }

    fn steel_pendulum_limits(&self) -> Answer<PendulumLimits> {
        Err(Refusal::not_covered("inverted pendulums of steel"))
    }

    /// By how much the earthquake grows in the columns of an inverted pendulum of steel when their feet yield.
    fn steel_pendulum_growth(&self) -> Answer<f64> {
        Err(Refusal::not_covered("inverted pendulums of steel"))
    }

    /// Greatest over least overstrength of the links of a building.
    fn steel_link_spread(&self) -> Answer<f64> {
        Err(Refusal::not_covered("links of eccentric bracings"))
    }
}
