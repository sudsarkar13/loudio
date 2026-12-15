//! Files in one folder: a project's, or a chat's documents. Every path is
//! checked here, whoever asks, so that nothing outside the folder can be read
//! or changed, by a mistake of the model or otherwise.

use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use anyhow::{anyhow, Context, Result};
use serde::Serialize;

/// Text larger than this is not something to read or correct here.
pub const MOST_BYTES: u64 = 1_000_000;
const MOST_LISTED: usize = 3_000;
/// Made by tools, not by people, and often huge.
const LEFT_OUT: &[&str] = &[
    ".git", "node_modules", "target", ".next", "dist", "build", "out", ".venv", "venv", "__pycache__", ".DS_Store",
    ".idea", ".gradle", "Pods", "DerivedData",
];

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// Inside the folder, with "/" on every system.
    pub path: String,
    pub is_folder: bool,
    pub bytes: u64,
}

/// `path` as a place inside `root`. Refused when it leads out of it, by "..",
/// as a full path, or through a link.
pub fn resolve(root: &Path, path: &str) -> Result<PathBuf> {
    let path = path.trim().replace('\\', "/");
    let given = Path::new(&path);
    let inside = if given.is_absolute() {
        given.strip_prefix(root).map_err(|_| anyhow!("{path} is outside this folder."))?
    } else {
        given
    };
    let mut full = root.to_path_buf();
    let mut first = true;
    for part in inside.components() {
        match part {
            Component::CurDir => continue,
            Component::Normal(name) => {
                if first && name.eq_ignore_ascii_case(".git") {
                    return Err(anyhow!("Git keeps its own files there. Loudio does not touch them."));
                }
                first = false;
                full.push(name);
            }
            _ => return Err(anyhow!("{path} is outside this folder.")),
        }
    }
    if first {
        return Err(anyhow!("Give the name of a file in this folder."));
    }
    // A link in the folder may lead anywhere.
    let real_root = root.canonicalize().with_context(|| format!("{} is not there any more", root.display()))?;
    let there = full.ancestors().find(|place| place.symlink_metadata().is_ok()).unwrap_or(root);
    let real = there.canonicalize().map_err(|_| anyhow!("{path} is a link to something that is not there."))?;
    if !real.starts_with(&real_root) {
        return Err(anyhow!("{path} is a link that leads outside this folder."));
    }
    Ok(full)
}

/// Everything in the folder a person would work on, folders before files.
pub fn list(root: &Path) -> Result<Vec<Entry>> {
    let mut found = Vec::new();
    let mut waiting = vec![(root.to_path_buf(), String::new())];
    while let Some((folder, inside)) = waiting.pop() {
        let Ok(entries) = fs::read_dir(&folder) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            // A link's own kind, so that one to a folder is not followed.
            let Ok(kind) = entry.file_type() else { continue };
            if LEFT_OUT.contains(&name.as_str()) || kind.is_symlink() {
                continue;
            }
            let path = if inside.is_empty() { name } else { format!("{inside}/{name}") };
            if kind.is_dir() {
                waiting.push((entry.path(), path.clone()));
            }
            let bytes = if kind.is_dir() { 0 } else { entry.metadata().map_or(0, |data| data.len()) };
            found.push(Entry { path, is_folder: kind.is_dir(), bytes });
            if found.len() >= MOST_LISTED {
                waiting.clear();
                break;
            }
        }
    }
    found.sort_by_cached_key(|entry| in_order(&entry.path, entry.is_folder));
    Ok(found)
}

/// Folders before files, at every depth, each by name.
fn in_order(path: &str, is_folder: bool) -> Vec<(bool, String)> {
    let parts: Vec<&str> = path.split('/').collect();
    let last = parts.len() - 1;
    parts.iter().enumerate().map(|(at, part)| (at == last && !is_folder, part.to_lowercase())).collect()
}

pub fn read(root: &Path, path: &str) -> Result<String> {
    let full = resolve(root, path)?;
    let data = fs::metadata(&full).map_err(|_| anyhow!("There is no {path} in this folder."))?;
    if data.is_dir() {
        return Err(anyhow!("{path} is a folder."));
    }
    if data.len() > MOST_BYTES {
        return Err(anyhow!("{path} is too large to open here."));
    }
    let bytes = fs::read(&full)?;
    if bytes.contains(&0) {
        return Err(anyhow!("{path} is not a text file."));
    }
    String::from_utf8(bytes).map_err(|_| anyhow!("{path} is not a text file."))
}

