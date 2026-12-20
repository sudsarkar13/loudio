//! Downloads large files so that a dropped or changed network costs a pause,
//! not the download.
//!
//! Bytes land in a `.part` file. Each attempt resumes from its end, so a
//! failed attempt, a network change or quitting Loudio loses nothing already
//! received. On Linux and Windows a large file also arrives over several
//! connections at once ([`split`]), and can be paused ([`pause`]).

use std::{
    path::Path,
    process::Stdio,
    sync::Mutex,
    time::Duration,
};

use anyhow::{anyhow, Context, Result};
use tokio::io::AsyncReadExt;

use crate::process::quiet_command;

#[cfg(desktop)]
pub mod archive;
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub mod pause;
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub mod split;

/// Attempts in a row that receive nothing before giving up for now. Any
/// progress resets the count, so a slow but working network never runs out.
const MAX_FRUITLESS_ATTEMPTS: u32 = 8;
/// A connection with no data for this long is treated as dead. After a network
/// change a connection often hangs rather than failing.
const STALL_SECONDS: &str = "20";
/// curl's exit code when the server will not resume a partial download.
const CURL_CANNOT_RESUME: i32 = 33;

pub enum DownloadEvent {
    Progress { received: u64, total: Option<u64> },
    /// The connection failed; the next attempt starts in `wait_secs` and
    /// resumes where this one stopped.
    Retrying { wait_secs: u64 },
}

/// Download processes still running, so quitting Loudio can stop them: left
/// running, one would keep writing the `.part` file that the next start
/// resumes into.
static RUNNING: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// Whether a download is running, or waiting to try again.
pub fn any_running() -> bool {
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    if !pause::running().is_empty() {
        return true;
    }
    RUNNING.lock().is_ok_and(|running| !running.is_empty())
}

/// A running download process, on the list until this is dropped.
struct Tracked(Option<u32>);

impl Tracked {
    fn new(pid: Option<u32>) -> Self {
        if let (Some(pid), Ok(mut running)) = (pid, RUNNING.lock()) {
            running.push(pid);
        }
        Self(pid)
    }
}

impl Drop for Tracked {
    fn drop(&mut self) {
        if let (Some(pid), Ok(mut running)) = (self.0, RUNNING.lock()) {
            running.retain(|&other| other != pid);
        }
    }
}

pub fn stop_all() {
    let Ok(pids) = RUNNING.lock() else {
        return;
    };
    for &pid in pids.iter() {
        #[cfg(unix)]
        // SAFETY: plain signal to a child process this app started.
        unsafe {
            libc::kill(pid as i32, libc::SIGTERM);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new("taskkill")
                .args(["/F", "/PID", &pid.to_string()])
                .creation_flags(crate::process::NO_WINDOW)
                .output();
        }
    }
}

fn size_of(path: &Path) -> u64 {
    std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0)
}

/// The wait before attempt number `failures + 1`: 1, 2, 4, 8, then 16 seconds.
fn backoff_secs(failures: u32) -> u64 {
    1u64 << failures.saturating_sub(1).min(4)
}

/// Downloads `url` into `part_path`, resuming after any failure, until the
/// file is complete or attempts stop making progress.
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub async fn download_resumable(
    url: &str,
    part_path: &Path,
    expected_len: Option<u64>,
    on_event: impl FnMut(DownloadEvent),
) -> Result<()> {
    one_connection(url, part_path, expected_len, on_event).await
}

/// Downloads `url` into `part_path`, resuming after any failure, until the
/// file is complete, attempts stop making progress, or it is paused.
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub async fn download_resumable(
    url: &str,
    part_path: &Path,
    expected_len: Option<u64>,
    mut on_event: impl FnMut(DownloadEvent),
) -> Result<()> {
    let transfer = pause::Transfer::start(split::received(part_path), expected_len)?;
    let mut report = |event: DownloadEvent| {
        if let DownloadEvent::Progress { received, .. } = &event {
            transfer.received(*received);
        }
        on_event(event);
    };
    let download = async {
        match expected_len {
            Some(total) if split::possible(url, part_path, total).await => {
                split::download(url, part_path, total, split::PIECE, &mut report).await
            }
            _ => one_connection(url, part_path, expected_len, &mut report).await,
        }
    };
    tokio::select! {
        result = download => {
            if result.is_ok() {
                split::remove_pieces(part_path);
            }
            result
        }
        _ = transfer.paused() => Err(pause::Paused.into()),
    }
}

