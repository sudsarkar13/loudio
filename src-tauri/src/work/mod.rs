//! Loudio Code: chats and tasks done by the model on this computer.

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod admin;
mod admin_mode;
mod aloud;
mod backups;
mod builds;
mod browsing;
pub mod chats;
mod clean;
mod stop;
mod sweep;
mod computer;
mod diff;
mod engine;
mod files;
mod memory;
mod projects;
mod spoken;
mod warn;
mod voice;
pub mod servers;

use std::{path::PathBuf, sync::Mutex};

use anyhow::{anyhow, Result};
use serde::Serialize;
use tauri::{AppHandle, Manager};
use tokio::sync::watch;

use chats::{Area, Chat, Listing, Message, Mode};
use files::Entry;
use projects::Project;

/// The chat being answered, and how to stop it. One at a time: there is one
/// model, and two answers at once would share its room.
static WORKING: Mutex<Option<(String, watch::Sender<bool>)>> = Mutex::new(None);

fn text_error(error: anyhow::Error) -> String {
    format!("{error:#}")
}

fn working() -> Option<String> {
    WORKING.lock().ok().and_then(|now| now.as_ref().map(|(id, _)| id.clone()))
}

/// Takes the model for `id`, or says who has it.
fn begin(id: &str) -> Result<watch::Receiver<bool>> {
    let mut now = WORKING.lock().map_err(|_| anyhow!("Loudio has to be started again."))?;
    match now.as_ref() {
        Some((other, _)) if other == id => Err(anyhow!("It is still answering. Stop it first.")),
        Some(_) => Err(anyhow!("Another chat is being answered. Wait for it, or stop it.")),
        None => {
            let (stop, stopping) = watch::channel(false);
            *now = Some((id.to_string(), stop));
            Ok(stopping)
        }
    }
}

/// Gives the model back, whatever happened to the answer.
struct Ended(AppHandle, String);

impl Drop for Ended {
    fn drop(&mut self) {
        if let Ok(mut now) = WORKING.lock() {
            *now = None;
        }
        let _ = tauri::Emitter::emit(&self.0, chats::CHANGED_EVENT, &self.1);
    }
}

fn go(app: AppHandle, id: String, mut stopping: watch::Receiver<bool>) {
    tauri::async_runtime::spawn(async move {
        let ended = Ended(app.clone(), id.clone());
        if let Err(error) = engine::run(&app, &id, &mut stopping).await {
            engine::note_no_answer(&app, &id, &format!("{error:#}"));
            let _ = chats::update(&app, &id, |chat| chat.messages.push(engine::problem(&text_error(error))));
        }
        drop(ended);
    });
}

/// A chat, with what the window needs beside it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    chat: Chat,
    working: bool,
    /// Tokens there is room for.
    room: u32,
}

fn opened(chat: Chat) -> Opened {
    Opened { working: working().as_deref() == Some(&chat.id), room: crate::rewrite::converse::room(), chat }
}

#[tauri::command]
pub async fn chats_list(app: AppHandle) -> Result<Vec<Listing>, String> {
    chats::list(&app, working().as_deref()).map_err(text_error)
}

#[tauri::command]
pub async fn chats_get(app: AppHandle, id: String) -> Result<Opened, String> {
    chats::load(&app, &id).map(opened).map_err(text_error)
}

/// Says something in a chat, or starts one. `files` are added to it; with
/// `auto_files`, also those it seems to be about.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn chats_send(
    app: AppHandle,
    id: Option<String>,
    area: Area,
    project: Option<String>,
    mode: Mode,
    text: String,
    files: Vec<String>,
    auto_files: bool,
    browser: bool,
) -> Result<Opened, String> {
    say(&app, id, area, project, mode, text.trim(), files, auto_files, browser).map(opened).map_err(text_error)
}

