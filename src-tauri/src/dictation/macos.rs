//! macOS: the held `Fn` key, the permissions it needs, and typing into the
//! focused app.

use std::{
    sync::{
        atomic::{AtomicU8, AtomicUsize, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use anyhow::{anyhow, Result};
use core_foundation::{
    base::TCFType,
    mach_port::CFMachPortRef,
    runloop::{kCFRunLoopCommonModes, CFRunLoop},
};
use core_graphics::{
    event::{
        CGEvent, CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions,
        CGEventTapPlacement, CGEventType, CallbackResult, EventField,
    },
    event_source::{CGEventSource, CGEventSourceStateID},
};

use super::{machine::Input, HoldKey};

const ESCAPE_KEYCODE: i64 = 53;
const V_KEYCODE: u16 = 9;
const C_KEYCODE: u16 = 8;
const DELETE_KEYCODE: u16 = 51;
/// A dictation started later than this is not joined to the last one.
const JOIN_WITHIN: Duration = Duration::from_secs(3 * 60);

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

#[link(name = "AVFoundation", kind = "framework")]
extern "C" {
    static AVMediaTypeAudio: *const std::ffi::c_void;
}

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const std::ffi::c_char) -> *const std::ffi::c_void;
    fn sel_registerName(name: *const std::ffi::c_char) -> *const std::ffi::c_void;
    fn objc_msgSend();
}

/// Where the microphone permission stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Microphone {
    NotAsked,
    Denied,
    Allowed,
}

/// Reads the microphone permission without prompting.
pub fn microphone() -> Microphone {
    // SAFETY: `+[AVCaptureDevice authorizationStatusForMediaType:]` takes one
    // object argument and returns an NSInteger; the class and the media-type
    // constant come from AVFoundation, which is linked above.
    unsafe {
        let class = objc_getClass(b"AVCaptureDevice\0".as_ptr().cast());
        if class.is_null() {
            return Microphone::NotAsked;
        }
        let selector = sel_registerName(b"authorizationStatusForMediaType:\0".as_ptr().cast());
        let send: extern "C" fn(
            *const std::ffi::c_void,
            *const std::ffi::c_void,
            *const std::ffi::c_void,
        ) -> isize = std::mem::transmute(objc_msgSend as *const ());
        match send(class, selector, AVMediaTypeAudio) {
            3 => Microphone::Allowed,
            0 => Microphone::NotAsked,
            // 1 restricted, 2 denied.
            _ => Microphone::Denied,
        }
    }
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPreflightListenEventAccess() -> bool;
    fn CGRequestListenEventAccess() -> bool;
    fn CGPreflightPostEventAccess() -> bool;
    fn CGRequestPostEventAccess() -> bool;
    fn CGEventSourceFlagsState(state_id: i32) -> u64;
    fn CGEventTapEnable(tap: CFMachPortRef, enable: bool);
}

/// The key being watched, changed live from Settings.
static HOLD_KEY: AtomicU8 = AtomicU8::new(0);
/// A second key that does the same, or `NO_KEY`: not every keyboard has fn
/// where the person expects it.
static SECOND_KEY: AtomicU8 = AtomicU8::new(NO_KEY);
const NO_KEY: u8 = u8::MAX;

pub fn set_hold_key(key: HoldKey) {
    HOLD_KEY.store(key as u8, Ordering::SeqCst);
}

/// The second key, if any; the same key as the first counts as none.
pub fn set_second_key(key: Option<HoldKey>) {
    let value = key.filter(|&key| key != hold_key()).map_or(NO_KEY, |key| key as u8);
    SECOND_KEY.store(value, Ordering::SeqCst);
}

pub fn second_key() -> Option<HoldKey> {
    match SECOND_KEY.load(Ordering::SeqCst) {
        NO_KEY => None,
        value => Some(key_from(value)),
    }
}

fn key_from(value: u8) -> HoldKey {
    match value {
        1 => HoldKey::RightOption,
        2 => HoldKey::RightCommand,
        3 => HoldKey::RightControl,
        _ => HoldKey::Fn,
    }
}

/// The keys as the Bar names them: "fn" or "fn or right ⌥ option".
pub fn keys_label() -> String {
    match second_key() {
        Some(second) => format!("{} or {}", hold_key().label(), second.label()),
        None => hold_key().label().to_string(),
    }
}

