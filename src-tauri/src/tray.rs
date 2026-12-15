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

/// The menu-bar icon: the logo's microphone and speech bubble, whose bubble
/// fills in while notes are taken. Black for macOS to tint, white for Linux
/// panels (they do not tint, and most are dark), in colour for Windows.
fn icon(recording: bool) -> Option<Image<'static>> {
    macro_rules! pick {
        ($platform:literal) => {
            if recording {
                &include_bytes!(concat!("../icons/tray/tray-recording-", $platform, ".png"))[..]
            } else {
                &include_bytes!(concat!("../icons/tray/tray-", $platform, ".png"))[..]
            }
        };
    }
    #[cfg(target_os = "macos")]
    let bytes: &'static [u8] = pick!("macos");
    #[cfg(target_os = "windows")]
    let bytes: &'static [u8] = pick!("windows");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let bytes: &'static [u8] = pick!("linux");
    Image::from_bytes(bytes).ok()
}

/// Only macOS recolours a template image to suit the menu bar.
const TEMPLATE: bool = cfg!(target_os = "macos");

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
        // Wayland lets no app bring its own window forward: asking only shows a
        // "Loudio is ready" notice. A window just opened does come in front.
        #[cfg(target_os = "linux")]
        if on_wayland() && window.is_visible().unwrap_or(false) {
            if window.is_focused().unwrap_or(false) {
                return;
            }
            let _ = window.hide();
        }
        let _ = window.show();
        #[cfg(target_os = "linux")]
        if on_wayland() {
            return;
        }
        let _ = window.set_focus();
    }
    activate(app);
}

#[cfg(target_os = "linux")]
fn on_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        && std::env::var_os("GDK_BACKEND").is_none_or(|backend| backend != "x11")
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

/// Shows the window when Loudio is opened, but not when it is opened
/// at login: then it waits in the menu bar or tray. The window starts hidden
/// (tauri.macos.conf.json, tauri.linux.conf.json, tauri.windows.conf.json) so it never flashes up first.
pub fn show_at_start(app: &AppHandle) {
    let at_login = launched_at_login(app);
    if !at_login {
        show_main(app);
    }
}

/// Whether Loudio was opened by logging in.
///
/// Linux and Windows: their own autostart entry says so. macOS says so on the "open
/// application" Apple event it sends at launch, which is still being handled
/// while the app finishes launching.
fn launched_at_login(app: &AppHandle) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::ffi::{c_char, c_void};
        #[link(name = "Foundation", kind = "framework")]
        extern "C" {}
        #[link(name = "objc")]
        extern "C" {
            fn objc_getClass(name: *const c_char) -> *const c_void;
            fn sel_registerName(name: *const c_char) -> *const c_void;
            fn objc_msgSend();
        }
        const fn code(four: &[u8; 4]) -> u32 {
            u32::from_be_bytes(*four)
        }
        // SAFETY: `+[NSAppleEventManager sharedAppleEventManager]`,
        // `-currentAppleEvent`, `-eventID`, `-paramDescriptorForKeyword:` and
        // `-enumCodeValue`, on the main thread (app setup), with the argument
        // and return types they are declared with (AEEventID, AEKeyword and
        // OSType are 32-bit codes).
        let (event_id, launched_as) = unsafe {
            let object: extern "C" fn(*const c_void, *const c_void) -> *const c_void =
                std::mem::transmute(objc_msgSend as *const ());
            let number: extern "C" fn(*const c_void, *const c_void) -> u32 =
                std::mem::transmute(objc_msgSend as *const ());
            let keyword: extern "C" fn(*const c_void, *const c_void, u32) -> *const c_void =
                std::mem::transmute(objc_msgSend as *const ());
            let class = objc_getClass(b"NSAppleEventManager\0".as_ptr().cast());
            let manager = if class.is_null() {
                std::ptr::null()
            } else {
                object(class, sel_registerName(b"sharedAppleEventManager\0".as_ptr().cast()))
            };
            let event = if manager.is_null() {
                std::ptr::null()
            } else {
                object(manager, sel_registerName(b"currentAppleEvent\0".as_ptr().cast()))
            };
            if event.is_null() {
                (None, None)
            } else {
                let id = number(event, sel_registerName(b"eventID\0".as_ptr().cast()));
                let property =
                    keyword(event, sel_registerName(b"paramDescriptorForKeyword:\0".as_ptr().cast()), code(b"prdt"));
                let value = (!property.is_null())
                    .then(|| number(property, sel_registerName(b"enumCodeValue\0".as_ptr().cast())));
                (Some(id), value)
            }
        };
        let at_login = launched_as == Some(code(b"lgit"));
        let name = |value: Option<u32>| value.map(|v| String::from_utf8_lossy(&v.to_be_bytes()).into_owned());
        crate::diagnostics::record(
            app,
            &crate::diagnostics::DiagnosticEvent {
                level: "info".into(),
                scope: "window".into(),
                message: if at_login { "Opened at login: staying in the menu bar" } else { "Opened: showing the window" }
                    .into(),
                fields: serde_json::json!({ "event": name(event_id), "launchedAs": name(launched_as) }),
            },
        );
        at_login
    }
    #[cfg(target_os = "linux")]
    {
        linux_login::mark_older_entry();
        let at_login = linux_login::opened();
        crate::diagnostics::record(
            app,
            &crate::diagnostics::DiagnosticEvent {
                level: "info".into(),
                scope: "window".into(),
                message: if at_login { "Opened at login: staying in the tray" } else { "Opened: showing the window" }
                    .into(),
                fields: serde_json::Value::Null,
            },
        );
        at_login
    }
    #[cfg(windows)]
    {
        let _ = app;
        windows_login::opened()
    }
    #[cfg(not(desktop))]
    {
        let _ = app;
        false
    }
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
        .icon_as_template(TEMPLATE)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main(app),
            "notes" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    // A failure shows on the Notes page, where it can be read.
                    if let Err(message) = crate::notes::toggle(app.clone()).await {
                        open_page(&app, "notes");
                        let _ = app.emit_to(MAIN, crate::notes::PROBLEM_EVENT, message);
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

    // GNOME's tray extension can read the menu before its labels are there and
    // not ask again, which shows every row empty. Setting the menu again once
    // the panel has the icon makes it read the rows over.
    #[cfg(target_os = "linux")]
    {
        let handle = app.clone();
        let menu = menu.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(2));
            if let Some(tray) = handle.try_state::<Tray>() {
                let _ = tray.icon.set_menu(Some(menu));
            }
        });
    }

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
    #[cfg(target_os = "linux")]
    crate::dictation::notes_changed(recording);
    let Some(tray) = app.try_state::<Tray>() else {
        return;
    };
    let _ = tray.notes.set_text(notes_label(recording));
    let _ = tray.icon.set_icon(icon(recording));
    let _ = tray.icon.set_icon_as_template(TEMPLATE);
    let _ = tray
        .icon
        .set_tooltip(Some(if recording { "Loudio: taking notes" } else { "Loudio" }));
}

