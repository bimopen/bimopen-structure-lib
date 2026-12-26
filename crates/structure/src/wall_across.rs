// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A masonry wall with a composite on its faces that an earthquake bends across its thickness.

use crate::frcm_wall::BareWall;
use crate::i18n::tr;
use crate::verification::{missing, value};
use crate::{AnalysisError, CompositeBand, EntityKind, Member, StrengthenedWall, StrengthenedWallCheck, VerificationValue, WallAcross, WallStress};
use bimopen_structure_norm_api::{CompositeKind, NormPlugin};

/// A level section of the wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AcrossSection {
    /// Height of the wall above it.
    pub above: f64,
    /// Of the whole wall.
    pub weight: f64,
    pub axial_compression: f64,
    /// Design shear strength without compression.
    pub cohesion: f64,
}

/// Demand over resistance.
pub(crate) struct AcrossRow {
    pub ratio: f64,
    pub formula: &'static str,
    pub values: Vec<VerificationValue>,
}

/// The composite that a section has on its face in tension.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Tie {
    pub modulus: f64,
    pub area: f64,
    pub strain: f64,
    /// Over the whole depth, not on the face.
    pub spread: bool,
}

impl Tie {
    pub(crate) fn force(&self) -> f64 {
        self.area * self.modulus * self.strain
    }
}

/// What a kind of composite brings to the wall.
pub(crate) trait Sheets {
    fn kind(&self) -> CompositeKind;
    /// εmu of the masonry, and the depth of its stress block over that of the neutral axis.
    fn block(&self) -> Result<[f64; 2], AnalysisError>;
    /// Design strength of the masonry along its joints.
    fn along_joints(&self, wall: &BareWall) -> Result<f64, AnalysisError>;
    fn has_upright(&self) -> bool;
    fn has_level(&self) -> bool;
    /// Distance from a floor at which the upright sheets are checked with the strain of their end; none where their strain follows it.
    fn anchorage(&self) -> Result<Option<f64>, AnalysisError>;
    /// The upright sheets of one face, in a section `to_end` from the nearer floor; none where nothing holds them.
    fn upright(&self, wall: &BareWall, to_end: f64) -> Result<Option<Tie>, AnalysisError>;
    /// The level sheets of one face in a strip at the top, `to_end` from the walls across, with the height of the strip.
    fn level(&self, wall: &BareWall, to_end: f64) -> Result<(Tie, f64), AnalysisError>;
    /// The band round the top, away from its ends.
    fn band(&self) -> Result<Tie, AnalysisError>;
    /// Force that the band holds at an end glued over this length.
    fn band_end(&self, beyond: f64) -> Result<f64, AnalysisError>;
    /// Resistance to bending, from those of the section without the composite and with it.
    fn resistance(&self, bare: &dyn Fn() -> Result<f64, AnalysisError>, strengthened: f64) -> Result<f64, AnalysisError>;
}

/// The section `at` the strain of its composite that a moment asks for, at most the greatest one; none when the masonry alone bears it.
pub(crate) fn strained_state(
    asked: f64,
    greatest: f64,
    at: &dyn Fn(f64) -> Result<StrengthenedWallCheck, AnalysisError>,
) -> Result<Option<StrengthenedWallCheck>, AnalysisError> {
    let [mut low, mut high] = [1.0e-9, greatest];
    if at(low)?.moment >= asked {
        return Ok(None);
    }
    if at(high)?.moment > asked {
        for _ in 0..60 {
            let middle = (low + high) / 2.0;
            if at(middle)?.moment < asked { low = middle } else { high = middle }
        }
    }
    at(high).map(Some)
}

/// At each end of what holds the wall at a height.
pub(crate) fn pull(turning: f64, height: f64) -> f64 {
    (turning / (2.0 * height)).max(0.0)
}

/// A wall under the forces that an earthquake pushes across it.
pub(crate) struct AcrossWall<'a> {
    pub member: &'a Member,
    pub data: &'a WallAcross,
    pub sheets: &'a dyn Sheets,
    pub norm: &'a dyn NormPlugin,
}

type Answers = Vec<Result<AcrossRow, AnalysisError>>;

pub(crate) fn row(formula: &'static str, demand: f64, resistance: f64, units: [&'static str; 2]) -> AcrossRow {
    let ratio = if demand <= 0.0 { 0.0 } else { demand / resistance };
    AcrossRow { ratio, formula, values: vec![value(units[0], demand), value(units[1], resistance)] }
}

pub(crate) const MOMENTS: [&str; 2] = ["Momento fuori piano [N·m]", "Momento resistente fuori piano [N·m]"];
pub(crate) const SHEARS: [&str; 2] = ["Taglio fuori piano [N]", "Taglio resistente fuori piano [N]"];
const PULLS: [&str; 2] = ["Trazione nella fascia [N]", "Trazione resistente della fascia [N]"];