/// The watched keys: the first, and the second if there is one.
fn watched_keys() -> impl Iterator<Item = HoldKey> {
    std::iter::once(hold_key()).chain(second_key())
}

pub fn hold_key() -> HoldKey {
    key_from(HOLD_KEY.load(Ordering::SeqCst))
}

/// The key's virtual key code, as `FlagsChanged` reports it.
fn keycode(key: HoldKey) -> i64 {
    match key {
        HoldKey::Fn => 63,
        HoldKey::RightOption => 61,
        HoldKey::RightCommand => 54,
        HoldKey::RightControl => 62,
    }
}

/// The flag bit that is set while this exact key, on this side, is down.
fn side_mask(key: HoldKey) -> u64 {
    match key {
        HoldKey::Fn => 0x0080_0000,
        HoldKey::RightOption => 0x0000_0040,
        HoldKey::RightCommand => 0x0000_0010,
        HoldKey::RightControl => 0x0000_2000,
    }
}

/// The flag bit for the key on either side. Only used to check whether a held
/// key is still down, where wrongly saying "up" would cut a dictation short.
fn either_side_mask(key: HoldKey) -> u64 {
    match key {
        HoldKey::Fn => 0x0080_0000,
        HoldKey::RightOption => 0x0008_0000,
        HoldKey::RightCommand => 0x0010_0000,
        HoldKey::RightControl => 0x0004_0000,
    }
}

/// Whether macOS also acts on Fn: "Press 🌐 key to" is set to something other
/// than Do Nothing. Unset counts as a conflict, since macOS's default is not
/// Do Nothing.
pub fn fn_key_conflict() -> bool {
    std::process::Command::new("defaults")
        .args(["read", "com.apple.HIToolbox", "AppleFnUsageType"])
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim() != "0")
        .unwrap_or(false)
}

