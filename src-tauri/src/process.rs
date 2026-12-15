use anyhow::{anyhow, Context, Result};
use tauri::{AppHandle, Emitter};
use tokio::process::Command;

use crate::models::{RuntimeBootstrapProgressEvent, TranscriptionProgressEvent};

/// No black window beside Loudio's (`CREATE_NO_WINDOW`).
#[cfg(windows)]
pub const NO_WINDOW: u32 = 0x0800_0000;

/// A program to run behind the scenes: on Windows, without a window of its own.
pub fn quiet_command(bin: impl AsRef<std::ffi::OsStr>) -> Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut command = Command::new(bin);
    // Python would otherwise write in Windows' own character set, and stop at the
    // first letter that set does not have, such as any in Hindi. Whisper's own
    // help text has one.
    #[cfg(windows)]
    command.creation_flags(NO_WINDOW).env("PYTHONUTF8", "1");
    command
}

pub async fn run_command(bin: &str, args: &[String]) -> Result<(String, String)> {
    let output = quiet_command(bin)
        .args(args)
        .output()
        .await
        .with_context(|| format!("Failed to launch command: {bin}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if !output.status.success() {
        return Err(anyhow!(
            "Command failed: {} {}\n{}",
            bin,
            args.join(" "),
            if stderr.trim().is_empty() {
                stdout.clone()
            } else {
                stderr.clone()
            }
        ));
    }

    Ok((stdout, stderr))
}

/// Like [`run_command`], but hands each line of output to `on_line` as it is
/// printed, so a long install can show what it is doing instead of a frozen bar.
///
/// Carriage returns count as line ends too: download bars redraw one line with
/// `\r`, and each redraw is a fresh reading.
pub async fn run_command_streaming(
    bin: &str,
    args: &[String],
    mut on_line: impl FnMut(&str),
) -> Result<(String, String)> {
    use std::process::Stdio;
    use tokio::io::AsyncReadExt;

    let mut child = quiet_command(bin)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("Failed to launch command: {bin}"))?;

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(bool, Vec<u8>)>();
    let mut readers = Vec::new();
    for (is_err, pipe) in [
        (false, child.stdout.take().map(|p| Box::new(p) as Box<dyn tokio::io::AsyncRead + Unpin + Send>)),
        (true, child.stderr.take().map(|p| Box::new(p) as Box<dyn tokio::io::AsyncRead + Unpin + Send>)),
    ] {
        let Some(mut pipe) = pipe else { continue };
        let tx = tx.clone();
        readers.push(tokio::spawn(async move {
            let mut buffer = [0u8; 4096];
            while let Ok(read) = pipe.read(&mut buffer).await {
                if read == 0 || tx.send((is_err, buffer[..read].to_vec())).is_err() {
                    break;
                }
            }
        }));
    }
    drop(tx);

    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let (mut out_line, mut err_line) = (Vec::new(), Vec::new());
    while let Some((is_err, chunk)) = rx.recv().await {
        let (all, line) = if is_err {
            (&mut stderr, &mut err_line)
        } else {
            (&mut stdout, &mut out_line)
        };
        all.extend_from_slice(&chunk);
        for byte in chunk {
            if byte == b'\n' || byte == b'\r' {
                let text = String::from_utf8_lossy(line).trim().to_string();
                if !text.is_empty() {
                    on_line(&text);
                }
                line.clear();
            } else {
                line.push(byte);
            }
        }
    }
    for line in [out_line, err_line] {
        let text = String::from_utf8_lossy(&line).trim().to_string();
        if !text.is_empty() {
            on_line(&text);
        }
    }
    for reader in readers {
        let _ = reader.await;
    }

    let status = child.wait().await.context("Failed to wait for command")?;
    let stdout = String::from_utf8_lossy(&stdout).to_string();
    let stderr = String::from_utf8_lossy(&stderr).to_string();
    if !status.success() {
        return Err(anyhow!(
            "Command failed: {} {}\n{}",
            bin,
            args.join(" "),
            if stderr.trim().is_empty() { stdout.clone() } else { stderr.clone() }
        ));
    }
    Ok((stdout, stderr))
}

pub async fn command_available(bin: &str, args: &[&str]) -> bool {
    quiet_command(bin)
        .args(args)
        .output()
        .await
        .is_ok_and(|o| o.status.success())
}

