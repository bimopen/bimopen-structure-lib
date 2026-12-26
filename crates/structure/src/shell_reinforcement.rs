// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Distributed reinforcement data for shell elements, using metres and radians.

use crate::i18n::tr;
use crate::{
    AnalysisError, AnalysisModel, EntityKind, RcDemand, RcMaterials, RcPunchingCheck, RcPunchingFaceCheck, RcPunchingInput, RcPunchingReinforcedCheck,
    RcPunchingReinforcement, RcSectionCheck, RebarLayer, RectangularRcSection, check_rc_punching_column_face, check_rc_punching_interior,
    check_rc_punching_reinforced, check_rectangular_rc,
};
use bimopen_structure_norm_api::{NormPlugin, SlabMoments, SlabPlainSection, SlabPunchedDepth, SlabPunchedMesh};
use serde::{Deserialize, Serialize};

const MAX_PREVIEW_BARS: usize = 10_000;

/// Bars across the thickness of a shell. Zero means not given: the layout is refused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ShellShearBars {
    pub diameter: f64,
    /// Axis to axis along the two directions of the mesh.
    pub spacing: [f64; 2],
}

impl ShellShearBars {
    fn is_valid(&self) -> bool {
        positive(self.diameter) && self.spacing.iter().all(|value| positive(*value))
    }
}

/// Zero means not given: the layout is refused.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShellFaceReinforcementData {
    pub diameter: f64,
    pub spacing: [f64; 2],
}

impl Default for ShellFaceReinforcementData {
    fn default() -> Self {
        Self { diameter: 0.0, spacing: [0.0; 2] }
    }
}

impl ShellFaceReinforcementData {
    pub fn is_valid(&self) -> bool {
        self.diameter.is_finite() && self.diameter > 0.0 && self.spacing.iter().all(|value| value.is_finite() && *value > 0.0)
    }
}

/// Zero means not given: the layout is refused.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShellBaseReinforcementData {
    pub material: usize,
    pub angle: f64,
    pub diameter: f64,
    pub spacing: [f64; 2],
    pub shear: Option<ShellShearBars>,
    pub top: Option<ShellFaceReinforcementData>,
}

