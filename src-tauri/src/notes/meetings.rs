//! Calls: when a call app starts using the microphone, the Bar offers to take
//! notes; notes started from that offer stop when the call ends. Nothing is
//! recorded without a click: notes record the others on the call too.
//!
//! macOS says which apps are using the microphone (CoreAudio's process
//! objects), on Linux PipeWire does (`linux_calls`), and Windows keeps a list for
//! its privacy settings. An app being open says
//! nothing; Zoom open between calls is not a call. Loudio's own use of the
//! microphone is left out.

#[cfg(target_os = "macos")]
use std::ffi::c_void;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

use tauri::AppHandle;

/// How often the microphone is looked at.
const POLL: Duration = Duration::from_secs(2);
/// A call app off the microphone this long has ended its call; shorter is a
/// pause or a device switch.
const ENDED_AFTER: Duration = Duration::from_secs(15);

/// Notes now running were started from the offer, so the call's end stops them.
static FROM_OFFER: AtomicBool = AtomicBool::new(false);
static WATCHING: AtomicBool = AtomicBool::new(false);

/// The name to show for a call app, from the bundle id of a process using the
/// microphone. Helpers count as their app ("com.google.Chrome.helper").
#[cfg(any(target_os = "macos", test))]
pub fn call_app(bundle_id: &str) -> Option<&'static str> {
    const APPS: [(&str, &str); 15] = [
        ("us.zoom", "Zoom"),
        ("com.microsoft.teams", "Microsoft Teams"),
        ("com.cisco.webex", "Webex"),
        ("Cisco-Systems.Spark", "Webex"),
        ("com.apple.FaceTime", "FaceTime"),
        ("com.tinyspeck.slackmacgap", "Slack"),
        ("com.hnc.Discord", "Discord"),
        ("com.skype", "Skype"),
        // A call in a browser: Google Meet, Teams or Zoom on the web.
        ("com.google.Chrome", "Chrome"),
        ("com.apple.Safari", "Safari"),
        ("company.thebrowser.Browser", "Arc"),
        ("com.microsoft.edgemac", "Edge"),
        ("com.brave.Browser", "Brave"),
        ("org.mozilla.firefox", "Firefox"),
        ("com.apple.WebKit.GPU", "Safari"),
    ];
    APPS.iter()
        .find(|(prefix, _)| bundle_id.starts_with(prefix))
        .map(|(_, name)| *name)
}

/// The name to show for a call app, from the entry Windows keeps for it: the
/// path of its program with `#` for `\`, or the name of its Store package.
#[cfg(any(windows, test))]
pub fn windows_call_app(entry: &str) -> Option<&'static str> {
    const PROGRAMS: [(&str, &str); 14] = [
        ("zoom.exe", "Zoom"),
        ("ms-teams.exe", "Microsoft Teams"),
        ("teams.exe", "Microsoft Teams"),
        ("webex.exe", "Webex"),
        ("ciscocollabhost.exe", "Webex"),
        ("atmgr.exe", "Webex"),
        ("slack.exe", "Slack"),
        ("discord.exe", "Discord"),
        ("skype.exe", "Skype"),
        // A call in a browser: Google Meet, Teams or Zoom on the web.
        ("chrome.exe", "Chrome"),
        ("msedge.exe", "Edge"),
        ("brave.exe", "Brave"),
        ("arc.exe", "Arc"),
        ("firefox.exe", "Firefox"),
    ];
    const PACKAGES: [(&str, &str); 6] = [
        ("msteams_", "Microsoft Teams"),
        ("microsoft.skypeapp_", "Skype"),
        ("91750d7e.slack_", "Slack"),
        ("5319275a.whatsappdesktop_", "WhatsApp"),
        ("thebrowsercompany.arc_", "Arc"),
        ("mozilla.firefox_", "Firefox"),
    ];
    let entry = entry.to_lowercase();
    let program = entry.rsplit('#').next().unwrap_or_default();
    PROGRAMS
        .iter()
        .find(|(name, _)| program == *name)
        .or_else(|| PACKAGES.iter().find(|(prefix, _)| entry.starts_with(prefix)))
        .map(|(_, name)| *name)
}

#[cfg(windows)]
mod mic {
    use windows::Win32::System::SystemInformation::GetTickCount64;
    use windows_registry::{Key, CURRENT_USER};

    const LIST: &str =
        r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
    /// From 1601, where Windows counts from, to 1970, in its units of 100 ns.
    const EPOCH: u64 = 116_444_736_000_000_000;