pub fn open_keyboard_settings() {
    let _ = std::process::Command::new("open")
        .arg("x-apple.systempreferences:com.apple.Keyboard-Settings.extension")
        .spawn();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Access {
    pub input_monitoring: bool,
    pub accessibility: bool,
}

/// Reading these does not prompt.
pub fn access() -> Access {
    // SAFETY: argument-free system queries.
    unsafe {
        Access {
            input_monitoring: CGPreflightListenEventAccess(),
            accessibility: AXIsProcessTrusted() && CGPreflightPostEventAccess(),
        }
    }
}

/// Asks for everything dictation needs, one dialog at a time, then opens
/// System Settings at whatever is still missing.
///
/// macOS shows each of these prompts at most once per app, so asking again
/// usually shows nothing; opening the right page is what makes the button
/// always do something. Runs on its own thread because it waits for answers.
pub fn request_access() {
    thread::spawn(|| {
        if microphone() == Microphone::NotAsked {
            // Opening the input is what makes macOS ask for the microphone.
            if let Ok(recorder) = super::capture::Recorder::start() {
                thread::sleep(Duration::from_millis(300));
                let _ = recorder.finish();
            }
            // Wait for the answer, so the next dialog does not cover it.
            let asked_at = Instant::now();
            while microphone() == Microphone::NotAsked
                && asked_at.elapsed() < Duration::from_secs(60)
            {
                thread::sleep(Duration::from_millis(250));
            }
        }

        // SAFETY: argument-free system requests.
        unsafe {
            if !CGPreflightListenEventAccess() {
                CGRequestListenEventAccess();
            }
            if !CGPreflightPostEventAccess() {
                CGRequestPostEventAccess();
            }
        }

        thread::sleep(Duration::from_millis(1500));
        open_settings_for_missing();
    });
}

/// Opens System Settings at the first permission still missing, if any.
pub fn open_settings_for_missing() {
    let current = access();
    let pane = if microphone() == Microphone::Denied {
        "Privacy_Microphone"
    } else if !current.input_monitoring {
        "Privacy_ListenEvent"
    } else if !current.accessibility {
        "Privacy_Accessibility"
    } else {
        return;
    };
    open_pane(pane);
}

fn open_pane(pane: &str) {
    let _ = std::process::Command::new("open")
        .arg(format!(
            "x-apple.systempreferences:com.apple.preference.security?{pane}"
        ))
        .spawn();
}

/// Opens Privacy & Security at the first missing permission, or at Input
/// Monitoring when nothing is missing.
pub fn open_privacy_settings() {
    let current = access();
    if microphone() == Microphone::Allowed && current.input_monitoring && current.accessibility {
        open_pane("Privacy_ListenEvent");
    } else {
        open_settings_for_missing();
        if microphone() == Microphone::NotAsked && current.input_monitoring && current.accessibility {
            open_pane("Privacy_Microphone");
        }
    }
}

/// Whether the dictation key is down right now, according to the system.
///
/// Used to notice a release that was never reported (a locked screen, sleep).
pub fn key_is_down() -> bool {
    const HID_SYSTEM_STATE: i32 = 1;
    let mask = watched_keys().fold(0, |mask, key| mask | either_side_mask(key));
    // SAFETY: a plain state query with a constant argument.
    unsafe { CGEventSourceFlagsState(HID_SYSTEM_STATE) & mask != 0 }
}

/// Starts watching the key on its own thread, which lives as long as the app.
///
/// Only the kind of key is passed on (the dictation key, Escape, or "something
/// else"), never which letter was typed. Each input carries the moment it
/// happened, so a busy worker cannot make a short tap look like a hold.
pub fn start_listener(on_input: impl Fn(Input, Instant) + Send + 'static) -> Result<()> {
    let (ready, started) = mpsc::channel();

    thread::spawn(move || {
        // The callback needs the tap to switch it back on, and the tap does not
        // exist until the callback does; this carries it across.
        let port = Arc::new(AtomicUsize::new(0));
        let callback_port = Arc::clone(&port);

        let tap = CGEventTap::new(
            CGEventTapLocation::Session,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::ListenOnly,
            vec![CGEventType::FlagsChanged, CGEventType::KeyDown],
            move |_, kind, event| {
                let at = Instant::now();
                match kind {
                    // macOS switches a tap off when it is slow or on some system
                    // events. Switch it on again, and forget the key's state.
                    CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
                        let raw = callback_port.load(Ordering::SeqCst);
                        if raw != 0 {
                            // SAFETY: the port outlives the tap that owns this callback.
                            unsafe { CGEventTapEnable(raw as CFMachPortRef, true) };
                        }
                        on_input(Input::Reset, at);
                    }
                    CGEventType::FlagsChanged => {
                        let code = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE);
                        if let Some(key) = watched_keys().find(|&key| keycode(key) == code) {
                            let down = event.get_flags().bits() & side_mask(key) != 0;
                            on_input(if down { Input::KeyDown } else { Input::KeyUp }, at);
                        }
                    }
                    CGEventType::KeyDown => {
                        let keycode =
                            event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE);
                        on_input(
                            if keycode == ESCAPE_KEYCODE {
                                Input::Escape
                            } else {
                                Input::OtherKey
                            },
                            at,
                        );
                    }
                    _ => {}
                }
                CallbackResult::Keep
            },
        );

        let Ok(tap) = tap else {
            let _ = ready.send(false);
            return;
        };
        let Ok(source) = tap.mach_port().create_runloop_source(0) else {
            let _ = ready.send(false);
            return;
        };
        port.store(
            tap.mach_port().as_concrete_TypeRef() as usize,
            Ordering::SeqCst,
        );
        // SAFETY: the standard run loop mode constant.
        CFRunLoop::get_current().add_source(&source, unsafe { kCFRunLoopCommonModes });
        tap.enable();
        let _ = ready.send(true);
        CFRunLoop::run_current();
        // Keeps the tap alive for as long as the loop runs.
        drop(tap);
    });

    match started.recv() {
        Ok(true) => Ok(()),
        _ => Err(anyhow!(
            "macOS did not allow Loudio to watch the key. Allow Input Monitoring, then reopen Loudio."
        )),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Typed {
    /// The text went into the focused app.
    Pasted,
    /// It could not be typed, so it is on the clipboard for the person to paste.
    CopiedOnly(String),
}

/// The last dictation as it was typed, with those it was joined to. Kept in
/// memory only, and never one typed into a password field.
static LAST_TYPED: Mutex<Option<(String, Instant)>> = Mutex::new(None);

/// Types `text` where the cursor is, by pasting. Returns it as it was typed,
/// with the dictation it was joined to.
///
/// The text shows in clipboard history like anything copied, except into a
/// password field. The previous clipboard text is put back once the dictation
/// is seen in the field, and only if the clipboard still holds it. Only text is preserved: an image or file
/// on the clipboard is replaced, and the dictation stays there.
pub fn paste(text: &str, names: &[String]) -> Result<(Typed, String)> {
    let last = LAST_TYPED.lock().ok().and_then(|mut last| last.take());
    let Some(around) = super::learn::text_around_cursor() else {
        return Ok((paste_as_is(text)?, text.to_string()));
    };
    let last = last
        .filter(|(_, at)| at.elapsed() < JOIN_WITHIN && !around.selecting)
        .map(|(last, _)| last)
        .unwrap_or_default();
    let marks = marks_to_take_off(&last, &around.before, text).unwrap_or_default();
    let before = &around.before[..around.before.len() - marks.len()];

    // Continue the text already in the field: a space after a word, a small
    // letter in the middle of a sentence, no full stop before more words.
    let text = crate::vocabulary::fit_to_context(text, before, &around.after, names);
    let typed = if marks.is_empty() {
        text.clone()
    } else {
        super::learn::joining();
        format!("{}{text}", &last[..last.len() - marks.len()])
    };
    let outcome = paste_over(&text, marks.chars().count())?;
    if outcome == Typed::Pasted {
        if let Ok(mut slot) = LAST_TYPED.lock() {
            *slot = Some((typed.clone(), Instant::now()));
        }
    }
    Ok((outcome, typed))
}

/// The marks to take off before `text`, when it goes on with the sentence of the
/// `last` dictation and that is still what is before the cursor. The field is
/// read only so far back, so `before` can also be just the end of it.
fn marks_to_take_off<'a>(last: &'a str, before: &str, text: &str) -> Option<&'a str> {
    let still_there = before.ends_with(last) || last.ends_with(before);
    crate::vocabulary::marks_to_join(last, text).filter(|marks| still_there && before.ends_with(marks))
}

