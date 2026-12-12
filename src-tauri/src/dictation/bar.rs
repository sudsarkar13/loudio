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
        atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering},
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
const WIDTH: f64 = 380.0;
/// Tall enough for the largest card above the Bar: a learned fix with its text.
const HEIGHT: f64 = 280.0;
/// The Bar's page sits this far above the window's bottom edge.
const LIFT: f64 = 12.0;
/// Space kept between the Bar and the bottom of the usable screen (above the
/// Dock when it shows).
const MARGIN: f64 = 0.0;

pub const HOVER_EVENT: &str = "bar://hover";
pub const TIP_EVENT: &str = "bar://tip";

/// A tip is showing above the Bar; it needs the mouse for its close button.
static TIP_VISIBLE: AtomicBool = AtomicBool::new(false);
/// The offer to take notes in a call is showing, and must be clickable.
static OFFER_VISIBLE: AtomicBool = AtomicBool::new(false);
pub const OFFER_EVENT: &str = "bar://offer";
/// Each tip gets a number, so closing an old one never closes a newer one.
static TIP_GENERATION: AtomicU64 = AtomicU64::new(0);
/// How long a tip stays unless closed.
const TIP_FOR: Duration = Duration::from_secs(8);

/// A fix just learned is showing above the Bar, with its buttons.
static LEARNED_VISIBLE: AtomicBool = AtomicBool::new(false);
static LEARNED_GENERATION: AtomicU64 = AtomicU64::new(0);
pub const LEARNED_EVENT: &str = "bar://learned";
/// How long the learned card stays unless closed; longer while pointed at.
const LEARNED_FOR: Duration = Duration::from_secs(15);

/// The size of what the Bar shows above the dash, as its page measured it, so
/// only that takes the mouse; (0, 0) until measured.
static BOX: Mutex<(f64, f64)> = Mutex::new((0.0, 0.0));

/// A fix just learned, for the card above the Bar.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LearnedCard {
    pub heard: String,
    pub intended: String,
    /// Fixed once more before it is used ("Noted"), or learned.
    pub noted: bool,
    /// The dictation as it reads now, after the fix.
    pub text: String,
    /// The same mistake, or a close spelling, still in that text.
    pub leftovers: Vec<crate::spelling::Fix>,
}

/// Kept on screen while idle.
static ALWAYS_ON: AtomicBool = AtomicBool::new(false);
static HOVER_WATCHING: AtomicBool = AtomicBool::new(false);
/// Whether the pointer is over the Bar now, so a Bar that returns to rest
/// under the pointer opens again at once.
static HOVERED: AtomicBool = AtomicBool::new(false);
/// The app in front when the pointer reached the Bar. Clicking the Bar makes
/// Loudio active, so this app is made active again before anything is typed.
static APP_IN_FRONT: AtomicI32 = AtomicI32::new(0);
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

/// What the Bar shows now, for its page to read when it loads: a state sent
/// before the page was ready to hear it would otherwise be lost, leaving the
/// Bar blank until the next one.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub state: Option<BarState>,
    pub tip: Option<String>,
    pub offer: Option<String>,
    pub learned: Option<LearnedCard>,
    pub hovered: bool,
}

static NOW: Mutex<Snapshot> =
    Mutex::new(Snapshot { state: None, tip: None, offer: None, learned: None, hovered: false });

fn emit_state(app: &AppHandle, state: BarState) {
    if let Ok(mut now) = NOW.lock() {
        now.state = Some(state.clone());
    }
    let _ = app.emit(STATE_EVENT, state);
}

