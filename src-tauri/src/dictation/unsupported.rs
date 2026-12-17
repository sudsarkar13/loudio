//! Systems without dictation into other apps yet.

use tauri::AppHandle;

use super::Status;
use crate::models::AppSettings;

pub fn init(_app: &AppHandle, _settings: &AppSettings) {}

pub fn apply_settings(_app: &AppHandle, _settings: &AppSettings) {}

pub fn status(_app: &AppHandle) -> Status {
    Status::unsupported()
}

pub fn request_access(app: &AppHandle) -> Status {
    status(app)
}

pub fn open_privacy_settings(_app: &AppHandle) {}

pub fn open_keyboard_settings() {}

pub fn toggle(_app: &AppHandle) {}

pub fn paste_last(_app: &AppHandle) -> Result<(), String> {
    Err("Dictation into other apps is not available on this system yet.".into())
}
