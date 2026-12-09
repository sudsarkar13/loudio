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
    /// What `install` and `delete` are given: "whisper:small", "rewrite",
    /// "speakers" or "nllb:facebook/nllb-200-distilled-600M".
    pub id: String,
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
    /// Loudio can download it from this page; translation models come with the
    /// Python engine when first used.
    pub can_install: bool,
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
                id: format!("whisper:{wanted}"),
                can_install: true,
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
            id: format!("whisper:{size}"),
            can_install: true,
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
        id: "rewrite".into(),
        can_install: true,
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

    // Speaker labels for notes: an engine and two small models, one download.
    #[cfg(desktop)]
    {
        let installed = crate::notes::speakers::is_installed(app);
        list.push(ModelInfo {
            id: "speakers".into(),
            can_install: crate::notes::speakers::is_supported(),
            name: "Speaker labels".into(),
            role: "Notes".into(),
            detail: "pyannote and 3D-Speaker models, run by sherpa-onnx, tell the others on a \
                     call apart after a note ends. Only notes use them."
                .into(),
            bytes: if installed { crate::notes::speakers::installed_bytes(app) } else { Some(55_000_000) },
            installed,
            in_use: installed,
            location: None,
        });
    }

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
            id: format!("nllb:{}", model.id),
            can_install: false,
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

/// The Whisper size in a "whisper:<size>" id, if it is one Loudio knows. The id
/// comes from the page, so it is checked before it names a file.
fn whisper_size(id: &str) -> Option<&str> {
    let size = id.strip_prefix("whisper:")?;
    let known = size.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
        && !size.contains("..")
        && whisper_download_bytes(size).is_some();
    known.then_some(size)
}

/// Downloads a model again or for the first time.
pub async fn install(app: &AppHandle, id: &str) -> anyhow::Result<()> {
    if let Some(size) = whisper_size(id) {
        crate::transcription::ensure_ggml_model(app, size, |_| {}).await?;
        return Ok(());
    }
    match id {
        "rewrite" => {
            crate::rewrite::download_model(app).await?;
            // Start it if a tone wants it.
            let settings = settings_path(app)
                .and_then(|path| AppSettings::load_or_default(&path))
                .unwrap_or_else(|_| AppSettings::defaults());
            crate::rewrite::apply_settings(app, &settings);
            Ok(())
        }
        #[cfg(desktop)]
        "speakers" => crate::notes::speakers::install(app).await,
        _ => Err(anyhow::anyhow!("Loudio cannot download that model here.")),
    }
}

/// Deletes a model from this computer to free space. Anything that needs it
/// again downloads it (speech), or offers to (rewriting, speaker labels).
pub async fn delete(app: &AppHandle, id: &str) -> anyhow::Result<()> {
    let models = runtime_dir(app)?.join("models");
    let remove = |path: &Path| -> anyhow::Result<()> {
        match std::fs::metadata(path) {
            Ok(meta) if meta.is_dir() => std::fs::remove_dir_all(path)?,
            Ok(_) => std::fs::remove_file(path)?,
            Err(_) => {}
        }
        Ok(())
    };
    if let Some(size) = whisper_size(id) {
        return remove(&models.join(format!("ggml-{size}.bin")));
    }
    if let Some(model_id) = id.strip_prefix("nllb:") {
        let known = [crate::translation::NLLB_SMALL, crate::translation::NLLB_LARGE]
            .into_iter()
            .find(|model| model.id == model_id)
            .ok_or_else(|| anyhow::anyhow!("Unknown translation model."))?;
        if let Some(path) = hugging_face_cache(known.id) {
            remove(&path)?;
        }
        return Ok(());
    }
    match id {
        "rewrite" => {
            // Not while it is loaded and reading the file.
            crate::rewrite::stop_now();
            remove(&models.join("rewrite").join("qwen2.5-1.5b-instruct-q4_k_m.gguf"))
        }
        #[cfg(desktop)]
        "speakers" => crate::notes::speakers::remove(app),
        _ => Err(anyhow::anyhow!("Unknown model.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_whisper_models_name_a_file() {
        assert_eq!(whisper_size("whisper:small"), Some("small"));
        assert_eq!(whisper_size("whisper:large-v3"), Some("large-v3"));
        assert_eq!(whisper_size("whisper:../../etc"), None);
        assert_eq!(whisper_size("whisper:small/../x"), None);
        assert_eq!(whisper_size("whisper:huge"), None);
        assert_eq!(whisper_size("rewrite"), None);
    }
}
