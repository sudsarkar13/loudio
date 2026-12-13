//! The text box in use in Loudio's own window, as its page tells it. The system
//! cannot be asked: macOS gives an app nothing about its own focus, and on Linux
//! the page's toolkit does not tell the desktop what is selected.

use std::sync::Mutex;

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct OwnField {
    /// The text before the cursor, what is selected, and the text after.
    pub before: String,
    pub selected: String,
    pub after: String,
}

static FIELD: Mutex<Option<OwnField>> = Mutex::new(None);

/// Called by the page whenever the cursor or the text changes; `None` once no
/// text box is in use or the window is not the one in front.
#[tauri::command]
pub fn dictation_own_field(field: Option<OwnField>) {
    if let Ok(mut now) = FIELD.lock() {
        *now = field;
    }
}

/// The text box in use, if it is Loudio's.
pub fn now() -> Option<OwnField> {
    FIELD.lock().ok().and_then(|field| field.clone())
}
