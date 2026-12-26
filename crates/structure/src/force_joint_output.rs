// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Open drawing and geometric report exports for end-plate joints. Drawing units are millimetres.

use crate::i18n::{tr, trf};
use crate::{
    AnchorBondCheck, BlockTearCheck, BoltInteractionCheck, BoltShearCheck, BoltTensionCheck, ConnectorData, ConnectorKind, ForceJointCheckSelection,
    ForceJointData, ForceJointPlateShape, NetSectionCheck, PlateBearingCheck, PlatePunchingCheck, TStubCheck, TStubData, TStubFailureMode, WeldData,
    WeldGroupCheck, WeldOpeningData,
};
use bimopen_structure_norm_api::{Answer, NormPlugin};
use std::fmt::Write as _;

fn millimetres(value: f64) -> f64 {
    value * 1000.0
}

fn weld_segments(data: &ForceJointData) -> Vec<([f64; 2], [f64; 2], &WeldData)> {
    if data.full_penetration || data.plate_shape != ForceJointPlateShape::Rectangular {
        return Vec::new();
    }
    let x = data.dimensions[0] * 0.5;
    let y = data.dimensions[1] * 0.5;
    let corners = [[-x, -y], [x, -y], [x, y], [-x, y]];
    data.welds
        .iter()
        .filter(|weld| weld.side < 4)
        .map(|weld| {
            let a = corners[weld.side];
            let b = corners[(weld.side + 1) % 4];
            let point = |fraction: f64| [a[0] + (b[0] - a[0]) * fraction, a[1] + (b[1] - a[1]) * fraction];
            (point(weld.start), point(weld.end), weld)
        })
        .collect()
}

struct TStubLayout<'a> {
    x: f64,
    y: f64,
    data: &'a TStubData,
}

fn t_stub_layout(data: &ForceJointData) -> Vec<TStubLayout<'_>> {
    let stubs = &data.t_stubs;
    if stubs.is_empty() {
        return Vec::new();
    }
    let plate_width = data.dimensions[0];
    let plate_height = if data.plate_shape == ForceJointPlateShape::Rectangular { data.dimensions[1] } else { data.dimensions[0] };
    let gap = plate_width.max(plate_height) * 0.15;
    let total_width = stubs.iter().map(|stub| stub.flange_width).sum::<f64>() + gap * (stubs.len() - 1) as f64;
    let max_web = stubs.iter().map(|stub| stub.web_height).fold(0.0, f64::max);
    let max_flange = stubs.iter().map(|stub| stub.flange_thickness).fold(0.0, f64::max);
    let mut x = -total_width * 0.5;
    let y = plate_height * 0.5 + gap + max_web + max_flange * 0.5;
    stubs
        .iter()
        .map(|stub| {
            let layout = TStubLayout { x, y, data: stub };
            x += stub.flange_width + gap;
            layout
        })
        .collect()
}

fn t_stub_content_width(data: &ForceJointData) -> f64 {
    let stubs = &data.t_stubs;
    if stubs.is_empty() {
        return data.dimensions[0];
    }
    let gap = data.dimensions[0].max(data.dimensions[1]) * 0.15;
    (stubs.iter().map(|stub| stub.flange_width).sum::<f64>() + gap * (stubs.len() - 1) as f64).max(data.dimensions[0])
}

fn t_stub_content_height(data: &ForceJointData) -> f64 {
    let stubs = &data.t_stubs;
    if stubs.is_empty() {
        return 0.0;
    }
    let gap = data.dimensions[0].max(data.dimensions[1]) * 0.15;
    gap + stubs.iter().map(|stub| stub.web_height).fold(0.0, f64::max) + stubs.iter().map(|stub| stub.flange_thickness).fold(0.0, f64::max)
}

fn svg_rect(output: &mut String, x: f64, y: f64, width: f64, height: f64, color: &str) {
    let _ = write!(
        output,
        "<rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2.000\"/>",
        millimetres(x),
        millimetres(y),
        millimetres(width),
        millimetres(height),
        color
    );
}

fn svg_line(output: &mut String, a: [f64; 2], b: [f64; 2], width: f64, color: &str) {
    let _ = write!(
        output,
        "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"{}\" stroke-width=\"{:.3}\"/>",
        millimetres(a[0]),
        millimetres(a[1]),
        millimetres(b[0]),
        millimetres(b[1]),
        color,
        millimetres(width)
    );
}

fn svg_circle(output: &mut String, center: [f64; 2], radius: f64, color: &str, fill: &str) {
    let _ = write!(
        output,
        "<circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"{:.3}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.800\"/>",
        millimetres(center[0]),
        millimetres(center[1]),
        millimetres(radius),
        fill,
        color
    );
}

fn svg_slot(output: &mut String, opening: &WeldOpeningData) {
    let _ = write!(
        output,
        "<rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" rx=\"{:.3}\" fill=\"none\" stroke=\"#d08020\" stroke-width=\"2.000\" transform=\"rotate({:.3} {:.3} {:.3})\"/>",
        millimetres(opening.position[0] - opening.length * 0.5),
        millimetres(opening.position[1] - opening.diameter * 0.5),
        millimetres(opening.length),
        millimetres(opening.diameter),
        millimetres(opening.diameter * 0.5),
        opening.angle.to_degrees(),
        millimetres(opening.position[0]),
        millimetres(opening.position[1])
    );
}