pub fn snapshot() -> Snapshot {
    let mut now = NOW.lock().map(|now| now.clone()).unwrap_or_default();
    now.hovered = HOVERED.load(Ordering::SeqCst);
    now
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
    if let Ok(ns_window) = window.ns_window() {
        let ns_window = ns_window as usize;
        let handle = app.clone();
        let _ = window.run_on_main_thread(move || {
            // SAFETY: the Bar's own NSWindow, on the main thread.
            let outcome = unsafe { panel::make_non_activating(ns_window as *mut std::ffi::c_void) };
            crate::diagnostics::record(
                &handle,
                &crate::diagnostics::DiagnosticEvent {
                    level: if outcome.is_ok() { "info" } else { "warn" }.into(),
                    scope: "bar".into(),
                    message: match &outcome {
                        Ok(()) => "The Bar is a non-activating panel".into(),
                        Err(reason) => format!("The Bar stays a window: {reason}"),
                    },
                    fields: serde_json::Value::Null,
                },
            );
        });
    }
    Ok(window)
}

/// Clicking an ordinary window makes its app active, and since the Bar cannot
/// take the keyboard, macOS hands it to Loudio's main window and raises that.
/// A non-activating panel, the kind used for floating palettes, takes clicks
/// without activating its app at all.
mod panel {
    use std::ffi::{c_char, c_void, CStr};

    type Id = *mut c_void;
    type Class = *mut c_void;
    type Sel = *const c_void;

    #[link(name = "objc")]
    extern "C" {
        fn objc_getClass(name: *const c_char) -> *const c_void;
        fn objc_allocateClassPair(superclass: Class, name: *const c_char, extra: usize) -> Class;
        fn objc_registerClassPair(class: Class);
        fn class_addIvar(class: Class, name: *const c_char, size: usize, align: u8, types: *const c_char) -> bool;
        fn class_addMethod(class: Class, name: Sel, imp: *const c_void, types: *const c_char) -> bool;
        fn class_getInstanceSize(class: Class) -> usize;
        fn object_getClass(object: Id) -> Class;
        fn object_setClass(object: Id, class: Class) -> Class;
        fn sel_registerName(name: *const c_char) -> Sel;
        fn objc_msgSend();
    }

    /// `NSWindowStyleMaskNonactivatingPanel`.
    const NON_ACTIVATING: usize = 1 << 7;

    extern "C" fn no(_: Id, _: Sel) -> bool {
        false
    }

    fn sel(name: &CStr) -> Sel {
        // SAFETY: a NUL-terminated selector name.
        unsafe { sel_registerName(name.as_ptr()) }
    }

    /// A subclass of NSPanel that never takes the keyboard. It also carries the
    /// `focusable` value tao keeps on its own window class, at the same place,
    /// so tao reading it still works.
    unsafe fn panel_class() -> Class {
        let existing = objc_getClass(c"LoudioBarPanel".as_ptr()) as Class;
        if !existing.is_null() {
            return existing;
        }
        let class = objc_allocateClassPair(objc_getClass(c"NSPanel".as_ptr()) as Class, c"LoudioBarPanel".as_ptr(), 0);
        if class.is_null() {
            return class;
        }
        class_addIvar(class, c"focusable".as_ptr(), 1, 0, c"c".as_ptr());
        for name in [c"canBecomeKeyWindow", c"canBecomeMainWindow"] {
            class_addMethod(class, sel(name), no as *const c_void, c"c@:".as_ptr());
        }
        objc_registerClassPair(class);
        class
    }

