//! Chats and tasks on disk: one JSON file each, in Loudio's own folder.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter};

use super::diff::Diff;
use crate::paths::{app_data_dir, to_epoch_ms};

/// Sent with the chat's id after any change to it.
pub const CHANGED_EVENT: &str = "chats://changed";

/// How much Loudio does by itself.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// Asks before it reads or changes anything.
    Every,
    /// Reads by itself, asks before a change.
    #[default]
    Changes,
    /// Looks and proposes. Changes nothing.
    Plan,
    /// Changes files in the folder by itself.
    Alone,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Area {
    Chat,
    Code,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum StepStatus {
    /// For the person's OK.
    Waiting,
    Done,
    Failed,
    Refused,
    /// Done, and put back since.
    Undone,
}

/// What a step did, or wants to do, to a file.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub path: String,
    pub is_new: bool,
    pub diff: Diff,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Thought {
    pub text: String,
    pub ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Message {
    User {
        text: String,
        /// Files the model was given with it.
        #[serde(default)]
        files: Vec<String>,
        /// Their text as it was then: the model reads the same words each
        /// time, so it need not read them anew.
        #[serde(default)]
        context: String,
        /// The memory notes given with it, by number. Their text is read
        /// when the model is asked, so a note forgotten since is left out.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        notes: Vec<u32>,
        at_ms: u64,
    },
    Assistant {
        text: String,
        /// What a model that can think thought before this answer.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        thought: Option<Thought>,
        at_ms: u64,
    },
    Step {
        id: String,
        tool: String,
        arguments: Value,
        /// In words, for the person: "Read src/cart.js".
        label: String,
        status: StepStatus,
        /// What the model was told.
        result: String,
        #[serde(default)]
        change: Option<Change>,
        /// What only the person can do now, such as signing in. Waiting, it
        /// asks for that and not for an OK.
        #[serde(default)]
        turn: Option<String>,
        /// What Undo puts back, in words, where it is not a file or a note:
        /// "2 recordings".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        undo: Option<String>,
        /// What the person can run in a terminal instead.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        command: Option<String>,
        at_ms: u64,
    },
    /// Something went wrong, in words for the person.
    Problem {
        text: String,
        at_ms: u64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chat {
    pub id: String,
    pub area: Area,
    /// The project it works in. A chat has a folder for its own documents.
    #[serde(default)]
    pub project: Option<String>,
    pub title: String,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub messages: Vec<Message>,
    /// The first `summarized` messages, shortened for the model.
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub summarized: usize,
    /// Tokens the conversation took when it was last answered.
    #[serde(default)]
    pub used: u32,
    /// It may use the browser.
    #[serde(default)]
    pub browser: bool,
    /// Websites the person said yes to, in this chat only.
    #[serde(default)]
    pub sites: Vec<String>,
    /// Answers pinned as chapters, by their place in `messages`.
    #[serde(default)]
    pub chapters: Vec<usize>,
    /// What the model was told can be cleaned, by number.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cleanable: Vec<super::clean::Listed>,
    /// The next number for something to clean; a number is never given twice.
    #[serde(default)]
    pub clean_next: u32,
}

impl Chat {
    pub fn is_waiting(&self) -> bool {
        self.messages.iter().any(|message| matches!(message, Message::Step { status: StepStatus::Waiting, .. }))
    }
}

/// What the list in the sidebar shows.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    pub id: String,
    pub area: Area,
    pub project: Option<String>,
    pub title: String,
    pub updated_at_ms: u64,
    /// "working", "waiting" or "idle".
    pub state: &'static str,
}

pub fn now_ms() -> u64 {
    to_epoch_ms(SystemTime::now()) as u64
}

/// One change at a time: a chat can be renamed while it is being answered.
static STORE: Mutex<()> = Mutex::new(());

fn dir(app: &AppHandle) -> Result<PathBuf> {
    let dir = app_data_dir(app)?.join("chats");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Only an id Loudio made, so that it can never name another place.
fn checked(id: &str) -> Result<&str> {
    uuid::Uuid::parse_str(id).map(|_| id).map_err(|_| anyhow!("There is no such chat."))
}

/// Where a chat's documents are.
pub fn documents(app: &AppHandle, id: &str) -> Result<PathBuf> {
    let dir = app_data_dir(app)?.join("documents").join(checked(id)?);
    fs::create_dir_all(&dir)?;
    // As Windows itself writes it, a full path would not start with this one.
    if cfg!(windows) {
        return Ok(dir);
    }
    Ok(dir.canonicalize()?)
}

fn load_from(dir: &Path, id: &str) -> Result<Chat> {
    let bytes = fs::read(dir.join(format!("{}.json", checked(id)?))).map_err(|_| anyhow!("This chat was deleted."))?;
    serde_json::from_slice(&bytes).context("This chat could not be read")
}

fn save_to(dir: &Path, chat: &Chat) -> Result<()> {
    let path = dir.join(format!("{}.json", checked(&chat.id)?));
    let partial = path.with_extension("json.part");
    fs::write(&partial, serde_json::to_vec(chat)?)?;
    Ok(fs::rename(partial, path)?)
}

/// Saves it, and logs a failure: the reason and the chat's id, none of its words.
fn save(app: &AppHandle, dir: &Path, chat: &Chat) -> Result<()> {
    save_to(dir, chat).inspect_err(|error| {
        let fields = serde_json::json!({ "detail": error.to_string(), "chat": chat.id });
        crate::diagnostics::say(app, "error", super::engine::scope(chat.area), "The chat was not saved", fields);
    })
}

pub fn load(app: &AppHandle, id: &str) -> Result<Chat> {
    load_from(&dir(app)?, id)
}

pub fn create(app: &AppHandle, area: Area, project: Option<String>, mode: Mode) -> Result<Chat> {
    let now = now_ms();
    let chat = Chat {
        id: uuid::Uuid::new_v4().to_string(),
        area,
        project,
        title: String::new(),
        created_at_ms: now,
        updated_at_ms: now,
        mode,
        messages: Vec::new(),
        summary: None,
        summarized: 0,
        used: 0,
        browser: false,
        sites: Vec::new(),
        chapters: Vec::new(),
        cleanable: Vec::new(),
        clean_next: 0,
    };
    save(app, &dir(app)?, &chat)?;
    Ok(chat)
}

/// Changes a chat and tells the window. Returns it as saved.
pub fn update(app: &AppHandle, id: &str, change: impl FnOnce(&mut Chat)) -> Result<Chat> {
    let dir = dir(app)?;
    let chat = {
        let _one = STORE.lock().unwrap_or_else(|broken| broken.into_inner());
        let mut chat = load_from(&dir, id)?;
        change(&mut chat);
        chat.updated_at_ms = now_ms();
        save(app, &dir, &chat)?;
        chat
    };
    let _ = app.emit(CHANGED_EVENT, id);
    Ok(chat)
}

pub fn list(app: &AppHandle, working: Option<&str>) -> Result<Vec<Listing>> {
    let mut chats: Vec<Listing> = fs::read_dir(dir(app)?)?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "json"))
        .filter_map(|path| fs::read(path).ok())
        .filter_map(|bytes| serde_json::from_slice::<Chat>(&bytes).ok())
        // One opened and never used.
        .filter(|chat| !chat.messages.is_empty())
        .map(|chat| Listing {
            state: if working == Some(&chat.id) {
                "working"
            } else if chat.is_waiting() {
                "waiting"
            } else {
                "idle"
            },
            id: chat.id,
            area: chat.area,
            project: chat.project,
            title: chat.title,
            updated_at_ms: chat.updated_at_ms,
        })
        .collect();
    chats.sort_by_key(|chat| std::cmp::Reverse(chat.updated_at_ms));
    Ok(chats)
}

/// The chat and what it needs to undo its changes. Its documents stay, in the
/// system's Bin.
pub fn delete(app: &AppHandle, id: &str) -> Result<()> {
    let dir = dir(app)?;
    let file = dir.join(format!("{}.json", checked(id)?));
    {
        let _one = STORE.lock().unwrap_or_else(|broken| broken.into_inner());
        fs::remove_file(file).map_err(|_| anyhow!("This chat was already deleted."))?;
    }
    let _ = fs::remove_dir_all(dir.join("undo").join(id));
    crate::hindsight::forget_chat(app, id);
    let documents = app_data_dir(app)?.join("documents");
    if documents.join(id).is_dir() {
        let empty = fs::read_dir(documents.join(id))?.next().is_none();
        if empty {
            fs::remove_dir(documents.join(id))?;
        } else {
            let _ = super::files::bin(&documents, id);
        }
    }
    let _ = app.emit(CHANGED_EVENT, id);
    Ok(())
}

/// The chats of one area in `dir`, but `working`: each id, and whether it was
/// ever used (one opened and never used is not listed).
fn of_area(dir: &Path, area: Area, working: Option<&str>) -> Vec<(String, bool)> {
    let chats = fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.path());
    let chats = chats.filter(|path| path.extension().is_some_and(|extension| extension == "json"));
    let chats = chats.filter_map(|path| serde_json::from_slice::<Chat>(&fs::read(path).ok()?).ok());
    chats.filter(|chat| chat.area == area && working != Some(chat.id.as_str())).map(|chat| (chat.id, !chat.messages.is_empty())).collect()
}

/// Every chat of one area, as `delete` does each. The one being answered stays.
/// Says how many of those listed went.
pub fn delete_all(app: &AppHandle, area: Area, working: Option<&str>) -> Result<usize> {
    let mut deleted = 0;
    for (id, is_listed) in of_area(&dir(app)?, area, working) {
        if delete(app, &id).is_ok() && is_listed {
            deleted += 1;
        }
    }
    Ok(deleted)
}

/// A file as it was before a change and after it.
#[derive(Serialize, Deserialize)]
pub struct Before {
    pub path: String,
    /// `None`: there was no such file.
    pub before: Option<String>,
    pub after: String,
}

fn undo_path(app: &AppHandle, id: &str, step: &str) -> Result<PathBuf> {
    let dir = dir(app)?.join("undo").join(checked(id)?);
    fs::create_dir_all(&dir)?;
    // The model names its calls; only letters and digits of it are used.
    let step: String = step.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).take(80).collect();
    Ok(dir.join(format!("{step}.json")))
}

