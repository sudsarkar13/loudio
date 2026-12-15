//! Windows: the held keys, and the keys pressed to type into the focused app.
//!
//! The dictation key is kept from the other apps while it is held, so talking
//! and clicking or pressing Alt+Tab to change apps work together: with Ctrl seen
//! as down, a click would select, the wheel would zoom, and Alt+Tab would stay
//! open. Pressed together with another key it is given back, so that shortcuts
//! made with it still work. Two keys held together go the same way (`hold`).

use std::{
    cell::RefCell,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use anyhow::{anyhow, Result};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, WPARAM},
    Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY},
    System::{
        StationsAndDesktops::{CloseDesktop, OpenInputDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS},
        Threading::{
            GetCurrentProcess, GetCurrentThread, OpenProcess, OpenProcessToken, SetThreadPriority,
            PROCESS_QUERY_LIMITED_INFORMATION, THREAD_PRIORITY_TIME_CRITICAL,
        },
    },
    UI::{
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::{
            CallNextHookEx, DispatchMessageW, GetClassNameW, GetForegroundWindow, GetMessageW,
            GetWindowThreadProcessId, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx, HHOOK,
            KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_UP, MSG, WH_KEYBOARD_LL, WM_TIMER,
        },
    },
};

use super::{
    hold::{Hold, Press},
    machine::Input,
    shortcut::{self, Key},
};

/// Marks the keys Loudio presses itself, so its own listener leaves them alone.
const OURS: usize = 0x4C4F_5544;
/// Windows drops a listener that was slow to answer, without a word. A busy
/// computer makes one slow, and transcribing makes the computer busy.
const LISTEN_AGAIN_MS: u32 = 60_000;
/// The Ctrl that Windows adds by itself before AltGr.
const ALT_GR_SCAN: u32 = 0x21D;

static ENABLED: AtomicBool = AtomicBool::new(false);
/// Whether a shortcut is held. Windows cannot be asked: it was not told.
static HELD: AtomicBool = AtomicBool::new(false);

pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::SeqCst);
}

/// Windows has no switch for an app to see the keys or type; only the
/// microphone can be off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Access {
    pub input_monitoring: bool,
    pub accessibility: bool,
}

pub fn access() -> Access {
    Access { input_monitoring: true, accessibility: true }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Microphone {
    Denied,
    Allowed,
}

/// Settings > Privacy & security > Microphone: its switch for everything, and
/// the one for desktop apps.
pub fn microphone() -> Microphone {
    const CONSENT: &str =
        r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
    let denied = |path: &str| {
        windows_registry::CURRENT_USER
            .open(path)
            .and_then(|key| key.get_string("Value"))
            .is_ok_and(|value| value == "Deny")
    };
    if denied(CONSENT) || denied(&format!(r"{CONSENT}\NonPackaged")) {
        Microphone::Denied
    } else {
        Microphone::Allowed
    }
}

pub fn request_access() {
    if microphone() == Microphone::Denied {
        open_privacy_settings();
    }
}

pub fn open_privacy_settings() {
    let _ = std::process::Command::new("explorer").arg("ms-settings:privacy-microphone").spawn();
}

pub fn open_keyboard_settings() {}

pub fn fn_key_conflict() -> bool {
    false
}

/// Whether the dictation key is still held, as far as Loudio can tell. Over a
/// locked screen or an administrator's window its release is never reported.
pub fn key_is_down() -> bool {
    if !HELD.load(Ordering::SeqCst) {
        return false;
    }
    if screen_is_locked() || front_is_out_of_reach() {
        HELD.store(false, Ordering::SeqCst);
        return false;
    }
    true
}

/// A locked screen, or Windows asking for an administrator's yes.
fn screen_is_locked() -> bool {
    // SAFETY: the desktop is closed again as soon as it was opened.
    unsafe {
        match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) {
            Ok(desktop) => {
                let _ = CloseDesktop(desktop);
                false
            }
            Err(_) => true,
        }
    }
}

/// Whether the app in front runs as administrator while Loudio does not:
/// Windows then passes no keys between them.
fn front_is_out_of_reach() -> bool {
    // SAFETY: plain queries; the process is closed after use.
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
        if pid == 0 || pid == std::process::id() || is_elevated(GetCurrentProcess()) {
            return false;
        }
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let elevated = is_elevated(process);
        let _ = CloseHandle(process);
        elevated
    }
}

