//! Dictating into other apps: hold a key, speak, let go, and the words are typed
//! where the cursor is.
//!
//! The gesture rules are pure ([`machine`]) and shared by every platform. What
//! reads the key, records, and types differs per system; macOS and Linux have
//! it, and the other systems report that it is not available yet.

use serde::Serialize;

pub mod machine;
// Windows has no dictation to use it yet.
#[cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]
pub mod own_field;

#[cfg(target_os = "macos")]
mod bar;
#[cfg(target_os = "macos")]
mod capture;
#[cfg(target_os = "macos")]
mod learn;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod fixes;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod tips;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
mod service;
#[cfg(target_os = "macos")]
pub use service::{
    apply_settings, init, open_keyboard_settings, open_privacy_settings, paste_last,
    request_access, status, toggle,
};
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{
    apply_settings, bar_extension_status, change_key, fix_screenshot_key, init,
    install_bar_extension, notes_changed, BarExtensionStatus, open_keyboard_settings,
    open_privacy_settings, paste_last, remove_second_key, request_access,
    screenshot_key_is_lost, status, toggle,
};

#[cfg(target_os = "macos")]
pub fn dismiss_tip(app: &tauri::AppHandle) {
    bar::hide_tip(app);
    // The call offer's "Not now" too; it is not offered again in that call.
    bar::show_offer(app, None);
}

#[cfg(not(target_os = "macos"))]
pub fn dismiss_tip(_app: &tauri::AppHandle) {}

/// The Bar's "Fix them" on a learned fix: the same mistake fixed again
/// wherever it is left in that dictation.
#[tauri::command]
pub async fn bar_fix_learned(app: tauri::AppHandle, window: tauri::Window) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        tauri::async_runtime::spawn_blocking(move || {
            give_back_focus(&window);
            std::thread::sleep(std::time::Duration::from_millis(150));
            bar::hide_learned(&app);
            match learn::fix_leftovers() {
                Ok(message) => bar::say(&app, message),
                Err(message) => {
                    let generation = bar::show(&app, "error", false, Some(message));
                    bar::hide_after(&app, generation, std::time::Duration::from_secs(5));
                }
            }
        })
        .await
        .map_err(|error| error.to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, window);
        Ok(())
    }
}

/// Closes the learned card.
#[tauri::command]
pub fn dismiss_learned(app: tauri::AppHandle) {
    #[cfg(target_os = "macos")]
    bar::hide_learned(&app);
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

/// The size of what the Bar's page shows above the dash, so only that part
/// of its window takes the mouse.
#[tauri::command]
pub fn bar_box(width: f64, height: f64) {
    #[cfg(target_os = "macos")]
    bar::set_box(width, height);
    #[cfg(not(target_os = "macos"))]
    let _ = (width, height);
}

/// What the Bar shows now, read by its page when it loads.
#[tauri::command]
pub fn bar_snapshot() -> serde_json::Value {
    #[cfg(target_os = "macos")]
    return serde_json::to_value(bar::snapshot()).unwrap_or_default();
    #[cfg(not(target_os = "macos"))]
    serde_json::Value::Null
}

/// Offers to take notes in a call, above the Bar; `None` takes it away.
#[cfg(target_os = "macos")]
pub fn offer_notes(app: &tauri::AppHandle, text: Option<String>) -> bool {
    bar::show_offer(app, text)
}

#[cfg(target_os = "linux")]
pub fn offer_notes(_app: &tauri::AppHandle, text: Option<String>) -> bool {
    linux::offer_notes(text)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn offer_notes(_app: &tauri::AppHandle, _text: Option<String>) -> bool {
    false
}

/// A short message on the Bar.
#[cfg(target_os = "macos")]
pub fn say(app: &tauri::AppHandle, text: String) {
    bar::say(app, text);
}

#[cfg(target_os = "linux")]
pub fn say(_app: &tauri::AppHandle, text: String) {
    linux::say(text);
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn say(_app: &tauri::AppHandle, _text: String) {}

/// Why a button on the Bar did nothing, on the Bar. Linux's Bar says so itself.
#[cfg(target_os = "macos")]
pub fn say_problem(app: &tauri::AppHandle, text: String) {
    bar::say_problem(app, text);
}

#[cfg(all(desktop, not(target_os = "macos")))]
pub fn say_problem(_app: &tauri::AppHandle, _text: String) {}

/// What a dictation being worked on is doing, on the Bar.
#[cfg(target_os = "linux")]
pub fn working(text: String) {
    linux::working(text);
}

#[cfg(not(target_os = "linux"))]
pub fn working(_text: String) {}

/// Clicking the Bar makes Loudio the active app; this makes the app that was
/// in front active again. Called by each Bar button before it acts.
pub fn give_back_focus(window: &tauri::Window) {
    #[cfg(target_os = "macos")]
    if window.label() == "bar" {
        bar::give_back_focus();
    }
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod unsupported;
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub use unsupported::{
    apply_settings, init, open_keyboard_settings, open_privacy_settings, paste_last,
    request_access, status, toggle,
};

/// What the Settings page needs to know, in words a person can act on.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub supported: bool,
    pub running: bool,
    /// The key to hold, as it is printed on the keyboard.
    pub key: String,
    /// Another key that does the same; empty if there is none.
    pub second_key: String,
    pub input_monitoring: bool,
    pub accessibility: bool,
    pub microphone: bool,
    pub problem: Option<String>,
    /// The key is Fn, and macOS also gives Fn a job of its own ("Press 🌐 key
    /// to"), so each press would open the emoji picker or Apple Dictation too.
    pub fn_key_conflict: bool,
}

/// The key that is held to dictate. Fn first; the right-hand modifiers are for
/// keyboards that have no Fn key, which is most that are not Apple's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldKey {
    Fn,
    RightOption,
    RightCommand,
    RightControl,
}

impl HoldKey {
    /// From the saved setting; anything unknown means Fn.
    pub fn from_setting(value: &str) -> Self {
        match value {
            "rightOption" => Self::RightOption,
            "rightCommand" => Self::RightCommand,
            "rightControl" => Self::RightControl,
            _ => Self::Fn,
        }
    }

    /// As it is printed on the keyboard.
    pub fn label(self) -> &'static str {
        match self {
            Self::Fn => "fn",
            Self::RightOption => "right ⌥ option",
            Self::RightCommand => "right ⌘ command",
            Self::RightControl => "right ⌃ control",
        }
    }
}

impl Status {
    #[allow(dead_code)]
    pub fn unsupported() -> Self {
        Self {
            supported: false,
            running: false,
            key: String::new(),
            second_key: String::new(),
            input_monitoring: false,
            accessibility: false,
            microphone: false,
            problem: None,
            fn_key_conflict: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::HoldKey;

    #[test]
    fn the_setting_names_each_key_and_defaults_to_fn() {
        assert_eq!(HoldKey::from_setting("rightOption"), HoldKey::RightOption);
        assert_eq!(HoldKey::from_setting("rightCommand"), HoldKey::RightCommand);
        assert_eq!(HoldKey::from_setting("rightControl"), HoldKey::RightControl);
        assert_eq!(HoldKey::from_setting("fn"), HoldKey::Fn);
        assert_eq!(HoldKey::from_setting(""), HoldKey::Fn);
        assert_eq!(HoldKey::from_setting("capsLock"), HoldKey::Fn);
    }
}
