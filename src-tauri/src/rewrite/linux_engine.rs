//! The rewrite engine on Linux. Few distributions package llama.cpp, so Loudio
//! downloads the build its authors publish: the Vulkan one, which uses the
//! graphics card where it can and the processor otherwise.

use std::{path::PathBuf, process::Stdio};

use anyhow::{anyhow, Context, Result};
use tauri::AppHandle;
use tokio::process::Command;

use super::{emit, Progress};
use crate::paths::runtime_dir;

const RELEASES: &str = "https://github.com/ggml-org/llama.cpp/releases/download";
/// The llama.cpp release used. The sizes and digests below are the ones GitHub
/// publishes for its files.
const BUILD: &str = "b13132";

struct Archive {
    name: &'static str,
    bytes: u64,
    sha256: &'static str,
}

fn archive() -> Option<Archive> {
    if cfg!(target_arch = "x86_64") {
        Some(Archive {
            name: "llama-b13132-bin-ubuntu-vulkan-x64.tar.gz",
            bytes: 36_699_547,
            sha256: "96e875d4870a1d0607132b4447a19ef01ea1551f51c25515e97ff4fbf6ad5b2f",
        })
    } else if cfg!(target_arch = "aarch64") {
        Some(Archive {
            name: "llama-b13132-bin-ubuntu-vulkan-arm64.tar.gz",
            bytes: 29_453_160,
            sha256: "000aa90ee03c28ccdbec8056675185f18f23177b9e172e24b3e3ec3ae66b6758",
        })
    } else {
        None
    }
}

/// The size of the download, or `None` where there is no build for this
/// processor.
pub fn download_bytes() -> Option<u64> {
    archive().map(|archive| archive.bytes)
}

fn dir(app: &AppHandle) -> Result<PathBuf> {
    Ok(runtime_dir(app)?.join("llama"))
}

/// Where the downloaded `llama-server` is, whether or not it is there yet.
pub fn binary(app: &AppHandle) -> Result<PathBuf> {
    Ok(dir(app)?.join(format!("llama-{BUILD}")).join("llama-server"))
}

fn report(app: &AppHandle, message: String, percent: Option<u8>) {
    emit(app, Progress { part: "engine", message, percent, done: false, error: false });
}

/// Downloads the build, checks it and unpacks it, replacing any earlier copy.
pub async fn install(app: &AppHandle) -> Result<()> {
    let archive = archive()
        .ok_or_else(|| anyhow!("There is no llama.cpp download for this processor."))?;
    let folder = dir(app)?;
    std::fs::create_dir_all(&folder)?;
    let part = folder.join(format!("{}.part", archive.name));
    // The download and what it unpacks to.
    crate::disk::ensure_room_for(&part, archive.bytes * 5, "the rewrite engine")?;

    let url = format!("{RELEASES}/{BUILD}/{}", archive.name);
    let mut reported = None;
    crate::download::download_resumable(&url, &part, Some(archive.bytes), |event| match event {
        crate::download::DownloadEvent::Progress { received, .. } => {
            let percent = (received * 100 / archive.bytes).min(99) as u8;
            if reported != Some(percent) {
                reported = Some(percent);
                let message =
                    format!("{} of {} MB", received / 1_000_000, archive.bytes / 1_000_000);
                report(app, message, Some(percent));
            }
        }
        crate::download::DownloadEvent::Retrying { wait_secs } => {
            report(app, format!("Connection lost. Resuming in {wait_secs} s…"), None);
        }
    })
    .await?;

    if crate::notes::speakers::sha256_of(&part)? != archive.sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(anyhow!("The rewrite engine did not download correctly. Try again."));
    }

    report(app, "Unpacking…".into(), None);
    let unpacked = folder.join(format!("llama-{BUILD}"));
    if unpacked.exists() {
        std::fs::remove_dir_all(&unpacked)?;
    }
    let status = Command::new("tar")
        .arg("-xzf")
        .arg(&part)
        .arg("-C")
        .arg(&folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .context("Could not unpack the download")?;
    let _ = std::fs::remove_file(&part);
    if !status.success() {
        return Err(anyhow!("Could not unpack the rewrite engine."));
    }
    Ok(())
}