/// # Safety
/// `process` must be an open process.
unsafe fn is_elevated(process: HANDLE) -> bool {
    let mut token = HANDLE::default();
    // An administrator's program does not let others look.
    if OpenProcessToken(process, TOKEN_QUERY, &mut token).is_err() {
        return true;
    }
    let mut elevation = TOKEN_ELEVATION::default();
    let mut size = 0;
    let read = GetTokenInformation(
        token,
        TokenElevation,
        Some((&mut elevation as *mut TOKEN_ELEVATION).cast()),
        std::mem::size_of::<TOKEN_ELEVATION>() as u32,
        &mut size,
    );
    let _ = CloseHandle(token);
    read.is_ok() && elevation.TokenIsElevated != 0
}

/// Windows' code for keys it has no name for, such as fn.
const NAMELESS: VIRTUAL_KEY = VIRTUAL_KEY(0xFF);

/// Keys that write nothing and start no shortcut alone: they do not cancel a
/// dictation. Print Screen is here so the screen can be captured while talking.
fn is_quiet(code: VIRTUAL_KEY) -> bool {
    matches!(
        code,
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT | VK_CONTROL | VK_LCONTROL | VK_RCONTROL | VK_MENU | VK_LMENU
            | VK_RMENU | VK_LWIN | VK_RWIN | VK_CAPITAL | VK_NUMLOCK | VK_SCROLL | VK_SNAPSHOT
            | NAMELESS
    )
        // Volume, media and the like.
        || (VK_BROWSER_BACK.0..=VK_LAUNCH_APP2.0).contains(&code.0)
}

struct Listener {
    on_input: Box<dyn Fn(Input, Instant)>,
    on_captured: Box<dyn Fn(Key, bool)>,
    /// Keys to press, from a thread of their own: pressing one here would call
    /// the listener from inside itself.
    to_press: mpsc::Sender<Vec<Stroke>>,
    hold: Hold,
}

thread_local! {
    static LISTENER: RefCell<Option<Listener>> = const { RefCell::new(None) };
}

fn is_down(code: VIRTUAL_KEY) -> bool {
    // SAFETY: a plain query.
    (unsafe { GetAsyncKeyState(i32::from(code.0)) } as u16) & 0x8000 != 0
}

/// Called by Windows for every key, before any app has it. Only the kind of key
/// is passed on (the dictation key, Escape, or "something else"), never which
/// letter was typed, except in the window for choosing a shortcut.
unsafe extern "system" fn on_key(code: i32, kind: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 {
        // SAFETY: Windows passes this struct with every key.
        let event = &*(data.0 as *const KBDLLHOOKSTRUCT);
        if event.dwExtraInfo != OURS && heard(event) {
            return LRESULT(1);
        }
    }
    CallNextHookEx(None, code, kind, data)
}

/// Whether the key is kept from the other apps.
fn heard(event: &KBDLLHOOKSTRUCT) -> bool {
    let at = Instant::now();
    let code = VIRTUAL_KEY(event.vkCode as u16);
    let goes_down = !event.flags.contains(LLKHF_UP);
    let is_enabled = ENABLED.load(Ordering::SeqCst);
    let (first, second) = shortcut::watched();
    let shortcuts = [first, second.unwrap_or(first)];
    LISTENER.with(|listener| {
        let Ok(mut listener) = listener.try_borrow_mut() else {
            return false;
        };
        let Some(listener) = listener.as_mut() else {
            return false;
        };
        let is_choosing = shortcut::is_capturing() && is_own_window(window_in_front());
        // It goes the way of the right Alt that it comes with.
        if code == VK_LCONTROL && event.scanCode == ALT_GR_SCAN {
            let will_be_hidden = || {
                is_choosing
                    || is_enabled
                        && !is_seen_down(Key::ALT_RIGHT)
                        && listener.hold.completed_by(Key::ALT_RIGHT, &shortcuts, is_seen_down).is_some()
            };
            return listener.hold.is_hidden(Key::ALT_RIGHT) || goes_down && will_be_hidden();
        }
        let key = Key::from_windows(code.0, event.scanCode, event.flags.contains(LLKHF_EXTENDED));
        if let (true, Some(key)) = (is_choosing, key) {
            // Held when the window opened: its release is not told any more.
            if listener.hold.is_held() {
                HELD.store(false, Ordering::SeqCst);
                (listener.on_input)(Input::Reset, at);
            }
            let (is_told, keep) = listener.hold.capture(key, goes_down, is_seen_down(key));
            if is_told {
                (listener.on_captured)(key, goes_down);
            }
            return keep;
        }
        // Forgotten meanwhile: its release was not reported.
        if listener.hold.is_held() && !HELD.load(Ordering::SeqCst) {
            listener.hold = Hold::default();
        }
        let press = Press {
            key,
            is_down: goes_down,
            is_escape: code == VK_ESCAPE,
            is_quiet: is_quiet(code),
            is_switching: [VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN].into_iter().any(is_down),
        };
        let answer = listener.hold.answer(press, &shortcuts, is_enabled, is_seen_down);
        HELD.store(listener.hold.is_held(), Ordering::SeqCst);
        if let Some(input) = answer.input {
            (listener.on_input)(input, at);
        }
        if !answer.let_go.is_empty() {
            let _ = listener.to_press.send(letting_go(&answer.let_go));
        }
        if answer.give_back.is_empty() {
            return answer.keep;
        }
        let mut strokes: Vec<Stroke> =
            answer.give_back.iter().map(|&key| stroke(key, true)).collect();
        strokes.push((code, event.flags.contains(LLKHF_EXTENDED), true));
        let _ = listener.to_press.send(strokes);
        true
    })
}