#[allow(clippy::too_many_arguments)]
fn say(
    app: &AppHandle,
    id: Option<String>,
    area: Area,
    project: Option<String>,
    mode: Mode,
    text: &str,
    mut files: Vec<String>,
    auto_files: bool,
    browser: bool,
) -> Result<Chat> {
    if text.is_empty() {
        return Err(anyhow!("Write a message first."));
    }
    if text.chars().count() > engine::MOST_MESSAGE {
        return Err(anyhow!("That message is too long. Put the text in a file and mention it with @."));
    }
    let chat = match id {
        Some(id) => chats::load(app, &id)?,
        None => {
            let project = match area {
                // A booking, say, needs no folder but its own.
                Area::Code => project.map(|id| projects::get(app, &id)).transpose()?.map(|project| project.id),
                Area::Chat => None,
            };
            chats::create(app, area, project, mode)?
        }
    };
    let root = engine::root(app, &chat)?;
    let stopping = begin(&chat.id)?;
    if auto_files && chat.project.is_some() {
        let there: Vec<String> =
            files::list(&root)?.into_iter().filter(|entry| !entry.is_folder).map(|entry| entry.path).collect();
        for path in engine::pick_files(&there, text) {
            if !files.contains(&path) {
                files.push(path);
            }
        }
    }
    files.truncate(6);
    let (files, context) = engine::with_text(&root, files);
    let notes = if browser && chat.area == Area::Code { Vec::new() } else { engine::notes_for(app, &chat, text) };
    let said = chats::update(app, &chat.id, |chat| {
        chat.mode = mode;
        chat.browser = browser && chat.area == Area::Code;
        // Going on without an answer is a no to what waited.
        for message in &mut chat.messages {
            if let Message::Step { status: status @ chats::StepStatus::Waiting, result, .. } = message {
                *status = chats::StepStatus::Refused;
                *result = engine::NOT_ALLOWED.into();
            }
        }
        if chat.title.is_empty() {
            chat.title = chats::title_from(text);
        }
        chat.messages.push(Message::User { text: text.to_string(), files, context, notes, at_ms: chats::now_ms() });
    });
    match said {
        Ok(chat) => {
            engine::note_asked(app, &chat, None);
            go(app.clone(), chat.id.clone(), stopping);
            Ok(chat)
        }
        Err(error) => {
            drop(Ended(app.clone(), chat.id));
            Err(error)
        }
    }
}

#[tauri::command]
pub fn chats_stop(id: String) {
    if let Ok(now) = WORKING.lock() {
        if let Some((_, stop)) = now.as_ref().filter(|(working, _)| *working == id) {
            let _ = stop.send(true);
        }
    }
}

/// Starts watching the memory and the disk, to warn before they run out.
pub fn watch_computer(app: &AppHandle) {
    warn::watch(app);
}

#[tauri::command]
pub fn computer_warnings() -> Vec<warn::Warning> {
    warn::current()
}

/// Whether a Mac lets Loudio read every folder: Full Disk Access. None on a
/// system that has no such permission.
#[tauri::command]
pub async fn computer_full_access(app: AppHandle) -> Option<bool> {
    let home = app.path().home_dir().ok()?;
    cfg!(target_os = "macos").then(|| computer::has_full_access(&home))
}

