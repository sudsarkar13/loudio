//! Reads an answer aloud: in Loudio's own voice once it is downloaded, and
//! otherwise, on Linux, with the desktop's speech service. The other systems'
//! web pages can speak by themselves.

use std::{
    process::{Child, Command, Stdio},
    sync::Mutex,
    time::Duration,
};

use anyhow::{anyhow, Result};
use tauri::AppHandle;

use super::{spoken, voice};

/// About fifteen minutes of speech.
const MOST: usize = 12_000;
const LOOKS_EVERY: Duration = Duration::from_millis(150);
/// The words of the text being read that the voice's lists lack.
const UNKNOWN_WORDS: &str = "unknown-words.txt";

struct Reading {
    child: Child,
    by_desktop: bool,
}

static READING: Mutex<Option<Reading>> = Mutex::new(None);

/// The voice for the script a text is written in, which Loudio's own voice
/// cannot read; `None` for the rest.
fn language(text: &str) -> Option<&'static str> {
    text.chars().find_map(|c| match c {
        '\u{0900}'..='\u{097F}' => Some("hi"),
        '\u{0980}'..='\u{09FF}' => Some("bn"),
        _ => None,
    })
}

/// Quotes and dashes as plain ones: Windows hands a program only the letters
/// of its own character set.
fn plain(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201C}' | '\u{201D}' => '"',
            '\u{2013}' | '\u{2014}' => '-',
            _ => c,
        })
        .collect::<String>()
        .replace('\u{2026}', "...")
}

fn saved_voice(app: &AppHandle) -> String {
    crate::paths::settings_path(app)
        .and_then(|path| crate::models::AppSettings::load_or_default(&path))
        .map(|settings| settings.read_aloud_voice)
        .unwrap_or_default()
}

fn local_voice(app: &AppHandle, text: &str, voice: &str) -> Result<Command> {
    let dir = voice::dir(app)?;
    let (speaker, id) = voice::speaker(voice);
    // A British voice says words the British way first.
    let lexicons = if id.starts_with('b') { ["gb", "us"] } else { ["us", "gb"] };
    let mut lexicons = lexicons.map(|one| voice::model_file(&format!("lexicon-{one}-en.txt"))).to_vec();
    let words = spoken::Words::load(&lexicons.iter().map(|file| dir.join(file)).collect::<Vec<_>>())?;
    let text = spoken::text(&plain(text));
    let unknown = spoken::unknown_words(&text, &words);
    if !unknown.is_empty() {
        std::fs::write(dir.join(UNKNOWN_WORDS), unknown)?;
        lexicons.insert(0, UNKNOWN_WORDS.to_string());
    }
    let lexicons = lexicons.join(",");
    let threads = std::thread::available_parallelism().map_or(2, |count| count.get().min(4));
    let mut command = Command::new(voice::player(&dir));
    command
        .current_dir(&dir)
        .arg(format!("--kokoro-model={}", voice::model_file("model.onnx")))
        .arg(format!("--kokoro-voices={}", voice::model_file("voices.bin")))
        .arg(format!("--kokoro-tokens={}", voice::model_file("tokens.txt")))
        .arg(format!("--kokoro-lexicon={lexicons}"))
        .arg(format!("--num-threads={threads}"))
        .arg(format!("--sid={speaker}"))
        .arg("--output-filename=last-read.wav")
        .arg("--")
        .arg(text);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let engine = voice::player(&dir).parent().and_then(|bin| bin.parent()).map(|engine| engine.to_path_buf());
        if let Some(engine) = engine {
            let mut paths = vec![engine.join("bin"), engine.join("lib")];
            paths.extend(std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect::<Vec<_>>()).unwrap_or_default());
            if let Ok(path) = std::env::join_paths(paths) {
                command.env("PATH", path);
            }
        }
        command.creation_flags(crate::process::NO_WINDOW);
    }
    Ok(command)
}

#[cfg(target_os = "linux")]
fn desktop_voice(text: &str) -> Command {
    let mut command = Command::new("spd-say");
    command.arg("--wait");
    if let Some(language) = language(text) {
        command.args(["--language", language]);
    }
    command.arg("--").arg(text);
    command
}

/// Reads `text` in `voice`, or the one chosen in Settings, and returns when it
/// was read or stopped. `false` when there is nothing on this computer to read
/// it with, so the page reads it itself.
pub async fn read(app: &AppHandle, text: &str, voice: Option<&str>) -> Result<bool> {
    stop();
    let text: String = text.chars().take(MOST).collect();
    let (mut command, by_desktop) = if voice::ready(app) && language(&text).is_none() {
        let voice = voice.map_or_else(|| saved_voice(app), str::to_string);
        (local_voice(app, &text, &voice)?, false)
    } else {
        #[cfg(target_os = "linux")]
        {
            (desktop_voice(&text), true)
        }
        #[cfg(not(target_os = "linux"))]
        return Ok(false);
    };
    let started = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| {
        if by_desktop {
            anyhow!("Reading aloud needs the desktop's speech service. Install the package speech-dispatcher, or download Loudio's voice in Settings.")
        } else {
            anyhow!("Loudio's voice did not start. Download it again in Settings.")
        }
    })?;
    let id = started.id();
    *READING.lock().unwrap_or_else(|broken| broken.into_inner()) = Some(Reading { child: started, by_desktop });
    loop {
        tokio::time::sleep(LOOKS_EVERY).await;
        let mut reading = READING.lock().unwrap_or_else(|broken| broken.into_inner());
        match reading.as_mut() {
            Some(one) if one.child.id() == id => {
                if let Some(ended) = one.child.try_wait()? {
                    *reading = None;
                    return if ended.success() || by_desktop {
                        Ok(true)
                    } else {
                        Err(anyhow!("Loudio's voice could not play. Check that a speaker or headphones are connected."))
                    };
                }
            }
            // Stopped, or another text took its place.
            _ => return Ok(true),
        }
    }
}

pub fn stop() {
    let Some(mut reading) = READING.lock().unwrap_or_else(|broken| broken.into_inner()).take() else {
        return;
    };
    // Ending the command alone would leave the desktop's voice talking.
    if reading.by_desktop {
        let _ = Command::new("spd-say").arg("--stop").status();
    }
    let _ = reading.child.kill();
    let _ = reading.child.wait();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_voice_follows_the_script() {
        assert_eq!(language("Hello"), None);
        assert_eq!(language("1. नमस्ते"), Some("hi"));
        assert_eq!(language("আমি"), Some("bn"));
    }

    #[test]
    fn quotes_and_dashes_become_plain() {
        assert_eq!(plain("\u{201C}It\u{2019}s\u{201D} \u{2014} done\u{2026}"), "\"It's\" - done...");
    }
}
