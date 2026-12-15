//! macOS: the held keys, the permissions it needs, and typing into the
//! focused app.

use std::{
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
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

use super::{
    hold::{Hold, Press},
    machine::Input,
    shortcut::{self, Key},
};

const ESCAPE_KEYCODE: i64 = 53;
const V_KEYCODE: u16 = 9;
const C_KEYCODE: u16 = 8;
const DELETE_KEYCODE: u16 = 51;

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
    fn CGEventSourceKeyState(state_id: i32, key: u16) -> bool;
    fn CGEventTapEnable(tap: CFMachPortRef, enable: bool);
}

static ENABLED: AtomicBool = AtomicBool::new(false);
/// Whether the keys are watched in the way that can keep them from other apps.
static KEEPS_KEYS: AtomicBool = AtomicBool::new(false);
static WATCHING: Mutex<Option<CFRunLoop>> = Mutex::new(None);

pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::SeqCst);
    choose_tap();
}

/// A key that writes, like Space, has to be kept from the other apps while it
/// dictates. That puts Loudio between the keyboard and every app, so it is done
/// only for such a key; fn and the other modifiers are just listened to.
fn must_keep_keys() -> bool {
    let (first, second) = shortcut::watched();
    let writes = [Some(first), second].into_iter().flatten().any(|keys| keys.main().is_some());
    // SAFETY: argument-free system query.
    writes && ENABLED.load(Ordering::SeqCst) && unsafe { AXIsProcessTrusted() }
}

/// Watches the keys in the other way, if the shortcut or the access changed.
pub fn choose_tap() {
    if must_keep_keys() != KEEPS_KEYS.load(Ordering::SeqCst) {
        if let Some(watching) = WATCHING.lock().unwrap_or_else(|e| e.into_inner()).take() {
            watching.stop();
        }
    }
}

/// The flag bits of a modifier: the one for this exact key, and the one for the
/// key on either side.
fn flag_bits(key: Key) -> (u64, u64) {
    match key.code() {
        "Fn" => (0x0080_0000, 0x0080_0000),
        "ControlLeft" => (0x0000_0001, 0x0004_0000),
        "ControlRight" => (0x0000_2000, 0x0004_0000),
        "ShiftLeft" => (0x0000_0002, 0x0002_0000),
        "ShiftRight" => (0x0000_0004, 0x0002_0000),
        "AltLeft" => (0x0000_0020, 0x0008_0000),
        "AltRight" => (0x0000_0040, 0x0008_0000),
        "MetaLeft" => (0x0000_0008, 0x0010_0000),
        "MetaRight" => (0x0000_0010, 0x0010_0000),
        _ => (0, 0),
    }
}

