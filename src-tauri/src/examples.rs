//! Examples to train a model with: what was said, and how it should be
//! written. Kept only while the person has switched it on, as text in one file
//! on this computer. A dictation's recording, the app it was typed into and the
//! text around the cursor are never part of one.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

use crate::paths::{app_data_dir, to_epoch_ms};

/// Sent after any change, so an open page shows the same list.
pub const CHANGED_EVENT: &str = "examples://changed";

/// The oldest unapproved ones go once there are more than this.
const MAX_EXAMPLES: usize = 5000;
/// A shorter dictation teaches nothing; a longer one is not rewritten whole.
const WORDS: std::ops::RangeInclusive<usize> = 4..=400;

/// Two dictations can finish together, and each change rewrites the file.
static LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Example {
    pub id: String,
    pub created_at_ms: u64,
    /// As Whisper heard it, before any tone.
    pub said: String,
    /// As it should be written: the model's text until the person changes it.
    pub written: String,
    /// "exact", "light", "clearer" or "shorter".
    pub tone: String,
    /// The rewriting model that wrote it. Some licences limit what may be
    /// trained on their model's text.
    pub model: String,
    /// Approved by the person; only these are exported.
    #[serde(default)]
    pub approved: bool,
    /// Changed by the person from what the model wrote.
    #[serde(default)]
    pub edited: bool,
}

fn examples_path(app: &AppHandle) -> Result<PathBuf> {
    Ok(app_data_dir(app)?.join("examples.json"))
}

/// Keeps a finished dictation, if the person switched examples on. Called for
/// dictations only: a note or a file can hold other people's words.
pub fn record_dictation(app: &AppHandle, said: &str, written: &str) {
    let settings = crate::paths::settings_path(app)
        .and_then(|path| crate::models::AppSettings::load_or_default(&path));
    let Ok(settings) = settings else {
        return;
    };
    if !settings.keep_examples || !worth_keeping(said, written) {
        return;
    }
    let saved = change(app, |examples| {
        examples.push(Example {
            id: Uuid::new_v4().to_string(),
            created_at_ms: to_epoch_ms(SystemTime::now()) as u64,
            said: said.trim().to_string(),
            written: written.trim().to_string(),
            tone: settings.cleanup_level.clone(),
            model: settings.rewrite_model.clone(),
            approved: false,
            edited: false,
        });
        prune(examples, MAX_EXAMPLES);
        Ok(())
    });
    let (level, message) = match saved {
        Ok(_) => ("info", "Kept an example".to_string()),
        Err(error) => ("error", format!("Could not keep the example: {error:#}")),
    };
    crate::diagnostics::say(app, level, "examples", message, serde_json::Value::Null);
}

/// Newest first.
pub fn list(app: &AppHandle) -> Result<Vec<Example>> {
    let mut examples = read(&examples_path(app)?)?;
    examples.reverse();
    Ok(examples)
}

/// Approves an example with the text the person settled on.
pub fn approve(app: &AppHandle, id: &str, written: &str) -> Result<()> {
    change(app, |examples| approve_in(examples, id, written))
}

pub fn delete(app: &AppHandle, id: &str) -> Result<()> {
    change(app, |examples| {
        examples.retain(|example| example.id != id);
        Ok(())
    })
}

pub fn clear(app: &AppHandle) -> Result<()> {
    change(app, |examples| {
        examples.clear();
        Ok(())
    })
}

fn change(app: &AppHandle, edit: impl FnOnce(&mut Vec<Example>) -> Result<()>) -> Result<()> {
    {
        let _guard = LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let path = examples_path(app)?;
        let mut examples = read(&path)?;
        edit(&mut examples)?;
        write(&path, &examples)?;
    }
    let _ = app.emit(CHANGED_EVENT, ());
    Ok(())
}

fn read(path: &Path) -> Result<Vec<Example>> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).with_context(|| format!("Could not read {}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error).with_context(|| format!("Could not read {}", path.display())),
    }
}

/// Written whole and then moved into place, so a crash never loses the rest.
fn write(path: &Path, examples: &[Example]) -> Result<()> {
    let partial = path.with_extension("json.part");
    fs::write(&partial, serde_json::to_vec(examples)?)
        .with_context(|| format!("Could not write {}", partial.display()))?;
    fs::rename(&partial, path)?;
    Ok(())
}

fn worth_keeping(said: &str, written: &str) -> bool {
    !written.trim().is_empty() && WORDS.contains(&said.split_whitespace().count())
}

fn approve_in(examples: &mut [Example], id: &str, written: &str) -> Result<()> {
    let written = written.trim();
    if written.is_empty() {
        return Err(anyhow!("An example needs the text it should become."));
    }
    let example = examples
        .iter_mut()
        .find(|example| example.id == id)
        .ok_or_else(|| anyhow!("That example is no longer there."))?;
    example.edited |= example.written != written;
    example.written = written.to_string();
    example.approved = true;
    Ok(())
}

/// Drops the oldest until `most` are left, keeping what the person approved.
fn prune(examples: &mut Vec<Example>, most: usize) {
    let mut extra = examples.len().saturating_sub(most);
    examples.retain(|example| {
        let drop = extra > 0 && !example.approved;
        extra -= usize::from(drop);
        !drop
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(id: &str, approved: bool) -> Example {
        Example {
            id: id.into(),
            created_at_ms: 1,
            said: "um send it on tuesday no wednesday".into(),
            written: "Send it on Wednesday.".into(),
            tone: "clearer".into(),
            model: "gemma4-e2b".into(),
            approved,
            edited: false,
        }
    }

    #[test]
    fn examples_survive_being_written_and_read() {
        let path = std::env::temp_dir().join(format!("loudio-examples-{}.json", Uuid::new_v4()));
        assert!(read(&path).unwrap().is_empty());
        let examples = vec![example("a", false), example("b", true)];
        write(&path, &examples).unwrap();
        assert_eq!(read(&path).unwrap(), examples);
        // A damaged file is an error, not an empty list that replaces it.
        fs::write(&path, "[{").unwrap();
        assert!(read(&path).is_err());
        fs::remove_file(&path).ok();
    }

    #[test]
    fn approving_keeps_the_persons_text() {
        let mut examples = vec![example("a", false), example("b", false)];
        approve_in(&mut examples, "a", " Send it on Wednesday. ").unwrap();
        assert!(examples[0].approved && !examples[0].edited);
        approve_in(&mut examples, "b", "Please send it on Wednesday.").unwrap();
        assert!(examples[1].edited);
        // Approved again unchanged, it is still the person's text.
        approve_in(&mut examples, "b", "Please send it on Wednesday.").unwrap();
        assert!(examples[1].edited);
        assert!(approve_in(&mut examples, "a", "  ").is_err());
        assert!(approve_in(&mut examples, "gone", "x").is_err());
    }

    #[test]
    fn the_oldest_unapproved_go_first() {
        let mut examples = vec![example("old", true), example("a", false), example("b", false), example("c", false)];
        prune(&mut examples, 2);
        let left: Vec<&str> = examples.iter().map(|example| example.id.as_str()).collect();
        assert_eq!(left, ["old", "c"]);
    }

    #[test]
    fn very_short_and_empty_ones_are_not_kept() {
        assert!(worth_keeping("send it on tuesday", "Send it on Tuesday."));
        assert!(!worth_keeping("hello there", "Hello there."));
        assert!(!worth_keeping("send it on tuesday", " "));
        assert!(!worth_keeping(&"word ".repeat(401), "x"));
    }
}
