//! What the Hindsight page shows and changes.

use std::{fs, path::Path};

use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use serde::Serialize;
use serde_json::json;
use tauri::AppHandle;

use super::{
    book::{day_of, Feedback, Issue, IssueState, Note},
    change, dir,
    github::{self, Account},
    issue::{self, Prepared},
    now_ms,
    post::is_on_its_way,
    report::{self, Report, Working},
    shot, write,
};
use crate::diagnostics::say;

/// Letters of one feedback.
const MOST_WORDS: usize = 4_000;
const MOST_PICTURES: usize = 4;
const MOST_TITLE: usize = 200;
/// Of an issue: what the person wrote, and the facts under it.
const MOST_ISSUE: usize = 8_000;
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
    /// What could be posted, the last seen first.
    issues: Vec<Prepared>,
    github: OnGithub,
}

/// How issues get to GitHub.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnGithub {
    #[serde(flatten)]
    account: Account,
    /// Whether this version has a GitHub App to sign in with.
    can_sign_in: bool,
    takes_pictures: bool,
}

fn on_github(dir: &Path) -> OnGithub {
    let place = github::place();
    OnGithub { account: github::account(dir), can_sign_in: !place.client_id.is_empty(), takes_pictures: place.pictures_issue.is_some() }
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
        let issues = notes.iter().filter_map(|shown| issue::prepared(&shown.note)).collect();
        found = Some(Look { version: version.into(), notes, reports: report::reports(book, &day_of(now_ms())), workings: report::workings(book, version), issues, github: on_github(dir) });
        false
    })?;
    found.context("The notes could not be read")
}

/// Writes the pictures, then lets `kept` note their names. A picture that is not
/// one, or too large, stops all of it: nothing is lost quietly.
fn with_pictures(dir: &Path, pictures: &[String], kept: impl FnOnce(&[String]) -> Result<()>) -> Result<()> {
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
    let done = (|| {
        if !pictures.is_empty() {
            fs::create_dir_all(&folder)?;
        }
        for picture in pictures {
            names.push(format!("{}.jpg", uuid::Uuid::new_v4()));
            fs::write(folder.join(&names[names.len() - 1]), picture)?;
        }
        kept(&names)
    })();
    if done.is_err() {
        names.iter().for_each(|name| drop(fs::remove_file(folder.join(name))));
    }
    done
}

fn keep(dir: &Path, version: &str, is_wish: bool, words: &str, pictures: &[String]) -> Result<()> {
    let words = words.trim();
    ensure!(!words.is_empty() || !pictures.is_empty(), "Write something or add a picture first.");
    ensure!(words.chars().count() <= MOST_WORDS, "That is too long. At most {MOST_WORDS} letters are kept.");
    ensure!(pictures.len() <= MOST_PICTURES, "At most {MOST_PICTURES} pictures can be added.");
    with_pictures(dir, pictures, |names| {
        change(dir, |book| {
            book.tell(Feedback { words: words.into(), pictures: names.to_vec() }, is_wish, version, now_ms());
            true
        })
    })
}

const GOING: &str = "This is on its way to GitHub. Wait until that is done.";

/// What the person made of an issue.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edited {
    title: String,
    text: String,
    /// Of the pictures it had, those that stay.
    pictures: Vec<String>,
    /// New ones: JPEG, as base64.
    added: Vec<String>,
    state: IssueState,
}