impl Default for ShellBaseReinforcementData {
    fn default() -> Self {
        Self { material: 0, angle: 0.0, diameter: 0.0, spacing: [0.0; 2], shear: None, top: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellBaseReinforcementLayout {
    pub bar_count: [usize; 2],
    pub rotated_span: [f64; 2],
    pub area_per_metre: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellBaseReinforcementError {
    InvalidData,
    InvalidGeometry,
    TooManyBars,
}

impl ShellBaseReinforcementError {
    pub fn message(self) -> String {
        match self {
            Self::InvalidData => tr("Dati dell'armatura di base non validi").into(),
            Self::InvalidGeometry => tr("Geometria della piastra non valida per l'anteprima").into(),
            Self::TooManyBars => tr("Troppe barre nell'anteprima: aumenta il passo").into(),
        }
    }
}

impl ShellBaseReinforcementData {
    /// The shear bars as the stirrups of a strip one metre wide, the same along both directions; None without bars or their measures.
    pub(crate) fn shear_bars_per_metre(&self) -> Option<crate::RcShearReinforcement> {
        self.shear.filter(ShellShearBars::is_valid).map(|bars| {
            let [across, spacing] = bars.spacing;
            let area = std::f64::consts::PI * bars.diameter.powi(2) / 4.0 / across;
            crate::RcShearReinforcement { area, spacing, stirrup_diameter: bars.diameter, ..Default::default() }
        })
    }

    #[cfg(test)]
    pub(crate) fn sample() -> Self {
        let shear = Some(ShellShearBars { diameter: 0.008, spacing: [1.0; 2] });
        Self { diameter: 0.012, spacing: [0.25; 2], shear, ..Self::default() }
    }

    pub fn is_valid(&self) -> bool {
        self.angle.is_finite()
            && positive(self.diameter)
            && self.spacing.iter().all(|value| positive(*value))
            && self.shear.is_none_or(|bars| bars.is_valid())
            && self.top.as_ref().is_none_or(|top| top.is_valid())
    }

    pub fn layout(&self, width: f64, height: f64) -> Result<ShellBaseReinforcementLayout, ShellBaseReinforcementError> {
        if !self.is_valid() {
            return Err(ShellBaseReinforcementError::InvalidData);
        }
        if !positive(width) || !positive(height) {
            return Err(ShellBaseReinforcementError::InvalidGeometry);
        }
        let (sin, cos) = self.angle.sin_cos();
        let rotated_span = [width * cos.abs() + height * sin.abs(), width * sin.abs() + height * cos.abs()];
        let bar_count = [bar_count(rotated_span[1], self.spacing[0])?, bar_count(rotated_span[0], self.spacing[1])?];
        let bar_area = std::f64::consts::PI * self.diameter.powi(2) / 4.0;
        Ok(ShellBaseReinforcementLayout { bar_count, rotated_span, area_per_metre: [bar_area / self.spacing[0], bar_area / self.spacing[1]] })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShellBaseReinforcementLengths {
    pub bottom: [f64; 2],
    pub top: [f64; 2],
}

fn reinforcement_cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

pub fn clip_reinforcement_line(origin: [f64; 2], axis: [f64; 2], polygon: &[[f64; 2]]) -> Option<([f64; 2], [f64; 2])> {
    let mut parameters = Vec::new();
    for (index, a) in polygon.iter().enumerate() {
        let b = polygon[(index + 1) % polygon.len()];
        let edge = [b[0] - a[0], b[1] - a[1]];
        let denominator = reinforcement_cross(axis, edge);
        if denominator.abs() < 1.0e-12 {
            continue;
        }
        let relative = [a[0] - origin[0], a[1] - origin[1]];
        let u = reinforcement_cross(relative, axis) / denominator;
        if !(-1.0e-10..=1.0 + 1.0e-10).contains(&u) {
            continue;
        }
        parameters.push(reinforcement_cross(relative, edge) / denominator);
    }
    parameters.sort_by(f64::total_cmp);
    let first = *parameters.first()?;
    let last = *parameters.last()?;
    (last > first).then(|| ([origin[0] + axis[0] * first, origin[1] + axis[1] * first], [origin[0] + axis[0] * last, origin[1] + axis[1] * last]))
}

fn shell_reinforcement_polygon(model: &AnalysisModel, index: usize) -> Result<(Vec<[f64; 2]>, [f64; 2], [f64; 2]), ShellBaseReinforcementError> {
    let shell = model.shells.get(index).ok_or(ShellBaseReinforcementError::InvalidGeometry)?;
    if shell.nodes.len() < 3 {
        return Err(ShellBaseReinforcementError::InvalidGeometry);
    }
    let position = |node: usize| model.nodes.get(node).map(|node| node.position).ok_or(ShellBaseReinforcementError::InvalidGeometry);
    let origin = position(shell.nodes[0])?;
    let x_axis = (position(shell.nodes[1])? - origin).normalized();
    let normal = (position(shell.nodes[1])? - origin).cross(position(shell.nodes[2])? - origin).normalized();
    if x_axis.len() < 0.5 || normal.len() < 0.5 {
        return Err(ShellBaseReinforcementError::InvalidGeometry);
    }
    let y_axis = normal.cross(x_axis).normalized();
    let points = shell
        .nodes
        .iter()
        .map(|node| {
            let relative = position(*node)? - origin;
            Ok([relative.dot(x_axis), relative.dot(y_axis)])
        })
        .collect::<Result<Vec<_>, ShellBaseReinforcementError>>()?;
    let minimum = [points.iter().map(|point| point[0]).fold(f64::INFINITY, f64::min), points.iter().map(|point| point[1]).fold(f64::INFINITY, f64::min)];
    let maximum =
        [points.iter().map(|point| point[0]).fold(f64::NEG_INFINITY, f64::max), points.iter().map(|point| point[1]).fold(f64::NEG_INFINITY, f64::max)];
    Ok((points, minimum, maximum))
}

fn face_reinforcement_lengths(
    model: &AnalysisModel,
    index: usize,
    angle: f64,
    diameter: f64,
    spacing: [f64; 2],
) -> Result<[f64; 2], ShellBaseReinforcementError> {
    let (polygon, minimum, maximum) = shell_reinforcement_polygon(model, index)?;
    let width = maximum[0] - minimum[0];
    let height = maximum[1] - minimum[1];
    let data = ShellBaseReinforcementData { angle, diameter, spacing, ..Default::default() };
    let layout = data.layout(width, height)?;
    let center = [(minimum[0] + maximum[0]) * 0.5, (minimum[1] + maximum[1]) * 0.5];
    let (sin, cos) = angle.sin_cos();
    let mut lengths = [0.0; 2];
    for (direction, length) in lengths.iter_mut().enumerate() {
        let (axis, normal) = if direction == 0 { ([cos, sin], [-sin, cos]) } else { ([-sin, cos], [-cos, -sin]) };
        let count = layout.bar_count[direction];
        let span = layout.rotated_span[1 - direction];
        for bar in 0..count {
            let offset = (bar as f64 + 0.5) * span / count as f64 - span * 0.5;
            let origin = [center[0] + normal[0] * offset, center[1] + normal[1] * offset];
            if let Some((start, end)) = clip_reinforcement_line(origin, axis, &polygon) {
                *length += (end[0] - start[0]).hypot(end[1] - start[1]);
            }
        }
    }
    Ok(lengths)
}

pub fn shell_base_reinforcement_lengths(
    model: &AnalysisModel,
    index: usize,
    data: &ShellBaseReinforcementData,
) -> Result<ShellBaseReinforcementLengths, ShellBaseReinforcementError> {
    let bottom = face_reinforcement_lengths(model, index, data.angle, data.diameter, data.spacing)?;
    let top = match data.top {
        Some(top) => face_reinforcement_lengths(model, index, data.angle, top.diameter, top.spacing)?,
        None => [0.0; 2],
    };
    Ok(ShellBaseReinforcementLengths { bottom, top })
}

/// The components of a tensor of a shell on axes turned by an angle.
pub(crate) fn rotate_shell_tensor(values: [f64; 3], sin: f64, cos: f64) -> [f64; 3] {
    let sin_cos = sin * cos;
    [
        values[0] * cos * cos + values[1] * sin * sin + 2.0 * values[2] * sin_cos,
        values[0] * sin * sin + values[1] * cos * cos - 2.0 * values[2] * sin_cos,
        (values[1] - values[0]) * sin_cos + values[2] * (cos * cos - sin * sin),
    ]
}

pub fn shell_membrane_axial_compression(forces: [f64; 3], angle: f64, norm: &dyn NormPlugin) -> Result<[f64; 2], AnalysisError> {
    if !forces.iter().all(|value| value.is_finite()) || !angle.is_finite() {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: 0 });
    }
    let (sin, cos) = angle.sin_cos();
    let rotated = rotate_shell_tensor(forces, sin, cos);
    let design = norm.slab_design_membrane(rotated)?;
    let compression = [-design[0], -design[1]];
    if compression.iter().all(|value| value.is_finite()) {
        Ok(compression)
    } else {
        Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: 0 })
    }
}

/// The moments that the bars of each face resist along the mesh, by the code.
pub fn shell_design_moments(moments: [f64; 3], angle: f64, norm: &dyn NormPlugin) -> Result<SlabMoments, AnalysisError> {
    if !moments.iter().all(|value| value.is_finite()) || !angle.is_finite() {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: 0 });
    }
    let (sin, cos) = angle.sin_cos();
    let rotated = rotate_shell_tensor(moments, sin, cos);
    let result = norm.slab_design_moments(rotated)?;
    if result.bottom.iter().chain(result.top.iter()).all(|value| value.is_finite()) {
        Ok(result)
    } else {
        Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: 0 })
    }
}

/// The faces of a shell, from its local z− to its local z+.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShellFace {
    Bottom,
    Top,
}

/// Bars beside those of the mesh, by [`ShellFace`] and direction of the mesh, over the same cover.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShellAdditionalBars {
    /// Area per metre.
    pub area: [[f64; 2]; 2],
    /// Sum of the perimeters per metre: 4·area over it is the equivalent diameter.
    pub perimeter: [[f64; 2]; 2],
}

impl ShellAdditionalBars {
    pub(crate) fn with(&self, other: &Self) -> Self {
        let sum = |a: &[[f64; 2]; 2], b: &[[f64; 2]; 2]| std::array::from_fn(|face| std::array::from_fn(|axis| a[face][axis] + b[face][axis]));
        Self { area: sum(&self.area, &other.area), perimeter: sum(&self.perimeter, &other.perimeter) }
    }

