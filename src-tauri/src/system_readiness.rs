use std::path::PathBuf;

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::{
    binaries::{
        detect_ffmpeg_bin, detect_python_with_whisper, detect_whisper_cli,
        ensure_homebrew_available, ensure_python_whisper_runtime_telling, venv_python_path,
    },
    paths::{app_data_dir, runtime_dir},
    process::{command_available, quiet_command, run_command_streaming},
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ReadinessState {
    Missing,
    Installed,
    Outdated,
    Failed,
    Skipped,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ReadinessActionKind {
    Install,
    Reinstall,
    Update,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ReadinessSeverity {
    Required,
    Recommended,
    Optional,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadinessCheck {
    pub id: String,
    pub name: String,
    pub description: String,
    pub required: String,
    pub current: Option<String>,
    pub state: ReadinessState,
    pub action_kind: ReadinessActionKind,
    pub severity: ReadinessSeverity,
    pub manual_command: Option<String>,
    pub detail: Option<String>,
    pub platform_supported: bool,
    /// Newest **stable** release offered by this platform's package manager.
    /// `None` when nothing newer is on offer, or when the channel could not be
    /// read. Pre-release channels are never consulted.
    pub available: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadinessReport {
    pub generated_at: String,
    pub os: String,
    pub arch: String,
    pub items: Vec<ReadinessCheck>,
    pub drift: Vec<String>,
    /// Set where Loudio brings everything itself, so that one button does it.
    pub setup: Option<SetupOffer>,
}

/// What the one button of the setup page gets.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupOffer {
    /// What each tool downloads, by check id.
    pub tools: std::collections::BTreeMap<String, u64>,
    /// The speech models to choose from.
    pub models: Vec<crate::model_info::SpeechOffer>,
    /// The one that is chosen, or suggested for this computer.
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadinessProgressEvent {
    pub id: String,
    pub percent: u8,
    pub message: String,
    pub done: bool,
    pub error: bool,
    /// True while the work cannot be measured: the UI shows it as ongoing,
    /// with `message`, and ignores `percent`.
    #[serde(default)]
    pub indeterminate: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct ReadinessSnapshot {
    items: Vec<ReadinessCheck>,
}

fn snapshot_path(app: &AppHandle) -> Result<PathBuf> {
    let dir = app_data_dir(app)?.join("readiness");
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join("snapshot.json"))
}

fn load_snapshot(app: &AppHandle) -> Option<ReadinessSnapshot> {
    let path = snapshot_path(app).ok()?;
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn save_snapshot(app: &AppHandle, snapshot: &ReadinessSnapshot) -> Result<()> {
    let path = snapshot_path(app)?;
    let raw = serde_json::to_string_pretty(snapshot)?;
    std::fs::write(path, raw)?;
    Ok(())
}

fn current_os() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        "unknown"
    }
}

fn current_arch() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else if cfg!(target_arch = "x86_64") {
        "x86_64"
    } else {
        "unknown"
    }
}

fn emit_progress(app: &AppHandle, id: &str, percent: u8, message: &str, done: bool, error: bool) {
    let _ = app.emit(
        "readiness-progress",
        ReadinessProgressEvent {
            id: id.to_string(),
            percent,
            message: message.to_string(),
            done,
            error,
            indeterminate: false,
        },
    );
}

/// Reports work in progress. `percent` is given only when it was measured;
/// otherwise the step shows as ongoing.
fn emit_activity(app: &AppHandle, id: &str, message: &str, percent: Option<u8>) {
    let _ = app.emit(
        "readiness-progress",
        ReadinessProgressEvent {
            id: id.to_string(),
            percent: percent.unwrap_or(0),
            message: message.to_string(),
            done: false,
            error: false,
            indeterminate: percent.is_none(),
        },
    );
}

/// Runs an install or upgrade command, showing each line it prints and, when
/// the package manager says how many packages it will install, how many are
/// done.
async fn run_install(app: &AppHandle, id: &str, bin: &str, args: &[String]) -> Result<()> {
    let mut progress = crate::install_progress::InstallProgress::default();
    let mut last_sent: Option<std::time::Instant> = None;
    run_command_streaming(bin, args, |line| {
        let percent = progress.observe(line);
        // A few updates a second is plenty; a chatty install would otherwise
        // flood the window with events.
        if last_sent.is_none_or(|at| at.elapsed() >= std::time::Duration::from_millis(120)) {
            last_sent = Some(std::time::Instant::now());
            emit_activity(app, id, &crate::install_progress::summarize_line(line), percent);
        }
    })
    .await
    .map(|_| ())
}

/// Runs a per-check detection future and emits a completion progress event so
/// the wizard UI can settle the progress bar instead of getting stuck on the
/// initial "Detecting …" event.
async fn run_check<F>(app: &AppHandle, id: &str, fut: F) -> ReadinessCheck
where
    F: std::future::Future<Output = ReadinessCheck>,
{
    let check = fut.await;
    let message = match check.state {
        ReadinessState::Installed => format!("{} ready.", check.name),
        ReadinessState::Outdated => format!("{} outdated.", check.name),
        ReadinessState::Missing => format!("{} missing.", check.name),
        ReadinessState::Failed => format!("{} failed.", check.name),
        ReadinessState::Skipped => format!("{} skipped.", check.name),
        ReadinessState::Unknown => format!("{} unknown.", check.name),
    };
    emit_progress(app, id, 100, &message, true, false);
    check
}

fn parse_ffmpeg_version(stdout: &str) -> Option<String> {
    let first = stdout.lines().next()?;
    let prefix = "ffmpeg version ";
    let trimmed = first.strip_prefix(prefix)?;
    let version = trimmed.split_whitespace().next()?;
    Some(version.to_string())
}

async fn check_ffmpeg(app: &AppHandle) -> ReadinessCheck {
    let id = "ffmpeg".to_string();
    let platform_supported = current_os() != "unknown";

    if !platform_supported {
        return ReadinessCheck {
            id,
            name: "FFmpeg".to_string(),
            description: "Audio decode and conversion for transcription input.".to_string(),
            required: ">=4.0".to_string(),
            current: None,
            state: ReadinessState::Unknown,
            action_kind: ReadinessActionKind::None,
            severity: ReadinessSeverity::Required,
            manual_command: None,
            detail: Some("Unsupported operating system.".to_string()),
            platform_supported: false,
            available: None,
        };
    }

    emit_activity(app, &id, "Detecting FFmpeg…", None);

    if let Some(bin) = detect_ffmpeg_bin().await {
        let version = match quiet_command(&bin).arg("-version").output().await {
            Ok(output) if output.status.success() => {
                let stdout = String::from_utf8_lossy(&output.stdout);
                parse_ffmpeg_version(&stdout)
            }
            _ => None,
        };

        let current = version.clone().unwrap_or_else(|| "unknown".to_string());
        let outdated = version
            .as_deref()
            .and_then(parse_semver_major)
            .map(|major| major < 4)
            .unwrap_or(false);

        if outdated {
            return ReadinessCheck {
                id,
                name: "FFmpeg".to_string(),
                description: "Audio decode and conversion for transcription input.".to_string(),
                required: ">=4.0".to_string(),
                current: Some(current),
                state: ReadinessState::Outdated,
                action_kind: ReadinessActionKind::Update,
                severity: ReadinessSeverity::Required,
                manual_command: Some(manual_command_for("ffmpeg", "update")),
                detail: Some("Installed FFmpeg is older than the recommended minimum.".to_string()),
                platform_supported: true,
                available: None,
            };
        }

        let available =
            stable_update_for(version.as_deref(), "ffmpeg", "ffmpeg", Some("ffmpeg")).await;

        return ReadinessCheck {
            id,
            name: "FFmpeg".to_string(),
            description: "Audio decode and conversion for transcription input.".to_string(),
            required: ">=4.0".to_string(),
            current: Some(current),
            state: ReadinessState::Installed,
            action_kind: if available.is_some() {
                ReadinessActionKind::Update
            } else {
                ReadinessActionKind::None
            },
            severity: ReadinessSeverity::Required,
            manual_command: None,
            detail: None,
            platform_supported: true,
            available,
        };
    }

    ReadinessCheck {
        id,
        name: "FFmpeg".to_string(),
        description: "Audio decode and conversion for transcription input.".to_string(),
        required: ">=4.0".to_string(),
        current: None,
        state: ReadinessState::Missing,
        action_kind: ReadinessActionKind::Install,
        severity: ReadinessSeverity::Required,
        manual_command: Some(manual_command_for("ffmpeg", "install")),
        detail: None,
        platform_supported: true,
        available: None,
    }
}

/// Runs `<bin> --version` and returns the parsed whisper.cpp version.
async fn whisper_cpp_installed_version(bin: &str) -> Option<String> {
    let output = quiet_command(bin).arg("--version").output().await.ok()?;
    // whisper-cli prints its banner on stderr on some builds.
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    crate::versions::parse_whisper_cpp_version(&text)
}

/// Newest stable release of a package, per this platform's package manager.
///
/// Only stable channels are consulted. On Linux the snap's beta and edge rows
/// frequently carry a higher version than stable, and following them would
/// install a pre-release build behind the user's back.
async fn stable_candidate_for(snap: &str, formula: &str, apt: Option<&str>) -> Option<String> {
    if cfg!(target_os = "macos") {
        // `brew` by bare name only resolves when the process inherited a login
        // shell's PATH. A packaged app launched from Finder or the Dock gets
        // launchd's minimal `/usr/bin:/bin:/usr/sbin:/sbin`, which contains
        // neither `/opt/homebrew/bin` nor `/usr/local/bin`, so the spawn failed
        // with ENOENT and `.ok()?` turned that into "no update available".
        // The failure was invisible: every check simply stopped advertising
        // updates once Loudio was installed rather than run from a terminal.
        let brew = crate::binaries::detect_brew_bin().await?;
        let output = quiet_command(brew)
            .args(["info", "--json=v2", formula])
            .output()
            .await
            .ok()?;
        return crate::versions::parse_brew_stable_version(&String::from_utf8_lossy(
            &output.stdout,
        ));
    }

    if let Some(package) = apt {
        if let Ok(output) = quiet_command("apt-cache")
            .args(["policy", package])
            .output()
            .await
        {
            if let Some(candidate) =
                crate::versions::parse_apt_candidate(&String::from_utf8_lossy(&output.stdout))
            {
                return Some(candidate);
            }
        }
    }

    let output = quiet_command("snap")
        .args(["info", snap])
        .output()
        .await
        .ok()?;
    crate::versions::parse_snap_stable_version(&String::from_utf8_lossy(&output.stdout))
}

/// The candidate to advertise, or `None` when it is not a newer stable release.
async fn stable_update_for(
    current: Option<&str>,
    snap: &str,
    formula: &str,
    apt: Option<&str>,
) -> Option<String> {
    let current = current?;
    let candidate = stable_candidate_for(snap, formula, apt).await?;
    crate::versions::stable_update_available(current, &candidate).then_some(candidate)
}

async fn check_whisper_cpp(app: &AppHandle) -> ReadinessCheck {
    let id = "whisper-cpp".to_string();
    emit_activity(app, &id, "Detecting whisper.cpp…", None);

    if let Some(bin) = detect_whisper_cli(None).await {
        // Report the version, not the binary path: the path told the user
        // nothing about whether the engine was current.
        let installed = whisper_cpp_installed_version(&bin).await;
        let available =
            stable_update_for(installed.as_deref(), "whisper-cpp", "whisper-cpp", None).await;

        return ReadinessCheck {
            id,
            name: "whisper.cpp".to_string(),
            description: "Primary local transcription engine (fast C++ runtime).".to_string(),
            required: ">=1.5.0".to_string(),
            current: Some(installed.unwrap_or(bin)),
            state: ReadinessState::Installed,
            // Installed and working. An Update action appears only when a
            // strictly newer stable release exists, and it is never applied
            // without the user pressing the button.
            action_kind: if available.is_some() {
                ReadinessActionKind::Update
            } else {
                ReadinessActionKind::None
            },
            severity: ReadinessSeverity::Required,
            manual_command: available
                .as_ref()
                .map(|_| manual_command_for("whisper-cpp", "update")),
            detail: available
                .as_ref()
                .map(|version| format!("Stable {version} is available. Updating is optional.")),
            platform_supported: true,
            available,
        };
    }

    ReadinessCheck {
        id,
        name: "whisper.cpp".to_string(),
        description: "Primary local transcription engine (fast C++ runtime).".to_string(),
        required: ">=1.5.0".to_string(),
        current: None,
        state: ReadinessState::Missing,
        action_kind: ReadinessActionKind::Install,
        severity: ReadinessSeverity::Required,
        manual_command: Some(manual_command_for("whisper-cpp", "install")),
        detail: None,
        platform_supported: true,
        available: None,
    }
}

/// Runs `<bin> --version` and returns the parsed interpreter version.
async fn python_installed_version(bin: &str) -> Option<String> {
    let output = quiet_command(bin).arg("--version").output().await.ok()?;
    // Older CPython prints the banner on stderr.
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    crate::versions::parse_python_version(&text)
}

/// Version of a package as installed for the given interpreter.
async fn pip_package_version(python: &str, package: &str) -> Option<String> {
    let output = quiet_command(python)
        .args(["-m", "pip", "show", package])
        .output()
        .await
        .ok()?;
    crate::versions::parse_pip_show_version(&String::from_utf8_lossy(&output.stdout))
}

async fn check_python(app: &AppHandle) -> ReadinessCheck {
    let id = "python".to_string();
    emit_activity(app, &id, "Detecting Python…", None);

    let candidates = if current_os() == "windows" {
        vec!["python", "py", "python3"]
    } else {
        vec!["python3", "python"]
    };

    for candidate in candidates {
        if command_available(candidate, &["--version"]).await {
            return ReadinessCheck {
                id,
                name: "Python".to_string(),
                description: "Runtime for the OpenAI Whisper fallback engine.".to_string(),
                required: ">=3.10".to_string(),
                current: Some(
                    python_installed_version(candidate)
                        .await
                        .unwrap_or_else(|| candidate.to_string()),
                ),
                state: ReadinessState::Installed,
                action_kind: ReadinessActionKind::None,
                severity: ReadinessSeverity::Recommended,
                manual_command: None,
                detail: None,
                platform_supported: true,
                available: None,
            };
        }
    }

    ReadinessCheck {
        id,
        name: "Python".to_string(),
        description: "Runtime for the OpenAI Whisper fallback engine.".to_string(),
        required: ">=3.10".to_string(),
        current: None,
        state: ReadinessState::Missing,
        action_kind: ReadinessActionKind::Install,
        severity: ReadinessSeverity::Recommended,
        manual_command: Some(manual_command_for("python", "install")),
        detail: None,
        platform_supported: true,
        available: None,
    }
}

async fn check_openai_whisper(app: &AppHandle) -> ReadinessCheck {
    let id = "openai-whisper".to_string();
    emit_activity(app, &id, "Detecting openai-whisper…", None);

    if let Some(python) = detect_python_with_whisper().await {
        let version = pip_package_version(&python, "openai-whisper").await;
        return ReadinessCheck {
            id,
            name: "OpenAI Whisper (Python)".to_string(),
            description: "Fallback engine. Used when whisper.cpp is unavailable.".to_string(),
            required: "latest".to_string(),
            current: Some(version.unwrap_or_else(|| "system".to_string())),
            state: ReadinessState::Installed,
            action_kind: ReadinessActionKind::None,
            severity: ReadinessSeverity::Recommended,
            manual_command: None,
            detail: None,
            platform_supported: true,
            available: None,
        };
    }

    let venv_dir = runtime_dir(app).ok().map(|d| d.join("python-venv"));
    if let Some(dir) = venv_dir {
        let py = venv_python_path(&dir);
        if py.exists()
            && command_available(&py.to_string_lossy(), &["-m", "whisper", "--help"]).await
        {
            let version = pip_package_version(&py.to_string_lossy(), "openai-whisper").await;

            return ReadinessCheck {
                id,
                name: "OpenAI Whisper (Python)".to_string(),
                description: "Fallback engine. Used when whisper.cpp is unavailable.".to_string(),
                required: "latest".to_string(),
                current: Some(version.unwrap_or_else(|| "app-local venv".to_string())),
                state: ReadinessState::Installed,
                action_kind: ReadinessActionKind::None,
                severity: ReadinessSeverity::Recommended,
                manual_command: None,
                detail: None,
                platform_supported: true,
                available: None,
            };
        }
    }

    ReadinessCheck {
        id,
        name: "OpenAI Whisper (Python)".to_string(),
        description: "Fallback engine. Used when whisper.cpp is unavailable.".to_string(),
        required: "latest".to_string(),
        current: None,
        state: ReadinessState::Missing,
        action_kind: ReadinessActionKind::Install,
        severity: ReadinessSeverity::Recommended,
        manual_command: Some(manual_command_for("openai-whisper", "install")),
        detail: None,
        platform_supported: true,
        available: None,
    }
}

/// The speech model the settings ask for. `None` where the engine in use is not
/// whisper.cpp and brings its own.
async fn check_speech_model(app: &AppHandle) -> Option<ReadinessCheck> {
    let model = crate::bootstrap::selected_ggml_model(app)?;
    let there = crate::transcription::has_ggml_model(app, &model);
    Some(ReadinessCheck {
        id: "speech-model".to_string(),
        name: "Speech model".to_string(),
        description: format!("What whisper.cpp hears with. The one chosen is \"{model}\"; there are more on the Models page."),
        required: "downloaded".to_string(),
        current: None,
        state: if there { ReadinessState::Installed } else { ReadinessState::Missing },
        action_kind: if there { ReadinessActionKind::None } else { ReadinessActionKind::Install },
        severity: ReadinessSeverity::Required,
        manual_command: None,
        detail: None,
        platform_supported: true,
        available: None,
    })
}

async fn check_models_dir(app: &AppHandle) -> ReadinessCheck {
    let id = "models-dir".to_string();
    emit_activity(app, &id, "Checking models directory…", None);

    match runtime_dir(app) {
        Ok(dir) => {
            let models = dir.join("models");
            if models.exists() && models.is_dir() {
                ReadinessCheck {
                    id,
                    name: "Models directory".to_string(),
                    description: "Whisper model weights are downloaded here on first use."
                        .to_string(),
                    required: "writable".to_string(),
                    current: Some(models.to_string_lossy().to_string()),
                    state: ReadinessState::Installed,
                    action_kind: ReadinessActionKind::None,
                    severity: ReadinessSeverity::Required,
                    manual_command: None,
                    detail: None,
                    platform_supported: true,
                    available: None,
                }
            } else {
                ReadinessCheck {
                    id,
                    name: "Models directory".to_string(),
                    description: "Whisper model weights are downloaded here on first use."
                        .to_string(),
                    required: "writable".to_string(),
                    current: None,
                    state: ReadinessState::Missing,
                    action_kind: ReadinessActionKind::Install,
                    severity: ReadinessSeverity::Required,
                    manual_command: Some(manual_command_for("models-dir", "install")),
                    detail: None,
                    platform_supported: true,
                    available: None,
                }
            }
        }
        Err(error) => ReadinessCheck {
            id,
            name: "Models directory".to_string(),
            description: "Whisper model weights are downloaded here on first use.".to_string(),
            required: "writable".to_string(),
            current: None,
            state: ReadinessState::Failed,
            action_kind: ReadinessActionKind::Reinstall,
            severity: ReadinessSeverity::Required,
            manual_command: Some(manual_command_for("models-dir", "install")),
            detail: Some(error.to_string()),
            platform_supported: true,
            available: None,
        },
    }
}

fn parse_semver_major(input: &str) -> Option<u32> {
    let first = input.trim().split('.').next()?;
    first.parse::<u32>().ok()
}

pub fn manual_command_for(id: &str, action: &str) -> String {
    let os = current_os();
    match (id, action) {
        ("ffmpeg", "install") => match os {
            "macos" => "brew install ffmpeg".to_string(),
            "linux" => "sudo apt-get update && sudo apt-get install -y ffmpeg".to_string(),
            "windows" => "Download FFmpeg from https://www.gyan.dev/ffmpeg/builds, unpack it, and add its bin folder to your PATH".to_string(),
            _ => "Install FFmpeg from https://ffmpeg.org/download.html".to_string(),
        },
        ("ffmpeg", "update") => match os {
            "macos" => "brew upgrade ffmpeg".to_string(),
            "linux" => "sudo apt-get update && sudo apt-get install --only-upgrade -y ffmpeg"
                .to_string(),
            _ => "Update FFmpeg to >= 4.0 manually.".to_string(),
        },
        ("whisper-cpp", "install") => match os {
            "macos" => "brew install whisper-cpp".to_string(),
            "linux" => "sudo apt-get update && sudo apt-get install -y snapd && sudo snap install whisper-cpp && sudo snap alias whisper-cpp.cli whisper-cli".to_string(),
            "windows" => "Download whisper-bin-x64.zip from https://github.com/ggml-org/whisper.cpp/releases, unpack it, and add its Release folder to your PATH".to_string(),
            _ => "Install whisper.cpp from https://github.com/ggerganov/whisper.cpp".to_string(),
        },
        ("whisper-cpp", "update") => match os {
            "macos" => "brew upgrade whisper-cpp".to_string(),
            // --stable is load-bearing: a bare `snap refresh` follows whatever
            // channel the snap tracks, which can be beta or edge. Updates are
            // only ever offered from the stable channel, so pin it explicitly.
            "linux" => "sudo snap refresh whisper-cpp --stable".to_string(),
            _ => "Update whisper.cpp from https://github.com/ggerganov/whisper.cpp".to_string(),
        },
        ("python", "install") => match os {
            "macos" => "brew install python@3.11".to_string(),
            "linux" => "sudo apt-get install -y python3 python3-pip python3-venv".to_string(),
            _ => "Install Python 3.10+ from https://www.python.org/downloads/".to_string(),
        },
        ("openai-whisper", "install") => match os {
            "macos" | "linux" => {
                "python3 -m venv .venv && source .venv/bin/activate && pip install -U openai-whisper"
                    .to_string()
            }
            _ => "Install openai-whisper from https://github.com/openai/whisper".to_string(),
        },
        ("models-dir", "install") => match os {
            "macos" => "mkdir -p \"$HOME/Library/Application Support/io.github.sudsarkar13.loudio/runtime/models\""
                .to_string(),
            "linux" => "mkdir -p \"$HOME/.local/share/io.github.sudsarkar13.loudio/runtime/models\""
                .to_string(),
            _ => "Create a writable runtime/models directory in the app data folder.".to_string(),
        },
        _ => format!("No manual command known for {id}/{action}."),
    }
}

fn drift_between(previous: &[ReadinessCheck], current: &[ReadinessCheck]) -> Vec<String> {
    let mut drift = Vec::new();
    for now in current {
        let Some(before) = previous.iter().find(|item| item.id == now.id) else {
            if matches!(
                now.state,
                ReadinessState::Missing | ReadinessState::Failed | ReadinessState::Outdated
            ) {
                drift.push(now.id.clone());
            }
            continue;
        };

        let state_changed = before.state != now.state;
        let action_changed = before.action_kind != now.action_kind;
        let current_changed = before.current != now.current;

        if state_changed
            || action_changed
            || (current_changed
                && matches!(
                    now.state,
                    ReadinessState::Missing | ReadinessState::Failed | ReadinessState::Outdated
                ))
        {
            drift.push(now.id.clone());
        }
    }
    drift
}

pub async fn build_report(app: &AppHandle) -> ReadinessReport {
    let ffmpeg = run_check(app, "ffmpeg", check_ffmpeg(app)).await;
    let whisper_cpp = run_check(app, "whisper-cpp", check_whisper_cpp(app)).await;
    let mut items = vec![ffmpeg, whisper_cpp];
    if cfg!(target_os = "windows") {
        // Everything comes from Loudio there, a Python for OpenAI Whisper too,
        // so there is none to check for and no folder to make.
        items.extend(check_speech_model(app).await);
        let mut openai_whisper = run_check(app, "openai-whisper", check_openai_whisper(app)).await;
        openai_whisper.severity = ReadinessSeverity::Optional;
        openai_whisper.description =
            "A second speech engine, and the translation into other languages. It takes about 1 GB.".to_string();
        openai_whisper.manual_command = None;
        items.push(openai_whisper);
    } else {
        items.push(run_check(app, "python", check_python(app)).await);
        items.push(run_check(app, "openai-whisper", check_openai_whisper(app)).await);
        items.push(run_check(app, "models-dir", check_models_dir(app)).await);
    }

    let snapshot = load_snapshot(app);
    let drift = snapshot
        .as_ref()
        .map(|s| drift_between(&s.items, &items))
        .unwrap_or_default();

    let generated_at = chrono::Utc::now().to_rfc3339();
    let os = current_os().to_string();
    let arch = current_arch().to_string();

    ReadinessReport {
        generated_at,
        os,
        arch,
        items,
        drift,
        setup: setup_offer(app),
    }
}

#[cfg(windows)]
fn setup_offer(app: &AppHandle) -> Option<SetupOffer> {
    let (models, model) = crate::model_info::speech_offers(app, &crate::bootstrap::selected_ggml_model(app)?);
    let tools = ["whisper-cpp", "ffmpeg"]
        .into_iter()
        .filter_map(|id| Some((id.to_string(), crate::windows_tools::download_bytes(id)?)))
        .collect();
    Some(SetupOffer { tools, models, model })
}

#[cfg(not(windows))]
fn setup_offer(_: &AppHandle) -> Option<SetupOffer> {
    None
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub(crate) struct SkippedState {
    items: Vec<String>,
}

fn skipped_path(app: &AppHandle) -> Result<PathBuf> {
    let dir = app_data_dir(app)?.join("readiness");
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join("skipped.json"))
}

fn load_skipped(app: &AppHandle) -> SkippedState {
    skipped_path(app)
        .ok()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|raw| serde_json::from_str::<SkippedState>(&raw).ok())
        .unwrap_or_default()
}

fn save_skipped(app: &AppHandle, state: &SkippedState) -> Result<()> {
    let path = skipped_path(app)?;
    let raw = serde_json::to_string_pretty(state)?;
    std::fs::write(path, raw)?;
    Ok(())
}

pub(crate) fn apply_skipped_state(report: &mut ReadinessReport, skipped: &SkippedState) {
    for item in &mut report.items {
        if skipped.items.contains(&item.id) && matches!(item.state, ReadinessState::Missing) {
            item.state = ReadinessState::Skipped;
            item.action_kind = ReadinessActionKind::None;
        }
    }
}

#[tauri::command]
pub async fn check_system_readiness(
    app: AppHandle,
    force_full: Option<bool>,
) -> Result<ReadinessReport, String> {
    // So that "Re-check" finds what was installed by hand meanwhile.
    #[cfg(windows)]
    crate::windows_tools::refresh_path(&app);
    let mut report = build_report(&app).await;
    apply_bundled_engine_state(&mut report);
    let skipped = load_skipped(&app);
    apply_skipped_state(&mut report, &skipped);

    if force_full.unwrap_or(false) || report.drift.is_empty() == false {
        // drift is informational only
    }

    if all_required_pass(&report) {
        let snapshot = ReadinessSnapshot {
            items: report.items.clone(),
        };
        let _ = save_snapshot(&app, &snapshot);
    }

    Ok(report)
}

/// Engine checks the store packages satisfy themselves.
const BUNDLED_ENGINE_IDS: &[&str] = &["ffmpeg", "whisper-cpp", "python", "openai-whisper"];

/// Strips install and update actions when the engines ship inside the package.
///
/// A snap or Flatpak has no `apt`, `brew` or `snap` of its own to call, so an
/// Install button there could only fail. The checks stay visible — knowing which
/// engine is in use is still worth showing — but they become informational.
fn apply_bundled_engine_state(report: &mut ReadinessReport) {
    if !crate::install_flavor::detect().engines_are_bundled() {
        return;
    }

    for item in report.items.iter_mut() {
        if !BUNDLED_ENGINE_IDS.contains(&item.id.as_str()) {
            continue;
        }
        item.action_kind = ReadinessActionKind::None;
        item.manual_command = None;
        item.available = None;
        item.detail = Some(
            "Bundled with this build of Loudio; it updates when the app does."
                .to_string(),
        );
    }
}

fn all_required_pass(report: &ReadinessReport) -> bool {
    report.items.iter().all(|item| {
        if item.severity != ReadinessSeverity::Required {
            return true;
        }
        matches!(
            item.state,
            ReadinessState::Installed | ReadinessState::Skipped
        )
    })
}

/// Applies an already-offered stable update.
///
/// Deliberately a separate command from `install_readiness_item`: updating is
/// never a side effect of a readiness scan or of installing something else. It
/// runs only when the user presses Update on a check that is already reporting
/// a newer stable release, so consent is explicit and per-item.
///
/// Re-checks before acting. The offer the UI is showing may be stale — the
/// channel can move, or another process may have upgraded the tool already —
/// and applying a stale offer could downgrade a working install.
#[tauri::command]
pub async fn update_readiness_item(app: AppHandle, id: String) -> Result<ReadinessCheck, String> {
    emit_activity(&app, &id, "Checking for a stable update…", None);

    let current = match id.as_str() {
        "ffmpeg" => check_ffmpeg(&app).await,
        "whisper-cpp" => check_whisper_cpp(&app).await,
        other => return Err(format!("No stable update channel is known for {other}.")),
    };

    let Some(target) = current.available.clone() else {
        emit_progress(
            &app,
            &id,
            100,
            "Already on the latest stable release.",
            true,
            false,
        );
        return Ok(current);
    };

    let result = match id.as_str() {
        "ffmpeg" => update_ffmpeg(&app, &target).await,
        "whisper-cpp" => update_whisper_cpp(&app, &target).await,
        other => Err(anyhow!("Unknown readiness item: {other}")),
    };

    match result {
        Ok(check) => {
            emit_progress(&app, &id, 100, "Updated.", true, false);
            Ok(check)
        }
        Err(error) => {
            let message = format!("{error:#}");
            emit_progress(&app, &id, 100, &message, true, true);
            Err(message)
        }
    }
}

async fn update_whisper_cpp(app: &AppHandle, target: &str) -> Result<ReadinessCheck> {
    match current_os() {
        "macos" => {
            let brew = ensure_homebrew_available()
                .await
                .context("Homebrew is required to update whisper.cpp on macOS")?;
            emit_activity(app, "whisper-cpp", "Running: brew upgrade whisper-cpp", None);
            run_install(app, "whisper-cpp", &brew, &["upgrade".into(), "whisper-cpp".into()])
                .await
                .context("brew upgrade whisper-cpp failed")?;
        }
        "linux" => {
            ensure_linux_privilege_app(app, "whisper-cpp", "snap refresh whisper-cpp --stable")
                .await?;
            emit_activity(app, "whisper-cpp", &format!("Running: sudo snap refresh whisper-cpp --stable (to {target})"), None);
            // --stable, never a bare refresh: the tracked channel may be beta.
            run_install(app, "whisper-cpp", 
                "sudo",
                &[
                    "-n".into(),
                    "snap".into(),
                    "refresh".into(),
                    "whisper-cpp".into(),
                    "--stable".into(),
                ],
            )
            .await
            .context("snap refresh whisper-cpp --stable failed")?;
        }
        other => return Err(anyhow!("Automatic updates are not supported on {other}")),
    }

    Ok(check_whisper_cpp(app).await)
}

async fn update_ffmpeg(app: &AppHandle, target: &str) -> Result<ReadinessCheck> {
    match current_os() {
        "macos" => {
            let brew = ensure_homebrew_available()
                .await
                .context("Homebrew is required to update FFmpeg on macOS")?;
            emit_activity(app, "ffmpeg", "Running: brew upgrade ffmpeg", None);
            run_install(app, "ffmpeg", &brew, &["upgrade".into(), "ffmpeg".into()])
                .await
                .context("brew upgrade ffmpeg failed")?;
        }
        "linux" => {
            ensure_linux_privilege_app(app, "ffmpeg", "apt-get install --only-upgrade -y ffmpeg")
                .await?;
            emit_activity(app, "ffmpeg", &format!("Running: sudo apt-get install --only-upgrade ffmpeg (to {target})"), None);
            // --only-upgrade so this can never pull in a fresh install tree.
            run_install(app, "ffmpeg", 
                "sudo",
                &[
                    "-n".into(),
                    "apt-get".into(),
                    "install".into(),
                    "--only-upgrade".into(),
                    "-y".into(),
                    "ffmpeg".into(),
                ],
            )
            .await
            .context("apt-get install --only-upgrade ffmpeg failed")?;
        }
        other => return Err(anyhow!("Automatic updates are not supported on {other}")),
    }

    Ok(check_ffmpeg(app).await)
}

#[tauri::command]
pub async fn install_readiness_item(app: AppHandle, id: String) -> Result<ReadinessCheck, String> {
    emit_activity(&app, &id, "Starting…", None);

    let result = match id.as_str() {
        "ffmpeg" => install_ffmpeg(&app).await,
        "whisper-cpp" => install_whisper_cpp(&app).await,
        "python" => install_python(&app).await,
        "openai-whisper" => install_openai_whisper(&app).await,
        "models-dir" => install_models_dir(&app).await,
        "speech-model" => install_speech_model(&app).await,
        other => Err(anyhow!("Unknown readiness item: {other}")),
    };

    // An installer can succeed and still leave nothing Loudio can find; "Done."
    // beside "Missing" would explain nothing.
    let result = result.and_then(|check| {
        if check.state == ReadinessState::Missing {
            return Err(anyhow!("{} was installed, but Loudio cannot find it. Start Loudio again.", check.name));
        }
        Ok(check)
    });

    match result {
        Ok(check) => {
            emit_progress(&app, &id, 100, "Done.", true, false);
            Ok(check)
        }
        Err(error) => {
            let message = format!("{error:#}");
            emit_progress(&app, &id, 100, &message, true, true);
            Err(message)
        }
    }
}

async fn install_ffmpeg(app: &AppHandle) -> Result<ReadinessCheck> {
    emit_activity(app, "ffmpeg", "Preparing installer…", None);
    match current_os() {
        "macos" => {
            let brew = ensure_homebrew_available()
                .await
                .context("Homebrew is required to install FFmpeg on macOS")?;
            emit_activity(app, "ffmpeg", "Running: brew install ffmpeg", None);
            run_install(app, "ffmpeg", &brew, &["install".into(), "ffmpeg".into()])
                .await
                .context("brew install ffmpeg failed")?;
        }
        "linux" => {
            ensure_linux_privilege_app(app, "ffmpeg", "apt-get install -y ffmpeg").await?;
            emit_activity(app, "ffmpeg", "Running: sudo apt-get install -y ffmpeg", None);
            let sudo_result = run_install(app, "ffmpeg", 
                "sudo",
                &[
                    "-n".into(),
                    "apt-get".into(),
                    "install".into(),
                    "-y".into(),
                    "ffmpeg".into(),
                ],
            )
            .await;
            if sudo_result.is_err() {
                run_install(app, "ffmpeg", "apt-get", &["install".into(), "-y".into(), "ffmpeg".into()])
                    .await
                    .context("apt-get install ffmpeg failed")?;
            }
        }
        #[cfg(windows)]
        "windows" => {
            crate::windows_tools::install_ffmpeg(app, |message, percent| {
                emit_activity(app, "ffmpeg", &message, percent);
            })
            .await?;
        }
        _ => return Err(anyhow!("Unsupported OS for automatic FFmpeg install")),
    }
    Ok(check_ffmpeg(app).await)
}

async fn install_whisper_cpp(app: &AppHandle) -> Result<ReadinessCheck> {
    emit_activity(app, "whisper-cpp", "Preparing installer…", None);
    match current_os() {
        "macos" => {
            let brew = ensure_homebrew_available()
                .await
                .context("Homebrew is required to install whisper.cpp on macOS")?;
            emit_activity(app, "whisper-cpp", "Running: brew install whisper-cpp", None);
            run_install(app, "whisper-cpp", &brew, &["install".into(), "whisper-cpp".into()])
                .await
                .context("brew install whisper-cpp failed")?;
        }
        "linux" => {
            ensure_linux_privilege_app(
                app,
                "whisper-cpp",
                "apt-get update && sudo apt-get install -y snapd && sudo snap install whisper-cpp && sudo snap alias whisper-cpp.cli whisper-cli",
            )
            .await?;
            emit_activity(app, "whisper-cpp", "Running: sudo apt-get update", None);
            let sudo_result =
                run_install(app, "whisper-cpp", "sudo", &["-n".into(), "apt-get".into(), "update".into()]).await;
            if sudo_result.is_err() {
                run_install(app, "whisper-cpp", "apt-get", &["update".into()])
                    .await
                    .context("apt-get update failed")?;
            }

            emit_activity(app, "whisper-cpp", "Running: sudo apt-get install -y snapd", None);
            let sudo_result = run_install(app, "whisper-cpp", 
                "sudo",
                &[
                    "-n".into(),
                    "apt-get".into(),
                    "install".into(),
                    "-y".into(),
                    "snapd".into(),
                ],
            )
            .await;
            if sudo_result.is_err() {
                run_install(app, "whisper-cpp", "apt-get", &["install".into(), "-y".into(), "snapd".into()])
                    .await
                    .context("apt-get install snapd failed")?;
            }

            emit_activity(app, "whisper-cpp", "Running: sudo snap install whisper-cpp", None);
            let sudo_result = run_install(app, "whisper-cpp", 
                "sudo",
                &[
                    "-n".into(),
                    "snap".into(),
                    "install".into(),
                    "whisper-cpp".into(),
                ],
            )
            .await;
            if sudo_result.is_err() {
                run_install(app, "whisper-cpp", "snap", &["install".into(), "whisper-cpp".into()])
                    .await
                    .context("snap install whisper-cpp failed")?;
            }

            emit_activity(app, "whisper-cpp", "Running: sudo snap alias whisper-cpp.cli whisper-cli", None);
            let sudo_result = run_install(app, "whisper-cpp", 
                "sudo",
                &[
                    "-n".into(),
                    "snap".into(),
                    "alias".into(),
                    "whisper-cpp.cli".into(),
                    "whisper-cli".into(),
                ],
            )
            .await;
            if sudo_result.is_err() {
                let alias_result = run_install(app, "whisper-cpp", 
                    "snap",
                    &[
                        "alias".into(),
                        "whisper-cpp.cli".into(),
                        "whisper-cli".into(),
                    ],
                )
                .await;

                if alias_result.is_err() && detect_whisper_cli(None).await.is_none() {
                    alias_result.context("snap alias whisper-cpp.cli whisper-cli failed")?;
                }
            }
        }
        #[cfg(windows)]
        "windows" => {
            crate::windows_tools::install_whisper_cpp(app, |message, percent| {
                emit_activity(app, "whisper-cpp", &message, percent);
            })
            .await?;
        }
        _ => return Err(anyhow!("Unsupported OS for automatic whisper.cpp install")),
    }
    Ok(check_whisper_cpp(app).await)
}

async fn install_python(app: &AppHandle) -> Result<ReadinessCheck> {
    emit_activity(app, "python", "Preparing installer…", None);
    match current_os() {
        "macos" => {
            let brew = ensure_homebrew_available()
                .await
                .context("Homebrew is required to install Python on macOS")?;
            emit_activity(app, "python", "Running: brew install python@3.11", None);
            run_install(app, "python", &brew, &["install".into(), "python@3.11".into()])
                .await
                .context("brew install python failed")?;
        }
        "linux" => {
            ensure_linux_privilege_app(
                app,
                "python",
                "apt-get install -y python3 python3-pip python3-venv",
            )
            .await?;
            emit_activity(app, "python", "Running: sudo apt-get install -y python3 python3-pip python3-venv", None);
            let sudo_result = run_install(app, "python", 
                "sudo",
                &[
                    "-n".into(),
                    "apt-get".into(),
                    "install".into(),
                    "-y".into(),
                    "python3".into(),
                    "python3-pip".into(),
                    "python3-venv".into(),
                ],
            )
            .await;
            if sudo_result.is_err() {
                run_install(app, "python", 
                    "apt-get",
                    &[
                        "install".into(),
                        "-y".into(),
                        "python3".into(),
                        "python3-pip".into(),
                        "python3-venv".into(),
                    ],
                )
                .await
                .context("apt-get install python failed")?;
            }
        }
        _ => return Err(anyhow!("Unsupported OS for automatic Python install")),
    }
    Ok(check_python(app).await)
}

async fn install_openai_whisper(app: &AppHandle) -> Result<ReadinessCheck> {
    emit_activity(app, "openai-whisper", "Getting Python ready…", None);
    let mut progress = crate::install_progress::InstallProgress::default();
    ensure_python_whisper_runtime_telling(app, |line| {
        let percent = progress.observe(line);
        emit_activity(app, "openai-whisper", &crate::install_progress::summarize_line(line), percent);
    })
    .await
    .context("Failed to install openai-whisper")?;
    Ok(check_openai_whisper(app).await)
}

async fn install_speech_model(app: &AppHandle) -> Result<ReadinessCheck> {
    let model = crate::bootstrap::selected_ggml_model(app)
        .ok_or_else(|| anyhow!("The chosen engine brings its own speech model."))?;
    let mut reported = None;
    let known = crate::model_info::whisper_download_bytes(&model);
    let download = crate::transcription::ensure_ggml_model(app, &model, |event| match event {
        crate::download::DownloadEvent::Progress { received, total } => {
            let Some(total) = total.or(known).filter(|&total| total > 0) else { return };
            let percent = (received * 100 / total).min(99) as u8;
            if reported != Some(percent) {
                reported = Some(percent);
                let message = format!("{} of {} MB", received / 1_000_000, total / 1_000_000);
                emit_activity(app, "speech-model", &message, Some(percent));
            }
        }
        crate::download::DownloadEvent::Retrying { wait_secs } => {
            emit_activity(app, "speech-model", &format!("Connection lost. Resuming in {wait_secs} s…"), reported);
        }
    });
    // The Models page shows the same download.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    let download = crate::download::pause::named(format!("whisper:{model}"), download);
    download.await?;
    check_speech_model(app).await.ok_or_else(|| anyhow!("The speech model is not in use any more."))
}

async fn install_models_dir(app: &AppHandle) -> Result<ReadinessCheck> {
    emit_activity(app, "models-dir", "Creating models directory…", None);
    let dir = runtime_dir(app)?.join("models");
    if !dir.exists() {
        std::fs::create_dir_all(&dir).context("Failed to create models directory")?;
    }
    Ok(check_models_dir(app).await)
}

async fn ensure_linux_privilege_app(app: &AppHandle, id: &str, action: &str) -> Result<()> {
    if command_available("sudo", &["-n", "true"]).await {
        return Ok(());
    }
    emit_activity(app, id, "Administrator privileges required. Use the manual command shown below.", None);
    Err(anyhow!(
        "Automatic install needs passwordless sudo or root. Run manually: sudo {action}"
    ))
}

#[tauri::command]
pub async fn skip_readiness_item(app: AppHandle, id: String) -> Result<(), String> {
    let mut state = load_skipped(&app);
    if !state.items.contains(&id) {
        state.items.push(id);
    }
    save_skipped(&app, &state).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn reset_readiness_skips(app: AppHandle) -> Result<(), String> {
    save_skipped(&app, &SkippedState::default()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn read_full_license() -> String {
    include_str!("../../LICENSE").to_string()
}

#[tauri::command]
pub fn readiness_manual(id: String, action: String) -> String {
    manual_command_for(&id, &action)
}
