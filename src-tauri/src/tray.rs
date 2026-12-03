//! Loudio in the menu bar: an icon with a menu, Loudio staying open when its
//! window is closed, and whether it shows in the Dock.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{TrayIcon, TrayIconBuilder},
    AppHandle, Emitter, Manager, WindowEvent,
};

use crate::models::AppSettings;

const MAIN: &str = "main";
/// Asks the main window to show a page: a page id, or "settings".
pub const NAVIGATE_EVENT: &str = "app://navigate";

/// Closing the window hides it instead of quitting. Read on every close.
static KEEP_RUNNING: AtomicBool = AtomicBool::new(true);

struct Tray {
    icon: TrayIcon,
    notes: MenuItem<tauri::Wry>,
}

fn icon(recording: bool) -> Option<Image<'static>> {
    let bytes: &'static [u8] = if recording {
        include_bytes!("../icons/tray-recording.png")
    } else {
        include_bytes!("../icons/tray.png")
    };
    Image::from_bytes(bytes).ok()
}

fn notes_label(recording: bool) -> &'static str {
    if recording {
        "Stop taking notes"
    } else {
        "Take notes"
    }
}

/// Brings the main window back, from the Dock, the menu bar or anywhere else.
pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    activate(app);
}

/// Makes Loudio the active app. Without a Dock icon macOS does not do this when
/// a window is shown, and the window opens behind the app in front.
fn activate(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(|| {
        use std::ffi::{c_char, c_void};
        #[link(name = "AppKit", kind = "framework")]
        extern "C" {}
        #[link(name = "objc")]
        extern "C" {
            fn objc_getClass(name: *const c_char) -> *const c_void;
            fn sel_registerName(name: *const c_char) -> *const c_void;
            fn objc_msgSend();
        }
        // SAFETY: `+[NSApplication sharedApplication]` and
        // `-activateIgnoringOtherApps:` on the main thread, with the argument
        // and return types they are declared with.
        unsafe {
            let class = objc_getClass(b"NSApplication\0".as_ptr().cast());
            if class.is_null() {
                return;
            }
            let object: extern "C" fn(*const c_void, *const c_void) -> *const c_void =
                std::mem::transmute(objc_msgSend as *const ());
            let shared = object(class, sel_registerName(b"sharedApplication\0".as_ptr().cast()));
            if shared.is_null() {
                return;
            }
            let activate: extern "C" fn(*const c_void, *const c_void, bool) =
                std::mem::transmute(objc_msgSend as *const ());
            activate(shared, sel_registerName(b"activateIgnoringOtherApps:\0".as_ptr().cast()), true);
        }
    });
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

fn open_page(app: &AppHandle, page: &str) {
    show_main(app);
    let _ = app.emit_to(MAIN, NAVIGATE_EVENT, page);
}

pub fn init(app: &AppHandle, settings: &AppSettings) -> tauri::Result<()> {
    let recording = crate::notes::current().is_some();
    let open = MenuItem::with_id(app, "open", "Open Loudio", true, None::<&str>)?;
    let notes = MenuItem::with_id(app, "notes", notes_label(recording), true, None::<&str>)?;
    let paste = MenuItem::with_id(app, "paste", "Paste last dictation", true, None::<&str>)?;
    let history = MenuItem::with_id(app, "history", "History", true, None::<&str>)?;
    let settings_item = MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Loudio", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &open,
            &PredefinedMenuItem::separator(app)?,
            &notes,
            &paste,
            &history,
            &PredefinedMenuItem::separator(app)?,
            &settings_item,
            &quit,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("loudio")
        .tooltip("Loudio")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .icon_as_template(true)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main(app),
            "notes" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    // A failure shows on the Notes page, where it can be read.
                    if crate::notes::notes_toggle(app.clone()).await.is_err() {
                        open_page(&app, "notes");
                    }
                });
            }
            "paste" => {
                let app = app.clone();
                // Pasting waits for the app being typed into; not on the UI thread.
                std::thread::spawn(move || {
                    let _ = crate::dictation::paste_last(&app);
                });
            }
            "history" => open_page(app, "history"),
            "settings" => open_page(app, "settings"),
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(image) = icon(recording) {
        builder = builder.icon(image);
    }
    let icon = builder.build(app)?;
    app.manage(Tray { icon, notes });

    if let Some(window) = app.get_webview_window(MAIN) {
        let handle = app.clone();
        window.on_window_event(move |event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if KEEP_RUNNING.load(Ordering::SeqCst) {
                    api.prevent_close();
                    if let Some(window) = handle.get_webview_window(MAIN) {
                        let _ = window.hide();
                    }
                }
            }
        });
    }

    apply_settings(app, settings);
    Ok(())
}

