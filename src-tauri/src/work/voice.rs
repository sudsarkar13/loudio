//! Loudio's own voice for reading aloud: the Kokoro model, run by sherpa-onnx
//! on this computer. Both are downloaded once, from the releases their authors
//! publish, and nothing read leaves the computer.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::{download::archive::Archive, paths::runtime_dir};

const EVENT: &str = "voice://download";
const ENGINE: &str = "sherpa-onnx-v2_0_4";
const MODEL: &str = "kokoro-multi-lang-v1_0";
const MODEL_FILES: [&str; 6] =
    ["model.onnx", "voices.bin", "tokens.txt", "lexicon-us-en.txt", "lexicon-gb-en.txt", "LICENSE"];

/// The voices that read English, in the model's own order: a voice's place is
/// the number the engine knows it by.
pub const VOICES: [&str; 28] = [
    "af_alloy", "af_aoede", "af_bella", "af_heart", "af_jessica", "af_kore", "af_nicole",
    "af_nova", "af_river", "af_sarah", "af_sky", "am_adam", "am_echo", "am_eric", "am_fenrir",
    "am_liam", "am_michael", "am_onyx", "am_puck", "am_santa", "bf_alice", "bf_emma",
    "bf_isabella", "bf_lily", "bm_daniel", "bm_fable", "bm_george", "bm_lewis",
];

pub const DEFAULT_VOICE: &str = "am_michael";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Voice {
    id: &'static str,
    name: String,
    /// The country whose English it speaks.
    country: &'static str,
    woman: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    ready: bool,
    /// A download is under way, perhaps started before the page was opened.
    installing: bool,
    /// What is left to download, or `None` where there is no engine for this
    /// computer.
    download_bytes: Option<u64>,
    voices: Vec<Voice>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    message: String,
    percent: Option<u8>,
    done: bool,
    error: bool,
}

fn voice(id: &'static str) -> Voice {
    let mut name: Vec<char> = id[3..].chars().collect();
    name[0] = name[0].to_ascii_uppercase();
    let country = if id.starts_with('b') { "United Kingdom" } else { "United States" };
    Voice { id, name: name.into_iter().collect(), country, woman: id.as_bytes()[1] == b'f' }
}

/// The engine's number for `id`, or the default voice's for one it does not have.
pub fn speaker(id: &str) -> (usize, &'static str) {
    let at = VOICES.iter().position(|&one| one == id);
    let at = at.unwrap_or_else(|| VOICES.iter().position(|&one| one == DEFAULT_VOICE).unwrap_or(0));
    (at, VOICES[at])
}

macro_rules! engine_file {
    ($name:literal) => {
        concat!("https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4/sherpa-onnx-v2.0.4-", $name, ".tar.bz2")
    };
}

fn engine_archive() -> Option<Archive> {
    let (url, bytes, sha256) = if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        (
            engine_file!("linux-x64-shared"),
            45_551_496,
            "941e4d2617bd6cc7a57c0b5db13d1066cecaf1972c500e885bbfd754d441f4d0",
        )
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        (
            engine_file!("osx-arm64-shared"),
            32_212_661,
            "c90764fa60b1a9df34e67e2770a41d1f55e7e412c0f8a38cf43415b5ab8e028e",
        )
    } else if cfg!(all(windows, target_arch = "x86_64")) {
        // Built with the C runtime inside, so it needs no Visual C++ install.
        (
            engine_file!("win-x64-shared-MT-Release"),
            33_731_595,
            "111d4a471e049b65137bef589837f4fdcab4d4732cc4e4a7f2412f16063d41bc",
        )
    } else {
        return None;
    };
    Some(Archive { url, bytes, sha256 })
}

const MODEL_ARCHIVE: Archive = Archive {
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/kokoro-multi-lang-v1_0.tar.bz2",
    bytes: 349_886_476,
    sha256: "60703707bc05ccd48d60e1eb723f38b07d6e474795a0b6a588d7220400e0f7a4",
};

/// The folder both are in. The engine is run from it, so that no path it is
/// given has letters Windows' character set lacks.
pub fn dir(app: &AppHandle) -> Result<PathBuf> {
    Ok(runtime_dir(app)?.join("voice"))
}