pub fn force_joint_svg(data: &ForceJointData, connector: &ConnectorData, norm: &dyn NormPlugin) -> Answer<String> {
    let hole = data.hole_diameter(connector, norm)?;
    let width = data.dimensions[0];
    let height = if data.plate_shape == ForceJointPlateShape::Rectangular { data.dimensions[1] } else { data.dimensions[0] };
    let margin = width.max(height) * 0.15;
    let view_x = -t_stub_content_width(data) * 0.5 - margin;
    let view_y = -height * 0.5 - margin;
    let view_width = t_stub_content_width(data) + 2.0 * margin;
    let view_height = height + 2.0 * margin + t_stub_content_height(data);
    let mut output = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{:.3} {:.3} {:.3} {:.3}\" width=\"{:.3}mm\" height=\"{:.3}mm\">",
        millimetres(view_x),
        millimetres(view_y),
        millimetres(view_width),
        millimetres(view_height),
        millimetres(view_width),
        millimetres(view_height)
    );
    let _ = write!(
        output,
        "<rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" fill=\"#ffffff\"/>",
        millimetres(view_x),
        millimetres(view_y),
        millimetres(view_width),
        millimetres(view_height)
    );
    match data.plate_shape {
        ForceJointPlateShape::Rectangular => {
            let _ = write!(
                output,
                "<rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" fill=\"none\" stroke=\"#14becc\" stroke-width=\"2.000\"/>",
                -millimetres(width) * 0.5,
                -millimetres(height) * 0.5,
                millimetres(width),
                millimetres(height)
            );
        }
        ForceJointPlateShape::Circular => svg_circle(&mut output, [0.0, 0.0], width * 0.5, "#14becc", "none"),
        ForceJointPlateShape::Annular => {
            svg_circle(&mut output, [0.0, 0.0], width * 0.5, "#14becc", "none");
            svg_circle(&mut output, [0.0, 0.0], data.dimensions[1] * 0.5, "#14becc", "none");
        }
    }
    for (a, b, weld) in weld_segments(data) {
        svg_line(&mut output, a, b, weld.thickness, "#d08020");
    }
    if !data.full_penetration && data.plate_shape == ForceJointPlateShape::Rectangular {
        for opening in &data.weld_openings {
            match opening.kind {
                crate::WeldOpeningKind::Plug => svg_circle(&mut output, opening.position, opening.diameter * 0.5, "#d08020", "none"),
                crate::WeldOpeningKind::Slot => svg_slot(&mut output, opening),
            }
        }
    }
    for rib in &data.ribs {
        let (a, b) = data.rib_segment(rib);
        svg_line(&mut output, a, b, rib.thickness, "#14becc");
    }
    for layout in t_stub_layout(data) {
        let stub = layout.data;
        svg_rect(&mut output, layout.x, layout.y - stub.flange_thickness * 0.5, stub.flange_width, stub.flange_thickness, "#14becc");
        svg_rect(
            &mut output,
            layout.x + (stub.flange_width - stub.web_thickness) * 0.5,
            layout.y + stub.flange_thickness * 0.5,
            stub.web_thickness,
            stub.web_height,
            "#14becc",
        );
        for direction in [-1.0, 1.0] {
            let center = layout.x + stub.flange_width * 0.5 + direction * stub.bolt_gauge * 0.5;
            svg_circle(&mut output, [center, layout.y], hole * 0.5, "#8a98a6", "none");
            svg_circle(&mut output, [center, layout.y], connector.diameter * 0.5, "#f0a52d", "#f0a52d");
        }
    }
    for bolt in data.bolt_positions() {
        svg_circle(&mut output, [bolt.x, bolt.y], hole * 0.5, "#8a98a6", "none");
        svg_circle(&mut output, [bolt.x, bolt.y], connector.diameter * 0.5, "#f0a52d", "#f0a52d");
    }
    output.push_str("</svg>");
    Ok(output)
}

fn dxf_pair(output: &mut String, code: usize, value: impl std::fmt::Display) {
    let _ = writeln!(output, "{code}\n{value}");
}

fn dxf_line(output: &mut String, a: [f64; 2], b: [f64; 2], layer: &str) {
    dxf_pair(output, 0, "LINE");
    dxf_pair(output, 8, layer);
    dxf_pair(output, 10, format!("{:.6}", millimetres(a[0])));
    dxf_pair(output, 20, format!("{:.6}", millimetres(a[1])));
    dxf_pair(output, 11, format!("{:.6}", millimetres(b[0])));
    dxf_pair(output, 21, format!("{:.6}", millimetres(b[1])));
}

fn dxf_rect(output: &mut String, x: f64, y: f64, width: f64, height: f64, layer: &str) {
    let corners = [[x, y], [x + width, y], [x + width, y + height], [x, y + height]];
    for edge in 0..4 {
        dxf_line(output, corners[edge], corners[(edge + 1) % 4], layer);
    }
}

fn dxf_circle(output: &mut String, center: [f64; 2], radius: f64, layer: &str) {
    dxf_pair(output, 0, "CIRCLE");
    dxf_pair(output, 8, layer);
    dxf_pair(output, 10, format!("{:.6}", millimetres(center[0])));
    dxf_pair(output, 20, format!("{:.6}", millimetres(center[1])));
    dxf_pair(output, 40, format!("{:.6}", millimetres(radius)));
}

fn dxf_slot(output: &mut String, opening: &WeldOpeningData) {
    let centers = opening.centers();
    let radius = opening.diameter * 0.5;
    let normal = [-opening.angle.sin(), opening.angle.cos()];
    for sign in [-1.0, 1.0] {
        let a = [centers[0][0] + sign * normal[0] * radius, centers[0][1] + sign * normal[1] * radius];
        let b = [centers[1][0] + sign * normal[0] * radius, centers[1][1] + sign * normal[1] * radius];
        dxf_line(output, a, b, "WELDS");
    }
    for (center, start) in [(centers[1], opening.angle - std::f64::consts::FRAC_PI_2), (centers[0], opening.angle + std::f64::consts::FRAC_PI_2)] {
        let points: Vec<[f64; 2]> = (0..=16)
            .map(|step| {
                let angle = start + step as f64 * std::f64::consts::PI / 16.0;
                [center[0] + radius * angle.cos(), center[1] + radius * angle.sin()]
            })
            .collect();
        for pair in points.windows(2) {
            dxf_line(output, pair[0], pair[1], "WELDS");
        }
    }
}