    /// Turns the Bar into a non-activating panel. Changes nothing when the
    /// panel would not fit in the memory of the window it replaces.
    ///
    /// # Safety
    /// `window` must be a live NSWindow, used on the main thread.
    pub unsafe fn make_non_activating(window: Id) -> Result<(), String> {
        if window.is_null() {
            return Err("no window".into());
        }
        let panel = panel_class();
        if panel.is_null() {
            return Err("the panel class could not be made".into());
        }
        let current = object_getClass(window);
        let (panel_size, window_size) = (class_getInstanceSize(panel), class_getInstanceSize(current));
        if panel_size > window_size {
            return Err(format!("panel {panel_size} bytes, window {window_size}"));
        }
        object_setClass(window, panel);

        let get_mask: extern "C" fn(Id, Sel) -> usize = std::mem::transmute(objc_msgSend as *const ());
        let set_mask: extern "C" fn(Id, Sel, usize) = std::mem::transmute(objc_msgSend as *const ());
        let set_bool: extern "C" fn(Id, Sel, bool) = std::mem::transmute(objc_msgSend as *const ());
        let mask = get_mask(window, sel(c"styleMask"));
        set_mask(window, sel(c"setStyleMask:"), mask | NON_ACTIVATING);
        set_bool(window, sel(c"setFloatingPanel:"), true);
        // Panels hide when their app is inactive, which Loudio usually is.
        set_bool(window, sel(c"setHidesOnDeactivate:"), false);
        set_bool(window, sel(c"setBecomesKeyOnlyIfNeeded:"), true);
        // The style flag alone, set after the window exists, does not reach
        // the window server; this is the call AppKit makes for it.
        let responds: extern "C" fn(Id, Sel, Sel) -> bool = std::mem::transmute(objc_msgSend as *const ());
        if responds(window, sel(c"respondsToSelector:"), sel(c"_setPreventsActivation:")) {
            set_bool(window, sel(c"_setPreventsActivation:"), true);
        }
        Ok(())
    }
}

/// Bottom centre of the main screen, above the Dock: from AppKit's own idea of
/// the usable area, measured on the main thread and kept here.
static PLACE: Mutex<Option<(f64, f64)>> = Mutex::new(None);

fn position(app: &AppHandle) -> (f64, f64) {
    if let Some(place) = PLACE.lock().ok().and_then(|place| *place) {
        return place;
    }
    fallback_position(app)
}

/// Re-reads where the Bar belongs, for when it is shown: displays, the Dock
/// and the menu bar can all have changed.
fn refresh_position(app: &AppHandle) {
    let _ = app.run_on_main_thread(|| {
        if let Some(place) = appkit_position() {
            if let Ok(mut slot) = PLACE.lock() {
                *slot = Some(place);
            }
        }
    });
}

/// Tauri's work area leaves out the menu bar's height when placing from the
/// bottom, which put the Bar about 30 points too high; `visibleFrame` is exact
/// and allows for a Dock that is shown, hidden or on the side.
#[cfg(target_arch = "aarch64")]
fn appkit_position() -> Option<(f64, f64)> {
    use std::ffi::{c_char, c_void};

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Rect {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    }

    #[link(name = "AppKit", kind = "framework")]
    extern "C" {}
    #[link(name = "objc")]
    extern "C" {
        fn objc_getClass(name: *const c_char) -> *const c_void;
        fn sel_registerName(name: *const c_char) -> *const c_void;
        fn objc_msgSend();
    }

    // SAFETY: plain AppKit getters on the main thread, called with the
    // argument and return types they are declared with. On arm64 a rectangle
    // comes back in registers, so plain objc_msgSend is right.
    unsafe {
        let selector = |name: &[u8]| sel_registerName(name.as_ptr().cast());
        let object: extern "C" fn(*const c_void, *const c_void) -> *const c_void =
            std::mem::transmute(objc_msgSend as *const ());
        let index: extern "C" fn(*const c_void, *const c_void, usize) -> *const c_void =
            std::mem::transmute(objc_msgSend as *const ());
        let count: extern "C" fn(*const c_void, *const c_void) -> usize =
            std::mem::transmute(objc_msgSend as *const ());
        let rect: extern "C" fn(*const c_void, *const c_void) -> Rect =
            std::mem::transmute(objc_msgSend as *const ());

        let class = objc_getClass(b"NSScreen\0".as_ptr().cast());
        if class.is_null() {
            return None;
        }
        let screens = object(class, selector(b"screens\0"));
        if screens.is_null() || count(screens, selector(b"count\0")) == 0 {
            return None;
        }
        // The first screen is the one with the menu bar.
        let main = index(screens, selector(b"objectAtIndex:\0"), 0);
        let frame = rect(main, selector(b"frame\0"));
        let visible = rect(main, selector(b"visibleFrame\0"));
        // AppKit measures up from the bottom; windows are placed down from the top.
        let bottom = frame.height - visible.y;
        let left = visible.x + (visible.width - WIDTH) / 2.0;
        Some((left, bottom - HEIGHT - MARGIN))
    }
}