impl AcrossWall<'_> {
    /// `compressed` is the shear that a compressed depth of the whole wall resists under its compression.
    pub(crate) fn answers(&self, wall: &BareWall, section: &AcrossSection, compressed: &dyn Fn(f64, f64) -> Result<f64, AnalysisError>) -> Answers {
        let data = self.data;
        if data.ratio == 0.0 {
            return vec![Err(missing(self.member, "rapporto tra carichi orizzontali e verticali"))];
        }
        let (foot, head) = (section.above >= wall.height * (1.0 - 1.0e-9), section.above <= wall.height * 1.0e-9);
        if data.held_at_top {
            if !self.sheets.has_upright() {
                return vec![];
            }
            if data.thrust != 0.0 && !(data.thrust > 0.0 && data.thrust_height > 0.0 && data.thrust_height < wall.height) {
                return vec![Err(missing(self.member, "spinta orizzontale sulla parete e sua altezza"))];
            }
            let sections = match self.between_floors(wall, section, [foot, head]) {
                Ok(sections) => sections,
                Err(error) => return vec![Err(error)],
            };
            let rows = |section| self.bent_upright(wall, &section, compressed).map_or_else(|error| vec![Err(error)], |rows| rows.map(Ok).into());
            return sections.into_iter().flat_map(rows).collect();
        }
        if !foot {
            return vec![];
        }
        let mut answers = self.overturned(wall, section);
        if self.sheets.has_level() {
            match self.bent_level(wall, section) {
                Ok(rows) => answers.extend(rows),
                Err(error) => answers.push(Err(error)),
            }
        }
        answers
    }

    /// At the ends of the wall the sections beside them that are not among those of the report: that of the thrust, and those where the sheets end.
    fn between_floors(&self, wall: &BareWall, section: &AcrossSection, [foot, head]: [bool; 2]) -> Result<Vec<AcrossSection>, AnalysisError> {
        if !foot && !head {
            return Ok(vec![*section]);
        }
        let anchorage = self.sheets.anchorage()?.filter(|anchorage| 2.0 * anchorage < wall.height);
        let thrust = (self.data.thrust > 0.0).then_some(self.data.thrust_height);
        let heights = if foot { [thrust, anchorage] } else { [None, anchorage.map(|anchorage| wall.height - anchorage)] };
        let there = |height: f64| {
            let above = wall.height - height;
            AcrossSection { above, axial_compression: section.axial_compression + section.weight * (above - section.above) / wall.height, ..*section }
        };
        Ok(heights.into_iter().flatten().map(there).collect())
    }

    /// A section as deep as the wall is thick, with an area of sheet on the face in tension.
    pub(crate) fn slice(&self, wall: &BareWall, [width, strength]: [f64; 2], sheet: Option<Tie>, axial: f64) -> Result<StrengthenedWallCheck, AnalysisError> {
        let Tie { modulus, area, strain, spread } = sheet.unwrap_or_default();
        let [ultimate_strain, share] = self.sheets.block()?;
        StrengthenedWall {
            depth: wall.thickness,
            width,
            stress: WallStress::Block { stress: self.norm.masonry_stress_block()? * strength, share },
            ultimate_strain,
            bands: sheet.iter().map(|_| CompositeBand { from: if spread { 0.0 } else { wall.thickness }, to: wall.thickness, area }).collect(),
            composite_modulus: modulus,
            composite_strain: strain,
        }
        .resistance(axial)
        .map_err(|_| AnalysisError::InvalidProperties { entity: EntityKind::Section, index: 0 })
    }

    /// Between two floors that hold it, with the hinge in this section.
    fn bent_upright(
        &self,
        wall: &BareWall,
        section: &AcrossSection,
        compressed: &dyn Fn(f64, f64) -> Result<f64, AnalysisError>,
    ) -> Result<[AcrossRow; 2], AnalysisError> {
        let (ratio, height, above) = (self.data.ratio, wall.height, section.above);
        let upper = section.weight * above / height;
        let lower = section.weight - upper;
        let axial = section.axial_compression.max(0.0);
        let pushes = ratio * ((height - above) * lower + upper * (2.0 * height - above));
        let (thrust, over) = (self.data.thrust, height - self.data.thrust_height);
        let held = (pushes + 2.0 * thrust * self.data.thrust_height - wall.thickness * (axial + lower)) / (2.0 * height);
        let beside = above - over;
        let moment = held * above - ratio * upper * above / 2.0 - thrust * beside.max(0.0);
        // The thrust is within the shear under its height, and at it the shear jumps.
        let within = |there: bool| if there { (held - ratio * upper - thrust).abs() } else { (held - ratio * upper).abs() };
        let sliding = if beside.abs() <= 1.0e-9 * height { within(false).max(within(true)) } else { within(beside > 0.0) };
        let sheet = self.sheets.upright(wall, above.min(height - above))?;
        let whole = [wall.length, wall.design_strength];
        let state = self.slice(wall, whole, sheet, axial)?;
        let bare = || Ok(self.slice(wall, whole, None, axial)?.moment);
        let shear = compressed(state.neutral_axis.min(wall.thickness), state.compression)?;
        Ok([
            row(tr("Parete rinforzata: flessione fuori piano tra i solai"), moment, self.sheets.resistance(&bare, state.moment)?, MOMENTS),
            row(tr("Parete rinforzata: taglio fuori piano tra i solai"), sliding, shear, SHEARS),
        ])
    }

    /// About the outer edge of its foot, what turns a wall that nothing holds at its top, and what its loads oppose.
    pub(crate) fn turned(&self, wall: &BareWall, section: &AcrossSection) -> [f64; 2] {
        let top = (section.axial_compression - section.weight).max(0.0);
        [self.data.ratio * (section.weight / 2.0 + top) * wall.height, (section.weight + top) * wall.thickness / 2.0]
    }

    /// About the outer edge of its foot, with the band that ties its top to the walls across.
    fn overturned(&self, wall: &BareWall, section: &AcrossSection) -> Answers {
        let data = self.data;
        if data.band.layers == 0 || !(data.band_height > 0.0 && data.band_height <= wall.height) {
            return vec![Err(missing(self.member, "fascia in sommità della parete e sua altezza"))];
        }
        let [turning, standing] = self.turned(wall, section);
        let pull = pull(turning - standing, data.band_height);
        let torn = match self.sheets.band() {
            Ok(tie) => Ok(row(tr("Parete rinforzata: ribaltamento, trazione della fascia"), pull, tie.force(), PULLS)),
            Err(error) => return vec![Err(error)],
        };
        let rounded = self.rounded(data.band_radius);
        if data.ring {
            return vec![torn, rounded];
        }
        if data.band_beyond == 0.0 || data.walls_thickness == 0.0 {
            return vec![torn, rounded, Err(missing(self.member, "lunghezza della fascia sui muri ortogonali e loro spessore"))];
        }
        let glue = self.sheets.band_end(data.band_beyond);
        let glue = glue.map(|force| row(tr("Parete rinforzata: ribaltamento, distacco della fascia"), pull, force, PULLS));
        // The part of each wall across under the plane from the foot to the end of the band.
        let deep = data.band_beyond * wall.height / data.band_height;
        let wedge = section.weight / (wall.length * wall.thickness * wall.height) * data.walls_thickness * deep * wall.height / 2.0;
        let turned = turning + 2.0 * data.ratio * wedge * wall.height * 2.0 / 3.0;
        let kept = standing + 2.0 * wedge * (wall.thickness + deep / 3.0);
        vec![torn, rounded, glue, Ok(row(tr("Parete rinforzata: ribaltamento con il cuneo dei muri ortogonali"), turned, kept, MOMENTS))]
    }

    /// The corners that the band turns round.
    fn rounded(&self, radius: f64) -> Result<AcrossRow, AnalysisError> {
        if radius <= 0.0 {
            return Err(missing(self.member, "raggio di arrotondamento degli spigoli sotto la fascia"));
        }
        let least = self.norm.composite_corner_radius(self.sheets.kind())?;
        let units = ["Raggio minimo [m]", "Raggio [m]"];
        Ok(row(tr("Parete rinforzata: raggio degli spigoli sotto la fascia"), least, radius, units))
    }

    /// The strip at a free top, between the walls across.
    fn bent_level(&self, wall: &BareWall, section: &AcrossSection) -> Result<[Result<AcrossRow, AnalysisError>; 3], AnalysisError> {
        let data = self.data;
        let span = data.between_walls;
        if span == 0.0 {
            return Err(missing(self.member, "distanza tra i muri ortogonali"));
        }
        let (sheet, height) = self.sheets.level(wall, span / 2.0)?;
        let load = data.ratio * section.weight / (wall.length * wall.height) * height;
        let strip = [height, self.sheets.along_joints(wall)?];
        let state = self.slice(wall, strip, Some(sheet), 0.0)?;
        // Without compression the bare strip has no moment.
        let bare = || Ok(0.0);
        let shear = state.neutral_axis.min(wall.thickness) * height * section.cohesion;
        let pull = load * span / 2.0;
        let resistance = data.junction_resistance;
        let units = ["Trazione nel muro ortogonale [N]", "Trazione resistente del muro ortogonale [N]"];
        let pulled = if resistance > 0.0 {
            Ok(row(tr("Parete rinforzata: muri ortogonali tirati dalla fascia di sommità"), pull, resistance, units))
        } else {
            Err(missing(self.member, "resistenza dei muri ortogonali tirati dal pannello"))
        };
        Ok([
            Ok(row(
                tr("Parete rinforzata: flessione della fascia di sommità tra i muri ortogonali"),
                load * span * span / 8.0,
                self.sheets.resistance(&bare, state.moment)?,
                MOMENTS,
            )),
            Ok(row(tr("Parete rinforzata: taglio della fascia di sommità ai muri ortogonali"), pull, shear, SHEARS)),
            pulled,
        ])
    }
}