    fn is_valid(&self) -> bool {
        let both = |(area, perimeter): (&f64, &f64)| (*area == 0.0 && *perimeter == 0.0) || (positive(*area) && positive(*perimeter));
        self.area.as_flattened().iter().zip(self.perimeter.as_flattened()).all(both)
    }
}

/// The bars of one face along one direction, per metre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ShellFaceBars {
    pub area: f64,
    pub effective_depth: f64,
    /// Of the mesh, when there is nothing else.
    diameter: Option<f64>,
    perimeter: f64,
}

impl ShellFaceBars {
    /// The one of the bars, or what the code takes for different ones.
    pub(crate) fn diameter(&self, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
        match self.diameter {
            Some(diameter) => Ok(diameter),
            None => Ok(norm.slab_equivalent_diameter(self.area, self.perimeter)?),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellBaseFlexureInput {
    pub thickness: f64,
    pub cover: f64,
    pub diameter: f64,
    pub spacing: [f64; 2],
    pub top: Option<ShellFaceReinforcementData>,
    pub moments: [f64; 3],
    pub membrane_forces: [f64; 3],
    pub angle: f64,
    pub materials: RcMaterials,
    pub additional: ShellAdditionalBars,
}

impl ShellBaseFlexureInput {
    /// The bars of the mesh and the additional ones; None on a face without bars.
    pub(crate) fn face_bars(&self, face: ShellFace, axis: usize) -> Option<ShellFaceBars> {
        let mesh = match face {
            ShellFace::Bottom => Some((self.diameter, self.spacing[axis])),
            ShellFace::Top => self.top.map(|top| (top.diameter, top.spacing[axis])),
        };
        let mesh = mesh.map(|(diameter, spacing)| ShellFaceBars {
            area: std::f64::consts::PI * diameter.powi(2) / 4.0 / spacing,
            effective_depth: self.thickness - (self.cover + diameter * 0.5),
            diameter: Some(diameter),
            perimeter: 4.0 * (std::f64::consts::PI * diameter.powi(2) / 4.0 / spacing / diameter),
        });
        let (area, perimeter) = (self.additional.area[face as usize][axis], self.additional.perimeter[face as usize][axis]);
        if area == 0.0 {
            return mesh;
        }
        let diameter = 4.0 * area / perimeter;
        let added = ShellFaceBars { area, effective_depth: self.thickness - (self.cover + diameter * 0.5), diameter: None, perimeter };
        let Some(mesh) = mesh else { return Some(added) };
        let total = mesh.area + added.area;
        Some(ShellFaceBars {
            area: total,
            effective_depth: (mesh.area * mesh.effective_depth + added.area * added.effective_depth) / total,
            diameter: None,
            perimeter: mesh.perimeter + 4.0 * (area / diameter),
        })
    }

    /// The strip of one metre along a direction, depths from the upper face.
    pub(crate) fn strip(&self, axis: usize) -> RectangularRcSection {
        let depth = |face: ShellFace| {
            let bars = self.face_bars(face, axis);
            bars.map(|bars| RebarLayer {
                area: bars.area,
                depth: if face == ShellFace::Top { self.thickness - bars.effective_depth } else { bars.effective_depth },
            })
        };
        RectangularRcSection { width: 1.0, height: self.thickness, reinforcement: [ShellFace::Top, ShellFace::Bottom].into_iter().filter_map(depth).collect() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellBaseFlexureCheck {
    pub design_moments: SlabMoments,
    pub axial_compression: [f64; 2],
    pub bottom_directions: [Option<RcSectionCheck>; 2],
    pub top_directions: [Option<RcSectionCheck>; 2],
    pub effective_depth: f64,
    pub area_per_metre: [f64; 2],
    pub top_effective_depth: Option<f64>,
    pub top_area_per_metre: [f64; 2],
}

/// No bars resist this hogging moment. Rounding left by the rotation of the moments does not count.
pub(crate) fn hogs_without_top_bars(input: &ShellBaseFlexureInput, design_moments: &SlabMoments, axis: usize) -> bool {
    let largest = input.moments.iter().fold(0.0_f64, |largest, moment| largest.max(moment.abs()));
    input.face_bars(ShellFace::Top, axis).is_none() && design_moments.top[axis] < -1.0e-9 * largest
}

pub fn check_shell_base_flexure(input: &ShellBaseFlexureInput, norm: &dyn NormPlugin) -> Result<ShellBaseFlexureCheck, AnalysisError> {
    let valid = input.thickness.is_finite()
        && input.thickness > 0.0
        && input.cover.is_finite()
        && input.cover >= 0.0
        && input.diameter.is_finite()
        && input.diameter > 0.0
        && input.spacing.iter().all(|value| value.is_finite() && *value > 0.0)
        && input.moments.iter().all(|value| value.is_finite())
        && input.membrane_forces.iter().all(|value| value.is_finite())
        && input.angle.is_finite()
        && input.top.as_ref().is_none_or(|top| top.is_valid())
        && input.additional.is_valid();
    if !valid {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: 0 });
    }
    let bar_depth = input.cover + input.diameter * 0.5;
    let effective_depth = input.thickness - bar_depth;
    if effective_depth <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: 0 });
    }
    let top_effective_depth = input.top.map(|top| input.thickness - (input.cover + top.diameter * 0.5));
    let every_bar = [ShellFace::Bottom, ShellFace::Top].into_iter().flat_map(|face| [0, 1].map(|axis| input.face_bars(face, axis))).flatten();
    if top_effective_depth.into_iter().chain(every_bar.map(|bars| bars.effective_depth)).any(|depth| depth <= 0.0) {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: 0 });
    }
    let areas = |face| [0, 1].map(|axis| input.face_bars(face, axis).map_or(0.0, |bars| bars.area));
    let (area_per_metre, top_area_per_metre) = (areas(ShellFace::Bottom), areas(ShellFace::Top));
    let design_moments = shell_design_moments(input.moments, input.angle, norm)?;
    let axial_compression = shell_membrane_axial_compression(input.membrane_forces, input.angle, norm)?;
    let mut bottom_directions = [None, None];
    let mut top_directions = [None, None];
    for axis in 0..2 {
        let section = input.strip(axis);
        if design_moments.bottom[axis] > 0.0 || (design_moments.top[axis] == 0.0 && axial_compression[axis] != 0.0) {
            bottom_directions[axis] = Some(check_rectangular_rc(
                &section,
                &input.materials,
                RcDemand { axial_compression: axial_compression[axis], moment: design_moments.bottom[axis] },
            )?);
        }
        if input.face_bars(ShellFace::Top, axis).is_some() && design_moments.top[axis] < 0.0 {
            top_directions[axis] = Some(check_rectangular_rc(
                &section,
                &input.materials,
                RcDemand { axial_compression: axial_compression[axis], moment: design_moments.top[axis] },
            )?);
        } else if hogs_without_top_bars(input, &design_moments, axis) {
            let resistance = norm.slab_plain_moment(&SlabPlainSection {
                thickness: input.thickness,
                concrete_design_strength: input.materials.concrete_design_strength,
                axial_compression: axial_compression[axis],
            })?;
            let utilization = design_moments.top[axis].abs() / resistance;
            top_directions[axis] =
                Some(RcSectionCheck { utilization, capacity_axial_compression: 0.0, capacity_moment: 0.0 - resistance, satisfied: utilization <= 1.0 });
        }
    }
    Ok(ShellBaseFlexureCheck {
        design_moments,
        axial_compression,
        bottom_directions,
        top_directions,
        effective_depth,
        area_per_metre,
        top_effective_depth,
        top_area_per_metre,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShellBaseReinforcementDesign {
    pub data: ShellBaseReinforcementData,
    pub check: ShellBaseFlexureCheck,
    pub iterations: usize,
    pub changed: bool,
}

/// Closes the bars up until both faces resist. `minimum_spacing`, between the bar axes, is the designer's: it
/// goes by the aggregate and the bond, and the codes read give no number. Without it, or with bars that would touch, nothing is proposed.
pub fn redesign_shell_base_reinforcement(
    data: &ShellBaseReinforcementData,
    input: &ShellBaseFlexureInput,
    minimum_spacing: f64,
    norm: &dyn NormPlugin,
) -> Result<ShellBaseReinforcementDesign, AnalysisError> {
    let largest_bar = data.top.map_or(data.diameter, |top| top.diameter.max(data.diameter));
    if !data.is_valid() || !minimum_spacing.is_finite() || minimum_spacing <= largest_bar {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: 0 });
    }
    let input_for = |candidate: &ShellBaseReinforcementData| ShellBaseFlexureInput {
        diameter: candidate.diameter,
        spacing: candidate.spacing,
        top: candidate.top,
        angle: candidate.angle,
        ..*input
    };
    let mut candidate = data.clone();
    let mut check = check_shell_base_flexure(&input_for(&candidate), norm)?;
    for iteration in 0..=100 {
        if candidate.top.is_none() && check.top_directions.iter().flatten().any(|direction| !direction.satisfied) {
            return Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: 0 });
        }
        let satisfied = (0..2).all(|axis| {
            let bottom_active = check.design_moments.bottom[axis] > 0.0 || (check.design_moments.top[axis] == 0.0 && check.axial_compression[axis] != 0.0);
            let bottom_ok = !bottom_active || check.bottom_directions[axis].is_some_and(|direction| direction.satisfied);
            let top_ok = check.top_directions[axis].is_none_or(|direction| direction.satisfied);
            bottom_ok && top_ok
        });
        if satisfied {
            return Ok(ShellBaseReinforcementDesign { data: candidate, check, iterations: iteration, changed: iteration > 0 });
        }
        if iteration == 100 {
            break;
        }
        let mut updated = false;
        for axis in 0..2 {
            let bottom_active = check.design_moments.bottom[axis] > 0.0 || (check.design_moments.top[axis] == 0.0 && check.axial_compression[axis] != 0.0);
            if bottom_active && !check.bottom_directions[axis].is_some_and(|direction| direction.satisfied) {
                let spacing = (candidate.spacing[axis] * 0.9).max(minimum_spacing);
                updated |= spacing < candidate.spacing[axis];
                candidate.spacing[axis] = spacing;
            }
            if check.design_moments.top[axis] < 0.0
                && !check.top_directions[axis].is_some_and(|direction| direction.satisfied)
                && let Some(top) = &mut candidate.top
            {
                let spacing = (top.spacing[axis] * 0.9).max(minimum_spacing);
                updated |= spacing < top.spacing[axis];
                top.spacing[axis] = spacing;
            }
        }
        if !updated {
            break;
        }
        check = check_shell_base_flexure(&input_for(&candidate), norm)?;
    }
    Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: 0 })
}