#[cfg(not(target_arch = "aarch64"))]
fn appkit_position() -> Option<(f64, f64)> {
    None
}

fn fallback_position(app: &AppHandle) -> (f64, f64) {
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
    // A new dictation: the last fix's card has had its moment.
    if state == "listening" && LEARNED_VISIBLE.load(Ordering::SeqCst) {
        hide_learned(app);
    }
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    refresh_position(app);
    if let Some(window) = window(app) {
        let (x, y) = position(app);
        let _ = window.set_position(tauri::LogicalPosition::new(x, y));
        let _ = window.show();
    }
    emit_state(
        app,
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
    refresh_position(app);
    let key = KEY_LABEL.lock().map(|label| label.clone()).unwrap_or_default();
    if let Some(window) = window(app) {
        let (x, y) = position(app);
        let _ = window.set_position(tauri::LogicalPosition::new(x, y));
        let _ = window.show();
    }
    emit_state(
        app,
        BarState {
            state: "idle",
            locked: false,
            message: Some(key),
        },
    );
    let _ = app.emit(HOVER_EVENT, HOVERED.load(Ordering::SeqCst));
}

/// Keeps the Bar on screen while idle, or not. Settings are applied on every
/// save, including the Dictionary saving a learned word: only an actual
/// change touches the Bar, or it would wipe what it is showing ("Learned: …").
pub fn set_always_on(app: &AppHandle, on: bool, key_label: &str) {
    let label_changed = KEY_LABEL.lock().is_ok_and(|mut label| {
        let changed = *label != key_label;
        *label = key_label.to_string();
        changed
    });
    let was_on = ALWAYS_ON.swap(on, Ordering::SeqCst);
    if on && (!was_on || label_changed) {
        show_idle(app);
        watch_hover(app);
    } else if !on && was_on {
        hide(app);
    }
}

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const std::ffi::c_char) -> *const std::ffi::c_void;
    fn sel_registerName(name: *const std::ffi::c_char) -> *const std::ffi::c_void;
    fn objc_msgSend();
}

/// The process id of the app in front, or 0.
pub(super) fn frontmost_app() -> i32 {
    use std::ffi::c_void;
    // SAFETY: `+[NSWorkspace sharedWorkspace]`, `-frontmostApplication` and
    // `-processIdentifier`, called with the types they are declared with.
    unsafe {
        let class = objc_getClass(b"NSWorkspace\0".as_ptr().cast());
        if class.is_null() {
            return 0;
        }
        let object: extern "C" fn(*const c_void, *const c_void) -> *const c_void =
            std::mem::transmute(objc_msgSend as *const ());
        let workspace = object(class, sel_registerName(b"sharedWorkspace\0".as_ptr().cast()));
        if workspace.is_null() {
            return 0;
        }
        let app = object(workspace, sel_registerName(b"frontmostApplication\0".as_ptr().cast()));
        if app.is_null() {
            return 0;
        }
        let pid: extern "C" fn(*const c_void, *const c_void) -> i32 =
            std::mem::transmute(objc_msgSend as *const ());
        pid(app, sel_registerName(b"processIdentifier\0".as_ptr().cast()))
    }
}