/// Linux has no Bar, so the icon fills in while dictation listens, as it does
/// for notes.
#[cfg(target_os = "linux")]
pub fn dictation_listening(app: &AppHandle, listening: bool) {
    let Some(tray) = app.try_state::<Tray>() else {
        return;
    };
    let notes = crate::notes::current().is_some();
    let _ = tray.icon.set_icon(icon(listening || notes));
    let _ = tray.icon.set_tooltip(Some(if listening {
        "Loudio: listening"
    } else if notes {
        "Loudio: taking notes"
    } else {
        "Loudio"
    }));
}

pub fn apply_settings(app: &AppHandle, settings: &AppSettings) {
    KEEP_RUNNING.store(settings.keep_running, Ordering::SeqCst);
    #[cfg(target_os = "macos")]
    {
        // Settings are applied on every save and at start; only an actual
        // change touches the Dock. 0 unknown, 1 shown, 2 hidden.
        static DOCK: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
        let wanted = if settings.show_in_dock { 1 } else { 2 };
        let before = DOCK.swap(wanted, Ordering::SeqCst);
        if before == wanted || (before == 0 && settings.show_in_dock) {
            return;
        }
        let _ = app.set_dock_visibility(settings.show_in_dock);
        // Leaving or joining the Dock makes macOS switch to another app; keep
        // Loudio in front if the person is changing it from the open window.
        let open = app
            .get_webview_window(MAIN)
            .is_some_and(|window| window.is_visible().unwrap_or(false));
        if open && before != 0 {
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

/// Brings the window forward when something needs the person, such as setup
/// after Loudio started hidden at login.
#[tauri::command]
pub fn show_main_window(app: AppHandle) {
    show_main(&app);
}

/// Linux desktops (GNOME on Ubuntu, KDE and others) start what has an entry
/// in ~/.config/autostart when the person logs in.
#[cfg(target_os = "linux")]
mod linux_login {
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicBool, Ordering},
    };

    static OPENED: AtomicBool = AtomicBool::new(false);

    /// Reads the mark and takes it away. Loudio starts itself again after an
    /// update, in the same environment, and the window is wanted then.
    pub fn note_start() {
        OPENED.store(std::env::var_os(super::LOGIN_MARK).is_some(), Ordering::SeqCst);
        std::env::remove_var(super::LOGIN_MARK);
    }

    /// Whether logging in opened this copy.
    pub fn opened() -> bool {
        OPENED.load(Ordering::SeqCst)
    }

    /// An entry written by an older Loudio does not have the mark yet.
    pub fn mark_older_entry() {
        let Some(path) = entry() else {
            return;
        };
        if let Some(contents) = std::fs::read_to_string(&path).ok().and_then(|text| super::with_login_mark(&text)) {
            let _ = std::fs::write(&path, contents);
        }
    }

    fn entry() -> Option<PathBuf> {
        Some(dirs::config_dir()?.join("autostart").join("loudio.desktop"))
    }

    pub fn enabled() -> bool {
        entry().is_some_and(|path| path.exists())
    }

    pub fn set(enabled: bool) -> Result<(), String> {
        let path = entry().ok_or("Could not find your settings folder.")?;
        if !enabled {
            return match std::fs::remove_file(&path) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
                _ => Ok(()),
            };
        }
        // A Snap starts at login through its own settings.
        if std::env::var_os("SNAP").is_some() {
            return Err("For the Snap version, add Loudio in Startup Applications.".into());
        }
        // An AppImage is run from where the person keeps it.
        let program = std::env::var_os("APPIMAGE")
            .map(PathBuf::from)
            .or_else(|| std::env::current_exe().ok())
            .ok_or("Could not tell where Loudio is installed.")?;
        let contents = format!(
            "[Desktop Entry]\nType=Application\nName=Loudio\nComment=Dictation and notes\nExec=env {}=1 \"{}\"\nIcon=loudio\nX-GNOME-Autostart-enabled=true\n",
            super::LOGIN_MARK,
            program.display()
        );
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        }
        std::fs::write(&path, contents).map_err(|error| error.to_string())
    }
}

