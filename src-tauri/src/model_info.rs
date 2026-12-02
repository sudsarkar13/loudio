//! What the help page says about the models: which are on this computer, their
//! size, and what each one does. Read from disk each time, so it is never out
//! of date.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::AppHandle;

use crate::{
    models::{runtime_profiles, AppSettings, Engine},
    paths::{runtime_dir, settings_path},
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub name: String,
    /// What it is for, in a few words.
    pub role: String,
    /// What it does and what it costs, in a sentence or two.
    pub detail: String,
    /// Size on disk when installed, or the download size when not.
    pub bytes: Option<u64>,
    pub installed: bool,
    /// Used by the current settings.
    pub in_use: bool,
    pub location: Option<String>,
}

fn whisper_detail(size: &str) -> &'static str {
    match size {
        "tiny" => "The smallest and fastest; makes more mistakes. Good for older or slower computers.",
        "base" => "Small and quick, with fair accuracy. The default on phones.",
        "small" => "The default on computers: a good balance of speed and accuracy, and it handles many languages.",
        "medium" => "More accurate, especially with accents and names, at about three times the work of small.",
        _ if size.starts_with("large") => "The most accurate, and the slowest; best on a fast computer.",
        _ => "A Whisper speech model.",
    }
}

/// Approximate download sizes of the ggml Whisper models.
fn whisper_download_bytes(size: &str) -> Option<u64> {
    Some(match size {
        "tiny" => 77_700_000,
        "base" => 147_950_000,
        "small" => 487_600_000,
        "medium" => 1_533_800_000,
        _ if size.starts_with("large") => 3_095_000_000,
        _ => return None,
    })
}

fn dir_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
    };
    entries
        .flatten()
        .map(|entry| {
            let path = entry.path();
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => dir_size(&path),
                Ok(kind) if kind.is_file() => entry.metadata().map(|meta| meta.len()).unwrap_or(0),
                _ => 0,
            }
        })
        .sum()
}

fn hugging_face_cache(model_id: &str) -> Option<PathBuf> {
    let home = dirs::home_dir()?;
    let folder = format!("models--{}", model_id.replace('/', "--"));
    let path = home.join(".cache").join("huggingface").join("hub").join(folder);
    path.exists().then_some(path)
}

pub async fn list(app: &AppHandle) -> Vec<ModelInfo> {
    let settings = settings_path(app)
        .and_then(|path| AppSettings::load_or_default(&path))
        .unwrap_or_else(|_| AppSettings::defaults());
    let profile = runtime_profiles()
        .into_iter()
        .find(|profile| profile.id == settings.profile_id);
    let speech_in_use = profile
        .as_ref()
        .filter(|profile| matches!(profile.engine, Engine::WhisperCpp))
        .map(|profile| crate::transcription::model_name(&settings, profile));

    let mut list = Vec::new();
    let models_dir = runtime_dir(app).ok().map(|dir| dir.join("models"));

    // Speech models on disk, and the one in use even if not yet downloaded.
    let mut found: Vec<(String, PathBuf)> = models_dir
        .as_ref()
        .and_then(|dir| std::fs::read_dir(dir).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            let size = name.strip_prefix("ggml-")?.strip_suffix(".bin")?.to_string();
            Some((size, entry.path()))
        })
        .collect();
    found.sort();
    if let Some(wanted) = &speech_in_use {
        if !found.iter().any(|(size, _)| size == wanted) {
            list.push(ModelInfo {
                name: format!("Whisper {wanted}"),
                role: "Speech to text".into(),
                detail: format!(
                    "{} Downloaded the first time it is needed.",
                    whisper_detail(wanted)
                ),
                bytes: whisper_download_bytes(wanted),
                installed: false,
                in_use: true,
                location: None,
            });
        }
    }
    for (size, path) in found {
        list.push(ModelInfo {
            name: format!("Whisper {size}"),
            role: "Speech to text".into(),
            detail: whisper_detail(&size).into(),
            bytes: std::fs::metadata(&path).map(|meta| meta.len()).ok(),
            installed: true,
            in_use: speech_in_use.as_deref() == Some(size.as_str()),
            location: Some(path.to_string_lossy().to_string()),
        });
    }

    // The rewrite model.
    let rewrite = models_dir
        .as_ref()
        .map(|dir| dir.join("rewrite").join("qwen2.5-1.5b-instruct-q4_k_m.gguf"));
    let rewrite_installed = rewrite.as_ref().is_some_and(|path| path.exists());
    list.push(ModelInfo {
        name: "Qwen2.5 1.5B Instruct".into(),
        role: "Clearer and Shorter".into(),
        detail: "A small language model that rewrites what you said, run by llama.cpp. \
                 Every rewrite is checked against your words before it is used. Uses about \
                 1.2 GB of memory while a rewriting tone is chosen."
            .into(),
        bytes: Some(crate::rewrite::MODEL_BYTES),
        installed: rewrite_installed,
        in_use: crate::rewrite::Style::from_level(&settings.cleanup_level).is_some(),
        location: rewrite
            .filter(|_| rewrite_installed)
            .map(|path| path.to_string_lossy().to_string()),
    });

    // Translation models, when they have been downloaded.
    let translating = settings.task == "translate"
        && !matches!(settings.translate_target_language.as_str(), "auto" | "en" | "");
    let chosen = crate::translation::resolve_model(&settings.translation_model_size);
    for model in [crate::translation::NLLB_SMALL, crate::translation::NLLB_LARGE] {
        let cached = hugging_face_cache(model.id);
        if cached.is_none() && !(translating && model.id == chosen.id) {
            continue;
        }
        list.push(ModelInfo {
            name: model.id.trim_start_matches("facebook/").to_string(),
            role: "Translation".into(),
            detail: "Meta's NLLB-200: turns a transcript into another language, for languages \
                     Whisper cannot translate into by itself. Runs in the Python engine."
                .into(),
            bytes: cached.as_ref().map(|path| dir_size(path)).or(Some(model.download_bytes)),
            installed: cached.is_some(),
            in_use: translating && model.id == chosen.id,
            location: cached.map(|path| path.to_string_lossy().to_string()),
        });
    }

    list
}