/// The selected text, for apps that do not expose it to accessibility: copied
/// with ⌘C, then the clipboard is put back. `None` when nothing is selected.
pub fn copy_selection() -> Option<String> {
    use arboard::SetExtApple;

    if super::learn::in_password_field() {
        return None;
    }
    // SAFETY: argument-free system query.
    if !unsafe { CGPreflightPostEventAccess() } {
        return None;
    }
    let mut clipboard = arboard::Clipboard::new().ok()?;
    let previous = clipboard.get_text().ok();
    // A marker shows whether ⌘C copied anything: with nothing selected, most
    // apps leave the clipboard alone.
    let marker = format!("loudio-selection-{}", uuid::Uuid::new_v4());
    clipboard.set().exclude_from_history().text(marker.clone()).ok()?;
    send_key(C_KEYCODE, CGEventFlags::CGEventFlagCommand).ok()?;
    let mut copied = None;
    for _ in 0..10 {
        thread::sleep(Duration::from_millis(40));
        match clipboard.get_text() {
            Ok(current) if current != marker => {
                copied = Some(current);
                break;
            }
            _ => {}
        }
    }
    match previous {
        Some(previous) => {
            let _ = clipboard.set().exclude_from_history().text(previous);
        }
        None => {
            let _ = clipboard.clear();
        }
    }
    copied.filter(|text| !text.trim().is_empty())
}

/// Types `text` exactly as given, by pasting.
pub fn paste_as_is(text: &str) -> Result<Typed> {
    paste_over(text, 0)
}