/// Zero means not given: the zones are refused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpacedBars {
    pub diameter: f64,
    pub spacing: f64,
}

impl SpacedBars {
    fn is_valid(&self) -> bool {
        positive(self.diameter) && positive(self.spacing)
    }
}

/// Bars across the joint at the foot of a wall, on both slopes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ShellWallInclinedBars {
    pub count: u32,
    pub diameter: f64,
    /// To the horizontal.
    pub degrees: f64,
}

/// What a wall has besides its two meshes: the confined ends and the reinforcement of its critical height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ShellWallZones {
    /// From the base: the hoops, the horizontal and the inclined bars are within it.
    pub critical_height: f64,
    /// Of each of the two ends.
    pub end_length: f64,
    /// Vertical, all along the height of the wall.
    pub end_bars: SpacedBars,
    pub hoops: SpacedBars,
    pub horizontal: Option<SpacedBars>,
    pub inclined: Option<ShellWallInclinedBars>,
}

impl ShellWallZones {
    #[cfg(test)]
    pub(crate) fn sample() -> Self {
        Self {
            critical_height: 2.50,
            end_length: 0.50,
            end_bars: SpacedBars { diameter: 0.012, spacing: 0.066 },
            hoops: SpacedBars { diameter: 0.008, spacing: 0.100 },
            horizontal: Some(SpacedBars { diameter: 0.010, spacing: 0.300 }),
            inclined: Some(ShellWallInclinedBars { count: 8, diameter: 0.016, degrees: 30.0 }),
        }
    }

