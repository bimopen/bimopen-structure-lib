// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Reinforcement limits and bar detailing of concrete beams, columns and walls, NTC 2018 §4.1.6 and §7.4.6.
//!
//! The seismic rules hold for dissipative structures only (§7.4.6): without [`RcSeismicZone`] the member follows §4.1.6 alone.

use bimopen_structure_norm_api::{
    Answer, ChoiceId, Clause, MasonryWallBars, RcAnchorage, RcAnchoredBar, RcBarPlace, RcBars, RcBeamDetailingInput, RcColumnDetailingInput, RcDetailCheck,
    RcDetailRule, RcStartingBars, RcStirrupLayout, RcStirrups, RcWallDetailingInput, Refusal, Ruled,
};

/// Rounding of a diameter, relative.
const ROUNDING: f64 = 1.0e-9;

/// Hooks at 135° with a straight end of ten diameters, NTC 2018 §7.4.6.2.2; the first stirrup, §7.4.6.2.1.
/// A choice of the module, not under §4.1.6.1.2 and §7.4.6.2: 12 mm in the columns, 6 mm for the stirrups, 8 mm in the joints of class A.
pub const STARTING_BARS: RcStartingBars =
    RcStartingBars { beam_bar: 0.012, column_bar: 0.014, least_bars: 2, stirrup: 0.008, stirrup_legs: 2, spacing_steps: [0.05, 0.025] };
pub const STIRRUPS: RcStirrupLayout = RcStirrupLayout { hook_diameters: 10.0, first: 0.05 };

/// CD"A" and CD"B", NTC 2018 §7.2.2.
#[derive(Clone, Copy)]
pub enum Ductility {
    High,
    Medium,
}

impl Ductility {
    pub fn of(id: &ChoiceId) -> Answer<Self> {
        [("High", Self::High), ("Medium", Self::Medium)]
            .into_iter()
            .find(|(name, _)| *id == ChoiceId::from(*name))
            .map(|(_, class)| class)
            .ok_or_else(|| Refusal::invalid(format!("ductility class {id}")))
    }
}

