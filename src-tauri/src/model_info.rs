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
    /// "speech", "rewrite", "speakers" or "translation".
    pub kind: String,
    /// Can be chosen as the one model of its kind.
    pub can_use: bool,
    /// How it suits this computer: "good", "slow", "too-big", "no-space" or
    /// "unknown".
    pub fit: String,
}

/// The Whisper models on offer: name, exact download size, and what it is
/// like. Sizes checked against the files on Hugging Face (2026-12-09).
const SPEECH_MODELS: [(&str, u64, &str); 10] = [
    ("tiny", 77_691_713, "The smallest and fastest; makes more mistakes."),
    ("base", 147_951_465, "Small and quick, with fair accuracy."),
    ("base.en", 147_964_211, "Base, for English only: a little more accurate in English."),
    ("small", 487_601_967, "The default: a good balance of speed and accuracy, in many languages."),
    ("small.en", 487_614_201, "Small, for English only: a little more accurate in English."),
    ("large-v3-turbo-q5_0", 574_041_195, "Near the largest model's accuracy at the size of small: compressed large-v3-turbo."),
    ("medium", 1_533_763_059, "More accurate with accents and names, about three times the work of small."),
    ("medium.en", 1_533_774_781, "Medium, for English only."),
    ("large-v3-turbo", 1_624_555_275, "Large-v3's accuracy, much faster than large-v3."),
    ("large-v3", 3_095_033_483, "The most accurate, and the slowest; for a fast computer with memory to spare."),
];

fn whisper_download_bytes(size: &str) -> Option<u64> {
    SPEECH_MODELS.iter().find(|(name, _, _)| *name == size).map(|(_, bytes, _)| *bytes)
}

fn whisper_detail(size: &str) -> &'static str {
    SPEECH_MODELS.iter().find(|(name, _, _)| *name == size).map_or("A Whisper speech model.", |(_, _, detail)| detail)
}

/// This computer's memory, in bytes.
fn memory_bytes() -> Option<u64> {
    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("sysctl").args(["-n", "hw.memsize"]).output().ok()?;
        return String::from_utf8_lossy(&output.stdout).trim().parse().ok();
    }
    #[cfg(target_os = "linux")]
    {
        let info = std::fs::read_to_string("/proc/meminfo").ok()?;
        let kb: u64 = info.lines().find(|line| line.starts_with("MemTotal:"))?.split_whitespace().nth(1)?.parse().ok()?;
        return Some(kb * 1024);
    }
    #[allow(unreachable_code)]
    None
}

