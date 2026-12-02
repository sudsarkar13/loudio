//! The Bar: a small window that shows what dictation is doing.
//!
//! It never takes focus and ignores the mouse, so the app being typed into keeps
//! the keyboard the whole time.

use std::{
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::Duration,
};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const LABEL: &str = "bar";
const WIDTH: f64 = 260.0;
const HEIGHT: f64 = 64.0;
/// Space kept between the Bar and the bottom of the usable screen.
const MARGIN: f64 = 24.0;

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

pub fn hide(app: &AppHandle) {
    GENERATION.fetch_add(1, Ordering::SeqCst);
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.hide();
    }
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