fn save_issue(dir: &Path, id: &str, edited: &Edited) -> Result<()> {
    let (title, text) = (edited.title.trim(), edited.text.trim());
    ensure!(!title.is_empty(), "Give it a title first.");
    ensure!(title.chars().count() <= MOST_TITLE, "The title is too long. At most {MOST_TITLE} letters.");
    ensure!(text.chars().count() <= MOST_ISSUE, "The text is too long. At most {MOST_ISSUE} letters.");
    ensure!(edited.pictures.len() + edited.added.len() <= MOST_PICTURES, "At most {MOST_PICTURES} pictures can be added.");
    with_pictures(dir, &edited.added, |added| {
        let (mut is_there, mut is_on_github, mut is_going) = (false, false, false);
        change(dir, |book| {
            let Some(note) = book.notes.iter_mut().find(|note| note.id == id) else { return false };
            is_there = true;
            // Asked in here, as posting reads the notes after it says so.
            is_going = is_on_its_way(id);
            if is_going {
                return false;
            }
            let before = note.pictures();
            // Only names it had: they come from the window.
            let pictures = edited.pictures.iter().filter(|name| before.contains(name)).chain(added).cloned().collect();
            let was = note.issue.take();
            if was.as_ref().is_some_and(Issue::is_out) || edited.state == IssueState::Posted {
                note.issue = was;
                is_on_github = true;
                return false;
            }
            let mark = was.and_then(|issue| issue.mark);
            note.issue = Some(Issue { title: title.into(), text: text.into(), pictures, state: edited.state, mark, posted: None, sent: Vec::new(), begun: false });
            // From here on it belongs to the issue.
            note.shot = None;
            true
        })?;
        ensure!(is_there, "This is not there any more.");
        ensure!(!is_going, GOING);
        ensure!(!is_on_github, "This is on GitHub already. Take it back first.");
        Ok(())
    })
}

/// Makes an issue of a note that was not offered, or was dropped before.
fn prepare(dir: &Path, id: &str) -> Result<()> {
    let mut is_there = false;
    change(dir, |book| {
        let Some(note) = book.notes.iter_mut().find(|note| note.id == id) else { return false };
        is_there = true;
        // One that is on its way already stays.
        if note.issue.as_ref().is_some_and(|issue| issue.state != IssueState::Dropped) {
            return false;
        }
        note.issue = Some(issue::draft(note));
        note.shot = None;
        true
    })?;
    ensure!(is_there, "This is not there any more.");
    Ok(())
}

/// Keeps a picture of the window with the failure it shows.
fn keep_shot(dir: &Path, id: &str, picture: &str) -> Result<()> {
    with_pictures(dir, &[picture.to_string()], |names| {
        let mut is_kept = false;
        change(dir, |book| {
            if let Some(note) = book.notes.iter_mut().find(|note| note.id == id && note.wants_shot()) {
                note.shot = names.first().cloned();
                is_kept = true;
            }
            is_kept
        })?;
        ensure!(is_kept, "This needs no picture any more.");
        Ok(())
    })
}

fn delete(dir: &Path, id: &str) -> Result<()> {
    let (mut gone, mut is_going) = (None, false);
    change(dir, |book| {
        is_going = is_on_its_way(id);
        if !is_going {
            gone = book.remove(id);
        }
        gone.is_some()
    })?;
    ensure!(!is_going, GOING);
    let is_left = |note: Note| note.pictures().into_iter().any(|name| dir.join("pictures").join(name).exists());
    ensure!(!gone.is_some_and(is_left), "The note is deleted, but one of its pictures is not.");
    Ok(())
}

