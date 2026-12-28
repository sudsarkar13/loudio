//! What the Hindsight page shows and changes.

use std::{fs, path::Path};

use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use serde::Serialize;
use serde_json::json;
use tauri::AppHandle;

use super::{
    book::{day_of, Feedback, Note},
    change, dir, now_ms,
    report::{self, Report, Working},
};
use crate::diagnostics::say;

/// Letters of one feedback.
const MOST_WORDS: usize = 4_000;
const MOST_PICTURES: usize = 4;
/// The page makes them smaller first.
const MOST_PICTURE_BYTES: usize = 3 * 1024 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    #[serde(flatten)]
    note: Note,
    /// "Browser".
    feature_name: &'static str,
    is_wish: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    version: String,
    /// The last seen first.
    notes: Vec<Shown>,
    /// Today first.
    reports: Vec<Report>,
    workings: Vec<Working>,
}

fn look(dir: &Path, version: &str) -> Result<Look> {
    let mut found = None;
    change(dir, |book| {
        let mut notes: Vec<Shown> = book
            .notes
            .iter()
            .map(|note| Shown {
                note: note.clone(),
                feature_name: if note.feedback.is_some() { "Your feedback" } else { super::features::get(&note.feature).name },
                is_wish: report::is_wish(note),
            })
            .collect();
        notes.sort_by_key(|shown| std::cmp::Reverse(shown.note.last_ms));
        found = Some(Look { version: version.into(), notes, reports: report::reports(book, &day_of(now_ms())), workings: report::workings(book, version) });
        false
    })?;
    found.context("The notes could not be read")
}

/// A picture that is not one, or too large, stops all of it: nothing is lost quietly.
fn keep(dir: &Path, version: &str, is_wish: bool, words: &str, pictures: &[String]) -> Result<()> {
    let words = words.trim();
    ensure!(!words.is_empty() || !pictures.is_empty(), "Write something or add a picture first.");
    ensure!(words.chars().count() <= MOST_WORDS, "That is too long. At most {MOST_WORDS} letters are kept.");
    ensure!(pictures.len() <= MOST_PICTURES, "At most {MOST_PICTURES} pictures can be added.");
    let pictures = pictures
        .iter()
        .map(|picture| {
            let bytes = BASE64.decode(picture).context("A picture could not be read.")?;
            ensure!(bytes.starts_with(&[0xFF, 0xD8, 0xFF]) && bytes.len() <= MOST_PICTURE_BYTES, "A picture could not be used.");
            Ok(bytes)
        })
        .collect::<Result<Vec<_>>>()?;

    let folder = dir.join("pictures");
    let mut names = Vec::new();
    let kept = (|| {
        if !pictures.is_empty() {
            fs::create_dir_all(&folder)?;
        }
        for picture in pictures {
            names.push(format!("{}.jpg", uuid::Uuid::new_v4()));
            fs::write(folder.join(&names[names.len() - 1]), picture)?;
        }
        change(dir, |book| {
            book.tell(Feedback { words: words.into(), pictures: names.clone() }, is_wish, version, now_ms());
            true
        })
    })();
    if kept.is_err() {
        names.iter().for_each(|name| drop(fs::remove_file(folder.join(name))));
    }
    kept
}

fn delete(dir: &Path, id: &str) -> Result<()> {
    let mut gone = None;
    change(dir, |book| {
        gone = book.remove(id);
        gone.is_some()
    })?;
    for picture in gone.and_then(|note| note.feedback).map(|feedback| feedback.pictures).unwrap_or_default() {
        match fs::remove_file(dir.join("pictures").join(picture)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error).context("The note is deleted, but one of its pictures is not"),
            _ => {}
        }
    }
    Ok(())
}

/// Only a picture that a note has: `name` comes from the window.
fn picture(dir: &Path, name: &str) -> Result<String> {
    let mut is_known = false;
    change(dir, |book| {
        is_known = book.notes.iter().filter_map(|note| note.feedback.as_ref()).any(|feedback| feedback.pictures.iter().any(|known| known == name));
        false
    })?;
    ensure!(is_known, "This picture is not there any more.");
    let bytes = fs::read(dir.join("pictures").join(name)).context("The picture could not be read")?;
    Ok(format!("data:image/jpeg;base64,{}", BASE64.encode(bytes)))
}

fn text(error: anyhow::Error) -> String {
    format!("{error:#}")
}

#[tauri::command(async)]
pub fn hindsight_look(app: AppHandle) -> Result<Look, String> {
    dir(&app).and_then(|dir| look(&dir, &app.package_info().version.to_string())).map_err(text)
}

#[tauri::command(async)]
pub fn hindsight_tell(app: AppHandle, is_wish: bool, words: String, pictures: Vec<String>) -> Result<(), String> {
    let kept = dir(&app).and_then(|dir| keep(&dir, &app.package_info().version.to_string(), is_wish, &words, &pictures));
    if let Err(error) = &kept {
        // What was not accepted is told on the page; only the disk failing is a failure.
        if error.downcast_ref::<std::io::Error>().is_some() {
            say(&app, "error", "hindsight", "Feedback was not kept", json!({ "detail": format!("{error:#}") }));
        }
    }
    kept.map_err(text)
}

#[tauri::command(async)]
pub fn hindsight_delete(app: AppHandle, id: String) -> Result<(), String> {
    dir(&app).and_then(|dir| delete(&dir, &id)).map_err(text)
}

#[tauri::command(async)]
pub fn hindsight_picture(app: AppHandle, name: String) -> Result<String, String> {
    dir(&app).and_then(|dir| picture(&dir, &name)).map_err(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feedback_is_kept_shown_and_deleted_with_its_pictures() {
        let dir = std::env::temp_dir().join(format!("loudio-hindsight-page-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let photo = BASE64.encode([0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3]);
        let files = || fs::read_dir(dir.join("pictures")).map(|files| files.count()).unwrap_or_default();

        assert!(keep(&dir, "1", false, "  ", &[]).is_err());
        assert!(keep(&dir, "1", false, "no picture", &[photo.clone(), BASE64.encode("<svg>")]).is_err());
        assert!(keep(&dir, "1", false, "too many", &vec![photo.clone(); MOST_PICTURES + 1]).is_err());
        assert_eq!((files(), look(&dir, "1").unwrap().notes.len()), (0, 0));

        keep(&dir, "1", true, "A darker page", &[photo.clone()]).unwrap();
        let shown = look(&dir, "1").unwrap().notes.remove(0);
        assert!(shown.is_wish);
        assert_eq!((shown.feature_name, files()), ("Your feedback", 1));
        let name = &shown.note.feedback.as_ref().unwrap().pictures[0];
        assert_eq!(picture(&dir, name).unwrap(), format!("data:image/jpeg;base64,{photo}"));
        assert!(picture(&dir, "../notes.json").is_err());

        delete(&dir, &shown.note.id).unwrap();
        delete(&dir, &shown.note.id).unwrap();
        assert_eq!((files(), look(&dir, "1").unwrap().notes.len()), (0, 0));
        fs::remove_dir_all(dir).unwrap();
    }
}