    /// Each diameter with the length of all its bars, m.
    pub fn lengths(&self, width: f64, height: f64, thickness: f64) -> Result<Vec<(f64, f64)>, ShellWallReinforcementError> {
        let inclined = |bars: ShellWallInclinedBars| bars.count > 0 && positive(bars.diameter) && positive(bars.degrees) && bars.degrees <= 90.0;
        if !self.end_bars.is_valid()
            || !self.hoops.is_valid()
            || !self.horizontal.is_none_or(|bars| bars.is_valid())
            || !self.inclined.is_none_or(inclined)
            || ![self.critical_height, self.end_length].into_iter().all(positive)
        {
            return Err(ShellWallReinforcementError::InvalidData);
        }
        if ![width, height, thickness].into_iter().all(positive) || 2.0 * self.end_length > width || self.critical_height > height {
            return Err(ShellWallReinforcementError::InvalidZone);
        }
        let ends = 2.0 * wall_bar_count(self.end_length, self.end_bars.spacing)? as f64 * height;
        let hoops = 2.0 * wall_bar_count(self.critical_height, self.hoops.spacing)? as f64 * 2.0 * (self.end_length + thickness);
        let mut lengths = vec![(self.end_bars.diameter, ends), (self.hoops.diameter, hoops)];
        if let Some(bars) = self.horizontal {
            lengths.push((bars.diameter, wall_bar_count(self.critical_height, bars.spacing)? as f64 * width));
        }
        if let Some(bars) = self.inclined {
            lengths.push((bars.diameter, f64::from(bars.count) * self.critical_height / bars.degrees.to_radians().sin()));
        }
        Ok(lengths)
    }
}

/// Zero means not given: the layout is refused.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShellWallBaseReinforcementData {
    pub material: usize,
    pub vertical_diameter: f64,
    pub vertical_spacing: f64,
    pub horizontal_diameter: f64,
    pub horizontal_spacing: f64,
    /// Ties between the two meshes; None: not given.
    pub ties_per_square_metre: Option<f64>,
    pub zones: Option<ShellWallZones>,
}

