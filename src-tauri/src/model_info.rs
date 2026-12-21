//! What the help page says about the models: which are on this computer, their
//! size, and what each one does. Read from disk each time, so it is never out
//! of date.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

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
    /// About how much memory it takes while in use.
    pub memory_needed: Option<u64>,
    /// The one of its kind suggested for this computer.
    pub recommended: bool,
    pub facts: Facts,
}

/// What a model can take in. More are added as models that do them are: a model
/// that reads images lists `Vision` beside `Text`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Capability {
    /// Hears spoken audio.
    Audio,
    /// Reads and writes text.
    Text,
    /// Reads images.
    Vision,
}

/// What a model is, for its details on the Models page.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Facts {
    /// How many parameters, such as "244 M".
    pub parameters: Option<String>,
    /// How its numbers are stored, such as "16-bit" or "4-bit (Q4_K_M)".
    pub quantization: Option<String>,
    pub languages: Option<String>,
    pub licence: Option<String>,
    /// Its page on Hugging Face.
    pub source: Option<String>,
    /// What it can take in.
    pub capabilities: Vec<Capability>,
    /// How a rewriting model did in Loudio's tests.
    pub scores: Option<crate::rewrite::Scores>,
    /// It can think before it answers in Chat.
    pub thinks: bool,
}

/// This computer's memory and free disk, for the Models page.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub memory: Option<u64>,
    pub free_disk: Option<u64>,
}

/// A Whisper model Loudio can download.
struct SpeechModel {
    name: &'static str,
    /// Exact download size, checked against the files on Hugging Face
    /// (2026-12-09).
    bytes: u64,
    parameters: &'static str,
    english_only: bool,
    quantization: &'static str,
    detail: &'static str,
}

const WHISPER_PAGE: &str = "https://huggingface.co/ggerganov/whisper.cpp";
const SPEAKERS_PAGE: &str = "https://github.com/k2-fsa/sherpa-onnx";

const SPEECH_MODELS: [SpeechModel; 10] = [
    SpeechModel { name: "tiny", bytes: 77_691_713, parameters: "39 M", english_only: false, quantization: "16-bit", detail: "The smallest and fastest; makes more mistakes." },
    SpeechModel { name: "base", bytes: 147_951_465, parameters: "74 M", english_only: false, quantization: "16-bit", detail: "Small and quick, with fair accuracy." },
    SpeechModel { name: "base.en", bytes: 147_964_211, parameters: "74 M", english_only: true, quantization: "16-bit", detail: "Base, for English only: a little more accurate in English." },
    SpeechModel { name: "small", bytes: 487_601_967, parameters: "244 M", english_only: false, quantization: "16-bit", detail: "The default: a good balance of speed and accuracy, in many languages." },
    SpeechModel { name: "small.en", bytes: 487_614_201, parameters: "244 M", english_only: true, quantization: "16-bit", detail: "Small, for English only: a little more accurate in English." },
    SpeechModel { name: "large-v3-turbo-q5_0", bytes: 574_041_195, parameters: "809 M", english_only: false, quantization: "5-bit", detail: "Near the largest model's accuracy at the size of small: large-v3-turbo, compressed. Slower than small on a short dictation." },
    SpeechModel { name: "medium", bytes: 1_533_763_059, parameters: "769 M", english_only: false, quantization: "16-bit", detail: "More accurate with accents and names, about three times the work of small." },
    SpeechModel { name: "medium.en", bytes: 1_533_774_781, parameters: "769 M", english_only: true, quantization: "16-bit", detail: "Medium, for English only." },
    SpeechModel { name: "large-v3-turbo", bytes: 1_624_555_275, parameters: "809 M", english_only: false, quantization: "16-bit", detail: "Large-v3's accuracy, much faster than large-v3." },
    SpeechModel { name: "large-v3", bytes: 3_095_033_483, parameters: "1.55 B", english_only: false, quantization: "16-bit", detail: "The most accurate, and the slowest; for a fast computer with memory to spare." },
];

fn speech_model(size: &str) -> Option<&'static SpeechModel> {
    SPEECH_MODELS.iter().find(|model| model.name == size)
}

pub(crate) fn whisper_download_bytes(size: &str) -> Option<u64> {
    speech_model(size).map(|model| model.bytes)
}

const GIB: u64 = 1 << 30;

/// A speech model as the setup page offers it.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechOffer {
    pub id: String,
    pub bytes: u64,
    pub detail: String,
    /// The one for this computer, whatever was chosen.
    pub suggested: bool,
}

