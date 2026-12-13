//! What a correction teaches, and changes to text that is already written:
//! shared by every system that has dictation. How the text is read and typed
//! differs, and is in each system's own files.

use tauri::AppHandle;

use crate::{
    models::AppSettings,
    paths::settings_path,
    vocabulary::CorrectionCandidate,
};

pub use crate::learned::{enabled, remember};

/// Whether at least half of the dictation's words are still there: a fix
/// changes a word or two, deleting the text is not a fix.
pub fn mostly_kept(before: &str, now: &str) -> bool {
    let words = |text: &str| -> Vec<String> {
        text.split_whitespace()
            .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
            .filter(|word| !word.is_empty())
            .collect()
    };
    let (before, now) = (words(before), words(now));
    if before.is_empty() {
        return false;
    }
    let kept = before.iter().filter(|word| now.contains(word)).count();
    kept * 2 >= before.len()
}

/// Whether the same fix was made before, so this one confirms it.
pub fn seen_before(app: &AppHandle, candidate: &CorrectionCandidate) -> bool {
    settings_path(app)
        .and_then(|path| AppSettings::load_or_default(&path))
        .is_ok_and(|settings| {
            settings.learned_terms.iter().any(|term| {
                term.heard.eq_ignore_ascii_case(&candidate.heard)
                    && term.intended.eq_ignore_ascii_case(&candidate.intended)
            })
        })
}

/// The same mistake, and close spellings of the fixed word, in `text`.
pub fn leftovers(text: &str, heard: &str, intended: &str) -> (String, Vec<crate::spelling::Fix>) {
    let targets = if crate::spelling::can_match_close() { vec![intended.to_string()] } else { Vec::new() };
    crate::spelling::fix(
        text,
        &[(heard.to_string(), intended.to_string())],
        &targets,
        &crate::spelling::is_english_word,
    )
}

/// What an instruction over selected text came to.
pub enum Edit {
    /// The new text, and what the Bar says once it is typed.
    Changed { text: String, message: String },
    /// Nothing needed changing; the selection is left as it is.
    Unchanged(String),
}

/// How the Bar sums up spelling fixes: "Fixed Meer → Mir (2), Loudeo → Loudio".
pub fn describe(fixes: &[crate::spelling::Fix]) -> String {
    let listed: Vec<String> = fixes
        .iter()
        .take(3)
        .map(|fix| {
            let counted = if fix.count > 1 { format!(" ({})", fix.count) } else { String::new() };
            format!("{} → {}{counted}", fix.from, fix.to)
        })
        .collect();
    let more = fixes.len().saturating_sub(3);
    let more = if more > 0 { format!(" and {more} more") } else { String::new() };
    format!("Fixed {}{more}", listed.join(", "))
}

/// "Fix spelling" or "fix Mir" over a selection: learned words fixed in it,
/// without the rewriting model. `wanted` is what `spelling::command` read.
fn fix_spelling(settings: &AppSettings, wanted: Option<String>, selected: &str) -> Edit {
    let terms = crate::vocabulary::vocabulary_terms(&settings.custom_vocabulary, &settings.learned_terms);
    let is_word = |word: &str| crate::spelling::is_english_word(word);
    // Without a word list, a close spelling could be a real word: only the
    // saved fixes are made.
    let close: Vec<String> = if crate::spelling::can_match_close() { terms.clone() } else { Vec::new() };
    let (fixed, fixes) = match &wanted {
        Some(term) => crate::spelling::fix_term(selected, term, &settings.learned_terms, !close.is_empty(), &is_word),
        None => crate::spelling::fix_all(selected, &settings.learned_terms, &close, &is_word),
    };
    if fixes.is_empty() {
        Edit::Unchanged(match wanted {
            Some(term) => format!("No misspelt {term} in the selection"),
            None => "No learned words to fix in the selection".into(),
        })
    } else {
        Edit::Changed { text: fixed, message: describe(&fixes) }
    }
}

/// When `spoken` is an instruction and text is selected, the selection changed
/// as it says. `None`: not an edit, so `spoken` is typed as usual.
/// `selected` reads the selection, only once it is needed; `editing` says on
/// the Bar that the model is at work.
pub fn edit_selection(
    app: &AppHandle,
    spoken: &str,
    selected: impl FnOnce() -> Option<String>,
    editing: impl FnOnce(),
) -> Option<Result<Edit, String>> {
    let settings = settings_path(app)
        .and_then(|path| AppSettings::load_or_default(&path))
        .ok()
        .filter(|settings| settings.edit_by_voice)?;
    let terms = crate::vocabulary::vocabulary_terms(&settings.custom_vocabulary, &settings.learned_terms);
    let spelling = crate::spelling::command(spoken, &settings.learned_terms, &terms);
    let instruction = match &spelling {
        Some(_) => None,
        None => Some(crate::vocabulary::edit_instruction(spoken)?),
    };
    let selected = selected()?;
    if selected.chars().count() > crate::rewrite::MAX_EDIT_CHARS {
        return Some(Err("That is too much text to edit at once. Select less.".into()));
    }
    let instruction = match (instruction, spelling) {
        (Some(instruction), _) => instruction,
        (None, Some(wanted)) => {
            let generic = wanted.is_none();
            match fix_spelling(&settings, wanted, &selected) {
                // No learned word in it: "fix spelling" still fixes ordinary
                // spelling mistakes, as it did before, with the rewriting model.
                Edit::Unchanged(_) if generic => "Fix the spelling mistakes only".to_string(),
                edit => return Some(Ok(edit)),
            }
        }
        (None, None) => return None,
    };
    editing();
    Some(
        tauri::async_runtime::block_on(crate::rewrite::edit(app, &instruction, &selected))
            .map(|text| Edit::Changed { text, message: "Edited".into() })
            .map_err(|error| format!("{error}")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deleting_the_dictation_is_not_a_fix() {
        assert!(mostly_kept("Ship the Towery build today.", "Ship the Tauri build today."));
        assert!(!mostly_kept("Ship the Towery build today.", "Ship"));
        assert!(!mostly_kept("Ship the Towery build today.", "Something else entirely"));
    }
}