/// The menu and icon follow whether notes are being taken.
pub fn notes_changed(app: &AppHandle, recording: bool) {
    let Some(tray) = app.try_state::<Tray>() else {
        return;
    };
    let _ = tray.notes.set_text(notes_label(recording));
    let _ = tray.icon.set_icon(icon(recording));
    let _ = tray.icon.set_icon_as_template(true);
    let _ = tray
        .icon
        .set_tooltip(Some(if recording { "Loudio: taking notes" } else { "Loudio" }));
}

pub fn apply_settings(app: &AppHandle, settings: &AppSettings) {
    KEEP_RUNNING.store(settings.keep_running, Ordering::SeqCst);
    #[cfg(target_os = "macos")]
    {
        let _ = app.set_dock_visibility(settings.show_in_dock);
        // Leaving or joining the Dock makes macOS switch to another app; keep
        // Loudio in front if its window is open.
        let open = app
            .get_webview_window(MAIN)
            .is_some_and(|window| window.is_visible().unwrap_or(false));
        if open {
            activate(app);
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

#[cfg(target_os = "macos")]
mod login {
    use std::ffi::{c_char, c_void};

    #[link(name = "ServiceManagement", kind = "framework")]
    extern "C" {}
    #[link(name = "objc")]
    extern "C" {
        fn objc_getClass(name: *const c_char) -> *const c_void;
        fn sel_registerName(name: *const c_char) -> *const c_void;
        fn objc_msgSend();
    }

    /// `+[SMAppService mainAppService]`, Loudio's own entry in Login Items.
    fn service() -> Option<*const c_void> {
        // SAFETY: a class method with no arguments returning an object.
        unsafe {
            let class = objc_getClass(b"SMAppService\0".as_ptr().cast());
            if class.is_null() {
                return None;
            }
            let send: extern "C" fn(*const c_void, *const c_void) -> *const c_void =
                std::mem::transmute(objc_msgSend as *const ());
            let service = send(class, sel_registerName(b"mainAppService\0".as_ptr().cast()));
            (!service.is_null()).then_some(service)
        }
    }

    /// Whether Loudio opens at login. "Requires approval" counts as on: the
    /// person asked for it and only has to confirm it in System Settings.
    pub fn enabled() -> bool {
        let Some(service) = service() else {
            return false;
        };
        // SAFETY: `-status` takes no arguments and returns an NSInteger.
        let status = unsafe {
            let send: extern "C" fn(*const c_void, *const c_void) -> isize =
                std::mem::transmute(objc_msgSend as *const ());
            send(service, sel_registerName(b"status\0".as_ptr().cast()))
        };
        // 1 enabled, 2 requires approval.
        matches!(status, 1 | 2)
    }

    pub fn set(enabled: bool) -> Result<(), String> {
        let service = service().ok_or("Opening at login needs macOS 13 or later.")?;
        let selector: &[u8] = if enabled {
            b"registerAndReturnError:\0"
        } else {
            b"unregisterAndReturnError:\0"
        };
        // SAFETY: both methods take an `NSError **` (null is allowed) and
        // return a BOOL.
        let done = unsafe {
            let send: extern "C" fn(*const c_void, *const c_void, *mut *const c_void) -> bool =
                std::mem::transmute(objc_msgSend as *const ());
            send(service, sel_registerName(selector.as_ptr().cast()), std::ptr::null_mut())
        };
        if done || self::enabled() == enabled {
            Ok(())
        } else if enabled {
            Err("macOS did not add Loudio to Login Items. Add it in System Settings > General > Login Items.".into())
        } else {
            Err("macOS did not remove Loudio from Login Items. Remove it in System Settings > General > Login Items.".into())
        }
    }
}

#[tauri::command]
pub fn open_at_login_enabled() -> bool {
    #[cfg(target_os = "macos")]
    return login::enabled();
    #[cfg(not(target_os = "macos"))]
    false
}

#[tauri::command]
pub fn set_open_at_login(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return login::set(enabled);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = enabled;
        Err("Opening at login is not available on this system yet.".into())
    }
}
