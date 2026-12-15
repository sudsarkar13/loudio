//! macOS: what the Bar needs from the system.

use std::{thread, time::Duration};

use core_graphics::{
    event::CGEvent,
    event_source::{CGEventSource, CGEventSourceStateID},
};
use tauri::{AppHandle, WebviewWindow};

use super::{HEIGHT, MARGIN, WIDTH};

/// Keeps clicks on the Bar from making Loudio the active app.
pub fn prepare(app: &AppHandle, window: &WebviewWindow) {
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
}

/// Where the pointer is, measured as windows are placed.
pub fn pointer(_app: &AppHandle) -> Option<(f64, f64)> {
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState).ok()?;
    let at = CGEvent::new(source).ok()?.location();
    Some((at.x, at.y))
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

/// Tauri's work area leaves out the menu bar's height when placing from the
/// bottom, which put the Bar about 30 points too high; `visibleFrame` is exact
/// and allows for a Dock that is shown, hidden or on the side.
#[cfg(target_arch = "aarch64")]
pub fn place() -> Option<(f64, f64)> {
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
pub fn place() -> Option<(f64, f64)> {
    None
}

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const std::ffi::c_char) -> *const std::ffi::c_void;
    fn sel_registerName(name: *const std::ffi::c_char) -> *const std::ffi::c_void;
    fn objc_msgSend();
}

/// The process id of the app in front, or 0.
pub fn frontmost_app() -> isize {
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
        pid(app, sel_registerName(b"processIdentifier\0".as_ptr().cast())) as isize
    }
}

/// Makes the app that was in front before the Bar was clicked active again, so
/// dictation types into it and its selection can be read. Returns once it is
/// in front, or after half a second.
pub fn give_back_focus(app: isize) {
    use std::ffi::c_void;
    let pid = app as i32;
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
        if frontmost_app() == app {
            // Let its window become key before keys are sent to it.
            thread::sleep(Duration::from_millis(60));
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
}