#[tauri::command]
pub async fn admin_mode() -> Result<admin_mode::Mode, String> {
    tokio::task::spawn_blocking(admin_mode::now).await.map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn admin_mode_turn(on: bool) -> Result<(), String> {
    admin_mode::turn(on).await.map_err(text_error)
}

#[tauri::command]
pub fn admin_mode_show_log() -> Result<(), String> {
    admin_mode::show_log().map_err(text_error)
}

/// Opens Full Disk Access in System Settings, where the person switches Loudio on.
#[tauri::command]
pub async fn computer_show_full_access() {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles").spawn();
}

/// Frees Loudio's model from memory. False while it is answering.
#[tauri::command]
pub async fn free_model() -> bool {
    crate::rewrite::free_now().await
}

/// Deletes recordings put back by a clean more than 30 days ago.
pub fn empty_put_back(app: &AppHandle) {
    clean::empty_put_back(app);
}

/// The OK, or not, for a step. With `always`, the rest of this task needs none.
#[tauri::command]
pub async fn chats_answer(app: AppHandle, id: String, step: String, allow: bool, always: bool) -> Result<Opened, String> {
    let stopping = begin(&id).map_err(text_error)?;
    let ended = Ended(app.clone(), id.clone());
    let (mut chat, go_on) = engine::answer_step(&app, &id, &step, allow).await.map_err(text_error)?;
    if allow && always {
        chat = chats::update(&app, &id, |chat| chat.mode = Mode::Alone).map_err(text_error)?;
    }
    if go_on {
        std::mem::forget(ended);
        go(app, id, stopping);
    } else {
        drop(ended);
    }
    Ok(opened(chat))
}

#[tauri::command]
pub async fn chats_undo(app: AppHandle, id: String, step: String) -> Result<Opened, String> {
    let _stopping = begin(&id).map_err(text_error)?;
    let ended = Ended(app.clone(), id.clone());
    let chat = engine::undo(&app, &id, &step).map_err(text_error);
    drop(ended);
    chat.map(opened)
}

#[tauri::command]
pub async fn chats_shorten(app: AppHandle, id: String) -> Result<Opened, String> {
    let mut stopping = begin(&id).map_err(text_error)?;
    let ended = Ended(app.clone(), id.clone());
    let done = engine::shorten(&app, &id, &mut stopping).await;
    drop(ended);
    done.and_then(|()| chats::load(&app, &id)).map(opened).map_err(text_error)
}

#[tauri::command]
pub async fn chats_set_mode(app: AppHandle, id: String, mode: Mode) -> Result<Opened, String> {
    chats::update(&app, &id, |chat| chat.mode = mode).map(opened).map_err(text_error)
}

#[tauri::command]
pub async fn chats_rename(app: AppHandle, id: String, title: String) -> Result<(), String> {
    let title = title.trim().to_string();
    if title.is_empty() || title.chars().count() > 120 {
        return Err("A title needs 1 to 120 characters.".into());
    }
    chats::update(&app, &id, |chat| chat.title = title).map(|_| ()).map_err(text_error)
}

/// Pins an answer as a chapter, or takes the pin off.
#[tauri::command]
pub async fn chats_pin(app: AppHandle, id: String, message: usize) -> Result<Opened, String> {
    let pin = |chat: &mut Chat| {
        if let Some(at) = chat.chapters.iter().position(|&one| one == message) {
            chat.chapters.remove(at);
        } else if matches!(chat.messages.get(message), Some(Message::Assistant { .. })) {
            chat.chapters.push(message);
            chat.chapters.sort_unstable();
        }
    };
    chats::update(&app, &id, pin).map(opened).map_err(text_error)
}

/// Reads an answer aloud, until it ends or is stopped. `false` when the page
/// should read it itself.
#[tauri::command]
pub async fn read_aloud(app: AppHandle, text: String) -> Result<bool, String> {
    let read = aloud::read(&app, &text, None).await;
    match &read {
        Ok(true) => crate::diagnostics::say(&app, "info", "read-aloud", "Read an answer", serde_json::Value::Null),
        // The page reads it with the system's voice.
        Ok(false) => {}
        Err(error) => crate::diagnostics::say(&app, "warn", "read-aloud", format!("An answer was not read: {error:#}"), serde_json::Value::Null),
    }
    read.map_err(text_error)
}

#[tauri::command(async)]
pub fn stop_reading() {
    aloud::stop();
}

/// Plays a short sentence in `voice`, for choosing one.
#[tauri::command]
pub async fn voice_preview(app: AppHandle, voice: String) -> Result<(), String> {
    const SENTENCE: &str = "Hello, I'm Loudio. This is how I sound when I read your answers aloud.";
    if !voice::ready(&app) {
        return Err("Download the voice first.".into());
    }
    aloud::read(&app, SENTENCE, Some(&voice)).await.map(drop).map_err(text_error)
}

#[tauri::command(async)]
pub fn voice_status(app: AppHandle) -> voice::Status {
    voice::status(&app)
}

/// Downloads Loudio's voice; progress arrives as voice events.
#[tauri::command]
pub async fn voice_install(app: AppHandle) -> Result<(), String> {
    let result = voice::install(&app).await;
    crate::hindsight::fetched(&app, "download", "the voice", &result);
    result.map_err(text_error)
}

#[tauri::command]
pub async fn memory_pages(app: AppHandle) -> Result<Vec<memory::Page>, String> {
    memory::pages(&app).map_err(text_error)
}

/// A page the person changed; `was` is what it said when it was opened.
#[tauri::command]
pub async fn memory_save_page(app: AppHandle, kind: memory::Kind, was: String, text: String) -> Result<Vec<memory::Page>, String> {
    memory::save_page(&app, kind, &was, &text).map_err(text_error)
}

#[tauri::command]
pub async fn memory_show_folder(app: AppHandle) -> Result<(), String> {
    crate::recordings::open_folder(&memory::folder(&app).map_err(text_error)?)
}

#[tauri::command]
pub async fn memory_export(app: AppHandle) -> Result<String, String> {
    memory::export(&app).map_err(text_error)
}

/// What importing would do, shown before the person says yes.
#[tauri::command]
pub async fn memory_import_check(app: AppHandle, text: String) -> Result<memory::Import, String> {
    memory::import_check(&app, &text).map_err(text_error)
}

#[tauri::command]
pub async fn memory_import(app: AppHandle, text: String) -> Result<memory::Import, String> {
    memory::import(&app, &text).map_err(text_error)
}

#[tauri::command]
pub async fn chats_delete(app: AppHandle, id: String) -> Result<(), String> {
    if working().as_deref() == Some(&id) {
        return Err("It is being answered. Stop it first.".into());
    }
    chats::delete(&app, &id).map_err(text_error)
}

/// Every chat, or every task: how many went. The one being answered stays.
#[tauri::command]
pub async fn chats_delete_all(app: AppHandle, area: Area) -> Result<usize, String> {
    chats::delete_all(&app, area, working().as_deref()).map_err(text_error)
}

#[tauri::command]
pub async fn projects_list(app: AppHandle) -> Result<Vec<Project>, String> {
    projects::list(&app).map_err(text_error)
}

#[tauri::command]
pub async fn projects_add(app: AppHandle, path: String) -> Result<Project, String> {
    projects::add(&app, &path).map_err(text_error)
}

#[tauri::command]
pub async fn projects_create(app: AppHandle, parent: String, name: String) -> Result<Project, String> {
    projects::create(&app, &parent, &name).map_err(text_error)
}

#[tauri::command]
pub async fn projects_rename(app: AppHandle, id: String, name: String) -> Result<(), String> {
    projects::rename(&app, &id, &name).map_err(text_error)
}

#[tauri::command]
pub async fn projects_remove(app: AppHandle, id: String) -> Result<(), String> {
    projects::remove(&app, &id).map_err(text_error)
}

/// Whose files: a project's, or a chat's documents.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    project: Option<String>,
    chat: Option<String>,
}

