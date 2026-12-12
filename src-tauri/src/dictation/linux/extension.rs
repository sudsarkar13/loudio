//! The GNOME Shell extension that draws the Bar. It ships inside Loudio and is
//! copied into the person's extensions folder when they ask for it.

use std::{path::PathBuf, process::Command};

use serde::Serialize;

use super::bar;

const UUID: &str = "loudio-bar@sudsarkar13.github.io";

const FILES: [(&str, &str); 4] = [
    (
        "metadata.json",
        include_str!("../../../../gnome-extension/loudio-bar@sudsarkar13.github.io/metadata.json"),
    ),
    (
        "extension.js",
        include_str!("../../../../gnome-extension/loudio-bar@sudsarkar13.github.io/extension.js"),
    ),
    (
        "bar.js",
        include_str!("../../../../gnome-extension/loudio-bar@sudsarkar13.github.io/bar.js"),
    ),
    (
        "stylesheet.css",
        include_str!("../../../../gnome-extension/loudio-bar@sudsarkar13.github.io/stylesheet.css"),
    ),
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// The files are in the extensions folder.
    pub installed: bool,
    /// What is there is what this Loudio carries.
    pub current: bool,
    /// The extension is showing the Bar now.
    pub attached: bool,
}

fn folder() -> Option<PathBuf> {
    dirs::data_dir().map(|dir| dir.join("gnome-shell").join("extensions").join(UUID))
}

pub fn status() -> Status {
    let folder = folder();
    let installed = folder.as_ref().is_some_and(|folder| folder.join("extension.js").exists());
    let current = installed
        && folder.as_ref().is_some_and(|folder| {
            FILES.iter().all(|(name, text)| {
                std::fs::read_to_string(folder.join(name)).is_ok_and(|found| found == *text)
            })
        });
    Status { installed, current, attached: bar::attached() }
}

/// The extensions GNOME is set to load, from `gsettings`.
fn enabled() -> Option<Vec<String>> {
    let output = Command::new("gsettings")
        .args(["get", "org.gnome.shell", "enabled-extensions"])
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    // "['a', 'b']", or "@as []" when empty.
    Some(text.split('\'').skip(1).step_by(2).map(str::to_string).collect())
}

fn enable() -> Result<(), String> {
    let mut list = enabled().ok_or("GNOME's settings could not be read.")?;
    if list.iter().any(|name| name == UUID) {
        return Ok(());
    }
    list.push(UUID.to_string());
    let written = format!(
        "[{}]",
        list.iter().map(|name| format!("'{name}'")).collect::<Vec<_>>().join(", ")
    );
    let done = Command::new("gsettings")
        .args(["set", "org.gnome.shell", "enabled-extensions", &written])
        .status()
        .map_err(|error| format!("{error}"))?;
    if done.success() {
        Ok(())
    } else {
        Err("GNOME would not turn the extension on.".into())
    }
}

/// Copies the extension in and turns it on. GNOME loads it at the next login.
pub fn install() -> Result<Status, String> {
    let folder = folder().ok_or("There is no place for GNOME extensions.")?;
    std::fs::create_dir_all(&folder).map_err(|error| format!("{error}"))?;
    for (name, text) in FILES {
        std::fs::write(folder.join(name), text).map_err(|error| format!("{error}"))?;
    }
    enable()?;
    Ok(status())
}
