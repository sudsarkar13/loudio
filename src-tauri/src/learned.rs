//! Saving a correction to the Dictionary, whether it was made right after a
//! dictation or in a note's transcript.

use tauri::{AppHandle, Emitter};

use crate::{
    models::{AppSettings, LearnedTerm},
    paths::settings_path,
    vocabulary::CorrectionCandidate,
};

pub const LEARNED_EVENT: &str = "dictation://learned";

/// Whether the person wants corrections learned.
pub fn enabled(app: &AppHandle) -> bool {
    settings_path(app)
        .and_then(|path| AppSettings::load_or_default(&path))
        .map(|settings| settings.learn_from_corrections)
        .unwrap_or(false)
}

/// The payload of `LEARNED_EVENT`: the fix, and the Dictionary as now saved.
#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Learned {
    heard: String,
    intended: String,
    learned_terms: Vec<LearnedTerm>,
}

/// Saves the fix to the Dictionary right away. The window may be closed to
/// the menu bar, so it only takes the saved list; it no longer does the saving.
pub fn remember(app: &AppHandle, candidate: &CorrectionCandidate) {
    let settings = settings_path(app).and_then(|path| AppSettings::load_or_default(&path));
    let Ok(mut settings) = settings else {
        return;
    };
    crate::vocabulary::merge_learned(&mut settings.learned_terms, &candidate.heard, &candidate.intended);
    let terms = settings.learned_terms.clone();
    let language = settings.language.clone();
    // A model of the person's own can be a place on the disk.
    let model = match settings.custom_model.as_deref().map(str::trim).filter(|model| !model.is_empty()) {
        Some(own) if own.contains(['/', '\\']) => "another model".to_string(),
        Some(named) => named.to_string(),
        None => settings.profile_id.clone(),
    };
    let hits = terms
        .iter()
        .find(|term| term.heard.eq_ignore_ascii_case(&candidate.heard))
        .map_or(0, |term| term.hits);
    let saved = crate::commands::save_settings(app.clone(), settings);
    crate::diagnostics::record(
        app,
        &crate::diagnostics::DiagnosticEvent {
            level: if saved.is_ok() { "info" } else { "warn" }.into(),
            scope: "learn".into(),
            message: if saved.is_ok() { "Saved a fix to the Dictionary" } else { "Could not save a fix" }.into(),
            fields: serde_json::json!({
                "heard": candidate.heard,
                "intended": candidate.intended,
                "hits": hits,
                "with": format!("{language}, {model}"),
                "error": saved.as_ref().err(),
            }),
        },
    );
    if saved.is_ok() {
        let _ = app.emit(
            LEARNED_EVENT,
            Learned {
                heard: candidate.heard.clone(),
                intended: candidate.intended.clone(),
                learned_terms: terms,
            },
        );
    }
}