/// The file's text, or `None` when there is no such file yet.
pub fn read_if_there(root: &Path, path: &str) -> Result<Option<String>> {
    if resolve(root, path)?.exists() {
        read(root, path).map(Some)
    } else {
        Ok(None)
    }
}

pub fn write(root: &Path, path: &str, text: &str) -> Result<()> {
    if text.len() as u64 > MOST_BYTES {
        return Err(anyhow!("That is too much text for one file."));
    }
    let full = resolve(root, path)?;
    if full.is_dir() {
        return Err(anyhow!("{path} is a folder."));
    }
    if let Some(folder) = full.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(&full, text).with_context(|| format!("Could not write {path}"))
}

fn free(root: &Path, path: &str) -> Result<PathBuf> {
    let full = resolve(root, path)?;
    if full.symlink_metadata().is_ok() {
        return Err(anyhow!("There is already something called {path}."));
    }
    Ok(full)
}

pub fn create(root: &Path, path: &str, is_folder: bool) -> Result<()> {
    let full = free(root, path)?;
    if is_folder {
        return Ok(fs::create_dir_all(full)?);
    }
    if let Some(folder) = full.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::File::create_new(full)?;
    Ok(())
}

pub fn rename(root: &Path, from: &str, to: &str) -> Result<()> {
    let old = resolve(root, from)?;
    // Only the capitals changed: the same file on most Macs.
    let new = if from.eq_ignore_ascii_case(to) { resolve(root, to)? } else { free(root, to)? };
    if new.starts_with(&old) && new != old {
        return Err(anyhow!("A folder cannot go inside itself."));
    }
    if let Some(folder) = new.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::rename(old, new).with_context(|| format!("Could not rename {from}"))
}

/// `name` if it is free in `folder`, else "name 2" and so on.
fn free_name(folder: &Path, name: &str) -> String {
    let (stem, extension) = match name.rfind('.') {
        Some(at) if at > 0 => name.split_at(at),
        _ => (name, ""),
    };
    (1..)
        .map(|n| if n == 1 { name.to_string() } else { format!("{stem} {n}{extension}") })
        .find(|name| folder.join(name).symlink_metadata().is_err())
        .unwrap_or_else(|| name.to_string())
}

/// Returns the copy's path in the folder.
pub fn copy(root: &Path, path: &str) -> Result<String> {
    let full = resolve(root, path)?;
    if !full.is_file() {
        return Err(anyhow!("Only a file can be copied here."));
    }
    let folder = full.parent().unwrap_or(root);
    let name = free_name(folder, &full.file_name().unwrap_or_default().to_string_lossy());
    fs::copy(&full, folder.join(&name))?;
    Ok(match path.trim_start_matches("./").rsplit_once('/') {
        Some((inside, _)) => format!("{inside}/{name}"),
        None => name,
    })
}

/// Copies files from elsewhere into `folder` of the project. Nothing that is
/// there is replaced. Returns how many.
pub fn bring_in(root: &Path, folder: &str, from: &[String]) -> Result<usize> {
    let into = if folder.trim().is_empty() { root.to_path_buf() } else { resolve(root, folder)? };
    let mut count = 0;
    for path in from.iter().map(Path::new).filter(|path| path.is_file()) {
        let Some(name) = path.file_name() else { continue };
        fs::copy(path, into.join(free_name(&into, &name.to_string_lossy())))
            .with_context(|| format!("Could not copy {}", path.display()))?;
        count += 1;
    }
    Ok(count)
}

/// Into the system's Bin, never gone for good.
pub fn bin(root: &Path, path: &str) -> Result<()> {
    let full = resolve(root, path)?;
    if full.symlink_metadata().is_err() {
        return Err(anyhow!("There is no {path} in this folder."));
    }
    #[cfg(windows)]
    let moved = crate::windows_tools::recycle(&full);
    #[cfg(not(windows))]
    let moved = if cfg!(target_os = "macos") {
        std::process::Command::new("/usr/bin/trash").arg(&full).output().map(|output| output.status.success())
    } else if cfg!(target_os = "linux") {
        std::process::Command::new("gio").args(["trash", "--"]).arg(&full).output().map(|output| output.status.success())
    } else {
        return Err(anyhow!("This system has no Bin."));
    };
    match moved {
        Ok(true) if full.symlink_metadata().is_err() => Ok(()),
        _ => Err(anyhow!("It could not be moved to the Bin, so it was left where it is.")),
    }
}

