// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Capacity design of steel in EN 1998-1 §6.5–6.8, by hand.
use bimopen_structure_norm_api::{
    BraceSlenderness, CapacityDesignRules, CapacityProtected, DissipativeSteelMember, Refusal, SeismicRules, SteelBracing, SteelLinkSection,
};
use bimopen_structure_norm_eurocode::{Eurocode, EurocodeItalianAnnex};

fn near(actual: f64, expected: f64) {
    assert!((actual / expected - 1.0).abs() < 1.0e-9, "{actual} for {expected}");
}

#[test]
fn frames_and_bracings() {
    let code = Eurocode::default();
    let silent = |answer: Result<f64, Refusal>| matches!(answer, Err(Refusal::NotCovered { .. }));
    // Table 6.3.
    let class = |ductility: &str, q| code.dissipative_steel_class(&ductility.into(), q).ok();
    assert_eq!([1.5, 1.6, 2.0, 2.1, 4.0, 4.1].map(|q| class("Medium", q)), [None, Some(3), Some(3), Some(2), Some(2), None]);
    assert_eq!([4.0, 4.1].map(|q| class("High", q)), [None, Some(1)]);
    for strength in [235.0e6, 355.0e6, 460.0e6] {
        near(code.dissipative_steel_overstrength(strength).expect("§6.2(3)"), 1.375);
    }
    assert_eq!(code.dissipative_steel_axial_ratio(DissipativeSteelMember::Beam), Ok(Some(0.15)));
    assert!(matches!(code.dissipative_steel_axial_ratio(DissipativeSteelMember::Column), Err(Refusal::NotCovered { .. })));
    assert_eq!(code.dissipative_steel_shear_ratio(), Ok(0.5));
    // 135/(30 + 90) and 135/(−30 + 90): the vertical loads are not set apart.
    near(code.steel_beam_overstrength(135.0, 30.0, 90.0).expect("§6.6.3(1)"), 1.125);
    near(code.steel_beam_overstrength(135.0, -30.0, 90.0).expect("§6.6.3(1)"), 2.25);
    let slender = |bracing, storeys| code.dissipative_brace_slenderness(bracing, storeys).expect("§6.7.3");
    assert_eq!(slender(SteelBracing::Crossed, 2), BraceSlenderness::default());
    assert_eq!(slender(SteelBracing::Crossed, 3), BraceSlenderness { least: Some(1.3), greatest: Some(2.0) });
    for bracing in [SteelBracing::Chevron, SteelBracing::Single] {
        assert_eq!(slender(bracing, 3), BraceSlenderness { least: None, greatest: Some(2.0) });
    }
    let alone = [SteelBracing::Crossed, SteelBracing::Single, SteelBracing::Chevron].map(|bracing| code.bracing_in_tension_alone(bracing));
    assert_eq!(alone, [Ok(true), Ok(true), Ok(false)]);
    assert_eq!([code.dissipative_brace_spread(), code.buckled_brace_share(), code.steel_link_spread()], [Ok(1.25), Ok(0.3), Ok(1.25)]);
    assert!(silent(code.bolted_brace_net_area(235.0e6, 360.0e6, [1.0, 1.25])));
    // (4.29), waived at the top.
    let steel = CapacityProtected::SteelColumnBending;
    assert_eq!((code.overstrength_factor(steel, &"High".into()), code.hierarchy_at_last_storey(steel, false)), (Ok(1.3), Ok(None)));
    assert!(silent(code.overstrength_factor(CapacityProtected::ConcreteColumnBending, &"High".into())));
    // The national annex has not been given these values.
    assert!(silent(EurocodeItalianAnnex::default().dissipative_steel_overstrength(235.0e6)));
}

