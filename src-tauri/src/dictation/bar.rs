//! The Bar: a small window that shows what dictation is doing.
//!
//! It never takes focus, so the app being typed into keeps the keyboard the
//! whole time. With "Show the Bar at all times" it stays on screen as a thin
//! dash that opens on hover to offer a microphone button. The mouse passes
//! straight through it except while the pointer is over the Bar itself, which
//! is checked from here rather than by the window, because a window that never
//! takes focus is not told when the pointer enters it.

use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex,
    },
    thread,
    time::Duration,
};

use core_graphics::{
    event::CGEvent,
    event_source::{CGEventSource, CGEventSourceStateID},
};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const LABEL: &str = "bar";
const WIDTH: f64 = 280.0;
/// Tall enough for the opened Bar: the hint above, the buttons below.
const HEIGHT: f64 = 132.0;
/// Space kept between the Bar and the bottom of the usable screen (above the
/// Dock when it shows).
const MARGIN: f64 = 0.0;

pub const HOVER_EVENT: &str = "bar://hover";

/// Kept on screen while idle.
static ALWAYS_ON: AtomicBool = AtomicBool::new(false);
static HOVER_WATCHING: AtomicBool = AtomicBool::new(false);
/// Whether the pointer is over the Bar now, so a Bar that returns to rest
/// under the pointer opens again at once.
static HOVERED: AtomicBool = AtomicBool::new(false);
/// The key to show in the hint, such as "fn".
static KEY_LABEL: Mutex<String> = Mutex::new(String::new());

pub const STATE_EVENT: &str = "dictation://state";
pub const LEVEL_EVENT: &str = "dictation://level";

/// Each change gets a number, so a delayed hide never hides a newer state.
static GENERATION: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BarState {
    pub state: &'static str,
    pub locked: bool,
    pub message: Option<String>,
}

fn build(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let (x, y) = position(app);
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("bar/".into()))
        .title("Loudio Bar")
        .inner_size(WIDTH, HEIGHT)
        .position(x, y)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        // The first click counts even though the Bar never becomes active.
        .accept_first_mouse(true)
        .focusable(false)
        .focused(false)
        .visible(false)
        .build()?;
    window.set_ignore_cursor_events(true)?;
    Ok(window)
}

/// Bottom centre of the main screen, above the Dock.
fn position(app: &AppHandle) -> (f64, f64) {
    let Some(monitor) = app.primary_monitor().ok().flatten() else {
        return (400.0, 600.0);
    };
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let left = f64::from(area.position.x) / scale;
    let top = f64::from(area.position.y) / scale;
    let width = f64::from(area.size.width) / scale;
    let height = f64::from(area.size.height) / scale;
    (left + (width - WIDTH) / 2.0, top + height - HEIGHT - MARGIN)
}

/// Two threads asking for the window at once must not build it twice.
static BUILD: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    if let Some(existing) = app.get_webview_window(LABEL) {
        return Some(existing);
    }
    let _guard = BUILD.lock().ok()?;
    app.get_webview_window(LABEL).or_else(|| build(app).ok())
}

/// Creates the window hidden, so the first dictation does not wait for it.
pub fn prepare(app: &AppHandle) {
    let _ = window(app);
}

/// Shows the Bar in `state`. Returns the number of this change.
pub fn show(app: &AppHandle, state: &'static str, locked: bool, message: Option<String>) -> u64 {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    if let Some(window) = window(app) {
        let (x, y) = position(app);
        let _ = window.set_position(tauri::LogicalPosition::new(x, y));
        let _ = window.show();
    }
    let _ = app.emit(
        STATE_EVENT,
        BarState {
            state,
            locked,
            message,
        },
    );
    generation
}

/// Ends a dictation's display: back to the idle dash when the Bar stays on
/// screen, otherwise out of sight.
pub fn hide(app: &AppHandle) {
    GENERATION.fetch_add(1, Ordering::SeqCst);
    if ALWAYS_ON.load(Ordering::SeqCst) {
        show_idle(app);
    } else if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.hide();
    }
}