impl Place {
    fn root(&self, app: &AppHandle) -> Result<PathBuf> {
        match (&self.project, &self.chat) {
            (Some(id), _) => Ok(PathBuf::from(projects::get(app, id)?.path)),
            (None, Some(id)) => chats::documents(app, id),
            _ => Err(anyhow!("No folder is open.")),
        }
    }
}

#[tauri::command]
pub async fn files_list(app: AppHandle, place: Place) -> Result<Vec<Entry>, String> {
    place.root(&app).and_then(|root| files::list(&root)).map_err(text_error)
}

/// A document a chat made.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    chat: String,
    title: String,
    path: String,
    updated_at_ms: u64,
}

/// Every document of every chat, the newest chat's first.
#[tauri::command]
pub async fn documents_list(app: AppHandle) -> Result<Vec<Document>, String> {
    let chats = chats::list(&app, None).map_err(text_error)?;
    let mut found = Vec::new();
    for chat in chats.into_iter().filter(|chat| chat.area == Area::Chat) {
        let there = chats::documents(&app, &chat.id).and_then(|root| files::list(&root)).map_err(text_error)?;
        found.extend(there.into_iter().filter(|entry| !entry.is_folder).map(|entry| Document {
            chat: chat.id.clone(),
            title: chat.title.clone(),
            path: entry.path,
            updated_at_ms: chat.updated_at_ms,
        }));
    }
    Ok(found)
}

