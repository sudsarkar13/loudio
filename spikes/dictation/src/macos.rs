//! Hold `Fn` through a listen-only event tap; paste with a posted Cmd+V.

use std::{sync::mpsc::Sender, thread, time::Duration};

use anyhow::{anyhow, Result};
use core_foundation::runloop::CFRunLoop;
use core_graphics::{
    event::{
        CGEvent, CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions,
        CGEventTapPlacement, CGEventType, CallbackResult, EventField,
    },
    event_source::{CGEventSource, CGEventSourceStateID},
};

use crate::Trigger;

const FN_KEYCODE: i64 = 63;
const V_KEYCODE: u16 = 9;

pub const PASTE_DELAY: Duration = Duration::from_millis(50);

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
}

pub fn permission_report() -> String {
    // SAFETY: argument-free system queries.
    unsafe {
        format!(
            "accessibility={} input_monitoring={} post_events={}",
            AXIsProcessTrusted(),
            CGPreflightListenEventAccess(),
            CGPreflightPostEventAccess()
        )
    }
}

/// Shows the system prompts for whatever is still missing.
pub fn request_permissions() {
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

pub fn listen(sender: Sender<Trigger>) -> Result<()> {
    let (ready, started) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let enabled = ready.clone();
        let tap = CGEventTap::with_enabled(
            CGEventTapLocation::Session,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::ListenOnly,
            vec![CGEventType::FlagsChanged],
            move |_, _, event| {
                if event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) == FN_KEYCODE {
                    let down = event
                        .get_flags()
                        .contains(CGEventFlags::CGEventFlagSecondaryFn);
                    let _ = sender.send(if down {
                        Trigger::Press
                    } else {
                        Trigger::Release
                    });
                }
                CallbackResult::Keep
            },
            move || {
                let _ = enabled.send(true);
                CFRunLoop::run_current();
            },
        );
        if tap.is_err() {
            let _ = ready.send(false);
        }
    });

    match started.recv() {
        Ok(true) => Ok(()),
        _ => Err(anyhow!(
            "event tap refused: grant Input Monitoring, then relaunch"
        )),
    }
}

pub fn send_paste() -> Result<()> {
    // SAFETY: argument-free system query. Without it the event is dropped
    // silently, which would look like success.
    if !unsafe { CGPreflightPostEventAccess() } {
        return Err(anyhow!("cannot paste: grant Accessibility, then relaunch"));
    }
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
        .map_err(|_| anyhow!("no event source"))?;
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.clone(), V_KEYCODE, down)
            .map_err(|_| anyhow!("could not create key event"))?;
        event.set_flags(CGEventFlags::CGEventFlagCommand);
        event.post(CGEventTapLocation::HID);
    }
    Ok(())
}
