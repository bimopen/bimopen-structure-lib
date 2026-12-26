// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::{RibError, RibModel};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RibDrawingRole {
    Member,
    Panel,
    Transverse,
    Longitudinal,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RibDrawingLine {
    pub start: [f64; 2],
    pub end: [f64; 2],
    pub thickness: f64,
    pub role: RibDrawingRole,
}

pub fn rib_drawing_lines(model: &RibModel, length: f64) -> Result<Vec<RibDrawingLine>, RibError> {
    if !length.is_finite() || length <= 0.0 {
        return Err(RibError::Length);
    }
    model.validate()?;
    if model.panels.iter().any(|panel| !panel.panel.web_height.is_finite() || panel.panel.web_height <= 0.0) {
        return Err(RibError::DrawingGeometry);
    }
    let height = model.panels[0].panel.web_height;
    let mut lines = vec![RibDrawingLine {
        start: [0.0, height * 0.5],
        end: [length, height * 0.5],
        thickness: model.panels[0].panel.web_thickness,
        role: RibDrawingRole::Member,
    }];
    for (index, section) in model.sections.iter().enumerate() {
        let role = if section.thickness.is_some() { RibDrawingRole::Transverse } else { RibDrawingRole::Panel };
        lines.push(RibDrawingLine {
            start: [section.start * length, 0.0],
            end: [section.start * length, height],
            thickness: section.thickness.unwrap_or(0.001),
            role,
        });
        if let Some(panel) = model.panels.get(index) {
            let start = section.start * length;
            // Of a member that is cut, this piece alone.
            let end = model.sections.get(index + 1).map_or(length, |section| section.start * length);
            if let Some(stiffener) = &panel.longitudinal {
                for level in 1..=stiffener.count {
                    let y = height * f64::from(level) / f64::from(stiffener.count + 1);
                    lines.push(RibDrawingLine { start: [start, y], end: [end, y], thickness: stiffener.thickness, role: RibDrawingRole::Longitudinal });
                }
            }
        }
    }
    Ok(lines)
}

pub fn rib_dxf(model: &RibModel, length: f64) -> Result<String, RibError> {
    let mut output = String::new();
    pair(&mut output, 0, "SECTION");
    pair(&mut output, 2, "ENTITIES");
    for line in rib_drawing_lines(model, length)? {
        pair(&mut output, 0, "LINE");
        pair(
            &mut output,
            8,
            match line.role {
                RibDrawingRole::Member => "ASTA",
                RibDrawingRole::Panel => "PANNELLI",
                RibDrawingRole::Transverse => "NERVATURE_TRASVERSALI",
                RibDrawingRole::Longitudinal => "NERVATURE_LONGITUDINALI",
            },
        );
        for (code, value) in
            [(10, line.start[0] * 1000.0), (20, line.start[1] * 1000.0), (30, 0.0), (11, line.end[0] * 1000.0), (21, line.end[1] * 1000.0), (31, 0.0)]
        {
            pair(&mut output, code, &format!("{value:.6}"));
        }
    }
    pair(&mut output, 0, "ENDSEC");
    pair(&mut output, 0, "EOF");
    Ok(output)
}

fn pair(output: &mut String, code: i32, value: &str) {
    writeln!(output, "{code}\n{value}").expect("writing DXF string");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LongitudinalStiffener, RibModel};

    #[test]
    fn drawing_and_dxf_use_real_transverse_and_longitudinal_geometry() {
        let mut model = RibModel::uniform(3, 5.0, 0.012).expect("rib model");
        model.panels.iter_mut().for_each(|panel| panel.panel.web_height = 0.30);
        model.panels[1].longitudinal = Some(LongitudinalStiffener { count: 2, width: 0.08, thickness: 0.01 });
        model.insert_ribs_at(5.0, &[1.25], 0.012).expect("rib");
        let lines = rib_drawing_lines(&model, 5.0).expect("drawing lines");
        assert!(lines.iter().any(|line| line.role == RibDrawingRole::Transverse && (line.start[0] - 1.25).abs() < 1.0e-12));
        assert!(lines.iter().any(|line| line.role == RibDrawingRole::Transverse && (line.start[0] - 2.5).abs() < 1.0e-12));
        assert!(lines.iter().any(|line| line.role == RibDrawingRole::Longitudinal && (line.start[1] - 0.10).abs() < 1.0e-12));
        assert!(lines.iter().any(|line| line.role == RibDrawingRole::Longitudinal && (line.start[1] - 0.20).abs() < 1.0e-12));
        let dxf = rib_dxf(&model, 5.0).expect("DXF");
        assert!(dxf.contains("ENTITIES"));
        assert!(dxf.contains("NERVATURE_TRASVERSALI"));
        assert!(dxf.contains("NERVATURE_LONGITUDINALI"));
        assert!(dxf.contains("1250.000000"));
        assert!(dxf.contains("200.000000"));
        assert!(dxf.ends_with("0\nEOF\n"));
    }
}