/// The models the setup page offers besides `chosen`, and the one it starts
/// with: `chosen`, or a smaller one where nobody chose and there is little
/// memory.
pub fn speech_offers(app: &AppHandle, chosen: &str) -> (Vec<SpeechOffer>, String) {
    let small_memory = recommended_speech(device(app).memory) == "base";
    let suggested = if small_memory { "base" } else { "small" };
    let offers = SPEECH_MODELS
        .iter()
        .filter(|model| ["tiny", "base", "small", chosen].contains(&model.name))
        .map(|model| SpeechOffer {
            id: model.name.into(),
            bytes: model.bytes,
            detail: model.detail.into(),
            suggested: model.name == suggested,
        })
        .collect();
    let own_choice = settings_path(app)
        .and_then(|path| AppSettings::load_or_default(&path))
        .is_ok_and(|settings| settings.custom_model.is_some_and(|model| !model.trim().is_empty()));
    (offers, if small_memory && !own_choice { "base".into() } else { chosen.into() })
}

/// The speech model suggested for a computer with `memory`: base below 6 GB,
/// small (the default) up to 16 GB, compressed large-v3-turbo from 16 GB.
pub fn recommended_speech(memory: Option<u64>) -> &'static str {
    match memory {
        Some(memory) if memory < 6 * GIB => "base",
        Some(memory) if memory >= 16 * GIB => "large-v3-turbo-q5_0",
        _ => "small",
    }
}

/// The rewriting model suggested: Gemma 4 E2B, the best on the scoreboard, from
/// 12 GB; below that Qwen2.5 1.5B, until Gemma has been tried on 8 GB.
pub fn recommended_rewrite(memory: Option<u64>) -> &'static str {
    match memory {
        Some(memory) if memory >= 12 * GIB => "gemma4-e2b",
        _ => "qwen2.5-1.5b",
    }
}

/// About how much memory a model of `bytes` takes while loaded: its size
/// again, a little more for working space.
fn memory_needed(bytes: u64) -> u64 {
    bytes + bytes / 5 + 300_000_000
}

/// Whether `url` is the page of a model on the Models page, which may be
/// opened from there.
pub fn is_model_page(url: &str) -> bool {
    url == WHISPER_PAGE
        || url == SPEAKERS_PAGE
        || crate::rewrite::REWRITE_MODELS.iter().any(|model| model.page == url)
        || [crate::translation::NLLB_SMALL, crate::translation::NLLB_LARGE]
            .iter()
            .any(|model| url == format!("https://huggingface.co/{}", model.id))
}

pub fn device(app: &AppHandle) -> Device {
    Device {
        memory: memory_bytes(),
        free_disk: runtime_dir(app).ok().and_then(|dir| crate::disk::available_bytes(&dir).ok()),
    }
}

/// This computer's memory, in bytes.
pub(crate) fn memory_bytes() -> Option<u64> {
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
    #[cfg(windows)]
    {
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut memory =
            MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        // SAFETY: the struct says its own size.
        unsafe { GlobalMemoryStatusEx(&mut memory) }.ok()?;
        return Some(memory.ullTotalPhys);
    }
    #[allow(unreachable_code)]
    None
}

