//! Dictating into other apps: hold a key, speak, let go, and the words are typed
//! where the cursor is.
//!
//! The gesture rules are pure ([`machine`]) and shared by every platform. What
//! reads the key, records, and types differs per system; macOS has it, and the
//! other systems report that it is not available yet.

use serde::Serialize;

pub mod machine;

#[cfg(target_os = "macos")]
mod bar;
#[cfg(target_os = "macos")]
mod capture;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
mod service;
#[cfg(target_os = "macos")]
pub use service::{
    apply_settings, init, open_privacy_settings, paste_last, request_access, status,
};

#[cfg(not(target_os = "macos"))]
mod unsupported;
#[cfg(not(target_os = "macos"))]
pub use unsupported::{
    apply_settings, init, open_privacy_settings, paste_last, request_access, status,
};

/// What the Settings page needs to know, in words a person can act on.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub supported: bool,
    pub running: bool,
    /// The key to hold, as it is printed on the keyboard.
    pub key: String,
    pub input_monitoring: bool,
    pub accessibility: bool,
    pub problem: Option<String>,
}

impl Status {
    #[allow(dead_code)]
    pub fn unsupported() -> Self {
        Self {
            supported: false,
            running: false,
            key: String::new(),
            input_monitoring: false,
            accessibility: false,
            problem: None,
        }
    }
}