/// Makes the app that was in front before the Bar was clicked active again, so
/// dictation types into it and its selection can be read. Returns once it is
/// in front, or after half a second.
pub fn give_back_focus() {
    use std::ffi::c_void;
    let pid = APP_IN_FRONT.load(Ordering::SeqCst);
    if pid <= 0 || pid == std::process::id() as i32 {
        return;
    }
    // SAFETY: `+[NSRunningApplication runningApplicationWithProcessIdentifier:]`
    // and `-activateWithOptions:`, with the types they are declared with.
    unsafe {
        let class = objc_getClass(b"NSRunningApplication\0".as_ptr().cast());
        if class.is_null() {
            return;
        }
        let by_pid: extern "C" fn(*const c_void, *const c_void, i32) -> *const c_void =
            std::mem::transmute(objc_msgSend as *const ());
        let app = by_pid(
            class,
            sel_registerName(b"runningApplicationWithProcessIdentifier:\0".as_ptr().cast()),
            pid,
        );
        if app.is_null() {
            return;
        }
        let activate: extern "C" fn(*const c_void, *const c_void, usize) -> bool =
            std::mem::transmute(objc_msgSend as *const ());
        // NSApplicationActivateIgnoringOtherApps.
        activate(app, sel_registerName(b"activateWithOptions:\0".as_ptr().cast()), 1 << 1);
    }
    for _ in 0..10 {
        if frontmost_app() == pid {
            // Let its window become key before keys are sent to it.
            thread::sleep(Duration::from_millis(60));
            return;
        }
        thread::sleep(Duration::from_millis(50));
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
        while ALWAYS_ON.load(Ordering::SeqCst) || raised() {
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
            let measured = BOX.lock().map(|size| *size).unwrap_or_default();
            let now = is_over_bar(x, y, hovered || raised(), measured);
            if now != hovered {
                hovered = now;
                if hovered {
                    APP_IN_FRONT.store(frontmost_app(), Ordering::SeqCst);
                }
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

/// Shows a tip above the Bar, which stays on screen at rest. Closes itself
/// after a while.
pub fn show_tip(app: &AppHandle, text: String) {
    if !ALWAYS_ON.load(Ordering::SeqCst) {
        return;
    }
    let generation = TIP_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    TIP_VISIBLE.store(true, Ordering::SeqCst);
    if let Ok(mut now) = NOW.lock() {
        now.tip = Some(text.clone());
    }
    let _ = app.emit(TIP_EVENT, Some(text));
    watch_hover(app);
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(TIP_FOR);
        if TIP_GENERATION.load(Ordering::SeqCst) == generation {
            hide_tip(&app);
        }
    });
}

/// Offers, above the Bar, to take notes in a call; `None` takes it away.
/// Shown only where the Bar stays on screen. Returns whether it is showing.
pub fn show_offer(app: &AppHandle, text: Option<String>) -> bool {
    if text.is_some() && !ALWAYS_ON.load(Ordering::SeqCst) {
        return false;
    }
    let showing = text.is_some();
    OFFER_VISIBLE.store(showing, Ordering::SeqCst);
    if let Ok(mut now) = NOW.lock() {
        now.offer = text.clone();
    }
    let _ = app.emit(OFFER_EVENT, text);
    if showing {
        watch_hover(app);
    }
    showing
}

/// Whether a card is up above the Bar and needs the mouse.
fn raised() -> bool {
    TIP_VISIBLE.load(Ordering::SeqCst)
        || OFFER_VISIBLE.load(Ordering::SeqCst)
        || LEARNED_VISIBLE.load(Ordering::SeqCst)
}

/// The size of what the Bar shows above the dash, from its page.
pub fn set_box(width: f64, height: f64) {
    if let Ok(mut size) = BOX.lock() {
        *size = (width.max(0.0), height.max(0.0));
    }
}

/// Shows a fix just learned above the Bar, with the text it was made in, in
/// place of "Learning your fix…". It closes itself after a while, though not
/// while pointed at.
pub fn show_learned(app: &AppHandle, card: LearnedCard) {
    let generation = LEARNED_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    LEARNED_VISIBLE.store(true, Ordering::SeqCst);
    if let Ok(mut now) = NOW.lock() {
        now.learned = Some(card.clone());
    }
    // The pill's pending hide must not hide the card.
    GENERATION.fetch_add(1, Ordering::SeqCst);
    show_idle(app);
    let _ = app.emit(LEARNED_EVENT, Some(card));
    watch_hover(app);
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(LEARNED_FOR);
        while HOVERED.load(Ordering::SeqCst) && LEARNED_GENERATION.load(Ordering::SeqCst) == generation {
            thread::sleep(Duration::from_secs(1));
        }
        if LEARNED_GENERATION.load(Ordering::SeqCst) == generation {
            hide_learned(&app);
        }
    });
}