    /// When the computer was started, as Windows writes a time.
    fn started() -> u64 {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |passed| passed.as_millis() as u64);
        // SAFETY: an argument-free query.
        let up = unsafe { GetTickCount64() };
        EPOCH + now.saturating_sub(up) * 10_000
    }

    /// Whether the app uses the microphone now: it started, and has not stopped.
    /// One from before the computer was started was cut off, not stopped.
    fn is_using(app: &Key, started: u64) -> bool {
        app.get_u64("LastUsedTimeStop").is_ok_and(|stop| stop == 0)
            && app.get_u64("LastUsedTimeStart").is_ok_and(|start| start > started)
    }

    /// The entries of the apps using the microphone now.
    pub fn apps_using_microphone() -> Vec<String> {
        let started = started();
        let mut using = Vec::new();
        for list in [LIST.to_string(), format!(r"{LIST}\NonPackaged")] {
            let Ok(list) = CURRENT_USER.open(list) else {
                continue;
            };
            let Ok(names) = list.keys() else {
                continue;
            };
            using.extend(names.filter(|name| list.open(name).is_ok_and(|app| is_using(&app, started))));
        }
        using
    }
}

#[cfg(target_os = "macos")]
mod mic {
    use super::*;
    use core_foundation::{base::TCFType, string::CFString};

    #[repr(C)]
    struct Address {
        selector: u32,
        scope: u32,
        element: u32,
    }

    #[link(name = "CoreAudio", kind = "framework")]
    extern "C" {
        fn AudioObjectGetPropertyDataSize(
            object: u32,
            address: *const Address,
            qualifier_size: u32,
            qualifier: *const c_void,
            size: *mut u32,
        ) -> i32;
        fn AudioObjectGetPropertyData(
            object: u32,
            address: *const Address,
            qualifier_size: u32,
            qualifier: *const c_void,
            size: *mut u32,
            data: *mut c_void,
        ) -> i32;
    }

    const fn code(four: &[u8; 4]) -> u32 {
        u32::from_be_bytes(*four)
    }
    const SYSTEM_OBJECT: u32 = 1;

    fn address(selector: &[u8; 4]) -> Address {
        Address { selector: code(selector), scope: code(b"glob"), element: 0 }
    }

    fn read<T: Copy + Default>(object: u32, selector: &[u8; 4]) -> Option<T> {
        let mut value = T::default();
        let mut size = std::mem::size_of::<T>() as u32;
        // SAFETY: `value` is a plain value of the size passed in `size`.
        let status = unsafe {
            AudioObjectGetPropertyData(
                object,
                &address(selector),
                0,
                std::ptr::null(),
                &mut size,
                (&mut value as *mut T).cast(),
            )
        };
        (status == 0).then_some(value)
    }

    /// Bundle ids of the other apps using the microphone now. Empty where
    /// macOS cannot say (before Sonoma).
    pub fn apps_using_microphone() -> Vec<String> {
        let list = address(b"prs#");
        let mut size = 0u32;
        // SAFETY: a size query on the system object.
        if unsafe { AudioObjectGetPropertyDataSize(SYSTEM_OBJECT, &list, 0, std::ptr::null(), &mut size) } != 0 {
            return Vec::new();
        }
        let mut processes = vec![0u32; size as usize / std::mem::size_of::<u32>()];
        // SAFETY: `processes` holds `size` bytes.
        let status = unsafe {
            AudioObjectGetPropertyData(
                SYSTEM_OBJECT,
                &list,
                0,
                std::ptr::null(),
                &mut size,
                processes.as_mut_ptr().cast(),
            )
        };
        if status != 0 {
            return Vec::new();
        }
        let own = std::process::id() as i32;
        processes
            .into_iter()
            .filter(|&process| read::<u32>(process, b"piri") == Some(1))
            .filter(|&process| read::<i32>(process, b"ppid") != Some(own))
            .filter_map(|process| {
                let reference: *const c_void = read::<usize>(process, b"pbid")? as *const c_void;
                if reference.is_null() {
                    return None;
                }
                // SAFETY: the property is a CFString the caller owns.
                let bundle = unsafe { CFString::wrap_under_create_rule(reference.cast()) };
                Some(bundle.to_string())
            })
            .collect()
    }
}

/// The call app using the microphone now, if any.
fn call_on_microphone() -> Option<&'static str> {
    #[cfg(target_os = "macos")]
    return mic::apps_using_microphone().iter().find_map(|bundle| call_app(bundle));
    #[cfg(target_os = "linux")]
    return super::linux_calls::current();
    #[cfg(windows)]
    return mic::apps_using_microphone().iter().find_map(|entry| windows_call_app(entry));
    #[cfg(not(desktop))]
    None
}

