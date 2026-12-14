//! GNOME's own settings, through `gsettings`: which extensions it loads, and
//! which keys open its screenshot panel.

use std::process::Command;

use crate::install_flavor::{detect, InstallFlavor};

const KEYS: &str = "org.gnome.shell.keybindings";
const SCREENSHOT: &str = "show-screenshot-ui";
const MEDIA_KEYS: &str = "org.gnome.settings-daemon.plugins.media-keys";
const PRINT: &str = "Print";
/// What Print Screen becomes on many laptops while fn is held.
const PRINT_WITH_FN: &str = "XF86SelectiveScreenshot";

/// A list of names; none if this desktop has no such setting.
pub fn names(schema: &str, key: &str) -> Option<Vec<String>> {
    let output = Command::new("gsettings")
        .args(["get", schema, key])
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    Some(quoted(&String::from_utf8_lossy(&output.stdout)))
}

/// What stands in quotes: "['a', 'b']", or "@as []" when empty.
fn quoted(text: &str) -> Vec<String> {
    text.split('\'').skip(1).step_by(2).map(str::to_string).collect()
}

pub fn set_names(schema: &str, key: &str, names: &[String]) -> Result<(), String> {
    let list = names.iter().map(|name| format!("'{name}'")).collect::<Vec<_>>().join(", ");
    let done = Command::new("gsettings")
        .args(["set", schema, key, &format!("[{list}]")])
        .status()
        .map_err(|error| format!("{error}"))?;
    if done.success() {
        Ok(())
    } else {
        Err("GNOME would not change the setting.".into())
    }
}

/// The keys the person gave to commands of their own, such as another
/// screenshot app.
fn own_keys() -> Vec<String> {
    names(MEDIA_KEYS, "custom-keybindings")
        .unwrap_or_default()
        .iter()
        .filter_map(|path| names(&format!("{MEDIA_KEYS}.custom-keybinding:{path}"), "binding"))
        .flatten()
        .collect()
}

/// The keys for the screenshot panel, so that Print Screen opens it with fn held
/// as well; none if nothing has to change. Print alone is added only where no
/// key opens the panel, and never taken from a command of the person's own.
fn with_fn(now: &[String], own: &[String]) -> Option<Vec<String>> {
    let is_in = |list: &[String], key: &str| list.iter().any(|name| name == key);
    if is_in(now, PRINT_WITH_FN) || is_in(own, PRINT_WITH_FN) {
        return None;
    }
    let mut keys = now.to_vec();
    if keys.is_empty() && !is_in(own, PRINT) {
        keys.push(PRINT.into());
    }
    keys.push(PRINT_WITH_FN.into());
    Some(keys)
}

fn screenshot_keys() -> Option<Vec<String>> {
    // In a sandbox this would be the sandbox's own copy of the setting.
    if detect() != InstallFlavor::Native {
        return None;
    }
    with_fn(&names(KEYS, SCREENSHOT)?, &own_keys())
}

/// Whether Print Screen does nothing while fn is held.
pub fn screenshot_key_is_lost() -> bool {
    screenshot_keys().is_some()
}

pub fn fix_screenshot_key() -> Result<(), String> {
    screenshot_keys().map_or(Ok(()), |keys| set_names(KEYS, SCREENSHOT, &keys))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn reads_a_list_of_names() {
        assert_eq!(quoted("['Print', '<Shift>Print']\n"), list(&["Print", "<Shift>Print"]));
        assert_eq!(quoted("@as []\n"), list(&[]));
    }

    #[test]
    fn print_screen_opens_the_panel_with_fn_held_too() {
        assert_eq!(with_fn(&list(&["Print"]), &[]), Some(list(&[PRINT, PRINT_WITH_FN])));
        assert_eq!(with_fn(&list(&[]), &[]), Some(list(&[PRINT, PRINT_WITH_FN])));
        assert_eq!(with_fn(&list(&["<Super>p"]), &[]), Some(list(&["<Super>p", PRINT_WITH_FN])));
        assert_eq!(with_fn(&list(&[PRINT_WITH_FN]), &[]), None);
    }

    #[test]
    fn a_key_of_the_persons_own_is_left_alone() {
        assert_eq!(with_fn(&list(&[]), &list(&["Print"])), Some(list(&[PRINT_WITH_FN])));
        assert_eq!(with_fn(&list(&["Print"]), &list(&[PRINT_WITH_FN])), None);
    }
}
