// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Solves a sample frame, or the project of `--project <file>` as `project_store::to_bytes` writes it, and prints the main results;
//! a project with the hazards of its site is analysed and checked for the earthquake too. With `--code <file>` the code of practice
//! is the one of the file, whatever the project says.

use bimopen_structure::i18n::{tr, trf};
use bimopen_structure::{
    AnalysisModel, Results, Settings, VerificationKind, VerificationReport, analysis_cache, analysis_cache_to_json, project_store, solve, verify,
    verify_project_seismic,
};
use bimopen_structure_norm_api::{NormPlugin, NormRegistry, NormRegistryError, Refusal};
use bimopen_structure_norm_eurocode::{Eurocode, EurocodeItalianAnnex};
use bimopen_structure_norm_host::LoadedNorm;
use bimopen_structure_norm_ntc2018::Ntc2018;
use std::process::ExitCode;
use std::sync::Arc;

/// The codes of practice of the program.
fn codes() -> Result<NormRegistry, NormRegistryError> {
    let mut registry = NormRegistry::default();
    registry.register(Ntc2018)?;
    registry.register(Eurocode::default())?;
    registry.register(EurocodeItalianAnnex::default())?;
    registry.register(EurocodeItalianAnnex::draft_2024())?;
    Ok(registry)
}

fn code_of(model: &AnalysisModel, registry: &NormRegistry) -> Result<Arc<dyn NormPlugin>, String> {
    model.project.code(registry).map_err(|refusal| refusal.to_string())
}

/// Adds the code of practice of a file to those of the program, and gives its id.
fn load_code(path: &str, registry: &mut NormRegistry) -> Result<String, String> {
    let module = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    let unusable = |why: &str| trf("{file} non contiene una norma utilizzabile: {why}", &[("file", &path), ("why", &why)]);
    let code = LoadedNorm::load(path, &module).map_err(|refusal| match refusal {
        Refusal::Failed { why, .. } => unusable(&why),
        other => unusable(&other.to_string()),
    })?;
    let id = code.descriptor().id;
    registry.register(code).map_err(|error| match error {
        NormRegistryError::DuplicateNorm(id) => trf("La norma {id} di {file} è già nel programma", &[("id", &id), ("file", &path)]),
        other => unusable(&other.to_string()),
    })?;
    Ok(id)
}

fn main() -> ExitCode {
    bimopen_structure::add_catalogs();
    let language =
        std::env::var("BIMOPEN_LANG").ok().or_else(|| std::env::var("LANG").ok()).and_then(|language| bimopen_structure::i18n::Lang::from_code(&language));
    bimopen_structure::i18n::set_lang(language.unwrap_or(bimopen_structure::i18n::Lang::It));
    let args = std::env::args().collect::<Vec<_>>();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let path = |option: &str| match args.iter().position(|argument| argument == option) {
        Some(index) => args.get(index + 1).map(Some).ok_or_else(|| format!("{option} <file>")),
        None => Ok(None),
    };
    let mut model = match path("--project")? {
        Some(path) => project_store::from_bytes(&std::fs::read(path).map_err(|error| format!("{path}: {error}"))?).map_err(|error| error.message())?,
        None => AnalysisModel::demo(),
    };
    let cache_path = path("--cache")?;
    let mut registry = codes().map_err(|error| error.to_string())?;
    if let Some(path) = path("--code")? {
        model.project.norm_id = load_code(path, &mut registry)?;
        // The spectra too follow that code.
        model.project.spectrum_norm_id = None;
    }
    let code = code_of(&model, &registry)?;
    println!("{}: {}", tr("Norma"), code.descriptor().name);
    let results = solve(&model, &Settings::default()).map_err(|error| error.message())?;
    println!("{}: {}", tr("Nodi"), results.displacements.len());
    println!("{}: {}", tr("Aste"), results.members.len());
    println!("{} [m]: {}", tr("Freccia massima"), results.max_translation());
    println!("{}: {}", tr("Residuo relativo"), results.relative_residual);
    let seismic = seismic_report(&model, &registry)?;
    if let Some(report) = &seismic {
        let worst = report.entries.iter().map(|entry| entry.utilization).fold(0.0, f64::max);
        let outcome = if report.satisfied() { tr("Soddisfatta") } else { tr("Non soddisfatta") };
        println!("{}: {outcome}, {}", VerificationKind::SeismicAnalysis.label(), trf("Utilizzo: {value}", &[("value", &format!("{worst:.3}"))]));
        for check in &report.not_verified {
            println!("{}: {}", check.kind.label(), check.reason.message());
        }
        for note in &report.notes {
            println!("{}: {}", note.kind.label(), note.message);
        }
    }
    if let Some(path) = cache_path {
        write_cache(&model, &results, seismic, path, &*code)?;
    }
    Ok(())
}