/// Only a picture that a note has: `name` comes from the window.
fn picture(dir: &Path, name: &str) -> Result<String> {
    let mut is_known = false;
    change(dir, |book| {
        is_known = book.notes.iter().any(|note| note.pictures().into_iter().any(|known| known == name));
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

/// For Settings, without reading the notes.
#[tauri::command(async)]
pub fn hindsight_github(app: AppHandle) -> Result<OnGithub, String> {
    dir(&app).map(|dir| on_github(&dir)).map_err(text)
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
pub fn hindsight_issue(app: AppHandle, id: String, issue: Edited) -> Result<(), String> {
    dir(&app).and_then(|dir| save_issue(&dir, &id, &issue)).map_err(text)
}

#[tauri::command(async)]
pub fn hindsight_prepare(app: AppHandle, id: String) -> Result<(), String> {
    dir(&app).and_then(|dir| prepare(&dir, &id)).map_err(text)
}

/// Words an issue as it was last kept. Nothing is changed: the page shows it.
#[tauri::command]
pub async fn hindsight_write(app: AppHandle, id: String) -> Result<write::Written, String> {
    let dir = dir(&app).map_err(text)?;
    write::write(&app, &dir, &id).await.map_err(text)
}

/// Loudio's own window as a PNG, as base64. Only what the window draws: no
/// other app, and nothing that lies over it.
#[tauri::command]
pub async fn hindsight_shoot(window: tauri::WebviewWindow) -> Result<String, String> {
    shot::take(&window).await.map(|png| BASE64.encode(png)).map_err(text)
}

/// The picture that was just pasted, as a PNG in base64, where the page was not
/// given it.
#[tauri::command]
pub async fn hindsight_pasted(app: AppHandle) -> Result<Option<String>, String> {
    shot::pasted(&app).await.map(|png| png.map(|png| BASE64.encode(png))).map_err(text)
}

#[tauri::command(async)]
pub fn hindsight_shot(app: AppHandle, id: String, picture: String) -> Result<(), String> {
    dir(&app).and_then(|dir| keep_shot(&dir, &id, &picture)).map_err(text)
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

    #[test]
    fn an_issue_keeps_what_the_person_made_of_it() {
        use crate::hindsight::{
            book::{Matter, Sight},
            features,
        };
        let dir = std::env::temp_dir().join(format!("loudio-hindsight-issue-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let photo = BASE64.encode([0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3]);
        let files = || fs::read_dir(dir.join("pictures")).map(|files| files.count()).unwrap_or_default();
        let fail = || change(&dir, |book| book.take(Sight::Seen(Matter::new(features::get("dictation"), "voice.not-typed", "Not typed")), "1", 5).is_some()).unwrap();
        let edited = |pictures: Vec<String>, added: Vec<String>, state| Edited { title: " Mine ".into(), text: "Words".into(), pictures, added, state };
        fail();
        let id = look(&dir, "1").unwrap().notes[0].note.id.clone();

        // One picture of the window, and only the first.
        keep_shot(&dir, &id, &photo).unwrap();
        assert!(keep_shot(&dir, &id, &photo).is_err());
        assert_eq!((files(), look(&dir, "1").unwrap().issues.len()), (1, 0));
        fail();
        let shot = look(&dir, "1").unwrap().notes[0].note.shot.clone().unwrap();
        assert_eq!(look(&dir, "1").unwrap().issues.len(), 1);

        // Changed: one picture more, and a name it never had is left out.
        save_issue(&dir, &id, &edited(vec![shot, "../notes.json".into()], vec![photo.clone()], IssueState::Approved)).unwrap();
        let kept = look(&dir, "1").unwrap().notes[0].note.issue.clone().unwrap();
        assert_eq!((kept.title.as_str(), kept.pictures.len(), files()), ("Mine", 2, 2));
        assert!(save_issue(&dir, &id, &edited(vec![], vec!["bad".into()], IssueState::Draft)).is_err());
        assert!(save_issue(&dir, "gone", &edited(vec![], vec![photo.clone()], IssueState::Draft)).is_err());
        assert_eq!(files(), 2);

        // Without its pictures, and dropped; then prepared anew by hand.
        save_issue(&dir, &id, &edited(vec![], vec![], IssueState::Dropped)).unwrap();
        assert_eq!((files(), look(&dir, "1").unwrap().issues.len()), (0, 0));
        prepare(&dir, &id).unwrap();
        assert_eq!(look(&dir, "1").unwrap().issues.len(), 1);

        save_issue(&dir, &id, &edited(vec![], vec![photo], IssueState::Draft)).unwrap();
        delete(&dir, &id).unwrap();
        assert_eq!(files(), 0);
        fs::remove_dir_all(dir).unwrap();
    }
}
