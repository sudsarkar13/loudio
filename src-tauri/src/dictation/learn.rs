//! Learns from corrections: after a dictation is typed, a word the person fixes
//! in it ("Laudio" to "Loudio") goes into the dictionary, so it comes out right
//! next time.
//!
//! Only the text field the dictation was typed into is read, for a short while
//! after it was typed, through the Accessibility access dictation already has.
//! Password fields are never read. Nothing read is kept: only a learned word
//! pair leaves this module, and only when it looks like a mishearing
//! ([`crate::vocabulary::learnable`]), never a change of wording.

use std::{
    ffi::c_void,
    thread,
    time::{Duration, Instant},
};

use core_foundation::{
    base::{CFGetTypeID, CFRelease, CFTypeRef, TCFType},
    string::{CFString, CFStringGetTypeID, CFStringRef},
};
use tauri::{AppHandle, Emitter};

use super::bar;

pub const LEARNED_EVENT: &str = "dictation://learned";

/// How long after typing a correction is still looked for.
const WATCH_FOR: Duration = Duration::from_secs(90);
const POLL: Duration = Duration::from_secs(1);
/// An edit counts once it has stayed the same this many polls.
const SETTLED_POLLS: u32 = 3;
const BAR_PAUSE: Duration = Duration::from_millis(2200);

type AxElement = *const c_void;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXUIElementCreateSystemWide() -> AxElement;
    fn AXUIElementCopyAttributeValue(
        element: AxElement,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> i32;
}

/// An accessibility element this module owns a reference to.
struct Element(AxElement);

// SAFETY: AXUIElement references may be used from any thread.
unsafe impl Send for Element {}

impl Drop for Element {
    fn drop(&mut self) {
        // SAFETY: created or copied with a +1 count, released once here.
        unsafe { CFRelease(self.0 as CFTypeRef) };
    }
}

fn copy_attribute(element: AxElement, name: &str) -> Option<CFTypeRef> {
    let attribute = CFString::new(name);
    let mut value: CFTypeRef = std::ptr::null();
    // SAFETY: a valid element and attribute; the result is owned by the caller.
    let status = unsafe {
        AXUIElementCopyAttributeValue(element, attribute.as_concrete_TypeRef(), &mut value)
    };
    (status == 0 && !value.is_null()).then_some(value)
}

fn string_attribute(element: AxElement, name: &str) -> Option<String> {
    let value = copy_attribute(element, name)?;
    // SAFETY: the type is checked before the value is used as a string, and
    // ownership of the copied value passes to the wrapper or is released.
    unsafe {
        if CFGetTypeID(value) == CFStringGetTypeID() {
            Some(CFString::wrap_under_create_rule(value as CFStringRef).to_string())
        } else {
            CFRelease(value);
            None
        }
    }
}

fn focused_element() -> Option<Element> {
    // SAFETY: the system-wide element is created with a +1 count and released
    // after use; the focused element is copied with its own +1 count.
    unsafe {
        let system = AXUIElementCreateSystemWide();
        if system.is_null() {
            return None;
        }
        let focused = copy_attribute(system, "AXFocusedUIElement");
        CFRelease(system as CFTypeRef);
        focused.map(|value| Element(value as AxElement))
    }
}

#[repr(C)]
struct CfRange {
    location: isize,
    length: isize,
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXValueGetValue(value: CFTypeRef, the_type: u32, out: *mut c_void) -> bool;
}

/// `kAXValueCFRangeType`.
const AX_RANGE: u32 = 4;

/// The character just before the cursor in the focused text field, if it can
/// be read. Only that character is looked at, to decide on a space.
pub fn char_before_cursor() -> Option<char> {
    let field = focused_element()?;
    if [string_attribute(field.0, "AXRole"), string_attribute(field.0, "AXSubrole")]
        .iter()
        .flatten()
        .any(|role| role == "AXSecureTextField")
    {
        return None;
    }
    let range_value = copy_attribute(field.0, "AXSelectedTextRange")?;
    let mut range = CfRange { location: 0, length: 0 };
    // SAFETY: the value is an AXValue holding a CFRange, read into one, and
    // released once read.
    let read = unsafe {
        let read = AXValueGetValue(range_value, AX_RANGE, (&mut range as *mut CfRange).cast());
        CFRelease(range_value);
        read
    };
    if !read || range.location <= 0 {
        return None;
    }
    let text = string_attribute(field.0, "AXValue")?;
    // Positions count UTF-16 units; decode the last character before the cursor.
    let units: Vec<u16> = text.encode_utf16().collect();
    let end = (range.location as usize).min(units.len());
    char::decode_utf16(units[end.saturating_sub(2)..end].iter().copied())
        .filter_map(Result::ok)
        .last()
}

fn enabled(app: &AppHandle) -> bool {
    crate::paths::settings_path(app)
        .and_then(|path| crate::models::AppSettings::load_or_default(&path))
        .map(|settings| settings.learn_from_corrections)
        .unwrap_or(false)
}

/// Watches the field `typed` was just typed into, on its own thread.
pub fn watch(app: &AppHandle, typed: &str) {
    let app = app.clone();
    let typed = typed.trim().to_string();
    if typed.split_whitespace().count() < 2 {
        return;
    }
    thread::spawn(move || {
        if !enabled(&app) {
            return;
        }
        // Let the paste land before reading the field.
        thread::sleep(Duration::from_millis(500));
        let Some(field) = focused_element() else {
            return;
        };
        let is_secret = [string_attribute(field.0, "AXRole"), string_attribute(field.0, "AXSubrole")]
            .iter()
            .flatten()
            .any(|role| role == "AXSecureTextField");
        if is_secret {
            return;
        }
        let Some(before) = string_attribute(field.0, "AXValue") else {
            return;
        };
        // The latest copy of the words is the one just typed.
        let Some(start) = before.rfind(&typed) else {
            return;
        };
        let prefix = before[..start].to_string();
        let suffix = before[start + typed.len()..].to_string();

        let mut learned_from = typed.clone();
        let mut last_seen = typed.clone();
        let mut unchanged = 0u32;
        let started = Instant::now();

        while started.elapsed() < WATCH_FOR {
            thread::sleep(POLL);
            let Some(now) = string_attribute(field.0, "AXValue") else {
                return;
            };
            // Text around the dictation edited too: its words can no longer be
            // told apart reliably, so stop rather than guess.
            let Some(region) = now
                .strip_prefix(prefix.as_str())
                .and_then(|rest| rest.strip_suffix(suffix.as_str()))
            else {
                return;
            };
            if region != last_seen {
                last_seen = region.to_string();
                unchanged = 0;
                continue;
            }
            unchanged += 1;
            if unchanged != SETTLED_POLLS || region == learned_from {
                continue;
            }

            let learned: Vec<_> = crate::vocabulary::correction_candidates(&learned_from, region)
                .into_iter()
                .filter(crate::vocabulary::learnable)
                .collect();
            for candidate in &learned {
                let _ = app.emit(LEARNED_EVENT, candidate);
            }
            if let Some(first) = learned.first() {
                let generation = bar::show(&app, "done", false, Some(format!("Learned: {}", first.intended)));
                bar::hide_after(&app, generation, BAR_PAUSE);
            }
            learned_from = region.to_string();
        }
    });
}