pub fn keep_before(app: &AppHandle, id: &str, step: &str, before: &impl Serialize) -> Result<()> {
    Ok(fs::write(undo_path(app, id, step)?, serde_json::to_vec(before)?)?)
}

pub fn before<T: serde::de::DeserializeOwned>(app: &AppHandle, id: &str, step: &str) -> Result<T> {
    let bytes = fs::read(undo_path(app, id, step)?).map_err(|_| anyhow!("The copy from before this change is gone."))?;
    Ok(serde_json::from_slice(&bytes)?)
}

/// A title from the first message: its first line, cut at a word.
pub fn title_from(text: &str) -> String {
    const MOST: usize = 46;
    let line = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("New");
    if line.chars().count() <= MOST {
        return line.trim_end_matches('.').to_string();
    }
    let cut: String = line.chars().take(MOST).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(words, _)| words);
    format!("{}…", cut.trim_end_matches([',', '.', ';', ':']))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deleting_all_takes_one_area_and_leaves_the_one_being_answered() {
        let dir = std::env::temp_dir().join(format!("loudio-chats-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let save = |area: Area, used: bool| {
            let id = uuid::Uuid::new_v4().to_string();
            let mut chat = serde_json::json!({ "id": id, "area": area, "project": null, "title": "", "createdAtMs": 1, "updatedAtMs": 1, "mode": "plan", "messages": [] });
            if used {
                chat["messages"] = serde_json::json!([{ "kind": "user", "text": "Hi", "files": [], "atMs": 1 }]);
            }
            fs::write(dir.join(format!("{id}.json")), chat.to_string()).unwrap();
            id
        };
        let (talk, unused, answering, task) = (save(Area::Chat, true), save(Area::Chat, false), save(Area::Chat, true), save(Area::Code, true));
        fs::write(dir.join("broken.json"), "{").unwrap();
        let mut found = of_area(&dir, Area::Chat, Some(&answering));
        found.sort();
        let mut wanted = vec![(talk, true), (unused, false)];
        wanted.sort();
        assert_eq!(found, wanted);
        assert_eq!(of_area(&dir, Area::Code, None), [(task, true)]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_chat_comes_back_as_it_was_saved() {
        let dir = std::env::temp_dir().join(format!("loudio-chats-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let step = Message::Step {
            id: "a".into(),
            tool: "write_file".into(),
            arguments: serde_json::json!({ "path": "a.txt" }),
            label: "Change a.txt".into(),
            status: StepStatus::Waiting,
            result: String::new(),
            change: Some(Change { path: "a.txt".into(), is_new: true, diff: super::super::diff::diff("", "x") }),
            turn: None,
            undo: None,
            command: None,
            at_ms: 1,
        };
        let chat = Chat {
            id: uuid::Uuid::new_v4().to_string(),
            area: Area::Code,
            project: None,
            title: "T".into(),
            created_at_ms: 1,
            updated_at_ms: 1,
            mode: Mode::Plan,
            messages: vec![step],
            summary: None,
            summarized: 0,
            used: 0,
            browser: false,
            sites: Vec::new(),
            chapters: Vec::new(),
            cleanable: Vec::new(),
            clean_next: 0,
        };
        save_to(&dir, &chat).unwrap();
        let read = load_from(&dir, &chat.id).unwrap();
        assert!(read.is_waiting());
        assert_eq!((read.messages, read.mode), (chat.messages, Mode::Plan));
        for id in ["../settings", "x", ""] {
            assert!(load_from(&dir, id).is_err());
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_title_is_cut_at_a_word() {
        assert_eq!(title_from("\n Fix the cart.\nMore"), "Fix the cart");
        assert_eq!(title_from("The cart page shows prices with three decimals, please fix it"), "The cart page shows prices with three…");
        assert_eq!(title_from(""), "New");
    }
}
