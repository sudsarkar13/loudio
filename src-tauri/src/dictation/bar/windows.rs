//! Windows: what the Bar needs from the system.

use std::{thread, time::Duration};

use tauri::{AppHandle, WebviewWindow};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    UI::{
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{
            GetCursorPos, GetWindowLongPtrW, SetForegroundWindow, SetWindowLongPtrW, GWL_EXSTYLE, STYLESTRUCT,
            WM_STYLECHANGING, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        },
    },
};

use super::super::system::{is_own_window, window_in_front};

/// Keeps clicks on the Bar from making Loudio the active app, and the Bar out of
/// Alt+Tab.
pub fn prepare(_app: &AppHandle, window: &WebviewWindow) {
    let bar = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Ok(handle) = bar.hwnd() else {
            return;
        };
        // SAFETY: the Bar's own window, on the thread it belongs to. Setting the
        // style as it is sends it through `on_message` once.
        unsafe {
            let handle = HWND(handle.0);
            let _ = SetWindowSubclass(handle, Some(on_message), 1, 0);
            SetWindowLongPtrW(handle, GWL_EXSTYLE, GetWindowLongPtrW(handle, GWL_EXSTYLE));
        }
    });
}

/// The window library writes its own idea of the style at every change, so ours
/// is put into each.
unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    which: WPARAM,
    data: LPARAM,
    _id: usize,
    _own: usize,
) -> LRESULT {
    if message == WM_STYLECHANGING && which.0 as i32 == GWL_EXSTYLE.0 {
        // SAFETY: what Windows sends with this message.
        let style = &mut *(data.0 as *mut STYLESTRUCT);
        style.styleNew = (style.styleNew & !WS_EX_APPWINDOW.0) | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0;
    }
    DefSubclassProc(window, message, which, data)
}

/// Where the pointer is, measured as windows are placed.
pub fn pointer(app: &AppHandle) -> Option<(f64, f64)> {
    let scale = app.primary_monitor().ok().flatten()?.scale_factor();
    let mut at = POINT::default();
    // SAFETY: a plain query.
    unsafe { GetCursorPos(&mut at) }.ok()?;
    Some((f64::from(at.x) / scale, f64::from(at.y) / scale))
}

/// The screen's usable area, as Tauri knows it, is right on Windows.
pub fn place() -> Option<(f64, f64)> {
    None
}

/// The window in front, or 0.
pub fn frontmost_app() -> isize {
    window_in_front()
}

/// Makes the window that was in front before the Bar was clicked active again.
/// Returns once it is, or after half a second.
pub fn give_back_focus(app: isize) {
    if app == 0 || is_own_window(app) || frontmost_app() == app {
        return;
    }
    // SAFETY: a window that is gone is refused.
    let _ = unsafe { SetForegroundWindow(HWND(app as *mut _)) };
    for _ in 0..10 {
        if frontmost_app() == app {
            // Let it take the keyboard before keys are sent to it.
            thread::sleep(Duration::from_millis(60));
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
}