/// Clause and formula the limit comes from, in signs alone: the report shows it in every language. `|` parts the cases of
/// the class or of the zone; s0 is the distance of the first stirrup, it that between tied bars.
fn source(rule: RcDetailRule) -> &'static str {
    match rule {
        RcDetailRule::BeamTensionMinimum => "NTC 2018 §4.1.6.1.1 [4.1.45]: As ≥ max(0.26 fctm/fyk; 0.0013)·bt·d",
        RcDetailRule::BeamTensionMaximum | RcDetailRule::BeamCompressionMaximum => "NTC 2018 §4.1.6.1.1: As ≤ 0.04 Ac",
        RcDetailRule::BeamStirrupArea => "NTC 2018 §4.1.6.1.1: Ast ≥ 1.5 b mm²/m",
        RcDetailRule::BeamStirrupSpacing => "NTC 2018 §4.1.6.1.1: s ≤ min(1/3 m; 0.8 d)",
        RcDetailRule::BeamCompressedBarTies => "NTC 2018 §4.1.6.1.1: s ≤ 15 Φ",
        RcDetailRule::ColumnBarDiameter => "NTC 2018 §4.1.6.1.2: Φ ≥ 12 mm",
        RcDetailRule::ColumnBarSpacing => "NTC 2018 §4.1.6.1.2: i ≤ 300 mm",
        RcDetailRule::ColumnMinimum => "NTC 2018 §4.1.6.1.2 [4.1.46]: As ≥ max(0.10 NEd/fyd; 0.003 Ac)",
        RcDetailRule::ColumnMaximum => "NTC 2018 §4.1.6.1.2: As ≤ 0.04 Ac",
        RcDetailRule::ColumnStirrupSpacing => "NTC 2018 §4.1.6.1.2: s ≤ min(12 Φmin; 250 mm)",
        RcDetailRule::ColumnStirrupDiameter => "NTC 2018 §4.1.6.1.2: Φst ≥ max(6 mm; Φmax/4)",
        RcDetailRule::SeismicBeamWidth => "NTC 2018 §7.4.6.1.1: b ≥ 20 cm",
        RcDetailRule::SeismicBeamWidthRatio => "NTC 2018 §7.4.6.1.1: b/h ≥ 0.25",
        RcDetailRule::SeismicBeamTopBars | RcDetailRule::SeismicBeamBottomBars => "NTC 2018 §7.4.6.2.1: n(Φ ≥ 14 mm) ≥ 2",
        RcDetailRule::SeismicBeamTensionMinimum => "NTC 2018 §7.4.6.2.1 [7.4.26]: ρ ≥ 1.4/fyk",
        RcDetailRule::SeismicBeamTensionMaximum => "NTC 2018 §7.4.6.2.1 [7.4.26]: ρ ≤ ρcomp + 3.5/fyk",
        RcDetailRule::SeismicBeamCompressionMinimum => "NTC 2018 §7.4.6.2.1: ρcomp ≥ 0.25|0.5 ρ",
        RcDetailRule::SeismicBeamStirrupSpacing => "NTC 2018 §7.4.6.2.1: s ≤ min(d/4; 175|225 mm; 6|8 Φmin; 24 Φst)",
        RcDetailRule::SeismicBeamStirrupDiameter => "NTC 2018 §7.4.6.2.1: Φst ≥ 6 mm",
        RcDetailRule::SeismicBeamFirstStirrup => "NTC 2018 §7.4.6.2.1: s0 ≤ 5 cm",
        RcDetailRule::SeismicFlatBeamWidth => "NTC 2018 §7.4.6.1.1: b ≤ min(bc + h; 2 bc)",
        RcDetailRule::SeismicBeamJointBars => "NTC 2018 §7.4.6.2.1 [7.4.27]: Φ ≤ αbL·hc",
        RcDetailRule::SeismicColumnSide => "NTC 2018 §7.4.6.1.2: bmin ≥ 25 cm",
        RcDetailRule::SeismicColumnBarSpacing => "NTC 2018 §7.4.6.2.2: i ≤ 25 cm",
        RcDetailRule::SeismicColumnMinimum | RcDetailRule::SeismicColumnMaximum => "NTC 2018 §7.4.6.2.2 [7.4.28]: 1% ≤ ρ ≤ 4%",
        RcDetailRule::SeismicColumnTiedBarSpacing => "NTC 2018 §7.4.6.2.2: it ≤ 15|20 cm",
        RcDetailRule::SeismicColumnStirrupDiameter => "NTC 2018 §7.4.6.2.2: Φst ≥ max(6 mm; 0.4 Φmax √(fyd,l/fyd,st))",
        RcDetailRule::SeismicColumnStirrupSpacing => "NTC 2018 §7.4.6.2.2: s ≤ min(bmin/3|bmin/2; 125|175 mm; 6|8 Φmin)",
        RcDetailRule::SeismicColumnConfinement => "NTC 2018 §7.4.6.2.2 [7.4.30]: ωwd ≥ 0.08|0.12",
        RcDetailRule::SeismicColumnDuctility => "NTC 2018 §7.4.6.2.2 [7.4.29]: α ωwd ≥ 30 μφ νd εsy,d bc/b0 − 0.035",
        RcDetailRule::SeismicWallThickness => "NTC 2018 §7.4.6.1.4: bw ≥ max(15|20 cm; hs/20)",
        RcDetailRule::SeismicWallVerticalMinimum => "NTC 2018 §7.4.6.2.4: ρv ≥ 0.2%; 0.5% where εc > 0.2%",
        RcDetailRule::SeismicWallHorizontalMinimum => "NTC 2018 §7.4.6.2.4: ρh ≥ 0.2%",
        RcDetailRule::SeismicWallBarDiameter => "NTC 2018 §7.4.6.2.4: Φ ≤ bw/10",
        RcDetailRule::SeismicWallBarSpacing => "NTC 2018 §7.4.6.2.4: s ≤ 30 cm",
        RcDetailRule::SeismicWallFaces => "NTC 2018 §7.4.6.2.4: n ≥ 2",
        RcDetailRule::SeismicWallTies => "NTC 2018 §7.4.6.2.4: n ≥ 9/m²",
        RcDetailRule::SeismicWallDuctility => "NTC 2018 §7.4.6.2.4 [7.4.32]: α ωwd ≥ 30 μφ (νd + ωv) εsy,d bc/b0 − 0.035",
        RcDetailRule::ConcreteJacketThickness => "Circolare 7/2019 §C8.7.4.2.1: t ≥ c + Φst + Φl",
        RcDetailRule::MasonryHorizontalMinimum => "NTC 2018 §4.5.7, §7.8.6.2: ρh ≥ 0.04%",
        RcDetailRule::MasonryHorizontalMaximum => "NTC 2018 §4.5.7, §7.8.6.2: ρh ≤ 0.5%",
        RcDetailRule::MasonryHorizontalSpacing => "NTC 2018 §4.5.7: s ≤ 60 cm",
        RcDetailRule::MasonryVerticalMinimum => "NTC 2018 §4.5.7: ρv ≥ 0.05%",
        RcDetailRule::MasonryVerticalMaximum => "NTC 2018 §4.5.7: ρv ≤ 1.0%",
        RcDetailRule::MasonryVerticalSpacing => "NTC 2018 §4.5.7: i ≤ 4 m",
        RcDetailRule::MasonryEdgeBars => "NTC 2018 §4.5.7: As ≥ 2 cm²",
    }
}