fn show_idle(app: &AppHandle) {
    let key = KEY_LABEL.lock().map(|label| label.clone()).unwrap_or_default();
    if let Some(window) = window(app) {
        let (x, y) = position(app);
        let _ = window.set_position(tauri::LogicalPosition::new(x, y));
        let _ = window.show();
    }
    let _ = app.emit(
        STATE_EVENT,
        BarState {
            state: "idle",
            locked: false,
            message: Some(key),
        },
    );
    let _ = app.emit(HOVER_EVENT, HOVERED.load(Ordering::SeqCst));
}

/// Keeps the Bar on screen while idle, or not.
pub fn set_always_on(app: &AppHandle, on: bool, key_label: &str) {
    if let Ok(mut label) = KEY_LABEL.lock() {
        *label = key_label.to_string();
    }
    let was_on = ALWAYS_ON.swap(on, Ordering::SeqCst);
    if on {
        show_idle(app);
        watch_hover(app);
    } else if was_on {
        hide(app);
    }
}

/// Lets the mouse reach the Bar only while the pointer is over it.
fn watch_hover(app: &AppHandle) {
    if HOVER_WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    thread::spawn(move || {
        let mut hovered = false;
        if let Some(window) = app.get_webview_window(LABEL) {
            let _ = window.set_ignore_cursor_events(true);
        }
        while ALWAYS_ON.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(80));
            let Some(pointer) = CGEventSource::new(CGEventSourceStateID::CombinedSessionState)
                .ok()
                .and_then(|source| CGEvent::new(source).ok())
                .map(|event| event.location())
            else {
                continue;
            };
            let (left, top) = position(&app);
            let (x, y) = (pointer.x - left, pointer.y - top);
            let now = is_over_bar(x, y, hovered);
            if now != hovered {
                hovered = now;
                HOVERED.store(hovered, Ordering::SeqCst);
                if let Some(window) = app.get_webview_window(LABEL) {
                    let _ = window.set_ignore_cursor_events(!hovered);
                }
                let _ = app.emit(HOVER_EVENT, hovered);
            }
        }
        if let Some(window) = app.get_webview_window(LABEL) {
            let _ = window.set_ignore_cursor_events(true);
        }
        HOVER_WATCHING.store(false, Ordering::SeqCst);
    });
}

/// Whether a point in the Bar window's coordinates is over the Bar: the dash
/// near the bottom, or once opened, the hint and buttons above it.
fn is_over_bar(x: f64, y: f64, opened: bool) -> bool {
    let (half_width, top) = if opened { (120.0, 0.0) } else { (70.0, HEIGHT - 34.0) };
    (WIDTH / 2.0 - half_width..=WIDTH / 2.0 + half_width).contains(&x) && (top..=HEIGHT).contains(&y)
}

/// Hides the Bar after a pause, unless something newer has appeared.
pub fn hide_after(app: &AppHandle, generation: u64, pause: Duration) {
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(pause);
        if GENERATION.load(Ordering::SeqCst) == generation {
            hide(&app);
        }
    });
}

pub fn level(app: &AppHandle, value: f32) {
    let _ = app.emit(LEVEL_EVENT, value);
}

#[cfg(test)]
mod tests {
    use super::{is_over_bar, HEIGHT, WIDTH};

    #[test]
    fn only_the_dash_opens_the_bar_but_the_opened_bar_stays_open() {
        let centre = WIDTH / 2.0;
        assert!(is_over_bar(centre, HEIGHT - 10.0, false));
        // Above the dash is empty space until the Bar has opened.
        assert!(!is_over_bar(centre, 20.0, false));
        assert!(is_over_bar(centre, 20.0, true));
        assert!(!is_over_bar(2.0, HEIGHT - 10.0, true));
        assert!(!is_over_bar(centre, HEIGHT + 5.0, true));
    }
}