/// Maps a `MediaRecorder` blob type onto the file extension to store it under.
///
/// The essence is matched on its own: a blob's type carries codec parameters
/// (`audio/webm;codecs=opus`, `audio/mp4;codecs=mp4a.40.2`), and matching the
/// full string meant anything parameterised other than webm fell through to the
/// catch-all and was written as `.webm` regardless of what it actually held.
pub fn mime_type_to_extension(mime_type: Option<&str>) -> &'static str {
    let essence = mime_type
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();

    match essence.as_str() {
        "audio/wav" | "audio/x-wav" | "audio/wave" | "audio/vnd.wave" => "wav",
        "audio/mp4" | "audio/m4a" | "audio/x-m4a" | "audio/aac" => "m4a",
        "audio/ogg" | "application/ogg" => "ogg",
        "audio/mpeg" | "audio/mp3" => "mp3",
        "audio/flac" | "audio/x-flac" => "flac",
        _ => "webm",
    }
}

/// A start-up step. Its `percent` is only a position in the list of steps, so
/// the UI is told it was not measured.
pub fn emit_runtime_bootstrap_progress(
    app: &AppHandle,
    percent: u8,
    message: impl Into<String>,
    done: bool,
) {
    let _ = app.emit(
        "runtime-bootstrap-progress",
        RuntimeBootstrapProgressEvent {
            percent,
            message: message.into(),
            done,
            indeterminate: !done,
        },
    );
}

/// Measured start-up progress, such as bytes of a download.
pub fn emit_runtime_bootstrap_measured(app: &AppHandle, percent: u8, message: impl Into<String>) {
    let _ = app.emit(
        "runtime-bootstrap-progress",
        RuntimeBootstrapProgressEvent {
            percent: percent.min(99),
            message: message.into(),
            done: false,
            indeterminate: false,
        },
    );
}

pub fn emit_transcription_progress(
    app: &AppHandle,
    partial_text: Option<String>,
    status: impl Into<String>,
    done: bool,
    error: bool,
) {
    let _ = app.emit(
        "transcription-progress",
        TranscriptionProgressEvent {
            partial_text,
            status: status.into(),
            done,
            error,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::mime_type_to_extension;

    /// The Linux capture path always reports `audio/wav`, so this mapping is
    /// what keeps recordings on that platform from being filed as `.webm`.
    #[test]
    fn maps_linux_audiocontext_wav() {
        assert_eq!(mime_type_to_extension(Some("audio/wav")), "wav");
        assert_eq!(mime_type_to_extension(Some("audio/x-wav")), "wav");
    }

    #[test]
    fn maps_webm_with_codec_parameters() {
        assert_eq!(mime_type_to_extension(Some("audio/webm")), "webm");
        assert_eq!(
            mime_type_to_extension(Some("audio/webm;codecs=opus")),
            "webm"
        );
    }

    /// The regression this function was changed for: matching the full MIME
    /// string sent every parameterised type that was not webm to the catch-all,
    /// so an MP4 capture was written to a `.webm` file it could not be read from.
    #[test]
    fn parameterised_types_are_not_misfiled_as_webm() {
        assert_eq!(
            mime_type_to_extension(Some("audio/mp4;codecs=mp4a.40.2")),
            "m4a"
        );
        assert_eq!(mime_type_to_extension(Some("audio/wav;codecs=1")), "wav");
        assert_eq!(
            mime_type_to_extension(Some("audio/ogg; codecs=opus")),
            "ogg"
        );
    }

    #[test]
    fn ignores_case_and_surrounding_space() {
        assert_eq!(mime_type_to_extension(Some("AUDIO/WAV")), "wav");
        assert_eq!(mime_type_to_extension(Some("  audio/mpeg  ")), "mp3");
    }

    /// webm remains the fallback: it is what MediaRecorder produces by default,
    /// and ffmpeg sniffs the real container regardless of the extension.
    #[test]
    fn falls_back_to_webm_when_unknown_or_absent() {
        assert_eq!(mime_type_to_extension(None), "webm");
        assert_eq!(mime_type_to_extension(Some("")), "webm");
        assert_eq!(mime_type_to_extension(Some("application/octet-stream")), "webm");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn streamed_output_arrives_line_by_line_including_redraws() {
        let mut lines = Vec::new();
        let (stdout, _) = super::run_command_streaming(
            "sh",
            &["-c".into(), "echo one; printf '10%%\\r55%%\\n'; echo warn >&2; printf tail".into()],
            |line| lines.push(line.to_string()),
        )
        .await
        .unwrap();
        lines.sort();
        assert_eq!(lines, vec!["10%", "55%", "one", "tail", "warn"]);
        assert!(stdout.contains("one"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_failing_streamed_command_is_an_error() {
        let result = super::run_command_streaming("sh", &["-c".into(), "echo nope >&2; exit 3".into()], |_| {}).await;
        assert!(format!("{:#}", result.unwrap_err()).contains("nope"));
    }
}