/// Takes the learned card away. Where the Bar shows only while dictating, it
/// goes too, unless a dictation has started meanwhile.
pub fn hide_learned(app: &AppHandle) {
    LEARNED_GENERATION.fetch_add(1, Ordering::SeqCst);
    if !LEARNED_VISIBLE.swap(false, Ordering::SeqCst) {
        return;
    }
    let idle = NOW.lock().is_ok_and(|mut now| {
        now.learned = None;
        now.state.as_ref().is_none_or(|state| state.state == "idle")
    });
    let _ = app.emit(LEARNED_EVENT, Option::<LearnedCard>::None);
    if idle && !ALWAYS_ON.load(Ordering::SeqCst) {
        hide(app);
    }
}

/// A short message on the Bar, such as "Notes saved".
pub fn say(app: &AppHandle, text: String) {
    let generation = show(app, "done", false, Some(text));
    hide_after(app, generation, Duration::from_secs(4));
}

/// The same for something that went wrong.
pub fn say_problem(app: &AppHandle, text: String) {
    let generation = show(app, "error", false, Some(text));
    hide_after(app, generation, Duration::from_secs(4));
}

pub fn hide_tip(app: &AppHandle) {
    TIP_GENERATION.fetch_add(1, Ordering::SeqCst);
    TIP_VISIBLE.store(false, Ordering::SeqCst);
    if let Ok(mut now) = NOW.lock() {
        now.tip = None;
    }
    let _ = app.emit(TIP_EVENT, Option::<String>::None);
}

/// Whether a point in the Bar window's coordinates is over the Bar: the dash
/// near the bottom, or once opened, what shows above it (`measured`, when its
/// page has measured it; a fixed area until then).
fn is_over_bar(x: f64, y: f64, opened: bool, measured: (f64, f64)) -> bool {
    let (half_width, top) = match (opened, measured) {
        (false, _) => (70.0, HEIGHT - 34.0),
        (true, (width, height)) if width > 0.0 && height > 0.0 => {
            // A little slack, so the edge of a card is not a dead zone.
            ((width / 2.0 + 6.0).max(70.0), (HEIGHT - LIFT - height - 6.0).max(0.0))
        }
        (true, _) => (120.0, HEIGHT - 132.0),
    };
    (WIDTH / 2.0 - half_width..=WIDTH / 2.0 + half_width).contains(&x) && (top..=HEIGHT).contains(&y)
}

/// Whether the Bar still shows what `show` returned `generation` for, and not
/// something newer such as a dictation.
pub fn is_current(generation: u64) -> bool {
    GENERATION.load(Ordering::SeqCst) == generation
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
        let unmeasured = (0.0, 0.0);
        assert!(is_over_bar(centre, HEIGHT - 10.0, false, unmeasured));
        // Above the dash is empty space until the Bar has opened.
        assert!(!is_over_bar(centre, HEIGHT - 100.0, false, unmeasured));
        assert!(is_over_bar(centre, HEIGHT - 100.0, true, unmeasured));
        assert!(!is_over_bar(2.0, HEIGHT - 10.0, true, unmeasured));
        assert!(!is_over_bar(centre, HEIGHT + 5.0, true, unmeasured));
    }

    #[test]
    fn an_opened_bar_takes_the_mouse_only_where_it_shows() {
        let centre = WIDTH / 2.0;
        // A card 340 wide and 200 high above the dash.
        let card = (340.0, 200.0);
        assert!(is_over_bar(centre + 165.0, HEIGHT - 60.0, true, card));
        assert!(is_over_bar(centre, HEIGHT - 12.0 - 195.0, true, card));
        // Above the card, and beside it, the mouse reaches the app below.
        assert!(!is_over_bar(centre, 20.0, true, card));
        assert!(!is_over_bar(centre + 185.0, HEIGHT - 60.0, true, card));
    }
}
