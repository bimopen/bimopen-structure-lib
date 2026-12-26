// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Rib sections and web panels with geometry linked to steel shear checks.

use crate::i18n::{tr, trf};
use crate::{AnalysisError, SteelShearPanel};
use bimopen_structure_norm_api::{NormPlugin, SteelFlatStiffeners};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RibData {
    /// Where along the member, from 0 to 1.
    pub start: f64,
    /// Of the rib; without one only the panel changes here.
    pub thickness: Option<f64>,
}

/// Flat stiffeners along a panel.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LongitudinalStiffener {
    /// At even distances over the height of the web.
    pub count: u32,
    pub width: f64,
    pub thickness: f64,
}

impl LongitudinalStiffener {
    /// Isl, by the code. Where they are on the web does not enter it.
    pub fn inertia(&self, norm: &dyn NormPlugin) -> Result<f64, AnalysisError> {
        let stiffeners = SteelFlatStiffeners { count: self.count, width: self.width, thickness: self.thickness };
        Ok(norm.steel_stiffeners_inertia(stiffeners)?)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RibPanelData {
    pub longitudinal: Option<LongitudinalStiffener>,
    /// Without the second moment of the stiffeners, which is of the code: see [`Self::shear_panel`].
    pub panel: SteelShearPanel,
}

impl RibPanelData {
    /// The panel for `check_steel_shear_panel`, with its stiffeners.
    pub fn shear_panel(&self, norm: &dyn NormPlugin) -> Result<SteelShearPanel, AnalysisError> {
        let longitudinal_inertia = self.longitudinal.as_ref().map_or(Ok(0.0), |stiffener| stiffener.inertia(norm))?;
        SteelShearPanel { longitudinal_inertia, ..self.panel }.completed(norm)
    }
}

/// What a panel has beyond the place where its member is cut.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RibBeyond {
    /// Of the panel past the cut (m); zero where the cut is on a rib or on a change of panel.
    pub width: f64,
    /// It ends there at a rib that is not at an end of the whole member.
    pub rib: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RibModel {
    pub sections: Vec<RibData>,
    pub panels: Vec<RibPanelData>,
    /// At the start and at the end, when this is a piece of a member that goes on.
    pub beyond: [Option<RibBeyond>; 2],
}

impl RibModel {
    pub fn uniform(section_count: usize, length: f64, thickness: f64) -> Result<Self, RibError> {
        if section_count < 2 {
            return Err(RibError::SectionCount);
        }
        let sections = (0..section_count)
            .map(|index| RibData { start: index as f64 / (section_count - 1) as f64, thickness: (index > 0 && index + 1 < section_count).then_some(thickness) })
            .collect::<Vec<_>>();
        let mut model = Self {
            sections,
            panels: (0..section_count - 1).map(|_| RibPanelData { longitudinal: None, panel: SteelShearPanel::default() }).collect(),
            beyond: [None; 2],
        };
        model.update_panel_width(length)?;
        model.validate()?;
        Ok(model)
    }

    pub fn update_panel_width(&mut self, length: f64) -> Result<(), RibError> {
        if !length.is_finite() || length <= 0.0 {
            return Err(RibError::Length);
        }
        for (index, panel) in self.panels.iter_mut().enumerate() {
            let Some([start, end]) = self.sections.get(index..index + 2).map(|ends| [ends[0], ends[1]]) else { return Err(RibError::PanelCount) };
            if end.start <= start.start {
                return Err(RibError::SectionOrder { section: index + 1 });
            }
            let ends = [(start.thickness, index == 0, self.beyond[0]), (end.thickness, index + 2 == self.sections.len(), self.beyond[1])];
            // The ribs at the two ends of the member are at its supports, and alone stiffen no panel.
            let between = ends.iter().any(|(rib, at_end, beyond)| match beyond {
                Some(beyond) if *at_end => rib.is_some() || beyond.rib,
                _ => rib.is_some() && !at_end,
            });
            let more = ends.iter().filter(|(rib, at_end, _)| *at_end && rib.is_none()).filter_map(|(_, _, beyond)| *beyond);
            panel.panel.panel_width = length * (end.start - start.start) + more.map(|beyond| beyond.width).sum::<f64>();
            panel.panel.stiffened = between || panel.longitudinal.is_some();
            panel.panel.longitudinal_stiffener_count = panel.longitudinal.as_ref().map_or(0, |stiffener| stiffener.count);
            panel.panel.longitudinal_inertia = 0.0;
        }
        Ok(())
    }

    pub fn insert_ribs_at(&mut self, length: f64, positions: &[f64], thickness: f64) -> Result<usize, RibError> {
        if !length.is_finite() || length <= 0.0 {
            return Err(RibError::Length);
        }
        self.validate()?;
        let tolerance = 1.0e-9;
        for (index, position) in positions.iter().enumerate() {
            if !position.is_finite()
                || *position < -tolerance
                || *position > length + tolerance
                || positions[..index].iter().any(|other| (other - position).abs() <= tolerance)
            {
                return Err(RibError::Position { rib: index });
            }
        }
        let mut updated = self.clone();
        for position in positions {
            let position = position.clamp(0.0, length);
            if let Some(section) = updated.sections.iter_mut().find(|section| (section.start * length - position).abs() <= tolerance) {
                section.thickness = section.thickness.or(Some(thickness));
                continue;
            }
            let index = updated.sections.iter().position(|section| section.start * length > position).ok_or(RibError::Position { rib: 0 })?;
            let panel = updated.panels[index - 1].clone();
            updated.sections.insert(index, RibData { start: position / length, thickness: Some(thickness) });
            updated.panels.insert(index, panel);
        }
        updated.update_panel_width(length)?;
        updated.validate()?;
        *self = updated;
        Ok(positions.len())
    }

    pub fn validate(&self) -> Result<(), RibError> {
        if self.sections.len() < 2 || self.panels.len() + 1 != self.sections.len() {
            return Err(RibError::PanelCount);
        }
        if self.sections.first().is_some_and(|section| section.start != 0.0) || self.sections.last().is_some_and(|section| section.start != 1.0) {
            return Err(RibError::SectionOrder { section: self.sections.len() - 1 });
        }
        for (index, section) in self.sections.iter().enumerate() {
            if !section.start.is_finite()
                || (index > 0 && section.start <= self.sections[index - 1].start)
                || section.thickness.is_some_and(|thickness| !thickness.is_finite() || thickness <= 0.0)
            {
                return Err(RibError::SectionOrder { section: index });
            }
        }
        if self.beyond.iter().flatten().any(|beyond| !beyond.width.is_finite() || beyond.width < 0.0) {
            return Err(RibError::Length);
        }
        for panel in &self.panels {
            if let Some(stiffener) = &panel.longitudinal {
                let values = [stiffener.width, stiffener.thickness];
                if !values.into_iter().all(|value| value.is_finite() && value > 0.0) || stiffener.count == 0 {
                    return Err(RibError::Longitudinal);
                }
            }
        }
        Ok(())
    }
}

impl Default for RibModel {
    fn default() -> Self {
        Self {
            sections: vec![RibData { start: 0.0, thickness: None }, RibData { start: 1.0, thickness: None }],
            panels: vec![RibPanelData { longitudinal: None, panel: SteelShearPanel::default() }],
            beyond: [None; 2],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RibError {
    SectionCount,
    SectionOrder { section: usize },
    PanelCount,
    Length,
    Longitudinal,
    Position { rib: usize },
    DrawingGeometry,
}

impl RibError {
    pub fn message(self) -> String {
        match self {
            Self::SectionCount => tr("Servono almeno due sezioni per definire un pannello").to_string(),
            Self::SectionOrder { section } => trf("Sezione {section}: quota o spessore non valido", &[("section", &(section + 1))]).to_string(),
            Self::PanelCount => tr("Le sezioni e i pannelli non sono allineati").to_string(),
            Self::Length => tr("Lunghezza dell'asta non valida").to_string(),
            Self::Longitudinal => tr("Dati dell'irrigiditore longitudinale non validi").to_string(),
            Self::Position { rib } => trf("Nervatura {rib}: posizione non valida o duplicata", &[("rib", &(rib + 1))]).to_string(),
            Self::DrawingGeometry => tr("Geometria del disegno delle nervature non valida").to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bimopen_structure_norm_eurocode::Eurocode;
    use bimopen_structure_norm_ntc2018::Ntc2018;
    use bimopen_structure_norm_sample::SampleCode;

    #[test]
    fn uniform_ribs_set_widths_and_the_code_the_longitudinal_inertia() {
        let mut model = RibModel::uniform(4, 6.0, 0.012).expect("uniform ribs");
        assert_eq!(model.sections.iter().map(|section| section.start).collect::<Vec<_>>(), vec![0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0]);
        model.panels[1].longitudinal = Some(LongitudinalStiffener { count: 2, width: 0.08, thickness: 0.01 });
        model.update_panel_width(6.0).expect("panel widths");
        assert_eq!(model.panels[1].panel.panel_width, 2.0);
        let stiffener = model.panels[1].longitudinal.as_ref().expect("stiffener");
        // Two flat stiffeners 80×10 mm about the web face: Isl = 2·0.010·0.080³/3 = 3.413333e-6 m⁴.
        let expected = 2.0 * 0.010 * 0.080_f64.powi(3) / 3.0;
        assert!((expected - 3.413_333_333e-6).abs() < 1.0e-15);
        assert!((stiffener.inertia(&Ntc2018).expect("answered") - expected).abs() < 1.0e-14);
        assert_eq!(model.panels[1].panel.longitudinal_stiffener_count, 2);
        // The project keeps no number of a code. The sample takes a quarter of it, about the axis of the flat.
        assert_eq!(model.panels[1].panel.longitudinal_inertia, 0.0);
        model.panels[1].panel = SteelShearPanel { web_height: 1.0, web_thickness: 0.01, ..model.panels[1].panel };
        for (norm, inertia) in [(&Ntc2018 as &dyn NormPlugin, expected), (&SampleCode, expected / 4.0)] {
            let panel = model.panels[1].shear_panel(norm).expect("answered");
            assert!((panel.longitudinal_inertia - inertia).abs() < 1.0e-14 && panel.buckling_coefficient > 5.34, "{panel:?}");
        }
        assert!(matches!(model.panels[1].shear_panel(&Eurocode::default()), Err(AnalysisError::Norm { .. })));
        assert!(model.validate().is_ok());
    }

    #[test]
    fn stiffener_inertia_has_the_dimension_of_a_second_moment_of_area() {
        // Scaling every length by 2 must scale Isl by 2⁴ = 16 (m⁴).
        let base = LongitudinalStiffener { count: 1, width: 0.08, thickness: 0.01 };
        let doubled = LongitudinalStiffener { width: 0.16, thickness: 0.02, ..base };
        let inertia = |stiffener: &LongitudinalStiffener| stiffener.inertia(&Ntc2018).expect("answered");
        assert!((inertia(&doubled) / inertia(&base) - 16.0).abs() < 1.0e-12);
        // Single 80×10 mm flat: 0.010·0.080³/3 = 1.706667e-6 m⁴.
        assert!((inertia(&base) - 1.706_666_667e-6).abs() < 1.0e-15);
    }

    #[test]
    fn connection_ribs_split_real_panels_and_reject_invalid_positions() {
        let mut model = RibModel::default();
        assert_eq!(model.insert_ribs_at(4.0, &[0.0, 0.1, 0.2], 0.012), Ok(3));
        assert_eq!(model.sections.len(), 4);
        assert_eq!(model.panels.len(), 3);
        assert!(model.sections[..3].iter().all(|section| section.thickness == Some(0.012)));
        assert!(model.panels.iter().all(|panel| panel.panel.stiffened));
        let widths = model.panels.iter().map(|panel| panel.panel.panel_width).collect::<Vec<_>>();
        assert!((widths[0] - 0.1).abs() < 1.0e-12);
        assert!((widths[1] - 0.1).abs() < 1.0e-12);
        assert!((widths[2] - 3.8).abs() < 1.0e-12);
        assert_eq!(model.insert_ribs_at(4.0, &[0.0, 0.1, 0.2], 0.012), Ok(3));
        assert_eq!(model.sections.len(), 4);
        let expected = model.clone();
        assert_eq!(model.insert_ribs_at(4.0, &[0.3, 0.3], 0.012), Err(RibError::Position { rib: 1 }));
        assert_eq!(model.insert_ribs_at(4.0, &[5.0], 0.012), Err(RibError::Position { rib: 0 }));
        assert_eq!(model, expected);
        assert!(matches!(model.insert_ribs_at(4.0, &[1.0], 0.0), Err(RibError::SectionOrder { .. })));
        assert_eq!(RibModel::uniform(3, 4.0, 0.0), Err(RibError::SectionOrder { section: 1 }));
    }

    #[test]
    fn ribs_at_the_two_ends_of_a_member_do_not_stiffen_its_web() {
        let mut model = RibModel::default();
        assert_eq!(model.insert_ribs_at(4.0, &[0.0, 4.0], 0.012), Ok(2));
        assert_eq!(model.panels.iter().map(|panel| panel.panel.stiffened).collect::<Vec<_>>(), [false]);
        let mut lengthwise = model.clone();
        lengthwise.panels[0].longitudinal = Some(LongitudinalStiffener { count: 1, width: 0.08, thickness: 0.01 });
        assert_eq!(lengthwise.update_panel_width(4.0), Ok(()));
        assert!(lengthwise.panels[0].panel.stiffened);
        // One rib between the ends stiffens the panels on its two sides, not the one beyond.
        assert_eq!(model.insert_ribs_at(4.0, &[1.0], 0.012), Ok(1));
        assert_eq!(model.panels.iter().map(|panel| panel.panel.stiffened).collect::<Vec<_>>(), [true, true]);
        model.sections.insert(2, RibData { start: 0.5, thickness: None });
        model.panels.push(RibPanelData { longitudinal: None, panel: SteelShearPanel::default() });
        assert_eq!(model.update_panel_width(4.0), Ok(()));
        assert_eq!(model.panels.iter().map(|panel| panel.panel.stiffened).collect::<Vec<_>>(), [true, true, false]);
    }

    #[test]
    fn invalid_panel_alignment_is_rejected() {
        let mut model = RibModel::default();
        model.sections[1].start = 0.5;
        assert_eq!(model.validate(), Err(RibError::SectionOrder { section: 1 }));
        model.sections[1].start = 1.0;
        model.panels.clear();
        assert_eq!(model.validate(), Err(RibError::PanelCount));
    }
}
