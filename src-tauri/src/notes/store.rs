//! Notes on disk: one JSON file per note, written whole and moved into place, so
//! a crash during a long meeting loses at most the piece being transcribed.

use std::{fs, path::PathBuf};

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

use crate::paths::app_data_dir;

pub const CHANGED_EVENT: &str = "notes://changed";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    /// "you" (the microphone) or "others" (the computer's sound output).
    pub source: String,
    /// Since the note started.
    pub start_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub title: String,
    pub created_at_ms: u64,
    #[serde(default)]
    pub ended_at_ms: Option<u64>,
    /// "recording", "summarizing" or "done".
    pub status: String,
    #[serde(default)]
    pub segments: Vec<Segment>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub decisions: Vec<String>,
    #[serde(default)]
    pub action_items: Vec<String>,
    /// Something the reader should know, such as only the microphone being
    /// recorded.
    #[serde(default)]
    pub problem: Option<String>,
}

/// What the list of notes shows.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteListing {
    pub id: String,
    pub title: String,
    pub created_at_ms: u64,
    pub ended_at_ms: Option<u64>,
    pub status: String,
    pub words: usize,
}

fn notes_dir(app: &AppHandle) -> Result<PathBuf> {
    let dir = app_data_dir(app)?.join("notes");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn note_path(app: &AppHandle, id: &str) -> Result<PathBuf> {
    // Only ids Loudio made: anything else could name a file outside the folder.
    let id = Uuid::parse_str(id).map_err(|_| anyhow!("Not a note: {id}"))?;
    Ok(notes_dir(app)?.join(format!("{id}.json")))
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn create(app: &AppHandle, title: String) -> Result<Note> {
    let note = Note {
        id: Uuid::new_v4().to_string(),
        title,
        created_at_ms: now_ms(),
        ended_at_ms: None,
        status: "recording".into(),
        segments: Vec::new(),
        summary: None,
        decisions: Vec::new(),
        action_items: Vec::new(),
        problem: None,
    };
    save(app, &note)?;
    Ok(note)
}

pub fn save(app: &AppHandle, note: &Note) -> Result<()> {
    let path = note_path(app, &note.id)?;
    let partial = path.with_extension("json.part");
    fs::write(&partial, serde_json::to_vec(note)?)
        .with_context(|| format!("Could not write {}", partial.display()))?;
    fs::rename(&partial, &path)?;
    let _ = app.emit(CHANGED_EVENT, &note.id);
    Ok(())
}

pub fn load(app: &AppHandle, id: &str) -> Result<Note> {
    let path = note_path(app, id)?;
    let bytes = fs::read(&path).with_context(|| format!("No note {id}"))?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub fn list(app: &AppHandle) -> Result<Vec<NoteListing>> {
    let mut notes: Vec<NoteListing> = fs::read_dir(notes_dir(app)?)?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .filter_map(|path| fs::read(path).ok())
        .filter_map(|bytes| serde_json::from_slice::<Note>(&bytes).ok())
        .map(|note| NoteListing {
            words: note
                .segments
                .iter()
                .map(|segment| segment.text.split_whitespace().count())
                .sum(),
            id: note.id,
            title: note.title,
            created_at_ms: note.created_at_ms,
            ended_at_ms: note.ended_at_ms,
            status: note.status,
        })
        .collect();
    notes.sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
    Ok(notes)
}

pub fn delete(app: &AppHandle, id: &str) -> Result<()> {
    let path = note_path(app, id)?;
    match fs::remove_file(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let _ = app.emit(CHANGED_EVENT, id);
    Ok(())
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Whether a line heard on the microphone is the call coming out of the
/// speakers: without headphones the microphone hears the others too.
pub fn is_echo(text: &str, start_ms: u64, segments: &[Segment]) -> bool {
    let mine = words(text);
    if mine.len() < 3 {
        return false;
    }
    segments
        .iter()
        .filter(|segment| segment.source == "others")
        .filter(|segment| segment.start_ms.abs_diff(start_ms) <= 15_000)
        .any(|segment| {
            let theirs: std::collections::HashSet<String> = words(&segment.text).into_iter().collect();
            let shared = mine.iter().filter(|word| theirs.contains(*word)).count();
            shared * 10 >= mine.len() * 6
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn others(start_ms: u64, text: &str) -> Segment {
        Segment { source: "others".into(), start_ms, text: text.into() }
    }

    #[test]
    fn the_call_heard_through_the_microphone_is_an_echo() {
        let said = [others(10_000, "Let's move the launch to the second week of March.")];
        assert!(is_echo("let's move the launch to the second week of march", 11_500, &said));
    }

    #[test]
    fn your_own_reply_is_not_an_echo() {
        let said = [others(10_000, "Let's move the launch to the second week of March.")];
        assert!(!is_echo("That works for me, I will update the plan today.", 14_000, &said));
        // The same words much later are a new remark, not an echo.
        assert!(!is_echo("let's move the launch to the second week of march", 90_000, &said));
        assert!(!is_echo("okay", 10_500, &said));
    }
}