impl Default for ShellWallBaseReinforcementData {
    fn default() -> Self {
        Self {
            material: 0,
            vertical_diameter: 0.0,
            vertical_spacing: 0.0,
            horizontal_diameter: 0.0,
            horizontal_spacing: 0.0,

            ties_per_square_metre: None,
            zones: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellWallReinforcementLayout {
    pub vertical_count: usize,
    pub horizontal_count: usize,
    pub vertical_length: f64,
    pub horizontal_length: f64,
    pub total_length: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellWallReinforcementError {
    InvalidData,
    InvalidGeometry,
    InvalidZone,
    TooManyBars,
}

impl ShellWallReinforcementError {
    pub fn message(self) -> String {
        match self {
            Self::InvalidData => tr("Dati dell'armatura parete non validi").into(),
            Self::InvalidGeometry => tr("Geometria della parete non valida per l'armatura").into(),
            Self::InvalidZone => tr("Zone rinforzate fuori dalla parete").into(),
            Self::TooManyBars => tr("Troppe barre nell'armatura parete").into(),
        }
    }
}

impl ShellWallBaseReinforcementData {
    #[cfg(test)]
    pub(crate) fn sample() -> Self {
        Self { vertical_diameter: 0.012, vertical_spacing: 0.150, horizontal_diameter: 0.012, horizontal_spacing: 0.300, ..Self::default() }
    }

    pub fn is_valid(&self) -> bool {
        positive(self.vertical_diameter)
            && positive(self.vertical_spacing)
            && positive(self.horizontal_diameter)
            && positive(self.horizontal_spacing)
            && self.ties_per_square_metre.is_none_or(|ties| ties.is_finite() && ties >= 0.0)
    }

    pub fn layout(&self, width: f64, height: f64) -> Result<ShellWallReinforcementLayout, ShellWallReinforcementError> {
        if !self.is_valid() {
            return Err(ShellWallReinforcementError::InvalidData);
        }
        if !positive(width) || !positive(height) {
            return Err(ShellWallReinforcementError::InvalidGeometry);
        }
        let vertical_count = wall_bar_count(width, self.vertical_spacing)?;
        let horizontal_count = wall_bar_count(height, self.horizontal_spacing)?;
        let vertical_length = vertical_count as f64 * height;
        let horizontal_length = horizontal_count as f64 * width;
        Ok(ShellWallReinforcementLayout {
            vertical_count,
            horizontal_count,
            vertical_length,
            horizontal_length,
            total_length: vertical_length + horizontal_length,
        })
    }
}

fn wall_bar_count(span: f64, spacing: f64) -> Result<usize, ShellWallReinforcementError> {
    let count = (span / spacing).ceil();
    if !count.is_finite() || count > MAX_PREVIEW_BARS as f64 {
        return Err(ShellWallReinforcementError::TooManyBars);
    }
    Ok((count as usize).max(1))
}

/// Where a column meets its slab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColumnPlace {
    #[default]
    Interior,
    Edge,
    Corner,
}

/// Bars against punching on rays around a column. Zero means not given: the layout is refused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ShellPunchingBars {
    pub diameter: f64,
    pub rays: u32,
    pub rings: u32,
    /// Of the first ring from the centre of the column.
    pub start: f64,
    /// From a ring to the next one.
    pub spacing: f64,
    /// To the plane of the slab.
    pub angle_degrees: f64,
}

/// A column that pushes against a slab. Zero means not given: the check is refused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PunchingColumn {
    pub place: ColumnPlace,
    /// Along X and along Y.
    pub sides: [f64; 2],
    pub shear_force: f64,
    pub average_compression: f64,
    pub bars: Option<ShellPunchingBars>,
}

impl PunchingColumn {
    pub fn is_valid(&self) -> bool {
        self.sides.iter().all(|side| positive(*side))
            && self.shear_force.is_finite()
            && self.average_compression.is_finite()
            && self.average_compression >= 0.0
            && self.bars.is_none_or(|bars| bars.is_valid())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellPunchingLeg {
    pub start: [f64; 2],
    pub end: [f64; 2],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShellPunchingLayout {
    pub bars: Vec<ShellPunchingLeg>,
    pub total_length: f64,
}

impl ShellPunchingLayout {
    pub fn bar_count(&self) -> usize {
        self.bars.len()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellPunchingError {
    InvalidData,
    TooManyBars,
}

impl ShellPunchingError {
    pub fn message(self) -> String {
        match self {
            Self::InvalidData => tr("Dati dell'armatura a taglio-punzonamento non validi").into(),
            Self::TooManyBars => tr("Troppe barre nell'armatura a taglio-punzonamento").into(),
        }
    }
}

impl ShellPunchingBars {
    #[cfg(test)]
    pub(crate) fn sample() -> Self {
        Self { diameter: 0.016, rays: 12, rings: 4, start: 0.30, spacing: 0.15, angle_degrees: 90.0 }
    }

    pub fn is_valid(&self) -> bool {
        [self.diameter, self.start, self.spacing, self.angle_degrees].into_iter().all(positive) && self.rays > 0 && self.rings > 0 && self.angle_degrees <= 90.0
    }

    pub fn layout(&self, angle: f64) -> Result<ShellPunchingLayout, ShellPunchingError> {
        if !self.is_valid() || !angle.is_finite() {
            return Err(ShellPunchingError::InvalidData);
        }
        let mut layout = ShellPunchingLayout::default();
        for ray in 0..self.rays {
            let (sin, cos) = (angle + std::f64::consts::TAU * f64::from(ray) / f64::from(self.rays)).sin_cos();
            let at = |ring: u32| [cos, sin].map(|axis| axis * (self.start + self.spacing * f64::from(ring)));
            for ring in 0..self.rings {
                push_punching_bar(&mut layout, at(ring), at(ring + 1))?;
            }
        }
        Ok(layout)
    }
}

fn push_punching_bar(layout: &mut ShellPunchingLayout, start: [f64; 2], end: [f64; 2]) -> Result<(), ShellPunchingError> {
    if layout.bars.len() >= MAX_PREVIEW_BARS {
        return Err(ShellPunchingError::TooManyBars);
    }
    layout.total_length += (end[0] - start[0]).hypot(end[1] - start[1]);
    layout.bars.push(ShellPunchingLeg { start, end });
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShellPunchingCheckInput {
    pub column: PunchingColumn,
    pub shell_thickness: f64,
    pub cover: f64,
    pub base: ShellBaseReinforcementData,
    /// Bars over the column beside the mesh.
    pub additional: ShellAdditionalBars,
    pub materials: RcMaterials,
    pub concrete_characteristic_strength: f64,
    pub concrete_safety_factor: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellPunchingCheck {
    pub interior: RcPunchingCheck,
    pub column_face: RcPunchingFaceCheck,
    pub reinforced: Option<RcPunchingReinforcedCheck>,
    pub effective_depth: f64,
    pub reinforcement_ratios: [f64; 2],
    pub reinforcement_area: f64,
    pub radial_spacing: f64,
    pub utilization: f64,
    pub satisfied: bool,
}

pub fn check_shell_punching(input: &ShellPunchingCheckInput, norm: &dyn NormPlugin) -> Result<ShellPunchingCheck, AnalysisError> {
    let column = &input.column;
    if column.place != ColumnPlace::Interior || !input.base.is_valid() || !input.additional.is_valid() || !column.is_valid() {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: 0 });
    }
    // Over an interior column the moment is hogging: the bars in tension are those of the top face.
    // Without them the depth is that of the base mesh.
    let top = ShellFace::Top as usize;
    let (added, perimeter) = (input.additional.area[top], input.additional.perimeter[top]);
    let (diameter, mesh) = match input.base.top {
        Some(top) => (top.diameter, top.spacing.map(|spacing| std::f64::consts::PI * top.diameter.powi(2) / 4.0 / spacing)),
        None if added != [0.0; 2] => (4.0 * (added[0] + added[1]) / (perimeter[0] + perimeter[1]), [0.0; 2]),
        None => (input.base.diameter, [0.0; 2]),
    };
    let area = [0, 1].map(|axis| mesh[axis] + added[axis]);
    let SlabPunchedDepth { effective_depth, reinforcement_ratios } =
        norm.slab_punched_depth(&SlabPunchedMesh { thickness: input.shell_thickness, cover: input.cover, diameter, area })?;
    if !effective_depth.is_finite() || effective_depth <= 0.0 {
        return Err(AnalysisError::InvalidProperties { entity: EntityKind::Shell, index: 0 });
    }
    let punching = RcPunchingInput {
        column_width: column.sides[0],
        column_height: column.sides[1],
        effective_depth,
        // The punching check accepts only positive ratios.
        reinforcement_ratio_x: reinforcement_ratios[0].max(f64::MIN_POSITIVE),
        reinforcement_ratio_y: reinforcement_ratios[1].max(f64::MIN_POSITIVE),
        average_compression: column.average_compression,
        shear_force: column.shear_force,
    };
    let interior = check_rc_punching_interior(&punching, &input.materials, input.concrete_characteristic_strength, input.concrete_safety_factor, norm)?;
    let column_face = check_rc_punching_column_face(&punching, &input.materials, input.concrete_characteristic_strength, norm)?;
    let bars = column.bars.map(|bars| RcPunchingReinforcement {
        area: f64::from(bars.rays) * std::f64::consts::PI * bars.diameter.powi(2) / 4.0,
        radial_spacing: bars.spacing,
        angle_degrees: bars.angle_degrees,
    });
    let reinforced = bars
        .map(|bars| {
            check_rc_punching_reinforced(&punching, &bars, &input.materials, input.concrete_characteristic_strength, input.concrete_safety_factor, norm)
        })
        .transpose()?;
    let flexural_utilization = reinforced.map_or(interior.utilization, |check| check.utilization);
    let utilization = flexural_utilization.max(column_face.utilization);
    Ok(ShellPunchingCheck {
        interior,
        column_face,
        reinforced,
        effective_depth,
        reinforcement_ratios,
        reinforcement_area: bars.map_or(0.0, |bars| bars.area),
        radial_spacing: bars.map_or(0.0, |bars| bars.radial_spacing),
        utilization,
        satisfied: utilization <= 1.0,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellZoneLayout {
    pub bar_count: [usize; 2],
    pub bar_length: [f64; 2],
    pub total_length: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellZoneError {
    InvalidGeometry,
    TooManyBars,
    UnknownZone,
}

impl ShellZoneError {
    pub fn message(self) -> String {
        match self {
            Self::InvalidGeometry => tr("Dati della zona di barre aggiuntive non validi").into(),
            Self::TooManyBars => tr("Troppe barre nella zona di barre aggiuntive").into(),
            Self::UnknownZone => tr("Zona di barre aggiuntive inesistente").into(),
        }
    }
}

impl AnalysisModel {
    /// Declares the face the bars of a zone are on, which the checks need to count them.
    pub fn set_shell_zone_face(&mut self, shell: usize, zone: usize, face: ShellFace) -> Result<(), ShellZoneError> {
        let found = self.project.shell_reinforcement.get_mut(&shell).and_then(|zones| zones.get_mut(zone));
        found.ok_or(ShellZoneError::UnknownZone)?.face = Some(face);
        Ok(())
    }
}

impl crate::ShellReinforcementZone {
    pub fn is_valid(&self) -> bool {
        [self.center_x, self.center_y].into_iter().all(f64::is_finite)
            && positive(self.width)
            && positive(self.height)
            && [self.spacing[0], self.spacing[1], self.anchorage].into_iter().all(|value| value.is_finite() && value >= 0.0)
            && (self.is_empty() || positive(self.diameter))
            && self.column.is_none_or(|column| column.is_valid())
    }

    /// Without bars: it is there for its column.
    pub(crate) fn is_empty(&self) -> bool {
        self.spacing == [0.0; 2]
    }

    pub fn layout(&self) -> Result<ShellZoneLayout, ShellZoneError> {
        if !self.is_valid() {
            return Err(ShellZoneError::InvalidGeometry);
        }
        let bar_count = [zone_bar_count(self.height, self.spacing[0])?, zone_bar_count(self.width, self.spacing[1])?];
        let bar_length = [self.width, self.height].map(|side| side + 2.0 * self.anchorage);
        let total_length = bar_count[0] as f64 * bar_length[0] + bar_count[1] as f64 * bar_length[1];
        Ok(ShellZoneLayout { bar_count, bar_length, total_length })
    }
}

fn zone_bar_count(span: f64, spacing: f64) -> Result<usize, ShellZoneError> {
    if spacing == 0.0 {
        return Ok(0);
    }
    let count = (span / spacing - 1.0e-9).ceil();
    if !count.is_finite() || count > MAX_PREVIEW_BARS as f64 {
        return Err(ShellZoneError::TooManyBars);
    }
    Ok(count as usize)
}

fn positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

fn bar_count(span: f64, spacing: f64) -> Result<usize, ShellBaseReinforcementError> {
    let count = (span / spacing).ceil();
    if !count.is_finite() || count > MAX_PREVIEW_BARS as f64 {
        return Err(ShellBaseReinforcementError::TooManyBars);
    }
    Ok((count as usize).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bimopen_structure_norm_eurocode::Eurocode;
    use bimopen_structure_norm_ntc2018::Ntc2018;
    use bimopen_structure_norm_sample::SampleCode;

    #[test]
    fn layout_matches_hand_calculated_counts_and_areas() {
        let data = ShellBaseReinforcementData::sample();
        let layout = data.layout(4.0, 3.0).expect("valid default layout");
        assert_eq!(layout.bar_count, [12, 16]);
        assert_eq!(layout.rotated_span, [4.0, 3.0]);
        let expected_area = std::f64::consts::PI * 0.012_f64.powi(2) / (4.0 * 0.25);
        assert!((layout.area_per_metre[0] - expected_area).abs() < 1.0e-12);
        assert!((layout.area_per_metre[1] - expected_area).abs() < 1.0e-12);
    }

    #[test]
    fn rotation_and_spacing_change_real_preview_counts() {
        let mut data = ShellBaseReinforcementData::sample();
        data.angle = std::f64::consts::FRAC_PI_4;
        assert_eq!(data.layout(4.0, 3.0).expect("rotated layout").bar_count, [20, 20]);
        data.spacing = [0.5, 0.25];
        data.angle = 0.0;
        assert_eq!(data.layout(4.0, 3.0).expect("respaced layout").bar_count, [6, 16]);
    }

    #[test]
    fn invalid_values_and_excessive_density_are_rejected() {
        assert_eq!(ShellBaseReinforcementData::default().layout(4.0, 3.0), Err(ShellBaseReinforcementError::InvalidData));
        let mut data = ShellBaseReinforcementData::sample();
        assert_eq!(data.layout(0.0, 3.0), Err(ShellBaseReinforcementError::InvalidGeometry));
        data.diameter = 0.0;
        assert_eq!(data.layout(4.0, 3.0), Err(ShellBaseReinforcementError::InvalidData));
        data.diameter = 0.012;
        data.shear = Some(ShellShearBars { diameter: 0.008, spacing: [0.0, 1.0] });
        assert_eq!(data.layout(4.0, 3.0), Err(ShellBaseReinforcementError::InvalidData));
        data.shear = None;
        data.spacing[0] = 0.0001;
        assert_eq!(data.layout(4.0, 3.0), Err(ShellBaseReinforcementError::TooManyBars));
        data.spacing[0] = 0.25;
        assert!(data.is_valid());
    }

    #[test]
    fn different_bars_on_a_face_take_the_equivalent_diameter() {
        // Four Φ12 and four Φ20 a metre: (4·12² + 4·20²)/(4·12 + 4·20) = 17 mm; centroid at (452.4·31 + 1256.6·35)/1709 mm.
        let pi = std::f64::consts::PI;
        let mut input = ShellBaseFlexureInput {
            thickness: 0.20,
            cover: 0.025,
            diameter: 0.012,
            spacing: [0.25; 2],
            top: None,
            moments: [0.0; 3],
            membrane_forces: [0.0; 3],
            angle: 0.0,
            materials: crate::SampleMaterials::sample(),
            additional: ShellAdditionalBars::default(),
        };
        input.additional.area[0][0] = pi * 0.020_f64.powi(2);
        input.additional.perimeter[0][0] = 4.0 * pi * 0.020;
        let bars = input.face_bars(ShellFace::Bottom, 0).expect("bars");
        assert!((bars.diameter(&Ntc2018).expect("code") - 0.017).abs() < 1.0e-12);
        assert!((bars.diameter(&SampleCode).expect("code") - 0.034).abs() < 1.0e-12);
        // Of one kind of bars no code is asked.
        input.additional = ShellAdditionalBars::default();
        assert_eq!(input.face_bars(ShellFace::Bottom, 0).expect("bars").diameter(&Eurocode::default()), Ok(0.012));
        assert!((0.20 - bars.effective_depth - (0.4524 * 0.031 + 1.2566 * 0.035) / 1.7090).abs() < 1.0e-6);
    }

    fn zone() -> crate::ShellReinforcementZone {
        crate::ShellReinforcementZone {
            shell: 0,
            center_x: 1.0,
            center_y: 1.0,
            width: 1.98,
            height: 2.38,
            diameter: 0.012,
            spacing: [0.125; 2],
            anchorage: 0.36,
            face: None,
            column: None,
        }
    }

    #[test]
    fn a_zone_matches_hand_calculated_bars_and_lengths() {
        let layout = zone().layout().expect("layout");
        assert_eq!(layout.bar_count, [20, 16]);
        assert!((layout.bar_length[0] - 2.70).abs() < 1.0e-12);
        assert!((layout.bar_length[1] - 3.10).abs() < 1.0e-12);
        assert!((layout.total_length - 103.60).abs() < 1.0e-12);
        // 1.98/0.125 is 15.84; exactly 2.00 m takes 16 too.
        assert_eq!(crate::ShellReinforcementZone { width: 2.0, spacing: [0.0, 0.125], ..zone() }.layout().expect("one way").bar_count, [0, 16]);
    }

    #[test]
    fn a_zone_out_of_shape_is_rejected() {
        let refused = |zone: crate::ShellReinforcementZone| zone.layout().expect_err("refused");
        assert_eq!(refused(crate::ShellReinforcementZone { width: 0.0, ..zone() }), ShellZoneError::InvalidGeometry);
        assert_eq!(refused(crate::ShellReinforcementZone { anchorage: -0.1, ..zone() }), ShellZoneError::InvalidGeometry);
        assert_eq!(refused(crate::ShellReinforcementZone { diameter: 0.0, ..zone() }), ShellZoneError::InvalidGeometry);
        assert_eq!(refused(crate::ShellReinforcementZone { width: 100.0, spacing: [0.0005; 2], ..zone() }), ShellZoneError::TooManyBars);
        // With no bars it is there for its column.
        let bare = crate::ShellReinforcementZone { diameter: 0.0, spacing: [0.0; 2], ..zone() };
        assert_eq!(bare.layout().expect("no bars").total_length, 0.0);
    }

    #[test]
    fn radial_punching_matches_hand_calculated_bars_and_total_length() {
        let layout = ShellPunchingBars::sample().layout(0.0).expect("radial punching");
        assert_eq!(layout.bar_count(), 48);
        assert!((layout.total_length - 7.20).abs() < 1.0e-12);
        assert_eq!(layout.bars[0].start, [0.30, 0.0]);
        assert!((layout.bars[0].end[0] - 0.45).abs() < 1.0e-12);
        assert_eq!(layout.bars[0].end[1], 0.0);
    }

    #[test]
    fn invalid_punching_is_rejected() {
        let flat = ShellPunchingBars { spacing: 0.0, ..ShellPunchingBars::sample() };
        assert_eq!(flat.layout(0.0), Err(ShellPunchingError::InvalidData));
        let many = ShellPunchingBars { rays: 10_001, ..ShellPunchingBars::sample() };
        assert_eq!(many.layout(0.0), Err(ShellPunchingError::TooManyBars));
    }

    #[test]
    fn wall_layout_matches_hand_calculated_mesh() {
        let layout = ShellWallBaseReinforcementData::sample().layout(4.0, 4.0).expect("wall layout");
        assert_eq!((layout.vertical_count, layout.horizontal_count), (27, 14));
        assert!((layout.vertical_length - 108.0).abs() < 1.0e-12);
        assert!((layout.horizontal_length - 56.0).abs() < 1.0e-12);
        assert!((layout.total_length - 164.0).abs() < 1.0e-12, "{layout:?}");
    }

    #[test]
    fn invalid_wall_geometry_and_density_are_rejected() {
        let mut data = ShellWallBaseReinforcementData::sample();
        assert_eq!(data.layout(0.0, 4.0), Err(ShellWallReinforcementError::InvalidGeometry));
        data.vertical_spacing = 0.0001;
        assert_eq!(data.layout(4.0, 4.0), Err(ShellWallReinforcementError::TooManyBars));
        data.vertical_spacing = 0.0;
        assert_eq!(data.layout(4.0, 4.0), Err(ShellWallReinforcementError::InvalidData));
    }

    #[test]
    fn the_zones_of_a_wall_match_hand_calculated_lengths() {
        // Each end: 0.50/0.066 → 8 bars of 4 m and 2.50/0.10 → 25 hoops of 2·(0.50 + 0.30) m; 2.50/0.30 → 9 bars of 4 m; 8 of 2.50/sin 30° m.
        let lengths = ShellWallZones::sample().lengths(4.0, 4.0, 0.30).expect("zones");
        for ((diameter, length), expected) in lengths.into_iter().zip([(0.012, 64.0), (0.008, 80.0), (0.010, 36.0), (0.016, 40.0)]) {
            assert!(diameter == expected.0 && (length - expected.1).abs() < 1.0e-9, "{diameter} {length}");
        }
        let plain = ShellWallZones { horizontal: None, inclined: None, ..ShellWallZones::sample() };
        assert_eq!(plain.lengths(4.0, 4.0, 0.30).expect("zones").len(), 2);
    }

    #[test]
    fn zones_that_do_not_fit_their_wall_are_rejected() {
        let refused = |zones: ShellWallZones| zones.lengths(4.0, 4.0, 0.30).expect_err("refused");
        assert_eq!(refused(ShellWallZones { end_length: 2.1, ..ShellWallZones::sample() }), ShellWallReinforcementError::InvalidZone);
        assert_eq!(refused(ShellWallZones { critical_height: 4.5, ..ShellWallZones::sample() }), ShellWallReinforcementError::InvalidZone);
        assert_eq!(refused(ShellWallZones { hoops: SpacedBars::default(), ..ShellWallZones::sample() }), ShellWallReinforcementError::InvalidData);
        let flat = ShellWallInclinedBars { count: 8, diameter: 0.016, degrees: 0.0 };
        assert_eq!(refused(ShellWallZones { inclined: Some(flat), ..ShellWallZones::sample() }), ShellWallReinforcementError::InvalidData);
    }
}