/// Windows starts what is listed in the registry's Run key, which the installer
/// clears when Loudio is removed.
#[cfg(windows)]
mod windows_login {
    use windows_registry::CURRENT_USER;

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    /// What Task Manager's "Startup apps" page keeps: an odd first byte is off.
    const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    const NAME: &str = "Loudio";
    const MARK: &str = "--at-login";

    /// Whether logging in opened this copy. After an update Loudio is started
    /// again with the same arguments, and the window is wanted then: only what
    /// the desktop itself started counts.
    pub fn opened() -> bool {
        std::env::args().any(|argument| argument == MARK)
            && crate::windows_tools::parent_program().is_some_and(|name| name.eq_ignore_ascii_case("explorer.exe"))
    }

    pub fn enabled() -> bool {
        let is_listed = CURRENT_USER.open(RUN).and_then(|key| key.get_string(NAME)).is_ok();
        let is_off = CURRENT_USER
            .open(APPROVED)
            .and_then(|key| key.get_value(NAME))
            .is_ok_and(|value| value.first().is_some_and(|byte| byte % 2 == 1));
        is_listed && !is_off
    }

    pub fn set(enabled: bool) -> Result<(), String> {
        let key = CURRENT_USER.create(RUN).map_err(|error| error.to_string())?;
        if !enabled {
            let is_listed = key.get_string(NAME).is_ok();
            return if is_listed { key.remove_value(NAME).map_err(|error| error.to_string()) } else { Ok(()) };
        }
        let program = std::env::current_exe().map_err(|error| error.to_string())?;
        key.set_string(NAME, format!("\"{}\" {MARK}", program.display())).map_err(|error| error.to_string())?;
        // Asked for here, it is no longer off in Task Manager.
        if let Ok(approved) = CURRENT_USER.create(APPROVED) {
            let _ = approved.remove_value(NAME);
        }
        Ok(())
    }
}

/// Set by the autostart entry on Linux: logging in opened Loudio.
#[cfg(any(target_os = "linux", test))]
const LOGIN_MARK: &str = "LOUDIO_AT_LOGIN";

/// Notes whether logging in opened Loudio. Called before any other thread is
/// running, as it changes the environment.
#[cfg(target_os = "linux")]
pub fn note_login_start() {
    linux_login::note_start();
}

/// An autostart entry that sets the mark, or `None` if there is nothing to add:
/// it sets it already, or someone changed what it runs.
#[cfg(any(target_os = "linux", test))]
fn with_login_mark(entry: &str) -> Option<String> {
    let exec = entry.lines().find(|line| line.starts_with("Exec=\""))?;
    let program = exec.strip_prefix("Exec=")?;
    exec.ends_with('"').then(|| entry.replacen(exec, &format!("Exec=env {LOGIN_MARK}=1 {program}"), 1))
}

#[tauri::command]
pub fn open_at_login_enabled() -> bool {
    #[cfg(target_os = "macos")]
    return login::enabled();
    #[cfg(target_os = "linux")]
    return linux_login::enabled();
    #[cfg(windows)]
    return windows_login::enabled();
    #[cfg(not(desktop))]
    false
}

#[tauri::command]
pub fn set_open_at_login(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return login::set(enabled);
    #[cfg(target_os = "linux")]
    return linux_login::set(enabled);
    #[cfg(windows)]
    return windows_login::set(enabled);
    #[cfg(not(desktop))]
    {
        let _ = enabled;
        Err("Opening at login is not available on this system yet.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::with_login_mark;

    #[test]
    fn an_older_login_entry_gets_the_mark_once() {
        let old = "[Desktop Entry]\nName=Loudio\nExec=\"/opt/My Apps/loudio\"\nIcon=loudio\nX-GNOME-Autostart-enabled=false\n";
        let new = with_login_mark(old).expect("added");
        assert_eq!(new, old.replace("Exec=", "Exec=env LOUDIO_AT_LOGIN=1 "));
        assert_eq!(with_login_mark(&new), None);
        // Arguments someone added themselves are left alone.
        assert_eq!(with_login_mark("Exec=\"/usr/bin/loudio\" --other\n"), None);
        assert_eq!(with_login_mark("Name=Loudio\n"), None);
    }
}
