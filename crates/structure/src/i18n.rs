// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The languages of the texts the library writes: messages, labels and reports.
//!
//! A text is looked up by its Italian wording; a missing translation falls back to English.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    It,
    En,
    De,
    Fr,
    Es,
    Ar,
    EnGb,
    Pl,
    PtBr,
    ZhCn,
    ZhTw,
    Ja,
    Ko,
    Ru,
    Cs,
}

impl Lang {
    pub const ALL: [Lang; N] = [
        Lang::En,
        Lang::EnGb,
        Lang::It,
        Lang::Fr,
        Lang::De,
        Lang::Es,
        Lang::Pl,
        Lang::PtBr,
        Lang::ZhCn,
        Lang::ZhTw,
        Lang::Ja,
        Lang::Ko,
        Lang::Ru,
        Lang::Cs,
        Lang::Ar,
    ];
    const BY_INDEX: [Lang; N] = [
        Lang::It,
        Lang::En,
        Lang::De,
        Lang::Fr,
        Lang::Es,
        Lang::Ar,
        Lang::EnGb,
        Lang::Pl,
        Lang::PtBr,
        Lang::ZhCn,
        Lang::ZhTw,
        Lang::Ja,
        Lang::Ko,
        Lang::Ru,
        Lang::Cs,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Lang::It => "it",
            Lang::En => "en",
            Lang::De => "de",
            Lang::Fr => "fr",
            Lang::Es => "es",
            Lang::Ar => "ar",
            Lang::EnGb => "en-GB",
            Lang::Pl => "pl",
            Lang::PtBr => "pt-BR",
            Lang::ZhCn => "zh-CN",
            Lang::ZhTw => "zh-TW",
            Lang::Ja => "ja",
            Lang::Ko => "ko",
            Lang::Ru => "ru",
            Lang::Cs => "cs",
        }
    }

    pub fn native_name(self) -> &'static str {
        match self {
            Lang::It => "Italiano",
            Lang::En => "English",
            Lang::De => "Deutsch",
            Lang::Fr => "Français",
            Lang::Es => "Español",
            Lang::Ar => "العربية",
            Lang::EnGb => "English (UK)",
            Lang::Pl => "Polski",
            Lang::PtBr => "Português (Brasil)",
            Lang::ZhCn => "简体中文",
            Lang::ZhTw => "繁體中文",
            Lang::Ja => "日本語",
            Lang::Ko => "한국어",
            Lang::Ru => "Русский",
            Lang::Cs => "Čeština",
        }
    }

    pub fn rtl(self) -> bool {
        self == Lang::Ar
    }

    pub fn from_code(s: &str) -> Option<Lang> {
        let c = s.trim().split(['.', '@']).next()?.replace('_', "-").to_ascii_lowercase();
        if let Some(language) = Lang::ALL.into_iter().find(|language| language.code().eq_ignore_ascii_case(&c)) {
            return Some(language);
        }
        let mut parts = c.split('-');
        let language = parts.next()?;
        let rest: Vec<&str> = parts.collect();
        match language {
            "pt" => Some(Lang::PtBr),
            "zh" if rest.iter().any(|region| matches!(*region, "tw" | "hk" | "mo" | "hant")) => Some(Lang::ZhTw),
            "zh" => Some(Lang::ZhCn),
            _ => Lang::ALL.into_iter().find(|candidate| candidate.code() == language),
        }
    }

    fn index(self) -> u8 {
        self as u8
    }
}

pub const N: usize = 15;
static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(language: Lang) {
    CURRENT.store(language.index(), Ordering::Relaxed);
}

pub fn lang() -> Lang {
    Lang::BY_INDEX[CURRENT.load(Ordering::Relaxed) as usize % N]
}

pub fn parse_catalog(src: &'static str) -> HashMap<&'static str, &'static str> {
    let unescape =
        |s: &'static str| -> &'static str { if s.contains('\\') { Box::leak(s.replace("\\n", "\n").replace("\\t", "\t").into_boxed_str()) } else { s } };
    src.lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .filter_map(|line| line.split_once('\t'))
        .filter(|(_, translation)| !translation.trim().is_empty())
        .map(|(key, translation)| (unescape(key), unescape(translation)))
        .collect()
}

static EXTRA: std::sync::RwLock<[Vec<HashMap<&'static str, &'static str>>; N]> = std::sync::RwLock::new([const { Vec::new() }; N]);

pub fn add_catalog(language: Lang, src: &str) {
    let src: &'static str = Box::leak(src.to_string().into_boxed_str());
    EXTRA.write().unwrap_or_else(|error| error.into_inner())[language.index() as usize].push(parse_catalog(src));
}

fn own(language: Lang, text: &str) -> Option<&'static str> {
    EXTRA.read().unwrap_or_else(|error| error.into_inner())[language.index() as usize].iter().find_map(|catalog| catalog.get(text).copied())
}

fn found(language: Lang, text: &str) -> Option<&'static str> {
    own(language, text).or_else(|| if matches!(language, Lang::It | Lang::En) { None } else { own(Lang::En, text) })
}

pub fn add_catalogs() {
    for (language, catalog) in [
        (Lang::En, include_str!("../locales/en.tsv")),
        (Lang::De, include_str!("../locales/de.tsv")),
        (Lang::Fr, include_str!("../locales/fr.tsv")),
        (Lang::Es, include_str!("../locales/es.tsv")),
        (Lang::Ar, include_str!("../locales/ar.tsv")),
    ] {
        add_catalog(language, catalog);
    }
}

pub fn tr(it: &'static str) -> &'static str {
    tr_in(lang(), it)
}

pub fn tr_in(language: Lang, it: &'static str) -> &'static str {
    let plain = || it.split_once('|').map_or(it, |(_, text)| text);
    found(language, it).unwrap_or_else(plain)
}

pub fn tr_dyn(it: &str) -> String {
    found(lang(), it).map(str::to_string).unwrap_or_else(|| it.to_string())
}

pub fn trf(it: &'static str, args: &[(&str, &dyn Display)]) -> String {
    let rtl = lang().rtl();
    let mut text = tr(it).to_string();
    for (key, value) in args {
        let value = value.to_string();
        let value = if rtl { isolate(&value) } else { value };
        text = text.replace(&format!("{{{key}}}"), &value);
    }
    text
}

/// Keeps a number with a unit sign in its own order inside a right-to-left text.
fn isolate(value: &str) -> String {
    const LRI: char = '\u{2066}';
    const PDI: char = '\u{2069}';
    let needed = value.chars().any(|c| c.is_ascii_digit()) && value.contains(['\'', '"']) && !value.contains(LRI);
    if needed { format!("{LRI}{value}{PDI}") } else { value.to_string() }
}