pub fn force_joint_dxf(data: &ForceJointData, connector: &ConnectorData, norm: &dyn NormPlugin) -> Answer<String> {
    let hole = data.hole_diameter(connector, norm)?;
    let mut output = String::new();
    dxf_pair(&mut output, 0, "SECTION");
    dxf_pair(&mut output, 2, "ENTITIES");
    match data.plate_shape {
        ForceJointPlateShape::Rectangular => {
            let x = data.dimensions[0] * 0.5;
            let y = data.dimensions[1] * 0.5;
            let corners = [[-x, -y], [x, -y], [x, y], [-x, y]];
            for edge in 0..4 {
                dxf_line(&mut output, corners[edge], corners[(edge + 1) % 4], "PLATE");
            }
        }
        ForceJointPlateShape::Circular => dxf_circle(&mut output, [0.0, 0.0], data.dimensions[0] * 0.5, "PLATE"),
        ForceJointPlateShape::Annular => {
            dxf_circle(&mut output, [0.0, 0.0], data.dimensions[0] * 0.5, "PLATE");
            dxf_circle(&mut output, [0.0, 0.0], data.dimensions[1] * 0.5, "PLATE");
        }
    }
    for (a, b, _) in weld_segments(data) {
        dxf_line(&mut output, a, b, "WELDS");
    }
    if !data.full_penetration && data.plate_shape == ForceJointPlateShape::Rectangular {
        for opening in &data.weld_openings {
            match opening.kind {
                crate::WeldOpeningKind::Plug => dxf_circle(&mut output, opening.position, opening.diameter * 0.5, "WELDS"),
                crate::WeldOpeningKind::Slot => dxf_slot(&mut output, opening),
            }
        }
    }
    for rib in &data.ribs {
        let (a, b) = data.rib_segment(rib);
        dxf_line(&mut output, a, b, "RIBS");
    }
    for layout in t_stub_layout(data) {
        let stub = layout.data;
        dxf_rect(&mut output, layout.x, layout.y - stub.flange_thickness * 0.5, stub.flange_width, stub.flange_thickness, "T-STUB");
        dxf_rect(
            &mut output,
            layout.x + (stub.flange_width - stub.web_thickness) * 0.5,
            layout.y + stub.flange_thickness * 0.5,
            stub.web_thickness,
            stub.web_height,
            "T-STUB",
        );
        for direction in [-1.0, 1.0] {
            let center = layout.x + stub.flange_width * 0.5 + direction * stub.bolt_gauge * 0.5;
            dxf_circle(&mut output, [center, layout.y], hole * 0.5, "HOLES");
            dxf_circle(&mut output, [center, layout.y], connector.diameter * 0.5, "BOLTS");
        }
    }
    for bolt in data.bolt_positions() {
        dxf_circle(&mut output, [bolt.x, bolt.y], hole * 0.5, "HOLES");
        dxf_circle(&mut output, [bolt.x, bolt.y], connector.diameter * 0.5, "BOLTS");
    }
    dxf_pair(&mut output, 0, "ENDSEC");
    dxf_pair(&mut output, 0, "EOF");
    Ok(output)
}

fn escape(value: &str) -> String {
    value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn write_notice(output: &mut String, text: &str) {
    let _ = write!(output, "<p class=\"notice\">{}</p>", escape(text));
}

fn row(output: &mut String, label: &str, value: &str) {
    let _ = write!(output, "<tr><th>{}</th><td>{}</td></tr>", escape(label), escape(value));
}

fn row_value(output: &mut String, label: &'static str, value: &str) {
    row(output, &trf(label, &[("value", &value)]), value);
}

fn row_name(output: &mut String, label: &'static str, name: &str) {
    row(output, &trf(label, &[("name", &name)]), name);
}

pub struct ForceJointCheckReport<'a> {
    pub member: &'a str,
    pub case: &'a str,
    pub total_shear: f64,
    pub total_tension: f64,
    pub shear: BoltShearCheck,
    pub tension: BoltTensionCheck,
    pub interaction: Option<BoltInteractionCheck>,
    pub bearing: Option<PlateBearingCheck>,
    pub weld: Option<WeldGroupCheck>,
    pub net_section: NetSectionCheck,
    pub punching: PlatePunchingCheck,
    pub t_stub: Option<TStubCheck>,
    pub block_tear: Option<BlockTearCheck>,
    pub anchor_bond: Option<AnchorBondCheck>,
    pub support_compression: Option<crate::SupportCompressionCheck>,
    pub rib_shear: Option<crate::RibShearCheck>,
    pub base_plate_bending: Option<crate::BasePlateBendingCheck>,
    pub compression_member: &'a str,
    pub selection: ForceJointCheckSelection,
}

pub fn force_joint_html(data: &ForceJointData, connector: &ConnectorData, node_name: &str, material_name: &str, norm: &dyn NormPlugin) -> String {
    force_joint_html_with_checks(data, connector, node_name, material_name, None, norm)
}

