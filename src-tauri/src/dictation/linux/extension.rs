//! The GNOME Shell extension that draws the Bar. It ships inside Loudio and is
//! copied into the person's extensions folder when they ask for it.

use std::path::PathBuf;

use serde::Serialize;

use super::{bar, desktop};

const UUID: &str = "loudio-bar@sudsarkar13.github.io";
const SHELL: &str = "org.gnome.shell";
const ENABLED: &str = "enabled-extensions";
/// What the person switched off. GNOME heeds it before the other list.
const DISABLED: &str = "disabled-extensions";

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
    /// GNOME may load it.
    pub enabled: bool,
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
    Status { installed, current, enabled: is_in(ENABLED) && !is_in(DISABLED), attached: bar::attached() }
}

fn is_in(key: &str) -> bool {
    desktop::names(SHELL, key).is_some_and(|list| list.iter().any(|name| name == UUID))
}

fn enable() -> Result<(), String> {
    if is_in(DISABLED) {
        let mut list = desktop::names(SHELL, DISABLED).unwrap_or_default();
        list.retain(|name| name != UUID);
        desktop::set_names(SHELL, DISABLED, &list)?;
    }
    if is_in(ENABLED) {
        return Ok(());
    }
    let mut list = desktop::names(SHELL, ENABLED).ok_or("GNOME's settings could not be read.")?;
    list.push(UUID.to_string());
    desktop::set_names(SHELL, ENABLED, &list)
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