#[tauri::command]
pub async fn files_read(app: AppHandle, place: Place, path: String) -> Result<String, String> {
    place.root(&app).and_then(|root| files::read(&root, &path)).map_err(text_error)
}

/// Saves what the person typed. `was` is the text they started from: a file
/// changed meanwhile, by a task or another app, is not written over.
#[tauri::command]
pub async fn files_write(app: AppHandle, place: Place, path: String, was: String, text: String) -> Result<(), String> {
    let write = || {
        let root = place.root(&app)?;
        if files::read(&root, &path)? != was {
            return Err(anyhow!("{path} was changed meanwhile. Open it again to see it as it is now."));
        }
        files::write(&root, &path, &text)
    };
    write().map_err(text_error)
}

#[tauri::command]
pub async fn files_create(app: AppHandle, place: Place, path: String, is_folder: bool) -> Result<(), String> {
    place.root(&app).and_then(|root| files::create(&root, &path, is_folder)).map_err(text_error)
}

#[tauri::command]
pub async fn files_rename(app: AppHandle, place: Place, from: String, to: String) -> Result<(), String> {
    place.root(&app).and_then(|root| files::rename(&root, &from, &to)).map_err(text_error)
}

#[tauri::command]
pub async fn files_copy(app: AppHandle, place: Place, path: String) -> Result<String, String> {
    place.root(&app).and_then(|root| files::copy(&root, &path)).map_err(text_error)
}

#[tauri::command]
pub async fn files_bin(app: AppHandle, place: Place, path: String) -> Result<(), String> {
    place.root(&app).and_then(|root| files::bin(&root, &path)).map_err(text_error)
}

#[tauri::command]
pub async fn files_bring_in(app: AppHandle, place: Place, folder: String, from: Vec<String>) -> Result<usize, String> {
    place.root(&app).and_then(|root| files::bring_in(&root, &folder, &from)).map_err(text_error)
}

#[tauri::command]
pub async fn servers_list(app: AppHandle, project: String) -> Result<servers::Servers, String> {
    projects::get(&app, &project).map(|known| servers::list(&project, known.path.as_ref())).map_err(text_error)
}

/// Starts one of the project's scripts. Only from the window, by the person.
#[tauri::command]
pub async fn servers_start(app: AppHandle, project: String, name: String) -> Result<(), String> {
    let known = projects::get(&app, &project).map_err(text_error)?;
    let started = servers::start(&app, &project, known.path.as_ref(), &name).await;
    match &started {
        Ok(()) => crate::diagnostics::say(&app, "info", "servers", "A server started", serde_json::Value::Null),
        // One that starts and then ends is the project's own matter.
        Err(error) => {
            let why = serde_json::json!({ "detail": error.root_cause().to_string() });
            crate::diagnostics::say(&app, "warn", "servers", "A server did not start", why);
        }
    }
    started.map_err(text_error)
}

#[tauri::command]
pub fn servers_stop(project: String) {
    servers::stop(&project);
}

/// What Memory holds, for Hindsight to know names that should not be posted.
#[cfg(desktop)]
pub fn remembered(app: &AppHandle) -> Vec<String> {
    memory::list(app).unwrap_or_default().into_iter().map(|note| note.text).collect()
}