/// How a model of `bytes` suits a computer with `memory` and `free_disk`: a
/// loaded model takes about its size again in memory, a rewriting model a
/// little more for its working space. A quarter of memory or less runs well
/// beside everything else; up to two fifths, slowly; more is too much.
pub fn fit(bytes: u64, installed: bool, memory: Option<u64>, free_disk: Option<u64>) -> &'static str {
    if !installed && free_disk.is_some_and(|free| free < bytes + 500_000_000) {
        return "no-space";
    }
    let Some(memory) = memory.filter(|&memory| memory > 0) else {
        return "unknown";
    };
    let needs = bytes as f64 * 1.2 + 300_000_000.0;
    let share = needs / memory as f64;
    if share <= 0.25 {
        "good"
    } else if share <= 0.4 {
        "slow"
    } else {
        "too-big"
    }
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

    let memory = memory_bytes();
    let models_dir = runtime_dir(app).ok().map(|dir| dir.join("models"));
    let free_disk = models_dir
        .as_ref()
        .and_then(|dir| crate::disk::available_bytes(dir.parent().unwrap_or(dir)).ok());
    let mut list = Vec::new();

    // Every speech model on offer, and any other already on disk.
    let mut sizes: Vec<String> = SPEECH_MODELS.iter().map(|(name, _, _)| name.to_string()).collect();
    if let Some(dir) = &models_dir {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if let Some(size) = name.strip_prefix("ggml-").and_then(|rest| rest.strip_suffix(".bin")) {
                if !sizes.iter().any(|known| known == size) {
                    sizes.push(size.to_string());
                }
            }
        }
    }
    for size in sizes {
        let path = models_dir.as_ref().map(|dir| dir.join(format!("ggml-{size}.bin")));
        let installed = path.as_ref().is_some_and(|path| path.exists());
        let bytes = if installed {
            path.as_ref().and_then(|path| std::fs::metadata(path).ok()).map(|meta| meta.len())
        } else {
            whisper_download_bytes(&size)
        };
        list.push(ModelInfo {
            id: format!("whisper:{size}"),
            kind: "speech".into(),
            can_install: whisper_download_bytes(&size).is_some(),
            can_use: true,
            fit: fit(bytes.unwrap_or(0), installed, memory, free_disk).into(),
            name: format!("Whisper {size}"),
            role: "Speech to text".into(),
            detail: whisper_detail(&size).into(),
            bytes,
            installed,
            in_use: speech_in_use.as_deref() == Some(size.as_str()),
            location: path.filter(|_| installed).map(|path| path.to_string_lossy().to_string()),
        });
    }

    // Every rewriting model on offer; one is chosen.
    let chosen = crate::rewrite::chosen_model(app);
    let rewrite_dir = crate::rewrite::models_dir(app).ok();
    for model in crate::rewrite::REWRITE_MODELS.iter() {
        let installed = crate::rewrite::is_downloaded(app, model);
        list.push(ModelInfo {
            id: format!("rewrite:{}", model.id),
            kind: "rewrite".into(),
            can_install: true,
            can_use: true,
            fit: fit(model.bytes, installed, memory, free_disk).into(),
            name: model.name.into(),
            role: "Rewriting".into(),
            detail: format!(
                "{} Used by Clearer, Shorter, punctuation, editing by voice and note summaries.",
                model.detail
            ),
            bytes: Some(model.bytes),
            installed,
            in_use: std::ptr::eq(model, chosen),
            location: rewrite_dir
                .as_ref()
                .filter(|_| installed)
                .map(|dir| dir.join(model.file).to_string_lossy().to_string()),
        });
    }

    // Speaker labels for notes: an engine and two small models, one download.
    #[cfg(desktop)]
    {
        let installed = crate::notes::speakers::is_installed(app);
        list.push(ModelInfo {
            id: "speakers".into(),
            kind: "speakers".into(),
            can_install: crate::notes::speakers::is_supported(),
            can_use: false,
            fit: "good".into(),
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
    let chosen_translation = crate::translation::resolve_model(&settings.translation_model_size);
    for model in [crate::translation::NLLB_SMALL, crate::translation::NLLB_LARGE] {
        let cached = hugging_face_cache(model.id);
        if cached.is_none() && !(translating && model.id == chosen_translation.id) {
            continue;
        }
        list.push(ModelInfo {
            id: format!("nllb:{}", model.id),
            kind: "translation".into(),
            can_install: false,
            can_use: false,
            fit: "unknown".into(),
            name: model.id.trim_start_matches("facebook/").to_string(),
            role: "Translation".into(),
            detail: "Meta's NLLB-200: turns a transcript into another language, for languages \
                     Whisper cannot translate into by itself. Runs in the Python engine."
                .into(),
            bytes: cached.as_ref().map(|path| dir_size(path)).or(Some(model.download_bytes)),
            installed: cached.is_some(),
            in_use: translating && model.id == chosen_translation.id,
            location: cached.map(|path| path.to_string_lossy().to_string()),
        });
    }

    list
}

/// Makes a model the one used for its kind. A speech model not yet on this
/// computer downloads when next needed; a rewriting model starts once it is.
pub fn choose(app: &AppHandle, id: &str) -> anyhow::Result<()> {
    let path = settings_path(app)?;
    let mut settings = AppSettings::load_or_default(&path)?;
    if let Some(size) = whisper_size(id) {
        settings.custom_model = Some(size.to_string());
    } else if let Some(model_id) = id.strip_prefix("rewrite:") {
        let model = crate::rewrite::REWRITE_MODELS
            .iter()
            .find(|model| model.id == model_id)
            .ok_or_else(|| anyhow::anyhow!("Unknown rewriting model."))?;
        settings.rewrite_model = model.id.to_string();
        // The running model is the old one.
        crate::rewrite::stop_now();
    } else {
        return Err(anyhow::anyhow!("Only a speech or rewriting model can be chosen."));
    }
    crate::commands::save_settings(app.clone(), settings).map_err(|error| anyhow::anyhow!(error))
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
    if let Some(model_id) = id.strip_prefix("rewrite:") {
        let model = crate::rewrite::REWRITE_MODELS
            .iter()
            .find(|model| model.id == model_id)
            .ok_or_else(|| anyhow::anyhow!("Unknown rewriting model."))?;
        crate::rewrite::download_model_named(app, model).await?;
        let settings = settings_path(app)
            .and_then(|path| AppSettings::load_or_default(&path))
            .unwrap_or_else(|_| AppSettings::defaults());
        crate::rewrite::apply_settings(app, &settings);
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
    if let Some(model_id) = id.strip_prefix("rewrite:") {
        let model = crate::rewrite::REWRITE_MODELS
            .iter()
            .find(|model| model.id == model_id)
            .ok_or_else(|| anyhow::anyhow!("Unknown rewriting model."))?;
        // Not while it is loaded and reading the file.
        if std::ptr::eq(model, crate::rewrite::chosen_model(app)) {
            crate::rewrite::stop_now();
        }
        return remove(&crate::rewrite::models_dir(app)?.join(model.file));
    }
    match id {
        "rewrite" => {
            crate::rewrite::stop_now();
            remove(&crate::rewrite::models_dir(app)?.join(crate::rewrite::chosen_model(app).file))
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
    fn models_are_sized_up_for_this_computer() {
        let eight_gb = Some(8 * 1024 * 1024 * 1024);
        let plenty = Some(50_000_000_000);
        assert_eq!(fit(574_041_195, false, eight_gb, plenty), "good");
        assert_eq!(fit(1_117_320_736, true, eight_gb, plenty), "good");
        assert_eq!(fit(2_104_932_768, false, eight_gb, plenty), "slow");
        assert_eq!(fit(3_095_033_483, false, eight_gb, plenty), "too-big");
        assert_eq!(fit(2_104_932_768, false, eight_gb, Some(1_000_000_000)), "no-space");
        assert_eq!(fit(2_104_932_768, true, eight_gb, Some(1_000_000_000)), "slow");
    }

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
