//! Reads an answer aloud on Linux, with the desktop's own speech service. The
//! other systems' web pages can speak by themselves.

use std::{
    process::{Child, Command},
    sync::Mutex,
    time::Duration,
};

use anyhow::{anyhow, Result};

/// About fifteen minutes of speech.
const MOST: usize = 12_000;
const LOOKS_EVERY: Duration = Duration::from_millis(150);

static READING: Mutex<Option<Child>> = Mutex::new(None);

/// The voice for the script a text is written in; the desktop's own otherwise.
fn language(text: &str) -> Option<&'static str> {
    text.chars().find_map(|c| match c {
        '\u{0900}'..='\u{097F}' => Some("hi"),
        '\u{0980}'..='\u{09FF}' => Some("bn"),
        _ => None,
    })
}

/// Reads `text`, and returns when it was read or stopped.
pub async fn read(text: &str) -> Result<()> {
    stop();
    let text: String = text.chars().take(MOST).collect();
    let mut command = Command::new("spd-say");
    command.arg("--wait");
    if let Some(language) = language(&text) {
        command.args(["--language", language]);
    }
    let started = command.arg("--").arg(&text).spawn().map_err(|_| {
        anyhow!("Reading aloud needs the desktop's speech service. Install the package speech-dispatcher.")
    })?;
    let id = started.id();
    *READING.lock().unwrap_or_else(|broken| broken.into_inner()) = Some(started);
    loop {
        tokio::time::sleep(LOOKS_EVERY).await;
        let mut reading = READING.lock().unwrap_or_else(|broken| broken.into_inner());
        match reading.as_mut() {
            Some(child) if child.id() == id => {
                if child.try_wait()?.is_some() {
                    *reading = None;
                    return Ok(());
                }
            }
            // Stopped, or another text took its place.
            _ => return Ok(()),
        }
    }
}

pub fn stop() {
    let Some(mut child) = READING.lock().unwrap_or_else(|broken| broken.into_inner()).take() else {
        return;
    };
    // Ending the command alone would leave the voice talking.
    let _ = Command::new("spd-say").arg("--stop").status();
    let _ = child.kill();
    let _ = child.wait();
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
}