/// Whether Windows, and so every app, takes the key to be down.
fn is_seen_down(key: Key) -> bool {
    key.windows() != 0 && is_down(VIRTUAL_KEY(key.windows()))
}

/// A key, whether it is an extended one, and whether it goes down.
type Stroke = (VIRTUAL_KEY, bool, bool);

fn stroke(key: Key, goes_down: bool) -> Stroke {
    let code = VIRTUAL_KEY(key.windows());
    let is_extended = matches!(
        code,
        VK_RCONTROL | VK_RMENU | VK_LWIN | VK_RWIN | VK_APPS | VK_INSERT | VK_DELETE | VK_HOME
            | VK_END | VK_PRIOR | VK_NEXT | VK_LEFT | VK_UP | VK_RIGHT | VK_DOWN | VK_DIVIDE
            | VK_NUMLOCK | VK_SNAPSHOT
    );
    (code, is_extended, goes_down)
}

/// Alt or the Windows key that comes up with nothing pressed meanwhile opens a
/// menu or Start. A key that means nothing to any app is pressed first.
fn letting_go(keys: &[Key]) -> Vec<Stroke> {
    const NOTHING: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
    let mut strokes = vec![(NOTHING, false, true), (NOTHING, false, false)];
    strokes.extend(keys.iter().map(|&key| stroke(key, false)));
    strokes
}

fn listen() -> Result<HHOOK> {
    // SAFETY: `on_key` lives as long as the program.
    unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), None, 0) }
        .map_err(|error| anyhow!("Windows did not let Loudio watch the key ({error})."))
}

/// Starts watching the key on its own thread, which lives as long as the app.
///
/// `on_captured` gets the keys pressed in the window for choosing a shortcut.
pub fn start_listener(
    on_input: impl Fn(Input, Instant) + Send + 'static,
    on_captured: impl Fn(Key, bool) + Send + 'static,
) -> Result<()> {
    let (ready, started) = mpsc::channel();
    let (to_press, pressing) = mpsc::channel::<Vec<Stroke>>();

    thread::spawn(move || {
        for strokes in pressing {
            press(&strokes);
        }
    });
    thread::spawn(move || {
        // SAFETY: this thread's own priority. Every key waits for the answer.
        unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        }
        LISTENER.with(|listener| {
            *listener.borrow_mut() = Some(Listener {
                on_input: Box::new(on_input),
                on_captured: Box::new(on_captured),
                to_press,
                hold: Hold::default(),
            });
        });
        let mut hook = match listen() {
            Ok(hook) => hook,
            Err(error) => {
                let _ = ready.send(Err(error));
                return;
            }
        };
        let _ = ready.send(Ok(()));
        // SAFETY: a plain message loop, which is what calls `on_key`.
        unsafe {
            SetTimer(None, 0, LISTEN_AGAIN_MS, None);
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                if message.message == WM_TIMER && !HELD.load(Ordering::SeqCst) {
                    // The new one first, so that no key falls between them.
                    if let Ok(again) = listen() {
                        let _ = UnhookWindowsHookEx(hook);
                        hook = again;
                    }
                }
                DispatchMessageW(&message);
            }
        }
    });

    started.recv().map_err(|_| anyhow!("The key could not be watched."))?
}

