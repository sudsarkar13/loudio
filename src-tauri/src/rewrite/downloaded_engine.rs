//! The rewrite engine. Loudio downloads the build llama.cpp's authors publish:
//! on Linux and Windows the Vulkan one, which uses the graphics card where it
//! can and the processor otherwise; on macOS the one with Metal.

use std::path::PathBuf;

use anyhow::{anyhow, Result};
use tauri::AppHandle;

use super::{emit, Progress};
use crate::{download::archive::Archive, paths::runtime_dir};

/// The llama.cpp release used. The sizes and digests below are the ones GitHub
/// publishes for its files.
macro_rules! build {
    () => {
        "b13132"
    };
}

macro_rules! file {
    ($name:literal) => {
        concat!("https://github.com/ggml-org/llama.cpp/releases/download/", build!(), "/llama-", build!(), "-bin-", $name)
    };
}

fn archive() -> Option<Archive> {
    let (url, bytes, sha256) = if cfg!(all(windows, target_arch = "x86_64")) {
        (
            file!("win-vulkan-x64.zip"),
            38_756_552,
            "19059082b3e4d7bc300a0283c15238fb0e3050d366195a4d1248df429b3c33fa",
        )
    } else if cfg!(all(windows, target_arch = "aarch64")) {
        (
            file!("win-vulkan-arm64.zip"),
            26_325_548,
            "10c90483f123b7406226da11a4820dce89648ac5c032a294f92209352bd9986d",
        )
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        (
            file!("ubuntu-vulkan-x64.tar.gz"),
            36_699_547,
            "96e875d4870a1d0607132b4447a19ef01ea1551f51c25515e97ff4fbf6ad5b2f",
        )
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        (
            file!("ubuntu-vulkan-arm64.tar.gz"),
            29_453_160,
            "000aa90ee03c28ccdbec8056675185f18f23177b9e172e24b3e3ec3ae66b6758",
        )
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        (
            file!("macos-arm64.tar.gz"),
            17_266_103,
            "32af61fb235f2cced4a291977c425926884e6f2dc59bdd72017fa8285cabe7db",
        )
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        (
            file!("macos-x64.tar.gz"),
            12_840_545,
            "74bfdbd08e8443ed6773c5027c9b2b9b71a5c557da68e95fffae665fa7d7cc34",
        )
    } else {
        return None;
    };
    Some(Archive { url, bytes, sha256 })
}

/// The size of the download, or `None` where there is no build for this
/// processor.
pub fn download_bytes() -> Option<u64> {
    archive().map(|archive| archive.bytes)
}

/// The folder the build in use is kept in, within `runtime/llama`.
pub const FOLDER: &str = concat!("llama-", build!());

fn dir(app: &AppHandle) -> Result<PathBuf> {
    Ok(runtime_dir(app)?.join("llama").join(FOLDER))
}

/// Where the downloaded `llama-server` is, whether or not it is there yet.
pub fn binary(app: &AppHandle) -> Result<PathBuf> {
    Ok(dir(app)?.join(format!("llama-server{}", std::env::consts::EXE_SUFFIX)))
}

/// Downloads the build, checks it and unpacks it, replacing any earlier copy.
pub async fn install(app: &AppHandle) -> Result<()> {
    let archive = archive().ok_or_else(|| anyhow!("There is no llama.cpp download for this processor."))?;
    // The others hold everything in a folder of the same name.
    let pick: &[&str] = if cfg!(windows) { &[] } else { &["--strip-components", "1"] };
    crate::download::archive::install(&archive, "the rewrite engine", &dir(app)?, pick, |message, percent| {
        emit(app, Progress { part: "engine", message, percent, done: false, error: false });
    })
    .await
}
