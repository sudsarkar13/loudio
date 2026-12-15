//! The folders the person lets Loudio work in.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::paths::app_data_dir;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub path: String,
}

fn list_path(app: &AppHandle) -> Result<PathBuf> {
    Ok(app_data_dir(app)?.join("projects.json"))
}

/// A folder as a person writes it. `canonicalize` gives `\\?\C:\…` on Windows;
/// `cmd` refuses that and works in the Windows folder instead.
fn plain_folder(path: &str) -> &str {
    path.strip_prefix(r"\\?\").filter(|plain| plain.as_bytes().get(1) == Some(&b':')).unwrap_or(path)
}

pub fn list(app: &AppHandle) -> Result<Vec<Project>> {
    match fs::read(list_path(app)?) {
        Ok(bytes) => {
            let mut projects: Vec<Project> = serde_json::from_slice(&bytes)?;
            for project in &mut projects {
                project.path = plain_folder(&project.path).to_string();
            }
            Ok(projects)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.into()),
    }
}

fn save(app: &AppHandle, projects: &[Project]) -> Result<()> {
    let path = list_path(app)?;
    let partial = path.with_extension("json.part");
    fs::write(&partial, serde_json::to_vec_pretty(projects)?)?;
    Ok(fs::rename(partial, path)?)
}

pub fn get(app: &AppHandle, id: &str) -> Result<Project> {
    list(app)?.into_iter().find(|project| project.id == id).ok_or_else(|| anyhow!("This project is not on the list any more."))
}

/// Why a folder is too much to hand over, if it is. `kept` is Loudio's own.
fn too_wide(folder: &Path, home: Option<&Path>, kept: &Path) -> Option<&'static str> {
    if folder.parent().is_none() || home.is_some_and(|home| home.starts_with(folder)) {
        return Some("That is your whole home folder, or more. Choose the folder of one project.");
    }
    if folder.starts_with(kept) || kept.starts_with(folder) {
        return Some("Loudio keeps its own files there. Choose another folder.");
    }
    None
}

/// Adds a folder, or returns the project it already is.
pub fn add(app: &AppHandle, path: &str) -> Result<Project> {
    let folder = Path::new(path).canonicalize().map_err(|_| anyhow!("That folder is not there."))?;
    if !folder.is_dir() {
        return Err(anyhow!("That is not a folder."));
    }
    let kept = app_data_dir(app)?;
    let home = dirs::home_dir().and_then(|home| home.canonicalize().ok());
    if let Some(reason) = too_wide(&folder, home.as_deref(), &kept.canonicalize().unwrap_or(kept)) {
        return Err(anyhow!(reason));
    }
    let path = plain_folder(&folder.to_string_lossy()).to_string();
    let mut projects = list(app)?;
    if let Some(known) = projects.iter().find(|project| project.path == path) {
        return Ok(known.clone());
    }
    let name = folder.file_name().map_or_else(|| path.clone(), |name| name.to_string_lossy().to_string());
    let project = Project { id: uuid::Uuid::new_v4().to_string(), name, path };
    projects.insert(0, project.clone());
    save(app, &projects)?;
    Ok(project)
}

/// Makes an empty folder called `name` in `parent`, and adds it.
pub fn create(app: &AppHandle, parent: &str, name: &str) -> Result<Project> {
    let name = name.trim();
    if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\', ':']) || name.chars().count() > 80 {
        return Err(anyhow!("Give the project a name without / or :, and not starting with a dot."));
    }
    let folder = Path::new(parent).join(name);
    if folder.symlink_metadata().is_ok() {
        return Err(anyhow!("There is already a {name} there. Open it instead."));
    }
    fs::create_dir(&folder)?;
    add(app, &folder.to_string_lossy())
}

pub fn rename(app: &AppHandle, id: &str, name: &str) -> Result<()> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(anyhow!("A name needs 1 to 80 characters."));
    }
    let mut projects = list(app)?;
    if let Some(project) = projects.iter_mut().find(|project| project.id == id) {
        project.name = name.to_string();
    }
    save(app, &projects)
}

/// Takes it off the list. The folder stays as it is.
pub fn remove(app: &AppHandle, id: &str) -> Result<()> {
    let mut projects = list(app)?;
    projects.retain(|project| project.id != id);
    save(app, &projects)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_home_is_too_much_to_hand_over() {
        let home = Path::new("/Users/asha");
        let kept = Path::new("/Users/asha/Library/Loudio");
        let refused = |folder: &str| too_wide(Path::new(folder), Some(home), kept).is_some();
        for folder in ["/", "/Users", "/Users/asha", "/Users/asha/Library", "/Users/asha/Library/Loudio/notes"] {
            assert!(refused(folder), "{folder}");
        }
        assert!(!refused("/Users/asha/Projects/shop"));
        assert!(!refused("/Volumes/work"));
    }

    #[test]
    fn a_folder_is_kept_as_a_person_writes_it() {
        assert_eq!(plain_folder(r"\\?\C:\Users\asha\shop"), r"C:\Users\asha\shop");
        for same in [r"C:\shop", r"\\?\UNC\office\shop", "/home/asha/shop"] {
            assert_eq!(plain_folder(same), same);
        }
    }
}
