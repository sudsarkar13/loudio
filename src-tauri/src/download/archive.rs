//! A tool its authors publish as an archive: downloaded, checked against the
//! digest they publish, and unpacked into a folder of Loudio's own.

use std::{
    path::{Path, PathBuf},
    process::Stdio,
};

use anyhow::{anyhow, Context, Result};

use super::DownloadEvent;
use crate::process::quiet_command;

pub struct Archive {
    pub url: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
}

/// One at a time: two would replace the same folder under each other.
static INSTALLING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub fn is_busy() -> bool {
    INSTALLING.try_lock().is_err()
}

/// Puts what `archive` holds into `folder`, replacing an earlier copy only once
/// the new one is whole. `pick` is what `tar` is told besides: which files, and
/// how many folders to leave out.
pub async fn install(
    archive: &Archive,
    what: &str,
    folder: &Path,
    pick: &[&str],
    mut report: impl FnMut(String, Option<u8>),
) -> Result<()> {
    let _installing = INSTALLING.lock().await;
    let parent = folder.parent().ok_or_else(|| anyhow!("{what} has no folder to go to."))?;
    std::fs::create_dir_all(parent)?;
    let file = archive.url.rsplit('/').next().unwrap_or(what);
    let part = parent.join(format!("{file}.part"));
    // The download and what it unpacks to.
    crate::disk::ensure_room_for(&part, archive.bytes * 5, what)?;

    let mut reported = None;
    super::download_resumable(archive.url, &part, Some(archive.bytes), |event| match event {
        DownloadEvent::Progress { received, .. } => {
            let percent = (received * 100 / archive.bytes).min(99) as u8;
            if reported != Some(percent) {
                reported = Some(percent);
                report(
                    format!("{} of {} MB", received / 1_000_000, archive.bytes / 1_000_000),
                    Some(percent),
                );
            }
        }
        DownloadEvent::Retrying { wait_secs } => {
            report(format!("Connection lost. Resuming in {wait_secs} s…"), reported);
        }
    })
    .await?;

    if crate::notes::speakers::sha256_of(&part)? != archive.sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(anyhow!("{what} did not download correctly. Try again."));
    }

    report("Unpacking…".into(), reported);
    let fresh = folder.with_extension("new");
    if fresh.exists() {
        std::fs::remove_dir_all(&fresh)?;
    }
    std::fs::create_dir_all(&fresh)?;
    // By its name and not its whole path: Windows' tar finds no path with
    // letters of another alphabet, as a person's name in their own may have.
    let unpacked = quiet_command(tar())
        .arg("-xf")
        .arg(format!("../{file}.part"))
        .args(pick)
        .current_dir(&fresh)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .is_ok_and(|status| status.success());
    let _ = std::fs::remove_file(&part);
    if !unpacked {
        let _ = std::fs::remove_dir_all(&fresh);
        return Err(anyhow!("Could not unpack {what}."));
    }

    replace(&fresh, folder).await.with_context(|| {
        format!("Could not put {what} in its place. If something is using it, close that and try again")
    })
}

/// Windows' own tar, or the one of the system elsewhere.
fn tar() -> PathBuf {
    #[cfg(windows)]
    return crate::windows_tools::system_tar();
    #[cfg(not(windows))]
    PathBuf::from("tar")
}

/// Moves `fresh` to `folder`, and what was there out of the way first: deleting
/// it in place would leave half of it where a file is in use.
async fn replace(fresh: &Path, folder: &Path) -> std::io::Result<()> {
    let old = folder.with_extension("old");
    let _ = std::fs::remove_dir_all(&old);
    if folder.exists() {
        rename(folder, &old).await?;
    }
    if let Err(error) = rename(fresh, folder).await {
        let _ = std::fs::rename(&old, folder);
        return Err(error);
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

/// An antivirus program often still reads files that were just written, and
/// Windows refuses to move them until it is done.
async fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut tries = 0;
    loop {
        let moved = std::fs::rename(from, to);
        tries += 1;
        if moved.is_ok() || tries == 20 {
            return moved;
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_new_copy_takes_the_place_of_an_earlier_one() {
        let dir = std::env::temp_dir().join(format!("loudio-archive-{}", std::process::id()));
        let (fresh, folder) = (dir.join("tool.new"), dir.join("tool"));
        for (path, file) in [(&fresh, "new"), (&folder, "old")] {
            std::fs::create_dir_all(path).unwrap();
            std::fs::write(path.join(file), "").unwrap();
        }
        replace(&fresh, &folder).await.unwrap();
        assert!(folder.join("new").exists() && !folder.join("old").exists());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