/// Lines with `text` in them, as "path:line: text".
pub fn search(root: &Path, text: &str, most: usize) -> Result<Vec<String>> {
    let wanted = text.trim().to_lowercase();
    if wanted.is_empty() {
        return Err(anyhow!("Give some text to look for."));
    }
    let mut found = Vec::new();
    for entry in list(root)?.into_iter().filter(|entry| !entry.is_folder && entry.bytes <= MOST_BYTES) {
        let Ok(content) = read(root, &entry.path) else { continue };
        for (index, line) in content.lines().enumerate().filter(|(_, line)| line.to_lowercase().contains(&wanted)) {
            let line: String = line.trim().chars().take(200).collect();
            found.push(format!("{}:{}: {line}", entry.path, index + 1));
            if found.len() >= most {
                return Ok(found);
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("loudio-files-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(path.join("project/src")).unwrap();
            fs::write(path.join("secret.txt"), "outside").unwrap();
            fs::write(path.join("project/src/cart.js"), "const price = 1;\n").unwrap();
            Self(path)
        }
        fn root(&self) -> PathBuf {
            self.0.join("project")
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn nothing_outside_the_folder_can_be_reached() {
        let folder = Folder::new();
        let root = folder.root();
        let outside = folder.0.join("secret.txt").to_string_lossy().to_string();
        for path in ["../secret.txt", "src/../../secret.txt", "..\\secret.txt", "/etc/hosts", outside.as_str(), "", ".", ".git/config", ".GIT/x"] {
            assert!(read(&root, path).is_err(), "{path}");
            assert!(write(&root, path, "x").is_err(), "{path}");
            assert!(create(&root, path, true).is_err(), "{path}");
            assert!(rename(&root, "src/cart.js", path).is_err(), "{path}");
            assert!(bin(&root, path).is_err(), "{path}");
        }
        assert_eq!(fs::read_to_string(folder.0.join("secret.txt")).unwrap(), "outside");
        // Inside, as a model may write it.
        let full = root.join("src/cart.js").to_string_lossy().to_string();
        for path in ["src/cart.js", "./src/cart.js", full.as_str()] {
            assert!(read(&root, path).is_ok(), "{path}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_does_not_lead_out() {
        let folder = Folder::new();
        let root = folder.root();
        std::os::unix::fs::symlink(&folder.0, root.join("up")).unwrap();
        std::os::unix::fs::symlink(folder.0.join("gone.txt"), root.join("dangling")).unwrap();
        assert!(read(&root, "up/secret.txt").is_err());
        assert!(write(&root, "up/new.txt", "x").is_err());
        assert!(write(&root, "dangling", "x").is_err());
        assert!(!folder.0.join("new.txt").exists() && !folder.0.join("gone.txt").exists());
        assert!(list(&root).unwrap().iter().all(|entry| !entry.path.starts_with("up")));
    }

    #[test]
    fn files_are_made_renamed_copied_and_never_replaced() {
        let folder = Folder::new();
        let root = folder.root();
        create(&root, "pages/about.html", false).unwrap();
        assert!(create(&root, "pages/about.html", false).is_err());
        assert!(rename(&root, "pages/about.html", "src/cart.js").is_err());
        assert!(rename(&root, "src", "src/inner").is_err());
        rename(&root, "pages/about.html", "pages/story.html").unwrap();
        assert_eq!(copy(&root, "src/cart.js").unwrap(), "src/cart 2.js");
        assert_eq!(copy(&root, "src/cart.js").unwrap(), "src/cart 3.js");
        let from = [folder.0.join("secret.txt").to_string_lossy().to_string(), "/not/there".to_string()];
        assert_eq!(bring_in(&root, "", &from).unwrap(), 1);
        assert_eq!(bring_in(&root, "pages", &from).unwrap(), 1);
        let paths: Vec<String> = list(&root).unwrap().into_iter().map(|entry| entry.path).collect();
        assert_eq!(
            paths,
            ["pages", "pages/secret.txt", "pages/story.html", "src", "src/cart 2.js", "src/cart 3.js", "src/cart.js", "secret.txt"]
        );
    }

    #[test]
    fn only_text_is_read_and_tools_folders_are_left_out() {
        let folder = Folder::new();
        let root = folder.root();
        fs::write(root.join("logo.png"), [137u8, 80, 0, 1]).unwrap();
        fs::create_dir_all(root.join("node_modules/x")).unwrap();
        fs::write(root.join("node_modules/x/price.js"), "price").unwrap();
        assert!(read(&root, "logo.png").is_err());
        assert_eq!(search(&root, "PRICE", 10).unwrap(), ["src/cart.js:1: const price = 1;"]);
        assert_eq!(read_if_there(&root, "new.txt").unwrap(), None);
    }
}