/// Whether a download ended because it was paused, rather than failing.
pub fn was_paused(error: &anyhow::Error) -> bool {
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    return error.downcast_ref::<pause::Paused>().is_some();
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = error;
        false
    }
}

async fn one_connection(
    url: &str,
    part_path: &Path,
    expected_len: Option<u64>,
    mut on_event: impl FnMut(DownloadEvent),
) -> Result<()> {
    let mut fruitless = 0u32;
    loop {
        let before = size_of(part_path);
        match expected_len {
            Some(expected) if before == expected => return Ok(()),
            // Longer than the real file: not something resuming can repair.
            Some(expected) if before > expected => {
                let _ = std::fs::remove_file(part_path);
            }
            _ => {}
        }

        let error = match attempt(url, part_path, expected_len, &mut on_event).await {
            Ok(()) => return Ok(()),
            Err(error) => error,
        };

        if error.downcast_ref::<CannotResume>().is_some() {
            // The server ignores ranges, so the only way on is from the start.
            let _ = std::fs::remove_file(part_path);
            continue;
        }

        if size_of(part_path) > before {
            fruitless = 0;
        } else {
            fruitless += 1;
        }
        if fruitless >= MAX_FRUITLESS_ATTEMPTS {
            return Err(error.context(
                "The download stopped making progress. What arrived is kept, and it continues from there next time",
            ));
        }

        let wait_secs = backoff_secs(fruitless.max(1));
        on_event(DownloadEvent::Retrying { wait_secs });
        tokio::time::sleep(Duration::from_secs(wait_secs)).await;
    }
}

#[derive(Debug)]
struct CannotResume;

impl std::fmt::Display for CannotResume {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the server cannot resume this download")
    }
}

impl std::error::Error for CannotResume {}

async fn attempt(
    url: &str,
    part_path: &Path,
    expected_len: Option<u64>,
    on_event: &mut impl FnMut(DownloadEvent),
) -> Result<()> {
    let mut child = quiet_command("curl")
        .args([
            // -f: an HTTP error is a failure, never saved as the file.
            "-fsSL",
            // Continue from the end of the partial file.
            "-C",
            "-",
            "--connect-timeout",
            "15",
            // Less than one byte a second for this long ends the attempt.
            "--speed-limit",
            "1",
            "--speed-time",
            STALL_SECONDS,
            "-o",
        ])
        .arg(part_path)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .context("Could not start curl")?;

    let tracked = Tracked::new(child.id());

    let mut stderr = child.stderr.take();
    let mut ticker = tokio::time::interval(Duration::from_millis(400));
    let status = loop {
        tokio::select! {
            status = child.wait() => break status,
            _ = ticker.tick() => on_event(DownloadEvent::Progress {
                received: size_of(part_path),
                total: expected_len,
            }),
        }
    };

    drop(tracked);

    let status = status.context("curl did not finish")?;
    on_event(DownloadEvent::Progress {
        received: size_of(part_path),
        total: expected_len,
    });
    if status.success() {
        return Ok(());
    }
    if status.code() == Some(CURL_CANNOT_RESUME) {
        return Err(CannotResume.into());
    }

    let mut message = String::new();
    if let Some(stderr) = stderr.as_mut() {
        let _ = stderr.read_to_string(&mut message).await;
    }
    Err(anyhow!(
        "The download was interrupted ({}): {}",
        status,
        message.trim()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_grow_and_level_off() {
        let waits: Vec<u64> = (1..=7).map(backoff_secs).collect();
        assert_eq!(waits, vec![1, 2, 4, 8, 16, 16, 16]);
    }
}
