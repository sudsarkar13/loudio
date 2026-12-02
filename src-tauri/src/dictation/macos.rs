//! macOS: the held `Fn` key, the permissions it needs, and typing into the
//! focused app.

use std::{
    sync::{
        atomic::{AtomicU8, AtomicUsize, Ordering},
        mpsc, Arc,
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

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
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

pub fn set_hold_key(key: HoldKey) {
    HOLD_KEY.store(key as u8, Ordering::SeqCst);
}

pub fn hold_key() -> HoldKey {
    match HOLD_KEY.load(Ordering::SeqCst) {
        1 => HoldKey::RightOption,
        2 => HoldKey::RightCommand,
        3 => HoldKey::RightControl,
        _ => HoldKey::Fn,
    }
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

/// Shows the system prompts for whatever is still missing.
pub fn request_access() {
    // SAFETY: argument-free system requests.
    unsafe {
        if !CGPreflightListenEventAccess() {
            CGRequestListenEventAccess();
        }
        if !CGPreflightPostEventAccess() {
            CGRequestPostEventAccess();
        }
    }
}

pub fn open_privacy_settings(accessibility: bool) {
    let pane = if accessibility {
        "Privacy_Accessibility"
    } else {
        "Privacy_ListenEvent"
    };
    let _ = std::process::Command::new("open")
        .arg(format!(
            "x-apple.systempreferences:com.apple.preference.security?{pane}"
        ))
        .spawn();
}

/// Whether the dictation key is down right now, according to the system.
///
/// Used to notice a release that was never reported (a locked screen, sleep).
pub fn key_is_down() -> bool {
    const HID_SYSTEM_STATE: i32 = 1;
    let mask = either_side_mask(hold_key());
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
                    CGEventType::FlagsChanged
                        if event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE)
                            == keycode(hold_key()) =>
                    {
                        let down = event.get_flags().bits() & side_mask(hold_key()) != 0;
                        on_input(if down { Input::KeyDown } else { Input::KeyUp }, at);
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

/// Types `text` where the cursor is, by pasting.
///
/// The text is marked so clipboard managers and Universal Clipboard skip it. The
/// previous clipboard text is put back afterwards, but only if the clipboard
/// still holds what Loudio put there. Only text is preserved: an image or file
/// on the clipboard is replaced, and the dictation stays there.
pub fn paste(text: &str) -> Result<Typed> {
    use arboard::SetExtApple;

    let mut clipboard = arboard::Clipboard::new()?;
    let previous = clipboard.get_text().ok();
    clipboard.set().exclude_from_history().text(text.to_string())?;

    // Without this the key events are dropped silently, which looks like success.
    // SAFETY: argument-free system query.
    if !unsafe { CGPreflightPostEventAccess() } {
        return Ok(Typed::CopiedOnly(
            "Allow Accessibility so Loudio can type for you. The text is on the clipboard.".into(),
        ));
    }

    thread::sleep(Duration::from_millis(40));
    send_command_v()?;
    // Slow apps read the clipboard late; restoring too soon pastes the old text.
    thread::sleep(Duration::from_millis(700));

    // Typing worked whether or not the restore does.
    if let Some(previous) = previous {
        if clipboard.get_text().is_ok_and(|current| current == text) {
            let _ = clipboard.set_text(previous);
        }
    }
    Ok(Typed::Pasted)
}

fn send_command_v() -> Result<()> {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
        .map_err(|_| anyhow!("Could not create a key event."))?;
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.clone(), V_KEYCODE, down)
            .map_err(|_| anyhow!("Could not create a key event."))?;
        event.set_flags(CGEventFlags::CGEventFlagCommand);
        event.post(CGEventTapLocation::HID);
    }
    Ok(())
}
