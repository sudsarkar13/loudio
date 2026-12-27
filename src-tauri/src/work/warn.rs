//! Loudio warns before the memory or the disk runs out, so the person can act
//! before the computer struggles. Its own code looks twice a minute; no model
//! runs for it. Each problem is told once, and again only after it was fixed
//! and came back.

use std::{sync::Mutex, time::Duration};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use super::computer::{memory_size, read_memory, size};

pub const CHANGED_EVENT: &str = "computer://warnings";
const LOOKS_EVERY: Duration = Duration::from_secs(30);
/// Below these, a warning starts; it ends only above the higher ones, so a
/// figure going up and down by a little does not warn again and again.
const MEMORY_LOW: u64 = 10;
const MEMORY_FINE: u64 = 15;
const DISK_LOW: u64 = 10;
const DISK_FINE: u64 = 12;
const DISK_LOW_BYTES: u64 = 5_000_000_000;
const DISK_FINE_BYTES: u64 = 6_000_000_000;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    /// "memory" or "disk".
    pub kind: &'static str,
    pub text: String,
    /// Loudio's own model is loaded, and freeing it gives memory back.
    pub model_loaded: bool,
}

static WARNINGS: Mutex<Vec<Warning>> = Mutex::new(Vec::new());

pub fn current() -> Vec<Warning> {
    WARNINGS.lock().map(|warnings| warnings.clone()).unwrap_or_default()
}

fn share(free: u64, total: u64) -> u64 {
    (free * 100).checked_div(total).unwrap_or(100)
}

/// Low memory starts a warning only when seen twice in a row: a moment's peak is no problem.
fn memory_is_low(available: u64, total: u64, was_low: bool) -> bool {
    share(available, total) < if was_low { MEMORY_FINE } else { MEMORY_LOW }
}

fn disk_is_low(free: u64, total: u64, was_low: bool) -> bool {
    if was_low {
        share(free, total) < DISK_FINE || free < DISK_FINE_BYTES
    } else {
        share(free, total) < DISK_LOW || free < DISK_LOW_BYTES
    }
}

/// Starts looking. Called once, as Loudio starts.
pub fn watch(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let (mut memory_seen, mut memory_low, mut disk_low) = (0, false, false);
        loop {
            let mut warnings = Vec::new();
            if let Some(memory) = read_memory() {
                let low = memory_is_low(memory.available, memory.total, memory_low);
                memory_seen = if low { memory_seen + 1 } else { 0 };
                memory_low = if memory_low { low } else { memory_seen >= 2 };
                if memory_low {
                    let loaded = crate::rewrite::is_loaded().await;
                    let mut text = format!(
                        "Memory is almost full: {} of {} free.",
                        memory_size(memory.available),
                        memory_size(memory.total)
                    );
                    if loaded {
                        let model = crate::rewrite::chosen_model(&app).loaded_bytes();
                        text.push_str(&format!(" Loudio's model takes about {} of it.", memory_size(model)));
                    }
                    warnings.push(Warning { kind: "memory", text, model_loaded: loaded });
                }
            }
            let space = app.path().home_dir().ok().and_then(|home| crate::disk::space(&home).ok());
            if let Some((free, total)) = space {
                disk_low = disk_is_low(free, total, disk_low);
                if disk_low {
                    let text = format!("The disk is almost full: {} of {} free.", size(free), size(total));
                    warnings.push(Warning { kind: "disk", text, model_loaded: false });
                }
            }
            tell(&app, warnings);
            tokio::time::sleep(LOOKS_EVERY).await;
        }
    });
}

/// Keeps the warnings, tells the window when they change, and puts a new one on the desktop.
fn tell(app: &AppHandle, warnings: Vec<Warning>) {
    let Ok(mut kept) = WARNINGS.lock() else { return };
    if *kept == warnings {
        return;
    }
    for warning in &warnings {
        if !kept.iter().any(|was| was.kind == warning.kind) {
            notify(app, warning);
        }
    }
    *kept = warnings;
    let _ = app.emit(CHANGED_EVENT, kept.clone());
}