pub fn jacket_thickness(thickness: f64, reach: f64) -> RcDetailCheck {
    at_least(RcDetailRule::ConcreteJacketThickness, thickness, reach)
}

/// Least share of horizontal bars, of the vertical section of the wall.
pub const MASONRY_HORIZONTAL_BARS: f64 = 0.0004;

/// §4.5.7, that §7.8.6.2 asks for too.
pub fn masonry_wall_checks(bars: &MasonryWallBars) -> Vec<RcDetailCheck> {
    use RcDetailRule as Rule;
    let horizontal = if bars.shear_spacing > 0.0 { bars.shear_area / (bars.shear_spacing * bars.thickness) } else { 0.0 };
    let vertical = 2.0 * bars.edge_area / (bars.length * bars.thickness);
    vec![
        at_least(Rule::MasonryHorizontalMinimum, horizontal, MASONRY_HORIZONTAL_BARS),
        at_most(Rule::MasonryHorizontalMaximum, horizontal, 0.005),
        at_most(Rule::MasonryHorizontalSpacing, if horizontal > 0.0 { bars.shear_spacing } else { f64::INFINITY }, 0.60),
        at_least(Rule::MasonryVerticalMinimum, vertical, 0.0005),
        at_most(Rule::MasonryVerticalMaximum, vertical, 0.01),
        at_most(Rule::MasonryVerticalSpacing, bars.length - 2.0 * bars.edge_distance, 4.0),
        at_least(Rule::MasonryEdgeBars, bars.edge_area, 2.0e-4),
    ]
}

fn at_least(rule: RcDetailRule, provided: f64, limit: f64) -> RcDetailCheck {
    RcDetailCheck::at_least(rule, Clause::new(source(rule)), provided, limit)
}

fn at_most(rule: RcDetailRule, provided: f64, limit: f64) -> RcDetailCheck {
    RcDetailCheck::at_most(rule, Clause::new(source(rule)), provided, limit)
}

/// A spacing limit; no stirrups at all is a failure, not a spacing of zero.
fn spacing_at_most(rule: RcDetailRule, stirrups: &RcStirrups, limit: f64) -> RcDetailCheck {
    at_most(rule, if stirrups.present() { stirrups.spacing } else { f64::INFINITY }, limit)
}

fn by_class(class: Ductility, high: f64, medium: f64) -> f64 {
    match class {
        Ductility::High => high,
        Ductility::Medium => medium,
    }
}

fn total_area(groups: &[RcBars]) -> f64 {
    groups.iter().map(RcBars::area).sum()
}

fn diameters(groups: &[RcBars]) -> impl Iterator<Item = f64> + '_ {
    groups.iter().filter(|group| group.count > 0).map(|group| group.diameter)
}

/// NTC 2018 [4.1.45]: least area of the bars in tension of a beam.
pub fn least_beam_bars(concrete_tensile_strength: f64, steel_yield_strength: f64, tension_width: f64, effective_depth: f64) -> f64 {
    (0.26 * concrete_tensile_strength / steel_yield_strength).max(0.0013) * tension_width * effective_depth
}

/// NTC 2018 [4.1.46]: least longitudinal area of a column; tension asks for no more than 0.003 Ac.
pub fn least_column_bars(axial_compression: f64, steel_design_strength: f64, concrete_area: f64) -> f64 {
    (0.10 * axial_compression / steel_design_strength).max(0.003 * concrete_area)
}