/// The checks for the earthquake of the site of a project; none when the project gives no hazard.
fn seismic_report(model: &AnalysisModel, registry: &NormRegistry) -> Result<Option<VerificationReport>, String> {
    if model.project.site_hazards.is_empty() {
        return Ok(None);
    }
    let (_, report) = verify_project_seismic(model, registry, Settings::default()).map_err(|error| error.message())?;
    Ok(Some(report))
}

fn write_cache(model: &AnalysisModel, results: &Results, seismic: Option<VerificationReport>, path: &str, code: &dyn NormPlugin) -> Result<(), String> {
    let mut report = verify(model, results, &Settings::default(), code).map_err(|error| error.message())?;
    if let Some(seismic) = seismic {
        report.entries.extend(seismic.entries);
        report.not_verified.extend(seismic.not_verified);
        report.notes.extend(seismic.notes);
    }
    let cache = analysis_cache(model, vec![results.clone()], Vec::new(), &report).map_err(|error| error.message())?;
    let json = analysis_cache_to_json(&cache).map_err(|error| error.message())?;
    std::fs::write(path, json).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bimopen_structure::{
        ActionKind, CaseAction, DriftLimitKind, LimitStateHazard, SeismicAnalysisData, SeismicLimitState, SeismicMethod, SiteHazard, VerificationLimitState,
        model_fingerprint,
    };

    #[test]
    fn every_code_of_the_program_is_found_by_its_id() {
        let mut model = AnalysisModel::demo();
        let registry = codes().expect("codes");
        assert_eq!(code_of(&model, &registry).map(|code| code.descriptor().name).as_deref(), Ok("NTC 2018"));
        let ids = registry.descriptors().into_iter().map(|code| code.id).collect::<Vec<_>>();
        assert_eq!(ids, ["en.eurocode", "en.eurocode.it", "en.eurocode.it.draft-2024", "it.ntc2018"]);
        for id in ids {
            model.project.norm_id = id;
            assert!(code_of(&model, &registry).is_ok());
        }
        model.project.norm_id = "xx.missing".into();
        assert!(code_of(&model, &registry).err().expect("no such module").contains("xx.missing"));
    }

    #[test]
    fn cache_option_writes_a_real_versioned_json_file() {
        let path = std::env::temp_dir().join("bimopen-structure-cli-cache.json");
        let model = AnalysisModel::demo();
        let results = solve(&model, &Settings::default()).expect("demo results");
        write_cache(&model, &results, None, path.to_string_lossy().as_ref(), &Ntc2018).expect("cache file");
        let json = std::fs::read_to_string(&path).expect("cache text");
        let cache = bimopen_structure::analysis_cache_from_json(&json).expect("valid cache");
        assert_eq!(cache.fingerprint, model_fingerprint(&model).expect("fingerprint"));
        assert_eq!(cache.results.len(), 1);
        assert_eq!(cache.summaries.len(), model.members.len());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_saved_project_with_the_hazards_of_its_site_is_checked_for_the_earthquake() {
        let folder = std::env::temp_dir();
        let [project, cache] = ["project", "cache"].map(|name| folder.join(format!("bimopen-structure-cli-seismic-{name}-{}.json", std::process::id())));
        let args = ["cli", "--project", &project.to_string_lossy(), "--cache", &cache.to_string_lossy()].map(String::from);
        let checked = |model: &AnalysisModel| {
            std::fs::write(&project, project_store::to_bytes(model).expect("bytes")).expect("project file");
            run(&args)?;
            let json = std::fs::read_to_string(&cache).expect("cache text");
            Ok::<_, String>(bimopen_structure::analysis_cache_from_json(&json).expect("valid cache").verification)
        };
        let mut model = AnalysisModel::demo();
        let of_the_earthquake = |report: &VerificationReport| {
            let entries = report.entries.iter().map(|entry| entry.limit_state).chain(report.not_verified.iter().map(|check| check.limit_state));
            entries.filter(|state| *state == VerificationLimitState::Seismic).count()
        };
        assert_eq!(of_the_earthquake(&checked(&model).expect("static checks")), 0);
        let hazard = SiteHazard { ag: 1.5, f0: 2.5, tc_star: 0.3 };
        model.project.site_hazards = vec![LimitStateHazard { limit_state: SeismicLimitState::LifeSafety, hazard, behaviour: None }];
        assert!(checked(&model).expect_err("no choices").contains("seismic analysis of the project"));
        model.project.seismic_analysis = Some(SeismicAnalysisData {
            actions: vec![CaseAction { case: 0, kind: ActionKind::PermanentStructural, category: None, storey_factor: None }],
            method: SeismicMethod::Spectrum,
            modes: 3,
            vertical_declared: false,
            irregular_infills: false,
            infill: DriftLimitKind::FragileRigid,
        });
        assert!(of_the_earthquake(&checked(&model).expect("seismic checks")) > 0);
        for path in [project, cache] {
            let _ = std::fs::remove_file(path);
        }
    }
}