/// The engine's program that speaks while it is still working out the rest.
pub fn player(dir: &Path) -> PathBuf {
    dir.join(ENGINE).join("bin").join(format!("sherpa-onnx-offline-tts-play{}", std::env::consts::EXE_SUFFIX))
}

/// A model file, as the engine is told it from [`dir`].
pub fn model_file(name: &str) -> String {
    format!("{MODEL}/{name}")
}

fn has_engine(dir: &Path) -> bool {
    player(dir).is_file()
}

fn has_model(dir: &Path) -> bool {
    MODEL_FILES.iter().all(|name| dir.join(MODEL).join(name).is_file())
}

pub fn ready(app: &AppHandle) -> bool {
    dir(app).is_ok_and(|dir| has_engine(&dir) && has_model(&dir))
}

pub fn status(app: &AppHandle) -> Status {
    let dir = dir(app).ok();
    let has = |check: fn(&Path) -> bool| dir.as_deref().is_some_and(check);
    let download_bytes = engine_archive().map(|engine| {
        let engine = if has(has_engine) { 0 } else { engine.bytes };
        engine + if has(has_model) { 0 } else { MODEL_ARCHIVE.bytes }
    });
    Status {
        ready: has(has_engine) && has(has_model),
        installing: INSTALLING.try_lock().is_err(),
        download_bytes,
        voices: VOICES.into_iter().map(voice).collect(),
    }
}

/// One at a time: a second click would download the same files again.
static INSTALLING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Downloads what is missing of the engine and the model.
pub async fn install(app: &AppHandle) -> Result<()> {
    let _installing = INSTALLING.lock().await;
    let result = install_missing(app).await;
    let (message, error) = match &result {
        Ok(()) => ("Ready.".to_string(), false),
        Err(problem) => (problem.to_string(), true),
    };
    let _ = app.emit(EVENT, Progress { message, percent: None, done: true, error });
    result
}

async fn install_missing(app: &AppHandle) -> Result<()> {
    let dir = dir(app)?;
    let report = |what: &'static str| {
        move |message: String, percent: Option<u8>| {
            let message = format!("{what}: {message}");
            let _ = app.emit(EVENT, Progress { message, percent, done: false, error: false });
        }
    };
    if !has_engine(&dir) {
        let engine = engine_archive().ok_or_else(|| anyhow!("There is no voice engine for this computer."))?;
        let top = engine.url.rsplit('/').next().unwrap_or_default().trim_end_matches(".tar.bz2");
        let (play, lib) = (format!("{top}/bin/sherpa-onnx-offline-tts-play"), format!("{top}/lib"));
        // Which libraries Windows' build keeps beside its programs is not known
        // here, so it is unpacked whole.
        let pick: Vec<&str> =
            if cfg!(windows) { vec!["--strip-components", "1"] } else { vec!["--strip-components", "1", &play, &lib] };
        crate::download::archive::install(&engine, "the voice engine", &dir.join(ENGINE), &pick, report("Engine"))
            .await?;
    }
    if !has_model(&dir) {
        let files: Vec<String> = MODEL_FILES.iter().map(|name| format!("{MODEL}/{name}")).collect();
        let mut pick = vec!["--strip-components", "1"];
        pick.extend(files.iter().map(String::as_str));
        crate::download::archive::install(&MODEL_ARCHIVE, "the voice", &dir.join(MODEL), &pick, report("Voice"))
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_voice_is_known_by_its_place_in_the_model() {
        assert_eq!(speaker("am_michael"), (16, "am_michael"));
        assert_eq!(speaker("bm_lewis"), (27, "bm_lewis"));
        assert_eq!(speaker("someone else"), (16, "am_michael"));
    }

    #[test]
    fn voices_have_names_countries_and_genders() {
        let heart = voice("af_heart");
        assert_eq!((heart.name.as_str(), heart.country, heart.woman), ("Heart", "United States", true));
        let george = voice("bm_george");
        assert_eq!((george.name.as_str(), george.country, george.woman), ("George", "United Kingdom", false));
    }
}
