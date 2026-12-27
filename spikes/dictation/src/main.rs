//! Throwaway experiment: hold a key, speak, release, text is pasted — with no
//! window and no webview. Transcript text is never written to the log.

mod capture;

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;

#[cfg(not(target_os = "macos"))]
#[path = "other.rs"]
mod platform;

use std::{
    env,
    fs::OpenOptions,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use anyhow::{anyhow, bail, Context, Result};

/// Below this peak the microphone is delivering silence, which on macOS is what
/// a missing permission looks like.
const SILENCE_PEAK: f32 = 0.001;

pub enum Trigger {
    Press,
    Release,
}

fn log(message: &str) {
    println!("{message}");
    let path = match env::var_os("HOME") {
        Some(home) if cfg!(target_os = "macos") => {
            PathBuf::from(home).join("Library/Logs/loudio-spike.log")
        }
        _ => env::temp_dir().join("loudio-spike.log"),
    };
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{message}");
    }
}

fn find(variable: &str, candidates: &[&str], fallback: &str) -> String {
    env::var(variable).ok().unwrap_or_else(|| {
        candidates
            .iter()
            .find(|candidate| Path::new(candidate).exists())
            .map_or_else(|| fallback.to_string(), |found| found.to_string())
    })
}

fn model_path() -> Result<String> {
    if let Ok(model) = env::var("LOUDIO_SPIKE_MODEL") {
        return Ok(model);
    }
    let home = env::var("HOME").context("Set LOUDIO_SPIKE_MODEL to a ggml model file")?;
    Ok(format!(
        "{home}/Library/Application Support/io.github.sudsarkar13.loudio/runtime/models/ggml-small.bin"
    ))
}

fn transcribe(recorded: &Path) -> Result<String> {
    let ffmpeg = find(
        "FFMPEG",
        &["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg"],
        "ffmpeg",
    );
    let whisper = find(
        "WHISPER_CLI",
        &["/opt/homebrew/bin/whisper-cli", "/usr/local/bin/whisper-cli"],
        "whisper-cli",
    );
    let resampled = recorded.with_extension("16k.wav");

    let converted = Command::new(ffmpeg)
        .args(["-loglevel", "error", "-y", "-i"])
        .arg(recorded)
        .args(["-ar", "16000", "-ac", "1"])
        .arg(&resampled)
        .status()
        .context("Could not run ffmpeg")?;
    if !converted.success() {
        bail!("ffmpeg failed");
    }

    let output = Command::new(whisper)
        .args(["-l", "auto", "-nt", "-bs", "1", "-bo", "1", "-m"])
        .arg(model_path()?)
        .arg("-f")
        .arg(&resampled)
        .output()
        .context("Could not run whisper-cli");
    let _ = std::fs::remove_file(&resampled);

    let output = output?;
    if !output.status.success() {
        return Err(anyhow!("whisper-cli failed"));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" "))
}

/// Pastes through the clipboard and puts the previous *text* back. Non-text
/// clipboard contents are lost; the real app must preserve every type.
fn paste(text: &str) -> Result<()> {
    let mut clipboard = arboard::Clipboard::new()?;
    let previous = clipboard.get_text().ok();
    clipboard.set_text(text)?;
    thread::sleep(platform::PASTE_DELAY);
    let sent = platform::send_paste();
    thread::sleep(Duration::from_millis(500));
    if let Some(previous) = previous {
        clipboard.set_text(previous)?;
    }
    sent
}

fn handle_release(recording: capture::Recording) -> Result<()> {
    let released = Instant::now();
    let path = env::temp_dir().join(format!("loudio-spike-{}.wav", std::process::id()));
    let clip = recording.finish(&path)?;
    log(&format!(
        "captured {:.1}s peak={:.3} first_sample_ms={:?}",
        clip.seconds, clip.peak, clip.first_sample_ms
    ));

    let result = if clip.peak < SILENCE_PEAK {
        Err(anyhow!("silent recording: check microphone permission"))
    } else {
        transcribe(&path)
    };
    let _ = std::fs::remove_file(&path);

    let text = result?;
    if text.is_empty() {
        bail!("empty transcript");
    }
    let transcribed_ms = released.elapsed().as_millis();
    paste(&text)?;
    log(&format!(
        "paste sent, {} chars, transcribed {transcribed_ms}ms after release",
        text.chars().count()
    ));
    Ok(())
}

fn main() -> Result<()> {
    log(&format!(
        "--- start os={} {}",
        env::consts::OS,
        platform::permission_report()
    ));
    platform::request_permissions();

    let (sender, receiver) = mpsc::channel();
    if let Err(error) = platform::listen(sender) {
        log(&format!("error: {error:#}"));
        return Err(error);
    }
    log("listening");

    let mut active: Option<capture::Recording> = None;
    for trigger in receiver {
        match trigger {
            Trigger::Press if active.is_none() => match capture::Recording::start() {
                Ok(recording) => {
                    log("recording");
                    active = Some(recording);
                }
                Err(error) => log(&format!("error: {error:#}")),
            },
            Trigger::Release => {
                if let Some(recording) = active.take() {
                    if let Err(error) = handle_release(recording) {
                        log(&format!("error: {error:#}"));
                    }
                }
            }
            Trigger::Press => {}
        }
    }
    Ok(())
}