/// Types `text` in place of the `erase` characters before the cursor.
fn paste_over(text: &str, erase: usize) -> Result<Typed> {
    use arboard::SetExtApple;

    let mut clipboard = arboard::Clipboard::new()?;
    let previous = clipboard.get_text().ok();
    // Dictations show in clipboard history like anything copied, so they can
    // be found again there; not into a password field, which stays private.
    if super::learn::in_password_field() {
        clipboard.set().exclude_from_history().text(text.to_string())?;
    } else {
        clipboard.set_text(text.to_string())?;
    }

    // Without this the key events are dropped silently, which looks like success.
    // SAFETY: argument-free system query.
    if !unsafe { CGPreflightPostEventAccess() } {
        return Ok(Typed::CopiedOnly(
            "Allow Accessibility so Loudio can type for you. The text is on the clipboard.".into(),
        ));
    }

    thread::sleep(Duration::from_millis(40));
    for _ in 0..erase {
        send_key(DELETE_KEYCODE, CGEventFlags::empty())?;
    }
    send_key(V_KEYCODE, CGEventFlags::CGEventFlagCommand)?;

    // The app reads the clipboard when it gets to the paste, which a busy app
    // does late. Putting the old clipboard back before then makes it paste
    // the old text instead of the dictation. So it goes back only once the
    // dictation can be seen in the field; if that cannot be told, the
    // dictation stays on the clipboard rather than risk a wrong paste.
    // Waited for off this thread, so the Bar can say "done" at once.
    if let Some(previous) = previous {
        let text = text.to_string();
        thread::spawn(move || {
            if pasted_into_field(&text) {
                if let Ok(mut clipboard) = arboard::Clipboard::new() {
                    // Not if something newer is on the clipboard now.
                    if clipboard.get_text().is_ok_and(|current| current == text) {
                        let _ = clipboard.set_text(previous);
                    }
                }
            }
        });
    }
    Ok(Typed::Pasted)
}

/// Waits up to three seconds to see `text` end the text before the cursor.
fn pasted_into_field(text: &str) -> bool {
    const STEP: Duration = Duration::from_millis(100);
    const WAIT: Duration = Duration::from_secs(3);
    let started = std::time::Instant::now();
    thread::sleep(Duration::from_millis(150));
    while started.elapsed() < WAIT {
        if super::learn::text_around_cursor().is_some_and(|around| ends_with_text(&around.before, text)) {
            return true;
        }
        thread::sleep(STEP);
    }
    false
}

/// Whether `before` ends with `text`, comparing letters and digits only (the
/// app may change spacing or line endings), over the last 120 of them: the
/// field is read only so far back.
fn ends_with_text(before: &str, text: &str) -> bool {
    let letters = |s: &str| -> Vec<char> { s.chars().filter(|c| c.is_alphanumeric()).collect() };
    let (before, text) = (letters(before), letters(text));
    if text.is_empty() {
        return false;
    }
    let tail = &text[text.len().saturating_sub(120)..];
    before.ends_with(tail)
}

/// Presses a key with exactly these modifiers: with Fn still held, Delete would
/// take away what is after the cursor.
fn send_key(keycode: u16, flags: CGEventFlags) -> Result<()> {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
        .map_err(|_| anyhow!("Could not create a key event."))?;
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.clone(), keycode, down)
            .map_err(|_| anyhow!("Could not create a key event."))?;
        event.set_flags(flags);
        event.post(CGEventTapLocation::HID);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_stop_is_taken_off_only_after_the_last_dictation() {
        let (last, next) = ("We ship on Monday.", "Because the office is closed.");
        assert_eq!(marks_to_take_off(last, "Hi. We ship on Monday.", next), Some("."));
        // A long one, read only so far back.
        assert_eq!(marks_to_take_off(last, "on Monday.", next), Some("."));
        assert_eq!(marks_to_take_off(last, "We ship on Friday.", next), None);
        assert_eq!(marks_to_take_off(last, "We ship on Monday.\n", next), None);
        assert_eq!(marks_to_take_off(last, "", next), None);
        assert_eq!(marks_to_take_off("", "We ship on Monday.", next), None);
        assert_eq!(marks_to_take_off(last, "We ship on Monday.", "The office is closed."), None);
    }

    #[test]
    fn a_paste_is_seen_in_the_field() {
        assert!(ends_with_text("Hello there. Send it to me@work.ai", "Send it to me@work.ai"));
        assert!(ends_with_text("Line one\r\nShip the  Tauri build today.", " Ship the Tauri\nbuild today."));
        assert!(!ends_with_text("Hello there. Old clipboard text", "Send it to me@work.ai"));
        assert!(!ends_with_text("anything", "  "));
    }
}