pub fn force_joint_html_with_checks(
    data: &ForceJointData,
    connector: &ConnectorData,
    node_name: &str,
    material_name: &str,
    checks: Option<ForceJointCheckReport>,
    norm: &dyn NormPlugin,
) -> String {
    let rtl = crate::i18n::lang().rtl();
    let mut output = format!(
        "<!doctype html><html lang=\"{}\" dir=\"{}\"><head><meta charset=\"utf-8\"><title>{}</title><style>body{{font-family:sans-serif;max-width:1100px;margin:2rem auto;color:#172133}}h1,h2{{color:#08aaba}}table{{border-collapse:collapse;width:100%;margin-bottom:1.5rem}}th,td{{border:1px solid #ccd5dc;padding:.35rem;text-align:start}}th{{background:#eef2f5}}.notice{{padding:1rem;background:#fff4d6;border:1px solid #c90}}svg{{max-width:100%;height:auto;border:1px solid #e2e7ec}}@media print{{body{{margin:0}}}}</style></head><body>",
        crate::i18n::lang().code(),
        if rtl { "rtl" } else { "ltr" },
        escape(&trf("Relazione geometrica: {name}", &[("name", &data.name)]))
    );
    let _ = write!(output, "<h1>{}</h1>", escape(&trf("Relazione geometrica: {name}", &[("name", &data.name)])));
    let notice = if checks.is_some() {
        trf("Relazione geometrica e verifiche {code} disponibili; gli altri componenti non sono verificati.", &[("code", &text_of_joints(norm))])
    } else {
        tr("Documento geometrico: le verifiche normative dei componenti non sono eseguite.").into()
    };
    write_notice(&mut output, &notice);
    if let (None, Some(refusal)) = (&checks, refused_bolts(data, connector, norm)) {
        write_notice(&mut output, &refusal);
    }
    if connector.kind != ConnectorKind::Bolt {
        write_notice(&mut output, tr("Tirafondi: estrazione solo per aderenza; rifollamento non è simulato."));
    }
    output.push_str("<table><tbody>");
    row_value(&mut output, "Nome unione", &data.name);
    row_value(&mut output, "Nodo", node_name);
    row_value(&mut output, "Collegamento", &format!("{} · {}", connector.name, connector.class));
    row_value(&mut output, "Materiale piastra", material_name);
    row(
        &mut output,
        tr("Forma della piastra"),
        match data.plate_shape {
            ForceJointPlateShape::Rectangular => tr("Rettangolare"),
            ForceJointPlateShape::Circular => tr("Circolare"),
            ForceJointPlateShape::Annular => tr("Corona circolare"),
        },
    );
    if data.plate_shape == ForceJointPlateShape::Rectangular {
        row(&mut output, tr("Lati della piastra [mm]"), &format!("{:.3} × {:.3}", millimetres(data.dimensions[0]), millimetres(data.dimensions[1])));
    } else {
        row(&mut output, tr("Diametro della piastra [mm]"), &format!("{:.3}", millimetres(data.dimensions[0])));
        if data.plate_shape == ForceJointPlateShape::Annular {
            row(&mut output, tr("Diametro del vuoto [mm]"), &format!("{:.3}", millimetres(data.dimensions[1])));
        }
    }
    row_value(&mut output, "Spessore piastra [mm]", &format!("{:.3}", millimetres(data.thickness)));
    row_value(
        &mut output,
        "Gioco del foro [mm]",
        &data.hole_diameter(connector, norm).map_or_else(|_| "-".into(), |hole| format!("{:.3}", millimetres(hole - connector.diameter))),
    );
    let bolt_count = data.bolt_positions().len();
    row(&mut output, &trf("{count} bulloni", &[("count", &bolt_count)]), &bolt_count.to_string());
    output.push_str("</tbody></table>");
    let _ = write!(output, "<h2>{}</h2>", tr("Disegno esecutivo"));
    match force_joint_svg(data, connector, norm) {
        Ok(drawing) => output.push_str(&drawing),
        Err(refusal) => write_notice(&mut output, &refusal.to_string()),
    }
    let _ = write!(output, "<h2>{}</h2>", tr("Mezzi di unione"));
    output.push_str("<table><thead><tr><th>N</th><th>X [mm]</th><th>Y [mm]</th></tr></thead><tbody>");
    for (index, bolt) in data.bolt_positions().iter().enumerate() {
        let _ = write!(output, "<tr><td>{}</td><td>{:.3}</td><td>{:.3}</td></tr>", index + 1, millimetres(bolt.x), millimetres(bolt.y));
    }
    output.push_str("</tbody></table>");
    let _ = write!(output, "<h2>{}</h2>", tr("Saldature"));
    if data.full_penetration {
        let _ = write!(output, "<p>{}</p>", tr("Saldatura a piena penetrazione"));
    } else {
        output.push_str("<table><thead><tr><th>N</th><th>");
        output.push_str(tr("Penetrazione [mm]"));
        output.push_str("</th><th>");
        output.push_str(tr("Spessore [mm]"));
        output.push_str("</th><th>");
        output.push_str(tr("Inizio cordone [%]"));
        output.push_str("</th><th>");
        output.push_str(tr("Fine cordone [%]"));
        output.push_str("</th></tr></thead><tbody>");
        for (index, weld) in data.welds.iter().enumerate() {
            let _ = write!(
                output,
                "<tr><td>{}</td><td>{:.3}</td><td>{:.3}</td><td>{:.3}</td><td>{:.3}</td></tr>",
                index + 1,
                millimetres(weld.penetration),
                millimetres(weld.thickness),
                weld.start * 100.0,
                weld.end * 100.0
            );
        }
        output.push_str("</tbody></table>");
    }
    if !data.weld_openings.is_empty() {
        let _ = write!(output, "<h2>{}</h2>", tr("Aperture saldate"));
        output.push_str("<table><thead><tr><th>N</th><th>");
        output.push_str(tr("Tipo apertura"));
        output.push_str("</th><th>");
        output.push_str("X [mm]</th><th>Y [mm]</th><th>");
        output.push_str(tr("Diametro apertura [mm]"));
        output.push_str("</th><th>");
        output.push_str(tr("Lunghezza totale asola [mm]"));
        output.push_str("</th><th>");
        output.push_str(tr("Angolo asola [°]"));
        output.push_str("</th></tr></thead><tbody>");
        for (index, opening) in data.weld_openings.iter().enumerate() {
            let kind = match opening.kind {
                crate::WeldOpeningKind::Plug => tr("Bottone"),
                crate::WeldOpeningKind::Slot => tr("Asola"),
            };
            let _ = write!(
                output,
                "<tr><td>{}</td><td>{}</td><td>{:.3}</td><td>{:.3}</td><td>{:.3}</td><td>{}</td><td>{:.3}</td></tr>",
                index + 1,
                kind,
                millimetres(opening.position[0]),
                millimetres(opening.position[1]),
                millimetres(opening.diameter),
                if opening.kind == crate::WeldOpeningKind::Slot { format!("{:.3}", millimetres(opening.length)) } else { "—".into() },
                opening.angle.to_degrees()
            );
        }
        output.push_str("</tbody></table>");
    }
    let _ = write!(output, "<h2>{}</h2>", tr("Nervature"));
    output.push_str("<table><thead><tr><th>N</th><th>");
    output.push_str(tr("Distanza dal centro [mm]"));
    output.push_str("</th><th>");
    output.push_str(tr("Spessore [mm]"));
    output.push_str("</th><th>");
    output.push_str(tr("Altezza [mm]"));
    output.push_str("</th><th>");
    output.push_str(tr("Angolo [°]"));
    output.push_str("</th></tr></thead><tbody>");
    for (index, rib) in data.ribs.iter().enumerate() {
        let _ = write!(
            output,
            "<tr><td>{}</td><td>{:.3}</td><td>{:.3}</td><td>{:.3}</td><td>{:.3}</td></tr>",
            index + 1,
            millimetres(rib.position),
            millimetres(rib.thickness),
            millimetres(rib.height),
            rib.angle.to_degrees()
        );
    }
    output.push_str("</tbody></table>");
    if !data.t_stubs.is_empty() {
        let _ = write!(output, "<h2>{}</h2>", tr("Elementi T-STUB"));
        output.push_str("<table><thead><tr><th>N</th><th>");
        output.push_str(
            "B [mm]</th><th>tf [mm]</th><th>h [mm]</th><th>tw [mm]</th><th>g [mm]</th><th>e [mm]</th><th>Leff,1 [mm]</th><th>Leff,2 [mm]</th></tr></thead><tbody>",
        );
        for (index, stub) in data.t_stubs.iter().enumerate() {
            let _ = write!(
                output,
                "<tr><td>{}</td><td>{:.3}</td><td>{:.3}</td><td>{:.3}</td><td>{:.3}</td><td>{:.3}</td><td>{:.3}</td><td>{:.3}</td><td>{:.3}</td></tr>",
                index + 1,
                millimetres(stub.flange_width),
                millimetres(stub.flange_thickness),
                millimetres(stub.web_height),
                millimetres(stub.web_thickness),
                millimetres(stub.bolt_gauge),
                millimetres(stub.edge_distance),
                millimetres(stub.effective_length),
                millimetres(stub.effective_length_mode_2)
            );
        }
        output.push_str("</tbody></table>");
    }
    if let Some(report) = checks {
        output.push_str(&force_joint_check_fragment(data, connector, &report, norm));
    }
    output.push_str("</body></html>");
    output
}