/// NTC 2018 §4.1.6.1.1.
fn beam_stirrup_spacing(effective_depth: f64) -> f64 {
    (1.0_f64 / 3.0).min(0.8 * effective_depth)
}

/// Least area of the stirrups of a beam for each metre: 1.5·b mm²/m with b in millimetres, NTC 2018 §4.1.6.1.1.
fn beam_stirrup_area(width: f64) -> f64 {
    0.0015 * width
}

/// Greatest spacing of stirrups of `area` in a beam.
pub fn beam_stirrups(width: f64, effective_depth: f64, area: f64) -> f64 {
    beam_stirrup_spacing(effective_depth).min(area / beam_stirrup_area(width))
}

/// NTC 2018 §4.1.6.1.2.
pub fn column_stirrups(least_bar: f64) -> f64 {
    (12.0 * least_bar).min(0.250)
}

/// The rules due for this beam that its data do not allow to check.
pub fn beam_missing(input: &RcBeamDetailingInput) -> Vec<RcDetailRule> {
    let Some(seismic) = &input.seismic else {
        return Vec::new();
    };
    let missing = |absent: bool, rule| absent.then_some(rule);
    [
        missing(input.flat && input.joint.is_none(), RcDetailRule::SeismicFlatBeamWidth),
        missing(seismic.dissipative_zone && input.joint.is_none(), RcDetailRule::SeismicBeamJointBars),
        missing(seismic.dissipative_zone && input.first_stirrup.is_none(), RcDetailRule::SeismicBeamFirstStirrup),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The rules of [`beam_missing`] are left out of the result.
pub fn beam(input: &RcBeamDetailingInput) -> Answer<Vec<RcDetailCheck>> {
    use RcDetailRule as Rule;
    let (tension, compression) = if input.top_in_tension { (&input.top, &input.bottom) } else { (&input.bottom, &input.top) };
    let (tension_area, compression_area) = (total_area(tension), total_area(compression));
    let minimum = least_beam_bars(input.concrete_tensile_strength, input.steel_yield_strength, input.tension_width, input.effective_depth);
    let stirrups = &input.stirrups;
    let mut checks = vec![
        at_least(Rule::BeamTensionMinimum, tension_area, minimum),
        at_most(Rule::BeamTensionMaximum, tension_area, 0.04 * input.concrete_area),
        at_most(Rule::BeamCompressionMaximum, compression_area, 0.04 * input.concrete_area),
        at_least(Rule::BeamStirrupArea, if stirrups.present() { stirrups.area / stirrups.spacing } else { 0.0 }, beam_stirrup_area(input.width)),
        spacing_at_most(Rule::BeamStirrupSpacing, stirrups, beam_stirrup_spacing(input.effective_depth)),
    ];
    if let Some(least) = diameters(compression).min_by(f64::total_cmp)
        && input.compression_bars_counted
    {
        checks.push(spacing_at_most(Rule::BeamCompressedBarTies, stirrups, 15.0 * least));
    }
    let Some(seismic) = &input.seismic else {
        return Ok(checks);
    };
    let class = Ductility::of(&seismic.ductility_class)?;
    let thick = |groups: &[RcBars]| groups.iter().filter(|group| group.diameter >= 0.014 * (1.0 - ROUNDING)).map(|group| f64::from(group.count)).sum::<f64>();
    let gross = input.width * input.height;
    let (tension_ratio, compression_ratio) = (tension_area / gross, compression_area / gross);
    let yield_mpa = input.steel_yield_strength / 1.0e6;
    checks.extend([
        at_least(Rule::SeismicBeamWidth, input.width, 0.20),
        at_least(Rule::SeismicBeamWidthRatio, input.width / input.height, 0.25),
        at_least(Rule::SeismicBeamTopBars, thick(&input.top), 2.0),
        at_least(Rule::SeismicBeamBottomBars, thick(&input.bottom), 2.0),
        at_least(Rule::SeismicBeamTensionMinimum, tension_ratio, 1.4 / yield_mpa),
        at_most(Rule::SeismicBeamTensionMaximum, tension_ratio, compression_ratio + 3.5 / yield_mpa),
        at_least(Rule::SeismicBeamCompressionMinimum, compression_ratio, if seismic.dissipative_zone { 0.5 } else { 0.25 } * tension_ratio),
    ]);
    if let Some(joint) = input.joint.filter(|_| input.flat) {
        checks.push(at_most(Rule::SeismicFlatBeamWidth, input.width, (joint.column_width + input.height).min(2.0 * joint.column_width)));
    }
    if seismic.dissipative_zone {
        let least = diameters(&input.top).chain(diameters(&input.bottom)).fold(f64::INFINITY, f64::min);
        let limit = beam_zone_stirrups(input.effective_depth, least, stirrups.diameter, class);
        checks.push(spacing_at_most(Rule::SeismicBeamStirrupSpacing, stirrups, limit));
        checks.push(at_least(Rule::SeismicBeamStirrupDiameter, stirrups.diameter, 0.006));
        checks.extend(input.first_stirrup.map(|distance| at_most(Rule::SeismicBeamFirstStirrup, distance, STIRRUPS.first)));
        checks.extend(input.joint.map(|joint| {
            let limit = joint_beam_bar_diameter(
                joint.column_depth,
                input.concrete_tensile_strength,
                input.steel_design_strength,
                joint.normalized_axial,
                joint.interior.then_some(if tension_ratio > 0.0 { compression_ratio / tension_ratio } else { f64::INFINITY }),
                class,
            );
            at_most(Rule::SeismicBeamJointBars, diameters(&input.top).chain(diameters(&input.bottom)).fold(0.0, f64::max), limit)
        }));
    }
    Ok(checks)
}

/// Columns, and the boundary elements of dissipative walls, for which §7.4.6.2.4 asks the same of both reinforcements.
/// The rules of [`column_missing`] are left out of the result.
pub fn column(input: &RcColumnDetailingInput) -> Answer<Vec<RcDetailCheck>> {
    use RcDetailRule as Rule;
    let area = total_area(&input.bars);
    let least = diameters(&input.bars).min_by(f64::total_cmp).unwrap_or(0.0);
    let greatest = diameters(&input.bars).fold(0.0, f64::max);
    let stirrups = &input.stirrups;
    let mut checks = vec![
        at_least(Rule::ColumnBarDiameter, least, 0.012),
        at_most(Rule::ColumnBarSpacing, input.bar_spacing, 0.300),
        at_least(Rule::ColumnMinimum, area, least_column_bars(input.axial_compression, input.longitudinal_design_strength, input.concrete_area)),
        at_most(Rule::ColumnMaximum, area, 0.04 * input.concrete_area),
        spacing_at_most(Rule::ColumnStirrupSpacing, stirrups, column_stirrups(least)),
        at_least(Rule::ColumnStirrupDiameter, stirrups.diameter, (greatest / 4.0).max(0.006)),
    ];
    let Some(seismic) = &input.seismic else {
        return Ok(checks);
    };
    let class = Ductility::of(&seismic.ductility_class)?;
    let ratio = area / input.concrete_area;
    checks.extend([
        at_least(Rule::SeismicColumnSide, input.least_side, 0.25),
        at_most(Rule::SeismicColumnBarSpacing, input.bar_spacing, 0.25),
        at_least(Rule::SeismicColumnMinimum, ratio, 0.01),
        at_most(Rule::SeismicColumnMaximum, ratio, 0.04),
    ]);
    if seismic.dissipative_zone {
        let diameter = by_class(class, 0.4 * greatest * (input.longitudinal_design_strength / input.stirrup_design_strength).sqrt(), 0.0).max(0.006);
        let spacing = column_zone_stirrups(input.least_side, least, class);
        checks.push(at_least(Rule::SeismicColumnStirrupDiameter, stirrups.diameter, diameter));
        checks.push(spacing_at_most(Rule::SeismicColumnStirrupSpacing, stirrups, spacing));
        checks.extend(input.tied_bar_spacing.map(|spacing| at_most(Rule::SeismicColumnTiedBarSpacing, spacing, by_class(class, 0.15, 0.20))));
        if let Some(ratio) = input.confinement_ratio.filter(|_| input.primary) {
            let limit = if input.base_zone { least_confinement(class) } else { 0.08 };
            checks.push(at_least(Rule::SeismicColumnConfinement, ratio, limit));
        }
    }
    Ok(checks)
}

/// The rules due for this column that its data do not allow to check.
pub fn column_missing(input: &RcColumnDetailingInput) -> Vec<RcDetailRule> {
    if !input.seismic.as_ref().is_some_and(|seismic| seismic.dissipative_zone) {
        return Vec::new();
    }
    let missing = |absent: bool, rule| absent.then_some(rule);
    [
        missing(input.tied_bar_spacing.is_none(), RcDetailRule::SeismicColumnTiedBarSpacing),
        missing(input.primary && input.confinement_ratio.is_none(), RcDetailRule::SeismicColumnConfinement),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Walls of dissipative structures (§7.4.6.1.4 and §7.4.6.2.4). NTC 2018 §4.1.6 has no rule of its own for other walls.
pub fn wall(input: &RcWallDetailingInput) -> Vec<RcDetailCheck> {
    use RcDetailRule as Rule;
    let ratio = |diameter: f64, spacing: f64| RcBars { count: input.faces, diameter }.area() / (spacing * input.thickness);
    let thickness = if input.inclined_coupling_bars { 0.20_f64 } else { 0.15 }.max(input.storey_clear_height / 20.0);
    vec![
        at_least(Rule::SeismicWallThickness, input.thickness, thickness),
        at_least(
            Rule::SeismicWallVerticalMinimum,
            ratio(input.vertical_diameter, input.vertical_spacing),
            if input.compressed_beyond_two_per_mille { 0.005 } else { 0.002 },
        ),
        at_least(Rule::SeismicWallHorizontalMinimum, ratio(input.horizontal_diameter, input.horizontal_spacing), 0.002),
        at_most(Rule::SeismicWallBarDiameter, input.vertical_diameter.max(input.horizontal_diameter), input.thickness / 10.0),
        at_most(Rule::SeismicWallBarSpacing, input.vertical_spacing.max(input.horizontal_spacing), 0.30),
        at_least(Rule::SeismicWallFaces, f64::from(input.faces), 2.0),
        at_least(Rule::SeismicWallTies, input.ties_per_square_metre, 9.0),
    ]
}

/// Greatest stirrup spacing in the dissipative zones of a beam, NTC 2018 §7.4.6.2.1.
pub fn beam_zone_stirrups(effective_depth: f64, least_bar: f64, stirrup_diameter: f64, class: Ductility) -> f64 {
    (effective_depth / 4.0).min(by_class(class, 0.175, 0.225)).min(by_class(class, 6.0, 8.0) * least_bar).min(24.0 * stirrup_diameter)
}

/// Greatest stirrup spacing in the dissipative zones of a column, NTC 2018 §7.4.6.2.2.
pub fn column_zone_stirrups(least_side: f64, least_bar: f64, class: Ductility) -> f64 {
    (least_side / by_class(class, 3.0, 2.0)).min(by_class(class, 0.125, 0.175)).min(by_class(class, 6.0, 8.0) * least_bar)
}

/// Dissipative length of a beam from the face of the joint, NTC 2018 §7.4.6.1.1.
pub fn beam_zone(height: f64, class: Ductility) -> f64 {
    by_class(class, 1.5, 1.0) * height
}

/// Dissipative length at each end of a column, NTC 2018 §7.4.6.1.2: the whole of a column shorter than three depths.
pub fn column_zone(depth: f64, clear_height: f64) -> f64 {
    if clear_height < 3.0 * depth { clear_height } else { depth.max(clear_height / 6.0).max(0.45) }
}

/// Greatest diameter of the beam bars through or into a joint, NTC 2018 [7.4.27]: αbL times the column depth.
/// `compression_ratio` is ρcomp/ρ at an interior joint, None at an exterior one.
fn joint_beam_bar_diameter(
    column_depth: f64,
    concrete_tensile_strength: f64,
    steel_design_strength: f64,
    normalized_axial: f64,
    compression_ratio: Option<f64>,
    class: Ductility,
) -> f64 {
    let base = 7.5 * concrete_tensile_strength / (by_class(class, 1.2, 1.0) * steel_design_strength) * (1.0 + 0.8 * normalized_axial);
    column_depth * base / compression_ratio.map_or(1.0, |ratio| 1.0 + 0.75 * by_class(class, 1.0, 2.0 / 3.0) * ratio)
}

/// Least α·ωwd: [7.4.29] with νd for a column, [7.4.32] with νd + ωv for the edges of a wall; `width_ratio` is bc/b0.
pub fn confinement(wall: bool, curvature_demand: f64, normalized_axial: f64, yield_strain: f64, width_ratio: f64) -> Ruled<f64> {
    let rule = if wall { RcDetailRule::SeismicWallDuctility } else { RcDetailRule::SeismicColumnDuctility };
    Ruled::new(30.0 * curvature_demand * normalized_axial * yield_strain * width_ratio - 0.035, source(rule))
}

/// Least ωwd at the base of the building, NTC 2018 §7.4.6.2.2, that §7.4.6.2.4 recalls for the edges of walls.
pub fn least_confinement(class: Ductility) -> f64 {
    by_class(class, 0.12, 0.08)
}

/// EN 1992-1-1 §8.4.2(2) and fig. 8.2, for the η1 of NTC 2018 §4.1.2.1.1.4: poor in the upper half of the members up to 60 cm deep,
/// in the upper 30 cm of the deeper ones; good within 25 cm of depth and in the bars that rise by 30° or more.
pub fn well_bonded(place: &RcBarPlace) -> bool {
    let upper = if place.height <= 0.60 { place.from_top < place.height / 2.0 } else { place.from_top <= 0.30 };
    place.slope >= 0.5 || place.height <= 0.25 || !upper
}

/// EN 1992-1-1 §8.4, as NTC 2018 §4.1.6.1.4 refers to it: fbd = 2.25·η1·η2·fctd with fctd = 0.7·fctm/γc; lb,rqd = (φ/4)·fyd/fbd;
/// lbd = lb,rqd ≥ lb,min = max(0.3·lb,rqd, 10φ, 100 mm) with α2…α5 = 1; through a bend α1 = 0.7 (the cover around the bend is
/// taken as more than 3φ) with a straight end of 5φ. Laps (§8.7.3): l0 = 1.5·lb,rqd ≥ max(0.45·lb,rqd, 15φ, 200 mm).
pub fn anchorage(bar: &RcAnchoredBar) -> RcAnchorage {
    let diameter = bar.diameter;
    let eta1 = if bar.well_bonded { 1.0 } else { 0.7 };
    let eta2 = if diameter <= 0.032 { 1.0 } else { (132.0 - diameter * 1000.0) / 100.0 };
    let bond_stress = 2.25 * eta1 * eta2 * 0.7 * bar.concrete_mean_tensile_strength / bar.concrete_safety_factor;
    let basic = diameter / 4.0 * bar.steel_design_strength / bond_stress;
    let minimum = (0.3 * basic).max(10.0 * diameter).max(0.100);
    RcAnchorage {
        bond_stress,
        basic,
        straight: basic.max(minimum),
        bent: (0.7 * basic).max(minimum),
        bend_end: 5.0 * diameter,
        lap: (1.5 * basic).max((0.45 * basic).max(15.0 * diameter).max(0.200)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() <= 1.0e-4 * expected.abs(), "{actual} instead of {expected}");
    }

    #[test]
    fn bars_are_poorly_bonded_in_the_upper_part_of_the_pour() {
        let poor = |height, from_top, slope| !well_bonded(&RcBarPlace { height, from_top, slope });
        assert!(!poor(0.25, 0.03, 0.0) && poor(0.26, 0.03, 0.0));
        assert!(poor(0.60, 0.29, 0.0) && !poor(0.60, 0.30, 0.0));
        assert!(poor(0.80, 0.30, 0.0) && !poor(0.80, 0.31, 0.0));
        assert!(!poor(0.80, 0.03, 0.5) && poor(0.80, 0.03, 0.49));
    }

    #[test]
    fn beam_bars_through_a_joint() {
        // fctm 2.56, fyd 391.3: 7.5·2.56/391.3 = 0.0490672. νd 0.2: ·1.16 = 0.0569179.
        // CD"B" outside: 400·0.0569179 = 22.767 mm; inside with ρcomp/ρ = 0.5: /(1 + 0.75·2/3·0.5 = 1.25) = 18.214 mm.
        let limit = |ratio, class| joint_beam_bar_diameter(0.40, 2.56e6, 391.3e6, 0.2, ratio, class);
        close(limit(None, Ductility::Medium), 0.022_767);
        close(limit(Some(0.5), Ductility::Medium), 0.018_214);
        // CD"A" inside: 22.767/1.2/(1 + 0.75·0.5 = 1.375) = 13.798 mm.
        close(limit(Some(0.5), Ductility::High), 0.013_798);
    }
}
