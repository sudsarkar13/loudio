//! What the page asks for around GitHub: the way chosen, signing in, posting.

use std::path::Path;

use anyhow::{Context, Result};
use serde_json::json;
use tauri::AppHandle;

use super::{
    dir,
    github::{self, account, keep_account, place, Account, Code, Me, Way},
    post::{self, Done},
};
use crate::diagnostics::say;

fn text(error: anyhow::Error) -> String {
    format!("{error:#}")
}

/// Words of Loudio's own, and of a calendar, that stand in lists of names.
const NO_NAMES: &[&str] = &[
    "Loudio", "GitHub", "Hindsight", "macOS", "Mac", "Linux", "Ubuntu", "Windows", "Voice", "Chat", "Code", "Browser", "Memory", "Dictation", "Notes", "January",
    "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December", "Monday", "Tuesday", "Wednesday", "Thursday",
    "Friday", "Saturday", "Sunday", "English",
];

/// Names this computer knows: its own, the person's folder, the Dictionary, and
/// what Memory holds. Memory is sentences: only a capital tells a name there, so
/// one in a script without them is not found.
fn names(app: &AppHandle) -> Vec<String> {
    let mut listed = Vec::new();
    let mut found = Vec::new();
    if let Some(home) = dirs::home_dir().and_then(|home| home.file_name().map(|name| name.to_string_lossy().to_string())) {
        found.push(home);
    }
    found.extend(computer());
    if let Ok(Some(settings)) = crate::commands::load_settings(app.clone()) {
        let terms = crate::vocabulary::vocabulary_terms(&settings.custom_vocabulary, &settings.learned_terms);
        // A name has a capital, where the script has any; "sync" is no secret.
        let is_name = |term: &String| term.chars().any(|c| c.is_alphabetic() && !c.is_lowercase()) && term.chars().count() > 1;
        listed = terms.into_iter().filter(is_name).collect();
    }
    for fact in crate::work::remembered(app) {
        // The first word has a capital in any sentence.
        let words = fact.split_whitespace().skip(1).map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()));
        found.extend(words.map(|word| word.trim_end_matches("'s").trim_end_matches("’s")).filter(|word| word.starts_with(char::is_uppercase)).map(str::to_string));
    }
    found.retain(|name| name.chars().count() > 2);
    found.extend(listed);
    found.retain(|name| !NO_NAMES.iter().any(|known| known.eq_ignore_ascii_case(name)));
    found
}

#[cfg(windows)]
fn computer() -> Option<String> {
    std::env::var("COMPUTERNAME").ok()
}

/// "Ashas-Mac" of "Ashas-Mac.local".
#[cfg(unix)]
fn computer() -> Option<String> {
    let mut name = [0u8; 256];
    // SAFETY: the buffer is one byte longer than the call may use, so it ends with a zero.
    let got = unsafe { libc::gethostname(name.as_mut_ptr().cast(), name.len() - 1) };
    let name = std::ffi::CStr::from_bytes_until_nul(&name).ok()?.to_string_lossy();
    (got == 0).then(|| name.split('.').next().unwrap_or_default().to_string()).filter(|name| name != "localhost")
}

/// Opens an address that Loudio made itself. `explorer` stumbles over long ones.
fn open(address: &str) -> Result<(), String> {
    #[cfg(windows)]
    return std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", address]).spawn().map(|_| ()).map_err(|error| error.to_string());
    #[cfg(not(windows))]
    crate::commands::open_outside(address)
}

/// A key that GitHub no longer takes is thrown away, so the page offers to sign in.
/// That it ends some day is no failure of Loudio, so it is not logged as one.
async fn failed(app: &AppHandle, dir: &Path, what: &str, error: anyhow::Error) -> String {
    if !github::is_over(&error) {
        log(app, what, &error);
        return text(error);
    }
    let _ = github::sign_out().await;
    let _ = keep_account(dir, &Account { login: None, ..account(dir) });
    github::AGAIN.into()
}

fn log(app: &AppHandle, what: &str, error: &anyhow::Error) {
    say(app, "warn", "hindsight", what, json!({ "detail": super::words::plain(&format!("{error:#}")) }));
}

async fn who(dir: &Path) -> Result<Me> {
    account(dir).login.context("Sign in to GitHub first.")?;
    github::me(place()).await
}