/// How a model of `bytes`, `loaded` of them held in memory, suits a computer
/// with `memory` and `free_disk`: a loaded model takes about its size again in
/// memory, a rewriting model a little more for its working space. A quarter of memory or less runs well
/// beside everything else; up to two fifths, slowly; more is too much.
pub fn fit(bytes: u64, loaded: u64, installed: bool, memory: Option<u64>, free_disk: Option<u64>) -> &'static str {
    if !installed && free_disk.is_some_and(|free| free < bytes + 500_000_000) {
        return "no-space";
    }
    let Some(memory) = memory.filter(|&memory| memory > 0) else {
        return "unknown";
    };
    let share = memory_needed(loaded) as f64 / memory as f64;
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
    let mut sizes: Vec<String> = SPEECH_MODELS.iter().map(|model| model.name.to_string()).collect();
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
        let known = speech_model(&size);
        list.push(ModelInfo {
            id: format!("whisper:{size}"),
            kind: "speech".into(),
            can_install: known.is_some(),
            can_use: true,
            fit: fit(bytes.unwrap_or(0), bytes.unwrap_or(0), installed, memory, free_disk).into(),
            memory_needed: bytes.map(memory_needed),
            recommended: size == recommended_speech(memory),
            facts: Facts {
                parameters: known.map(|model| model.parameters.into()),
                quantization: known.map(|model| model.quantization.into()),
                languages: known.map(|model| {
                    if model.english_only { "English only" } else { "99 languages" }.into()
                }),
                licence: Some("MIT".into()),
                source: Some(WHISPER_PAGE.into()),
                capabilities: vec![Capability::Audio],
                scores: None,
                thinks: false,
            },
            name: format!("Whisper {size}"),
            role: "Speech to text".into(),
            detail: known.map_or("A Whisper speech model added by hand.", |model| model.detail).into(),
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
        // What a broken-off download already has needs no room any more.
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        let free_disk = free_disk.map(|free| {
            let (finished, partway) = crate::rewrite::received(app, model);
            free + finished + partway
        });
        list.push(ModelInfo {
            id: format!("rewrite:{}", model.id),
            kind: "rewrite".into(),
            can_install: true,
            can_use: true,
            // With its picture part, as it is when reading pictures.
            fit: fit(model.total_bytes(), model.loaded_bytes(), installed, memory, free_disk).into(),
            memory_needed: Some(memory_needed(model.loaded_bytes())),
            recommended: model.id == recommended_rewrite(memory),
            facts: Facts {
                parameters: Some(model.parameters.into()),
                quantization: Some(model.quantization().into()),
                languages: Some(model.languages.into()),
                licence: Some(model.licence.into()),
                source: Some(model.page.into()),
                capabilities: model.capabilities(),
                scores: model.scores,
                thinks: model.thinks,
            },
            name: model.name.into(),
            role: "Rewriting".into(),
            detail: format!(
                "{} Used by Clearer, Shorter, punctuation, editing by voice and note summaries.",
                model.detail
            ),
            bytes: Some(model.total_bytes()),
            installed,
            in_use: model.id == chosen.id,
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
            memory_needed: None,
            recommended: false,
            facts: Facts {
                licence: Some("MIT and Apache 2.0".into()),
                source: Some(SPEAKERS_PAGE.into()),
                capabilities: vec![Capability::Audio],
                ..Facts::default()
            },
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
            memory_needed: None,
            recommended: false,
            facts: Facts {
                languages: Some("200 languages".into()),
                licence: Some("CC BY-NC 4.0 (not for commercial use)".into()),
                source: Some(format!("https://huggingface.co/{}", model.id)),
                capabilities: vec![Capability::Text],
                ..Facts::default()
            },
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

/// Tells the window which models are chosen now. It saves all the settings it
/// holds at every change, so without this it would put the old model back.
const CHOSEN_EVENT: &str = "models://chosen";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Chosen {
    custom_model: Option<String>,
    rewrite_model: String,
    chat_thinking: String,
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
    let chosen = Chosen {
        custom_model: settings.custom_model.clone(),
        rewrite_model: settings.rewrite_model.clone(),
        chat_thinking: settings.chat_thinking.clone(),
    };
    crate::commands::save_settings(app.clone(), settings).map_err(|error| anyhow::anyhow!(error))?;
    let _ = app.emit(CHOSEN_EVENT, chosen);
    Ok(())
}

/// How long Chat lets a model that can think do so: "off", "low", "medium" or "high".
pub fn choose_thinking(app: &AppHandle, level: &str) -> anyhow::Result<()> {
    if !THINKING.contains(&level) {
        return Err(anyhow::anyhow!("Unknown thinking level."));
    }
    let path = settings_path(app)?;
    let mut settings = AppSettings::load_or_default(&path)?;
    settings.chat_thinking = level.to_string();
    let chosen = Chosen {
        custom_model: settings.custom_model.clone(),
        rewrite_model: settings.rewrite_model.clone(),
        chat_thinking: settings.chat_thinking.clone(),
    };
    crate::commands::save_settings(app.clone(), settings).map_err(|error| anyhow::anyhow!(error))?;
    let _ = app.emit(CHOSEN_EVENT, chosen);
    Ok(())
}

pub const THINKING: [&str; 4] = ["off", "low", "medium", "high"];

/// The Whisper size in a "whisper:<size>" id, if it is one Loudio knows. The id
/// comes from the page, so it is checked before it names a file.
fn whisper_size(id: &str) -> Option<&str> {
    let size = id.strip_prefix("whisper:")?;
    let known = size.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == '_')
        && !size.contains("..")
        && whisper_download_bytes(size).is_some();
    known.then_some(size)
}

/// A model download running, or stopped partway and waiting to be resumed.
#[cfg(any(target_os = "linux", target_os = "windows"))]
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    pub id: String,
    pub received: u64,
    /// 0 where only the finished size of the model is known.
    pub total: u64,
    pub running: bool,
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
pub fn downloads(app: &AppHandle) -> Vec<Download> {
    let mut list: Vec<Download> = crate::download::pause::running()
        .into_iter()
        .map(|(id, received, total)| Download { id, received, total, running: true })
        .collect();
    let Ok(models) = runtime_dir(app).map(|dir| dir.join("models")) else {
        return list;
    };
    let speech = SPEECH_MODELS.iter().map(|model| {
        let part = models.join(format!("ggml-{}.bin.part", model.name));
        (format!("whisper:{}", model.name), part)
    });
    for (id, part) in speech {
        if list.iter().any(|download| download.id == id) {
            continue;
        }
        let received = crate::download::split::received(&part);
        if received > 0 {
            list.push(Download { id, received, total: 0, running: false });
        }
    }
    // A rewriting model can be two files, followed as one.
    for model in crate::rewrite::REWRITE_MODELS.iter() {
        let id = format!("rewrite:{}", model.id);
        let (finished, partway) = crate::rewrite::received(app, model);
        let total = model.total_bytes();
        if let Some(download) = list.iter_mut().find(|download| download.id == id) {
            download.received += finished;
            download.total = total;
        } else if finished + partway > 0 && finished < total {
            list.push(Download { id, received: finished + partway, total, running: false });
        }
    }
    list
}

/// Removes what a stopped download had already received.
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub fn discard_partial(app: &AppHandle, id: &str) {
    let Ok(models) = runtime_dir(app).map(|dir| dir.join("models")) else {
        return;
    };
    if let Some(model_id) = id.strip_prefix("rewrite:") {
        let model = crate::rewrite::REWRITE_MODELS.iter().find(|model| model.id == model_id);
        if let Some(model) = model.filter(|model| !crate::rewrite::is_downloaded(app, model)) {
            let _ = crate::rewrite::remove_files(app, model);
        }
        return;
    }
    let Some(size) = whisper_size(id) else {
        return;
    };
    let part = models.join(format!("ggml-{size}.bin.part"));
    crate::download::split::remove_pieces(&part);
    let _ = std::fs::remove_file(&part);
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
        // The only one there is the one to use.
        if !crate::rewrite::is_downloaded(app, crate::rewrite::chosen_model(app)) {
            choose(app, id)?;
        }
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
        if model.id == crate::rewrite::chosen_model(app).id {
            crate::rewrite::stop_now();
        }
        return crate::rewrite::remove_files(app, model);
    }
    match id {
        "rewrite" => {
            crate::rewrite::stop_now();
            crate::rewrite::remove_files(app, crate::rewrite::chosen_model(app))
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
    fn suggestions_follow_memory() {
        let gb = |n: u64| Some(n * GIB);
        assert_eq!(recommended_speech(gb(4)), "base");
        assert_eq!(recommended_speech(gb(8)), "small");
        assert_eq!(recommended_speech(None), "small");
        assert_eq!(recommended_speech(gb(16)), "large-v3-turbo-q5_0");
        assert_eq!(recommended_rewrite(gb(8)), "qwen2.5-1.5b");
        assert_eq!(recommended_rewrite(gb(14)), "gemma4-e2b");
        // Every suggestion is a model on offer.
        for memory in [gb(4), gb(8), gb(16)] {
            assert!(speech_model(recommended_speech(memory)).is_some());
            assert!(crate::rewrite::REWRITE_MODELS.iter().any(|model| model.id == recommended_rewrite(memory)));
        }
    }

    #[test]
    fn models_are_sized_up_for_this_computer() {
        let eight_gb = Some(8 * 1024 * 1024 * 1024);
        let plenty = Some(50_000_000_000);
        assert_eq!(fit(574_041_195, 574_041_195, false, eight_gb, plenty), "good");
        assert_eq!(fit(1_117_320_736, 1_117_320_736, true, eight_gb, plenty), "good");
        assert_eq!(fit(2_104_932_768, 2_104_932_768, false, eight_gb, plenty), "slow");
        assert_eq!(fit(3_095_033_483, 3_095_033_483, false, eight_gb, plenty), "too-big");
        assert_eq!(fit(2_104_932_768, 2_104_932_768, false, eight_gb, Some(1_000_000_000)), "no-space");
        assert_eq!(fit(2_104_932_768, 2_104_932_768, true, eight_gb, Some(1_000_000_000)), "slow");
        // Partly left on disk: needs the room there, and less memory.
        assert_eq!(fit(3_398_849_280, 1_649_849_280, false, eight_gb, plenty), "slow");
        assert_eq!(fit(3_398_849_280, 1_649_849_280, false, eight_gb, Some(2_000_000_000)), "no-space");
    }

    #[test]
    fn only_known_whisper_models_name_a_file() {
        // Every model offered can be downloaded, chosen and deleted.
        for model in &SPEECH_MODELS {
            assert_eq!(whisper_size(&format!("whisper:{}", model.name)), Some(model.name));
        }
        assert_eq!(whisper_size("whisper:small"), Some("small"));
        assert_eq!(whisper_size("whisper:large-v3"), Some("large-v3"));
        assert_eq!(whisper_size("whisper:../../etc"), None);
        assert_eq!(whisper_size("whisper:small/../x"), None);
        assert_eq!(whisper_size("whisper:huge"), None);
        assert_eq!(whisper_size("rewrite"), None);
    }
}
