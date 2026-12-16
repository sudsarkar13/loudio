//! The tools a release carries with it: whisper.cpp and FFmpeg, put there by
//! `scripts/build-tools.sh`. A computer with nothing installed then needs only a
//! speech model. The `.dmg` has them; the `.deb` is to follow. Windows has
//! `windows_tools.rs`.

use std::{
    env,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use anyhow::{anyhow, Result};
use tauri::{AppHandle, Manager};

use crate::{
    binaries::resolve_binary_path,
    download::archive::{self, Archive},
    paths::runtime_dir,
};

static FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// Puts Loudio's own tools at the end of its PATH, where every part of it, and
/// OpenAI Whisper, then finds them. What the person installed comes first, so
/// that nothing changes for someone who has these tools already.
pub fn add_to_path(app: &AppHandle) {
    let Some(folder) = app.path().resource_dir().ok().map(|dir| dir.join("tools")) else { return };
    // A build made without them, as while developing, or one for a store.
    if !["whisper-cli", "ffmpeg"].iter().all(|tool| folder.join(tool).is_file()) {
        return;
    }
    let folder = FOLDER.get_or_init(|| folder);
    let path = with_own_last(env::var_os("PATH").map(|path| env::split_paths(&path).collect()).unwrap_or_default(), folder);
    if let Ok(path) = env::join_paths(path) {
        env::set_var("PATH", path);
    }
}

fn with_own_last(mut path: Vec<PathBuf>, own: &Path) -> Vec<PathBuf> {
    // An app opened from the Dock is not told where Homebrew keeps its programs.
    let homebrew = ["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from);
    let known = if cfg!(target_os = "macos") { &homebrew[..] } else { &[] };
    for folder in known.iter().chain([&own.to_path_buf()]) {
        if !path.contains(folder) {
            path.push(folder.clone());
        }
    }
    path
}

/// Whether this build carries its tools.
pub fn are_here() -> bool {
    FOLDER.get().is_some()
}

/// Whether `bin` is Loudio's own copy, which is updated with Loudio only.
pub fn is_own(bin: &str) -> bool {
    FOLDER.get().is_some_and(|folder| resolve_binary_path(bin).is_some_and(|path| path.starts_with(folder)))
}

/// Python 3.12.16 that needs no installing, for OpenAI Whisper only. The sizes
/// and digests are the ones GitHub publishes.
fn python() -> Option<Archive> {
    macro_rules! file {
        ($system:literal) => {
            concat!(
                "https://github.com/astral-sh/python-build-standalone/releases/download/20261215/cpython-3.12.16%2B20261215-",
                $system,
                "-install_only_stripped.tar.gz"
            )
        };
    }
    let (url, bytes, sha256) = if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        (
            file!("aarch64-apple-darwin"),
            22_754_654,
            "608715a9847420a9928bdf8d2fb8138b85fdd688880a5f957c25513160597255",
        )
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        (
            file!("x86_64-apple-darwin"),
            22_298_272,
            "c6383b7e07bfda82bde259e716b1a66b57e794601bc883c4a60a14d5685fa995",
        )
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        (
            file!("x86_64-unknown-linux-gnu"),
            31_010_528,
            "482ab7e324d42b0701f9ae88a8a86e9591b84a9a89d69e91d760796474609aad",
        )
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        (
            file!("aarch64-unknown-linux-gnu"),
            27_197_460,
            "377068f63325422b75679c9c1b3f9a73d5630ea545b289cfe4bc6b969dfd1c20",
        )
    } else {
        return None;
    };
    Some(Archive { url, bytes, sha256 })
}

/// Loudio's own Python, downloaded where it is missing: for a computer that has
/// none, or one that cannot make an environment of its own.
pub async fn ensure_python(app: &AppHandle, report: impl FnMut(String, Option<u8>)) -> Result<PathBuf> {
    let folder = runtime_dir(app)?.join("python");
    let program = folder.join("bin").join("python3");
    if !program.is_file() {
        let archive = python().ok_or_else(|| anyhow!("There is no Python download for this processor."))?;
        archive::install(&archive, "Python", &folder, &["--strip-components", "1"], report).await?;
    }
    Ok(program)
}

/// Whether `bin` is the stand-in that a new Mac has for a developer's tool.
/// Starting it does not run it: macOS opens a window that offers to install
/// Apple's developer tools.
pub fn only_offers_developer_tools(bin: &str) -> bool {
    cfg!(target_os = "macos")
        && resolve_binary_path(bin).is_some_and(|path| path.starts_with("/usr/bin"))
        && !["/Library/Developer/CommandLineTools", "/Applications/Xcode.app", "/var/db/xcode_select_link"]
            .iter()
            .any(|sign| Path::new(sign).exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_person_installed_is_found_before_loudios_own() {
        let own = Path::new("/Applications/Loudio.app/Contents/Resources/tools");
        let path = with_own_last(vec!["/usr/bin".into(), "/bin".into()], own);
        assert_eq!(path.last().unwrap(), own);
        assert_eq!(path.contains(&"/opt/homebrew/bin".into()), cfg!(target_os = "macos"));
        // Asked twice, it is there once.
        assert_eq!(with_own_last(path.clone(), own), path);
    }

    #[test]
    fn there_is_a_python_for_every_system_a_release_is_made_for() {
        assert!(python().is_some_and(|python| python.sha256.len() == 64));
    }
}
