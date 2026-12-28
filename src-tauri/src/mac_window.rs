//! macOS: the green button fills the screen with the window and puts it back,
//! as the expand button does on Linux and Windows. Full screen stays in the
//! View menu; there the button leaves it.

use std::ffi::{c_char, c_void};

use tauri::{WebviewWindow, WindowEvent};

type Id = *mut c_void;
type Sel = *const c_void;

#[link(name = "objc")]
extern "C" {
    fn class_addMethod(class: Id, name: Sel, imp: *const c_void, types: *const c_char) -> bool;
    fn sel_registerName(name: *const c_char) -> Sel;
    fn objc_msgSend();
}

/// `NSWindowZoomButton`.
const GREEN_BUTTON: usize = 2;
/// `NSWindowStyleMaskFullScreen`.
const FULL_SCREEN: usize = 1 << 14;

/// What the green button does. AppKit calls it on the window, on the main thread.
extern "C" fn expand(window: Id, _: Sel, sender: Id) {
    // SAFETY: a live NSWindow, sent messages it has with the types they are declared with.
    unsafe {
        let mask: extern "C" fn(Id, Sel) -> usize = std::mem::transmute(objc_msgSend as *const ());
        let send: extern "C" fn(Id, Sel, Id) = std::mem::transmute(objc_msgSend as *const ());
        let is_full = mask(window, sel_registerName(c"styleMask".as_ptr())) & FULL_SCREEN != 0;
        let action = if is_full { c"toggleFullScreen:" } else { c"zoom:" };
        send(window, sel_registerName(action.as_ptr()), sender);
    }
}

fn set(window: &WebviewWindow) {
    let Ok(window) = window.ns_window() else { return };
    // SAFETY: Loudio's own live NSWindow, on the main thread.
    unsafe {
        let name = sel_registerName(c"loudioExpand:".as_ptr());
        // The class the window says it has. While something observes the window,
        // its real one is a hidden class of macOS's: macOS would not find the
        // method there, and turn the button off at full screen.
        // Does nothing when the class has it already.
        let class_of: extern "C" fn(Id, Sel) -> Id = std::mem::transmute(objc_msgSend as *const ());
        class_addMethod(class_of(window, sel_registerName(c"class".as_ptr())), name, expand as *const c_void, c"v@:@".as_ptr());
        let button_of: extern "C" fn(Id, Sel, usize) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let set_target: extern "C" fn(Id, Sel, Id) = std::mem::transmute(objc_msgSend as *const ());
        let set_action: extern "C" fn(Id, Sel, Sel) = std::mem::transmute(objc_msgSend as *const ());
        let button = button_of(window, sel_registerName(c"standardWindowButton:".as_ptr()), GREEN_BUTTON);
        if !button.is_null() {
            set_target(button, sel_registerName(c"setTarget:".as_ptr()), window);
            set_action(button, sel_registerName(c"setAction:".as_ptr()), name);
        }
    }
}

/// Call on the main thread.
pub fn expand_with_green_button(window: &WebviewWindow) {
    set(window);
    // Going in and out of full screen can bring a new button.
    let shown = window.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Resized(_)) {
            set(&shown);
        }
    });
}