#[tauri::command(async)]
pub fn hindsight_way(app: AppHandle, way: Way) -> Result<(), String> {
    dir(&app).and_then(|dir| keep_account(&dir, &Account { way: Some(way), ..account(&dir) })).map_err(text)
}

/// A code to type in at GitHub.
#[tauri::command]
pub async fn hindsight_sign_in(app: AppHandle) -> Result<Code, String> {
    let code = github::sign_in(place()).await;
    if let Err(error) = &code {
        log(&app, "Signing in to GitHub failed", error);
    }
    code.map_err(text)
}

/// Ends once the person has typed it in, or stopped.
#[tauri::command]
pub async fn hindsight_signed_in(app: AppHandle, turn: u64) -> Result<(), String> {
    let done = async {
        if let Some(login) = github::signed_in(place(), turn).await? {
            keep_account(&dir(&app)?, &Account { way: Some(Way::SignIn), login: Some(login) })?;
        }
        Ok(())
    }
    .await;
    if let Some(error) = done.as_ref().err().filter(|error| !github::is_their_no(error)) {
        log(&app, "Signing in to GitHub failed", error);
    }
    done.map_err(text)
}

#[tauri::command]
pub fn hindsight_stop_signing_in() {
    github::stop_signing_in();
}

#[tauri::command]
pub async fn hindsight_sign_out(app: AppHandle) -> Result<(), String> {
    let dir = dir(&app).map_err(text)?;
    github::sign_out().await.map_err(text)?;
    keep_account(&dir, &Account { login: None, ..account(&dir) }).map_err(text)
}

/// Posts an approved issue. `agreed` is what looks private and may go all the same.
#[tauri::command]
pub async fn hindsight_post(app: AppHandle, id: String, agreed: Vec<String>) -> Result<Done, String> {
    let dir = dir(&app).map_err(text)?;
    let version = app.package_info().version.to_string();
    let names = names(&app);
    let done = async { post::post(&dir, place(), &who(&dir).await?, &id, &names, &agreed, &version).await }.await;
    match done {
        Ok(done) => {
            if done.private.is_empty() {
                say(&app, "info", "hindsight", "An issue was posted", json!({}));
            }
            Ok(done)
        }
        Err(error) => {
            Err(failed(&app, &dir, "An issue was not posted", error).await)
        }
    }
}

#[tauri::command]
pub async fn hindsight_take_back(app: AppHandle, id: String) -> Result<(), String> {
    let dir = dir(&app).map_err(text)?;
    let done = async {
        let me = if post::is_from_here(&dir, &id)? { Some(who(&dir).await?) } else { None };
        post::take_back(&dir, place(), me.as_ref(), &id).await
    }
    .await;
    match done {
        Ok(()) => Ok(()),
        Err(error) => {
            Err(failed(&app, &dir, "An issue was not taken back", error).await)
        }
    }
}

/// Opens GitHub's own page for it in the browser.
#[tauri::command]
pub async fn hindsight_browse(app: AppHandle, id: String, agreed: Vec<String>) -> Result<Done, String> {
    let dir = dir(&app).map_err(text)?;
    let done = post::page(&dir, place(), &id, &names(&app), &agreed).await.map_err(text)?;
    if done.private.is_empty() {
        open(&done.address)?;
    }
    Ok(done)
}

#[tauri::command(async)]
pub fn hindsight_posted_there(app: AppHandle, id: String) -> Result<(), String> {
    let dir = dir(&app).map_err(text)?;
    post::posted_there(&dir, &id).map_err(text)?;
    post::clear_folder(&dir);
    Ok(())
}

/// Shows the pictures of an issue in a folder, to be dragged into GitHub's page.
#[tauri::command(async)]
pub fn hindsight_show_pictures(app: AppHandle, id: String) -> Result<(), String> {
    let folder = dir(&app).and_then(|dir| post::pictures_folder(&dir, &id)).map_err(text)?;
    let opener = match std::env::consts::OS {
        "macos" => "open",
        "windows" => "explorer",
        _ => "xdg-open",
    };
    std::process::Command::new(opener).arg(folder).spawn().map(|_| ()).map_err(|error| format!("The folder could not be opened: {error}"))
}

/// Opens one of GitHub's pages: the one for the code, or an issue.
#[tauri::command(async)]
pub fn hindsight_open_github(issue: Option<u64>) -> Result<(), String> {
    let place = place();
    open(&match issue {
        Some(number) => post::issue_address(place, number),
        None => format!("{}/login/device", place.web),
    })
}