/// The text that the code follows for joints, or the code itself.
pub(crate) fn text_of_joints(norm: &dyn NormPlugin) -> String {
    norm.steel_joint_text().unwrap_or_else(|_| norm.descriptor().name)
}

/// Why the bolts cannot stand where they are, or cannot be judged.
fn refused_bolts(data: &ForceJointData, connector: &ConnectorData, norm: &dyn NormPlugin) -> Option<String> {
    match data.validate_bolts(connector, norm) {
        Ok(placed) => placed.err().map(|error| error.message()),
        Err(refusal) => Some(refusal.to_string()),
    }
}

/// The checks of the joint, starting from the position of the bolts: a refused one leaves the joint unsatisfied.
pub fn force_joint_check_fragment(data: &ForceJointData, connector: &ConnectorData, report: &ForceJointCheckReport, norm: &dyn NormPlugin) -> String {
    let selection = report.selection;
    let refused = refused_bolts(data, connector, norm);
    let mut output = String::new();
    let _ = write!(output, "<h2>{}</h2>", escape(&trf("Verifiche {code}", &[("code", &text_of_joints(norm))])));
    if let Some(refusal) = &refused {
        write_notice(&mut output, refusal);
    }
    output.push_str("<table><tbody>");
    row_name(&mut output, "Asta governante: {name}", report.member);
    row_name(&mut output, "Condizione: {name}", report.case);
    if selection.plate_shear || selection.shear || selection.bearing || selection.weld || selection.block_tear || selection.rib_shear {
        row_value(&mut output, "Taglio totale: {value} kN", &format!("{:.3}", report.total_shear / 1000.0));
    }
    if selection.shear {
        let value = format!("{:.3}", report.shear.shear_per_bolt / 1000.0);
        let label = if selection.anchor_shear {
            trf("Taglio per tirafondo: {value} kN", &[("value", &value)])
        } else {
            trf("Taglio per bullone: {value} kN", &[("value", &value)])
        };
        row(&mut output, &label, &value);
        row_value(&mut output, "Resistenza Fv,Rd: {value} kN", &format!("{:.3}", report.shear.resistance / 1000.0));
    }
    if selection.tension || selection.gross_tension || selection.net_section || selection.punching || report.t_stub.is_some() {
        row_value(&mut output, "Trazione totale: {value} kN", &format!("{:.3}", report.total_tension / 1000.0));
    }
    if selection.tension || selection.punching {
        let value = format!("{:.3}", report.tension.tension_per_bolt / 1000.0);
        let label = if selection.anchor {
            trf("Trazione per tirafondo: {value} kN", &[("value", &value)])
        } else {
            trf("Trazione per bullone: {value} kN", &[("value", &value)])
        };
        row(&mut output, &label, &value);
    }
    if selection.tension {
        row_value(&mut output, "Resistenza Ft,Rd: {value} kN", &format!("{:.3}", report.tension.resistance / 1000.0));
    }
    if let Some(bearing) = report.bearing {
        row_value(&mut output, "Resistenza Fb,Rd: {value} kN", &format!("{:.3}", bearing.resistance / 1000.0));
        row_value(&mut output, "Utilizzo rifollamento: {value}", &format!("{:.3}", bearing.utilization));
    }
    if let Some(weld) = report.weld {
        let mode = match weld.mode {
            crate::WeldCheckMode::Fillet => None,
            crate::WeldCheckMode::FullPenetrationNetTension => Some(tr("Completo ripristino: trazione netta")),
            crate::WeldCheckMode::FullPenetrationGrossTension => Some(tr("Completo ripristino: trazione lorda")),
            crate::WeldCheckMode::FullPenetrationNetShear => Some(tr("Completo ripristino: taglio netto")),
            crate::WeldCheckMode::FullPenetrationGrossShear => Some(tr("Completo ripristino: taglio lordo")),
        };
        if let Some(mode) = mode {
            row_value(&mut output, "Saldatura a piena penetrazione", mode);
        }
        row_value(&mut output, "Resistenza Fw,Rd: {value} kN", &format!("{:.3}", weld.resistance / 1000.0));
        if weld.mode == crate::WeldCheckMode::Fillet {
            row_value(&mut output, "Area di gola: {value} mm²", &format!("{:.3}", weld.throat_area * 1.0e6));
            if weld.opening_count > 0 {
                row(&mut output, &trf("Aperture saldate: {count}", &[("count", &weld.opening_count)]), &weld.opening_count.to_string());
                row_value(&mut output, "Area aperture saldate: {value} mm²", &format!("{:.3}", weld.opening_area * 1.0e6));
            }
        }
        row_value(&mut output, "Utilizzo saldature: {value}", &format!("{:.3}", weld.utilization));
    }
    if selection.net_section || selection.net_shear {
        row_value(&mut output, "Area netta: {value} mm²", &format!("{:.3}", report.net_section.net_area * 1.0e6));
    }
    if selection.net_section {
        row_value(&mut output, "Resistenza Nnet,Rd: {value} kN", &format!("{:.3}", report.net_section.resistance / 1000.0));
        row_value(&mut output, "Utilizzo sezione netta: {value}", &format!("{:.3}", report.net_section.utilization));
    }
    if selection.gross_tension {
        row_value(&mut output, "Resistenza Npl,Rd: {value} kN", &format!("{:.3}", report.net_section.yield_resistance / 1000.0));
        row_value(&mut output, "Utilizzo snervamento sezione lorda: {value}", &format!("{:.3}", report.net_section.yield_utilization));
    }
    if selection.net_shear {
        row_value(&mut output, "Resistenza Vnet,Rd: {value} kN", &format!("{:.3}", report.net_section.net_shear_resistance / 1000.0));
        row_value(&mut output, "Utilizzo taglio sezione netta: {value}", &format!("{:.3}", report.net_section.net_shear_utilization));
    }
    if selection.plate_shear {
        row_value(&mut output, "Resistenza Vpl,Rd: {value} kN", &format!("{:.3}", report.net_section.gross_shear_resistance / 1000.0));
        row_value(&mut output, "Utilizzo taglio sezione lorda: {value}", &format!("{:.3}", report.net_section.gross_shear_utilization));
    }
    if selection.punching {
        row_value(&mut output, "Diametro medio dm: {value} mm", &format!("{:.3}", millimetres(report.punching.diameter)));
        row_value(&mut output, "Resistenza Bp,Rd: {value} kN", &format!("{:.3}", report.punching.resistance / 1000.0));
        row_value(&mut output, "Utilizzo punzonamento: {value}", &format!("{:.3}", report.punching.utilization));
    }
    if let Some(t_stub) = report.t_stub {
        let mode = match t_stub.mode {
            TStubFailureMode::Mode1 => 1,
            TStubFailureMode::Mode2 => 2,
            TStubFailureMode::Mode3 => 3,
        };
        row_value(&mut output, "Trazione per T-STUB: {value} kN", &format!("{:.3}", t_stub.demand / 1000.0));
        row(&mut output, &trf("Meccanismo T-STUB: {mode}", &[("mode", &mode)]), &mode.to_string());
        let index = t_stub.governing_stub + 1;
        row(&mut output, &trf("T-STUB governante: {index}", &[("index", &index)]), &index.to_string());
        row_value(&mut output, "Resistenza T-STUB: {value} kN", &format!("{:.3}", t_stub.resistance / 1000.0));
        let values = format!("{:.3} / {:.3} / {:.3}", t_stub.mode_1_resistance / 1000.0, t_stub.mode_2_resistance / 1000.0, t_stub.mode_3_resistance / 1000.0);
        let label = trf(
            "Resistenze Ft,1 / Ft,2 / Ft,3: {v1} / {v2} / {v3} kN",
            &[
                ("v1", &format!("{:.3}", t_stub.mode_1_resistance / 1000.0)),
                ("v2", &format!("{:.3}", t_stub.mode_2_resistance / 1000.0)),
                ("v3", &format!("{:.3}", t_stub.mode_3_resistance / 1000.0)),
            ],
        );
        row(&mut output, &label, &values);
        row_value(&mut output, "Utilizzo T-STUB: {value}", &format!("{:.3}", t_stub.utilization));
    }
    if let Some(block_tear) = report.block_tear {
        row_value(&mut output, "Area tesa Ant: {value} mm²", &format!("{:.3}", block_tear.tension_area * 1.0e6));
        row_value(&mut output, "Area di taglio Anv: {value} mm²", &format!("{:.3}", block_tear.shear_area * 1.0e6));
        row_value(&mut output, "Resistenza Veff,2,Rd: {value} kN", &format!("{:.3}", block_tear.resistance / 1000.0));
        row_value(&mut output, "Utilizzo strappo di blocco: {value}", &format!("{:.3}", block_tear.utilization));
    }
    if let Some(anchor_bond) = report.anchor_bond {
        row_value(&mut output, "Resistenza di aderenza Nb,Rd: {value} kN", &format!("{:.3}", anchor_bond.resistance / 1000.0));
        row_value(&mut output, "Utilizzo estrazione: {value}", &format!("{:.3}", anchor_bond.utilization));
    }
    if let Some(support_compression) = report.support_compression {
        row_name(&mut output, "Asta per compressione: {name}", report.compression_member);
        row_value(&mut output, "Compressione totale: {value} kN", &format!("{:.3}", support_compression.axial_compression / 1000.0));
        row_value(&mut output, "Resistenza a compressione Nc,Rd: {value} kN", &format!("{:.3}", support_compression.resistance / 1000.0));
        row_value(&mut output, "Utilizzo compressione: {value}", &format!("{:.3}", support_compression.utilization));
    }
    if let Some(rib_shear) = report.rib_shear {
        row(&mut output, &trf("Nervature attive: {count}", &[("count", &rib_shear.active_ribs)]), &rib_shear.active_ribs.to_string());
        row_value(&mut output, "Area di taglio delle nervature: {value} mm²", &format!("{:.3}", rib_shear.shear_area * 1.0e6));
        row_value(&mut output, "Resistenza a taglio delle nervature: {value} kN", &format!("{:.3}", rib_shear.resistance / 1000.0));
        row_value(&mut output, "Utilizzo taglio nervature: {value}", &format!("{:.3}", rib_shear.utilization));
    }
    if let Some(base_plate_bending) = report.base_plate_bending {
        row_value(&mut output, "Sbalzo della piastra: {value} mm", &format!("{:.3}", base_plate_bending.cantilever * 1000.0));
        row_value(&mut output, "Spessore richiesto: {value} mm", &format!("{:.3}", base_plate_bending.required_thickness * 1000.0));
        row_value(&mut output, "Spessore disponibile: {value} mm", &format!("{:.3}", base_plate_bending.thickness * 1000.0));
        row_value(&mut output, "Utilizzo flessione piastra: {value}", &format!("{:.3}", base_plate_bending.utilization));
    }
    let mut utilization = match (selection.shear, selection.tension) {
        (true, true) => report.interaction.map_or(report.shear.utilization.max(report.tension.utilization), |interaction| interaction.interaction),
        (true, false) => report.shear.utilization,
        (false, true) => report.tension.utilization,
        (false, false) => 0.0,
    };
    if let Some(bearing) = report.bearing {
        utilization = utilization.max(bearing.utilization);
    }
    if let Some(weld) = report.weld {
        utilization = utilization.max(weld.utilization);
    }
    if selection.net_section {
        utilization = utilization.max(report.net_section.utilization);
    }
    if selection.gross_tension {
        utilization = utilization.max(report.net_section.yield_utilization);
    }
    if selection.net_shear {
        utilization = utilization.max(report.net_section.net_shear_utilization);
    }
    if selection.plate_shear {
        utilization = utilization.max(report.net_section.gross_shear_utilization);
    }
    if selection.punching {
        utilization = utilization.max(report.punching.utilization);
    }
    if let Some(t_stub) = report.t_stub {
        utilization = utilization.max(t_stub.utilization);
    }
    if let Some(block_tear) = report.block_tear {
        utilization = utilization.max(block_tear.utilization);
    }
    if let Some(anchor_bond) = report.anchor_bond {
        utilization = utilization.max(anchor_bond.utilization);
    }
    if let Some(support_compression) = report.support_compression {
        utilization = utilization.max(support_compression.utilization);
    }
    if let Some(rib_shear) = report.rib_shear {
        utilization = utilization.max(rib_shear.utilization);
    }
    if let Some(base_plate_bending) = report.base_plate_bending {
        utilization = utilization.max(base_plate_bending.utilization);
    }
    if let Some(interaction) = report.interaction {
        row_value(&mut output, "Utilizzo: {value}", &format!("{:.3}", interaction.interaction));
    }
    let outcome = if utilization <= 1.0 && refused.is_none() { tr("Soddisfatta") } else { tr("Non soddisfatta") };
    row(&mut output, &trf("Esito: {result}", &[("result", &outcome)]), outcome);
    output.push_str("</tbody></table>");
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BoltPosition, ForceJointVerificationError, JointRibData, WeldOpeningData};
    use bimopen_structure_norm_eurocode::Eurocode;
    use bimopen_structure_norm_ntc2018::Ntc2018;
    use bimopen_structure_norm_sample::SampleCode;

    #[test]
    fn drawings_use_real_plate_hole_and_rib_dimensions() {
        let mut data = ForceJointData::sample();
        data.ribs.push(JointRibData { position: 0.0, thickness: 0.010, height: 0.10, angle: 0.0 });
        let svg = force_joint_svg(&data, &ConnectorData::sample(), &Ntc2018).expect("covered");
        assert!(svg.contains("width=\"400.000\" height=\"400.000\""));
        assert!(svg.contains("r=\"11.000\""));
        assert!(svg.contains("stroke-width=\"10.000\""));
        let dxf = force_joint_dxf(&data, &ConnectorData::sample(), &Ntc2018).expect("covered");
        assert!(dxf.contains("PLATE"));
        assert!(dxf.contains("HOLES"));
        assert!(dxf.contains("RIBS"));
        assert!(dxf.contains("40\n11.000000"));
    }

    #[test]
    fn plug_and_slot_geometry_reaches_svg_dxf_and_html() {
        let mut data = ForceJointData::sample();
        data.welds.clear();
        data.weld_openings.push(WeldOpeningData { position: [-0.12, 0.0], ..WeldOpeningData::sample() });
        data.weld_openings.push(WeldOpeningData {
            kind: crate::WeldOpeningKind::Slot,
            position: [0.10, 0.05],
            length: 0.06,
            angle: std::f64::consts::FRAC_PI_6,
            ..WeldOpeningData::sample()
        });
        let connector = ConnectorData::sample();
        let svg = force_joint_svg(&data, &connector, &Ntc2018).expect("covered");
        assert!(svg.contains("cx=\"-120.000\" cy=\"0.000\" r=\"10.000\""));
        assert!(svg.contains("width=\"60.000\" height=\"20.000\" rx=\"10.000\""));
        assert!(svg.contains("rotate(30.000 100.000 50.000)"));
        let dxf = force_joint_dxf(&data, &connector, &Ntc2018).expect("covered");
        assert!(dxf.contains("40\n10.000000"));
        assert_eq!(dxf.matches("0\nLINE\n8\nWELDS").count(), 34);
        let html = force_joint_html(&data, &connector, "N5", "S235", &Ntc2018);
        assert!(html.contains("Aperture saldate"));
        assert!(html.contains("Lunghezza totale asola [mm]"));
        assert!(html.contains("<td>60.000</td>"));
    }

    #[test]
    fn split_welds_export_their_actual_endpoints() {
        let mut data = ForceJointData::sample();
        let part = |start, end| WeldData { thickness: 0.008, start, end, ..WeldData::default() };
        data.welds = vec![part(0.0, 0.25), part(0.25, 1.0)];
        let svg = force_joint_svg(&data, &ConnectorData::sample(), &Ntc2018).expect("covered");
        assert!(svg.contains("x1=\"-200.000\" y1=\"-200.000\" x2=\"-100.000\" y2=\"-200.000\""));
        assert!(svg.contains("x1=\"-100.000\" y1=\"-200.000\" x2=\"200.000\" y2=\"-200.000\""));
        let dxf = force_joint_dxf(&data, &ConnectorData::sample(), &Ntc2018).expect("covered");
        assert!(dxf.contains("10\n-100.000000"));
        assert!(dxf.contains("11\n-100.000000"));
        let html = force_joint_html(&data, &ConnectorData::sample(), "N5", "S235", &Ntc2018);
        assert!(html.contains("Inizio cordone [%]"));
        assert!(html.contains("Fine cordone [%]"));
        assert!(html.contains("<td>25.000</td>"));
    }

    #[test]
    fn annular_plate_exports_both_circular_boundaries() {
        let data = ForceJointData {
            plate_shape: ForceJointPlateShape::Annular,
            dimensions: [0.40, 0.20],
            radial_count: 4,
            radial_distance: 0.14,
            ..ForceJointData::sample()
        };
        let connector = ConnectorData::sample();
        let svg = force_joint_svg(&data, &connector, &Ntc2018).expect("covered");
        assert!(svg.contains("r=\"200.000\""));
        assert!(svg.contains("r=\"100.000\""));
        let dxf = force_joint_dxf(&data, &connector, &Ntc2018).expect("covered");
        assert!(dxf.contains("40\n200.000000"));
        assert!(dxf.contains("40\n100.000000"));
        let html = force_joint_html(&data, &connector, "N5", "S235", &Ntc2018);
        assert!(html.contains("Diametro del vuoto [mm]"));
        assert!(html.contains(">200.000<"));
    }

    #[test]
    fn t_stubs_are_exported_when_given() {
        let mut data = ForceJointData { t_stubs: vec![TStubData::sample()], ..ForceJointData::sample() };
        let svg = force_joint_svg(&data, &ConnectorData::sample(), &Ntc2018).expect("covered");
        assert!(svg.contains("695.000"));
        assert!(svg.contains("y=\"375.000\""));
        let dxf = force_joint_dxf(&data, &ConnectorData::sample(), &Ntc2018).expect("covered");
        assert!(dxf.contains("T-STUB"));
        assert!(dxf.contains("20\n375.000000"));
        assert!(force_joint_html(&data, &ConnectorData::sample(), "N5", "S235", &Ntc2018).contains("Leff,2 [mm]"));
        data.t_stubs.clear();
        assert!(!force_joint_dxf(&data, &ConnectorData::sample(), &Ntc2018).expect("covered").contains("T-STUB"));
        assert!(!force_joint_html(&data, &ConnectorData::sample(), "N5", "S235", &Ntc2018).contains("Leff,1 [mm]"));
    }

    #[test]
    fn report_contains_real_data_and_escapes_names() {
        let mut data = ForceJointData { name: "Joint <A> & \"B\"".into(), ..ForceJointData::sample() };
        data.bolts[0] = BoltPosition { x: 0.0, y: 0.0 };
        let html = force_joint_html(&data, &ConnectorData::sample(), "Node <N5>", "Steel & partners", &Ntc2018);
        assert!(html.contains("Joint &lt;A&gt; &amp; &quot;B&quot;"));
        assert!(html.contains("Node &lt;N5&gt;"));
        assert!(html.contains("Steel &amp; partners"));
        assert!(html.contains("Documento geometrico"));
        assert!(html.contains("<svg"));
        assert!(!html.contains("Joint <A>"));
    }

    #[test]
    fn a_refused_bolt_is_in_the_report_and_in_its_outcome() {
        let connector = ConnectorData::sample();
        let good = ForceJointData::sample();
        let mut bad = good.clone();
        bad.bolts[0] = BoltPosition { x: 0.199, y: 0.0 };
        let refusal = bad.validate_bolts(&connector, &Ntc2018).expect("covered").expect_err("on the edge").message();
        assert_eq!(good.validate_bolts(&connector, &Ntc2018).expect("covered"), Ok(()));
        assert!(!force_joint_html(&good, &connector, "N5", "S235", &Ntc2018).contains(&refusal));
        assert_eq!(force_joint_html(&bad, &connector, "N5", "S235", &Ntc2018).matches(&refusal).count(), 1);
        let checked = |data: &ForceJointData| force_joint_html_with_checks(data, &connector, "N5", "S235", Some(light_report()), &Ntc2018);
        assert!(checked(&good).contains("<td>Soddisfatta</td>"));
        let html = checked(&bad);
        assert_eq!(html.matches(&refusal).count(), 1);
        assert!(html.contains("<td>Non soddisfatta</td>") && !html.contains("<td>Soddisfatta</td>"));
    }

    /// A code that names no text for the joints gives its own name.
    #[test]
    fn the_checks_are_titled_with_the_text_of_the_code() {
        let (data, connector) = (ForceJointData::sample(), ConnectorData::sample());
        let eurocode = Eurocode::default();
        let codes: [(&dyn NormPlugin, &str); 3] = [(&Ntc2018, "EC3"), (&SampleCode, "Sample 8"), (&eurocode, &eurocode.descriptor().name)];
        for (norm, text) in codes {
            let page = force_joint_html_with_checks(&data, &connector, "N1", "S235", Some(light_report()), norm);
            assert!(page.contains(&format!("Relazione geometrica e verifiche {text} disponibili; gli altri componenti non sono verificati.")), "{page}");
            assert!(page.contains(&format!("<h2>Verifiche {text}</h2>")), "{page}");
        }
        assert_eq!(ForceJointVerificationError::NoEnabledChecks { code: "EC3".into() }.message(), "Nessuna verifica EC3 attiva per questa unione");
    }

    /// Shear alone, at half of the resistance.
    fn light_report() -> ForceJointCheckReport<'static> {
        ForceJointCheckReport {
            member: "M1",
            case: "Q",
            total_shear: 1.0e4,
            total_tension: 0.0,
            shear: BoltShearCheck { alpha_v: 0.6, gamma_m2: 1.25, shear_per_bolt: 1.0e4, resistance: 2.0e4, utilization: 0.5 },
            tension: BoltTensionCheck { alpha_t: 0.9, gamma_m2: 1.25, tension_per_bolt: 0.0, resistance: 2.0e4, utilization: 0.0 },
            interaction: None,
            bearing: None,
            weld: None,
            net_section: NetSectionCheck {
                gross_area: 1.0,
                net_area: 1.0,
                gamma_m2: 1.25,
                resistance: 1.0,
                utilization: 0.0,
                yield_resistance: 1.0,
                yield_utilization: 0.0,
                net_shear_resistance: 1.0,
                net_shear_utilization: 0.0,
                gross_shear_resistance: 1.0,
                gross_shear_utilization: 0.0,
                governing_row: 0,
            },
            punching: PlatePunchingCheck { diameter: 0.03, thickness: 0.01, gamma_m2: 1.25, resistance: 1.0, utilization: 0.0 },
            t_stub: None,
            block_tear: None,
            anchor_bond: None,
            support_compression: None,
            rib_shear: None,
            base_plate_bending: None,
            compression_member: "",
            selection: ForceJointCheckSelection {
                shear: true,
                ..ForceJointCheckSelection::from_data(&ForceJointData { checks: Default::default(), ..ForceJointData::sample() })
            },
        }
    }
}