/// Whether a browser is using the microphone: Google Meet has no app of its own.
pub fn is_browser_call() -> bool {
    matches!(call_on_microphone(), Some("Chrome" | "Edge" | "Brave" | "Arc"))
}

fn offering_wanted(app: &AppHandle) -> bool {
    crate::paths::settings_path(app)
        .and_then(|path| crate::models::AppSettings::load_or_default(&path))
        .is_ok_and(|settings| settings.offer_notes_for_calls)
}

/// Watches for calls for as long as Loudio runs.
pub fn watch(app: &AppHandle) {
    if WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    #[cfg(target_os = "linux")]
    super::linux_calls::start();
    let app = app.clone();
    thread::spawn(move || {
        // The call being offered or noted, and when it was last on the mic.
        let mut call: Option<(&'static str, Instant)> = None;
        let mut offered = false;
        let mut showing = false;
        loop {
            thread::sleep(POLL);
            let now = call_on_microphone();
            match (now, call) {
                (Some(name), None) => {
                    call = Some((name, Instant::now()));
                    offered = false;
                }
                (Some(name), Some(_)) => call = Some((name, Instant::now())),
                (None, Some((name, last_seen))) if last_seen.elapsed() >= ENDED_AFTER => {
                    call = None;
                    if showing {
                        crate::dictation::offer_notes(&app, None);
                        showing = false;
                    }
                    if FROM_OFFER.swap(false, Ordering::SeqCst) && super::current().is_some() {
                        super::stop(&app);
                        crate::dictation::say(&app, format!("{name} call ended. Notes saved."));
                    }
                }
                _ => {}
            }
            if let Some((name, _)) = call {
                if !offered && super::current().is_none() && offering_wanted(&app) {
                    offered = crate::dictation::offer_notes(
                        &app,
                        Some(format!("Call started in {name}. Take notes?")),
                    );
                    showing = offered;
                }
            }
            // Notes started another way: the offer has done its job.
            if showing && super::current().is_some() {
                crate::dictation::offer_notes(&app, None);
                showing = false;
            }
        }
    });
}

/// Starts notes from the Bar's offer; the call's end stops them.
#[tauri::command]
pub async fn notes_take_offered(app: AppHandle, window: tauri::Window) -> Result<(), String> {
    let _ = tauri::async_runtime::spawn_blocking(move || crate::dictation::give_back_focus(&window)).await;
    let taken = take_offered(&app).await;
    if let Err(message) = &taken {
        crate::dictation::say_problem(&app, message.clone());
    }
    taken
}

pub async fn take_offered(app: &AppHandle) -> Result<(), String> {
    crate::dictation::offer_notes(app, None);
    if super::current().is_some() {
        return Ok(());
    }
    super::start(app).await.map_err(|error| format!("{error:#}"))?;
    FROM_OFFER.store(true, Ordering::SeqCst);
    Ok(())
}

/// Notes stopped by hand are not stopped again when the call ends.
pub fn forget_offer() {
    FROM_OFFER.store(false, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_apps_are_known_by_their_program_or_package() {
        assert_eq!(windows_call_app("C:#Program Files#Google#Chrome#Application#chrome.exe"), Some("Chrome"));
        assert_eq!(windows_call_app("C:#Users#me#AppData#Roaming#Zoom#bin#Zoom.exe"), Some("Zoom"));
        assert_eq!(windows_call_app("MSTeams_8wekyb3d8bbwe"), Some("Microsoft Teams"));
        // Loudio's own recording, and an app that only sounds like one.
        assert_eq!(windows_call_app("D:#apps#loudio.exe"), None);
        assert_eq!(windows_call_app("C:#tools#notzoom.exe"), None);
    }

    #[test]
    fn call_apps_and_their_helpers_are_named() {
        assert_eq!(call_app("us.zoom.xos"), Some("Zoom"));
        assert_eq!(call_app("com.microsoft.teams2"), Some("Microsoft Teams"));
        assert_eq!(call_app("com.google.Chrome.helper"), Some("Chrome"));
        assert_eq!(call_app("com.apple.FaceTime"), Some("FaceTime"));
        assert_eq!(call_app("io.github.sudsarkar13.loudio"), None);
        assert_eq!(call_app("com.apple.VoiceMemos"), None);
    }
}
