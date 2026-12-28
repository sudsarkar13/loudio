//! What was dictated or transcribed, kept as text only.
//!
//! One small JSON file per entry, so a write never has to rewrite the rest and
//! deleting an entry removes exactly that file. Audio is not kept here: a
//! dictation's recording is deleted as soon as it is transcribed.

use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

use crate::paths::{app_data_dir, to_epoch_ms};

/// Sent after any change, so every open page shows the same list.
pub const CHANGED_EVENT: &str = "history://changed";

/// The oldest entries go once there are more than this.
const MAX_ENTRIES: usize = 2000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    pub created_at_ms: u64,
    /// "dictation" or "file".
    pub source: String,
    pub text: String,
    /// The transcribed file's name, for entries made from a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
    /// Set when the file is one of Loudio's own recordings, so deleting the
    /// recording can delete its text too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recording_stem: Option<String>,
}

fn history_dir(app: &AppHandle) -> Result<PathBuf> {
    let dir = app_data_dir(app)?.join("history");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn notify(app: &AppHandle) {
    let _ = app.emit(CHANGED_EVENT, ());
}

pub fn add(
    app: &AppHandle,
    source: &str,
    text: &str,
    file: Option<&Path>,
    recording_stem: Option<String>,
) -> Result<HistoryEntry> {
    let entry = add_in(&history_dir(app)?, source, text, file, recording_stem)?;
    notify(app);
    Ok(entry)
}

/// Saves a finished dictation, unless the user switched history off.
pub fn record_dictation(app: &AppHandle, text: &str) {
    let keep = crate::paths::settings_path(app)
        .and_then(|path| crate::models::AppSettings::load_or_default(&path))
        .map(|settings| settings.keep_history)
        .unwrap_or(true);
    if keep {
        // A full stop in front ended the sentence it was dictated after.
        let text = text.strip_prefix(". ").unwrap_or(text);
        if let Err(error) = add(app, "dictation", text, None, None) {
            crate::diagnostics::say(app, "error", "history", format!("A dictation was not saved: {error:#}"), serde_json::Value::Null);
        }
    }
}

pub fn list(app: &AppHandle) -> Result<Vec<HistoryEntry>> {
    list_in(&history_dir(app)?)
}

pub fn delete(app: &AppHandle, id: &str) -> Result<()> {
    delete_in(&history_dir(app)?, id)?;
    notify(app);
    Ok(())
}

pub fn clear(app: &AppHandle) -> Result<()> {
    clear_in(&history_dir(app)?)?;
    notify(app);
    Ok(())
}

/// Removes the text made from one of Loudio's recordings, when that recording
/// is deleted.
pub fn delete_for_recording(app: &AppHandle, stem: &str) {
    let Ok(dir) = history_dir(app) else {
        return;
    };
    let Ok(entries) = list_in(&dir) else {
        return;
    };
    let mut changed = false;
    for entry in entries {
        if entry.recording_stem.as_deref() == Some(stem) {
            changed |= delete_in(&dir, &entry.id).is_ok();
        }
    }
    if changed {
        notify(app);
    }
}

fn entry_path(dir: &Path, id: &str) -> Result<PathBuf> {
    // Only ids Loudio made: anything else could name a file outside the folder.
    let id = Uuid::parse_str(id).map_err(|_| anyhow!("Not a history entry: {id}"))?;
    Ok(dir.join(format!("{id}.json")))
}

fn add_in(
    dir: &Path,
    source: &str,
    text: &str,
    file: Option<&Path>,
    recording_stem: Option<String>,
) -> Result<HistoryEntry> {
    let entry = HistoryEntry {
        id: Uuid::new_v4().to_string(),
        created_at_ms: to_epoch_ms(SystemTime::now()) as u64,
        source: source.to_string(),
        text: text.trim().to_string(),
        file_name: file
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().to_string()),
        recording_stem,
    };

    let path = entry_path(dir, &entry.id)?;
    // Written whole and then moved into place, so a crash never leaves half an
    // entry that would fail to read.
    let partial = path.with_extension("json.part");
    fs::write(&partial, serde_json::to_vec(&entry)?)
        .with_context(|| format!("Could not write {}", partial.display()))?;
    fs::rename(&partial, &path)?;

    prune(dir)?;
    Ok(entry)
}

/// Newest first. An unreadable file is skipped rather than hiding the rest.
fn list_in(dir: &Path) -> Result<Vec<HistoryEntry>> {
    let mut entries: Vec<HistoryEntry> = fs::read_dir(dir)?
        .flatten()
        .map(|item| item.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .filter_map(|path| fs::read(&path).ok())
        .filter_map(|bytes| serde_json::from_slice(&bytes).ok())
        .collect();
    entries.sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
    Ok(entries)
}

fn delete_in(dir: &Path, id: &str) -> Result<()> {
    let path = entry_path(dir, id)?;
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        // Already gone is the outcome that was asked for.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).with_context(|| format!("Could not delete {}", path.display())),
    }
}

fn clear_in(dir: &Path) -> Result<()> {
    for item in fs::read_dir(dir)?.flatten() {
        let path = item.path();
        let is_entry = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(".json") || name.ends_with(".json.part"));
        if is_entry {
            fs::remove_file(&path)
                .with_context(|| format!("Could not delete {}", path.display()))?;
        }
    }
    Ok(())
}

fn prune(dir: &Path) -> Result<()> {
    let entries = list_in(dir)?;
    for old in entries.iter().skip(MAX_ENTRIES) {
        delete_in(dir, &old.id)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("loudio-history-{name}-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn entries_are_listed_newest_first_and_deleted_one_by_one() {
        let dir = temp_dir("order");
        let first = add_in(&dir, "dictation", " hello ", None, None).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        let second = add_in(&dir, "file", "world", Some(Path::new("/x/talk.m4a")), None).unwrap();

        let listed = list_in(&dir).unwrap();
        assert_eq!(listed, vec![second.clone(), first.clone()]);
        assert_eq!(listed[1].text, "hello");
        assert_eq!(listed[0].file_name.as_deref(), Some("talk.m4a"));

        delete_in(&dir, &first.id).unwrap();
        assert_eq!(list_in(&dir).unwrap(), vec![second]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn an_id_cannot_reach_outside_the_folder() {
        let dir = temp_dir("escape");
        assert!(delete_in(&dir, "../settings").is_err());
        assert!(delete_in(&dir, "/etc/hosts").is_err());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn deleting_twice_is_not_an_error() {
        let dir = temp_dir("twice");
        let entry = add_in(&dir, "dictation", "x", None, None).unwrap();
        delete_in(&dir, &entry.id).unwrap();
        delete_in(&dir, &entry.id).unwrap();
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn clearing_leaves_other_files_alone() {
        let dir = temp_dir("clear");
        add_in(&dir, "dictation", "x", None, None).unwrap();
        fs::write(dir.join("notes.txt"), "keep").unwrap();
        clear_in(&dir).unwrap();
        assert!(list_in(&dir).unwrap().is_empty());
        assert!(dir.join("notes.txt").exists());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn an_unreadable_file_does_not_hide_the_rest() {
        let dir = temp_dir("broken");
        let entry = add_in(&dir, "dictation", "fine", None, None).unwrap();
        fs::write(dir.join(format!("{}.json", Uuid::new_v4())), "{not json").unwrap();
        assert_eq!(list_in(&dir).unwrap(), vec![entry]);
        fs::remove_dir_all(&dir).ok();
    }
}