/// Whether a key is down on the keyboard itself. For a modifier the one on the
/// other side counts too: wrongly saying "up" would cut a dictation short.
fn is_down(key: Key) -> bool {
    const HID_SYSTEM_STATE: i32 = 1;
    // SAFETY: plain state queries.
    unsafe {
        if key.is_modifier() {
            CGEventSourceFlagsState(HID_SYSTEM_STATE) & flag_bits(key).1 != 0
        } else {
            CGEventSourceKeyState(HID_SYSTEM_STATE, key.mac())
        }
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

/// Whether a shortcut is down right now, according to the system.
///
/// Used to notice a release that was never reported (a locked screen, sleep).
pub fn key_is_down() -> bool {
    let (first, second) = shortcut::watched();
    [Some(first), second].into_iter().flatten().any(|keys| keys.keys().all(is_down))
}

/// Starts watching the keys on a thread of their own, which lives as long as the
/// app.
///
/// Only the kind of key is passed on (the dictation key, Escape, or "something
/// else"), never which letter was typed. Each input carries the moment it
/// happened, so a busy worker cannot make a short tap look like a hold.
///
/// `on_captured` gets fn while a shortcut is being chosen; the window sees every
/// other key by itself.
pub fn start_listener(
    on_input: impl Fn(Input, Instant) + Send + Sync + 'static,
    on_captured: impl Fn(Key, bool) + Send + Sync + 'static,
) -> Result<()> {
    let (ready, started) = mpsc::channel();

    thread::spawn(move || {
        let (on_input, on_captured) = (Arc::new(on_input), Arc::new(on_captured));
        loop {
            let keeps = must_keep_keys();
            KEEPS_KEYS.store(keeps, Ordering::SeqCst);
            let is_ready = || {
                let _ = ready.send(true);
            };
            let watched = watch_keys(keeps, &on_input, &on_captured, is_ready)
                // Listening alone is allowed with less.
                || keeps && watch_keys(false, &on_input, &on_captured, is_ready);
            if !watched {
                let _ = ready.send(false);
                return;
            }
        }
    });

    match started.recv() {
        Ok(true) => Ok(()),
        _ => Err(anyhow!(
            "macOS did not allow Loudio to watch the key. Allow Input Monitoring, then reopen Loudio."
        )),
    }
}

/// Watches the keys until `choose_tap` ends it. False if macOS does not allow it.
fn watch_keys(
    keeps: bool,
    on_input: &Arc<impl Fn(Input, Instant) + Send + Sync + 'static>,
    on_captured: &Arc<impl Fn(Key, bool) + Send + Sync + 'static>,
    is_ready: impl FnOnce(),
) -> bool {
    let (on_input, on_captured) = (Arc::clone(on_input), Arc::clone(on_captured));
    let hold = Mutex::new(Hold::default());
    let our_pid = i64::from(std::process::id());
    // The callback needs the tap to switch it back on, and the tap does not
    // exist until the callback does; this carries it across.
    let port = Arc::new(AtomicUsize::new(0));
    let callback_port = Arc::clone(&port);

    let tap = CGEventTap::new(
        CGEventTapLocation::Session,
        CGEventTapPlacement::HeadInsertEventTap,
        if keeps { CGEventTapOptions::Default } else { CGEventTapOptions::ListenOnly },
        vec![CGEventType::FlagsChanged, CGEventType::KeyDown, CGEventType::KeyUp],
        move |_, kind, event| {
            let at = Instant::now();
            let mut hold = hold.lock().unwrap_or_else(|e| e.into_inner());
            // macOS switches a tap off when it is slow or on some system
            // events. Switch it on again, and forget the keys' state.
            if matches!(kind, CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput) {
                let raw = callback_port.load(Ordering::SeqCst);
                if raw != 0 {
                    // SAFETY: the port outlives the tap that owns this callback.
                    unsafe { CGEventTapEnable(raw as CFMachPortRef, true) };
                }
                *hold = Hold::default();
                on_input(Input::Reset, at);
                return CallbackResult::Keep;
            }
            // What Loudio presses itself, to paste.
            if event.get_integer_value_field(EventField::EVENT_SOURCE_UNIX_PROCESS_ID) == our_pid {
                return CallbackResult::Keep;
            }

            let code = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE);
            let flags = event.get_flags().bits();
            let key = u16::try_from(code).ok().and_then(Key::from_mac);
            let is_modifier = matches!(kind, CGEventType::FlagsChanged);
            let (key, goes_down) = match (is_modifier, key) {
                (true, Some(key)) if key.is_modifier() => (Some(key), flags & flag_bits(key).0 != 0),
                // Caps Lock: macOS tells only that it was turned on or off.
                (true, _) => return CallbackResult::Keep,
                (false, key) => (key, matches!(kind, CGEventType::KeyDown)),
            };

            if shortcut::is_capturing() {
                // Held when the window opened: its release is not told any more.
                if hold.is_held() {
                    on_input(Input::Reset, at);
                }
                *hold = Hold::default();
                if key == Some(Key::FN) {
                    on_captured(Key::FN, goes_down);
                }
                return CallbackResult::Keep;
            }

            let repeats = !is_modifier
                && event.get_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT) != 0;
            // Pressed anew while still held: its release was never reported.
            if goes_down && !repeats && key.is_some_and(|key| hold.is_hidden(key)) {
                *hold = Hold::default();
            }
            let press = Press {
                key,
                is_down: goes_down,
                is_escape: code == ESCAPE_KEYCODE,
                is_quiet: is_modifier,
                is_switching: false,
            };
            let (first, second) = shortcut::watched();
            let answer = hold.answer(
                press,
                &[first, second.unwrap_or(first)],
                ENABLED.load(Ordering::SeqCst),
                |other| {
                    if Some(other) == key {
                        repeats
                    } else if other.is_modifier() && other != Key::FN {
                        flags & flag_bits(other).0 != 0
                    } else {
                        // The arrows and F keys carry the flag of fn by themselves.
                        is_down(other)
                    }
                },
            );
            if let Some(input) = answer.input {
                on_input(input, at);
            }
            if keeps && answer.keep && !is_modifier {
                CallbackResult::Drop
            } else {
                CallbackResult::Keep
            }
        },
    );

    let Ok(tap) = tap else {
        return false;
    };
    let Ok(source) = tap.mach_port().create_runloop_source(0) else {
        return false;
    };
    port.store(tap.mach_port().as_concrete_TypeRef() as usize, Ordering::SeqCst);
    let run_loop = CFRunLoop::get_current();
    // SAFETY: the standard run loop mode constant.
    run_loop.add_source(&source, unsafe { kCFRunLoopCommonModes });
    tap.enable();
    *WATCHING.lock().unwrap_or_else(|e| e.into_inner()) = Some(run_loop.clone());
    is_ready();
    CFRunLoop::run_current();
    // SAFETY: the same constant. The next tap starts with a clean loop.
    run_loop.remove_source(&source, unsafe { kCFRunLoopCommonModes });
    true
}

/// Why nothing can be typed now, if so. Without this the key events are dropped
/// silently, which looks like success.
pub fn typing_blocked() -> Option<&'static str> {
    // SAFETY: argument-free system query.
    (!unsafe { CGPreflightPostEventAccess() })
        .then_some("Allow Accessibility so Loudio can type for you. The text is on the clipboard.")
}

pub fn press_copy() -> Result<()> {
    send_key(C_KEYCODE, CGEventFlags::CGEventFlagCommand)
}

/// Takes away `erase` characters before the cursor, then pastes.
pub fn press_paste(erase: usize) -> Result<()> {
    for _ in 0..erase {
        send_key(DELETE_KEYCODE, CGEventFlags::empty())?;
    }
    send_key(V_KEYCODE, CGEventFlags::CGEventFlagCommand)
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