#[cfg(target_os = "linux")]
fn notify(_: &AppHandle, warning: &Warning) {
    use ashpd::desktop::notification::{Notification, NotificationProxy};
    let text = format!("{} Open Loudio to see what can be done.", warning.text);
    tauri::async_runtime::spawn(async move {
        if let Ok(id) = ashpd::AppID::try_from("io.github.sudsarkar13.loudio") {
            // Registered already when dictation started; asking again does no harm.
            let _ = ashpd::register_host_app(id).await;
        }
        if let Ok(proxy) = NotificationProxy::new().await {
            let _ = proxy.add_notification("loudio-warning", Notification::new("Loudio").body(text.as_str())).await;
        }
    });
}

/// As Loudio itself, with its name and icon: through AppleScript a notice was
/// Script Editor's, and clicking it opened that. Only an app in its bundle may
/// use the system's notices, so a build run from a terminal still says it so.
#[cfg(target_os = "macos")]
fn notify(_: &AppHandle, warning: &Warning) {
    let text = format!("{} Open Loudio to see what can be done.", warning.text);
    let in_bundle = std::env::current_exe().is_ok_and(|exe| exe.to_string_lossy().contains(".app/Contents/MacOS/"));
    if in_bundle {
        mac::post(&format!("loudio-warning-{}", warning.kind), "Loudio", &text);
    } else {
        let text = text.replace('\\', "").replace('"', "'");
        let script = format!("display notification \"{text}\" with title \"Loudio\"");
        let _ = std::process::Command::new("osascript").args(["-e", &script]).spawn();
    }
}

