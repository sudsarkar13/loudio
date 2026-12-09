//! Learns from corrections: after a dictation is typed, a word the person fixes
//! in it ("Laudio" to "Loudio") goes into the dictionary, so it comes out right
//! next time.
//!
//! Only the text field the dictation was typed into is read, for a short while
//! after it was typed, through the Accessibility access dictation already has.
//! Password fields are never read. Nothing read around the dictation is kept:
//! only a learned word pair, and the dictation as fixed for the Bar's card,
//! leave this module, and only when it looks like a mishearing
//! ([`crate::vocabulary::learnable`]), never a change of wording. To fix the
//! same word again in that text later, only the length and a fingerprint of
//! the text around it are kept, for two minutes.

use std::{
    ffi::c_void,
    hash::{Hash, Hasher},
    sync::Mutex,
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
/// How long after a fix its leftovers can still be fixed from the Bar.
const FIX_FOR: Duration = Duration::from_secs(120);

type AxElement = *const c_void;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXUIElementCreateSystemWide() -> AxElement;
    fn AXUIElementCreateApplication(pid: i32) -> AxElement;
    fn AXUIElementSetAttributeValue(element: AxElement, attribute: CFStringRef, value: CFTypeRef) -> i32;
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

/// Apps already asked to open up their text to accessibility.
static WOKEN: std::sync::Mutex<Vec<i32>> = std::sync::Mutex::new(Vec::new());

/// Electron apps (Claude, Slack, Obsidian, VS Code) only describe their text
/// fields to accessibility once something asks, so Loudio could not see the
/// text before the cursor in them: no space after a full stop. This asks the
/// app in front, once; apps that do not know the request ignore it. Called
/// when dictation starts, which gives the app time to build its description.
pub fn wake_front_app() {
    use core_foundation::boolean::CFBoolean;

    let pid = bar::frontmost_app();
    if pid <= 0 || pid == std::process::id() as i32 {
        return;
    }
    let Ok(mut woken) = WOKEN.lock() else {
        return;
    };
    if woken.contains(&pid) {
        return;
    }
    woken.push(pid);
    // SAFETY: an application element made with a +1 count, given a CFBoolean,
    // and released.
    unsafe {
        let app = AXUIElementCreateApplication(pid);
        if app.is_null() {
            return;
        }
        let attribute = CFString::new("AXManualAccessibility");
        AXUIElementSetAttributeValue(
            app,
            attribute.as_concrete_TypeRef(),
            CFBoolean::true_value().as_CFTypeRef(),
        );
        CFRelease(app);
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
    fn AXValueCreate(the_type: u32, value: *const c_void) -> CFTypeRef;
}

/// Selects `length` UTF-16 units from `location` in a text field. Whether the
/// app took it is for the caller to check.
fn select_range(field: &Element, location: usize, length: usize) -> bool {
    let range = CfRange { location: location as isize, length: length as isize };
    // SAFETY: an AXValue made from a CFRange with a +1 count, handed to the
    // field, and released.
    unsafe {
        let value = AXValueCreate(AX_RANGE, (&range as *const CfRange).cast());
        if value.is_null() {
            return false;
        }
        let attribute = CFString::new("AXSelectedTextRange");
        let status = AXUIElementSetAttributeValue(field.0, attribute.as_concrete_TypeRef(), value);
        CFRelease(value);
        status == 0
    }
}

/// `kAXValueCFRangeType`.
const AX_RANGE: u32 = 4;

/// Text on either side of the cursor in the focused field.
pub struct AroundCursor {
    /// Up to `BEFORE_UNITS` of the text before the cursor.
    pub before: String,
    /// Up to `AFTER_UNITS` of the text after the cursor, or after the
    /// selection that the dictation will replace.
    pub after: String,
}

/// How much is read, in UTF-16 units. Enough to see the sentence the cursor is
/// in and the names used in it; it is only held while the dictation is typed.
const BEFORE_UNITS: usize = 600;
const AFTER_UNITS: usize = 40;

/// The selected text in the focused field, if the app exposes it. Password
/// fields are never read.
pub fn selected_text() -> Option<String> {
    let field = focused_element()?;
    if [string_attribute(field.0, "AXRole"), string_attribute(field.0, "AXSubrole")]
        .iter()
        .flatten()
        .any(|role| role == "AXSecureTextField")
    {
        return None;
    }
    string_attribute(field.0, "AXSelectedText").filter(|text| !text.trim().is_empty())
}

/// Whether the focused field is a password field.
pub fn in_password_field() -> bool {
    focused_element().is_some_and(|field| {
        [string_attribute(field.0, "AXRole"), string_attribute(field.0, "AXSubrole")]
            .iter()
            .flatten()
            .any(|role| role == "AXSecureTextField")
    })
}

/// The text around the cursor in the focused text field, if it can be read.
/// Password fields are never read.
pub fn text_around_cursor() -> Option<AroundCursor> {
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
    if !read || range.location < 0 || range.length < 0 {
        return None;
    }
    let text = string_attribute(field.0, "AXValue")?;
    // Positions count UTF-16 units. A character cut in half at the far edge
    // decodes to a replacement mark, which nothing here looks at.
    let units: Vec<u16> = text.encode_utf16().collect();
    let cursor = (range.location as usize).min(units.len());
    let selection_end = (cursor + range.length as usize).min(units.len());
    Some(AroundCursor {
        before: String::from_utf16_lossy(&units[cursor.saturating_sub(BEFORE_UNITS)..cursor]),
        after: String::from_utf16_lossy(
            &units[selection_end..(selection_end + AFTER_UNITS).min(units.len())],
        ),
    })
}

/// The payload of `LEARNED_EVENT`: the fix, and the Dictionary as now saved.
#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Learned {
    heard: String,
    intended: String,
    learned_terms: Vec<crate::models::LearnedTerm>,
}

/// Saves the fix to the Dictionary right away. The window may be closed to
/// the menu bar, so it only takes the saved list; it no longer does the saving.
fn remember(app: &AppHandle, candidate: &crate::vocabulary::CorrectionCandidate) -> Option<Vec<crate::models::LearnedTerm>> {
    let path = crate::paths::settings_path(app).ok()?;
    let mut settings = crate::models::AppSettings::load_or_default(&path).ok()?;
    crate::vocabulary::merge_learned(&mut settings.learned_terms, &candidate.heard, &candidate.intended);
    let terms = settings.learned_terms.clone();
    let hits = terms
        .iter()
        .find(|term| term.heard.eq_ignore_ascii_case(&candidate.heard))
        .map_or(0, |term| term.hits);
    let saved = crate::commands::save_settings(app.clone(), settings);
    crate::diagnostics::record(
        app,
        &crate::diagnostics::DiagnosticEvent {
            level: if saved.is_ok() { "info" } else { "warn" }.into(),
            scope: "learn".into(),
            message: if saved.is_ok() { "Saved a fix to the Dictionary" } else { "Could not save a fix" }.into(),
            fields: serde_json::json!({
                "heard": candidate.heard,
                "intended": candidate.intended,
                "hits": hits,
                "error": saved.as_ref().err(),
            }),
        },
    );
    saved.ok().map(|()| terms)
}

/// Whether at least half of the dictation's words are still there: a fix
/// changes a word or two, deleting the text is not a fix.
fn mostly_kept(before: &str, now: &str) -> bool {
    let words = |text: &str| -> Vec<String> {
        text.split_whitespace()
            .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
            .filter(|word| !word.is_empty())
            .collect()
    };
    let (before, now) = (words(before), words(now));
    if before.is_empty() {
        return false;
    }
    let kept = before.iter().filter(|word| now.contains(word)).count();
    kept * 2 >= before.len()
}

/// Whether the same fix was made before, so this one confirms it.
fn seen_before(app: &AppHandle, candidate: &crate::vocabulary::CorrectionCandidate) -> bool {
    crate::paths::settings_path(app)
        .and_then(|path| crate::models::AppSettings::load_or_default(&path))
        .is_ok_and(|settings| {
            settings.learned_terms.iter().any(|term| {
                term.heard.eq_ignore_ascii_case(&candidate.heard)
                    && term.intended.eq_ignore_ascii_case(&candidate.intended)
            })
        })
}

/// Where the last learned fix was made, to fix the same word again there
/// from the Bar: the text around the dictation as a length and fingerprint,
/// never the text itself.
#[derive(Clone)]
struct FixContext {
    prefix_units: usize,
    prefix_print: u64,
    suffix_units: usize,
    suffix_print: u64,
    heard: String,
    intended: String,
    at: Instant,
}

static FIX_CONTEXT: Mutex<Option<FixContext>> = Mutex::new(None);
/// Text this module typed into the field itself, which is not a fix to learn.
static TYPED_BY_US: Mutex<Option<String>> = Mutex::new(None);

fn fingerprint(units: &[u16]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    units.hash(&mut hasher);
    hasher.finish()
}

/// The same mistake, and close spellings of the fixed word, in `text`.
fn leftovers(text: &str, heard: &str, intended: &str) -> (String, Vec<crate::spelling::Fix>) {
    let targets = if crate::spelling::can_match_close() { vec![intended.to_string()] } else { Vec::new() };
    crate::spelling::fix(
        text,
        &[(heard.to_string(), intended.to_string())],
        &targets,
        &crate::spelling::is_english_word,
    )
}

/// Fixes, in the field the last fix was made in, every other copy of that
/// mistake in the dictation: selects the dictation and types it again fixed,
/// so the app's Undo takes it back. Returns what the Bar says.
pub fn fix_leftovers() -> Result<String, String> {
    const SELECT: &str = "Select the text and say \u{201c}fix spelling\u{201d}.";
    let context = FIX_CONTEXT
        .lock()
        .ok()
        .and_then(|context| context.clone())
        .filter(|context| context.at.elapsed() < FIX_FOR)
        .ok_or_else(|| SELECT.to_string())?;
    let field = focused_element().ok_or_else(|| SELECT.to_string())?;
    let secret = [string_attribute(field.0, "AXRole"), string_attribute(field.0, "AXSubrole")]
        .iter()
        .flatten()
        .any(|role| role == "AXSecureTextField");
    if secret {
        return Err(SELECT.into());
    }
    let now = string_attribute(field.0, "AXValue").ok_or_else(|| SELECT.to_string())?;
    let units: Vec<u16> = now.encode_utf16().collect();
    let end = units
        .len()
        .checked_sub(context.suffix_units)
        .filter(|&end| end >= context.prefix_units)
        .ok_or_else(|| SELECT.to_string())?;
    // Still the same field, with the same text around the dictation.
    if fingerprint(&units[..context.prefix_units]) != context.prefix_print
        || fingerprint(&units[end..]) != context.suffix_print
    {
        return Err(SELECT.into());
    }
    let region = String::from_utf16(&units[context.prefix_units..end]).map_err(|_| SELECT.to_string())?;
    let (fixed, fixes) = leftovers(&region, &context.heard, &context.intended);
    if fixes.is_empty() {
        return Ok("Nothing left to fix".into());
    }
    if !select_range(&field, context.prefix_units, end - context.prefix_units) {
        return Err(SELECT.into());
    }
    thread::sleep(Duration::from_millis(80));
    // Typed only over exactly the dictation, never over anything else.
    if string_attribute(field.0, "AXSelectedText").as_deref() != Some(region.as_str()) {
        return Err(SELECT.into());
    }
    if let Ok(mut typed) = TYPED_BY_US.lock() {
        *typed = Some(fixed.clone());
    }
    match super::macos::paste_as_is(&fixed) {
        Ok(super::macos::Typed::Pasted) => Ok(super::service::describe_fixes(&fixes)),
        Ok(super::macos::Typed::CopiedOnly(reason)) => Err(reason),
        Err(error) => Err(format!("Could not type it: {error}")),
    }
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
        // The Bar's "Learning your fix…", while it shows.
        let mut learning: Option<u64> = None;
        let stop_learning = |app: &AppHandle, learning: &mut Option<u64>| {
            if let Some(generation) = learning.take() {
                if bar::is_current(generation) {
                    bar::hide(app);
                }
            }
        };

        while started.elapsed() < WATCH_FOR {
            thread::sleep(POLL);
            let Some(now) = string_attribute(field.0, "AXValue") else {
                stop_learning(&app, &mut learning);
                return;
            };
            // Text around the dictation edited too: its words can no longer be
            // told apart reliably, so stop rather than guess.
            let Some(region) = now
                .strip_prefix(prefix.as_str())
                .and_then(|rest| rest.strip_suffix(suffix.as_str()))
            else {
                stop_learning(&app, &mut learning);
                return;
            };
            // The field emptied: the text was sent (Enter in a chat) or
            // cleared, not corrected. Nothing to learn.
            if region.trim().is_empty() {
                stop_learning(&app, &mut learning);
                return;
            }
            if region != last_seen {
                last_seen = region.to_string();
                unchanged = 0;
                // Fixed from the Bar: the new starting point, not a fix.
                let ours = TYPED_BY_US
                    .lock()
                    .is_ok_and(|mut typed| typed.as_deref() == Some(region) && typed.take().is_some());
                if ours {
                    learned_from = region.to_string();
                    continue;
                }
                // Words of the dictation being changed, not more typed after
                // it, nor most of it deleted.
                let fixing = region != learned_from
                    && !region.starts_with(learned_from.trim_end())
                    && mostly_kept(&learned_from, region);
                if fixing && learning.is_none() {
                    learning = Some(bar::show(&app, "learning", false, Some("Learning your fix…".into())));
                }
                continue;
            }
            unchanged += 1;
            if unchanged != SETTLED_POLLS {
                continue;
            }
            if region == learned_from {
                // Undone, or never changed.
                stop_learning(&app, &mut learning);
                continue;
            }

            let learned: Vec<_> = crate::vocabulary::correction_candidates(&learned_from, region)
                .iter()
                .filter_map(crate::vocabulary::tidy_correction)
                .filter(crate::vocabulary::learnable)
                .collect();
            // Read before saving: whether this fix confirms an earlier one.
            let confirms = learned.first().is_some_and(|first| seen_before(&app, first));
            for candidate in &learned {
                if let Some(learned_terms) = remember(&app, candidate) {
                    let _ = app.emit(
                        LEARNED_EVENT,
                        Learned {
                            heard: candidate.heard.clone(),
                            intended: candidate.intended.clone(),
                            learned_terms,
                        },
                    );
                }
            }
            // A dictation started meanwhile keeps the Bar.
            let bar_free = learning.map_or(true, bar::is_current);
            match learned.first() {
                Some(first) if bar_free => {
                    let units: Vec<u16> = now.encode_utf16().collect();
                    let prefix_units = prefix.encode_utf16().count();
                    let suffix_units = suffix.encode_utf16().count();
                    if let Ok(mut context) = FIX_CONTEXT.lock() {
                        *context = Some(FixContext {
                            prefix_units,
                            prefix_print: fingerprint(&units[..prefix_units]),
                            suffix_units,
                            suffix_print: fingerprint(&units[units.len() - suffix_units..]),
                            heard: first.heard.clone(),
                            intended: first.intended.clone(),
                            at: Instant::now(),
                        });
                    }
                    bar::show_learned(
                        &app,
                        bar::LearnedCard {
                            heard: first.heard.clone(),
                            intended: first.intended.clone(),
                            noted: crate::vocabulary::needs_second_fix(first) && !confirms,
                            text: region.to_string(),
                            leftovers: leftovers(region, &first.heard, &first.intended).1,
                        },
                    );
                    learning = None;
                }
                // A rewording, not a misheard word: nothing to say.
                _ => stop_learning(&app, &mut learning),
            }
            learned_from = region.to_string();
        }
        stop_learning(&app, &mut learning);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deleting_the_dictation_is_not_a_fix() {
        assert!(mostly_kept("Ship the Towery build today.", "Ship the Tauri build today."));
        assert!(!mostly_kept("Ship the Towery build today.", "Ship"));
        assert!(!mostly_kept("Ship the Towery build today.", "Something else entirely"));
    }
}