/// Why nothing can be typed now, if so.
pub fn typing_blocked() -> Option<&'static str> {
    front_is_out_of_reach().then_some(
        "Windows lets no app type into one that runs as administrator. The text is on the clipboard.",
    )
}

pub fn press_copy() -> Result<()> {
    let_go_of_modifiers();
    press_with(VK_CONTROL, VK_C, false)
}

/// Takes away `erase` characters before the cursor, then pastes.
pub fn press_paste(erase: usize) -> Result<()> {
    let_go_of_modifiers();
    for _ in 0..erase {
        sent(press(&[(VK_BACK, false, true), (VK_BACK, false, false)]))?;
    }
    if pastes_with_insert() {
        press_with(VK_SHIFT, VK_INSERT, true)
    } else {
        press_with(VK_CONTROL, VK_V, false)
    }
}

/// What the menu's Undo, Cut, Copy and the rest press, in Loudio's own window.
pub fn press_shortcut(key: char) -> Result<()> {
    press_with(VK_CONTROL, VIRTUAL_KEY(key as u16), false)
}

/// Terminals where Ctrl+V types a character of its own: Git Bash and PuTTY.
fn pastes_with_insert() -> bool {
    let mut name = [0_u16; 64];
    // SAFETY: `name` is a buffer of the length passed with it.
    let length = unsafe { GetClassNameW(GetForegroundWindow(), &mut name) };
    let name = String::from_utf16_lossy(&name[..length.max(0) as usize]);
    matches!(name.as_str(), "mintty" | "PuTTY" | "KiTTY")
}

/// With Alt or Shift still down the paste would be another shortcut. Waits for
/// the person to let go, then lets go for them.
fn let_go_of_modifiers() {
    const MODIFIERS: [(VIRTUAL_KEY, bool); 8] = [
        (VK_LSHIFT, false),
        (VK_RSHIFT, false),
        (VK_LCONTROL, false),
        (VK_RCONTROL, true),
        (VK_LMENU, false),
        (VK_RMENU, true),
        (VK_LWIN, true),
        (VK_RWIN, true),
    ];
    let started = Instant::now();
    loop {
        let down: Vec<_> = MODIFIERS.into_iter().filter(|&(code, _)| is_down(code)).collect();
        if down.is_empty() {
            return;
        }
        if started.elapsed() > Duration::from_millis(800) {
            let up: Vec<_> = down.into_iter().map(|(code, extended)| (code, extended, false)).collect();
            press(&up);
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn press_with(modifier: VIRTUAL_KEY, key: VIRTUAL_KEY, is_extended: bool) -> Result<()> {
    sent(press(&[
        (modifier, false, true),
        (key, is_extended, true),
        (key, is_extended, false),
        (modifier, false, false),
    ]))
}

fn sent(all: bool) -> Result<()> {
    all.then_some(()).ok_or_else(|| anyhow!("Windows did not take the key presses"))
}

/// Presses keys in one go. Whether Windows took them all.
fn press(keys: &[Stroke]) -> bool {
    let inputs: Vec<INPUT> = keys
        .iter()
        .map(|&(code, is_extended, goes_down)| {
            let mut flags = KEYBD_EVENT_FLAGS(0);
            if is_extended {
                flags |= KEYEVENTF_EXTENDEDKEY;
            }
            if !goes_down {
                flags |= KEYEVENTF_KEYUP;
            }
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: code,
                        // SAFETY: a plain lookup.
                        wScan: unsafe { MapVirtualKeyW(u32::from(code.0), MAPVK_VK_TO_VSC) } as u16,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: OURS,
                    },
                },
            }
        })
        .collect();
    // SAFETY: whole INPUT structs, with their size.
    (unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) }) as usize == inputs.len()
}

/// The window in front, as a number; 0 when there is none.
pub fn window_in_front() -> isize {
    // SAFETY: a plain query.
    unsafe { GetForegroundWindow() }.0 as isize
}

/// Whether a window is one of Loudio's own.
pub fn is_own_window(window: isize) -> bool {
    let mut pid = 0;
    // SAFETY: a plain query; a window that is gone gives 0.
    unsafe { GetWindowThreadProcessId(HWND(window as *mut _), Some(&mut pid)) };
    pid == std::process::id()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letting_go_of_alt_opens_no_menu() {
        let strokes = letting_go(&[Key::ALT_RIGHT]);
        assert_eq!(strokes.last(), Some(&(VK_RMENU, true, false)));
        assert!(strokes.len() > 1);
    }
}