/// The system's notices, through UserNotifications. macOS asks the person once
/// whether Loudio may show them; refused, none is shown, and Home still shows
/// the warning.
#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::{c_char, c_void, CStr, CString};

    use objc2::runtime::Bool;

    type Id = *mut c_void;

    #[link(name = "UserNotifications", kind = "framework")]
    extern "C" {}

    #[link(name = "objc")]
    extern "C" {
        fn objc_getClass(name: *const c_char) -> *const c_void;
        fn sel_registerName(name: *const c_char) -> *const c_void;
        fn objc_msgSend();
    }

    unsafe fn class(name: &CStr) -> Id {
        objc_getClass(name.as_ptr()) as Id
    }

    /// `UNAuthorizationOptionAlert`.
    const ALERT: usize = 1 << 2;

    // SAFETY, for the three below: each is called only with a selector that
    // takes the arguments given and returns an object or nothing.
    unsafe fn call(target: Id, selector: &CStr) -> Id {
        let send: extern "C" fn(Id, *const c_void) -> Id = std::mem::transmute(objc_msgSend as *const ());
        send(target, sel_registerName(selector.as_ptr()))
    }

    unsafe fn call_with(target: Id, selector: &CStr, argument: Id) -> Id {
        let send: extern "C" fn(Id, *const c_void, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
        send(target, sel_registerName(selector.as_ptr()), argument)
    }

    unsafe fn string(text: &str) -> Id {
        let text = CString::new(text.replace('\0', "")).unwrap_or_default();
        let send: extern "C" fn(Id, *const c_void, *const c_char) -> Id = std::mem::transmute(objc_msgSend as *const ());
        send(class(c"NSString"), sel_registerName(c"stringWithUTF8String:".as_ptr()), text.as_ptr())
    }

    /// Shows a notice. One with the same `id` replaces the one before.
    pub fn post(id: &str, title: &str, body: &str) {
        let (id, title, body) = (id.to_string(), title.to_string(), body.to_string());
        // SAFETY: the classes come from UserNotifications and Foundation, linked
        // above; this runs only in an app bundle, where the centre exists.
        unsafe {
            let centers = class(c"UNUserNotificationCenter");
            if centers.is_null() {
                return;
            }
            let center = call(centers, c"currentNotificationCenter");
            if center.is_null() {
                return;
            }
            // The centre lives as long as Loudio; the block may run on another thread.
            let center = center as usize;
            let answered = block2::RcBlock::new(move |allowed: Bool, _error: Id| {
                if !allowed.as_bool() {
                    return;
                }
                let center = center as Id;
                let content = call(call(class(c"UNMutableNotificationContent"), c"alloc"), c"init");
                call_with(content, c"setTitle:", string(&title));
                call_with(content, c"setBody:", string(&body));
                let make: extern "C" fn(Id, *const c_void, Id, Id, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
                let request = make(
                    class(c"UNNotificationRequest"),
                    sel_registerName(c"requestWithIdentifier:content:trigger:".as_ptr()),
                    string(&id),
                    content,
                    std::ptr::null_mut(),
                );
                let add: extern "C" fn(Id, *const c_void, Id, Id) = std::mem::transmute(objc_msgSend as *const ());
                add(center, sel_registerName(c"addNotificationRequest:withCompletionHandler:".as_ptr()), request, std::ptr::null_mut());
                call(content, c"release");
            });
            let ask: extern "C" fn(Id, *const c_void, usize, *const block2::Block<dyn Fn(Bool, Id)>) =
                std::mem::transmute(objc_msgSend as *const ());
            ask(center as Id, sel_registerName(c"requestAuthorizationWithOptions:completionHandler:".as_ptr()), ALERT, &*answered);
        }
    }
}

/// Windows shows a notice from an icon in the notification area, so one is put
/// there while the notice shows. Each kind has its own, so two warnings at once
/// both show.
#[cfg(target_os = "windows")]
fn notify(app: &AppHandle, warning: &Warning) {
    use windows::Win32::{
        Foundation::HWND,
        UI::{
            Shell::{Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_TIP, NIIF_WARNING, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW},
            WindowsAndMessaging::{LoadIconW, IDI_WARNING},
        },
    };
    let Some(Ok(handle)) = app.get_webview_window("main").map(|window| window.hwnd()) else {
        return;
    };
    let window = handle.0 as isize;
    let id = if warning.kind == "memory" { 1 } else { 2 };
    let text = format!("{} Open Loudio to see what can be done.", warning.text);
    std::thread::spawn(move || {
        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: HWND(window as *mut _),
            uID: id,
            uFlags: NIF_ICON | NIF_TIP | NIF_INFO,
            dwInfoFlags: NIIF_WARNING,
            ..Default::default()
        };
        // SAFETY: a stock icon that the system keeps.
        if let Ok(icon) = unsafe { LoadIconW(None, IDI_WARNING) } {
            data.hIcon = icon;
        }
        fill(&mut data.szTip, "Loudio");
        fill(&mut data.szInfoTitle, "Loudio");
        fill(&mut data.szInfo, &text);
        // SAFETY: the data is filled and lives until both calls return.
        unsafe {
            if Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
                std::thread::sleep(Duration::from_secs(10));
                let _ = Shell_NotifyIconW(NIM_DELETE, &data);
            }
        }
    });
}

/// Copies text into a fixed field, leaving its last place for the end mark.
#[cfg(target_os = "windows")]
fn fill(field: &mut [u16], text: &str) {
    let room = field.len() - 1;
    for (place, unit) in field.iter_mut().zip(text.encode_utf16().take(room)) {
        *place = unit;
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn notify(_: &AppHandle, _: &Warning) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_warning_starts_near_the_edge_and_ends_well_away_from_it() {
        let gb = 1_000_000_000;
        assert!(!memory_is_low(11 * gb, 100 * gb, false));
        assert!(memory_is_low(9 * gb, 100 * gb, false));
        // Once low, it stays low until 15% is free again.
        assert!(memory_is_low(12 * gb, 100 * gb, true));
        assert!(!memory_is_low(16 * gb, 100 * gb, true));

        assert!(disk_is_low(9 * gb, 100 * gb, false));
        assert!(!disk_is_low(11 * gb, 100 * gb, false));
        // A big disk warns by what is left, not only by its share.
        assert!(disk_is_low(4 * gb, 1000 * gb, false));
        assert!(disk_is_low(55 * gb / 10, 1000 * gb, true));
        assert!(!disk_is_low(13 * gb, 100 * gb, true));
    }
}