/// I 300 × 150 × 10.7 × 7.1, fy 235 MPa: arm 0.2893 m, Mp = 0.15·0.0107·0.2893·235e6 = 109.117 kN·m, Vp = 235e6/√3·0.0071·0.2893 = 278.685 kN,
/// Mp/Vp = 0.391541 m.
#[test]
fn links() {
    let code = Eurocode::default();
    let section = SteelLinkSection { height: 0.30, width: 0.15, flange: 0.0107, web: 0.0071, strength: 235.0e6 };
    let link = code.steel_link_resistance(&section).expect("(6.13)");
    assert!((link.moment - 109.117e3).abs() < 1.0 && (link.shear - 278.685e3).abs() < 1.0, "{link:?}");
    // Equal moments: 1.6 and 3.0 times it, and the middle at 0.05 rad.
    let limits = code.steel_link_limits(2.3, 1.0, 1.0).expect("(6.21)");
    near(limits.short_length, 1.6);
    near(limits.long_length, 3.0);
    near(limits.rotation, 0.05);
    assert_eq!(code.steel_link_left_by_axial(0.15), Ok([1.0; 2]));
    let [moment, shear] = code.steel_link_left_by_axial(0.6).expect("(6.17)");
    near(moment, 0.4);
    near(shear, 0.8);
    // R = 2·0.25 = 0.5: (1.15 − 0.25)·1.6·0.4.
    near(code.steel_link_greatest_length(0.2, 2.0, 0.25, 0.4).expect("(6.20)").expect("bound"), 0.576);
    assert_eq!(code.steel_link_hardening(), Ok(1.5));
    let long = code.steel_link_stiffening(&section, false, true, 4.0).expect("§6.8.2(11)");
    near(long.width, 0.0679);
    near(long.greatest_distance.expect("(12) b)"), 0.225);
    assert_eq!((long.thickness, long.both_sides, long.height_share, long.weld_shares), (0.010, true, 1.0, [1.25, 0.3125]));
    let thick = code.steel_link_stiffening(&SteelLinkSection { web: 0.02, ..section }, false, true, 5.1).expect("§6.8.2(12) d)");
    assert_eq!((thick.greatest_distance, thick.thickness), (None, 0.75 * 0.02));
    let distance = |short, ratio| code.steel_link_stiffening(&section, short, false, ratio).expect("§6.8.2(12)").greatest_distance;
    assert_eq!((distance(true, 1.0), distance(false, 2.0)), (None, long.greatest_distance));
}

/// Web of 7.1 mm in 300 mm: 52·7.1 − 60 = 309.2 mm to 0.02 rad, 41·7.1 − 60 = 231.1 at 0.05, 30·7.1 − 60 = 153 from 0.08.
#[test]
fn stiffeners_along_a_link() {
    let code = Eurocode::default();
    let section = SteelLinkSection { height: 0.30, width: 0.15, flange: 0.0107, web: 0.0071, strength: 235.0e6 };
    let along = |section, long, ratio, rotation| code.steel_link_middle_stiffening(section, false, long, ratio, rotation);
    for (rotation, spacing) in [(0.0, 0.3092), (0.02, 0.3092), (0.05, 0.2311), (0.08, 0.153), (0.1, 0.153)] {
        let asked = along(&section, false, 1.5, Some(rotation)).expect("(12) a)").expect("asked");
        near(asked.greatest_spacing.expect("interval"), spacing);
        assert_eq!((asked.thickness, asked.height_share, asked.both_sides), (0.010, 1.0, false));
        near(asked.width, 0.0679);
    }
    assert!(along(&section, false, 1.5, None).is_err());
    // A long link has no interval, and none at all beyond 5·Mp/Vp.
    assert_eq!(along(&section, true, 4.0, None).expect("(12) b)").expect("asked").greatest_spacing, None);
    assert_eq!(along(&section, true, 5.1, None), Ok(None));
    let deep = SteelLinkSection { height: 0.60, web: 0.012, ..section };
    let deep = along(&deep, false, 1.5, Some(0.08)).expect("(12) e)").expect("asked");
    assert_eq!((deep.both_sides, deep.thickness), (true, 0.012));
    near(deep.greatest_spacing.expect("interval"), 0.24);
}
