//! Correcting a note's transcript, and learning from it.

use anyhow::{anyhow, Result};
use serde::Serialize;
use tauri::AppHandle;

use super::store::{self, Note};
use crate::{
    models::LearnedTerm,
    vocabulary::{
        learnable, line_corrections, replace_whole_words_counted, term_status, tidy_correction, CorrectionCandidate,
        TermStatus,
    },
};

/// A line is spoken in one breath; far more is something pasted by mistake.
const MAX_CHARS: usize = 20_000;

/// One fix made in a line.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Fix {
    pub heard: String,
    pub intended: String,
    /// What the Dictionary now does with it; `None` when it was not learned,
    /// as with a change of wording or with learning switched off.
    pub status: Option<TermStatus>,
    /// How often the same mistake is in the note's other lines.
    pub elsewhere: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Edited {
    pub note: Note,
    pub fixes: Vec<Fix>,
}

fn finished(app: &AppHandle, note_id: &str) -> Result<Note> {
    let note = store::load(app, note_id)?;
    if note.status != "done" {
        return Err(anyhow!("This note is still being written. Correct it when it is done."));
    }
    Ok(note)
}

/// Sets a line's text, remembering what Loudio wrote.
fn set_text(note: &mut Note, line: usize, text: String) {
    let segment = &mut note.segments[line];
    let before = std::mem::replace(&mut segment.text, text);
    let original = segment.heard.take().unwrap_or(before);
    segment.heard = (original != segment.text).then_some(original);
}

fn count_elsewhere(note: &Note, line: usize, heard: &str, intended: &str) -> usize {
    note.segments
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != line)
        .map(|(_, segment)| replace_whole_words_counted(&segment.text, heard, intended).1)
        .sum()
}

/// `was` is the text the person saw, so that a line is never changed for
/// another when the note was labelled again meanwhile. Empty text takes the
/// line out.
pub fn edit_line(app: &AppHandle, note_id: &str, line: usize, was: &str, text: &str) -> Result<Edited> {
    let mut note = finished(app, note_id)?;
    if note.segments.get(line).is_none_or(|segment| segment.text != was) {
        return Err(anyhow!("This line has changed since. Open the note again and correct it there."));
    }
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > MAX_CHARS {
        return Err(anyhow!("That is too long for one line."));
    }
    if text.is_empty() {
        note.segments.remove(line);
        store::save(app, &note)?;
        return Ok(Edited { note, fixes: Vec::new() });
    }

    let candidates = line_corrections(was, &text);
    set_text(&mut note, line, text);
    store::save(app, &note)?;

    let learns = crate::learned::enabled(app);
    let fixes = candidates
        .into_iter()
        .map(|found| {
            let tidied = tidy_correction(&found).filter(learnable);
            if let (true, Some(fix)) = (learns, &tidied) {
                crate::learned::remember(app, fix);
            }
            let status = tidied.as_ref().filter(|_| learns).and_then(|fix| saved_status(app, fix));
            let CorrectionCandidate { heard, intended } = tidied.unwrap_or(found);
            Fix { elsewhere: count_elsewhere(&note, line, &heard, &intended), status, heard, intended }
        })
        .collect();
    Ok(Edited { note, fixes })
}

/// What the Dictionary does with a fix just saved to it.
fn saved_status(app: &AppHandle, fix: &CorrectionCandidate) -> Option<TermStatus> {
    let settings = crate::paths::settings_path(app)
        .and_then(|path| crate::models::AppSettings::load_or_default(&path))
        .ok()?;
    let term: &LearnedTerm = settings.learned_terms.iter().find(|term| term.heard.eq_ignore_ascii_case(&fix.heard))?;
    Some(term_status(term))
}

pub fn change_word(app: &AppHandle, note_id: &str, heard: &str, intended: &str) -> Result<Note> {
    if heard.trim().is_empty() || intended.trim().is_empty() {
        return Err(anyhow!("Nothing to change."));
    }
    let mut note = finished(app, note_id)?;
    change_in(&mut note, heard, intended);
    store::save(app, &note)?;
    Ok(note)
}

fn change_in(note: &mut Note, heard: &str, intended: &str) {
    for line in 0..note.segments.len() {
        let (text, count) = replace_whole_words_counted(&note.segments[line].text, heard, intended);
        if count > 0 {
            set_text(note, line, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(lines: &[&str]) -> Note {
        let segments: Vec<serde_json::Value> = lines
            .iter()
            .map(|text| serde_json::json!({ "source": "others", "startMs": 0, "text": text }))
            .collect();
        serde_json::from_value(serde_json::json!({
            "id": "n", "title": "", "createdAtMs": 0, "status": "done", "segments": segments,
        }))
        .expect("note")
    }

    #[test]
    fn what_loudio_wrote_is_kept_until_it_is_put_back() {
        let mut note = note(&["keerty is here"]);
        set_text(&mut note, 0, "Keerthi is here".into());
        set_text(&mut note, 0, "Keerthi is here now".into());
        assert_eq!(note.segments[0].heard.as_deref(), Some("keerty is here"));
        set_text(&mut note, 0, "keerty is here".into());
        assert_eq!(note.segments[0].heard, None);
    }

    #[test]
    fn the_same_mistake_is_counted_and_changed_in_other_lines() {
        let mut note = note(&["Keerthi is here", "ask keerty, then Keerty again", "keertys are birds"]);
        assert_eq!(count_elsewhere(&note, 0, "keerty", "Keerthi"), 2);
        change_in(&mut note, "keerty", "Keerthi");
        assert_eq!(note.segments[1].text, "ask Keerthi, then Keerthi again");
        assert_eq!(note.segments[1].heard.as_deref(), Some("ask keerty, then Keerty again"));
        assert_eq!(note.segments[2].text, "keertys are birds");
        assert_eq!(note.segments[2].heard, None);
    }
}
