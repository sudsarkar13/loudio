//! Where Loudio keeps things on this computer, so the person can see and find
//! every file and tool it uses: shown on the Help page and the readiness page.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::AppHandle;

use crate::paths::{app_data_dir, runtime_dir, settings_path, work_dir};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Location {
    /// Matches a readiness check's id where there is one ("ffmpeg",
    /// "whisper-cpp", "models-dir").
    pub id: String,
    pub label: String,
    /// What is kept there.
    pub what: String,
    /// `None` when the tool is not installed.
    pub path: Option<String>,
}

/// A command found on the PATH, as the full path to its file.
fn full_path(command: &str) -> Option<PathBuf> {
    let path = Path::new(command);
    if path.is_absolute() {
        return path.exists().then(|| path.to_path_buf());
    }
    std::env::var_os("PATH")
        .into_iter()
        .flat_map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
        .chain(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(PathBuf::from))
        .flat_map(|dir| {
            // Windows programs are found by name with ".exe" added.
            let exe = cfg!(windows).then(|| dir.join(format!("{command}.exe")));
            std::iter::once(dir.join(command)).chain(exe)
        })
        .find(|candidate| candidate.is_file())
}

fn shown(path: Option<PathBuf>) -> Option<String> {
    path.map(|path| path.to_string_lossy().to_string())
}

pub async fn all(app: &AppHandle) -> Vec<Location> {
    let data = app_data_dir(app).ok();
    let runtime = runtime_dir(app).ok();
    let entry = |id: &str, label: &str, what: &str, path: Option<PathBuf>| Location {
        id: id.into(),
        label: label.into(),
        what: what.into(),
        path: shown(path),
    };
    let ffmpeg = crate::binaries::detect_ffmpeg_bin().await.and_then(|bin| full_path(&bin));
    let whisper = crate::binaries::detect_whisper_cli(None).await.and_then(|bin| full_path(&bin));
    let llama = crate::rewrite::engine_path(app).await;
    vec![
        entry("settings", "Settings", "Your settings, Dictionary and snippets", settings_path(app).ok()),
        entry("history", "History", "The text of each dictation; never audio", data.as_ref().map(|dir| dir.join("history"))),
        entry("notes", "Notes", "Your notes: what was said, and the summaries", data.as_ref().map(|dir| dir.join("notes"))),
        entry("models-dir", "Models", "The speech and rewriting models", runtime.as_ref().map(|dir| dir.join("models"))),
        entry("speakers", "Speaker labels", "The engine and models that tell voices apart", runtime.as_ref().map(|dir| dir.join("speakers"))),
        entry("logs", "Logs", "What Loudio did, to find out what went wrong; it can include a fixed word or a failed summary", crate::diagnostics::logs_dir(app).ok()),
        entry("hindsight", "Hindsight", "What went wrong and how often, and the feedback you gave; it stays on this computer", data.as_ref().map(|dir| dir.join("hindsight"))),
        entry("work", "Working files", "Recordings while they are turned into text, deleted right after", work_dir(app).ok()),
        entry("ffmpeg", "FFmpeg", "Converts audio files", ffmpeg),
        entry("whisper-cpp", "whisper.cpp", "The speech-to-text engine", whisper),
        entry("llama-server", "llama.cpp", "Runs the rewriting model", llama),
    ]
}

#[tauri::command]
pub async fn storage_locations(app: AppHandle) -> Vec<Location> {
    all(&app).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_on_the_path_is_found_by_its_full_path() {
        // A shell every system has: cmd.exe on Windows, sh elsewhere.
        let shell = if cfg!(windows) { "cmd" } else { "sh" };
        let found = full_path(shell).expect("a shell is on every system");
        assert!(found.is_absolute());
        assert!(full_path("no-such-command-loudio").is_none());
    }
}
